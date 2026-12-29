//! Private current-result pages. Callers hold the complete account lock set in
//! UUID order before entering this module. No request supplies a target hash.
use super::{Best, Page, Target};
use sqlx::{PgConnection, Row, postgres::PgRow};
use time::OffsetDateTime;
use uuid::Uuid;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CurrentTarget {
    level: String,
    seed: String,
    sim: String,
    content: String,
    authority: [u8; 32],
}
impl CurrentTarget {
    /// Only a trusted server helper may call this with its loaded checked pack.
    /// This type has no deserializer and is not an API input or output.
    pub fn from_trusted(target: Target<'_>, authority: [u8; 32]) -> Result<Self, sqlx::Error> {
        if target.level.is_empty()
            || target.level.len() > 512
            || target.sim.is_empty()
            || target.sim.len() > 128
            || target.content.is_empty()
            || target.content.len() > 128
            || target.seed.is_empty()
            || target.seed.len() > 20
            || target.seed.parse::<u64>().is_err()
            || !target.seed.bytes().all(|byte| byte.is_ascii_digit())
            || (target.seed.len() > 1 && target.seed.starts_with('0'))
        {
            return Err(invalid());
        }
        Ok(Self {
            level: target.level.into(),
            seed: target.seed.into(),
            sim: target.sim.into(),
            content: target.content.into(),
            authority,
        })
    }
    pub fn target(&self) -> Target<'_> {
        Target {
            level: &self.level,
            seed: &self.seed,
            sim: &self.sim,
            content: &self.content,
        }
    }
}

#[derive(Debug, PartialEq)]
pub enum Status {
    Ready(Best),
    Pending(Uuid),
}
pub struct Hint {
    pub owner: Uuid,
    pub level: String,
}
pub struct Step {
    id: Uuid,
    owner: Uuid,
    target: CurrentTarget,
    generation: i64,
    boundary: i64,
    token: Uuid,
    page: i64,
    after: Option<Uuid>,
    best: Best,
}
impl Step {
    pub async fn scan(&self, connection: &mut PgConnection) -> Result<Page, sqlx::Error> {
        super::scan_page(
            connection,
            self.owner,
            self.boundary,
            self.after,
            self.target.target(),
            self.best,
        )
        .await
    }
}
struct Saved {
    id: Uuid,
    generation: i64,
    boundary: i64,
    token: Uuid,
    page: i64,
    after: Option<Uuid>,
    best: Best,
    ready: bool,
}
impl Saved {
    fn read(row: PgRow) -> Result<Self, sqlx::Error> {
        Ok(Self {
            id: row.try_get("id")?,
            generation: row.try_get("owner_generation")?,
            boundary: row.try_get("boundary")?,
            token: row.try_get("scan_token")?,
            page: row.try_get("page_no")?,
            after: row.try_get("after_run")?,
            best: Best::checked(
                [
                    row.try_get("cost")?,
                    row.try_get("p99")?,
                    row.try_get("parts")?,
                ],
                [
                    row.try_get("cost_run")?,
                    row.try_get("p99_run")?,
                    row.try_get("parts_run")?,
                ],
            )?,
            ready: row.try_get::<String, _>("state")? == "ready",
        })
    }
}

/// Read only to discover the one account lock needed by a refresh job. The
/// caller must lock that account and re-read the checkpoint with load_step.
pub async fn hint(connection: &mut PgConnection, id: Uuid) -> Result<Option<Hint>, sqlx::Error> {
    sqlx::query("SELECT user_id,level_ref FROM notice_current_checkpoints WHERE id=$1")
        .bind(id)
        .fetch_optional(connection)
        .await?
        .map(|row| {
            Ok(Hint {
                owner: row.try_get("user_id")?,
                level: row.try_get("level_ref")?,
            })
        })
        .transpose()
}

