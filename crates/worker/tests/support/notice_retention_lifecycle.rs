//! Retention rollback and old-job replay through real worker entry points.
use super::friend_digest::{Case, claim, finish_source};
use super::notice_history::locked;
use super::notice_retention_races::{blocked, copy_job};
use super::notice_retention_resume::{protected, sweep};
use super::*;
use cogore_db::notice_history::{
    digest::{self, CleanupSweep},
    retention,
};
use serde_json::Value;
use std::sync::atomic::{AtomicUsize, Ordering};

async fn expired() -> Case {
    let c = Case::new().await;
    c.seal().await;
    let sources: Vec<Uuid> = sqlx::query_scalar("SELECT source_run_id FROM notice_record_sources WHERE phase IN ('source','friends') ORDER BY source_run_id")
        .fetch_all(&c.data.f.worker.pool).await.unwrap();
    for source in sources {
        finish_source(&c.data, source).await;
    }
    sqlx::query("UPDATE notice_record_batches SET state='sealed' WHERE user_id=$1")
        .bind(c.owner)
        .execute(&c.data.f.worker.pool)
        .await
        .unwrap();
    c.data.f.clock.advance(100 * 86400);
    sqlx::query("UPDATE jobs SET locked_until=$2 WHERE id=$1")
        .bind(c.lease.id)
        .bind(c.data.f.clock.now() + Duration::hours(2))
        .execute(&c.data.f.worker.pool)
        .await
        .unwrap();
    c
}

async fn rows(connection: &mut sqlx::PgConnection) -> Value {
    sqlx::query_scalar("SELECT jsonb_build_object('weeks',(SELECT jsonb_agg(to_jsonb(t) ORDER BY user_id,week_start) FROM friend_digest_attempts t),'selected',(SELECT jsonb_agg(to_jsonb(t) ORDER BY user_id,week_start,slot) FROM friend_digest_selection t),'batches',(SELECT jsonb_agg(to_jsonb(t) ORDER BY bucket,user_id,purpose) FROM notice_record_batches t),'refs',(SELECT jsonb_agg(to_jsonb(t) ORDER BY user_id,purpose,bucket,slot) FROM notice_record_refs t),'decisions',(SELECT jsonb_agg(to_jsonb(t) ORDER BY source_run_id,recipient_id,purpose) FROM notice_record_decisions t),'sources',(SELECT jsonb_agg(to_jsonb(t) ORDER BY source_run_id) FROM notice_record_sources t),'display',(SELECT jsonb_agg(to_jsonb(t) ORDER BY id) FROM retention_notices t))")
        .fetch_one(connection).await.unwrap()
}

