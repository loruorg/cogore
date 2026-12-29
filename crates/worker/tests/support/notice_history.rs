//! Real SQLx migration and commit-order laws. Stored reports here are trusted
//! prior-state fixtures. Native HTTP/browser cases prove the gameplay path.
use super::*;
use cogore_db::notice_history;
use sqlx::{PgConnection, Postgres, Transaction};
use time::OffsetDateTime;

pub(super) async fn account(f: &Fixture) -> Uuid {
    let user = Uuid::now_v7();
    sqlx::query("INSERT INTO users(id,handle,created_at,public_profile) VALUES($1,$2,$3,true)")
        .bind(user)
        .bind(format!("history-{}", &user.simple().to_string()[20..]))
        .bind(f.clock.now())
        .execute(&f.worker.pool)
        .await
        .unwrap();
    user
}
pub(super) async fn locked(f: &Fixture, users: &[Uuid]) -> Transaction<'static, Postgres> {
    let mut tx = f.worker.pool.begin().await.unwrap();
    sqlx::query("SELECT id FROM users WHERE id=ANY($1) ORDER BY id FOR NO KEY UPDATE")
        .bind(users)
        .fetch_all(&mut *tx)
        .await
        .unwrap();
    tx
}
fn report(cost: f64, pass: bool) -> serde_json::Value {
    json!({"simVersion":"1.0.0","pass":pass,"costUsdMonth":cost,"p99Ms":20.0,"parts":3})
}
async fn insert(
    connection: &mut PgConnection,
    user: Uuid,
    run: Uuid,
    now: OffsetDateTime,
    body: serde_json::Value,
    verified: bool,
) {
    sqlx::query("INSERT INTO runs(id,user_id,level_ref,mode,board_hash,board,seed,sim_version,content_version,report,client_report,score,verified,duration_ms,created_at) VALUES($1,$2,'signal-01','practice','prior-history','{}','1','1.0.0','pack-a',$3,'null',0,$4,1,$5)")
        .bind(run).bind(user).bind(body).bind(verified).bind(now).execute(connection).await.unwrap();
}
pub(super) async fn accepted(f: &Fixture, user: Uuid, body: serde_json::Value) -> (Uuid, i64) {
    let run = Uuid::now_v7();
    let mut tx = locked(f, &[user]).await;
    insert(&mut tx, user, run, f.clock.now(), body, true).await;
    let revision = notice_history::finalize(&mut tx, f.clock.now())
        .await
        .unwrap()
        .unwrap();
    tx.commit().await.unwrap();
    (run, revision)
}
async fn current_revision(f: &Fixture) -> i64 {
    sqlx::query_scalar("SELECT revision FROM notice_acceptance_clock")
        .fetch_one(&f.worker.pool)
        .await
        .unwrap()
}

#[tokio::test]
async fn old_writers_rollback_and_null_report_remains_absent_after_review() {
    let f = Fixture::at_version(Some(202610030029)).await;
    let user = account(&f).await;
    cogore_db::migrate(&f.worker.pool).await.unwrap();
    let run = Uuid::now_v7();
    let mut old = locked(&f, &[user]).await;
    insert(&mut old, user, run, f.clock.now(), json!(null), false).await;
    assert!(old.commit().await.is_err());
    assert_eq!(current_revision(&f).await, 0);
    let absent: bool = sqlx::query_scalar("SELECT NOT EXISTS(SELECT 1 FROM runs WHERE id=$1)")
        .bind(run)
        .fetch_one(&f.worker.pool)
        .await
        .unwrap();
    assert!(absent);

    let mut tx = locked(&f, &[user]).await;
    insert(&mut tx, user, run, f.clock.now(), json!(null), false).await;
    assert_eq!(
        notice_history::finalize(&mut tx, f.clock.now())
            .await
            .unwrap(),
        Some(1)
    );
    tx.commit().await.unwrap();
    let first = sqlx::query("SELECT (projection).report_state AS state,(projection).passed AS pass,(projection).cost::float8 AS cost,(projection).p99::float8 AS p99,(projection).parts::bigint AS parts FROM notice_run_history WHERE run_id=$1 AND revision=1")
        .bind(run).fetch_one(&f.worker.pool).await.unwrap();
    assert_eq!(first.get::<String, _>("state"), "absent");
    assert_eq!(first.get::<Option<bool>, _>("pass"), None);
    assert_eq!(first.get::<Option<f64>, _>("cost"), None);
    assert_eq!(first.get::<Option<f64>, _>("p99"), None);
    assert_eq!(first.get::<Option<i64>, _>("parts"), None);
    let mut old = locked(&f, &[user]).await;
    sqlx::query("UPDATE runs SET verified=true WHERE id=$1")
        .bind(run)
        .execute(&mut *old)
        .await
        .unwrap();
    assert!(old.commit().await.is_err());
    let mut tx = locked(&f, &[user]).await;
    sqlx::query("UPDATE runs SET report=$2,verified=true WHERE id=$1")
        .bind(run)
        .bind(report(12.0, false))
        .execute(&mut *tx)
        .await
        .unwrap();
    notice_history::finalize(&mut tx, f.clock.now())
        .await
        .unwrap();
    tx.commit().await.unwrap();
    let second = sqlx::query("SELECT (projection).report_state AS state,(projection).passed AS pass,(projection).cost::float8 AS cost FROM notice_run_history WHERE run_id=$1 AND revision=2")
        .bind(run).fetch_one(&f.worker.pool).await.unwrap();
    assert_eq!(second.get::<String, _>("state"), "present");
    assert_eq!(second.get::<Option<bool>, _>("pass"), Some(false));
    assert_eq!(second.get::<Option<f64>, _>("cost"), Some(12.0));
    f.close().await;
}

