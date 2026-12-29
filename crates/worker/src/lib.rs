use cogore_common::{clock::Clock, config::Config};
use object_store::{ObjectStoreExt, aws::AmazonS3, path::Path};
use serde::Deserialize;
use sqlx::Row;
use std::sync::Arc;
use time::{Duration, OffsetDateTime};
use uuid::Uuid;

#[path = "jobs/cache.rs"]
mod cache;
mod cards;
#[path = "jobs/code_review.rs"]
mod code_review;
pub mod daily;
pub mod discord;
mod duel;
#[path = "jobs/leaderboards.rs"]
mod leaderboards;
#[path = "jobs/marks.rs"]
mod marks;
mod moderation;
#[path = "jobs/notice_current.rs"]
mod notice_current;
#[path = "jobs/notice_digest.rs"]
mod notice_digest;
#[path = "jobs/notice_idle.rs"]
mod notice_idle;
#[path = "jobs/notice_retention.rs"]
mod notice_retention;
#[path = "jobs/notice_seal.rs"]
mod notice_seal;
#[path = "jobs/notify.rs"]
mod notify;
#[path = "jobs/privacy_retention.rs"]
pub mod privacy_retention;
#[path = "jobs/record_notices.rs"]
mod record_notices;
#[path = "jobs/report_triage.rs"]
mod report_triage;
#[path = "jobs/reverify.rs"]
mod reverify;
#[path = "jobs/seasons.rs"]
pub mod seasons;
mod security;
#[path = "jobs/stars.rs"]
pub mod stars;
#[path = "jobs/stats.rs"]
mod stats;
pub mod telegram;

