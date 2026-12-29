use super::*;

async fn user(f: &Fixture) -> Uuid {
    let id = Uuid::now_v7();
    sqlx::query("INSERT INTO users(id,handle,xp,created_at) VALUES($1,$2,500,$3)")
        .bind(id)
        .bind(format!("duel-{}", &id.simple().to_string()[13..]))
        .bind(f.clock.now())
        .execute(&f.worker.pool)
        .await
        .unwrap();
    sqlx::query("INSERT INTO ratings(user_id,updated_at) VALUES($1,$2)")
        .bind(id)
        .bind(f.clock.now())
        .execute(&f.worker.pool)
        .await
        .unwrap();
    id
}
async fn activate(f: &Fixture) -> time::OffsetDateTime {
    cogore_db::migrate(&f.worker.pool).await.unwrap();
    let at: time::OffsetDateTime =
        sqlx::query_scalar("SELECT activated_at FROM duel_reward_policy")
            .fetch_one(&f.worker.pool)
            .await
            .unwrap();
    let next = at.unix_timestamp() + 1;
    f.clock.advance(next - f.clock.unix_seconds());
    at
}
async fn pack(f: &Fixture) -> (cogore_content::CorePack, String) {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let path = std::env::var_os("TEST_CONTENT_MANIFEST")
        .map(std::path::PathBuf::from)
        .unwrap_or_else(|| root.join("apps/web/public/packs/manifest.json"));
    let pack = (*cogore_common::content::load(&path, cogore_sim::SIM_VERSION).unwrap()).clone();
    let key = format!("test-duel-rewards/{}/core.json", f.database);
    f.store
        .put(
            &Path::from(key.clone()),
            serde_json::to_vec(&pack).unwrap().into(),
        )
        .await
        .unwrap();
    (pack, key)
}
async fn fixture_duel(
    f: &Fixture,
    a: Uuid,
    b: Uuid,
    ghost: bool,
    rated: bool,
    settled: Option<time::OffsetDateTime>,
    source: Option<&(cogore_content::CorePack, String)>,
) -> Uuid {
    let id = Uuid::now_v7();
    let mut tx = f.worker.pool.begin().await.unwrap();
    sqlx::query("INSERT INTO duels(id,level_ref,seed,status,winner_id,is_ghost,rating_status,settled_at,started_at,ends_at,content_version,core_key) VALUES($1,'signal-01','1','finished',$2,$3,$4,$5,$6,$6,$7,$8)")
        .bind(id).bind(a).bind(ghost).bind(if rated {"rated"}else{"pending"}).bind(settled)
        .bind(f.clock.now()-Duration::minutes(5))
        .bind(source.map(|s|s.0.content_version.as_str()).unwrap_or("old"))
        .bind(source.map(|s|s.1.as_str()))
        .execute(&mut *tx).await.unwrap();
    for (u, g) in [(a, false), (b, ghost)] {
        sqlx::query("INSERT INTO duel_players(duel_id,user_id,is_ghost,rating_before) VALUES($1,$2,$3,1500)")
            .bind(id).bind(u).bind(g).execute(&mut *tx).await.unwrap();
    }
    tx.commit().await.unwrap();
    id
}
async fn settle(f: &Fixture, id: Uuid) -> cogore_worker::Job {
    f.enqueue("duel.settle", json!({"duelId":id})).await;
    loop {
        let job = f.worker.claim().await.unwrap().unwrap();
        let result = f.worker.dispatch(&job).await;
        let more = matches!(result, Err(JobError::Continue));
        f.worker.finish(&job, result).await.unwrap();
        if !more {
            assert_eq!(f.status(job.id).await, "done");
            return job;
        }
    }
}
async fn xp(f: &Fixture, u: Uuid) -> i64 {
    sqlx::query_scalar("SELECT xp FROM users WHERE id=$1")
        .bind(u)
        .fetch_one(&f.worker.pool)
        .await
        .unwrap()
}
async fn close(f: Fixture, key: String) {
    f.store.delete(&Path::from(key)).await.unwrap();
    f.close().await;
}

