//! One bounded idle display cleanup page. This job never sends email.
use crate::{Job, JobError, Worker};
use cogore_db::notice_history::{self, display};
use serde::Deserialize;
use time::Duration;
use uuid::Uuid;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Payload {
    owner: Uuid,
}

impl Worker {
    pub(crate) async fn refresh_idle_notice(&self, job: &Job) -> Result<(), JobError> {
        let input: Payload =
            serde_json::from_value(job.payload.clone()).map_err(|_| JobError::Invalid)?;
        let mut tx = self.pool.begin().await?;
        notice_history::bounds(&mut tx).await?;
        sqlx::query("SELECT notice_before_write()")
            .execute(&mut *tx)
            .await?;
        let present: Option<Uuid> =
            sqlx::query_scalar("SELECT id FROM users WHERE id=$1 FOR NO KEY UPDATE")
                .bind(input.owner)
                .fetch_optional(&mut *tx)
                .await?;
        if present.is_none() {
            return Ok(());
        }
        let key = format!("notice.idle.refresh:continue:{}", job.id);
        let committed: bool =
            sqlx::query_scalar("SELECT EXISTS(SELECT 1 FROM jobs WHERE dedupe_key=$1)")
                .bind(&key)
                .fetch_one(&mut *tx)
                .await?;
        if committed {
            return Ok(());
        }
        self.lock_stats_lease(job, &mut tx).await?;
        let now = self.clock.now();
        // Use the same post-lock time for both cleanup boundaries. After Ready,
        // refresh can remove at most one more row before inserting its item.
        let more = match display::prune(&mut tx, input.owner, now, 100).await? {
            display::Pruned::More => true,
            display::Pruned::Ready => {
                let state =
                    cogore_auth::notice_delivery::refresh(&mut tx, input.owner, now).await?;
                if let Some(state) = state.filter(|state| state.idle) {
                    sqlx::query_scalar("SELECT EXISTS(SELECT 1 FROM retention_notice_state s JOIN users u ON u.id=s.user_id WHERE u.id=$1 AND s.idle_epoch=$2 AND s.pause_notice_epoch<$2 AND u.prefs->'dailyReminder'='true'::jsonb)")
                        .bind(input.owner).bind(state.epoch).fetch_one(&mut *tx).await?
                } else {
                    false
                }
            }
        };
        if more {
            sqlx::query("INSERT INTO jobs(id,kind,payload,run_at,dedupe_key) VALUES($1,'notice.idle.refresh',$2,$3,$4) ON CONFLICT(dedupe_key) DO NOTHING")
                .bind(Uuid::now_v7()).bind(serde_json::json!({"owner":input.owner}))
                .bind(now+Duration::seconds(5)).bind(key).execute(&mut *tx).await?;
        }
        self.lock_stats_lease(job, &mut tx).await?;
        tx.commit().await?;
        Ok(())
    }
}