#[tokio::test]
async fn real_weekly_send_guard_keeps_week_and_daily_members_until_it_releases_accounts() {
    let c = Case::new().await;
    c.warm().await;
    let smtp = super::smtp::Smtp::new(false).await;
    let mut config = c.data.f.config.clone();
    config.smtp_host = "127.0.0.1".into();
    config.smtp_port = smtp.port;
    config.content_pack_path = Some(c.data.pack.path.to_string_lossy().into());
    config.unsubscribe_keys = Config::from_values([
        ("APP_ENV".into(), "dev".into()),
        ("UNSUBSCRIBE_CURRENT_KEY_ID".into(), "retain2".into()),
        ("UNSUBSCRIBE_KEYRING".into(), json!([{"id":"retain2","key":cogore_auth::crypto::encode(&[32;32]),"verifyUntil":"2035-01-01T00:00:00Z"}]).to_string()),
    ]).unwrap().unsubscribe_keys;
    let reached = Arc::new(tokio::sync::Notify::new());
    let release = Arc::new(tokio::sync::Semaphore::new(0));
    let sender = Worker::new(
        c.data.f.worker.pool.clone(),
        c.data.f.clock.clone(),
        &config,
    )
    .unwrap()
    .with_digest_gate_for_test(reached.clone(), release.clone());
    let send = cogore_worker::Job {
        id: c.lease.id,
        lease: c.lease.token,
        kind: "email.friend_digest".into(),
        payload: json!({"type":"send","owner":c.owner,"week":c.week.date().to_string()}),
        attempt: 1,
        max_attempts: 4,
    };
    let delivery = tokio::spawn(async move { sender.dispatch(&send).await });
    tokio::time::timeout(std::time::Duration::from_secs(5), reached.notified())
        .await
        .unwrap();
    assert_eq!(c.attempt().await.state(), digest::State::Started);
    let before = rows(&mut c.data.f.worker.pool.acquire().await.unwrap()).await;
    assert!(!before["selected"].as_array().unwrap().is_empty());
    c.data.f.clock.advance(100 * 86400);
    let mut cleanup = vec![];
    for phase in ["weeks", "batches"] {
        let id = c.data.f.enqueue("notice.retention", json!({"phase":phase,"sweepDay":c.data.f.clock.now().date().to_string(),"after":null})).await;
        let job = claim(&c.data.f, id).await;
        let worker = c.data.worker.clone();
        cleanup.push(tokio::spawn(async move { worker.dispatch(&job).await }));
    }
    tokio::time::timeout(std::time::Duration::from_secs(1), async {
        loop {
            let waits: i64 = sqlx::query_scalar("SELECT count(*) FROM pg_stat_activity WHERE datname=current_database() AND query LIKE 'SELECT id FROM users WHERE id=ANY%' AND wait_event_type='Lock' AND cardinality(pg_blocking_pids(pid))>0")
                .fetch_one(&c.data.f.worker.pool).await.unwrap();
            if waits == 2 { break; }
            tokio::task::yield_now().await;
        }
    }).await.expect("Both cleanup phases must wait for the real send guard");
    assert_eq!(
        rows(&mut c.data.f.worker.pool.acquire().await.unwrap()).await,
        before
    );
    assert_eq!(smtp.connections.load(Ordering::SeqCst), 0);
    release.add_permits(1);
    assert!(matches!(
        delivery.await.unwrap(),
        Err(JobError::DeliveryUncertain)
    ));
    for task in cleanup {
        task.await.unwrap().unwrap();
    }
    let weeks: i64 =
        sqlx::query_scalar("SELECT count(*) FROM friend_digest_attempts WHERE user_id=$1")
            .bind(c.owner)
            .fetch_one(&c.data.f.worker.pool)
            .await
            .unwrap();
    assert_eq!(weeks, 0);
    let children: i64 =
        sqlx::query_scalar("SELECT count(*) FROM friend_digest_selection WHERE user_id=$1")
            .bind(c.owner)
            .fetch_one(&c.data.f.worker.pool)
            .await
            .unwrap();
    assert_eq!(children, 0);
    assert_eq!(smtp.connections.load(Ordering::SeqCst), 0);
    assert!(smtp.letters.lock().await.is_empty());
    c.close().await;
}

