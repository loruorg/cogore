//! Real account deletion and sign-in cancellation against retention row locks.
use super::friend_digest::{Case, claim};
use super::*;
use cogore_auth::{AuthError, AuthService, RequestMeta, SignIn};
use cogore_worker::Job;
use serde_json::Value;

pub(super) fn copy_job(job: &Job) -> Job {
    Job {
        id: job.id,
        kind: job.kind.clone(),
        payload: job.payload.clone(),
        lease: job.lease,
        attempt: job.attempt,
        max_attempts: job.max_attempts,
    }
}

pub(super) async fn blocked(pool: &sqlx::PgPool, blocker: i32, query: &str) -> i32 {
    tokio::time::timeout(std::time::Duration::from_secs(1), async {
        loop {
            let pid: Option<i32> = sqlx::query_scalar("SELECT pid FROM pg_stat_activity WHERE datname=current_database() AND $1=ANY(pg_blocking_pids(pid)) AND query LIKE $2 ORDER BY pid LIMIT 1")
                .bind(blocker).bind(format!("{query}%")).fetch_optional(pool).await.unwrap();
            if let Some(pid) = pid { return pid; }
            tokio::task::yield_now().await;
        }
    }).await.expect("The exact database lock wait must be observed")
}

async fn pid(tx: &mut sqlx::Transaction<'_, sqlx::Postgres>) -> i32 {
    sqlx::query_scalar("SELECT pg_backend_pid()")
        .fetch_one(&mut **tx)
        .await
        .unwrap()
}

async fn prepare(c: &Case, phase: &str) -> (Job, time::OffsetDateTime) {
    c.data.f.clock.advance(100 * 86400);
    let requested = c.data.f.clock.now() - Duration::days(7);
    sqlx::query("UPDATE users SET deleted_at=$2 WHERE id=$1")
        .bind(c.data.peer)
        .bind(requested)
        .execute(&c.data.f.worker.pool)
        .await
        .unwrap();
    let id = c
        .data
        .f
        .enqueue(
            "notice.retention",
            json!({
                "phase":phase,"sweepDay":c.data.f.clock.now().date().to_string(),"after":null
            }),
        )
        .await;
    (claim(&c.data.f, id).await, requested)
}

async fn history(c: &Case, owner: Uuid) -> Value {
    sqlx::query_scalar("SELECT jsonb_build_object('runs',(SELECT jsonb_agg(to_jsonb(h) ORDER BY run_id,revision) FROM notice_run_history h WHERE user_id=$1),'evaluations',(SELECT jsonb_agg(to_jsonb(h) ORDER BY run_id,sim_version,content_version,revision) FROM notice_evaluation_history h WHERE user_id=$1),'origins',(SELECT jsonb_agg(to_jsonb(h) ORDER BY run_id) FROM notice_run_origins h WHERE user_id=$1),'current',(SELECT jsonb_agg(to_jsonb(h) ORDER BY id) FROM notice_current_checkpoints h WHERE user_id=$1))")
        .bind(owner).fetch_one(&c.data.f.worker.pool).await.unwrap()
}

async fn continuation(c: &Case, job: &Job) {
    let count: i64 = sqlx::query_scalar("SELECT count(*) FROM jobs WHERE dedupe_key=$1")
        .bind(format!("notice.retention:continue:{}", job.id))
        .fetch_one(&c.data.f.worker.pool)
        .await
        .unwrap();
    assert_eq!(count, 1);
}

async fn deletion_result(c: &Case, held_foreign: &Value) {
    let exists: bool = sqlx::query_scalar("SELECT EXISTS(SELECT 1 FROM users WHERE id=$1)")
        .bind(c.data.peer)
        .fetch_one(&c.data.f.worker.pool)
        .await
        .unwrap();
    assert!(!exists);
    let owner: Option<Uuid> = sqlx::query_scalar("SELECT user_id FROM runs WHERE id=$1")
        .bind(c.data.source)
        .fetch_one(&c.data.f.worker.pool)
        .await
        .unwrap();
    assert_eq!(owner, None);
    for table in [
        "notice_run_history",
        "notice_evaluation_history",
        "notice_run_origins",
        "notice_record_sources",
        "notice_current_checkpoints",
        "retention_notice_state",
    ] {
        let count: i64 = sqlx::query_scalar(sqlx::AssertSqlSafe(format!(
            "SELECT count(*) FROM {table} WHERE user_id=$1"
        )))
        .bind(c.data.peer)
        .fetch_one(&c.data.f.worker.pool)
        .await
        .unwrap();
        assert_eq!(count, 0, "{table}");
    }
    let orphan: bool = sqlx::query_scalar("SELECT EXISTS(SELECT 1 FROM notice_record_decisions d LEFT JOIN notice_record_sources s ON s.source_run_id=d.source_run_id WHERE s.source_run_id IS NULL)")
        .fetch_one(&c.data.f.worker.pool).await.unwrap();
    assert!(!orphan);
    assert_eq!(history(c, c.owner).await, *held_foreign);
}