#[tokio::test]
async fn mixed_rated_results_count_unpaid_ghosts_and_never_pay_the_ghost_actor() {
    let f = Fixture::at_version(Some(202610030024)).await;
    let a = user(&f).await;
    let b = user(&f).await;
    let g = user(&f).await;
    activate(&f).await;
    let source = pack(&f).await;
    for (i, ghost) in [true, true, true, false, false, false]
        .into_iter()
        .enumerate()
    {
        let other = if ghost { g } else { b };
        let id = fixture_duel(&f, a, other, ghost, false, None, Some(&source)).await;
        let job = settle(&f, id).await;
        f.worker.dispatch(&job).await.unwrap();
        let e=sqlx::query("SELECT daily_ordinal,xp_delta,reason FROM duel_reward_events WHERE duel_id=$1 AND user_id=$2").bind(id).bind(a).fetch_one(&f.worker.pool).await.unwrap();
        assert_eq!(e.get::<i64, _>("daily_ordinal"), (i + 1) as i64);
        assert_eq!(
            e.get::<i16, _>("xp_delta"),
            if [2, 5].contains(&i) { 0 } else { 40 }
        );
        assert_eq!(
            e.get::<&str, _>("reason"),
            if i == 2 {
                "ghostCap"
            } else if i == 5 {
                "dayCap"
            } else {
                "eligible"
            }
        );
    }
    assert_eq!(xp(&f, a).await, 660);
    assert_eq!(xp(&f, b).await, 530);
    assert_eq!(xp(&f, g).await, 500);
    assert_eq!(
        sqlx::query_scalar::<_, i64>("SELECT count(*) FROM duel_reward_events WHERE user_id=$1")
            .bind(g)
            .fetch_one(&f.worker.pool)
            .await
            .unwrap(),
        0
    );
    assert_eq!(
        sqlx::query_scalar::<_, i32>("SELECT games FROM ratings WHERE user_id=$1")
            .bind(a)
            .fetch_one(&f.worker.pool)
            .await
            .unwrap(),
        6
    );
    close(f, source.1).await;
}

#[tokio::test]
async fn historical_pages_count_once_preserve_balance_and_use_real_migration_order() {
    let f = Fixture::at_version(Some(202610030024)).await;
    let a = user(&f).await;
    let b = user(&f).await;
    let before: time::OffsetDateTime = sqlx::query_scalar("SELECT clock_timestamp()")
        .fetch_one(&f.worker.pool)
        .await
        .unwrap();
    let mut history = Vec::new();
    for i in 0..65 {
        history.push(fixture_duel(&f, a, b, i < 3, true, Some(before), None).await);
    }
    let activation = activate(&f).await;
    assert!(activation >= before);
    let versions: Vec<i64> =
        sqlx::query_scalar("SELECT version FROM _sqlx_migrations ORDER BY version")
            .fetch_all(&f.worker.pool)
            .await
            .unwrap();
    // The reward migration (0026) runs after the history writes, in the real order.
    // Later migrations can follow it; 0025 does not exist.
    let all: Vec<i64> = cogore_db::MIGRATOR.iter().map(|m| m.version).collect();
    assert_eq!(versions, all);
    assert!(versions.contains(&202610030026));
    assert!(!versions.contains(&202610030025));
    cogore_db::migrate(&f.worker.pool).await.unwrap();
    let source = pack(&f).await;
    let current = fixture_duel(&f, a, b, false, false, None, Some(&source)).await;
    let jobid = f.enqueue("duel.settle", json!({"duelId":current})).await;
    let first = f.worker.claim().await.unwrap().unwrap();
    assert!(matches!(
        f.worker.dispatch(&first).await,
        Err(JobError::Continue)
    ));
    assert_eq!(xp(&f, a).await, 500);
    assert_eq!(
        sqlx::query_scalar::<_, i64>("SELECT count(*) FROM duel_reward_events WHERE user_id=$1")
            .bind(a)
            .fetch_one(&f.worker.pool)
            .await
            .unwrap(),
        64
    );
    f.worker
        .finish(&first, Err(JobError::Continue))
        .await
        .unwrap();
    let second = f.worker.claim().await.unwrap().unwrap();
    assert_eq!(second.id, jobid);
    assert_eq!(second.attempt, 1);
    f.worker.dispatch(&second).await.unwrap();
    f.worker.finish(&second, Ok(())).await.unwrap();
    let e = sqlx::query(
        "SELECT daily_ordinal,xp_delta FROM duel_reward_events WHERE user_id=$1 AND duel_id=$2",
    )
    .bind(a)
    .bind(current)
    .fetch_one(&f.worker.pool)
    .await
    .unwrap();
    assert_eq!(e.get::<i64, _>("daily_ordinal"), 66);
    assert_eq!(e.get::<i16, _>("xp_delta"), 0);
    assert_eq!(xp(&f, a).await, 500);
    let old:Vec<Uuid>=sqlx::query_scalar("SELECT duel_id FROM duel_reward_events WHERE user_id=$1 AND reason='historicalCountOnly' ORDER BY daily_ordinal").bind(a).fetch_all(&f.worker.pool).await.unwrap();
    history.sort();
    assert_eq!(old, history);
    assert_eq!(
        sqlx::query_scalar::<_, i64>(
            "SELECT count(paid_ghost_ordinal) FROM duel_reward_events WHERE user_id=$1"
        )
        .bind(a)
        .fetch_one(&f.worker.pool)
        .await
        .unwrap(),
        2
    );
    close(f, source.1).await;
}

