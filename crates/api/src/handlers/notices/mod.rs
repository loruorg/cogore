//! Private bounded inbox reads. A pending reference never becomes a deletion.
mod authority;
mod cursor;

use axum::{
    Extension, Json,
    body::Bytes,
    extract::{Path, State},
    http::{HeaderMap, StatusCode},
};
use cogore_auth::AuthSession;
use cogore_common::error::ApiError;
use cogore_db::notice_history::{self, batch, visible};
use serde::Deserialize;
use sqlx::{PgConnection, Postgres, Row, Transaction, postgres::PgRow};
use time::{Date, Duration, OffsetDateTime};
use uuid::Uuid;

use crate::{
    AppState, RequestId,
    http::{self, ApiQuery, Failure},
    models,
};
use authority::Authority;
use cursor::Cursor;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Query {
    cursor: Option<String>,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct EmptyQuery {}

fn unavailable(id: &RequestId) -> Failure {
    Failure::new(ApiError::NotReady, id)
}
fn invalid(id: &RequestId) -> Failure {
    Failure::new(
        ApiError::Validation("The notice request is invalid.".into()),
        id,
    )
}
async fn begin(
    state: &AppState,
    id: &RequestId,
) -> Result<Transaction<'static, Postgres>, Failure> {
    let mut tx = state
        .pool
        .as_ref()
        .ok_or_else(|| unavailable(id))?
        .begin()
        .await
        .map_err(|_| unavailable(id))?;
    notice_history::bounds(&mut tx)
        .await
        .map_err(|_| unavailable(id))?;
    Ok(tx)
}
async fn live(
    connection: &mut PgConnection,
    actor: &AuthSession,
    now: OffsetDateTime,
    id: &RequestId,
) -> Result<(), Failure> {
    let active: bool = sqlx::query_scalar("SELECT EXISTS(SELECT 1 FROM users u JOIN sessions s ON s.user_id=u.id WHERE u.id=$1 AND u.deleted_at IS NULL AND (u.banned_until IS NULL OR u.banned_until<=$2) AND s.id=$3 AND s.token_hash=$4 AND s.expires_at>$2 AND s.idle_expires_at>$2)")
        .bind(actor.user_id).bind(now).bind(actor.id).bind(&actor.token_hash)
        .fetch_one(connection).await.map_err(|_| unavailable(id))?;
    if active {
        Ok(())
    } else {
        Err(Failure::new(ApiError::Unauthorized, id))
    }
}
async fn finish(
    mut tx: Transaction<'static, Postgres>,
    state: &AppState,
    actor: &AuthSession,
    id: &RequestId,
) -> Result<(), Failure> {
    live(&mut tx, actor, state.clock.now(), id).await?;
    tx.commit().await.map_err(|_| unavailable(id))
}
async fn accounts(
    connection: &mut PgConnection,
    actor: &AuthSession,
    refs: &[batch::Reference],
    id: &RequestId,
) -> Result<(), Failure> {
    let mut users = vec![actor.user_id];
    users.extend(refs.iter().map(|reference| reference.candidate.peer));
    users.sort_unstable();
    users.dedup();
    sqlx::query("SELECT id FROM users WHERE id=ANY($1) ORDER BY id FOR NO KEY UPDATE")
        .bind(users)
        .fetch_all(connection)
        .await
        .map_err(|_| unavailable(id))?;
    Ok(())
}

