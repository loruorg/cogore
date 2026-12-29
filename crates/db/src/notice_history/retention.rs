//! Bounded terminal state removal. Historical projections and checkpoints stay.
//! Callers own sorted account locks and commit the continuation with this page.
use super::{
    batch::Purpose,
    digest::{CleanupSweep, Clock, Lease},
};
use sqlx::{PgConnection, Row};
use time::{Date, Duration, OffsetDateTime};
use uuid::Uuid;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct BatchKey {
    pub bucket: Date,
    pub owner: Uuid,
    pub purpose: Purpose,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DecisionKey {
    pub bucket: Date,
    pub source: Uuid,
    pub recipient: Uuid,
    pub purpose: Purpose,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SourceKey {
    pub accepted: OffsetDateTime,
    pub source: Uuid,
}
pub struct Page<K> {
    keys: Vec<K>,
    owners: Vec<Uuid>,
    source_owners: Vec<Option<Uuid>>,
    after: Option<K>,
}
impl<K: Copy> Page<K> {
    pub fn accounts(&self) -> &[Uuid] {
        &self.owners
    }
    pub fn after(&self) -> Option<K> {
        self.after
    }
    pub fn len(&self) -> usize {
        self.keys.len()
    }
    pub fn is_empty(&self) -> bool {
        self.keys.is_empty()
    }
}
pub type BatchPage = Page<BatchKey>;
pub type DecisionPage = Page<DecisionKey>;
pub type SourcePage = Page<SourceKey>;
#[derive(Default, Debug, PartialEq, Eq)]
pub struct Counts {
    pub parents: u64,
    pub refs: u64,
    pub decisions: u64,
    pub display: u64,
}
fn invalid() -> sqlx::Error {
    sqlx::Error::Protocol("Notice retention input changed or is invalid".into())
}
fn changed() -> sqlx::Error {
    sqlx::Error::Protocol("Notice retention owner hint changed".into())
}
pub fn hint_changed(error: &sqlx::Error) -> bool {
    matches!(error,sqlx::Error::Protocol(message) if message=="Notice retention owner hint changed")
}
fn purpose(value: &str) -> Result<Purpose, sqlx::Error> {
    match value {
        "friendRecordNotices" => Ok(Purpose::Record),
        "friendDigest" => Ok(Purpose::Digest),
        _ => Err(invalid()),
    }
}
fn page<K: Copy>(
    mut keys: Vec<K>,
    limit: usize,
    mut owners: Vec<Uuid>,
    mut source_owners: Vec<Option<Uuid>>,
) -> Page<K> {
    let more = keys.len() > limit;
    keys.truncate(limit);
    source_owners.truncate(limit);
    owners.sort_unstable();
    owners.dedup();
    let after = more.then(|| *keys.last().expect("nonempty bounded page"));
    Page {
        keys,
        owners,
        source_owners,
        after,
    }
}
pub async fn batch_page(
    c: &mut PgConnection,
    sweep: CleanupSweep,
    now: OffsetDateTime,
    after: Option<BatchKey>,
) -> Result<BatchPage, sqlx::Error> {
    super::bounds(c).await?;
    let cutoff = sweep.cutoff(now)?;
    let rows=match after {
        None=>sqlx::query("SELECT bucket,user_id,purpose FROM notice_record_batches WHERE bucket<$1 ORDER BY bucket,user_id,purpose LIMIT 65").bind(cutoff).fetch_all(&mut *c).await?,
        Some(k)=>sqlx::query("SELECT bucket,user_id,purpose FROM notice_record_batches WHERE bucket<$1 AND (bucket,user_id,purpose)>($2,$3,$4) ORDER BY bucket,user_id,purpose LIMIT 65").bind(cutoff).bind(k.bucket).bind(k.owner).bind(k.purpose.name()).fetch_all(&mut *c).await?,
    };
    let mut keys = vec![];
    let mut owners = vec![];
    for (i, r) in rows.iter().enumerate() {
        let owner = r.try_get("user_id")?;
        keys.push(BatchKey {
            bucket: r.try_get("bucket")?,
            owner,
            purpose: purpose(r.try_get("purpose")?)?,
        });
        if i < 64 {
            owners.push(owner);
        }
    }
    Ok(page(keys, 64, owners, vec![]))
}
pub async fn decision_page(
    c: &mut PgConnection,
    sweep: CleanupSweep,
    now: OffsetDateTime,
    after: Option<DecisionKey>,
) -> Result<DecisionPage, sqlx::Error> {
    super::bounds(c).await?;
    let cutoff = sweep.cutoff(now)?;
    let rows=match after {
        None=>sqlx::query("SELECT bucket,source_run_id,recipient_id,purpose FROM notice_record_decisions WHERE bucket<$1 ORDER BY bucket,source_run_id,recipient_id,purpose LIMIT 33").bind(cutoff).fetch_all(&mut *c).await?,
        Some(k)=>sqlx::query("SELECT bucket,source_run_id,recipient_id,purpose FROM notice_record_decisions WHERE bucket<$1 AND (bucket,source_run_id,recipient_id,purpose)>($2,$3,$4,$5) ORDER BY bucket,source_run_id,recipient_id,purpose LIMIT 33").bind(cutoff).bind(k.bucket).bind(k.source).bind(k.recipient).bind(k.purpose.name()).fetch_all(&mut *c).await?,
    };
    let mut keys = vec![];
    let mut owners = vec![];
    let mut source_owners = vec![];
    for (i, r) in rows.iter().enumerate() {
        let k = DecisionKey {
            bucket: r.try_get("bucket")?,
            source: r.try_get("source_run_id")?,
            recipient: r.try_get("recipient_id")?,
            purpose: purpose(r.try_get("purpose")?)?,
        };
        if i < 32 {
            let owner = sqlx::query_scalar(
                "SELECT user_id FROM notice_record_sources WHERE source_run_id=$1",
            )
            .bind(k.source)
            .fetch_optional(&mut *c)
            .await?;
            source_owners.push(owner);
            owners.extend(owner);
            owners.push(k.recipient);
        }
        keys.push(k);
    }
    Ok(page(keys, 32, owners, source_owners))
}
pub async fn source_page(
    c: &mut PgConnection,
    sweep: CleanupSweep,
    now: OffsetDateTime,
    after: Option<SourceKey>,
) -> Result<SourcePage, sqlx::Error> {
    super::bounds(c).await?;
    let cutoff = sweep.cutoff(now)?.midnight().assume_utc();
    let rows=match after {
        None=>sqlx::query("SELECT accepted_at,source_run_id,user_id FROM notice_record_sources WHERE accepted_at<=$1 ORDER BY accepted_at,source_run_id LIMIT 65").bind(cutoff).fetch_all(&mut *c).await?,
        Some(k)=>sqlx::query("SELECT accepted_at,source_run_id,user_id FROM notice_record_sources WHERE accepted_at<=$1 AND (accepted_at,source_run_id)>($2,$3) ORDER BY accepted_at,source_run_id LIMIT 65").bind(cutoff).bind(k.accepted).bind(k.source).fetch_all(&mut *c).await?,
    };
    let mut keys = vec![];
    let mut owners = vec![];
    let mut source_owners = vec![];
    for (i, r) in rows.iter().enumerate() {
        keys.push(SourceKey {
            accepted: r.try_get("accepted_at")?,
            source: r.try_get("source_run_id")?,
        });
        if i < 64 {
            let owner = r.try_get("user_id")?;
            owners.push(owner);
            source_owners.push(Some(owner));
        }
    }
    Ok(page(keys, 64, owners, source_owners))
}
pub async fn before(c: &mut PgConnection) -> Result<(), sqlx::Error> {
    super::bounds(c).await?;
    sqlx::query("SELECT notice_before_write()")
        .execute(&mut *c)
        .await?;
    let pending:bool=sqlx::query_scalar("SELECT EXISTS(SELECT 1 FROM notice_run_pending WHERE transaction_id=pg_current_xact_id()) OR EXISTS(SELECT 1 FROM notice_evaluation_pending WHERE transaction_id=pg_current_xact_id())").fetch_one(c).await?;
    if pending {
        return Err(invalid());
    }
    Ok(())
}
pub async fn live_lease(
    c: &mut PgConnection,
    lease: Lease,
    sweep: CleanupSweep,
    clock: Clock<'_>,
) -> Result<OffsetDateTime, sqlx::Error> {
    let until: Option<OffsetDateTime> = sqlx::query_scalar(
        "SELECT locked_until FROM jobs WHERE id=$1 AND lease_id=$2 AND status='running' FOR UPDATE",
    )
    .bind(lease.id)
    .bind(lease.token)
    .fetch_optional(c)
    .await?;
    let now = clock();
    sweep.cutoff(now)?;
    if until.is_none_or(|until| until <= now) {
        return Err(invalid());
    }
    Ok(now)
}
async fn replayed(c: &mut PgConnection, lease: Lease) -> Result<bool, sqlx::Error> {
    sqlx::query_scalar("SELECT EXISTS(SELECT 1 FROM jobs WHERE dedupe_key=$1)")
        .bind(format!("notice.retention:continue:{}", lease.id))
        .fetch_one(c)
        .await
}
pub async fn final_check(
    c: &mut PgConnection,
    lease: Lease,
    sweep: CleanupSweep,
    clock: Clock<'_>,
    approved: OffsetDateTime,
) -> Result<(), sqlx::Error> {
    if live_lease(c, lease, sweep, clock).await? < approved {
        return Err(invalid());
    }
    Ok(())
}
pub async fn prune_batches(
    c: &mut PgConnection,
    p: &BatchPage,
    sweep: CleanupSweep,
    lease: Lease,
    clock: Clock<'_>,
) -> Result<Counts, sqlx::Error> {
    before(c).await?;
    let mut candidates = vec![];
    for k in &p.keys {
        let r=sqlx::query("SELECT state,first_created_at FROM notice_record_batches WHERE user_id=$1 AND purpose=$2 AND bucket=$3 FOR UPDATE").bind(k.owner).bind(k.purpose.name()).bind(k.bucket).fetch_optional(&mut *c).await?;
        if let Some(r) = r {
            let refs=sqlx::query("SELECT slot FROM notice_record_refs WHERE user_id=$1 AND purpose=$2 AND bucket=$3 ORDER BY slot LIMIT 4 FOR UPDATE")
                .bind(k.owner).bind(k.purpose.name()).bind(k.bucket).fetch_all(&mut *c).await?;
            if refs.len() > 3 {
                return Err(invalid());
            }
            if k.purpose == Purpose::Record {
                sqlx::query("SELECT id FROM retention_notices WHERE user_id=$1 AND kind='friendRecordBeaten' AND bucket=$2 FOR UPDATE").bind(k.owner).bind(k.bucket).fetch_optional(&mut *c).await?;
            }
            candidates.push((
                *k,
                r.try_get::<String, _>("state")?,
                r.try_get::<OffsetDateTime, _>("first_created_at")?,
            ));
        }
    }
    let now = live_lease(c, lease, sweep, clock).await?;
    if replayed(c, lease).await? {
        return Ok(Counts::default());
    }
    let cutoff = sweep.cutoff(now)?;
    let oldest = cutoff.midnight().assume_utc();
    let mut n = Counts::default();
    for (k, state, created) in candidates {
        if k.bucket >= cutoff || created > oldest || !matches!(state.as_str(), "sealed" | "skipped")
        {
            continue;
        }
        let blocked:bool=sqlx::query_scalar("SELECT EXISTS(SELECT 1 FROM friend_digest_selection WHERE user_id=$1 AND purpose=$2 AND bucket=$3 LIMIT 1) OR EXISTS(SELECT 1 FROM notice_record_sources WHERE recipient_id=$1 AND recipient_bucket=$3 AND phase IN ('source','friends') LIMIT 1) OR ($2='friendRecordNotices' AND EXISTS(SELECT 1 FROM retention_notices WHERE user_id=$1 AND kind='friendRecordBeaten' AND bucket=$3 AND created_at>$4 LIMIT 1))").bind(k.owner).bind(k.purpose.name()).bind(k.bucket).bind(oldest).fetch_one(&mut *c).await?;
        if blocked {
            continue;
        }
        // An owner lock blocks all valid child writers; exact keys keep each
        // delete at one display row and three daily references.
        if k.purpose == Purpose::Record {
            n.display+=sqlx::query("DELETE FROM retention_notices WHERE user_id=$1 AND kind='friendRecordBeaten' AND bucket=$2").bind(k.owner).bind(k.bucket).execute(&mut *c).await?.rows_affected();
        }
        let removed = sqlx::query(
            "DELETE FROM notice_record_refs WHERE user_id=$1 AND purpose=$2 AND bucket=$3",
        )
        .bind(k.owner)
        .bind(k.purpose.name())
        .bind(k.bucket)
        .execute(&mut *c)
        .await?
        .rows_affected();
        if removed > 3 {
            return Err(invalid());
        }
        n.refs += removed;
        n.parents += sqlx::query(
            "DELETE FROM notice_record_batches WHERE user_id=$1 AND purpose=$2 AND bucket=$3",
        )
        .bind(k.owner)
        .bind(k.purpose.name())
        .bind(k.bucket)
        .execute(&mut *c)
        .await?
        .rows_affected();
    }
    final_check(c, lease, sweep, clock, now).await?;
    Ok(n)
}
pub async fn prune_decisions(
    c: &mut PgConnection,
    p: &DecisionPage,
    sweep: CleanupSweep,
    lease: Lease,
    clock: Clock<'_>,
) -> Result<Counts, sqlx::Error> {
    before(c).await?;
    let mut candidates = vec![];
    for (k, hint) in p.keys.iter().zip(&p.source_owners) {
        let r=sqlx::query("SELECT user_id,phase,recipient_id,accepted_at FROM notice_record_sources WHERE source_run_id=$1 FOR UPDATE").bind(k.source).fetch_optional(&mut *c).await?;
        if let Some(r) = r {
            if Some(r.try_get::<Uuid, _>("user_id")?) != *hint {
                return Err(changed());
            }
            let exists=sqlx::query("SELECT source_run_id FROM notice_record_decisions WHERE source_run_id=$1 AND recipient_id=$2 AND purpose=$3 AND bucket=$4 FOR UPDATE")
                .bind(k.source).bind(k.recipient).bind(k.purpose.name()).bind(k.bucket).fetch_optional(&mut *c).await?;
            if exists.is_none() {
                continue;
            }
            candidates.push((
                *k,
                r.try_get::<String, _>("phase")?,
                r.try_get::<Option<Uuid>, _>("recipient_id")?,
                r.try_get::<OffsetDateTime, _>("accepted_at")?,
            ));
        }
    }
    let now = live_lease(c, lease, sweep, clock).await?;
    if replayed(c, lease).await? {
        return Ok(Counts::default());
    }
    let cutoff = sweep.cutoff(now)?;
    let mut n = Counts::default();
    for (k, phase, recipient, accepted) in candidates {
        if k.bucket >= cutoff
            || accepted > cutoff.midnight().assume_utc()
            || accepted > now - Duration::days(90)
            || recipient.is_some()
            || !matches!(phase.as_str(), "done" | "skipped")
        {
            continue;
        }
        n.decisions+=sqlx::query("DELETE FROM notice_record_decisions WHERE source_run_id=$1 AND recipient_id=$2 AND purpose=$3 AND bucket=$4").bind(k.source).bind(k.recipient).bind(k.purpose.name()).bind(k.bucket).execute(&mut *c).await?.rows_affected();
    }
    final_check(c, lease, sweep, clock, now).await?;
    Ok(n)
}
pub async fn prune_sources(
    c: &mut PgConnection,
    p: &SourcePage,
    sweep: CleanupSweep,
    lease: Lease,
    clock: Clock<'_>,
) -> Result<Counts, sqlx::Error> {
    before(c).await?;
    let mut candidates = vec![];
    for (k, hint) in p.keys.iter().zip(&p.source_owners) {
        let r=sqlx::query("SELECT user_id,accepted_at,phase,recipient_id,acceptance_revision FROM notice_record_sources WHERE source_run_id=$1 FOR UPDATE").bind(k.source).fetch_optional(&mut *c).await?;
        if let Some(r) = r {
            if Some(r.try_get::<Uuid, _>("user_id")?) != *hint
                || r.try_get::<OffsetDateTime, _>("accepted_at")? != k.accepted
            {
                return Err(changed());
            }
            candidates.push((
                *k,
                r.try_get::<String, _>("phase")?,
                r.try_get::<Option<Uuid>, _>("recipient_id")?,
                r.try_get::<Option<i64>, _>("acceptance_revision")?,
            ));
        }
    }
    let now = live_lease(c, lease, sweep, clock).await?;
    if replayed(c, lease).await? {
        return Ok(Counts::default());
    }
    let cutoff = sweep.cutoff(now)?.midnight().assume_utc();
    let mut n = Counts::default();
    for (k, phase, recipient, revision) in candidates {
        if k.accepted > cutoff
            || k.accepted > now - Duration::days(90)
            || recipient.is_some()
            || revision.is_none_or(|r| r <= 0)
            || !matches!(phase.as_str(), "done" | "skipped")
        {
            continue;
        }
        let blocked:bool=sqlx::query_scalar("SELECT EXISTS(SELECT 1 FROM notice_record_decisions WHERE source_run_id=$1 LIMIT 1) OR EXISTS(SELECT 1 FROM notice_record_refs WHERE source_run_id=$1 LIMIT 1) OR EXISTS(SELECT 1 FROM friend_digest_selection WHERE source_run_id=$1 LIMIT 1)").bind(k.source).fetch_one(&mut *c).await?;
        if !blocked {
            n.parents += sqlx::query(
                "DELETE FROM notice_record_sources WHERE source_run_id=$1 AND accepted_at=$2",
            )
            .bind(k.source)
            .bind(k.accepted)
            .execute(&mut *c)
            .await?
            .rows_affected();
        }
    }
    final_check(c, lease, sweep, clock, now).await?;
    Ok(n)
}
