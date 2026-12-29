use super::leaderboards::{PackFile, user};
use super::notice_history::locked;
use super::*;
fn payload(pack: &PackFile, runs: &[Uuid]) -> serde_json::Value {
    json!({"type":"runs","sourceVersion":pack.pack.content_version,"simVersion":pack.pack.sim_version,"level":"signal-01","runs":runs})
}
async fn evaluate(f: &Fixture, pack: &PackFile, ids: &[Uuid]) {
    let worker = pack.worker(f);
    worker.set_leaderboard_source_version().await.unwrap();
    f.enqueue("runs.reverify", payload(pack, ids)).await;
    assert!(worker.run_once().await.unwrap());
}
async fn source(f: &Fixture, run: Uuid) -> serde_json::Value {
    sqlx::query_scalar("SELECT to_jsonb(r) FROM runs r WHERE id=$1")
        .bind(run)
        .fetch_one(&f.worker.pool)
        .await
        .unwrap()
}
/// A verified fixture pass. Its acceptance also queues a friend record notice job.
/// These tests cover only reverify, so close that job: the worker then claims only
/// the jobs of the test.
async fn run(
    f: &Fixture,
    pack: &cogore_content::CorePack,
    user: Uuid,
    version: Option<&str>,
    created: time::OffsetDateTime,
) -> Uuid {
    let id = super::leaderboards::run(f, pack, user, version, created).await;
    close_notices(f).await;
    id
}
async fn close_notices(f: &Fixture) {
    sqlx::query(
        "UPDATE jobs SET status='done' WHERE kind='notice.record.source' AND status='pending'",
    )
    .execute(&f.worker.pool)
    .await
    .unwrap();
}
/// Run and evaluation writes need the notice history in the same transaction
/// (at most 64 changed rows in one group).
async fn accept(f: &Fixture, mut tx: sqlx::Transaction<'static, sqlx::Postgres>) {
    cogore_db::notice_history::finalize(&mut tx, f.clock.now())
        .await
        .unwrap();
    tx.commit().await.unwrap();
}
async fn status(f: &Fixture, id: Uuid, version: &str) -> String {
    sqlx::query_scalar("SELECT status FROM run_evaluations WHERE run_id=$1 AND content_version=$2")
        .bind(id)
        .bind(version)
        .fetch_one(&f.worker.pool)
        .await
        .unwrap()
}
#[tokio::test]
async fn current_native_pass_fail_and_invalid_preserve_the_complete_source_and_history() {
    let f = Fixture::new().await;
    let a = PackFile::new("eval-pass");
    let u = user(&f, 10).await;
    let id = run(&f, &a.pack, u, Some("historical"), f.clock.now()).await;
    let mut tx = locked(&f, &[u]).await;
    sqlx::query("UPDATE runs SET sim_version='0.9.0',answer='null',lab='null' WHERE id=$1")
        .bind(id)
        .execute(&mut *tx)
        .await
        .unwrap();
    accept(&f, tx).await;
    let original = source(&f, id).await;
    evaluate(&f, &a, &[id]).await;
    assert_eq!(status(&f, id, "eval-pass").await, "pass");
    let hash: Vec<u8> =
        sqlx::query_scalar("SELECT input_hash FROM run_evaluations WHERE run_id=$1")
            .bind(id)
            .fetch_one(&f.worker.pool)
            .await
            .unwrap();
    assert_eq!(hash.len(), 32);
    let mut b = PackFile::new("eval-fail");
    let value = &mut b.pack.levels.get_mut("signal-01").unwrap().spec;
    let mut spec = json!(value);
    spec["targets"][0]["max"] = json!(0);
    *value = serde_json::from_value(spec).unwrap();
    std::fs::write(&b.path, serde_json::to_vec(&b.pack).unwrap()).unwrap();
    evaluate(&f, &b, &[id]).await;
    assert_eq!(status(&f, id, "eval-fail").await, "fail");
    let count: i64 = sqlx::query_scalar(
        "SELECT count(*) FROM campaign_run_results('signal-01',$1,$2,'eval-fail')",
    )
    .bind(b.pack.levels["signal-01"].spec.seed.to_string())
    .bind(&b.pack.sim_version)
    .fetch_one(&f.worker.pool)
    .await
    .unwrap();
    assert_eq!(
        count, 0,
        "An old passing result cannot retain current solution access"
    );
    let bad = run(&f, &a.pack, u, Some("historical"), f.clock.now()).await;
    sqlx::query("UPDATE runs SET board=jsonb_set(board,'{parts,0,id}','\"bad/id\"') WHERE id=$1")
        .bind(bad)
        .execute(&f.worker.pool)
        .await
        .unwrap();
    evaluate(&f, &a, &[bad]).await;
    assert_eq!(status(&f, bad, "eval-pass").await, "invalid");
    assert_eq!(source(&f, id).await, original);
    assert_eq!(
        sqlx::query_scalar::<_, i64>("SELECT xp FROM users WHERE id=$1")
            .bind(u)
            .fetch_one(&f.worker.pool)
            .await
            .unwrap(),
        0
    );
    for table in [
        "progress",
        "daily_results",
        "ratings",
        "verified_level_bests",
    ] {
        assert_eq!(
            sqlx::query_scalar::<_, i64>(sqlx::AssertSqlSafe(format!(
                "SELECT count(*) FROM {table}"
            )))
            .fetch_one(&f.worker.pool)
            .await
            .unwrap(),
            0
        );
    }
    assert_eq!(
        sqlx::query_scalar::<_, i64>("SELECT count(*) FROM runs")
            .fetch_one(&f.worker.pool)
            .await
            .unwrap(),
        2
    );
    f.close().await;
}
#[tokio::test]
async fn private_boards_retry_missing_storage_and_reject_invalid_or_unbounded_data() {
    let f = Fixture::new().await;
    let pack = PackFile::new("eval-storage");
    let u = user(&f, 10).await;
    let id = run(&f, &pack.pack, u, Some("historical"), f.clock.now()).await;
    let board = source(&f, id).await["board"].clone();
    let key = format!("test/{}/board.json.zst", f.database);
    sqlx::query("UPDATE runs SET board=NULL,board_key=$2 WHERE id=$1")
        .bind(id)
        .bind(&key)
        .execute(&f.worker.pool)
        .await
        .unwrap();
    let worker = pack.worker(&f);
    worker.set_leaderboard_source_version().await.unwrap();
    let jobid = f.enqueue("runs.reverify", payload(&pack, &[id])).await;
    assert!(worker.run_once().await.unwrap());
    assert_eq!(f.status(jobid).await, "pending");
    assert_eq!(
        sqlx::query_scalar::<_, i64>("SELECT count(*) FROM run_evaluations")
            .fetch_one(&f.worker.pool)
            .await
            .unwrap(),
        0
    );
    let bytes =
        zstd::stream::encode_all(serde_json::to_vec(&board).unwrap().as_slice(), 1).unwrap();
    f.store
        .put(&Path::from(key.clone()), bytes.into())
        .await
        .unwrap();
    f.clock.advance(600);
    assert!(worker.run_once().await.unwrap());
    assert_eq!(status(&f, id, "eval-storage").await, "pass");
    let bad = run(&f, &pack.pack, u, Some("historical"), f.clock.now()).await;
    let bomb = format!("test/{}/bomb.zst", f.database);
    f.store
        .put(
            &Path::from(bomb.clone()),
            zstd::stream::encode_all(vec![b' '; 256 * 1024 + 1].as_slice(), 1)
                .unwrap()
                .into(),
        )
        .await
        .unwrap();
    sqlx::query("UPDATE runs SET board=NULL,board_key=$2 WHERE id=$1")
        .bind(bad)
        .bind(&bomb)
        .execute(&f.worker.pool)
        .await
        .unwrap();
    f.enqueue("runs.reverify", payload(&pack, &[bad])).await;
    worker.run_once().await.unwrap();
    assert_eq!(status(&f, bad, "eval-storage").await, "invalid");
    for key in [key, bomb] {
        f.store.delete(&Path::from(key)).await.unwrap();
    }
    f.close().await;
}
#[tokio::test]
async fn selection_is_one_best_run_per_account_then_exactly_one_thousand_with_stable_ties() {
    let f = Fixture::new().await;
    let pack = PackFile::new("eval-selection");
    let worker = pack.worker(&f);
    worker.set_leaderboard_source_version().await.unwrap();
    let u = user(&f, 1).await;
    let base = run(&f, &pack.pack, u, Some("history"), f.clock.now()).await;
    // Native report is the same for every fixture account. IDs are stable tie keys.
    sqlx::query("INSERT INTO users(id,handle,created_at) SELECT lpad(to_hex(n),32,'0')::uuid,'entry-'||n,$1 FROM generate_series(2,1005) n").bind(f.clock.now()).execute(&f.worker.pool).await.unwrap();
    for first in (2..=1005).step_by(64) {
        let last = (first + 63).min(1005);
        let users: Vec<Uuid> = (first..=last).map(|n| Uuid::from_u128(n as u128)).collect();
        let mut tx = locked(&f, &users).await;
        sqlx::query("INSERT INTO runs(id,user_id,level_ref,mode,board_hash,board,seed,sim_version,report,client_report,score,verified,duration_ms,created_at,content_version) SELECT lpad(to_hex(n+10000),32,'0')::uuid,lpad(to_hex(n),32,'0')::uuid,level_ref,mode,board_hash,board,seed,sim_version,report,client_report,score,verified,duration_ms,created_at,content_version FROM runs CROSS JOIN generate_series($2::int,$3::int) n WHERE id=$1").bind(base).bind(first).bind(last).execute(&mut *tx).await.unwrap();
        accept(&f, tx).await;
    }
    close_notices(&f).await;
    let other = run(
        &f,
        &pack.pack,
        u,
        Some("history"),
        f.clock.now() + Duration::seconds(1),
    )
    .await;
    let daily = run(
        &f,
        &pack.pack,
        u,
        Some("history"),
        f.clock.now() - Duration::seconds(1),
    )
    .await;
    let mut tx = locked(&f, &[u]).await;
    sqlx::query("UPDATE runs SET mode='daily',score=999999 WHERE id=$1")
        .bind(daily)
        .execute(&mut *tx)
        .await
        .unwrap();
    accept(&f, tx).await;
    f.enqueue("runs.reverify",json!({"type":"scan","sourceVersion":pack.pack.content_version,"simVersion":pack.pack.sim_version})).await;
    let job = worker.claim().await.unwrap().unwrap();
    worker.dispatch(&job).await.unwrap();
    worker.dispatch(&job).await.unwrap();
    let pages:Vec<serde_json::Value>=sqlx::query_scalar("SELECT payload FROM jobs WHERE kind='runs.reverify' AND payload->>'type'='runs' ORDER BY (payload->'runs'->>0)::uuid").fetch_all(&f.worker.pool).await.unwrap();
    assert_eq!(pages.len(), 125);
    assert!(
        pages
            .iter()
            .all(|p| p["runs"].as_array().unwrap().len() <= 8)
    );
    let ids: std::collections::BTreeSet<Uuid> = pages
        .iter()
        .flat_map(|p| p["runs"].as_array().unwrap())
        .map(|id| Uuid::parse_str(id.as_str().unwrap()).unwrap())
        .collect();
    assert_eq!(ids.len(), 1000);
    assert!(ids.contains(&base));
    assert!(!ids.contains(&other));
    assert!(!ids.contains(&daily));
    assert!(ids.contains(&Uuid::from_u128(11000)));
    assert!(!ids.contains(&Uuid::from_u128(11001)));
    worker.finish(&job, Ok(())).await.unwrap();
    f.close().await;
}
#[tokio::test]
async fn major_deployment_command_queues_once_and_rejects_invalid_or_downgrade_boundaries() {
    let f = Fixture::new().await;
    let pack = PackFile::new("major-target");
    let worker = pack.worker(&f);
    worker.set_leaderboard_source_version().await.unwrap();
    assert_eq!(
        sqlx::query_scalar::<_, i64>("SELECT count(*) FROM jobs WHERE kind='runs.reverify'")
            .fetch_one(&f.worker.pool)
            .await
            .unwrap(),
        0
    );
    sqlx::query("UPDATE feature_flags SET value='\"0.99.99\"' WHERE key='leaderboard.sim_version'")
        .execute(&f.worker.pool)
        .await
        .unwrap();
    let url = std::env::var("TEST_DATABASE_URL").unwrap_or_else(|_| {
        "postgres://cogore:local-development-only@127.0.0.1:55432/cogore".into()
    });
    let output = tokio::process::Command::new(env!("CARGO_BIN_EXE_cogore-worker"))
        .arg("--set-leaderboard-source-version")
        .env_clear()
        .env("APP_ENV", "dev")
        .env(
            "DATABASE_URL",
            format!("{}/{}", url.rsplit_once('/').unwrap().0, f.database),
        )
        .env("CONTENT_PACK_PATH", &pack.path)
        .output()
        .await
        .unwrap();
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    worker.set_leaderboard_source_version().await.unwrap();
    assert_eq!(
        sqlx::query_scalar::<_, i64>("SELECT count(*) FROM jobs WHERE kind='runs.reverify'")
            .fetch_one(&f.worker.pool)
            .await
            .unwrap(),
        1
    );
    for old in ["2.0.0", "1.0", "1.0.0-beta", "01.0.0"] {
        sqlx::query("UPDATE feature_flags SET value=$1 WHERE key='leaderboard.sim_version'")
            .bind(json!(old))
            .execute(&f.worker.pool)
            .await
            .unwrap();
        assert!(worker.set_leaderboard_source_version().await.is_err());
        assert!(worker.schedule_leaderboards().await.is_err());
    }
    f.close().await;
}
#[tokio::test]
async fn lost_reply_repeat_two_claims_and_duplicate_jobs_write_only_one_evaluation() {
    let f = Fixture::new().await;
    let pack = PackFile::new("repeat-target");
    let worker = pack.worker(&f);
    worker.set_leaderboard_source_version().await.unwrap();
    let u = user(&f, 1).await;
    let id = run(&f, &pack.pack, u, Some("historical"), f.clock.now()).await;
    f.enqueue("runs.reverify", payload(&pack, &[id])).await;
    let (a, b) = tokio::join!(worker.claim(), worker.claim());
    let claims: Vec<_> = [a.unwrap(), b.unwrap()].into_iter().flatten().collect();
    assert_eq!(claims.len(), 1);
    let first = &claims[0];
    worker.dispatch(first).await.unwrap();
    let before: serde_json::Value = sqlx::query_scalar("SELECT to_jsonb(e) FROM run_evaluations e")
        .fetch_one(&f.worker.pool)
        .await
        .unwrap();
    worker.dispatch(first).await.unwrap();
    worker.finish(first, Ok(())).await.unwrap();
    for _ in 0..2 {
        f.enqueue("runs.reverify", payload(&pack, &[id])).await;
    }
    let (a, b) = tokio::join!(worker.run_once(), worker.run_once());
    assert!(a.unwrap() && b.unwrap());
    assert_eq!(
        sqlx::query_scalar::<_, serde_json::Value>("SELECT to_jsonb(e) FROM run_evaluations e")
            .fetch_one(&f.worker.pool)
            .await
            .unwrap(),
        before
    );
    assert_eq!(
        sqlx::query_scalar::<_, i64>("SELECT count(*) FROM run_evaluations")
            .fetch_one(&f.worker.pool)
            .await
            .unwrap(),
        1
    );
    let other = run(&f, &pack.pack, u, Some("historical"), f.clock.now()).await;
    for _ in 0..2 {
        f.enqueue("runs.reverify", payload(&pack, &[other])).await;
    }
    let a_ready = Arc::new(tokio::sync::Notify::new());
    let b_ready = Arc::new(tokio::sync::Notify::new());
    let release = Arc::new(tokio::sync::Semaphore::new(0));
    let a_worker = worker
        .clone()
        .with_reverify_write_gate(a_ready.clone(), release.clone());
    let b_worker = worker
        .clone()
        .with_reverify_write_gate(b_ready.clone(), release.clone());
    let a = tokio::spawn(async move { a_worker.run_once().await });
    let b = tokio::spawn(async move { b_worker.run_once().await });
    tokio::time::timeout(std::time::Duration::from_secs(30), async {
        tokio::join!(a_ready.notified(), b_ready.notified());
    })
    .await
    .unwrap();
    release.add_permits(2);
    assert!(a.await.unwrap().unwrap());
    assert!(b.await.unwrap().unwrap());
    assert_eq!(
        sqlx::query_scalar::<_, i64>("SELECT count(*) FROM run_evaluations WHERE run_id=$1")
            .bind(other)
            .fetch_one(&f.worker.pool)
            .await
            .unwrap(),
        1
    );
    f.close().await;
}
#[tokio::test]
async fn expired_lease_or_changed_deployment_cannot_publish_after_native_work() {
    for change_version in [false, true] {
        let f = Fixture::new().await;
        let pack = PackFile::new("race-target");
        let worker = pack.worker(&f);
        worker.set_leaderboard_source_version().await.unwrap();
        let u = user(&f, 1).await;
        let id = run(&f, &pack.pack, u, Some("historical"), f.clock.now()).await;
        f.enqueue("runs.reverify", payload(&pack, &[id])).await;
        let job = worker.claim().await.unwrap().unwrap();
        let ready = Arc::new(tokio::sync::Notify::new());
        let release = Arc::new(tokio::sync::Semaphore::new(0));
        let paused = worker
            .clone()
            .with_reverify_write_gate(ready.clone(), release.clone());
        let task = tokio::spawn(async move { paused.dispatch(&job).await });
        tokio::time::timeout(std::time::Duration::from_secs(30), ready.notified())
            .await
            .unwrap();
        if change_version {
            PackFile::new("new-deployment")
                .worker(&f)
                .set_leaderboard_source_version()
                .await
                .unwrap();
        } else {
            f.clock.advance(61);
        }
        release.add_permits(1);
        let result = task.await.unwrap();
        assert!(if change_version {
            matches!(result, Err(JobError::SourceChanged))
        } else {
            matches!(result, Err(JobError::LeaseLost))
        });
        assert_eq!(
            sqlx::query_scalar::<_, i64>("SELECT count(*) FROM run_evaluations")
                .fetch_one(&f.worker.pool)
                .await
                .unwrap(),
            0
        );
        f.close().await;
    }
}