/// Read one Ready checkpoint without a row lock, write, or refresh job. The
/// caller holds the owner account and shared deployment guards. A stale,
/// missing, or incomplete checkpoint returns None and cannot authorize mail.
pub async fn peek_ready(
    connection: &mut PgConnection,
    owner: Uuid,
    target: &CurrentTarget,
) -> Result<Option<Best>, sqlx::Error> {
    before_locks(connection).await?;
    let unaccepted: bool = sqlx::query_scalar("SELECT EXISTS(SELECT 1 FROM notice_run_pending WHERE transaction_id=pg_current_xact_id()) OR EXISTS(SELECT 1 FROM notice_evaluation_pending WHERE transaction_id=pg_current_xact_id())")
        .fetch_one(&mut *connection).await?;
    if unaccepted {
        return Err(invalid());
    }
    let row = sqlx::query("SELECT c.id,c.owner_generation,c.boundary,c.scan_token,c.page_no,c.after_run,c.state,(c.best).cost::float8 AS cost,(c.best).p99::float8 AS p99,(c.best).parts::float8 AS parts,(c.best).cost_run,(c.best).p99_run,(c.best).parts_run FROM notice_current_checkpoints c JOIN notice_owner_generations g ON g.user_id=c.user_id AND g.generation=c.owner_generation WHERE c.user_id=$1 AND c.level_ref=$2 AND c.seed=$3 AND c.sim_version=$4 AND c.content_version=$5 AND c.authority_hash=$6 AND c.state='ready'")
        .bind(owner).bind(&target.level).bind(&target.seed).bind(&target.sim).bind(&target.content)
        .bind(target.authority.as_slice()).fetch_optional(connection).await?;
    row.map(Saved::read)
        .transpose()
        .map(|saved| saved.map(|saved| saved.best))
}

/// A single exact key lookup and at most one deduped refresh job. This never
/// scans run history. The owner row remains locked through the caller's commit.
pub async fn request(
    connection: &mut PgConnection,
    owner: Uuid,
    target: &CurrentTarget,
    now: OffsetDateTime,
) -> Result<Status, sqlx::Error> {
    before_locks(connection).await?;
    let generation: i64 = sqlx::query_scalar(
        "SELECT generation FROM notice_owner_generations WHERE user_id=$1 FOR SHARE",
    )
    .bind(owner)
    .fetch_one(&mut *connection)
    .await?;
    let saved = exact(connection, owner, target).await?;
    let saved = match saved {
        Some(saved) if saved.generation == generation => saved,
        Some(saved) => restart(connection, saved, generation, now).await?,
        None => {
            let boundary = boundary(connection).await?;
            let saved = Saved {
                id: Uuid::now_v7(),
                generation,
                boundary,
                token: Uuid::now_v7(),
                page: 0,
                after: None,
                best: Best::default(),
                ready: false,
            };
            sqlx::query("INSERT INTO notice_current_checkpoints(id,user_id,level_ref,seed,sim_version,content_version,authority_hash,owner_generation,boundary,scan_token,best,updated_at) VALUES($1,$2,$3,$4,$5,$6,$7,$8,$9,$10,ROW(NULL,NULL,NULL,NULL,NULL,NULL)::notice_best_projection,$11)")
                .bind(saved.id).bind(owner).bind(&target.level).bind(&target.seed).bind(&target.sim)
                .bind(&target.content).bind(target.authority.as_slice()).bind(generation).bind(boundary)
                .bind(saved.token).bind(now).execute(&mut *connection).await?;
            saved
        }
    };
    if saved.ready {
        return Ok(Status::Ready(saved.best));
    }
    enqueue(connection, saved.id, saved.token, saved.page, now).await?;
    Ok(Status::Pending(saved.id))
}

async fn exact(
    connection: &mut PgConnection,
    owner: Uuid,
    target: &CurrentTarget,
) -> Result<Option<Saved>, sqlx::Error> {
    sqlx::query("SELECT id,owner_generation,boundary,scan_token,page_no,after_run,state,(best).cost::float8 AS cost,(best).p99::float8 AS p99,(best).parts::float8 AS parts,(best).cost_run,(best).p99_run,(best).parts_run FROM notice_current_checkpoints WHERE user_id=$1 AND level_ref=$2 AND seed=$3 AND sim_version=$4 AND content_version=$5 AND authority_hash=$6 FOR UPDATE")
        .bind(owner).bind(&target.level).bind(&target.seed).bind(&target.sim).bind(&target.content)
        .bind(target.authority.as_slice()).fetch_optional(connection).await?.map(Saved::read).transpose()
}