#[tokio::test]
async fn due_account_deletion_before_retention_owner_lock_keeps_foreign_history_and_anonymous_runs()
{
    let c = Case::new().await;
    c.warm().await;
    let foreign = history(&c, c.owner).await;
    let (job, requested) = prepare(&c, "sources").await;
    // Hold only the source. The real deletion takes its owner lock and then
    // waits here. Retention must wait behind that real account operation.
    let mut held = c.data.f.worker.pool.begin().await.unwrap();
    sqlx::query(
        "SELECT source_run_id FROM notice_record_sources WHERE source_run_id=$1 FOR UPDATE",
    )
    .bind(c.data.source)
    .fetch_one(&mut *held)
    .await
    .unwrap();
    let held_pid = pid(&mut held).await;
    let pool = c.data.f.worker.pool.clone();
    let owner = c.data.peer;
    let now = c.data.f.clock.now();
    let deletion = tokio::spawn(async move {
        cogore_db::delete_account_if_due(&pool, owner, requested.unix_timestamp(), now).await
    });
    let delete_pid = blocked(
        &c.data.f.worker.pool,
        held_pid,
        "DELETE FROM notice_record_sources",
    )
    .await;
    let worker = c.data.worker.clone();
    let copy = copy_job(&job);
    let retention = tokio::spawn(async move { worker.dispatch(&copy).await });
    blocked(
        &c.data.f.worker.pool,
        delete_pid,
        "SELECT id FROM users WHERE id=ANY",
    )
    .await;
    held.commit().await.unwrap();
    assert!(deletion.await.unwrap().unwrap());
    retention.await.unwrap().unwrap();
    continuation(&c, &job).await;
    deletion_result(&c, &foreign).await;
    c.close().await;
}

#[tokio::test]
async fn due_account_deletion_waits_for_retention_and_drains_remaining_decisions() {
    let c = Case::new().await;
    c.warm().await;
    let foreign = history(&c, c.owner).await;
    let (job, requested) = prepare(&c, "decisions").await;
    let mut held = c.data.f.worker.pool.begin().await.unwrap();
    sqlx::query("SELECT id FROM jobs WHERE id=$1 FOR UPDATE")
        .bind(job.id)
        .fetch_one(&mut *held)
        .await
        .unwrap();
    let held_pid = pid(&mut held).await;
    let worker = c.data.worker.clone();
    let copy = copy_job(&job);
    let retention = tokio::spawn(async move { worker.dispatch(&copy).await });
    let retention_pid = blocked(
        &c.data.f.worker.pool,
        held_pid,
        "SELECT locked_until FROM jobs",
    )
    .await;
    let pool = c.data.f.worker.pool.clone();
    let owner = c.data.peer;
    let now = c.data.f.clock.now();
    let deletion = tokio::spawn(async move {
        cogore_db::delete_account_if_due(&pool, owner, requested.unix_timestamp(), now).await
    });
    blocked(
        &c.data.f.worker.pool,
        retention_pid,
        "SELECT deleted_at FROM users",
    )
    .await;
    held.commit().await.unwrap();
    retention.await.unwrap().unwrap();
    assert!(deletion.await.unwrap().unwrap());
    continuation(&c, &job).await;
    deletion_result(&c, &foreign).await;
    c.close().await;
}

struct NoMail;
impl cogore_auth::email::EmailSender for NoMail {
    fn send(
        &self,
        _: cogore_auth::email::EmailMessage,
    ) -> std::pin::Pin<Box<dyn std::future::Future<Output = Result<(), AuthError>> + Send + '_>>
    {
        Box::pin(async { panic!("Session cancellation must not send mail") })
    }
}

