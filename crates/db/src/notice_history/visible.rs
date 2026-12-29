//! Shared current reference checks for sealing, private reads and digest mail.
//! The caller locks the complete owner/peer account set in UUID order and
//! rechecks the reference set before this call. Use only a trusted pack target.
use super::{Best, Candidate, Metrics, Target, batch, current};
use sqlx::{PgConnection, Row, postgres::PgRow};
use time::OffsetDateTime;
use uuid::Uuid;

#[derive(Debug)]
pub struct Peer {
    pub user_id: Uuid,
    pub handle: String,
    pub display_name: String,
}

#[derive(Debug)]
pub enum CurrentStatus {
    Visible(Peer),
    Hidden,
    Pending,
}

/// A purpose's generation and opt-in are separate from its other channel.
/// No email address is required here. The digest sender checks it before SMTP.
pub async fn consent_current(
    connection: &mut PgConnection,
    key: batch::Batch,
    now: OffsetDateTime,
) -> Result<bool, sqlx::Error> {
    let (preference, column) = match key.purpose {
        batch::Purpose::Record => ("friendRecordNotices", "friend_record_generation"),
        batch::Purpose::Digest => ("friendRecordDigest", "friend_digest_generation"),
    };
    sqlx::query_scalar(sqlx::AssertSqlSafe(format!(
        "SELECT EXISTS(SELECT 1 FROM users u JOIN retention_notice_state s ON s.user_id=u.id WHERE u.id=$1 AND u.deleted_at IS NULL AND (u.banned_until IS NULL OR u.banned_until<=$2) AND u.prefs->$3='true'::jsonb AND s.{column}=$4)"
    )))
    .bind(key.owner)
    .bind(now)
    .bind(preference)
    .bind(key.generation)
    .fetch_one(connection)
    .await
}

/// Load at most three immutable representatives in slot order. Account locks
/// and a second read stop a caller from extending its peer lock set in place.
pub async fn references(
    connection: &mut PgConnection,
    key: batch::Batch,
) -> Result<Vec<batch::Reference>, sqlx::Error> {
    let rows = sqlx::query("SELECT r.*,source_cost::float8 AS cost_value,source_p99::float8 AS p99_value,source_parts::bigint AS parts_value,old_cost::float8 AS old_cost_value,old_p99::float8 AS old_p99_value,old_parts::bigint AS old_parts_value,target_cost::float8 AS target_cost_value,target_p99::float8 AS target_p99_value,target_parts::bigint AS target_parts_value FROM notice_record_refs r JOIN notice_record_batches b USING(user_id,purpose,bucket) WHERE r.user_id=$1 AND r.purpose=$2 AND r.bucket=$3 AND b.generation=$4 ORDER BY r.slot LIMIT 4")
        .bind(key.owner).bind(key.purpose.name()).bind(key.date).bind(key.generation)
        .fetch_all(connection).await?;
    if rows.len() > 3 {
        return Err(invalid());
    }
    rows.into_iter()
        .map(|row| {
            Ok(batch::Reference {
                candidate: Candidate {
                    revision: row.try_get("source_revision")?,
                    source: row.try_get("source_run_id")?,
                    peer: row.try_get("peer_id")?,
                    level: row.try_get("level_ref")?,
                    metrics: u8::try_from(row.try_get::<i16, _>("metrics")?)
                        .map_err(|_| invalid())?,
                },
                visibility_epoch: row.try_get("visibility_epoch")?,
                incarnation: row.try_get("incarnation")?,
                sim: row.try_get("sim_version")?,
                content: row.try_get("content_version")?,
                seed: row.try_get("seed")?,
                accepted: row.try_get("source_at")?,
                source: Metrics([
                    row.try_get("cost_value")?,
                    row.try_get("p99_value")?,
                    row.try_get::<Option<i64>, _>("parts_value")?
                        .map(|n| n as f64),
                ]),
                previous: best(&row, "old")?,
                target: best(&row, "target")?,
            })
        })
        .collect()
}

/// Current failures, a retired friendship or a changed visibility epoch remove
/// the reference. A newer recipient pass can also remove a now-obsolete record.
/// This read does not refill a sealed batch or change its read state. A missing
/// current checkpoint queues one bounded refresh. Pending is not a terminal
/// hidden result: callers must keep the reference and its read state intact.
pub async fn check(
    connection: &mut PgConnection,
    owner: Uuid,
    reference: &batch::Reference,
    current_target: &current::CurrentTarget,
    now: OffsetDateTime,
) -> Result<CurrentStatus, sqlx::Error> {
    check_with_mode(connection, owner, reference, current_target, now, true).await
}

/// Use during the long SMTP guard. This path never changes a checkpoint or
/// inserts a refresh job. Pending requires the caller to release that guard
/// before it enters a separate short preparation transaction.
pub async fn check_ready(
    connection: &mut PgConnection,
    owner: Uuid,
    reference: &batch::Reference,
    current_target: &current::CurrentTarget,
    now: OffsetDateTime,
) -> Result<CurrentStatus, sqlx::Error> {
    check_with_mode(connection, owner, reference, current_target, now, false).await
}