#[tokio::test]
async fn unknown_old_times_block_only_activation_date_xp_and_never_rating_or_the_peer() {
    let f = Fixture::at_version(Some(202610030024)).await;
    let a = user(&f).await;
    let b = user(&f).await;
    let oldpeer = user(&f).await;
    let old = fixture_duel(&f, a, oldpeer, false, true, None, None).await;
    let activation = activate(&f).await;
    let source = pack(&f).await;
    let current = fixture_duel(&f, a, b, false, false, None, Some(&source)).await;
    let job = settle(&f, current).await;
    assert_eq!(xp(&f, a).await, 500);
    assert_eq!(xp(&f, b).await, 510);
    let e=sqlx::query("SELECT daily_ordinal,reason,xp_delta FROM duel_reward_events WHERE duel_id=$1 AND user_id=$2").bind(current).bind(a).fetch_one(&f.worker.pool).await.unwrap();
    assert_eq!(e.get::<Option<i64>, _>("daily_ordinal"), None);
    assert_eq!(e.get::<&str, _>("reason"), "evidenceMissing");
    assert_eq!(
        sqlx::query_scalar::<_, i32>("SELECT games FROM ratings WHERE user_id=$1")
            .bind(a)
            .fetch_one(&f.worker.pool)
            .await
            .unwrap(),
        1
    );
    let next = activation
        .date()
        .next_day()
        .unwrap()
        .midnight()
        .assume_utc();
    f.clock
        .advance(next.unix_timestamp() - f.clock.unix_seconds());
    let tomorrow = fixture_duel(&f, a, b, false, false, None, Some(&source)).await;
    settle(&f, tomorrow).await;
    f.worker.dispatch(&job).await.unwrap();
    assert_eq!(xp(&f, a).await, 540);
    assert_eq!(xp(&f, b).await, 520);
    assert_eq!(
        sqlx::query_scalar::<_, i64>(
            "SELECT daily_ordinal FROM duel_reward_events WHERE duel_id=$1 AND user_id=$2"
        )
        .bind(tomorrow)
        .bind(a)
        .fetch_one(&f.worker.pool)
        .await
        .unwrap(),
        1
    );
    assert!(
        sqlx::query_scalar::<_, Option<time::OffsetDateTime>>(
            "SELECT settled_at FROM duels WHERE id=$1"
        )
        .bind(old)
        .fetch_one(&f.worker.pool)
        .await
        .unwrap()
        .is_none()
    );
    assert!(sqlx::query("UPDATE duel_reward_events SET xp_delta=40,reason='eligible',daily_ordinal=1 WHERE duel_id=$1 AND user_id=$2").bind(current).bind(a).execute(&f.worker.pool).await.is_err());
    close(f, source.1).await;
}