#[tokio::test]
async fn old_source_daily_seal_and_weekly_send_cannot_restore_removed_identity_after_consent_cycles()
 {
    let c = expired().await;
    let bucket: time::Date = sqlx::query_scalar(
        "SELECT bucket FROM notice_record_batches WHERE user_id=$1 AND purpose='friendDigest'",
    )
    .bind(c.owner)
    .fetch_one(&c.data.f.worker.pool)
    .await
    .unwrap();
    let mut old = vec![];
    for (kind, payload) in [
        ("notice.record.source", json!({"runId":c.data.source})),
        (
            "notice.record.seal",
            json!({"type":"batch","owner":c.owner,"bucket":bucket.to_string()}),
        ),
        (
            "notice.record.seal",
            json!({"type":"digest","owner":c.owner,"bucket":bucket.to_string()}),
        ),
        (
            "email.friend_digest",
            json!({"type":"send","owner":c.owner,"week":c.week.date().to_string()}),
        ),
    ] {
        old.push(c.data.f.enqueue(kind, payload).await);
    }
    let evidence = protected(&c.data.f).await;
    sweep(&c.data.f, &c.data.worker, Some(&evidence)).await;
    let after = rows(&mut c.data.f.worker.pool.acquire().await.unwrap()).await;
    assert!(after.as_object().unwrap().values().all(Value::is_null));
    let smtp = super::smtp::Smtp::new(false).await;
    let mut config = c.data.f.config.clone();
    config.smtp_host = "127.0.0.1".into();
    config.smtp_port = smtp.port;
    config.content_pack_path = Some(c.data.pack.path.to_string_lossy().into());
    config.unsubscribe_keys = Config::from_values([
        ("APP_ENV".into(), "dev".into()), ("UNSUBSCRIBE_CURRENT_KEY_ID".into(), "retain1".into()),
        ("UNSUBSCRIBE_KEYRING".into(), json!([{"id":"retain1","key":cogore_auth::crypto::encode(&[31;32]),"verifyUntil":"2035-01-01T00:00:00Z"}]).to_string()),
    ]).unwrap().unsubscribe_keys;
    let worker = Worker::new(
        c.data.f.worker.pool.clone(),
        c.data.f.clock.clone(),
        &config,
    )
    .unwrap();
    for id in old {
        let job = claim(&c.data.f, id).await;
        worker.dispatch(&job).await.unwrap();
        for enabled in [false, true] {
            sqlx::query("UPDATE users SET prefs=jsonb_build_object('friendRecordNotices',$2,'friendRecordDigest',$2) WHERE id=$1")
                .bind(c.owner).bind(enabled).execute(&c.data.f.worker.pool).await.unwrap();
            worker.dispatch(&job).await.unwrap();
        }
        worker.finish(&job, Ok(())).await.unwrap();
        assert_eq!(
            rows(&mut c.data.f.worker.pool.acquire().await.unwrap()).await,
            after
        );
    }
    let tokens: i64 = sqlx::query_scalar("SELECT count(*) FROM unsubscribe_tokens")
        .fetch_one(&c.data.f.worker.pool)
        .await
        .unwrap();
    assert_eq!(tokens, 0);
    assert_eq!(smtp.connections.load(Ordering::SeqCst), 0);
    assert!(smtp.letters.lock().await.is_empty());
    c.close().await;
}

#[tokio::test]
async fn next_daily_sweep_finds_a_new_old_row_behind_a_completed_cursor() {
    let c = expired().await;
    sweep(&c.data.f, &c.data.worker, None).await;
    let original = c.data.f.clock.now().date();
    sqlx::query("INSERT INTO notice_record_batches(user_id,purpose,bucket,generation,first_created_at,state) VALUES($1,'friendDigest',$2,0,$3,'skipped')")
        .bind(c.owner).bind(original-Duration::days(120)).bind(c.data.f.clock.now()-Duration::days(120))
        .execute(&c.data.f.worker.pool).await.unwrap();
    c.data.worker.schedule_notice_retention().await.unwrap();
    let pending: i64 = sqlx::query_scalar(
        "SELECT count(*) FROM jobs WHERE kind='notice.retention' AND status='pending'",
    )
    .fetch_one(&c.data.f.worker.pool)
    .await
    .unwrap();
    assert_eq!(pending, 0, "The completed daily key cannot reopen");
    c.data.f.clock.advance(86400);
    sweep(&c.data.f, &c.data.worker, None).await;
    let left: i64 = sqlx::query_scalar("SELECT count(*) FROM notice_record_batches")
        .fetch_one(&c.data.f.worker.pool)
        .await
        .unwrap();
    assert_eq!(left, 0);
    let starts: i64 = sqlx::query_scalar(
        "SELECT count(*) FROM jobs WHERE kind='notice.retention' AND dedupe_key IN ($1,$2)",
    )
    .bind(format!("notice.retention:{original}"))
    .bind(format!("notice.retention:{}", c.data.f.clock.now().date()))
    .fetch_one(&c.data.f.worker.pool)
    .await
    .unwrap();
    assert_eq!(starts, 2);
    c.close().await;
}

