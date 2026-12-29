//! A server-timed proof log for private duel boards. SQL owns this log.
use crate::{Error, document};
use cogore_common::clock::Clock;
use sqlx::Row;
use uuid::Uuid;
use yrs::Doc;

/// A four-minute build can record at most 32 MiB of accepted updates.
pub const MAX_PROOF_BYTES: i64 = 32 * 1024 * 1024;

pub async fn load(pool: &sqlx::PgPool, board: &str) -> Result<Option<Doc>, Error> {
    let initial: Option<Vec<u8>> =
        sqlx::query_scalar("SELECT initial_update FROM duel_players WHERE board_id=$1")
            .bind(board)
            .fetch_optional(pool)
            .await
            .map_err(|_| Error::Storage)?;
    let Some(initial) = initial else {
        return Ok(None);
    };
    let mut doc = document::decode(&initial)?;
    let updates: Vec<Vec<u8>> =
        sqlx::query_scalar("SELECT update_data FROM duel_updates WHERE board_id=$1 ORDER BY seq")
            .bind(board)
            .fetch_all(pool)
            .await
            .map_err(|_| Error::Storage)?;
    for update in updates {
        doc = document::candidate(&doc, &update)?;
    }
    Ok(Some(doc))
}

/// Return true for a duel board, including a repeated accepted update.
/// Commit before echo. Redis and later object snapshots cannot remove this proof.
pub async fn record(
    pool: &sqlx::PgPool,
    clock: &dyn Clock,
    board: &str,
    user: Uuid,
    update: &[u8],
    before: &Doc,
    after: &Doc,
) -> Result<bool, Error> {
    record_fenced(pool, clock, board, user, update, before, after, None).await
}

#[allow(clippy::too_many_arguments)]
pub async fn record_fenced(
    pool: &sqlx::PgPool,
    clock: &dyn Clock,
    board: &str,
    user: Uuid,
    update: &[u8],
    before: &Doc,
    after: &Doc,
    epoch: Option<Uuid>,
) -> Result<bool, Error> {
    let mut tx = pool.begin().await.map_err(|_| Error::Storage)?;
    if let Some(epoch) = epoch {
        let valid: Option<bool> = sqlx::query_scalar(
            "SELECT sync_epoch=$2 FROM boards WHERE id=$1 AND deleted_at IS NULL FOR SHARE",
        )
        .bind(board)
        .bind(epoch)
        .fetch_optional(&mut *tx)
        .await
        .map_err(|_| Error::Storage)?;
        if valid != Some(true) {
            return Err(Error::Ownership);
        }
    }

    // The judge locks this row first too. A deadline cannot race the final update.
    let row = sqlx::query("SELECT d.id,d.status,d.started_at,d.ends_at FROM duels d JOIN duel_players p ON p.duel_id=d.id WHERE p.board_id=$1 AND p.user_id=$2 FOR SHARE OF d")
        .bind(board).bind(user).fetch_optional(&mut *tx).await.map_err(|_| Error::Storage)?;
    let Some(row) = row else { return Ok(false) };
    let now = clock.now();
    let started: time::OffsetDateTime = row.get("started_at");
    let ends: time::OffsetDateTime = row.get("ends_at");
    if row.get::<&str, _>("status") != "building" || now < started || now >= ends {
        return Err(Error::Permission);
    }
    let duel: Uuid = row.get("id");
    let bytes: i64 = sqlx::query_scalar(
        "SELECT update_bytes FROM duel_players WHERE duel_id=$1 AND user_id=$2 FOR UPDATE",
    )
    .bind(duel)
    .bind(user)
    .fetch_one(&mut *tx)
    .await
    .map_err(|_| Error::Storage)?;
    let hash = cogore_auth::crypto::digest(update);
    let exists: bool = sqlx::query_scalar(
        "SELECT EXISTS(SELECT 1 FROM duel_updates WHERE board_id=$1 AND update_hash=$2)",
    )
    .bind(board)
    .bind(&hash)
    .fetch_one(&mut *tx)
    .await
    .map_err(|_| Error::Storage)?;
    if exists {
        return Ok(true);
    }
    if bytes + update.len() as i64 > MAX_PROOF_BYTES {
        return Err(Error::Limit);
    }
    if document::encode(before) == document::encode(after) {
        return Ok(true);
    }
    let before = document::simulation_snapshot(before)?;
    let after = document::simulation_snapshot(after)?;
    let changed = before != after;
    let added = after
        .parts
        .iter()
        .filter(|part| !before.parts.iter().any(|old| old.id == part.id))
        .count();
    let suspicious = (now - started).whole_seconds() < 5 && added >= 3;
    sqlx::query("INSERT INTO duel_updates(duel_id,user_id,board_id,update_hash,update_data,received_at,part_count,physics_changed) VALUES($1,$2,$3,$4,$5,$6,$7,$8)")
        .bind(duel).bind(user).bind(board).bind(hash).bind(update).bind(now).bind(after.parts.len() as i32).bind(changed)
        .execute(&mut *tx).await.map_err(|_| Error::Storage)?;
    sqlx::query("UPDATE duel_players SET update_bytes=update_bytes+$3,review_required=review_required OR $4,practice_report=CASE WHEN $5 THEN NULL ELSE practice_report END,report_hash=CASE WHEN $5 THEN NULL ELSE report_hash END WHERE duel_id=$1 AND user_id=$2")
        .bind(duel).bind(user).bind(update.len() as i64).bind(suspicious).bind(changed).execute(&mut *tx).await.map_err(|_| Error::Storage)?;
    tx.commit().await.map_err(|_| Error::Storage)?;
    Ok(true)
}