async fn auth(c: &Case) -> AuthService {
    let keys = Config::from_values([
        ("APP_ENV".into(), "dev".into()),
        (
            "SESSION_PEPPER".into(),
            "local-retention-session-pepper-32bytes".into(),
        ),
        (
            "EMAIL_CODE_PEPPER".into(),
            "local-retention-email-pepper-32bytes".into(),
        ),
        (
            "TOTP_ENC_KEY".into(),
            cogore_auth::crypto::encode(&[27; 32]),
        ),
    ])
    .unwrap();
    let mut config = c.data.f.config.clone();
    config.session_pepper = keys.session_pepper;
    config.email_code_pepper = keys.email_code_pepper;
    config.totp_enc_key = keys.totp_enc_key;
    let redis = cogore_common::redis_conn::Redis::connect(
        redis::Client::open(std::env::var("TEST_REDIS_URL").unwrap()).unwrap(),
    )
    .await
    .unwrap();
    AuthService::new(
        c.data.f.worker.pool.clone(),
        redis,
        c.data.f.clock.clone(),
        Arc::new(config),
        Arc::new(NoMail),
    )
    .unwrap()
}

#[tokio::test]
async fn real_signin_cancels_due_deletion_after_retention_releases_the_owner() {
    let c = Case::new().await;
    c.warm().await;
    let (job, requested) = prepare(&c, "decisions").await;
    let peer_history = history(&c, c.data.peer).await;
    let foreign = history(&c, c.owner).await;
    let auth = auth(&c).await;
    let mut held = c.data.f.worker.pool.begin().await.unwrap();
    sqlx::query("SELECT id FROM jobs WHERE id=$1 FOR UPDATE")
        .bind(job.id)
        .fetch_one(&mut *held)
        .await
        .unwrap();
    let held_pid = pid(&mut held).await;
    let worker = c.data.worker.clone();
    let copy = copy_job(&job);
    let retention = tokio::spawn(async move { worker.dispatch(&copy).await });
    let retention_pid = blocked(
        &c.data.f.worker.pool,
        held_pid,
        "SELECT locked_until FROM jobs",
    )
    .await;
    let owner = c.data.peer;
    let service = auth.clone();
    let cancellation = tokio::spawn(async move {
        service
            .create_session(
                owner,
                false,
                &RequestMeta {
                    ip: "127.0.0.1".into(),
                    device_label: "Retention race".into(),
                    country: None,
                },
            )
            .await
    });
    let signin_pid = blocked(
        &c.data.f.worker.pool,
        retention_pid,
        "SELECT role,email::text,email_verified_at FROM users",
    )
    .await;
    let pool = c.data.f.worker.pool.clone();
    let now = c.data.f.clock.now();
    let deletion = tokio::spawn(async move {
        cogore_db::delete_account_if_due(&pool, owner, requested.unix_timestamp(), now).await
    });
    // The delete request is behind the real sign-in lock request. No timing
    // sleep is used to infer which operation owns the account next.
    blocked(
        &c.data.f.worker.pool,
        signin_pid,
        "SELECT deleted_at FROM users",
    )
    .await;
    held.commit().await.unwrap();
    retention.await.unwrap().unwrap();
    let SignIn::Session { token, session, .. } = cancellation.await.unwrap().unwrap() else {
        panic!("The fixture has no second factor")
    };
    assert_eq!(session.user_id, owner);
    assert!(!deletion.await.unwrap().unwrap());
    assert_eq!(auth.authenticate(&token).await.unwrap().user_id, owner);
    let deleted: Option<time::OffsetDateTime> =
        sqlx::query_scalar("SELECT deleted_at FROM users WHERE id=$1")
            .bind(owner)
            .fetch_one(&c.data.f.worker.pool)
            .await
            .unwrap();
    assert_eq!(deleted, None);
    continuation(&c, &job).await;
    assert_eq!(history(&c, owner).await, peer_history);
    assert_eq!(history(&c, c.owner).await, foreign);
    let decisions: i64 =
        sqlx::query_scalar("SELECT count(*) FROM notice_record_decisions WHERE source_run_id=$1")
            .bind(c.data.source)
            .fetch_one(&c.data.f.worker.pool)
            .await
            .unwrap();
    assert_eq!(decisions, 0);
    c.close().await;
}