#[tokio::test]
async fn final_backward_clock_rolls_back_actual_deletes_in_each_phase() {
    for phase in ["weeks", "batches", "decisions", "sources"] {
        let c = expired().await;
        let before = rows(&mut c.data.f.worker.pool.acquire().await.unwrap()).await;
        let evidence = protected(&c.data.f).await;
        let now = c.data.f.clock.now();
        let sweep = CleanupSweep::checked(now.date(), now).unwrap();
        let calls = AtomicUsize::new(0);
        let clock = || {
            if calls.fetch_add(1, Ordering::SeqCst) == 0 {
                now
            } else {
                now - Duration::seconds(1)
            }
        };
        // Lock every fixture owner in the same sorted mode as the worker.
        let owners: Vec<Uuid> = sqlx::query_scalar("SELECT id FROM users ORDER BY id")
            .fetch_all(&c.data.f.worker.pool)
            .await
            .unwrap();
        let mut tx = locked(&c.data.f, &owners).await;
        let result = match phase {
            "weeks" => {
                let page = digest::cleanup_page(&mut tx, None).await.unwrap();
                digest::cleanup_weeks(&mut tx, &page, sweep, c.lease, &clock)
                    .await
                    .map(|_| ())
            }
            "batches" => {
                let page = retention::batch_page(&mut tx, sweep, now, None)
                    .await
                    .unwrap();
                retention::prune_batches(&mut tx, &page, sweep, c.lease, &clock)
                    .await
                    .map(|_| ())
            }
            "decisions" => {
                let page = retention::decision_page(&mut tx, sweep, now, None)
                    .await
                    .unwrap();
                retention::prune_decisions(&mut tx, &page, sweep, c.lease, &clock)
                    .await
                    .map(|_| ())
            }
            "sources" => {
                let page = retention::source_page(&mut tx, sweep, now, None)
                    .await
                    .unwrap();
                retention::prune_sources(&mut tx, &page, sweep, c.lease, &clock)
                    .await
                    .map(|_| ())
            }
            _ => unreachable!(),
        };
        assert!(result.is_err(), "{phase}");
        assert_eq!(calls.load(Ordering::SeqCst), 2);
        assert_ne!(
            rows(&mut tx).await,
            before,
            "{phase} must have made real deletes before the final clock check"
        );
        tx.rollback().await.unwrap();
        assert_eq!(
            rows(&mut c.data.f.worker.pool.acquire().await.unwrap()).await,
            before
        );
        assert_eq!(protected(&c.data.f).await, evidence);
        c.close().await;
    }
}

#[tokio::test]
async fn lock_timeout_and_expired_lease_leave_no_rows_or_progress_changed_in_each_phase() {
    for phase in ["weeks", "batches", "decisions", "sources"] {
        let c = expired().await;
        let before = rows(&mut c.data.f.worker.pool.acquire().await.unwrap()).await;
        let evidence = protected(&c.data.f).await;
        for expire in [false, true] {
            let id = c.data.f.enqueue("notice.retention", json!({"phase":phase,"sweepDay":c.data.f.clock.now().date().to_string(),"after":null})).await;
            let job = claim(&c.data.f, id).await;
            let owners: Vec<Uuid> = sqlx::query_scalar("SELECT id FROM users ORDER BY id")
                .fetch_all(&c.data.f.worker.pool)
                .await
                .unwrap();
            let mut held = locked(&c.data.f, &owners).await;
            let held_pid: i32 = sqlx::query_scalar("SELECT pg_backend_pid()")
                .fetch_one(&mut *held)
                .await
                .unwrap();
            let worker = c.data.worker.clone();
            let copy = copy_job(&job);
            let task = tokio::spawn(async move { worker.dispatch(&copy).await });
            blocked(
                &c.data.f.worker.pool,
                held_pid,
                "SELECT id FROM users WHERE id=ANY",
            )
            .await;
            if expire {
                c.data.f.clock.advance(61);
                held.commit().await.unwrap();
                assert!(task.await.unwrap().is_err());
            } else {
                let error = tokio::time::timeout(std::time::Duration::from_secs(4), task)
                    .await
                    .unwrap()
                    .unwrap()
                    .unwrap_err();
                let JobError::Database(error) = error else {
                    panic!("A real lock timeout must be a database error")
                };
                assert_eq!(
                    error.as_database_error().and_then(|e| e.code()),
                    Some("55P03".into())
                );
                held.rollback().await.unwrap();
            }
            assert_eq!(
                rows(&mut c.data.f.worker.pool.acquire().await.unwrap()).await,
                before
            );
            assert_eq!(protected(&c.data.f).await, evidence);
            let next: i64 = sqlx::query_scalar("SELECT count(*) FROM jobs WHERE dedupe_key=$1")
                .bind(format!("notice.retention:continue:{id}"))
                .fetch_one(&c.data.f.worker.pool)
                .await
                .unwrap();
            assert_eq!(next, 0);
        }
        c.close().await;
    }
}
