//! Trusted write-side awards. Reads never create or reconstruct achievements.
use crate::RequestId;
use cogore_db::marks::{Kind, award};
use serde_json::json;
use sqlx::{PgConnection, Row};
use time::OffsetDateTime;
use uuid::Uuid;

use crate::http::Failure;
use cogore_common::error::ApiError;

/// Called only for a new three-star campaign best on its authored seed.
pub(crate) async fn world(
    connection: &mut PgConnection,
    user: Uuid,
    level: &str,
    run: Uuid,
    now: OffsetDateTime,
    request: &RequestId,
) -> Result<(), Failure> {
    let Some(current) = cogore_content::expected::LEVELS
        .iter()
        .find(|entry| entry.id == level)
    else {
        return Ok(());
    };
    let expected: Vec<_> = cogore_content::expected::LEVELS
        .iter()
        .filter(|entry| entry.world == current.world)
        .map(|entry| entry.id)
        .collect();
    let rows = sqlx::query("SELECT level_ref FROM verified_level_bests WHERE user_id=$1 AND stars=3 AND level_ref=ANY($2)")
        .bind(user).bind(&expected).fetch_all(&mut *connection).await
        .map_err(|_| Failure::new(ApiError::NotReady, request))?;
    if rows.len() != expected.len() {
        return Ok(());
    }
    let found: std::collections::BTreeSet<&str> =
        rows.iter().map(|row| row.get("level_ref")).collect();
    if !expected.iter().all(|id| found.contains(id)) {
        return Ok(());
    }
    award(
        connection,
        user,
        Kind::World,
        now,
        json!({
            "rule":1,"world":current.world,"runId":run,"levels":expected,
            "source":"verified_authored_seed_campaign_bests"
        }),
    )
    .await
    .map_err(|_| Failure::new(ApiError::NotReady, request))?;
    Ok(())
}