#[tokio::test]
async fn baseline_before_images_and_late_evaluation_keep_all_pages_at_one_boundary() {
    let f = Fixture::at_version(Some(202610030029)).await;
    let user = account(&f).await;
    let mut baseline = locked(&f, &[user]).await;
    for value in 1..=260 {
        insert(
            &mut baseline,
            user,
            Uuid::from_u128(value),
            f.clock.now(),
            report(200.0, true),
            true,
        )
        .await;
    }
    baseline.commit().await.unwrap();
    cogore_db::migrate(&f.worker.pool).await.unwrap();
    let first: Vec<Uuid> =
        sqlx::query_scalar("SELECT run_id FROM notice_history_page($1,0,NULL,'1.0.0','pack-a')")
            .bind(user)
            .fetch_all(&f.worker.pool)
            .await
            .unwrap();
    assert_eq!(first.len(), 256);
    let late_run = Uuid::from_u128(259);
    // The clock stays fixed. This later evaluation must not enter page two.
    let mut late = locked(&f, &[user]).await;
    sqlx::query("INSERT INTO run_evaluations(run_id,sim_version,content_version,status,report,input_hash,invalid_reason,evaluated_at) VALUES($1,'1.0.0','pack-a','invalid',NULL,NULL,'invalid_input',$2)")
        .bind(late_run).bind(f.clock.now()).execute(&mut *late).await.unwrap();
    notice_history::finalize(&mut late, f.clock.now())
        .await
        .unwrap();
    late.commit().await.unwrap();
    let mut changed = locked(&f, &[user]).await;
    sqlx::query("UPDATE runs SET report=$2 WHERE id=$1")
        .bind(Uuid::from_u128(260))
        .bind(report(1.0, true))
        .execute(&mut *changed)
        .await
        .unwrap();
    notice_history::finalize(&mut changed, f.clock.now())
        .await
        .unwrap();
    changed.commit().await.unwrap();
    let page=sqlx::query("SELECT run_id,(run_value).cost::float8 AS cost,(evaluation_value).status AS evaluation FROM notice_history_page($1,0,$2,'1.0.0','pack-a')")
        .bind(user).bind(first.last().copied()).fetch_all(&f.worker.pool).await.unwrap();
    assert_eq!(page.len(), 4);
    for row in &page {
        assert_eq!(row.get::<Option<f64>, _>("cost"), Some(200.0));
        assert_eq!(row.get::<Option<String>, _>("evaluation"), None);
    }
    let current=sqlx::query("SELECT run_id,(run_value).cost::float8 AS cost,(evaluation_value).status AS evaluation FROM notice_history_page($1,2,$2,'1.0.0','pack-a')")
        .bind(user).bind(first.last().copied()).fetch_all(&f.worker.pool).await.unwrap();
    assert_eq!(
        current[2].get::<Option<String>, _>("evaluation"),
        Some("invalid".into())
    );
    assert_eq!(current[3].get::<Option<f64>, _>("cost"), Some(1.0));
    let images: i64 = sqlx::query_scalar(
        "SELECT count(*) FROM notice_run_history WHERE run_id=$1 AND revision=0",
    )
    .bind(Uuid::from_u128(260))
    .fetch_one(&f.worker.pool)
    .await
    .unwrap();
    assert_eq!(images, 1);
    f.close().await;
}