#[derive(PartialEq)]
struct Entry {
    id: Uuid,
    kind: String,
    bucket: Date,
    generation: i64,
    created_at: OffsetDateTime,
    read_at: Option<OffsetDateTime>,
}
impl Entry {
    fn from_row(row: &PgRow) -> Result<Self, sqlx::Error> {
        Ok(Self {
            id: row.try_get("id")?,
            kind: row.try_get("kind")?,
            bucket: row.try_get("bucket")?,
            generation: row.try_get("consent_generation")?,
            created_at: row.try_get("created_at")?,
            read_at: row.try_get("read_at")?,
        })
    }
    fn key(&self, owner: Uuid) -> batch::Batch {
        batch::Batch {
            owner,
            purpose: batch::Purpose::Record,
            generation: self.generation,
            date: self.bucket,
        }
    }
    fn same_identity(&self, other: &Self) -> bool {
        self.id == other.id
            && self.kind == other.kind
            && self.bucket == other.bucket
            && self.generation == other.generation
            && self.created_at == other.created_at
    }
    fn displayable(&self, now: OffsetDateTime) -> bool {
        self.created_at <= now && self.created_at >= now - Duration::days(90)
    }
}
async fn entry(
    connection: &mut PgConnection,
    owner: Uuid,
    notice: Uuid,
    lock: bool,
    id: &RequestId,
) -> Result<Option<Entry>, Failure> {
    let sql = if lock {
        "SELECT id,kind,bucket,consent_generation,created_at,read_at FROM retention_notices WHERE user_id=$1 AND id=$2 FOR UPDATE"
    } else {
        "SELECT id,kind,bucket,consent_generation,created_at,read_at FROM retention_notices WHERE user_id=$1 AND id=$2"
    };
    sqlx::query(sql)
        .bind(owner)
        .bind(notice)
        .fetch_optional(connection)
        .await
        .map_err(|_| unavailable(id))?
        .as_ref()
        .map(Entry::from_row)
        .transpose()
        .map_err(|_| unavailable(id))
}
fn same_references(a: &[batch::Reference], b: &[batch::Reference]) -> bool {
    a.len() == b.len()
        && a.iter().zip(b).all(|(a, b)| {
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
        })
}
enum Checked {
    Visible(models::Notice),
    Hidden,
    Pending,
}
async fn item<'a>(
    state: &'a AppState,
    actor: &AuthSession,
    notice: Uuid,
    mark_read: bool,
    authority: &mut Option<Authority<'a>>,
    id: &RequestId,
) -> Result<Checked, Failure> {
    // At most two complete lock attempts. Never extend an account lock set.
    for _ in 0..2 {
        let mut hint_tx = begin(state, id).await?;
        let hint = entry(&mut hint_tx, actor.user_id, notice, false, id).await?;
        let hints = if let Some(row) = &hint {
            if row.kind == "friendRecordBeaten" {
                visible::references(&mut hint_tx, row.key(actor.user_id))
                    .await
                    .map_err(|_| unavailable(id))?
            } else {
                vec![]
            }
        } else {
            vec![]
        };
        hint_tx.commit().await.map_err(|_| unavailable(id))?;
        if hint
            .as_ref()
            .is_some_and(|row| row.kind == "friendRecordBeaten")
            && authority.is_none()
        {
            *authority = Some(Authority::new(state, id)?);
        }
        let mut tx = begin(state, id).await?;
        accounts(&mut tx, actor, &hints, id).await?;
        live(&mut tx, actor, state.clock.now(), id).await?;
        sqlx::query("SELECT user_id FROM retention_notice_state WHERE user_id=$1 FOR UPDATE")
            .bind(actor.user_id)
            .fetch_optional(&mut *tx)
            .await
            .map_err(|_| unavailable(id))?;
        let Some(mut row) = entry(&mut tx, actor.user_id, notice, true, id).await? else {
            finish(tx, state, actor, id).await?;
            return Ok(Checked::Hidden);
        };
        if !hint.as_ref().is_some_and(|hint| hint.same_identity(&row)) {
            tx.rollback().await.map_err(|_| unavailable(id))?;
            continue;
        }
        let now = state.clock.now();
        if !row.displayable(now) {
            finish(tx, state, actor, id).await?;
            return Ok(Checked::Hidden);
        }
        // An old row outside the current 100-item display cannot be marked
        // read through an ID saved before bounded pruning finished.
        let retained: bool = sqlx::query_scalar("SELECT EXISTS(SELECT 1 FROM (SELECT id FROM retention_notices WHERE user_id=$1 ORDER BY created_at DESC,id DESC LIMIT 100) kept WHERE id=$2)")
            .bind(actor.user_id).bind(notice).fetch_one(&mut *tx).await.map_err(|_| unavailable(id))?;
        if !retained {
            finish(tx, state, actor, id).await?;
            return Ok(Checked::Hidden);
        }
        let mut records = vec![];
        let kind = match row.kind.as_str() {
            "reminderPaused" => models::NoticeKind::ReminderPaused,
            "friendRecordBeaten" => {
                let key = row.key(actor.user_id);
                let sealed: bool = sqlx::query_scalar("SELECT EXISTS(SELECT 1 FROM notice_record_batches WHERE user_id=$1 AND purpose=$2 AND bucket=$3 AND generation=$4 AND state='sealed')")
                    .bind(key.owner).bind(key.purpose.name()).bind(key.date).bind(key.generation)
                    .fetch_one(&mut *tx).await.map_err(|_| unavailable(id))?;
                let refs = visible::references(&mut tx, key)
                    .await
                    .map_err(|_| unavailable(id))?;
                if !same_references(&hints, &refs) {
                    tx.rollback().await.map_err(|_| unavailable(id))?;
                    continue;
                }
                if !sealed
                    || !visible::consent_current(&mut tx, key, now)
                        .await
                        .map_err(|_| unavailable(id))?
                {
                    finish(tx, state, actor, id).await?;
                    return Ok(Checked::Hidden);
                }
                let authority = authority.as_ref().ok_or_else(|| unavailable(id))?;
                authority.lock_version(&mut tx, id).await?;
                let mut hidden = vec![];
                let mut pending = false;
                for reference in &refs {
                    let status = match authority.target(&reference.candidate.level, id)? {
                        Some(target) => {
                            visible::check(&mut tx, actor.user_id, reference, &target, now)
                                .await
                                .map_err(|_| unavailable(id))?
                        }
                        None => visible::CurrentStatus::Hidden,
                    };
                    match status {
                        visible::CurrentStatus::Pending => pending = true,
                        visible::CurrentStatus::Hidden => hidden.push(reference),
                        visible::CurrentStatus::Visible(peer) => {
                            let metrics = [
                                models::NoticeMetric::Cost,
                                models::NoticeMetric::P99,
                                models::NoticeMetric::Parts,
                            ]
                            .into_iter()
                            .enumerate()
                            .filter_map(|(index, metric)| {
                                (reference.candidate.metrics & (1 << index) != 0).then_some(metric)
                            })
                            .collect();
                            records.push(models::NoticeRecord {
                                peer: models::NoticePeer {
                                    user_id: peer.user_id.to_string(),
                                    handle: peer.handle,
                                    display_name: peer.display_name,
                                },
                                level_id: reference.candidate.level.clone(),
                                metrics,
                            });
                        }
                    }
                }
                if pending {
                    live(&mut tx, actor, state.clock.now(), id).await?;
                    finish(tx, state, actor, id).await?;
                    return Ok(Checked::Pending);
                }
                for reference in hidden {
                    sqlx::query("DELETE FROM notice_record_refs WHERE user_id=$1 AND purpose=$2 AND bucket=$3 AND peer_id=$4 AND level_ref=$5")
                        .bind(key.owner).bind(key.purpose.name()).bind(key.date).bind(reference.candidate.peer)
                        .bind(&reference.candidate.level).execute(&mut *tx).await.map_err(|_| unavailable(id))?;
                }
                if records.is_empty() {
                    live(&mut tx, actor, state.clock.now(), id).await?;
                    finish(tx, state, actor, id).await?;
                    return Ok(Checked::Hidden);
                }
                models::NoticeKind::FriendRecordBeaten
            }
            _ => return Err(unavailable(id)),
        };
        let now = state.clock.now();
        live(&mut tx, actor, now, id).await?;
        if !row.displayable(now) {
            tx.rollback().await.map_err(|_| unavailable(id))?;
            return Ok(Checked::Hidden);
        }
        if mark_read {
            row.read_at = Some(sqlx::query_scalar("UPDATE retention_notices SET read_at=COALESCE(read_at,$3) WHERE user_id=$1 AND id=$2 RETURNING read_at")
                .bind(actor.user_id).bind(notice).bind(now).fetch_one(&mut *tx).await.map_err(|_| unavailable(id))?);
        }
        let result = models::Notice {
            id: row.id.to_string(),
            kind,
            created_at: http::time(row.created_at),
            read_at: row.read_at.map(http::time),
            records,
        };
        finish(tx, state, actor, id).await?;
        return Ok(Checked::Visible(result));
    }
    Err(unavailable(id))
}