#[tokio::test]
async fn old_update_and_insert_writers_roll_back_xp_without_reward_evidence() {
    let f = Fixture::at_version(Some(202610030024)).await;
    let a = user(&f).await;
    let b = user(&f).await;
    let id = fixture_duel(&f, a, b, false, false, None, None).await;
    activate(&f).await;
    let mut tx = f.worker.pool.begin().await.unwrap();
    sqlx::query("UPDATE users SET xp=xp+40 WHERE id=$1")
        .bind(a)
        .execute(&mut *tx)
        .await
        .unwrap();
    sqlx::query("UPDATE ratings SET games=games+1 WHERE user_id=$1")
        .bind(a)
        .execute(&mut *tx)
        .await
        .unwrap();
    sqlx::query("UPDATE duels SET rating_status='rated',settled_at=$2 WHERE id=$1")
        .bind(id)
        .bind(f.clock.now())
        .execute(&mut *tx)
        .await
        .unwrap();
    assert!(tx.commit().await.is_err());
    assert_eq!(xp(&f, a).await, 500);
    assert_eq!(
        sqlx::query_scalar::<_, i32>("SELECT games FROM ratings WHERE user_id=$1")
            .bind(a)
            .fetch_one(&f.worker.pool)
            .await
            .unwrap(),
        0
    );
    let mut tx = f.worker.pool.begin().await.unwrap();
    let insert = Uuid::now_v7();
    sqlx::query("INSERT INTO duels(id,level_ref,seed,status,rating_status,settled_at) VALUES($1,'signal-01','1','finished','rated',$2)").bind(insert).bind(f.clock.now()).execute(&mut *tx).await.unwrap();
    assert!(tx.commit().await.is_err());
    assert!(
        sqlx::query("DELETE FROM duel_reward_policy")
            .execute(&f.worker.pool)
            .await
            .is_err()
    );
    f.close().await;
}

#[tokio::test]
async fn concurrent_fifth_result_review_retry_and_lease_failure_are_atomic() {
    let f = Fixture::at_version(Some(202610030024)).await;
    let a = user(&f).await;
    let b = user(&f).await;
    activate(&f).await;
    let source = pack(&f).await;
    for _ in 0..4 {
        let id = fixture_duel(&f, a, b, false, false, None, Some(&source)).await;
        settle(&f, id).await;
    }
    let left = fixture_duel(&f, a, b, false, false, None, Some(&source)).await;
    let right = fixture_duel(&f, a, b, false, false, None, Some(&source)).await;
    f.enqueue("duel.settle", json!({"duelId":left})).await;
    f.enqueue("duel.settle", json!({"duelId":right})).await;
    let first = f.worker.claim().await.unwrap().unwrap();
    let second = f.worker.claim().await.unwrap().unwrap();
    let (x, y) = tokio::join!(f.worker.dispatch(&first), f.worker.dispatch(&second));
    x.unwrap();
    y.unwrap();
    f.worker.finish(&first, Ok(())).await.unwrap();
    f.worker.finish(&second, Ok(())).await.unwrap();
    assert_eq!(xp(&f, a).await, 700);
    assert_eq!(xp(&f, b).await, 550);
    let ordinals: Vec<i64> = sqlx::query_scalar(
        "SELECT daily_ordinal FROM duel_reward_events WHERE user_id=$1 ORDER BY daily_ordinal",
    )
    .bind(a)
    .fetch_all(&f.worker.pool)
    .await
    .unwrap();
    assert_eq!(ordinals, vec![1, 2, 3, 4, 5, 6]);
    f.worker.dispatch(&first).await.unwrap();
    f.worker.dispatch(&second).await.unwrap();
    assert_eq!(xp(&f, a).await, 700);
    let held = fixture_duel(&f, a, b, false, false, None, Some(&source)).await;
    sqlx::query("UPDATE duels SET review_required=true,rating_status='review' WHERE id=$1")
        .bind(held)
        .execute(&f.worker.pool)
        .await
        .unwrap();
    f.enqueue("duel.settle", json!({"duelId":held})).await;
    let job = f.worker.claim().await.unwrap().unwrap();
    assert!(matches!(
        f.worker.dispatch(&job).await,
        Err(JobError::Invalid)
    ));
    assert_eq!(
        sqlx::query_scalar::<_, i64>("SELECT count(*) FROM duel_reward_events WHERE duel_id=$1")
            .bind(held)
            .fetch_one(&f.worker.pool)
            .await
            .unwrap(),
        0
    );
    sqlx::query("UPDATE duels SET review_required=false,rating_status='pending' WHERE id=$1")
        .bind(held)
        .execute(&f.worker.pool)
        .await
        .unwrap();
    let stale = cogore_worker::Job {
        lease: Uuid::now_v7(),
        id: job.id,
        kind: job.kind.clone(),
        payload: job.payload.clone(),
        attempt: job.attempt,
        max_attempts: job.max_attempts,
    };
    assert!(matches!(
        f.worker.dispatch(&stale).await,
        Err(JobError::LeaseLost)
    ));
    assert_eq!(
        sqlx::query_scalar::<_, i64>("SELECT count(*) FROM duel_reward_events WHERE duel_id=$1")
            .bind(held)
            .fetch_one(&f.worker.pool)
            .await
            .unwrap(),
        0
    );
    f.worker.dispatch(&job).await.unwrap();
    f.worker.finish(&job, Ok(())).await.unwrap();
    assert_eq!(xp(&f, a).await, 700);
    assert_eq!(
        sqlx::query_scalar::<_, i32>("SELECT games FROM ratings WHERE user_id=$1")
            .bind(a)
            .fetch_one(&f.worker.pool)
            .await
            .unwrap(),
        7
    );
    close(f, source.1).await;
}

