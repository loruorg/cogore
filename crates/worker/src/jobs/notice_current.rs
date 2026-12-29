//! One private current-result page per job. This job does not send notices.
use crate::{Job, JobError, Worker};
use cogore_content::CorePack;
use cogore_db::notice_history::{self, Target, current};
use serde::Deserialize;
use uuid::Uuid;

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct Payload {
    checkpoint_id: Uuid,
    scan_token: Uuid,
    page: i64,
}

/// Only a pack loaded by the worker's trusted content boundary reaches this
/// constructor. The complete core binds same-label resource changes as well as
/// the selected level. No request can supply any part of the authority digest.
pub(crate) fn trusted_target(
    pack: &CorePack,
    level: &str,
) -> Result<current::CurrentTarget, JobError> {
    let built = pack.levels.get(level).ok_or(JobError::SourceChanged)?;
    let mut value = serde_json::to_value(pack).map_err(|_| JobError::Invalid)?;
    value.sort_all_objects();
    let bytes = serde_json::to_vec(&value).map_err(|_| JobError::Invalid)?;
    let authority = *blake3::hash(&bytes).as_bytes();
    current::CurrentTarget::from_trusted(
        Target {
            level,
            seed: &built.spec.seed.to_string(),
            sim: &pack.sim_version,
            content: &pack.content_version,
        },
        authority,
    )
    .map_err(Into::into)
}

impl Worker {
    pub(crate) async fn refresh_notice_current(&self, job: &Job) -> Result<(), JobError> {
        let input: Payload =
            serde_json::from_value(job.payload.clone()).map_err(|_| JobError::Invalid)?;
        if input.page < 0 {
            return Err(JobError::Invalid);
        }
        let pack = self.leaderboard_pack().await?;
        let mut read = self.pool.acquire().await?;
        let Some(hint) = current::hint(&mut read, input.checkpoint_id).await? else {
            return Ok(());
        };
        drop(read);
        let target = trusted_target(&pack, &hint.level)?;
        let mut tx = self.pool.begin().await?;
        notice_history::bounds(&mut tx).await?;
        let present: Option<Uuid> =
            sqlx::query_scalar("SELECT id FROM users WHERE id=$1 FOR NO KEY UPDATE")
                .bind(hint.owner)
                .fetch_optional(&mut *tx)
                .await?;
        if present.is_none() {
            return Ok(());
        }
        sqlx::query("SELECT pg_advisory_xact_lock_shared($1)")
            .bind(crate::leaderboards::VERSION_LOCK)
            .execute(&mut *tx)
            .await?;
        crate::leaderboards::check_version(&mut tx, &pack.content_version).await?;
        self.check_reverify_sim(&mut tx, &pack.sim_version).await?;
        if let Some(step) = current::load_step(
            &mut tx,
            hint.owner,
            input.checkpoint_id,
            input.scan_token,
            input.page,
            &target,
            self.clock.now(),
        )
        .await?
        {
            let page = step.scan(&mut tx).await?;
            if !current::advance(&mut tx, step, page, self.clock.now()).await? {
                return Err(JobError::Continue);
            }
        }
        // This also rolls back a generation restart and its continuation if
        // the lease expired while the worker waited for the owner or page.
        self.lock_stats_lease(job, &mut tx).await?;
        tx.commit().await?;
        Ok(())
    }
}