#[tokio::test]
async fn same_clock_new_friend_and_hide_unhide_cannot_gain_an_old_source_identity() {
    let f = Fixture::at_version(Some(202610030029)).await;
    let source = account(&f).await;
    let recipient = account(&f).await;
    cogore_db::migrate(&f.worker.pool).await.unwrap();
    let mut tx = locked(&f, &[source, recipient]).await;
    let first = notice_history::accept_friendship(&mut tx, source, recipient, f.clock.now())
        .await
        .unwrap();
    assert_eq!(
        notice_history::finalize(&mut tx, f.clock.now())
            .await
            .unwrap(),
        Some(1)
    );
    tx.commit().await.unwrap();
    let (run, revision) = accepted(&f, source, report(50.0, true)).await;
    assert_eq!(revision, 2);
    let captured:(i64,i64,bool)=sqlx::query_as("SELECT before_revision,visibility_epoch,source_eligible FROM notice_record_sources WHERE source_run_id=$1")
        .bind(run).fetch_one(&f.worker.pool).await.unwrap();
    assert_eq!(captured, (1, 0, true));
    let mut tx = locked(&f, &[source, recipient]).await;
    notice_history::remove_friendship(&mut tx, source, recipient)
        .await
        .unwrap();
    tx.commit().await.unwrap();
    let mut tx = locked(&f, &[source, recipient]).await;
    let second = notice_history::accept_friendship(&mut tx, source, recipient, f.clock.now())
        .await
        .unwrap();
    notice_history::finalize(&mut tx, f.clock.now())
        .await
        .unwrap();
    tx.commit().await.unwrap();
    assert_ne!(first, second);
    let created: i64 =
        sqlx::query_scalar("SELECT creation_revision FROM friendship_incarnations WHERE id=$1")
            .bind(second)
            .fetch_one(&f.worker.pool)
            .await
            .unwrap();
    assert!(created > captured.0);
    sqlx::query("UPDATE users SET public_profile=false WHERE id=$1")
        .bind(source)
        .execute(&f.worker.pool)
        .await
        .unwrap();
    sqlx::query("UPDATE users SET public_profile=true WHERE id=$1")
        .bind(source)
        .execute(&f.worker.pool)
        .await
        .unwrap();
    let epoch: i64 = sqlx::query_scalar(
        "SELECT peer_visibility_epoch FROM retention_notice_state WHERE user_id=$1",
    )
    .bind(source)
    .fetch_one(&f.worker.pool)
    .await
    .unwrap();
    assert_eq!(epoch, 2);
    let unchanged:(i64,i64,bool)=sqlx::query_as("SELECT before_revision,visibility_epoch,source_eligible FROM notice_record_sources WHERE source_run_id=$1")
        .bind(run).fetch_one(&f.worker.pool).await.unwrap();
    assert_eq!(unchanged, captured);
    // A legacy remove which leaves the incarnation cannot commit.
    let mut old = locked(&f, &[source, recipient]).await;
    sqlx::query("DELETE FROM friends WHERE user_id=$1 OR friend_id=$1")
        .bind(source)
        .execute(&mut *old)
        .await
        .unwrap();
    assert!(old.commit().await.is_err());
    f.close().await;
}

#[tokio::test]
async fn rollback_overflow_and_post_fence_writes_do_not_publish_evidence() {
    let f = Fixture::at_version(Some(202610030029)).await;
    let user = account(&f).await;
    cogore_db::migrate(&f.worker.pool).await.unwrap();
    let mut tx = locked(&f, &[user]).await;
    let run = Uuid::now_v7();
    insert(&mut tx, user, run, f.clock.now(), report(10.0, true), true).await;
    notice_history::finalize(&mut tx, f.clock.now())
        .await
        .unwrap();
    assert!(
        sqlx::query("UPDATE runs SET verified=false WHERE id=$1")
            .bind(run)
            .execute(&mut *tx)
            .await
            .is_err()
    );
    tx.rollback().await.unwrap();
    assert_eq!(current_revision(&f).await, 0);
    let count: i64 = sqlx::query_scalar("SELECT count(*) FROM notice_record_sources")
        .fetch_one(&f.worker.pool)
        .await
        .unwrap();
    assert_eq!(count, 0);
    let mut tx = locked(&f, &[user]).await;
    sqlx::query("UPDATE notice_acceptance_clock SET revision=9223372036854775807")
        .execute(&mut *tx)
        .await
        .unwrap();
    insert(&mut tx, user, run, f.clock.now(), report(10.0, true), true).await;
    assert!(
        notice_history::finalize(&mut tx, f.clock.now())
            .await
            .is_err()
    );
    tx.rollback().await.unwrap();
    assert_eq!(current_revision(&f).await, 0);
    let mut old = locked(&f, &[user]).await;
    sqlx::query("INSERT INTO friends(user_id,friend_id,created_at) VALUES($1,$2,$3)")
        .bind(user)
        .bind(account(&f).await)
        .bind(f.clock.now())
        .execute(&mut *old)
        .await
        .unwrap();
    assert!(old.commit().await.is_err());
    f.close().await;
}