#[tokio::test]
async fn locked_settlement_uses_the_new_utc_date_and_rolls_back_on_final_write_failure() {
    let f = Fixture::at_version(Some(202610030024)).await;
    let a = user(&f).await;
    let b = user(&f).await;
    let activation = activate(&f).await;
    let source = pack(&f).await;
    let midnight = activation
        .date()
        .next_day()
        .unwrap()
        .midnight()
        .assume_utc();
    f.clock
        .advance(midnight.unix_timestamp() - 1 - f.clock.unix_seconds());
    let id = fixture_duel(&f, a, b, false, false, None, Some(&source)).await;
    f.enqueue("duel.settle", json!({"duelId":id})).await;
    let job = f.worker.claim().await.unwrap().unwrap();
    let mut lock = f.worker.pool.begin().await.unwrap();
    sqlx::query("SELECT id FROM users WHERE id=$1 FOR UPDATE")
        .bind(a.min(b))
        .execute(&mut *lock)
        .await
        .unwrap();
    let task = tokio::spawn({
        let w = f.worker.clone();
        let id = job.id;
        let lease = job.lease;
        let payload = job.payload.clone();
        async move {
            w.dispatch(&cogore_worker::Job {
                id,
                lease,
                payload,
                kind: "duel.settle".into(),
                attempt: 1,
                max_attempts: 4,
            })
            .await
        }
    });
    let mut waiting = false;
    for _ in 0..100 {
        waiting=sqlx::query_scalar("SELECT EXISTS(SELECT 1 FROM pg_stat_activity WHERE datname=current_database() AND wait_event_type='Lock' AND query LIKE '%FOR NO KEY UPDATE%')")
            .fetch_one(&f.worker.pool).await.unwrap();
        if waiting {
            break;
        }
        tokio::time::sleep(std::time::Duration::from_millis(10)).await;
    }
    assert!(waiting);
    f.clock.advance(1);
    lock.commit().await.unwrap();
    task.await.unwrap().unwrap();
    f.worker.finish(&job, Ok(())).await.unwrap();
    let row = sqlx::query(
        "SELECT settled_at,utc_date FROM duel_reward_events WHERE duel_id=$1 AND user_id=$2",
    )
    .bind(id)
    .bind(a)
    .fetch_one(&f.worker.pool)
    .await
    .unwrap();
    assert_eq!(row.get::<time::OffsetDateTime, _>("settled_at"), midnight);
    assert_eq!(row.get::<time::Date, _>("utc_date"), midnight.date());
    let broken = fixture_duel(&f, a, b, false, false, None, Some(&source)).await;
    sqlx::raw_sql("CREATE FUNCTION fail_duel_settlement_test() RETURNS trigger LANGUAGE plpgsql AS $$ BEGIN IF NEW.rating_status='rated' THEN RAISE EXCEPTION 'fixture final write'; END IF; RETURN NEW; END $$; CREATE TRIGGER fail_duel_settlement_test BEFORE UPDATE ON duels FOR EACH ROW EXECUTE FUNCTION fail_duel_settlement_test();")
        .execute(&f.worker.pool).await.unwrap();
    f.enqueue("duel.settle", json!({"duelId":broken})).await;
    let retry = f.worker.claim().await.unwrap().unwrap();
    assert!(f.worker.dispatch(&retry).await.is_err());
    assert_eq!(xp(&f, a).await, 540);
    assert_eq!(
        sqlx::query_scalar::<_, i64>("SELECT count(*) FROM duel_reward_events WHERE duel_id=$1")
            .bind(broken)
            .fetch_one(&f.worker.pool)
            .await
            .unwrap(),
        0
    );
    assert_eq!(
        sqlx::query_scalar::<_, i32>("SELECT games FROM ratings WHERE user_id=$1")
            .bind(a)
            .fetch_one(&f.worker.pool)
            .await
            .unwrap(),
        1
    );
    sqlx::raw_sql("DROP TRIGGER fail_duel_settlement_test ON duels; DROP FUNCTION fail_duel_settlement_test();").execute(&f.worker.pool).await.unwrap();
    f.worker.dispatch(&retry).await.unwrap();
    f.worker.finish(&retry, Ok(())).await.unwrap();
    assert_eq!(xp(&f, a).await, 580);
    close(f, source.1).await;
}