#[tokio::test]
async fn exact_target_rows_override_source_pass_and_sql_rejects_incomplete_evaluations() {
    let f = Fixture::new().await;
    let pack = PackFile::new("exact-target");
    let u = user(&f, 1).await;
    let id = run(&f, &pack.pack, u, Some("exact-target"), f.clock.now()).await;
    let report = source(&f, id).await["report"].clone();
    async fn count(f: &Fixture, pack: &PackFile) -> i64 {
        sqlx::query_scalar("SELECT count(*) FROM campaign_run_results('signal-01',$1,$2,$3)")
            .bind(pack.pack.levels["signal-01"].spec.seed.to_string())
            .bind(&pack.pack.sim_version)
            .bind(&pack.pack.content_version)
            .fetch_one(&f.worker.pool)
            .await
            .unwrap()
    }
    assert_eq!(count(&f, &pack).await, 1);
    for (sim, content) in [("other-sim", "exact-target"), ("1.0.0", "other-content")] {
        let mut tx = locked(&f, &[u]).await;
        sqlx::query("INSERT INTO run_evaluations(run_id,sim_version,content_version,status,invalid_reason,evaluated_at) VALUES($1,$2,$3,'invalid','invalid_input',$4)").bind(id).bind(sim).bind(content).bind(f.clock.now()).execute(&mut *tx).await.unwrap();
        accept(&f, tx).await;
        assert_eq!(
            count(&f, &pack).await,
            1,
            "A stale evaluation cannot replace the exact source"
        );
    }
    let mut failed = report.clone();
    failed["pass"] = json!(false);
    let mut tx = locked(&f, &[u]).await;
    sqlx::query("INSERT INTO run_evaluations(run_id,sim_version,content_version,status,report,input_hash,evaluated_at) VALUES($1,$2,$3,'fail',$4,$5,$6)").bind(id).bind(&pack.pack.sim_version).bind(&pack.pack.content_version).bind(&failed).bind(vec![0u8;32]).bind(f.clock.now()).execute(&mut *tx).await.unwrap();
    accept(&f, tx).await;
    assert_eq!(
        count(&f, &pack).await,
        0,
        "A current fail overrides the original current pass"
    );
    let mut tx = locked(&f, &[u]).await;
    sqlx::query("UPDATE run_evaluations SET status='invalid',report=NULL,input_hash=NULL,invalid_reason='invalid_input' WHERE run_id=$1 AND sim_version=$2 AND content_version=$3").bind(id).bind(&pack.pack.sim_version).bind(&pack.pack.content_version).execute(&mut *tx).await.unwrap();
    accept(&f, tx).await;
    assert_eq!(count(&f, &pack).await, 0);
    for (status, report, hash, reason) in [
        ("invalid", None, None, None),
        ("pass", Some(report.clone()), None, None),
        ("pass", Some(report.clone()), Some(vec![0u8; 31]), None),
        ("pass", Some(json!({})), Some(vec![0u8; 32]), None),
        ("pass", Some(failed), Some(vec![0u8; 32]), None),
        ("invalid", Some(report), None, Some("invalid_input")),
    ] {
        // The statement itself must fail, not the notice check at commit.
        let mut tx = locked(&f, &[u]).await;
        assert!(sqlx::query("INSERT INTO run_evaluations(run_id,sim_version,content_version,status,report,input_hash,invalid_reason,evaluated_at) VALUES($1,$2,'invalid-row',$3,$4,$5,$6,$7)").bind(id).bind(&pack.pack.sim_version).bind(status).bind(report).bind(hash).bind(reason).bind(f.clock.now()).execute(&mut *tx).await.is_err());
        tx.rollback().await.unwrap();
    }
    f.close().await;
}