#[tokio::test]
async fn actual_due_account_deletion_clears_private_evidence_and_keeps_anonymous_run() {
    let f = Fixture::at_version(Some(202610030029)).await;
    let user = account(&f).await;
    cogore_db::migrate(&f.worker.pool).await.unwrap();
    let (run, _) = accepted(&f, user, report(15.0, true)).await;
    let mut bad = locked(&f, &[user]).await;
    sqlx::query("UPDATE runs SET user_id=NULL WHERE id=$1")
        .bind(run)
        .execute(&mut *bad)
        .await
        .unwrap();
    assert!(bad.commit().await.is_err());
    let mut bad = locked(&f, &[user]).await;
    notice_history::before_account_delete(&mut bad, user)
        .await
        .unwrap();
    assert!(bad.commit().await.is_err());
    let now = f.clock.now();
    let requested = now - Duration::days(7);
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
    let owner: Option<Uuid> = sqlx::query_scalar("SELECT user_id FROM runs WHERE id=$1")
        .bind(run)
        .fetch_one(&f.worker.pool)
        .await
        .unwrap();
    assert_eq!(owner, None);
    for table in [
        "notice_run_history",
        "notice_evaluation_history",
        "notice_run_origins",
        "notice_record_sources",
        "retention_notice_state",
    ] {
        let count: i64 = sqlx::query_scalar(sqlx::AssertSqlSafe(format!(
            "SELECT count(*) FROM {table} WHERE user_id=$1"
        )))
        .bind(user)
        .fetch_one(&f.worker.pool)
        .await
        .unwrap();
        assert_eq!(count, 0, "{table}");
    }
    f.close().await;
}

#[tokio::test]
async fn snapshot_before_migration_cannot_publish_without_the_visible_policy() {
    let f = Fixture::at_version(Some(202610030029)).await;
    let user = account(&f).await;
    let mut old = f.worker.pool.begin().await.unwrap();
    sqlx::query("SET TRANSACTION ISOLATION LEVEL REPEATABLE READ")
        .execute(&mut *old)
        .await
        .unwrap();
    sqlx::query("SELECT id FROM users WHERE id=$1")
        .bind(user)
        .fetch_one(&mut *old)
        .await
        .unwrap();
    cogore_db::migrate(&f.worker.pool).await.unwrap();
    let result=sqlx::query("INSERT INTO runs(id,user_id,level_ref,mode,board_hash,board,seed,sim_version,report,client_report,score,verified,duration_ms,created_at) VALUES($1,$2,'signal-01','practice','old','{}','1','1.0.0','null','null',0,false,1,$3)")
        .bind(Uuid::now_v7()).bind(user).bind(f.clock.now()).execute(&mut *old).await;
    assert!(result.is_err());
    old.rollback().await.unwrap();
    assert_eq!(current_revision(&f).await, 0);
    f.close().await;
}

