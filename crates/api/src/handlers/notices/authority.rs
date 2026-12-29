//! Only server-loaded content can authorize a visible record.
use cogore_content::CorePack;
use cogore_db::notice_history::{Target, current};
use sqlx::PgConnection;

use super::{AppState, Failure, RequestId, unavailable};

pub(super) struct Authority<'a> {
    pack: &'a CorePack,
    digest: [u8; 32],
}
impl<'a> Authority<'a> {
    pub fn new(state: &'a AppState, id: &RequestId) -> Result<Self, Failure> {
        let pack = state.content.as_deref().ok_or_else(|| unavailable(id))?;
        // Keep the exact full-pack encoding used by notice_current. A request
        // cannot supply a digest, level source, seed or resource replacement.
        let mut value = serde_json::to_value(pack).map_err(|_| unavailable(id))?;
        value.sort_all_objects();
        let bytes = serde_json::to_vec(&value).map_err(|_| unavailable(id))?;
        Ok(Self {
            pack,
            digest: *blake3::hash(&bytes).as_bytes(),
        })
    }
    pub fn target(
        &self,
        level: &str,
        id: &RequestId,
    ) -> Result<Option<current::CurrentTarget>, Failure> {
        let Some(built) = self.pack.levels.get(level) else {
            return Ok(None);
        };
        current::CurrentTarget::from_trusted(
            Target {
                level,
                seed: &built.spec.seed.to_string(),
                sim: &self.pack.sim_version,
                content: &self.pack.content_version,
            },
            self.digest,
        )
        .map(Some)
        .map_err(|_| unavailable(id))
    }
    pub async fn lock_version(
        &self,
        connection: &mut PgConnection,
        id: &RequestId,
    ) -> Result<(), Failure> {
        // This is the same deployment lock used by leaderboard publication
        // and reverify. It follows the complete sorted account lock set.
        sqlx::query("SELECT pg_advisory_xact_lock_shared(72042)")
            .execute(&mut *connection)
            .await
            .map_err(|_| unavailable(id))?;
        for (key, expected) in [
            ("leaderboard.source_version", &self.pack.content_version),
            ("leaderboard.sim_version", &self.pack.sim_version),
        ] {
            let actual: Option<serde_json::Value> =
                sqlx::query_scalar("SELECT value FROM feature_flags WHERE key=$1")
                    .bind(key)
                    .fetch_optional(&mut *connection)
                    .await
                    .map_err(|_| unavailable(id))?;
            if actual.as_ref().and_then(serde_json::Value::as_str) != Some(expected.as_str()) {
                return Err(unavailable(id));
            }
        }
        Ok(())
    }
}
