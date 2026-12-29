//! Open-batch writes. The caller holds the incoming peer and recipient account
//! locks in UUID order, then notice state. Lease and cursor commit stay with it.
use super::{Best, Candidate, Metrics, merge};
use sqlx::{PgConnection, Row};
use time::{Date, OffsetDateTime};
use uuid::Uuid;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Purpose {
    Record,
    Digest,
}
impl Purpose {
    pub fn name(self) -> &'static str {
        match self {
            Self::Record => "friendRecordNotices",
            Self::Digest => "friendDigest",
        }
    }
}
#[derive(Clone, Copy)]
pub struct Batch {
    pub owner: Uuid,
    pub purpose: Purpose,
    pub generation: i64,
    pub date: Date,
}
#[derive(Clone)]
pub struct Reference {
    pub candidate: Candidate,
    pub visibility_epoch: i64,
    pub incarnation: i64,
    pub sim: String,
    pub content: String,
    pub seed: String,
    pub accepted: OffsetDateTime,
    pub source: Metrics,
    pub previous: Best,
    pub target: Best,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Placement {
    Selected,
    Discarded,
    Sealed,
    Changed,
}

/// Retain at most three complete representatives. Existing references keep
/// their peer FK values; only their slots move. A deferred slot key permits
/// this without a temporary out-of-range slot or an unrelated peer FK insert.
pub async fn place(
    connection: &mut PgConnection,
    batch: Batch,
    now: OffsetDateTime,
    incoming: &Reference,
) -> Result<Placement, sqlx::Error> {
    if batch.date != now.date() {
        return Ok(Placement::Sealed);
    }
    if batch.generation < 0
        || incoming.visibility_epoch < 0
        || incoming.incarnation <= 0
        || incoming.accepted > now
        || now - incoming.accepted > time::Duration::days(7)
        || incoming.sim.is_empty()
        || incoming.sim.len() > 128
        || incoming.content.is_empty()
        || incoming.content.len() > 128
        || incoming.seed.parse::<u64>().is_err()
        || incoming.seed.len() > 20
        || !incoming.seed.bytes().all(|n| n.is_ascii_digit())
        || (incoming.seed.len() > 1 && incoming.seed.starts_with('0'))
    {
        return Err(invalid());
    }
    Best::checked(incoming.previous.values(), incoming.previous.runs())?;
    Best::checked(incoming.target.values(), incoming.target.runs())?;
    if super::crossing(
        Metrics(incoming.previous.values()),
        incoming.source,
        Metrics(incoming.target.values()),
    )? != incoming.candidate.metrics
    {
        return Err(invalid());
    }
    sqlx::query("INSERT INTO notice_record_batches(user_id,purpose,bucket,generation,first_created_at) VALUES($1,$2,$3,$4,$5) ON CONFLICT DO NOTHING")
        .bind(batch.owner).bind(batch.purpose.name()).bind(batch.date).bind(batch.generation).bind(now)
        .execute(&mut *connection).await?;
    let row=sqlx::query("SELECT state,generation FROM notice_record_batches WHERE user_id=$1 AND purpose=$2 AND bucket=$3 FOR UPDATE")
        .bind(batch.owner).bind(batch.purpose.name()).bind(batch.date).fetch_one(&mut *connection).await?;
    if row.try_get::<String, _>("state")? != "open" {
        return Ok(Placement::Sealed);
    }
    if row.try_get::<i64, _>("generation")? != batch.generation {
        return Ok(Placement::Changed);
    }
    let source_matches: bool = sqlx::query_scalar("SELECT EXISTS(SELECT 1 FROM notice_record_sources s WHERE s.source_run_id=$1 AND ROW(s.user_id,s.acceptance_revision,s.accepted_at,s.level_ref,s.seed,s.sim_version,s.content_version,s.visibility_epoch,s.new_cost::float8,s.new_p99::float8,s.new_parts::float8) IS NOT DISTINCT FROM ROW($2::uuid,$3::bigint,$4::timestamptz,$5::text,$6::text,$7::text,$8::text,$9::bigint,($10::float8[])[1],($10::float8[])[2],($10::float8[])[3]))")
        .bind(incoming.candidate.source).bind(incoming.candidate.peer).bind(incoming.candidate.revision)
        .bind(incoming.accepted).bind(&incoming.candidate.level).bind(&incoming.seed).bind(&incoming.sim)
        .bind(&incoming.content).bind(incoming.visibility_epoch).bind(incoming.source.0.as_slice())
        .fetch_one(&mut *connection).await?;
    if !source_matches {
        return Err(invalid());
    }
    let rows=sqlx::query("SELECT peer_id,level_ref,source_run_id,source_revision,metrics FROM notice_record_refs WHERE user_id=$1 AND purpose=$2 AND bucket=$3 ORDER BY slot FOR UPDATE")
        .bind(batch.owner).bind(batch.purpose.name()).bind(batch.date).fetch_all(&mut *connection).await?;
    let existing = rows
        .iter()
        .map(|row| {
            Ok(Candidate {
                revision: row.try_get("source_revision")?,
                source: row.try_get("source_run_id")?,
                peer: row.try_get("peer_id")?,
                level: row.try_get("level_ref")?,
                metrics: u8::try_from(row.try_get::<i16, _>("metrics")?).map_err(|_| invalid())?,
            })
        })
        .collect::<Result<Vec<_>, sqlx::Error>>()?;
    let selected = merge(&existing, incoming.candidate.clone())?;
    for old in &existing {
        if !selected
            .iter()
            .any(|new| new.peer == old.peer && new.level == old.level)
        {
            sqlx::query("DELETE FROM notice_record_refs WHERE user_id=$1 AND purpose=$2 AND bucket=$3 AND peer_id=$4 AND level_ref=$5")
                .bind(batch.owner).bind(batch.purpose.name()).bind(batch.date).bind(old.peer).bind(&old.level)
                .execute(&mut *connection).await?;
        }
    }
    for (slot, value) in selected.iter().enumerate() {
        if value == &incoming.candidate && !existing.contains(value) {
            store(connection, batch, slot as i16, incoming).await?;
        } else {
            sqlx::query("UPDATE notice_record_refs SET slot=$6 WHERE user_id=$1 AND purpose=$2 AND bucket=$3 AND peer_id=$4 AND level_ref=$5")
                .bind(batch.owner).bind(batch.purpose.name()).bind(batch.date).bind(value.peer).bind(&value.level).bind(slot as i16)
                .execute(&mut *connection).await?;
        }
    }
    Ok(if selected.contains(&incoming.candidate) {
        Placement::Selected
    } else {
        Placement::Discarded
    })
}
async fn store(
    connection: &mut PgConnection,
    batch: Batch,
    slot: i16,
    value: &Reference,
) -> Result<(), sqlx::Error> {
    sqlx::query("INSERT INTO notice_record_refs(user_id,purpose,bucket,slot,peer_id,visibility_epoch,incarnation,level_ref,sim_version,content_version,seed,source_run_id,source_revision,source_at,metrics,source_cost,source_p99,source_parts,old_cost,old_p99,old_parts,target_cost,target_p99,target_parts,old_cost_run,old_p99_run,old_parts_run,target_cost_run,target_p99_run,target_parts_run) VALUES($1,$2,$3,$4,$5,$6,$7,$8,$9,$10,$11,$12,$13,$14,$15,($16::float8[])[1],($16::float8[])[2],($16::float8[])[3]::bigint,($17::float8[])[1],($17::float8[])[2],($17::float8[])[3]::bigint,($18::float8[])[1],($18::float8[])[2],($18::float8[])[3]::bigint,($19::uuid[])[1],($19::uuid[])[2],($19::uuid[])[3],($20::uuid[])[1],($20::uuid[])[2],($20::uuid[])[3]) ON CONFLICT(user_id,purpose,bucket,peer_id,level_ref) DO UPDATE SET slot=EXCLUDED.slot,visibility_epoch=EXCLUDED.visibility_epoch,incarnation=EXCLUDED.incarnation,sim_version=EXCLUDED.sim_version,content_version=EXCLUDED.content_version,seed=EXCLUDED.seed,source_run_id=EXCLUDED.source_run_id,source_revision=EXCLUDED.source_revision,source_at=EXCLUDED.source_at,metrics=EXCLUDED.metrics,source_cost=EXCLUDED.source_cost,source_p99=EXCLUDED.source_p99,source_parts=EXCLUDED.source_parts,old_cost=EXCLUDED.old_cost,old_p99=EXCLUDED.old_p99,old_parts=EXCLUDED.old_parts,target_cost=EXCLUDED.target_cost,target_p99=EXCLUDED.target_p99,target_parts=EXCLUDED.target_parts,old_cost_run=EXCLUDED.old_cost_run,old_p99_run=EXCLUDED.old_p99_run,old_parts_run=EXCLUDED.old_parts_run,target_cost_run=EXCLUDED.target_cost_run,target_p99_run=EXCLUDED.target_p99_run,target_parts_run=EXCLUDED.target_parts_run")
        .bind(batch.owner).bind(batch.purpose.name()).bind(batch.date).bind(slot).bind(value.candidate.peer)
        .bind(value.visibility_epoch).bind(value.incarnation).bind(&value.candidate.level).bind(&value.sim).bind(&value.content)
        .bind(&value.seed).bind(value.candidate.source).bind(value.candidate.revision).bind(value.accepted)
        .bind(i16::from(value.candidate.metrics)).bind(value.source.0.as_slice()).bind(value.previous.values().as_slice())
        .bind(value.target.values().as_slice()).bind(value.previous.runs().as_slice()).bind(value.target.runs().as_slice())
        .execute(connection).await?;
    Ok(())
}
fn invalid() -> sqlx::Error {
    sqlx::Error::Protocol("Notice batch evidence is invalid".into())
}