pub async fn list(
    State(state): State<AppState>,
    Extension(id): Extension<RequestId>,
    headers: HeaderMap,
    ApiQuery(query): ApiQuery<Query>,
) -> Result<Json<models::NoticePage>, Failure> {
    let actor = http::session(&state, &headers, &id).await?;
    let cursor = query
        .cursor
        .as_deref()
        .map(|raw| Cursor::parse(raw, actor.user_id).map_err(|_| invalid(&id)))
        .transpose()?;
    let mut tx = begin(&state, &id).await?;
    accounts(&mut tx, &actor, &[], &id).await?;
    live(&mut tx, &actor, state.clock.now(), &id).await?;
    // The inner index range has a fixed 100-row bound even while an older
    // display-prune job is incomplete. Never refill after privacy filtering.
    let mut rows = sqlx::query("WITH kept AS MATERIALIZED (SELECT id,created_at FROM retention_notices WHERE user_id=$1 ORDER BY created_at DESC,id DESC LIMIT 100) SELECT id,created_at FROM kept WHERE created_at BETWEEN $2 AND $3 AND ($4::timestamptz IS NULL OR (created_at,id)<($4,$5::uuid)) ORDER BY created_at DESC,id DESC LIMIT 21")
        .bind(actor.user_id).bind(state.clock.now()-Duration::days(90)).bind(state.clock.now())
        .bind(cursor.map(|c|c.created_at)).bind(cursor.map(|c|c.id)).fetch_all(&mut *tx).await.map_err(|_| unavailable(&id))?;
    live(&mut tx, &actor, state.clock.now(), &id).await?;
    tx.commit().await.map_err(|_| unavailable(&id))?;
    let more = rows.len() > 20;
    rows.truncate(20);
    let next_cursor = if more {
        rows.last().map(|row| {
            Cursor {
                id: row.get("id"),
                created_at: row.get("created_at"),
            }
            .encode(actor.user_id)
        })
    } else {
        None
    };
    let mut page = models::NoticePage {
        items: vec![],
        next_cursor,
        pending: false,
    };
    let mut authority = None;
    for row in rows {
        match item(&state, &actor, row.get("id"), false, &mut authority, &id).await? {
            Checked::Visible(notice) => page.items.push(notice),
            Checked::Hidden => {}
            Checked::Pending => page.pending = true,
        }
    }
    let mut tx = begin(&state, &id).await?;
    accounts(&mut tx, &actor, &[], &id).await?;
    finish(tx, &state, &actor, &id).await?;
    Ok(Json(page))
}

pub async fn read(
    State(state): State<AppState>,
    Extension(id): Extension<RequestId>,
    headers: HeaderMap,
    Path(raw): Path<String>,
    ApiQuery(_): ApiQuery<EmptyQuery>,
    body: Bytes,
) -> Result<StatusCode, Failure> {
    let actor = http::session(&state, &headers, &id).await?;
    let notice = Uuid::parse_str(&raw).map_err(|_| invalid(&id))?;
    if notice.to_string() != raw || !body.is_empty() {
        return Err(invalid(&id));
    }
    state
        .auth
        .as_ref()
        .ok_or_else(|| unavailable(&id))?
        .rate_limit("notices.read", actor.user_id.as_bytes(), 30, 60)
        .await
        .map_err(|e| Failure::auth(e, &id))?;
    match item(&state, &actor, notice, true, &mut None, &id).await? {
        Checked::Visible(_) => Ok(StatusCode::NO_CONTENT),
        Checked::Hidden => Err(Failure::new(ApiError::NotFound, &id)),
        Checked::Pending => Err(Failure::new(ApiError::NoticePending, &id)),
    }
}
