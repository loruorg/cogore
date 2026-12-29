//! Real native source writes, daily seal, inbox HTTP and retention owner guard.
use super::*;

async fn blocked_by(f: &Fixture, blocker: i32, prefix: &str) -> i32 {
    tokio::time::timeout(std::time::Duration::from_secs(1), async {
        loop {
            let pid: Option<i32> = sqlx::query_scalar("SELECT pid FROM pg_stat_activity WHERE datname=current_database() AND $1=ANY(pg_blocking_pids(pid)) AND query LIKE $2 ORDER BY pid LIMIT 1")
                .bind(blocker).bind(format!("{prefix}%")).fetch_optional(&f.pool).await.unwrap();
            if let Some(pid) = pid { return pid; }
            tokio::task::yield_now().await;
        }
    }).await.expect("The real request must wait on the exact guard")
}

#[tokio::test]
async fn retention_waits_for_real_inbox_list_and_read_guards_before_removing_expired_native_records()
 {
    for method in ["GET", "POST"] {
        fixture(|f| Box::pin(async move {
            let c = Crossing::new(f, 0, false).await;
            f.clock.advance(86400);
            c.worker.schedule_record_seals().await.unwrap();
            for _ in 0..16 {
                let refresh = job(f, &c.worker, "notice.current.refresh", None).await;
                let seal = job(f, &c.worker, "notice.record.seal", None).await;
                if !refresh && !seal { break; }
            }
            let notice: Uuid = sqlx::query_scalar("SELECT id FROM retention_notices WHERE user_id=$1 AND kind='friendRecordBeaten'")
                .bind(c.owner).fetch_one(&f.pool).await.unwrap();
            // Sign in again near the display limit. The real session remains
            // active when the request crosses that limit under its guard.
            f.clock.advance(88 * 86400);
            let cookie = f.signin("cross-owner@example.com").await;
            let visible = page(f, &cookie, None).await;
            assert_eq!(visible["items"].as_array().unwrap().len(), 1);
            assert_eq!(visible["items"][0]["id"], notice.to_string());
            let before = c.snapshot(f).await;
            let history: Value = sqlx::query_scalar("SELECT jsonb_agg(to_jsonb(h) ORDER BY run_id,revision) FROM notice_run_history h")
                .fetch_one(&f.pool).await.unwrap();
            let mut held = f.pool.begin().await.unwrap();
            sqlx::query("SELECT pg_advisory_xact_lock(72042)").execute(&mut *held).await.unwrap();
            let held_pid: i32 = sqlx::query_scalar("SELECT pg_backend_pid()").fetch_one(&mut *held).await.unwrap();
            let path = if method == "GET" { "/v1/me/notices".to_owned() } else { format!("/v1/me/notices/{notice}/read") };
            let request = f.request(method, &path, Some(&cookie));
            let inbox = tokio::spawn(async move { request.send().await.unwrap() });
            let inbox_pid = blocked_by(f, held_pid, "SELECT pg_advisory_xact_lock_shared(72042)").await;
            f.clock.advance(3 * 86400);
            let id = Uuid::now_v7();
            let lease = Uuid::now_v7();
            let payload = json!({"phase":"batches","sweepDay":f.clock.now().date().to_string(),"after":null});
            sqlx::query("INSERT INTO jobs(id,kind,payload,run_at,status,attempts,lease_id,locked_until) VALUES($1,'notice.retention',$2,$3,'running',1,$4,$5)")
                .bind(id).bind(&payload).bind(f.clock.now()).bind(lease).bind(f.clock.now()+Duration::seconds(60))
                .execute(&f.pool).await.unwrap();
            let retention_job = Job { id, lease, kind: "notice.retention".into(), payload, attempt: 1, max_attempts: 4 };
            let worker = c.worker.clone();
            let cleanup = tokio::spawn(async move { worker.dispatch(&retention_job).await });
            blocked_by(f, inbox_pid, "SELECT id FROM users WHERE id=ANY").await;
            assert_eq!(c.snapshot(f).await, before);
            held.commit().await.unwrap();
            let result = assert_status(inbox.await.unwrap(), if method == "GET" { 200 } else { 404 }).await;
            if method == "GET" { assert_eq!(result["items"], json!([])); }
            cleanup.await.unwrap().unwrap();
            let after = c.snapshot(f).await;
            assert!(after["batches"].is_null());
            assert!(after["refs"].is_null());
            assert!(after["notices"].is_null());
            let unchanged: Value = sqlx::query_scalar("SELECT jsonb_agg(to_jsonb(h) ORDER BY run_id,revision) FROM notice_run_history h")
                .fetch_one(&f.pool).await.unwrap();
            assert_eq!(unchanged, history);
            let next: i64 = sqlx::query_scalar("SELECT count(*) FROM jobs WHERE dedupe_key=$1")
                .bind(format!("notice.retention:continue:{id}")).fetch_one(&f.pool).await.unwrap();
            assert_eq!(next, 1);
            assert_eq!(page(f, &cookie, None).await["items"], json!([]));
            read(f, &cookie, notice, 404).await;
        })).await;
    }
}
