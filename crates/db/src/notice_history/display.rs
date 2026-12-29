//! One bounded display cleanup page. The caller holds the owner account lock.
//! Batch, source, decision and pause-epoch evidence never leaves here.
use sqlx::PgConnection;
use time::{Duration, OffsetDateTime};
use uuid::Uuid;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Pruned {
    Ready,
    More,
}

/// Keep99 before a new item, or100 after an existing writer. Remove at most64
/// display rows. More requires a committed continuation; do not insert another
/// item until Ready. The age boundary is exactly90 complete days.
pub async fn prune(
    connection: &mut PgConnection,
    owner: Uuid,
    now: OffsetDateTime,
    keep: u8,
) -> Result<Pruned, sqlx::Error> {
    if !matches!(keep, 99 | 100) {
        return Err(sqlx::Error::Protocol("Invalid notice display bound".into()));
    }
    sqlx::query("SELECT notice_before_write()")
        .execute(&mut *connection)
        .await?;
    let oldest_kept: Option<(OffsetDateTime, Uuid)> = sqlx::query_as("SELECT created_at,id FROM retention_notices WHERE user_id=$1 ORDER BY created_at DESC,id DESC OFFSET $2 LIMIT 1")
        .bind(owner).bind(i64::from(keep)-1).fetch_optional(&mut *connection).await?;
    let age = (
        now.checked_sub(Duration::days(90))
            .ok_or_else(|| sqlx::Error::Protocol("Invalid notice display time".into()))?,
        Uuid::nil(),
    );
    let boundary = oldest_kept.map_or(age, |key| key.max(age));
    let keys: Vec<Uuid> = sqlx::query_scalar("SELECT id FROM retention_notices WHERE user_id=$1 AND (created_at,id)<($2,$3) ORDER BY created_at DESC,id DESC LIMIT 65 FOR UPDATE")
        .bind(owner).bind(boundary.0).bind(boundary.1).fetch_all(&mut *connection).await?;
    sqlx::query("DELETE FROM retention_notices WHERE user_id=$1 AND id=ANY($2::uuid[])")
        .bind(owner)
        .bind(&keys[..keys.len().min(64)])
        .execute(connection)
        .await?;
    Ok(if keys.len() > 64 {
        Pruned::More
    } else {
        Pruned::Ready
    })
}