#[derive(Debug, thiserror::Error)]
pub enum JobError {
    #[error("Sync storage is unavailable")]
    Redis(#[from] redis::RedisError),
    #[error("Job storage is unavailable")]
    Database(#[from] sqlx::Error),
    #[error("Object storage is unavailable")]
    Storage(#[from] object_store::Error),
    #[error("The job payload is invalid")]
    Invalid,
    #[error("The job type is not implemented")]
    Unsupported,
    #[error("Object storage is not configured")]
    NotConfigured,
    #[error("The job lease was lost")]
    LeaseLost,
    #[error("The leaderboard source version changed")]
    SourceChanged,
    #[error("The bounded job page is complete")]
    Continue,
    #[error("Notice storage is full")]
    NoticeDeferred,
    #[error("Email delivery is uncertain")]
    DeliveryUncertain,
    #[error("Daily content is unavailable")]
    Daily(#[from] daily::DailyError),
    #[error("Email delivery is unavailable")]
    Mail(#[from] cogore_auth::AuthError),
}

#[derive(Clone)]
pub struct Worker {
    pub pool: sqlx::PgPool,
    pub clock: Arc<dyn Clock>,
    redis: Option<redis::Client>,
    namespace: String,
    card_renders: Arc<tokio::sync::Semaphore>,
    private: Option<Arc<AmazonS3>>,
    public: Option<Arc<AmazonS3>>,
    config: Arc<Config>,
    daily_content: Arc<tokio::sync::OnceCell<Arc<daily::Source>>>,
    leaderboard_content: Arc<tokio::sync::OnceCell<Arc<cogore_content::CorePack>>>,
    heartbeat_period: std::time::Duration,
    #[cfg(feature = "integration-tests")]
    reminder_send_gate: Option<(Arc<tokio::sync::Notify>, Arc<tokio::sync::Semaphore>)>,
    #[cfg(feature = "integration-tests")]
    digest_send_gate: Option<(Arc<tokio::sync::Notify>, Arc<tokio::sync::Semaphore>)>,
    #[cfg(feature = "integration-tests")]
    digest_prepared_gate: Option<(Arc<tokio::sync::Notify>, Arc<tokio::sync::Semaphore>)>,
    #[cfg(feature = "integration-tests")]
    reverify_write_gate: Option<(Arc<tokio::sync::Notify>, Arc<tokio::sync::Semaphore>)>,
}
#[derive(Debug)]
pub struct Job {
    pub id: Uuid,
    pub kind: String,
    pub payload: serde_json::Value,
    pub attempt: i32,
    pub max_attempts: i32,
    pub lease: Uuid,
}

impl Worker {
    pub fn new(
        pool: sqlx::PgPool,
        clock: Arc<dyn Clock>,
        config: &Config,
    ) -> Result<Self, JobError> {
        Ok(Self {
            config: Arc::new(config.clone()),
            daily_content: Arc::new(tokio::sync::OnceCell::new()),
            leaderboard_content: Arc::new(tokio::sync::OnceCell::new()),
            heartbeat_period: std::time::Duration::from_secs(20),
            #[cfg(feature = "integration-tests")]
            reminder_send_gate: None,
            #[cfg(feature = "integration-tests")]
            digest_send_gate: None,
            #[cfg(feature = "integration-tests")]
            digest_prepared_gate: None,
            #[cfg(feature = "integration-tests")]
            reverify_write_gate: None,
            redis: config
                .redis_url
                .as_ref()
                .map(|url| redis::Client::open(url.expose()))
                .transpose()?,
            namespace: config.redis_namespace.clone(),
            card_renders: Arc::new(tokio::sync::Semaphore::new(2)),
            pool,
            clock,
            private: cogore_common::storage::private(config)?.map(Arc::new),
            public: cogore_common::storage::public(config)?.map(Arc::new),
        })
    }
    /// A trusted in-process fixture only. This API does not exist in production builds.
    #[cfg(feature = "integration-tests")]
    pub fn set_daily_source_for_test(&self, source: daily::Source) -> Result<(), JobError> {
        self.daily_content
            .set(Arc::new(source))
            .map_err(|_| JobError::Invalid)
    }
    pub async fn schedule_cleanup(&self) -> Result<(), JobError> {
        let now = self.clock.now();
        sqlx::query("INSERT INTO jobs(id,kind,payload,run_at,dedupe_key) VALUES($1,'cleanup','{}',$2,$3) ON CONFLICT(dedupe_key) DO NOTHING")
            .bind(Uuid::now_v7()).bind(now).bind(format!("cleanup:{}",now.date())).execute(&self.pool).await?;
        self.schedule_privacy_retention().await
    }
    pub async fn claim(&self) -> Result<Option<Job>, JobError> {
        let now = self.clock.now();
        let lease = Uuid::now_v7();
        sqlx::query("UPDATE jobs SET status='failed',locked_until=NULL,lease_id=NULL,last_error='Worker lease expired after final attempt' WHERE status='running' AND locked_until<=$1 AND attempts>=max_attempts").bind(now).execute(&self.pool).await?;
        let row=sqlx::query("UPDATE jobs SET status='running',attempts=attempts+1,locked_until=$2,lease_id=$3 WHERE id=(SELECT id FROM jobs WHERE run_at<=$1 AND attempts<max_attempts AND (status='pending' OR (status='running' AND locked_until<=$1)) ORDER BY run_at,id FOR UPDATE SKIP LOCKED LIMIT 1) RETURNING id,kind,payload,attempts,max_attempts")
            .bind(now).bind(now+Duration::seconds(60)).bind(lease).fetch_optional(&self.pool).await?;
        Ok(row.map(|row| Job {
            id: row.get("id"),
            kind: row.get("kind"),
            payload: row.get("payload"),
            attempt: row.get("attempts"),
            max_attempts: row.get("max_attempts"),
            lease,
        }))
    }
    pub async fn renew(&self, job: &Job) -> Result<(), JobError> {
        let now = self.clock.now();
        let result=sqlx::query("UPDATE jobs SET locked_until=$1 WHERE id=$2 AND lease_id=$3 AND status='running' AND locked_until>$4").bind(now+Duration::seconds(60)).bind(job.id).bind(job.lease).bind(now).execute(&self.pool).await?;
        if result.rows_affected() == 1 {
            Ok(())
        } else {
            Err(JobError::LeaseLost)
        }
    }
    pub async fn finish(&self, job: &Job, result: Result<(), JobError>) -> Result<(), JobError> {
        if matches!(result, Err(JobError::NoticeDeferred)) {
            let changed=sqlx::query("UPDATE jobs SET status='pending',run_at=$4,attempts=GREATEST(attempts-1,0),last_error='Notice token limit',locked_until=NULL,lease_id=NULL WHERE id=$1 AND lease_id=$2 AND status='running' AND locked_until>$3")
                .bind(job.id).bind(job.lease).bind(self.clock.now()).bind(self.clock.now()+Duration::hours(1)).execute(&self.pool).await?;
            return if changed.rows_affected() == 1 {
                Ok(())
            } else {
                Err(JobError::LeaseLost)
            };
        }
        if matches!(result, Err(JobError::Continue)) {
            let changed = sqlx::query("UPDATE jobs SET status='pending',run_at=$3,attempts=GREATEST(attempts-1,0),last_error=NULL,locked_until=NULL,lease_id=NULL WHERE id=$1 AND lease_id=$2 AND status='running' AND locked_until>$3")
                .bind(job.id).bind(job.lease).bind(self.clock.now()).execute(&self.pool).await?;
            return if changed.rows_affected() == 1 {
                Ok(())
            } else {
                Err(JobError::LeaseLost)
            };
        }
        if job.kind == "daily.generate"
            && let Err(JobError::Daily(daily::DailyError::Provider(error))) = &result
            && error.is_transient()
        {
            return self
                .retry_daily_generation(job, error.retry_after_seconds())
                .await;
        }
        let (status, run_at, error) = match result {
            Ok(()) => ("done", self.clock.now(), None),
            Err(error) => {
                // Store only a stable error category. Provider errors can contain signed URLs.
                let message = match error {
                    JobError::Invalid => "Invalid payload",
                    JobError::Unsupported => "Unsupported job type",
                    JobError::NotConfigured => "Object storage not configured",
                    JobError::Database(_) => "Database unavailable",
                    JobError::Redis(_) => "Sync storage error",
                    JobError::Storage(_) => "Object storage unavailable",
                    JobError::LeaseLost => "Lease lost",
                    JobError::SourceChanged => "Leaderboard source changed",
                    JobError::Continue => "Bounded job continuation",
                    JobError::NoticeDeferred => "Notice token limit",
                    JobError::DeliveryUncertain => "Delivery uncertain",
                    JobError::Daily(_) => "Daily content unavailable",
                    JobError::Mail(_) => "Email delivery unavailable",
                };
                let terminal = job.attempt >= job.max_attempts
                    || matches!(
                        error,
                        JobError::Invalid
                            | JobError::Unsupported
                            | JobError::SourceChanged
                            | JobError::DeliveryUncertain
                    );
                (
                    if terminal { "failed" } else { "pending" },
                    self.clock.now() + Duration::seconds(retry_delay(job.attempt)),
                    Some(message),
                )
            }
        };
        let changed=sqlx::query("UPDATE jobs SET status=$1,run_at=$2,last_error=$3,locked_until=NULL,lease_id=NULL WHERE id=$4 AND lease_id=$5 AND status='running' AND locked_until>$6")
            .bind(status).bind(run_at).bind(error).bind(job.id).bind(job.lease).bind(self.clock.now()).execute(&self.pool).await?;
        if changed.rows_affected() != 1 {
            return Err(JobError::LeaseLost);
        }
        tracing::info!(job_id=%job.id,kind=%job.kind,status,attempt=job.attempt,"Job finished");
        Ok(())
    }
    pub async fn run_once(&self) -> Result<bool, JobError> {
        let Some(job) = self.claim().await? else {
            return Ok(false);
        };
        let mut work = std::pin::pin!(self.dispatch(&job));
        let heartbeat = async {
            let mut interval = tokio::time::interval(self.heartbeat_period);
            interval.tick().await;
            loop {
                interval.tick().await;
                if let Err(error) = self.renew(&job).await {
                    break error;
                }
            }
        };
        // Renewal can wait for dispatch's short job-row transaction. Keep
        // polling dispatch so it can commit and release that row lock.
        let result = tokio::select! {
            result=&mut work=>result,
            error=heartbeat=>return Err(error),
        };
        self.finish(&job, result).await?;
        Ok(true)
    }
    #[cfg(feature = "integration-tests")]
    pub fn with_heartbeat_for_test(mut self, period: std::time::Duration) -> Self {
        assert!(
            (std::time::Duration::from_millis(10)..=std::time::Duration::from_secs(20))
                .contains(&period)
        );
        self.heartbeat_period = period;
        self
    }
    pub async fn dispatch(&self, job: &Job) -> Result<(), JobError> {
        match job.kind.as_str() {
            "notice.current.refresh" => self.refresh_notice_current(job).await,
            "notice.idle.refresh" => self.refresh_idle_notice(job).await,
            "notice.record.seal" => self.seal_record_notice(job).await,
            "notice.record.source" => self.record_notice_source(job).await,
            "notice.retention" => self.retain_notices(job).await,
            "marks.daily" => self.daily_marks(job).await,
            "season.standings" => self.season_standings(job).await,
            "runs.reverify" => self.reverify_runs(job).await,
            "lb.snapshot" => self.snapshot_leaderboards(job).await,
            "email.daily_reminder" => self.daily_reminder(job).await,
            "email.friend_digest" => self.friend_digest(job).await,
            "stats.histograms" => self.refresh_histograms(job).await,
            "og.render" => self.render_share_card(job).await,
            "account.security_notice" | "account.recovery_notice" => {
                self.security_notice(job).await
            }
            "duel.judge" => self.judge_duel(job).await,
            "duel.chaos.tick" => self.tick_chaos(job).await,
            "duel.settle" => self.settle_duel(job).await,
            "feedback.triage" => self.feedback_triage(job).await,
            "report.triage" => self.report_triage(job).await,
            "code.debrief" => self.code_review(job, code_review::Stage::Debrief).await,
            "code.grade" => self.code_review(job, code_review::Stage::Grade).await,
            "room.notify" => self.notify_room(job).await,
            "daily.generate" | "daily.translate" | "daily.publish" | "daily.fallback"
            | "daily.requeue" => self.dispatch_daily(job).await,
            "account.delete" => {
                #[derive(Deserialize)]
                #[serde(rename_all = "camelCase", deny_unknown_fields)]
                struct Payload {
                    user_id: Uuid,
                    requested_at: i64,
                }
                let payload: Payload =
                    serde_json::from_value(job.payload.clone()).map_err(|_| JobError::Invalid)?;
                cogore_db::delete_account_if_due(
                    &self.pool,
                    payload.user_id,
                    payload.requested_at,
                    self.clock.now(),
                )
                .await?;
                Ok(())
            }
            "sync.delete" => {
                let doc = job
                    .payload
                    .get("docId")
                    .and_then(serde_json::Value::as_str)
                    .filter(|id| {
                        id.len() == 12 && id.bytes().all(|byte| byte.is_ascii_alphanumeric())
                    })
                    .ok_or(JobError::Invalid)?;
                let active: bool = sqlx::query_scalar(
                    "SELECT EXISTS(SELECT 1 FROM boards WHERE id=$1 AND deleted_at IS NULL)",
                )
                .bind(doc)
                .fetch_one(&self.pool)
                .await?;
                if active {
                    return Err(JobError::Invalid);
                }
                let mut redis = self
                    .redis
                    .as_ref()
                    .ok_or(JobError::NotConfigured)?
                    .get_multiplexed_async_connection()
                    .await?;
                let _: i64 = redis::Script::new(
                    "redis.call('SET',KEYS[1],'1','EX',86400);return redis.call('DEL',KEYS[2])",
                )
                .key(format!("{}:ydoc:deleted:{doc}", self.namespace))
                .key(format!("{}:ydoc:log:{doc}", self.namespace))
                .invoke_async(&mut redis)
                .await?;
                Ok(())
            }
            "storage.delete" | "storage.delete_unclaimed" => {
                #[derive(Deserialize)]
                #[serde(deny_unknown_fields)]
                struct Payload {
                    bucket: String,
                    key: String,
                }
                let payload: Payload =
                    serde_json::from_value(job.payload.clone()).map_err(|_| JobError::Invalid)?;
                let store = match payload.bucket.as_str() {
                    "private" => &self.private,
                    "public" => &self.public,
                    _ => return Err(JobError::Invalid),
                }
                .as_ref()
                .ok_or(JobError::NotConfigured)?;
                if payload.key.is_empty()
                    || payload.key.starts_with('/')
                    || payload
                        .key
                        .split('/')
                        .any(|part| part == ".." || part.is_empty())
                {
                    return Err(JobError::Invalid);
                }
                if job.kind == "storage.delete_unclaimed" {
                    let claimed: bool =
                        sqlx::query_scalar("SELECT EXISTS(SELECT 1 FROM runs WHERE board_key=$1) OR EXISTS(SELECT 1 FROM boards WHERE r2_key=$1 AND deleted_at IS NULL) OR EXISTS(SELECT 1 FROM duels WHERE core_key=$1)")
                            .bind(&payload.key)
                            .fetch_one(&self.pool)
                            .await?;
                    if claimed {
                        return Ok(());
                    }
                }
                let path = Path::parse(&payload.key).map_err(|_| JobError::Invalid)?;
                match store.delete(&path).await {
                    Ok(()) | Err(object_store::Error::NotFound { .. }) => {}
                    Err(error) => return Err(error.into()),
                }
                sqlx::query("DELETE FROM account_exports WHERE object_key=$1")
                    .bind(&payload.key)
                    .execute(&self.pool)
                    .await?;
                Ok(())
            }
            "cleanup" => self.cleanup().await,
            "privacy.retention" => self.privacy_retention(job).await,
            "privacy.erase_cache" => self.erase_account_cache(job).await,
            _ => Err(JobError::Unsupported),
        }
    }
    pub async fn cleanup(&self) -> Result<(), JobError> {
        let now = self.clock.now();
        let accounts =
            sqlx::query("SELECT id,deleted_at FROM users WHERE deleted_at<=$1 ORDER BY id")
                .bind(now - Duration::days(7))
                .fetch_all(&self.pool)
                .await?;
        for account in accounts {
            let user: Uuid = account.get("id");
            let requested: OffsetDateTime = account.get("deleted_at");
            cogore_db::delete_account_if_due(&self.pool, user, requested.unix_timestamp(), now)
                .await?;
        }
        let mut tx = self.pool.begin().await?;
        for query in [
            "DELETE FROM email_codes WHERE expires_at<=$1",
            "DELETE FROM sessions WHERE expires_at<=$1 OR idle_expires_at<=$1",
            "DELETE FROM pending_mfa WHERE expires_at<=$1",
            "DELETE FROM auth_flows WHERE expires_at<=$1",
            "DELETE FROM account_recovery WHERE expires_at<=$1",
            "DELETE FROM room_invites WHERE expires_at<=$1",
        ] {
            sqlx::query(sqlx::AssertSqlSafe(query))
                .bind(now)
                .execute(&mut *tx)
                .await?;
        }
        let exports = sqlx::query("SELECT id,object_key FROM account_exports WHERE expires_at<=$1")
            .bind(now)
            .fetch_all(&mut *tx)
            .await?;
        for export in exports {
            let id: Uuid = export.get("id");
            let key: String = export.get("object_key");
            sqlx::query("INSERT INTO jobs(id,kind,payload,run_at,dedupe_key) VALUES($1,'storage.delete',$2,$3,$4) ON CONFLICT(dedupe_key) DO NOTHING").bind(Uuid::now_v7()).bind(serde_json::json!({"bucket":"private","key":key})).bind(now).bind(format!("export.delete:{id}")).execute(&mut *tx).await?;
        }
        // A closed room has no active members. Keep its text for 30 days before cleanup.
        sqlx::query("DELETE FROM rooms WHERE closed_at<$1")
            .bind(now - Duration::days(30))
            .execute(&mut *tx)
            .await?;
        sqlx::query("DELETE FROM audit_log WHERE created_at<=$1")
            .bind(now - Duration::days(400))
            .execute(&mut *tx)
            .await?;
        sqlx::query(
            "UPDATE audit_log SET ip_hash=NULL WHERE ip_hash IS NOT NULL AND created_at<=$1",
        )
        .bind(now - Duration::days(90))
        .execute(&mut *tx)
        .await?;
        tx.commit().await?;
        Ok(())
    }
}
fn retry_delay(attempt: i32) -> i64 {
    (30_i64.saturating_mul(2_i64.saturating_pow(attempt.saturating_sub(1).clamp(0, 10) as u32)))
        .min(3600)
}
#[cfg(test)]
mod tests {
    #[test]
    fn retries_back_off_with_a_limit() {
        assert_eq!(super::retry_delay(1), 30);
        assert_eq!(super::retry_delay(2), 60);
        assert_eq!(super::retry_delay(20), 3600);
    }
}
