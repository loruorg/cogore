//! Private weekly digest state. Callers first lock the complete account set in
//! UUID order, then notice/attempt/daily state, then shared deployment72042.
//! Current checks come next and the job lease comes last. This module sends no
//! mail, reads no sessions, and does not grant trusted pack authority.
use super::{Best, Candidate, Metrics, batch};
use sqlx::{PgConnection, Row, postgres::PgRow};
use time::{Date, Duration, OffsetDateTime, UtcOffset, Weekday};
use uuid::Uuid;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Week(Date);
impl Week {
    pub fn checked(date: Date) -> Result<Self, sqlx::Error> {
        if date.weekday() != Weekday::Monday || date.checked_add(Duration::days(7)).is_none() {
            return Err(invalid());
        }
        Ok(Self(date))
    }
    pub fn date(self) -> Date {
        self.0
    }
    pub fn dates(self) -> [Date; 7] {
        std::array::from_fn(|index| self.0 + Duration::days(index as i64))
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Window {
    week: Week,
    end: OffsetDateTime,
}
impl Window {
    /// Only the current Monday09:00-10:00 UTC can name a closed week.
    pub fn at(now: OffsetDateTime) -> Option<Self> {
        let now = now.to_offset(UtcOffset::UTC);
        if now.weekday() != Weekday::Monday || now.hour() != 9 {
            return None;
        }
        let date = now.date().checked_sub(Duration::days(7))?;
        Some(Self {
            week: Week::checked(date).ok()?,
            end: now.date().with_hms(10, 0, 0).ok()?.assume_utc(),
        })
    }
    pub fn week(self) -> Week {
        self.week
    }
    pub fn end(self) -> OffsetDateTime {
        self.end
    }
    pub fn next(self, now: OffsetDateTime) -> Option<OffsetDateTime> {
        if Self::at(now) != Some(self) {
            return None;
        }
        now.checked_add(Duration::seconds(5))
            .filter(|next| *next < self.end)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum State {
    Pending,
    Started,
    Complete,
    Skipped,
    Uncertain,
}
impl State {
    fn read(value: &str) -> Result<Self, sqlx::Error> {
        Ok(match value {
            "pending" => Self::Pending,
            "started" => Self::Started,
            "complete" => Self::Complete,
            "skipped" => Self::Skipped,
            "uncertain" => Self::Uncertain,
            _ => return Err(invalid()),
        })
    }
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Attempt {
    owner: Uuid,
    week: Week,
    generation: i64,
    authority: Option<[u8; 32]>,
    prepared: OffsetDateTime,
    sealed: Option<OffsetDateTime>,
    started: Option<OffsetDateTime>,
    completed: Option<OffsetDateTime>,
    state: State,
}
impl Attempt {
    pub fn owner(&self) -> Uuid {
        self.owner
    }
    pub fn week(&self) -> Week {
        self.week
    }
    pub fn generation(&self) -> i64 {
        self.generation
    }
    pub fn authority(&self) -> Option<[u8; 32]> {
        self.authority
    }
    pub fn prepared(&self) -> OffsetDateTime {
        self.prepared
    }
    pub fn completed(&self) -> Option<OffsetDateTime> {
        self.completed
    }
    pub fn sealed(&self) -> Option<OffsetDateTime> {
        self.sealed
    }
    pub fn started(&self) -> Option<OffsetDateTime> {
        self.started
    }
    pub fn state(&self) -> State {
        self.state
    }
}
#[derive(Clone, Copy)]
pub struct Lease {
    pub id: Uuid,
    pub token: Uuid,
}
/// Private server clock injection. It must not be supplied by an API request.
pub type Clock<'a> = &'a (dyn Fn() -> OffsetDateTime + Send + Sync);

#[derive(Clone)]
pub struct Member {
    slot: i16,
    source_slot: i16,
    bucket: Date,
    generation: i64,
    reference: batch::Reference,
}
impl Member {
    pub fn slot(&self) -> i16 {
        self.slot
    }
    pub fn bucket(&self) -> Date {
        self.bucket
    }
    pub fn generation(&self) -> i64 {
        self.generation
    }
    pub fn reference(&self) -> &batch::Reference {
        &self.reference
    }
}
#[derive(Clone)]
struct Daily {
    date: Date,
    generation: Option<i64>,
    state: Option<String>,
    members: Vec<Member>,
}
#[derive(Clone)]
pub struct Hint {
    owner: Uuid,
    week: Week,
    days: Vec<Daily>,
}
impl Hint {
    pub fn owner(&self) -> Uuid {
        self.owner
    }
    pub fn week(&self) -> Week {
        self.week
    }
    pub fn members(&self) -> impl Iterator<Item = &Member> {
        self.days.iter().flat_map(|day| &day.members)
    }
    pub fn open_batches(&self, generation: i64) -> Vec<batch::Batch> {
        self.days
            .iter()
            .filter(|day| {
                day.generation == Some(generation) && day.state.as_deref() == Some("open")
            })
            .map(|day| batch::Batch {
                owner: self.owner,
                purpose: batch::Purpose::Digest,
                generation,
                date: day.date,
            })
            .collect()
    }
    /// Include all hinted peers, even peers that later become Hidden.
    pub fn accounts(&self) -> Vec<Uuid> {
        let mut accounts = vec![self.owner];
        accounts.extend(self.members().map(|member| member.reference.candidate.peer));
        accounts.sort_unstable();
        accounts.dedup();
        accounts
    }
}
#[derive(Clone)]
pub struct Selection {
    owner: Uuid,
    week: Week,
    generation: i64,
    members: Vec<Member>,
}
impl Selection {
    pub fn owner(&self) -> Uuid {
        self.owner
    }
    pub fn week(&self) -> Week {
        self.week
    }
    pub fn generation(&self) -> i64 {
        self.generation
    }
    pub fn members(&self) -> &[Member] {
        &self.members
    }
    pub fn accounts(&self) -> Vec<Uuid> {
        let mut accounts = vec![self.owner];
        accounts.extend(
            self.members
                .iter()
                .map(|member| member.reference.candidate.peer),
        );
        accounts.sort_unstable();
        accounts.dedup();
        accounts
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Decision {
    Visible,
    Hidden,
    Pending,
}
pub enum Resolved {
    Pending,
    Ready(Selection),
}

pub struct OwnerPage {
    pub owners: Vec<Uuid>,
    pub after: Option<Uuid>,
}

/// Raw64 plus one look-ahead, before any email or consent predicate. This is
/// a scheduler page, not permission to send. Each send job checks its owner.
pub async fn scan_users(
    connection: &mut PgConnection,
    after: Option<Uuid>,
) -> Result<OwnerPage, sqlx::Error> {
    let mut owners: Vec<Uuid> = match after {
        Some(after) => {
            sqlx::query_scalar("SELECT id FROM users WHERE id>$1 ORDER BY id LIMIT 65")
                .bind(after)
                .fetch_all(connection)
                .await?
        }
        None => {
            sqlx::query_scalar("SELECT id FROM users ORDER BY id LIMIT 65")
                .fetch_all(connection)
                .await?
        }
    };
    let more = owners.len() > 64;
    owners.truncate(64);
    let after = if more { owners.last().copied() } else { None };
    Ok(OwnerPage { owners, after })
}

/// Seven exact primary keys. A daily read is at most three typed references.
/// This is a hint, not a lock or a visibility decision. Re-read after locks.
pub async fn hint(
    connection: &mut PgConnection,
    owner: Uuid,
    week: Week,
) -> Result<Hint, sqlx::Error> {
    let mut days = Vec::with_capacity(7);
    for date in week.dates() {
        let row=sqlx::query("SELECT generation,state FROM notice_record_batches WHERE user_id=$1 AND purpose='friendDigest' AND bucket=$2")
            .bind(owner).bind(date).fetch_optional(&mut *connection).await?;
        let mut day = Daily {
            date,
            generation: None,
            state: None,
            members: vec![],
        };
        if let Some(row) = row {
            let generation: i64 = row.try_get("generation")?;
            day.generation = Some(generation);
            day.state = Some(row.try_get("state")?);
            let rows=sqlx::query("SELECT r.*,r.slot AS source_slot,$3::bigint AS generation,source_cost::float8 AS cost_value,source_p99::float8 AS p99_value,source_parts::bigint AS parts_value,old_cost::float8 AS old_cost_value,old_p99::float8 AS old_p99_value,old_parts::bigint AS old_parts_value,target_cost::float8 AS target_cost_value,target_p99::float8 AS target_p99_value,target_parts::bigint AS target_parts_value FROM notice_record_refs r WHERE r.user_id=$1 AND r.purpose='friendDigest' AND r.bucket=$2 ORDER BY r.slot LIMIT 3")
                .bind(owner).bind(date).bind(generation).fetch_all(&mut *connection).await?;
            day.members = rows
                .into_iter()
                .map(read_member)
                .collect::<Result<Vec<_>, _>>()?;
        }
        days.push(day);
    }
    Ok(Hint { owner, week, days })
}

/// Lock only the hinted owner's state and seven daily keys. Account locks
/// must already cover hint.accounts(); this function never extends that set.
pub async fn lock_inputs(connection: &mut PgConnection, hint: &Hint) -> Result<(), sqlx::Error> {
    super::bounds(connection).await?;
    sqlx::query("SELECT notice_before_write()")
        .execute(&mut *connection)
        .await?;
    sqlx::query("SELECT user_id FROM retention_notice_state WHERE user_id=$1 FOR UPDATE")
        .bind(hint.owner)
        .fetch_optional(&mut *connection)
        .await?;
    locked_attempt(connection, hint.owner, hint.week).await?;
    for date in hint.week.dates() {
        sqlx::query("SELECT user_id FROM notice_record_batches WHERE user_id=$1 AND purpose='friendDigest' AND bucket=$2 FOR UPDATE")
            .bind(hint.owner).bind(date).fetch_optional(&mut *connection).await?;
    }
    Ok(())
}

pub fn same_hint(a: &Hint, b: &Hint) -> bool {
    a.owner == b.owner
        && a.week == b.week
        && a.days.len() == b.days.len()
        && a.days.iter().zip(&b.days).all(|(a, b)| {
            a.date == b.date
                && a.generation == b.generation
                && a.state == b.state
                && same_members(&a.members, &b.members)
        })
}
/// All decisions must come from the checked current target under the full
/// sorted lock set. Pending dominates Hidden, so no partial seal is possible.
pub fn select(
    hint: &Hint,
    generation: i64,
    decisions: &[Decision],
) -> Result<Resolved, sqlx::Error> {
    if generation < 0
        || hint
            .days
            .iter()
            .zip(hint.week.dates())
            .any(|(day, date)| day.date != date || day.members.len() > 3)
        || hint.days.len() != 7
        || hint.members().count() > 21
        || decisions.len() != hint.members().count()
    {
        return Err(invalid());
    }
    if hint
        .days
        .iter()
        .any(|day| day.generation == Some(generation) && day.state.as_deref() == Some("open"))
        || decisions.contains(&Decision::Pending)
    {
        return Ok(Resolved::Pending);
    }
    let mut members = vec![];
    let mut decisions = decisions.iter();
    for day in &hint.days {
        for member in &day.members {
            let decision = decisions.next().ok_or_else(invalid)?;
            validate_member(member, hint.week)?;
            if *decision == Decision::Visible
                && day.generation == Some(generation)
                && day.state.as_deref() == Some("sealed")
            {
                members.push(member.clone());
            }
        }
    }
    members.sort_by(|a, b| order(a).cmp(&order(b)));
    let mut kept: Vec<Member> = vec![];
    for member in members {
        if let Some(prior) = kept.iter().find(|prior| same_group(prior, &member)) {
            if order(prior) == order(&member)
                && !same_reference(&prior.reference, &member.reference)
            {
                return Err(invalid());
            }
            continue;
        }
        kept.push(member);
    }
    kept.truncate(3);
    for (slot, member) in kept.iter_mut().enumerate() {
        member.slot = slot as i16;
    }
    Ok(Resolved::Ready(Selection {
        owner: hint.owner,
        week: hint.week,
        generation,
        members: kept,
    }))
}

/// Resolve only saved members. A Pending result preserves every saved child.
/// The caller compares the complete saved selection again before remove().
pub fn retain(saved: &Selection, decisions: &[Decision]) -> Result<Resolved, sqlx::Error> {
    if saved.members.len() > 3 || decisions.len() != saved.members.len() {
        return Err(invalid());
    }
    if decisions.contains(&Decision::Pending) {
        return Ok(Resolved::Pending);
    }
    let mut next = saved.clone();
    next.members = saved
        .members
        .iter()
        .zip(decisions)
        .filter(|(_, decision)| **decision == Decision::Visible)
        .map(|(member, _)| member.clone())
        .collect();
    Ok(Resolved::Ready(next))
}

/// A lock-free read for the long SMTP guard and for restart dispatch.
pub async fn load_attempt(
    connection: &mut PgConnection,
    owner: Uuid,
    week: Week,
) -> Result<Option<Attempt>, sqlx::Error> {
    sqlx::query("SELECT * FROM friend_digest_attempts WHERE user_id=$1 AND week_start=$2")
        .bind(owner)
        .bind(week.0)
        .fetch_optional(connection)
        .await?
        .map(read_attempt)
        .transpose()
}
async fn locked_attempt(
    connection: &mut PgConnection,
    owner: Uuid,
    week: Week,
) -> Result<Option<Attempt>, sqlx::Error> {
    sqlx::query(
        "SELECT * FROM friend_digest_attempts WHERE user_id=$1 AND week_start=$2 FOR UPDATE",
    )
    .bind(owner)
    .bind(week.0)
    .fetch_optional(connection)
    .await?
    .map(read_attempt)
    .transpose()
}
fn read_attempt(row: PgRow) -> Result<Attempt, sqlx::Error> {
    Ok(Attempt {
        owner: row.try_get("user_id")?,
        week: Week::checked(row.try_get("week_start")?)?,
        generation: row.try_get("generation")?,
        authority: row
            .try_get::<Option<Vec<u8>>, _>("authority_hash")?
            .map(|bytes| bytes.try_into().map_err(|_| invalid()))
            .transpose()?,
        prepared: row.try_get("prepared_at")?,
        sealed: row.try_get("selection_sealed_at")?,
        started: row.try_get("started_at")?,
        completed: row.try_get("completed_at")?,
        state: State::read(&row.try_get::<String, _>("state")?)?,
    })
}

/// Call only after current work. Locks held here continue through commit.
/// Existing owner/week identity wins even after consent off/on or pack change.
pub async fn prepare(
    connection: &mut PgConnection,
    owner: Uuid,
    week: Week,
    generation: i64,
    authority: [u8; 32],
    lease: Lease,
    clock: Clock<'_>,
) -> Result<Attempt, sqlx::Error> {
    in_window(week, clock())?;
    if generation < 0 {
        return Err(invalid());
    }
    super::bounds(connection).await?;
    sqlx::query("SELECT notice_before_write()")
        .execute(&mut *connection)
        .await?;
    let old = locked_attempt(connection, owner, week).await?;
    let now = live_lease(connection, lease, clock).await?;
    in_window(week, now)?;
    if let Some(old) = old {
        return Ok(old);
    }
    sqlx::query("INSERT INTO friend_digest_attempts(user_id,week_start,generation,prepared_at,state,authority_hash) VALUES($1,$2,$3,$4,'pending',$5)")
        .bind(owner).bind(week.0).bind(generation).bind(now).bind(authority.as_slice()).execute(&mut *connection).await?;
    load_attempt(connection, owner, week)
        .await?
        .ok_or_else(invalid)
}

/// Save the selected whole daily rows and their seal in one transaction. The
/// caller must roll back on any error. A sealed week cannot enter this path.
pub async fn seal(
    connection: &mut PgConnection,
    expected: &Hint,
    selection: &Selection,
    authority: [u8; 32],
    lease: Lease,
    clock: Clock<'_>,
) -> Result<(), sqlx::Error> {
    in_window(expected.week, clock())?;
    if selection.owner != expected.owner
        || selection.week != expected.week
        || selection.members.len() > 3
    {
        return Err(invalid());
    }
    let attempt = locked_attempt(connection, expected.owner, expected.week)
        .await?
        .ok_or_else(invalid)?;
    if attempt.state != State::Pending
        || attempt.sealed.is_some()
        || attempt.generation != selection.generation
        || attempt.authority != Some(authority)
    {
        return Err(changed());
    }
    let actual = hint(connection, expected.owner, expected.week).await?;
    if !same_hint(expected, &actual) {
        return Err(changed());
    }
    for member in &selection.members {
        if !actual.members().any(|source| {
            member.source_slot == source.source_slot
                && member.bucket == source.bucket
                && member.generation == source.generation
                && same_reference(&member.reference, &source.reference)
        }) {
            return Err(changed());
        }
    }
    live_lease(connection, lease, clock).await?;
    for member in &selection.members {
        insert_member(connection, selection, member).await?;
    }
    let now = live_lease(connection, lease, clock).await?;
    in_window(expected.week, now)?;
    sqlx::query("UPDATE friend_digest_attempts SET selection_sealed_at=$3,state=CASE WHEN $4=0 THEN 'skipped' ELSE 'pending' END WHERE user_id=$1 AND week_start=$2")
        .bind(expected.owner).bind(expected.week.0).bind(now).bind(selection.members.len() as i32).execute(connection).await?;
    Ok(())
}

/// No checkpoint, state, token or job lock is taken by this read.
pub async fn load_selection(
    connection: &mut PgConnection,
    attempt: &Attempt,
) -> Result<Selection, sqlx::Error> {
    let rows=sqlx::query("SELECT s.*,source_cost::float8 AS cost_value,source_p99::float8 AS p99_value,source_parts::bigint AS parts_value,old_cost::float8 AS old_cost_value,old_p99::float8 AS old_p99_value,old_parts::bigint AS old_parts_value,target_cost::float8 AS target_cost_value,target_p99::float8 AS target_p99_value,target_parts::bigint AS target_parts_value FROM friend_digest_selection s WHERE user_id=$1 AND week_start=$2 ORDER BY slot LIMIT 3")
        .bind(attempt.owner).bind(attempt.week.0).fetch_all(connection).await?;
    let members = rows
        .into_iter()
        .map(read_member)
        .collect::<Result<Vec<_>, _>>()?;
    for member in &members {
        validate_member(member, attempt.week)?;
        if member.generation != attempt.generation {
            return Err(invalid());
        }
    }
    Ok(Selection {
        owner: attempt.owner,
        week: attempt.week,
        generation: attempt.generation,
        members,
    })
}

/// Compare each saved member with its complete original daily identity.
/// This lock-free read is used under the long sorted account/peer guard.
/// False is Hidden. It does not remove or refill any weekly child.
pub async fn daily_matches(
    connection: &mut PgConnection,
    selection: &Selection,
) -> Result<Vec<bool>, sqlx::Error> {
    let mut matches = Vec::with_capacity(selection.members.len());
    for member in &selection.members {
        let row=sqlx::query("SELECT r.*,$3::bigint AS generation,r.slot AS source_slot,source_cost::float8 AS cost_value,source_p99::float8 AS p99_value,source_parts::bigint AS parts_value,old_cost::float8 AS old_cost_value,old_p99::float8 AS old_p99_value,old_parts::bigint AS old_parts_value,target_cost::float8 AS target_cost_value,target_p99::float8 AS target_p99_value,target_parts::bigint AS target_parts_value FROM notice_record_refs r JOIN notice_record_batches b USING(user_id,purpose,bucket) WHERE r.user_id=$1 AND r.purpose='friendDigest' AND r.bucket=$2 AND b.generation=$3 AND b.state='sealed' AND r.slot=$4")
            .bind(selection.owner).bind(member.bucket).bind(member.generation).bind(member.source_slot).fetch_optional(&mut *connection).await?;
        let daily = row.map(read_member).transpose()?;
        matches.push(daily.is_some_and(|daily| {
            daily.source_slot == member.source_slot
                && daily.bucket == member.bucket
                && daily.generation == member.generation
                && same_reference(&daily.reference, &member.reference)
        }));
    }
    Ok(matches)
}

/// Apply a fully resolved removal set. The exact old identity must still
/// match. Slots are never compacted and removed members can never be refilled.
pub async fn remove(
    connection: &mut PgConnection,
    expected: &Selection,
    keep: &Selection,
    lease: Lease,
    clock: Clock<'_>,
) -> Result<(), sqlx::Error> {
    if expected.owner != keep.owner
        || expected.week != keep.week
        || expected.generation != keep.generation
        || keep
            .members
            .iter()
            .any(|member| !expected.members.iter().any(|old| same_member(member, old)))
    {
        return Err(invalid());
    }
    let attempt = locked_attempt(connection, expected.owner, expected.week)
        .await?
        .ok_or_else(invalid)?;
    if attempt.state != State::Pending || attempt.sealed.is_none() {
        return Err(changed());
    }
    let actual = load_selection(connection, &attempt).await?;
    if !same_selection(expected, &actual) {
        return Err(changed());
    }
    live_lease(connection, lease, clock).await?;
    let slots: Vec<i16> = keep.members.iter().map(|member| member.slot).collect();
    sqlx::query("DELETE FROM friend_digest_selection WHERE user_id=$1 AND week_start=$2 AND NOT(slot=ANY($3::smallint[]))")
        .bind(expected.owner).bind(expected.week.0).bind(slots).execute(&mut *connection).await?;
    if keep.members.is_empty() {
        sqlx::query(
            "UPDATE friend_digest_attempts SET state='skipped' WHERE user_id=$1 AND week_start=$2",
        )
        .bind(expected.owner)
        .bind(expected.week.0)
        .execute(connection)
        .await?;
    }
    Ok(())
}

/// The token must be issued in this same short transaction. The caller keeps
/// only sorted account/peer and shared deployment guards on its other
/// connection. It rechecks fresh time and lease directly before SMTP.
pub async fn start(
    connection: &mut PgConnection,
    expected: &Selection,
    authority: [u8; 32],
    lease: Lease,
    clock: Clock<'_>,
) -> Result<bool, sqlx::Error> {
    in_window(expected.week, clock())?;
    let attempt = locked_attempt(connection, expected.owner, expected.week)
        .await?
        .ok_or_else(invalid)?;
    if attempt.state != State::Pending
        || attempt.sealed.is_none()
        || attempt.authority != Some(authority)
        || attempt.generation != expected.generation
        || expected.members.is_empty()
    {
        return Ok(false);
    }
    let actual = load_selection(connection, &attempt).await?;
    if !same_selection(expected, &actual) {
        return Err(changed());
    }
    let now = live_lease(connection, lease, clock).await?;
    in_window(expected.week, now)?;
    let eligible:bool=sqlx::query_scalar("SELECT EXISTS(SELECT 1 FROM users u JOIN retention_notice_state s ON s.user_id=u.id WHERE u.id=$1 AND u.deleted_at IS NULL AND (u.banned_until IS NULL OR u.banned_until<=$2) AND u.email IS NOT NULL AND u.email_verified_at IS NOT NULL AND u.prefs->'friendRecordDigest'='true'::jsonb AND s.friend_digest_generation=$3)")
        .bind(attempt.owner).bind(now).bind(attempt.generation).fetch_one(&mut *connection).await?;
    let now = live_lease(connection, lease, clock).await?;
    in_window(expected.week, now)?;
    if !eligible {
        return Ok(false);
    }
    sqlx::query("UPDATE friend_digest_attempts SET state='started',started_at=$3 WHERE user_id=$1 AND week_start=$2")
        .bind(attempt.owner).bind(attempt.week.0).bind(now).execute(connection).await?;
    Ok(true)
}

/// Complete is allowed only after a confirmed SMTP reply. Every uncertain
/// start remains final. Neither terminal state can return to pending.
pub async fn finish(
    connection: &mut PgConnection,
    owner: Uuid,
    week: Week,
    confirmed: bool,
    lease: Lease,
    clock: Clock<'_>,
) -> Result<bool, sqlx::Error> {
    let Some(attempt) = locked_attempt(connection, owner, week).await? else {
        return Ok(false);
    };
    let now = live_lease(connection, lease, clock).await?;
    if attempt.state != State::Started {
        return Ok(false);
    }
    sqlx::query("UPDATE friend_digest_attempts SET state=$3,completed_at=$4 WHERE user_id=$1 AND week_start=$2")
        .bind(owner).bind(week.0).bind(if confirmed {"complete"} else {"uncertain"})
        .bind(confirmed.then_some(now)).execute(connection).await?;
    Ok(true)
}
/// A Started row can be skipped only when the caller knows SMTP did not start.
/// A crash or lost reply must use finish(false), never this known-no-send path.
pub async fn skip(
    connection: &mut PgConnection,
    owner: Uuid,
    week: Week,
    lease: Lease,
    clock: Clock<'_>,
) -> Result<bool, sqlx::Error> {
    let Some(attempt) = locked_attempt(connection, owner, week).await? else {
        return Ok(false);
    };
    live_lease(connection, lease, clock).await?;
    if !matches!(attempt.state, State::Pending | State::Started) {
        return Ok(false);
    }
    sqlx::query(
        "UPDATE friend_digest_attempts SET state='skipped' WHERE user_id=$1 AND week_start=$2",
    )
    .bind(owner)
    .bind(week.0)
    .execute(connection)
    .await?;
    Ok(true)
}

async fn live_lease(
    connection: &mut PgConnection,
    lease: Lease,
    clock: Clock<'_>,
) -> Result<OffsetDateTime, sqlx::Error> {
    let until: Option<OffsetDateTime> = sqlx::query_scalar(
        "SELECT locked_until FROM jobs WHERE id=$1 AND lease_id=$2 AND status='running' FOR UPDATE",
    )
    .bind(lease.id)
    .bind(lease.token)
    .fetch_optional(connection)
    .await?;
    let now = clock();
    if until.is_none_or(|until| until <= now) {
        return Err(sqlx::Error::Protocol("Digest lease is stale".into()));
    }
    Ok(now)
}
fn in_window(week: Week, now: OffsetDateTime) -> Result<(), sqlx::Error> {
    if Window::at(now).is_none_or(|window| window.week() != week) {
        return Err(sqlx::Error::Protocol("Digest slot is closed".into()));
    }
    Ok(())
}
pub fn same_selection(a: &Selection, b: &Selection) -> bool {
    a.owner == b.owner
        && a.week == b.week
        && a.generation == b.generation
        && same_members(&a.members, &b.members)
}
fn same_members(a: &[Member], b: &[Member]) -> bool {
    a.len() == b.len() && a.iter().zip(b).all(|(a, b)| same_member(a, b))
}
fn same_member(a: &Member, b: &Member) -> bool {
    a.slot == b.slot
        && a.source_slot == b.source_slot
        && a.bucket == b.bucket
        && a.generation == b.generation
        && same_reference(&a.reference, &b.reference)
}
fn same_reference(a: &batch::Reference, b: &batch::Reference) -> bool {
    a.candidate == b.candidate
        && a.visibility_epoch == b.visibility_epoch
        && a.incarnation == b.incarnation
        && a.sim == b.sim
        && a.content == b.content
        && a.seed == b.seed
        && a.accepted == b.accepted
        && a.source == b.source
        && a.previous == b.previous
        && a.target == b.target
}
fn same_group(a: &Member, b: &Member) -> bool {
    a.reference.candidate.peer == b.reference.candidate.peer
        && a.reference.candidate.level == b.reference.candidate.level
}
fn order(member: &Member) -> (i64, Uuid, Uuid, &str) {
    let item = &member.reference.candidate;
    (item.revision, item.source, item.peer, &item.level)
}
fn validate_member(member: &Member, week: Week) -> Result<(), sqlx::Error> {
    let reference = &member.reference;
    if !(0..=2).contains(&member.slot)
        || !(0..=2).contains(&member.source_slot)
        || member.bucket < week.0
        || member.bucket >= week.0 + Duration::days(7)
        || member.generation < 0
        || reference.candidate.revision <= 0
        || reference.candidate.level.is_empty()
        || reference.candidate.level.len() > 512
        || reference.visibility_epoch < 0
        || reference.incarnation <= 0
        || reference.sim.is_empty()
        || reference.sim.len() > 128
        || reference.content.is_empty()
        || reference.content.len() > 128
        || reference.seed.is_empty()
        || reference.seed.len() > 20
        || reference.seed.parse::<u64>().is_err()
        || !reference.seed.bytes().all(|byte| byte.is_ascii_digit())
        || (reference.seed.len() > 1 && reference.seed.starts_with('0'))
    {
        return Err(invalid());
    }
    Best::checked(reference.previous.values(), reference.previous.runs())?;
    Best::checked(reference.target.values(), reference.target.runs())?;
    if super::crossing(
        Metrics(reference.previous.values()),
        reference.source,
        Metrics(reference.target.values()),
    )? != reference.candidate.metrics
        || reference.candidate.metrics == 0
    {
        return Err(invalid());
    }
    Ok(())
}
fn invalid() -> sqlx::Error {
    sqlx::Error::Protocol("Digest state is invalid".into())
}
fn changed() -> sqlx::Error {
    sqlx::Error::Protocol("Digest evidence changed".into())
}

fn read_member(row: PgRow) -> Result<Member, sqlx::Error> {
    Ok(Member {
        slot: row.try_get("slot")?,
        source_slot: row.try_get("source_slot")?,
        bucket: row.try_get("bucket")?,
        generation: row.try_get("generation")?,
        reference: batch::Reference {
            candidate: Candidate {
                revision: row.try_get("source_revision")?,
                source: row.try_get("source_run_id")?,
                peer: row.try_get("peer_id")?,
                level: row.try_get("level_ref")?,
                metrics: u8::try_from(row.try_get::<i16, _>("metrics")?).map_err(|_| invalid())?,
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
            previous: read_best(&row, "old")?,
            target: read_best(&row, "target")?,
        },
    })
}
fn read_best(row: &PgRow, prefix: &str) -> Result<Best, sqlx::Error> {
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
async fn insert_member(
    connection: &mut PgConnection,
    selection: &Selection,
    member: &Member,
) -> Result<(), sqlx::Error> {
    let inserted=sqlx::query("INSERT INTO friend_digest_selection(user_id,week_start,slot,bucket,generation,purpose,source_slot,peer_id,visibility_epoch,incarnation,level_ref,sim_version,content_version,seed,source_run_id,source_revision,source_at,metrics,source_cost,source_p99,source_parts,old_cost,old_p99,old_parts,target_cost,target_p99,target_parts,old_cost_run,old_p99_run,old_parts_run,target_cost_run,target_p99_run,target_parts_run) SELECT r.user_id,$2,$3,r.bucket,b.generation,r.purpose,r.slot,r.peer_id,r.visibility_epoch,r.incarnation,r.level_ref,r.sim_version,r.content_version,r.seed,r.source_run_id,r.source_revision,r.source_at,r.metrics,r.source_cost,r.source_p99,r.source_parts,r.old_cost,r.old_p99,r.old_parts,r.target_cost,r.target_p99,r.target_parts,r.old_cost_run,r.old_p99_run,r.old_parts_run,r.target_cost_run,r.target_p99_run,r.target_parts_run FROM notice_record_refs r JOIN notice_record_batches b USING(user_id,purpose,bucket) WHERE r.user_id=$1 AND r.purpose='friendDigest' AND r.bucket=$4 AND r.slot=$5 AND b.generation=$6 AND b.state='sealed'")
        .bind(selection.owner).bind(selection.week.0).bind(member.slot).bind(member.bucket).bind(member.source_slot).bind(selection.generation).execute(connection).await?;
    if inserted.rows_affected() != 1 {
        return Err(changed());
    }
    Ok(())
}

/// A raw ledger page for bounded90-day cleanup. Each parent owns at most three
/// selection rows. Daily batches, sources and decision fan-out need their own
/// bounded pages and cannot be deleted through this helper.
#[derive(Clone, Copy, Debug)]
pub struct CleanupSweep {
    day: Date,
}
impl CleanupSweep {
    pub fn checked(day: Date, now: OffsetDateTime) -> Result<Self, sqlx::Error> {
        let sweep = Self { day };
        sweep.cutoff(now)?;
        Ok(sweep)
    }
    pub fn day(self) -> Date {
        self.day
    }
    pub fn cutoff(self, now: OffsetDateTime) -> Result<Date, sqlx::Error> {
        if self.day > now.to_offset(UtcOffset::UTC).date() {
            return Err(invalid());
        }
        self.day.checked_sub(Duration::days(90)).ok_or_else(invalid)
    }
}
pub struct CleanupPage {
    keys: Vec<(Uuid, Date)>,
    after: Option<(Uuid, Date)>,
}
impl CleanupPage {
    pub fn after(&self) -> Option<(Uuid, Date)> {
        self.after
    }
    pub fn accounts(&self) -> Vec<Uuid> {
        let mut owners: Vec<_> = self.keys.iter().map(|key| key.0).collect();
        owners.dedup();
        owners
    }
    pub fn len(&self) -> usize {
        self.keys.len()
    }
    pub fn is_empty(&self) -> bool {
        self.keys.is_empty()
    }
}
pub async fn cleanup_page(
    connection: &mut PgConnection,
    after: Option<(Uuid, Date)>,
) -> Result<CleanupPage, sqlx::Error> {
    let mut keys:Vec<(Uuid,Date)>=match after {
        Some((owner,week))=>sqlx::query_as("SELECT user_id,week_start FROM friend_digest_attempts WHERE (user_id,week_start)>($1,$2) ORDER BY user_id,week_start LIMIT 65").bind(owner).bind(week).fetch_all(connection).await?,
        None=>sqlx::query_as("SELECT user_id,week_start FROM friend_digest_attempts ORDER BY user_id,week_start LIMIT 65").fetch_all(connection).await?,
    };
    let more = keys.len() > 64;
    keys.truncate(64);
    let after = if more { keys.last().copied() } else { None };
    Ok(CleanupPage { keys, after })
}
/// Caller holds page.accounts() in sorted order. Expired pending/started weeks
/// become terminal before removal. Stale jobs still fail the UTC slot check,
/// so removal cannot reopen an old week. At most64 parents and192 children go.
pub async fn cleanup_weeks(
    connection: &mut PgConnection,
    page: &CleanupPage,
    sweep: CleanupSweep,
    lease: Lease,
    clock: Clock<'_>,
) -> Result<u64, sqlx::Error> {
    super::bounds(connection).await?;
    // Exact primary keys keep a small page independent of the full ledger.
    // An array join can choose a scan of every parent even for64 keys.
    for (owner, week) in &page.keys {
        sqlx::query("SELECT user_id FROM friend_digest_attempts WHERE user_id=$1 AND week_start=$2 FOR UPDATE")
            .bind(owner).bind(week).fetch_optional(&mut *connection).await?;
    }
    let now = live_lease(connection, lease, clock).await?;
    let cutoff = sweep.cutoff(now)?;
    // The lease row serializes duplicate dispatch after disjoint raw hints.
    // Check before the terminal UPDATE as well as the parent DELETE.
    let replayed: bool =
        sqlx::query_scalar("SELECT EXISTS(SELECT 1 FROM jobs WHERE dedupe_key=$1)")
            .bind(format!("notice.retention:continue:{}", lease.id))
            .fetch_one(&mut *connection)
            .await?;
    if replayed {
        return Ok(0);
    }
    let mut removed = 0;
    for (owner, week) in &page.keys {
        sqlx::query("UPDATE friend_digest_attempts SET state=CASE WHEN state='pending' THEN 'skipped' ELSE 'uncertain' END WHERE user_id=$1 AND week_start=$2 AND week_start+7<=$3 AND state IN ('pending','started')")
            .bind(owner).bind(week).bind(cutoff).execute(&mut *connection).await?;
        removed += sqlx::query("DELETE FROM friend_digest_attempts WHERE user_id=$1 AND week_start=$2 AND week_start+7<=$3 AND state IN ('complete','skipped','uncertain')")
            .bind(owner).bind(week).bind(cutoff).execute(&mut *connection).await?.rows_affected();
    }
    let final_now = live_lease(connection, lease, clock).await?;
    sweep.cutoff(final_now)?;
    if final_now < now {
        return Err(invalid());
    }
    Ok(removed)
}

#[cfg(test)]
#[path = "digest_tests.rs"]
mod tests;