/// Caller has locked owner, checked its trusted pack and deployment versions.
/// Old token/page jobs are no-ops. A changed generation commits only a restart
/// and its new job; the old job cannot advance the new scan.
pub async fn load_step(
    connection: &mut PgConnection,
    owner: Uuid,
    id: Uuid,
    token: Uuid,
    page: i64,
    target: &CurrentTarget,
    now: OffsetDateTime,
) -> Result<Option<Step>, sqlx::Error> {
    before_locks(connection).await?;
    if page < 0 {
        return Err(invalid());
    }
    let generation: Option<i64> = sqlx::query_scalar(
        "SELECT generation FROM notice_owner_generations WHERE user_id=$1 FOR UPDATE",
    )
    .bind(owner)
    .fetch_optional(&mut *connection)
    .await?;
    let Some(generation) = generation else {
        return Ok(None);
    };
    let Some(saved) = exact(connection, owner, target).await? else {
        return Ok(None);
    };
    if saved.id != id || saved.token != token || saved.page != page {
        return Ok(None);
    }
    if saved.generation != generation {
        let reset = restart(connection, saved, generation, now).await?;
        enqueue(connection, reset.id, reset.token, reset.page, now).await?;
        return Ok(None);
    }
    if saved.ready {
        return Ok(None);
    }
    Ok(Some(Step {
        id,
        owner,
        target: target.clone(),
        generation,
        boundary: saved.boundary,
        token,
        page,
        after: saved.after,
        best: saved.best,
    }))
}

/// Save one bounded page and its continuation in the same transaction. The
/// caller must validate its still-locked job lease again before commit.
pub async fn advance(
    connection: &mut PgConnection,
    step: Step,
    page: Page,
    now: OffsetDateTime,
) -> Result<bool, sqlx::Error> {
    before_locks(connection).await?;
    Best::checked(page.best.values(), page.best.runs())?;
    let next = step.page.checked_add(1).ok_or_else(invalid)?;
    let values = page.best.values();
    let runs = page.best.runs();
    let count = sqlx::query("UPDATE notice_current_checkpoints SET page_no=$6,after_run=$7,best=ROW(($8::float8[])[1],($8::float8[])[2],(($8::float8[])[3])::bigint,($9::uuid[])[1],($9::uuid[])[2],($9::uuid[])[3])::notice_best_projection,state=$10,updated_at=$11 WHERE id=$1 AND user_id=$2 AND owner_generation=$3 AND scan_token=$4 AND page_no=$5 AND state='scanning' AND owner_generation=(SELECT generation FROM notice_owner_generations WHERE user_id=$2)")
        .bind(step.id).bind(step.owner).bind(step.generation).bind(step.token).bind(step.page)
        .bind(next).bind(page.after).bind(values.as_slice()).bind(runs.as_slice())
        .bind(if page.done { "ready" } else { "scanning" }).bind(now).execute(&mut *connection).await?.rows_affected();
    if count == 0 {
        return Ok(false);
    }
    if !page.done {
        enqueue(connection, step.id, step.token, next, now).await?;
    }
    Ok(true)
}

async fn restart(
    connection: &mut PgConnection,
    saved: Saved,
    generation: i64,
    now: OffsetDateTime,
) -> Result<Saved, sqlx::Error> {
    if generation <= saved.generation {
        return Err(invalid());
    }
    let boundary = boundary(connection).await?;
    let token = Uuid::now_v7();
    sqlx::query("UPDATE notice_current_checkpoints SET owner_generation=$2,boundary=$3,scan_token=$4,page_no=0,after_run=NULL,best=ROW(NULL,NULL,NULL,NULL,NULL,NULL)::notice_best_projection,state='scanning',updated_at=$5 WHERE id=$1")
        .bind(saved.id).bind(generation).bind(boundary).bind(token).bind(now).execute(connection).await?;
    Ok(Saved {
        id: saved.id,
        generation,
        boundary,
        token,
        page: 0,
        after: None,
        best: Best::default(),
        ready: false,
    })
}
async fn boundary(connection: &mut PgConnection) -> Result<i64, sqlx::Error> {
    sqlx::query_scalar("SELECT revision FROM notice_acceptance_clock WHERE singleton")
        .fetch_one(connection)
        .await
}
async fn enqueue(
    connection: &mut PgConnection,
    id: Uuid,
    token: Uuid,
    page: i64,
    now: OffsetDateTime,
) -> Result<(), sqlx::Error> {
    sqlx::query("INSERT INTO jobs(id,kind,payload,run_at,dedupe_key) VALUES($1,'notice.current.refresh',$2,$3,$4) ON CONFLICT(dedupe_key) DO NOTHING")
        .bind(Uuid::now_v7()).bind(serde_json::json!({"checkpointId":id,"scanToken":token,"page":page}))
        .bind(now).bind(format!("notice.current.refresh:{id}:{token}:{page}")).execute(connection).await?;
    Ok(())
}
fn invalid() -> sqlx::Error {
    sqlx::Error::Protocol("Notice current result is invalid".into())
}

async fn before_locks(connection: &mut PgConnection) -> Result<(), sqlx::Error> {
    sqlx::query("SELECT notice_before_write()")
        .execute(connection)
        .await?;
    Ok(())
}