#[tokio::test]
async fn policy_upper_bound_waits_for_old_rated_writer_and_old_snapshot_fails_closed() {
    let f = Fixture::at_version(Some(202610030024)).await;
    let a = user(&f).await;
    let b = user(&f).await;
    let id = fixture_duel(&f, a, b, false, false, None, None).await;
    let mut old = f.worker.pool.begin().await.unwrap();
    sqlx::query("UPDATE duels SET rating_status='rated' WHERE id=$1")
        .bind(id)
        .execute(&mut *old)
        .await
        .unwrap();
    let mut snapshot = f.worker.pool.begin().await.unwrap();
    sqlx::query("SET TRANSACTION ISOLATION LEVEL REPEATABLE READ")
        .execute(&mut *snapshot)
        .await
        .unwrap();
    sqlx::query("SELECT count(*) FROM users")
        .execute(&mut *snapshot)
        .await
        .unwrap();
    let apply = tokio::spawn({
        let pool = f.worker.pool.clone();
        async move { cogore_db::migrate(&pool).await }
    });
    let mut waiting = false;
    for _ in 0..100 {
        waiting=sqlx::query_scalar("SELECT EXISTS(SELECT 1 FROM pg_stat_activity WHERE datname=current_database() AND wait_event_type='Lock' AND query LIKE '%duel_reward_policy%')")
            .fetch_one(&f.worker.pool).await.unwrap();
        if waiting {
            break;
        }
        tokio::time::sleep(std::time::Duration::from_millis(10)).await;
    }
    assert!(waiting);
    let committed_before: time::OffsetDateTime = sqlx::query_scalar("SELECT clock_timestamp()")
        .fetch_one(&mut *old)
        .await
        .unwrap();
    old.commit().await.unwrap();
    apply.await.unwrap().unwrap();
    let activation: time::OffsetDateTime =
        sqlx::query_scalar("SELECT activated_at FROM duel_reward_policy")
            .fetch_one(&f.worker.pool)
            .await
            .unwrap();
    assert!(activation >= committed_before);
    assert!(
        sqlx::query_scalar::<_, Option<time::OffsetDateTime>>(
            "SELECT settled_at FROM duels WHERE id=$1"
        )
        .bind(id)
        .fetch_one(&f.worker.pool)
        .await
        .unwrap()
        .is_none()
    );
    let new = Uuid::now_v7();
    sqlx::query("INSERT INTO duels(id,level_ref,seed,status,rating_status,settled_at) VALUES($1,'signal-01','1','finished','rated',$2)")
        .bind(new).bind(activation+Duration::seconds(1)).execute(&mut *snapshot).await.unwrap();
    let error = snapshot.commit().await.unwrap_err();
    assert_eq!(
        error.as_database_error().and_then(|e| e.constraint()),
        Some("duel_reward_policy_required")
    );
    f.close().await;
}