#[tokio::test]
async fn acceptance_group_is_bounded_and_conflict_retry_does_not_issue_a_revision() {
    let f = Fixture::at_version(Some(202610030029)).await;
    let user = account(&f).await;
    cogore_db::migrate(&f.worker.pool).await.unwrap();
    let mut tx = locked(&f, &[user]).await;
    for n in 1..=64 {
        insert(
            &mut tx,
            user,
            Uuid::from_u128(n),
            f.clock.now(),
            json!(null),
            false,
        )
        .await;
    }
    assert_eq!(
        notice_history::finalize(&mut tx, f.clock.now())
            .await
            .unwrap(),
        Some(1)
    );
    tx.commit().await.unwrap();
    let count: i64 = sqlx::query_scalar("SELECT count(*) FROM notice_run_history WHERE revision=1")
        .fetch_one(&f.worker.pool)
        .await
        .unwrap();
    assert_eq!(count, 64);

    let mut retry = locked(&f, &[user]).await;
    sqlx::query("INSERT INTO runs SELECT * FROM runs WHERE id=$1 ON CONFLICT DO NOTHING")
        .bind(Uuid::from_u128(1))
        .execute(&mut *retry)
        .await
        .unwrap();
    assert_eq!(
        notice_history::finalize(&mut retry, f.clock.now())
            .await
            .unwrap(),
        None
    );
    retry.commit().await.unwrap();
    assert_eq!(current_revision(&f).await, 1);

    let mut too_many = locked(&f, &[user]).await;
    for n in 100..=164 {
        insert(
            &mut too_many,
            user,
            Uuid::from_u128(n),
            f.clock.now(),
            json!(null),
            false,
        )
        .await;
    }
    assert!(
        notice_history::finalize(&mut too_many, f.clock.now())
            .await
            .is_err()
    );
    too_many.rollback().await.unwrap();
    assert_eq!(current_revision(&f).await, 1);
    let count: i64 = sqlx::query_scalar("SELECT count(*) FROM runs WHERE user_id=$1")
        .bind(user)
        .fetch_one(&f.worker.pool)
        .await
        .unwrap();
    assert_eq!(count, 64);
    f.close().await;
}

#[tokio::test]
async fn ordinary_delete_keeps_baseline_tombstones_and_recreated_evaluation_has_new_history() {
    let f = Fixture::at_version(Some(202610030029)).await;
    let user = account(&f).await;
    let run = Uuid::now_v7();
    let mut tx = locked(&f, &[user]).await;
    insert(&mut tx, user, run, f.clock.now(), report(20.0, true), true).await;
    sqlx::query("INSERT INTO run_evaluations(run_id,sim_version,content_version,status,report,input_hash,invalid_reason,evaluated_at) VALUES($1,'1.0.0','pack-a','invalid',NULL,NULL,'invalid_input',$2)")
        .bind(run).bind(f.clock.now()).execute(&mut *tx).await.unwrap();
    tx.commit().await.unwrap();
    cogore_db::migrate(&f.worker.pool).await.unwrap();
    let mut tx = locked(&f, &[user]).await;
    sqlx::query("DELETE FROM run_evaluations WHERE run_id=$1")
        .bind(run)
        .execute(&mut *tx)
        .await
        .unwrap();
    notice_history::finalize(&mut tx, f.clock.now())
        .await
        .unwrap();
    tx.commit().await.unwrap();
    let mut tx = locked(&f, &[user]).await;
    sqlx::query("INSERT INTO run_evaluations(run_id,sim_version,content_version,status,report,input_hash,invalid_reason,evaluated_at) VALUES($1,'1.0.0','pack-a','invalid',NULL,NULL,'invalid_input',$2)")
        .bind(run).bind(f.clock.now()).execute(&mut *tx).await.unwrap();
    notice_history::finalize(&mut tx, f.clock.now())
        .await
        .unwrap();
    tx.commit().await.unwrap();
    let mut tx = locked(&f, &[user]).await;
    sqlx::query("DELETE FROM runs WHERE id=$1")
        .bind(run)
        .execute(&mut *tx)
        .await
        .unwrap();
    assert_eq!(
        notice_history::finalize(&mut tx, f.clock.now())
            .await
            .unwrap(),
        Some(3)
    );
    tx.commit().await.unwrap();
    for (boundary, run_state, evaluation) in [
        (0, "present", "invalid"),
        (1, "present", "deleted"),
        (2, "present", "invalid"),
        (3, "deleted", "deleted"),
    ] {
        let row = sqlx::query("SELECT (run_value).report_state AS state,(run_value).cost::float8 AS cost,(evaluation_value).status AS evaluation FROM notice_history_page($1,$2,NULL,'1.0.0','pack-a')")
            .bind(user).bind(boundary as i64).fetch_one(&f.worker.pool).await.unwrap();
        assert_eq!(row.get::<String, _>("state"), run_state);
        assert_eq!(row.get::<String, _>("evaluation"), evaluation);
        assert_eq!(
            row.get::<Option<f64>, _>("cost"),
            if boundary == 3 { None } else { Some(20.0) }
        );
    }
    let mut old = locked(&f, &[user]).await;
    sqlx::query("DELETE FROM notice_run_history WHERE run_id=$1")
        .bind(run)
        .execute(&mut *old)
        .await
        .unwrap();
    assert!(old.commit().await.is_err());
    f.close().await;
}