#[tokio::test]
async fn snapshot_ranks_use_only_a_passing_current_evaluation_and_keep_source_privacy() {
    let f = Fixture::new().await;
    let pack = PackFile::new("rank-evaluation");
    let worker = pack.worker(&f);
    let u = user(&f, 1).await;
    let id = run(&f, &pack.pack, u, Some("historical"), f.clock.now()).await;
    evaluate(&f, &pack, &[id]).await;
    worker.schedule_leaderboards().await.unwrap();
    worker.run_once().await.unwrap();
    assert_eq!(
        sqlx::query_scalar::<_, Uuid>(
            "SELECT run_id FROM leaderboard_snapshot_entries WHERE scope='level:signal-01:cost'"
        )
        .fetch_one(&f.worker.pool)
        .await
        .unwrap(),
        id
    );
    sqlx::query("UPDATE users SET show_on_leaderboards=false WHERE id=$1")
        .bind(u)
        .execute(&f.worker.pool)
        .await
        .unwrap();
    f.enqueue(
        "lb.snapshot",
        json!({"sourceVersion":pack.pack.content_version}),
    )
    .await;
    worker.run_once().await.unwrap();
    assert_eq!(
        sqlx::query_scalar::<_, i64>("SELECT count(*) FROM leaderboard_snapshot_entries")
            .fetch_one(&f.worker.pool)
            .await
            .unwrap(),
        0
    );
    sqlx::query("UPDATE users SET show_on_leaderboards=true WHERE id=$1")
        .bind(u)
        .execute(&f.worker.pool)
        .await
        .unwrap();
    let mut tx = locked(&f, &[u]).await;
    sqlx::query("UPDATE run_evaluations SET status='fail',report=jsonb_set(report,'{pass}','false') WHERE run_id=$1").bind(id).execute(&mut *tx).await.unwrap();
    accept(&f, tx).await;
    f.enqueue(
        "lb.snapshot",
        json!({"sourceVersion":pack.pack.content_version}),
    )
    .await;
    worker.run_once().await.unwrap();
    assert_eq!(
        sqlx::query_scalar::<_, i64>("SELECT count(*) FROM leaderboard_snapshot_entries")
            .fetch_one(&f.worker.pool)
            .await
            .unwrap(),
        0
    );
    // Old simulator workers cannot rebuild snapshots, even with the same content ID.
    sqlx::query("UPDATE feature_flags SET value='\"2.0.0\"' WHERE key='leaderboard.sim_version'")
        .execute(&f.worker.pool)
        .await
        .unwrap();
    f.enqueue(
        "lb.snapshot",
        json!({"sourceVersion":pack.pack.content_version}),
    )
    .await;
    let job = worker.claim().await.unwrap().unwrap();
    assert!(matches!(
        worker.dispatch(&job).await,
        Err(JobError::SourceChanged)
    ));
    let mut redis = redis::Client::open(
        std::env::var("TEST_REDIS_URL").unwrap_or_else(|_| "redis://127.0.0.1:56379".into()),
    )
    .unwrap()
    .get_multiplexed_async_connection()
    .await
    .unwrap();
    use redis::AsyncCommands;
    let keys: Vec<String> = redis.keys(format!("{}:lb:*", f.database)).await.unwrap();
    if !keys.is_empty() {
        let _: i64 = redis.del(keys).await.unwrap();
    }
    f.close().await;
}