async fn check_with_mode(
    connection: &mut PgConnection,
    owner: Uuid,
    reference: &batch::Reference,
    current_target: &current::CurrentTarget,
    now: OffsetDateTime,
    request: bool,
) -> Result<CurrentStatus, sqlx::Error> {
    let target = current_target.target();
    if reference.candidate.level != target.level
        || reference.seed != target.seed
        || reference.sim != target.sim
        || reference.content != target.content
        || reference.accepted > now
        || reference.candidate.revision <= 0
        || !(1..=7).contains(&reference.candidate.metrics)
    {
        return Ok(CurrentStatus::Hidden);
    }
    let row = sqlx::query("SELECT peer.id,peer.handle::text AS handle,peer.display_name FROM users peer JOIN retention_notice_state s ON s.user_id=peer.id JOIN users recipient ON recipient.id=$1 JOIN friends f ON f.user_id=peer.id AND f.friend_id=recipient.id JOIN friends back ON back.user_id=recipient.id AND back.friend_id=peer.id AND back.notice_incarnation=f.notice_incarnation JOIN friendship_incarnations i ON i.id=f.notice_incarnation WHERE peer.id=$2 AND peer.public_profile AND peer.show_on_leaderboards AND peer.deleted_at IS NULL AND (peer.banned_until IS NULL OR peer.banned_until<=$3) AND recipient.deleted_at IS NULL AND (recipient.banned_until IS NULL OR recipient.banned_until<=$3) AND s.peer_visibility_epoch=$4 AND i.id=$5 AND i.creation_revision<$6")
        .bind(owner).bind(reference.candidate.peer).bind(now).bind(reference.visibility_epoch)
        .bind(reference.incarnation).bind(reference.candidate.revision).fetch_optional(&mut *connection).await?;
    let Some(row) = row else {
        return Ok(CurrentStatus::Hidden);
    };
    if current_metrics(
        connection,
        reference.candidate.peer,
        reference.candidate.source,
        &target,
    )
    .await?
        != Some(reference.source)
    {
        return Ok(CurrentStatus::Hidden);
    }
    for (user, evidence) in [
        (reference.candidate.peer, reference.previous),
        (owner, reference.target),
    ] {
        for index in 0..3 {
            if reference.candidate.metrics & (1 << index) != 0 {
                let saved = evidence.0[index].ok_or_else(invalid)?;
                if current_metrics(connection, user, saved.run, &target)
                    .await?
                    .is_none_or(|current| current.0[index] != Some(saved.value))
                {
                    return Ok(CurrentStatus::Hidden);
                }
            }
        }
    }
    // The exact owner generation stays locked through the caller's commit.
    // A current scan must finish before its three minima can authorize output.
    let best = if request {
        match current::request(connection, owner, current_target, now).await? {
            current::Status::Pending(_) => return Ok(CurrentStatus::Pending),
            current::Status::Ready(best) => best,
        }
    } else {
        match current::peek_ready(connection, owner, current_target).await? {
            Some(best) => best,
            None => return Ok(CurrentStatus::Pending),
        }
    };
    for index in 0..3 {
        if reference.candidate.metrics & (1 << index) != 0 {
            let source = reference.source.0[index].ok_or_else(invalid)?;
            // The checked target point above still exists. A completed scan
            // without that metric is inconsistent and cannot grant visibility.
            let current = best.0[index].ok_or_else(invalid)?;
            if current.value <= source {
                return Ok(CurrentStatus::Hidden);
            }
        }
    }
    Ok(CurrentStatus::Visible(Peer {
        user_id: row.get("id"),
        handle: row.get("handle"),
        display_name: row.get("display_name"),
    }))
}

async fn current_metrics(
    connection: &mut PgConnection,
    owner: Uuid,
    run: Uuid,
    target: &Target<'_>,
) -> Result<Option<Metrics>, sqlx::Error> {
    sqlx::query("SELECT notice_metric_value(c.report,'costUsdMonth')::float8 AS cost,notice_metric_value(c.report,'p99Ms')::float8 AS p99,notice_parts_value(c.report)::bigint AS parts FROM campaign_run_results($1,$2,$3,$4) c JOIN runs r ON r.id=c.run_id WHERE c.run_id=$5 AND r.user_id=$6")
        .bind(target.level).bind(target.seed).bind(target.sim).bind(target.content).bind(run).bind(owner)
        .fetch_optional(connection).await?.map(|row| Ok(Metrics([
            row.try_get("cost")?, row.try_get("p99")?, row.try_get::<Option<i64>,_>("parts")?.map(|n|n as f64),
        ]))).transpose()
}
fn best(row: &PgRow, prefix: &str) -> Result<Best, sqlx::Error> {
    Best::checked(
        [
            row.try_get(format!("{prefix}_cost_value").as_str())?,
            row.try_get(format!("{prefix}_p99_value").as_str())?,
            row.try_get::<Option<i64>, _>(format!("{prefix}_parts_value").as_str())?
                .map(|n| n as f64),
        ],
        [
            row.try_get(format!("{prefix}_cost_run").as_str())?,
            row.try_get(format!("{prefix}_p99_run").as_str())?,
            row.try_get(format!("{prefix}_parts_run").as_str())?,
        ],
    )
}
fn invalid() -> sqlx::Error {
    sqlx::Error::Protocol("Notice reference is invalid".into())
}