#[tokio::test]
async fn acceptance_fence_orders_commits_and_rollback_does_not_leave_a_gap() {
    let f = Fixture::at_version(Some(202610030029)).await;
    let one = account(&f).await;
    let two = account(&f).await;
    cogore_db::migrate(&f.worker.pool).await.unwrap();
    for rollback in [false, true] {
        let before = current_revision(&f).await;
        let mut first = locked(&f, &[one]).await;
        insert(
            &mut first,
            one,
            Uuid::now_v7(),
            f.clock.now(),
            report(20.0, true),
            true,
        )
        .await;
        assert_eq!(
            notice_history::finalize(&mut first, f.clock.now())
                .await
                .unwrap(),
            Some(before + 1)
        );
        let mut second = locked(&f, &[two]).await;
        insert(
            &mut second,
            two,
            Uuid::now_v7(),
            f.clock.now(),
            report(10.0, true),
            true,
        )
        .await;
        let pid: i32 = sqlx::query_scalar("SELECT pg_backend_pid()")
            .fetch_one(&mut *second)
            .await
            .unwrap();
        let now = f.clock.now();
        let later = tokio::spawn(async move {
            let revision = notice_history::finalize(&mut second, now)
                .await
                .unwrap()
                .unwrap();
            second.commit().await.unwrap();
            revision
        });
        // Observe the actual database wait. The trusted clocks never advance.
        tokio::time::timeout(std::time::Duration::from_secs(1), async {
            loop {
                let blocked: bool =
                    sqlx::query_scalar("SELECT cardinality(pg_blocking_pids($1))>0")
                        .bind(pid)
                        .fetch_one(&f.worker.pool)
                        .await
                        .unwrap();
                if blocked {
                    break;
                }
                tokio::time::sleep(std::time::Duration::from_millis(5)).await;
            }
        })
        .await
        .unwrap();
        assert_eq!(current_revision(&f).await, before);
        if rollback {
            first.rollback().await.unwrap();
        } else {
            first.commit().await.unwrap();
        }
        let expected = before + if rollback { 1 } else { 2 };
        assert_eq!(later.await.unwrap(), expected);
        assert_eq!(current_revision(&f).await, expected);
    }
    f.close().await;
}

#[tokio::test]
async fn friendship_cannot_forge_a_revision_and_same_transaction_replacement_is_exact() {
    let f = Fixture::at_version(Some(202610030029)).await;
    let one = account(&f).await;
    let two = account(&f).await;
    cogore_db::migrate(&f.worker.pool).await.unwrap();
    let mut forged = locked(&f, &[one, two]).await;
    let id = notice_history::accept_friendship(&mut forged, one, two, f.clock.now())
        .await
        .unwrap();
    sqlx::query("UPDATE friendship_incarnations SET creation_revision=1 WHERE id=$1")
        .bind(id)
        .execute(&mut *forged)
        .await
        .unwrap();
    assert!(forged.commit().await.is_err());
    assert_eq!(current_revision(&f).await, 0);
    let mut tx = locked(&f, &[one, two]).await;
    let first = notice_history::accept_friendship(&mut tx, one, two, f.clock.now())
        .await
        .unwrap();
    notice_history::remove_friendship(&mut tx, one, two)
        .await
        .unwrap();
    let second = notice_history::accept_friendship(&mut tx, one, two, f.clock.now())
        .await
        .unwrap();
    assert_ne!(first, second);
    assert_eq!(
        notice_history::finalize(&mut tx, f.clock.now())
            .await
            .unwrap(),
        Some(1)
    );
    tx.commit().await.unwrap();
    let ids: Vec<i64> =
        sqlx::query_scalar("SELECT notice_incarnation FROM friends WHERE user_id IN ($1,$2)")
            .bind(one)
            .bind(two)
            .fetch_all(&f.worker.pool)
            .await
            .unwrap();
    assert_eq!(ids, [second, second]);
    f.close().await;
}