#[tokio::test]
async fn peer_deletion_keeps_the_survivors_ordinal_and_account_deletion_clears_private_evidence() {
    let f = Fixture::at_version(Some(202610030024)).await;
    let a = user(&f).await;
    let b = user(&f).await;
    let c = user(&f).await;
    activate(&f).await;
    let source = pack(&f).await;
    let id = fixture_duel(&f, a, b, false, false, None, Some(&source)).await;
    settle(&f, id).await;
    let before: serde_json::Value = sqlx::query_scalar("SELECT to_jsonb(e)-'opponent_id' FROM duel_reward_events e WHERE duel_id=$1 AND user_id=$2")
        .bind(id).bind(a).fetch_one(&f.worker.pool).await.unwrap();
    let now = f.clock.now();
    let requested = now - Duration::days(7);
    for user in [b, a] {
        sqlx::query("UPDATE users SET deleted_at=$2 WHERE id=$1")
            .bind(user)
            .bind(requested)
            .execute(&f.worker.pool)
            .await
            .unwrap();
        assert!(
            cogore_db::delete_account_if_due(&f.worker.pool, user, requested.unix_timestamp(), now)
                .await
                .unwrap()
        );
        assert_eq!(
            sqlx::query_scalar::<_, i64>(
                "SELECT count(*) FROM duel_reward_events WHERE user_id=$1"
            )
            .bind(user)
            .fetch_one(&f.worker.pool)
            .await
            .unwrap(),
            0
        );
        assert_eq!(
            sqlx::query_scalar::<_, i64>(
                "SELECT count(*) FROM duel_reward_activation WHERE user_id=$1"
            )
            .bind(user)
            .fetch_one(&f.worker.pool)
            .await
            .unwrap(),
            0
        );
        if user == b {
            let row = sqlx::query("SELECT to_jsonb(e)-'opponent_id' AS evidence,opponent_id FROM duel_reward_events e WHERE duel_id=$1 AND user_id=$2")
                .bind(id).bind(a).fetch_one(&f.worker.pool).await.unwrap();
            assert_eq!(row.get::<serde_json::Value, _>("evidence"), before);
            assert_eq!(row.get::<Option<Uuid>, _>("opponent_id"), None);
            let next = fixture_duel(&f, a, c, false, false, None, Some(&source)).await;
            settle(&f, next).await;
            assert_eq!(
                sqlx::query_scalar::<_, i64>(
                    "SELECT daily_ordinal FROM duel_reward_events WHERE duel_id=$1 AND user_id=$2"
                )
                .bind(next)
                .bind(a)
                .fetch_one(&f.worker.pool)
                .await
                .unwrap(),
                2
            );
            assert_eq!(xp(&f, a).await, 580);
        }
    }
    let row = sqlx::query(
        "SELECT daily_ordinal,xp_delta,opponent_id FROM duel_reward_events WHERE user_id=$1",
    )
    .bind(c)
    .fetch_one(&f.worker.pool)
    .await
    .unwrap();
    assert_eq!(row.get::<i64, _>("daily_ordinal"), 1);
    assert_eq!(row.get::<i16, _>("xp_delta"), 10);
    assert_eq!(row.get::<Option<Uuid>, _>("opponent_id"), None);
    assert_eq!(
        sqlx::query_scalar::<_, i64>("SELECT count(*) FROM duels")
            .fetch_one(&f.worker.pool)
            .await
            .unwrap(),
        2
    );
    close(f, source.1).await;
}