#[tokio::test]
async fn scalar_pages_resume_exact_minima_and_apply_current_evaluation_precedence() {
    let f = Fixture::at_version(Some(202610030029)).await;
    let user = account(&f).await;
    let mut tx = locked(&f, &[user]).await;
    for n in 1..=260 {
        insert(
            &mut tx,
            user,
            Uuid::from_u128(n),
            f.clock.now(),
            report(if n == 260 { 10.0 } else { 20.0 }, true),
            true,
        )
        .await;
    }
    for (id, assignment) in [
        (2, "seed='2'"),
        (3, "mode='duel'"),
        (4, "verified=false"),
        (5, "sim_version='0.1.0'"),
        (6, "content_version='old-pack'"),
    ] {
        sqlx::query(sqlx::AssertSqlSafe(format!(
            "UPDATE runs SET report=$2,{assignment} WHERE id=$1"
        )))
        .bind(Uuid::from_u128(id))
        .bind(report(0.0, true))
        .execute(&mut *tx)
        .await
        .unwrap();
    }
    sqlx::query("UPDATE runs SET report=$2 WHERE id=$1")
        .bind(Uuid::from_u128(7))
        .bind(report(0.0, false))
        .execute(&mut *tx)
        .await
        .unwrap();
    sqlx::query("UPDATE runs SET report=$2 WHERE id=$1")
        .bind(Uuid::from_u128(8))
        .bind(json!({"pass":true,"p99Ms":2.0}))
        .execute(&mut *tx)
        .await
        .unwrap();
    tx.commit().await.unwrap();
    cogore_db::migrate(&f.worker.pool).await.unwrap();
    let target = || notice_history::Target {
        level: "signal-01",
        seed: "1",
        sim: "1.0.0",
        content: "pack-a",
    };
    let mut page_tx = locked(&f, &[user]).await;
    notice_history::bounds(&mut page_tx).await.unwrap();
    let first = notice_history::scan_page(
        &mut page_tx,
        user,
        0,
        None,
        target(),
        notice_history::Best::default(),
    )
    .await
    .unwrap();
    page_tx.commit().await.unwrap();
    assert_eq!(first.after, Some(Uuid::from_u128(256)));
    assert!(!first.done);
    assert_eq!(first.best.values(), [Some(20.0), Some(2.0), Some(3.0)]);
    assert_eq!(
        first.best.runs(),
        [
            Some(Uuid::from_u128(1)),
            Some(Uuid::from_u128(8)),
            Some(Uuid::from_u128(1))
        ]
    );
    let mut later = locked(&f, &[user]).await;
    sqlx::query("INSERT INTO run_evaluations(run_id,sim_version,content_version,status,report,input_hash,invalid_reason,evaluated_at) VALUES($1,'1.0.0','pack-a','invalid',NULL,NULL,'invalid_input',$2)")
        .bind(Uuid::from_u128(260)).bind(f.clock.now()).execute(&mut *later).await.unwrap();
    notice_history::finalize(&mut later, f.clock.now())
        .await
        .unwrap();
    later.commit().await.unwrap();
    // Persisted cursor and scalar minima can resume after a process restart.
    let saved = notice_history::Best::checked(first.best.values(), first.best.runs()).unwrap();
    let mut page_tx = locked(&f, &[user]).await;
    let second = notice_history::scan_page(&mut page_tx, user, 0, first.after, target(), saved)
        .await
        .unwrap();
    assert!(second.done);
    assert_eq!(second.after, Some(Uuid::from_u128(260)));
    assert_eq!(second.best.values(), [Some(10.0), Some(2.0), Some(3.0)]);
    let current = notice_history::scan_page(&mut page_tx, user, 1, first.after, target(), saved)
        .await
        .unwrap();
    assert_eq!(current.best.values(), [Some(20.0), Some(2.0), Some(3.0)]);
    page_tx.commit().await.unwrap();
    f.close().await;
}

/// Measure the actual table reads inside the current transaction. A 256-row
/// result alone cannot detect a full owner scan or an unbounded hash join.
#[tokio::test]
async fn generic_history_pages_read_bounded_rows_after_early_and_late_cursors() {
    let f = Fixture::at_version(Some(202610030029)).await;
    let owners = [Uuid::from_u128(1), Uuid::from_u128(2)];
    for (index, owner) in owners.iter().enumerate() {
        sqlx::query("INSERT INTO users(id,handle,created_at,public_profile) VALUES($1,$2,$3,true)")
            .bind(owner)
            .bind(format!("history-plan-{index}"))
            .bind(f.clock.now())
            .execute(&f.worker.pool)
            .await
            .unwrap();
    }
    // These pre-migration scalar fixtures exercise query work, not gameplay.
    sqlx::query("INSERT INTO runs(id,user_id,level_ref,mode,board_hash,board,seed,sim_version,content_version,report,client_report,score,verified,duration_ms,created_at) SELECT lpad(to_hex(n),32,'0')::uuid,CASE WHEN n<=8000 THEN $1 ELSE $2 END,'signal-01','practice','query-work','{}','1','1.0.0','pack-a',jsonb_build_object('simVersion','1.0.0','pass',true,'costUsdMonth',100,'p99Ms',20,'parts',3),'null',0,true,1,$3 FROM generate_series(1,16000) n")
        .bind(owners[0]).bind(owners[1]).bind(f.clock.now()).execute(&f.worker.pool).await.unwrap();
    sqlx::query("INSERT INTO run_evaluations(run_id,sim_version,content_version,status,report,input_hash,evaluated_at) SELECT id,'1.0.0','pack-a','pass',report,decode(repeat('00',32),'hex'),$1 FROM runs")
        .bind(f.clock.now()).execute(&f.worker.pool).await.unwrap();
    cogore_db::migrate(&f.worker.pool).await.unwrap();
    for (owner, base) in [(owners[0], 1_u128), (owners[1], 8001_u128)] {
        for group in 0..128 {
            let first = Uuid::from_u128(base + group * 32);
            let last = Uuid::from_u128(base + group * 32 + 31);
            let mut tx = locked(&f, &[owner]).await;
            sqlx::query("UPDATE runs SET report=jsonb_set(report,'{costUsdMonth}','90') WHERE id BETWEEN $1 AND $2")
                .bind(first).bind(last).execute(&mut *tx).await.unwrap();
            sqlx::query("UPDATE run_evaluations SET report=jsonb_set(report,'{costUsdMonth}','90') WHERE run_id BETWEEN $1 AND $2")
                .bind(first).bind(last).execute(&mut *tx).await.unwrap();
            notice_history::finalize(&mut tx, f.clock.now())
                .await
                .unwrap();
            tx.commit().await.unwrap();
        }
    }
    sqlx::query("ANALYZE")
        .execute(&f.worker.pool)
        .await
        .unwrap();
    for (owner, after, last, cost) in [
        (owners[0], None, 256, 90.0),
        (owners[0], Some(7000), 7256, 100.0),
        (owners[1], None, 8256, 100.0),
        (owners[1], Some(11000), 11256, 100.0),
    ] {
        let mut tx = locked(&f, &[owner]).await;
        notice_history::bounds(&mut tx).await.unwrap();
        sqlx::query("SET LOCAL plan_cache_mode=force_generic_plan")
            .execute(&mut *tx)
            .await
            .unwrap();
        let before = history_table_reads(&mut tx).await;
        let page = notice_history::scan_page(
            &mut tx,
            owner,
            1,
            after.map(Uuid::from_u128),
            notice_history::Target {
                level: "signal-01",
                seed: "1",
                sim: "1.0.0",
                content: "pack-a",
            },
            notice_history::Best::default(),
        )
        .await
        .unwrap();
        assert_eq!(page.after, Some(Uuid::from_u128(last)));
        assert!(!page.done);
        assert_eq!(page.best.values(), [Some(cost), Some(20.0), Some(3.0)]);
        let actual = history_table_reads(&mut tx).await;
        assert_eq!(before.len(), 6);
        assert_eq!(actual.len(), 6);
        assert!(actual["runs"].1 - before["runs"].1 >= 256);
        for (table, (sequential, indexed)) in actual {
            let (old_sequential, old_indexed) = before[&table];
            assert_eq!(sequential - old_sequential, 0, "{table} scans the table");
            assert!(
                indexed - old_indexed <= 513,
                "{table} fetched {} rows for one 256-key page",
                indexed - old_indexed
            );
        }
        let settings: (String, String) = sqlx::query_as(
            "SELECT current_setting('enable_sort'),current_setting('enable_incremental_sort')",
        )
        .fetch_one(&mut *tx)
        .await
        .unwrap();
        assert_eq!(settings, ("on".into(), "on".into()));
        tx.rollback().await.unwrap();
    }
    f.close().await;
}

async fn history_table_reads(
    connection: &mut PgConnection,
) -> std::collections::BTreeMap<String, (i64, i64)> {
    sqlx::query("SELECT relname::text,seq_tup_read,idx_tup_fetch FROM pg_stat_xact_user_tables WHERE relname IN ('runs','notice_run_origins','notice_run_history','run_evaluations','notice_evaluation_origins','notice_evaluation_history')")
        .fetch_all(connection).await.unwrap().into_iter().map(|row| (
            row.get("relname"), (row.get("seq_tup_read"), row.get("idx_tup_fetch"))
        )).collect()
}
