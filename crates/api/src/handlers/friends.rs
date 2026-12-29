use axum::{
    Extension, Json,
    extract::{Path, State},
    http::{HeaderMap, StatusCode},
};
use cogore_auth::AuthSession;
use cogore_common::error::ApiError;
use sqlx::{PgConnection, Postgres, Row, Transaction, postgres::PgRow};
use time::OffsetDateTime;
use uuid::Uuid;

use crate::{
    AppState, RequestId,
    http::{self, ApiJson, ApiQuery, Failure},
    models,
};

fn unavailable(id: &RequestId) -> impl FnOnce(sqlx::Error) -> Failure + '_ {
    |_| Failure::new(ApiError::NotReady, id)
}
fn invalid(message: &str, id: &RequestId) -> Failure {
    Failure::new(ApiError::Validation(message.into()), id)
}
fn uuid(value: &str, id: &RequestId) -> Result<Uuid, Failure> {
    // Do not accept alternate UUID spellings or an unbounded cursor.
    let parsed =
        Uuid::parse_str(value).map_err(|_| invalid("The account or request ID is invalid.", id))?;
    if value.len() != 36 || parsed.to_string() != value {
        return Err(invalid("The account or request ID is invalid.", id));
    }
    Ok(parsed)
}
fn friend(row: &PgRow) -> models::Friend {
    models::Friend {
        user_id: row.get::<Uuid, _>("id").to_string(),
        handle: row.get("handle"),
        display_name: row.get("display_name"),
        avatar_url: row.get("avatar_url"),
    }
}
fn active(row: &PgRow, now: OffsetDateTime) -> bool {
    row.get::<Option<OffsetDateTime>, _>("deleted_at").is_none()
        && row
            .get::<Option<OffsetDateTime>, _>("banned_until")
            .is_none_or(|until| until <= now)
}
async fn session(
    state: &AppState,
    headers: &HeaderMap,
    id: &RequestId,
) -> Result<AuthSession, Failure> {
    let actor = http::session(state, headers, id).await?;
    let pool = state
        .pool
        .as_ref()
        .ok_or_else(|| Failure::new(ApiError::NotReady, id))?;
    let row = sqlx::query("SELECT deleted_at,banned_until FROM users WHERE id=$1")
        .bind(actor.user_id)
        .fetch_optional(pool)
        .await
        .map_err(unavailable(id))?;
    if !row
        .as_ref()
        .is_some_and(|row| active(row, state.clock.now()))
    {
        return Err(Failure::new(ApiError::Unauthorized, id));
    }
    Ok(actor)
}
async fn begin(
    state: &AppState,
    id: &RequestId,
) -> Result<Transaction<'static, Postgres>, Failure> {
    state
        .pool
        .as_ref()
        .ok_or_else(|| Failure::new(ApiError::NotReady, id))?
        .begin()
        .await
        .map_err(unavailable(id))
}
async fn live_session(
    connection: &mut PgConnection,
    actor: &AuthSession,
    now: OffsetDateTime,
    id: &RequestId,
) -> Result<(), Failure> {
    let live: bool = sqlx::query_scalar("SELECT EXISTS(SELECT 1 FROM sessions WHERE id=$1 AND user_id=$2 AND token_hash=$3 AND expires_at>$4 AND idle_expires_at>$4)")
        .bind(actor.id).bind(actor.user_id).bind(&actor.token_hash).bind(now)
        .fetch_one(connection).await.map_err(unavailable(id))?;
    if !live {
        return Err(Failure::new(ApiError::Unauthorized, id));
    }
    Ok(())
}
async fn pair(
    connection: &mut PgConnection,
    state: &AppState,
    actor: &AuthSession,
    other: Uuid,
    id: &RequestId,
) -> Result<Vec<PgRow>, Failure> {
    // Every mutation uses the same order, including cancellation and removal.
    // Recheck the current row and session after a lock wait.
    let rows = sqlx::query("SELECT id,handle::text,display_name,avatar_url,public_profile,deleted_at,banned_until FROM users WHERE id=ANY($1) ORDER BY id FOR UPDATE")
        .bind(vec![actor.user_id, other]).fetch_all(&mut *connection).await.map_err(unavailable(id))?;
    let now = state.clock.now();
    if !rows
        .iter()
        .any(|row| row.get::<Uuid, _>("id") == actor.user_id && active(row, now))
    {
        return Err(Failure::new(ApiError::Unauthorized, id));
    }
    live_session(connection, actor, now, id).await?;
    Ok(rows)
}
async fn read_owner(
    connection: &mut PgConnection,
    state: &AppState,
    actor: &AuthSession,
    id: &RequestId,
) -> Result<(), Failure> {
    let row = sqlx::query("SELECT deleted_at,banned_until FROM users WHERE id=$1 FOR SHARE")
        .bind(actor.user_id)
        .fetch_optional(&mut *connection)
        .await
        .map_err(unavailable(id))?;
    let now = state.clock.now();
    if !row.as_ref().is_some_and(|row| active(row, now)) {
        return Err(Failure::new(ApiError::Unauthorized, id));
    }
    live_session(connection, actor, now, id).await
}

pub async fn list(
    State(state): State<AppState>,
    Extension(id): Extension<RequestId>,
    headers: HeaderMap,
    ApiQuery(query): ApiQuery<http::PageQuery>,
) -> Result<Json<models::Friends>, Failure> {
    let actor = session(&state, &headers, &id).await?;
    let cursor = query
        .cursor
        .as_deref()
        .map(|value| uuid(value, &id))
        .transpose()?;
    let mut tx = begin(&state, &id).await?;
    read_owner(&mut tx, &state, &actor, &id).await?;
    let mut rows = sqlx::query("SELECT u.id,u.handle::text,u.display_name,u.avatar_url FROM friends f JOIN users u ON u.id=f.friend_id WHERE f.user_id=$1 AND ($2::uuid IS NULL OR f.friend_id>$2) AND u.deleted_at IS NULL AND (u.banned_until IS NULL OR u.banned_until<=$3) ORDER BY f.friend_id LIMIT 51")
        .bind(actor.user_id).bind(cursor).bind(state.clock.now()).fetch_all(&mut *tx).await.map_err(unavailable(&id))?;
    let more = rows.len() > 50;
    rows.truncate(50);
    let next_cursor = more.then(|| {
        rows.last()
            .expect("full page")
            .get::<Uuid, _>("id")
            .to_string()
    });
    let items = rows.iter().map(friend).collect();
    tx.commit().await.map_err(unavailable(&id))?;
    Ok(Json(models::Friends { items, next_cursor }))
}

const REQUEST_SELECT: &str = "SELECT r.id,r.sender_id,r.recipient_id,r.created_at,s.handle::text AS sender_handle,s.display_name AS sender_name,s.avatar_url AS sender_avatar,t.handle::text AS recipient_handle,t.display_name AS recipient_name,t.avatar_url AS recipient_avatar FROM friend_requests r JOIN users s ON s.id=r.sender_id JOIN users t ON t.id=r.recipient_id";
fn request(row: &PgRow) -> models::FriendRequest {
    models::FriendRequest {
        id: row.get::<Uuid, _>("id").to_string(),
        from: models::Friend {
            user_id: row.get::<Uuid, _>("sender_id").to_string(),
            handle: row.get("sender_handle"),
            display_name: row.get("sender_name"),
            avatar_url: row.get("sender_avatar"),
        },
        to: models::Friend {
            user_id: row.get::<Uuid, _>("recipient_id").to_string(),
            handle: row.get("recipient_handle"),
            display_name: row.get("recipient_name"),
            avatar_url: row.get("recipient_avatar"),
        },
        created_at: http::time(row.get("created_at")),
    }
}
pub async fn requests(
    State(state): State<AppState>,
    Extension(id): Extension<RequestId>,
    headers: HeaderMap,
) -> Result<Json<models::FriendRequests>, Failure> {
    let actor = session(&state, &headers, &id).await?;
    let mut tx = begin(&state, &id).await?;
    read_owner(&mut tx, &state, &actor, &id).await?;
    let mut sets = Vec::new();
    for field in ["recipient_id", "sender_id"] {
        let mut sql = sqlx::QueryBuilder::new(REQUEST_SELECT);
        sql.push(" WHERE r.").push(field).push("=").push_bind(actor.user_id)
            .push(" AND s.deleted_at IS NULL AND t.deleted_at IS NULL AND (s.banned_until IS NULL OR s.banned_until<=").push_bind(state.clock.now())
            .push(") AND (t.banned_until IS NULL OR t.banned_until<=").push_bind(state.clock.now())
            .push(") ORDER BY r.created_at,r.id LIMIT 100");
        sets.push(
            sql.build()
                .fetch_all(&mut *tx)
                .await
                .map_err(unavailable(&id))?
                .iter()
                .map(request)
                .collect(),
        );
    }
    let outgoing = sets.pop().expect("outgoing rows");
    let incoming = sets.pop().expect("incoming rows");
    tx.commit().await.map_err(unavailable(&id))?;
    Ok(Json(models::FriendRequests { incoming, outgoing }))
}
pub async fn create(
    State(state): State<AppState>,
    Extension(id): Extension<RequestId>,
    headers: HeaderMap,
    ApiJson(body): ApiJson<models::FriendRequestCreate>,
) -> Result<(StatusCode, Json<models::FriendRequest>), Failure> {
    let actor = session(&state, &headers, &id).await?;
    state
        .auth
        .as_ref()
        .expect("authenticated")
        .rate_limit("friends.create", actor.user_id.as_bytes(), 30, 3600)
        .await
        .map_err(|error| Failure::auth(error, &id))?;
    let expected = body
        .expected_user_id
        .as_deref()
        .map(|value| uuid(value, &id))
        .transpose()?;
    let handle = &body.handle;
    if !(3..=24).contains(&handle.len())
        || !handle
            .bytes()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == b'-')
        || !handle.as_bytes()[0].is_ascii_alphanumeric()
        || !handle.as_bytes()[handle.len() - 1].is_ascii_alphanumeric()
    {
        return Err(invalid("The handle is invalid.", &id));
    }
    let mut tx = begin(&state, &id).await?;
    let other: Uuid = sqlx::query_scalar("SELECT id FROM users WHERE handle=$1")
        .bind(handle)
        .fetch_optional(&mut *tx)
        .await
        .map_err(unavailable(&id))?
        .ok_or_else(|| Failure::new(ApiError::NotFound, &id))?;
    if expected.is_some_and(|expected| expected != other) {
        return Err(Failure::new(ApiError::NotFound, &id));
    }
    if other == actor.user_id {
        return Err(invalid("You cannot send a request to yourself.", &id));
    }
    let rows = pair(&mut tx, &state, &actor, other, &id).await?;
    let target = rows
        .iter()
        .find(|row| row.get::<Uuid, _>("id") == other)
        .filter(|row| {
            active(row, state.clock.now())
                && row.get::<bool, _>("public_profile")
                && row.get::<String, _>("handle") == *handle
                && expected.is_none_or(|expected| expected == row.get::<Uuid, _>("id"))
        })
        .ok_or_else(|| Failure::new(ApiError::NotFound, &id))?;
    let exists: bool = sqlx::query_scalar("SELECT EXISTS(SELECT 1 FROM friends WHERE (user_id=$1 AND friend_id=$2) OR (user_id=$2 AND friend_id=$1))")
        .bind(actor.user_id).bind(other).fetch_one(&mut *tx).await.map_err(unavailable(&id))?;
    if exists {
        return Err(invalid("This account is already your friend.", &id));
    }
    // A banned/deleted peer is absent from the private list. Remove that
    // inactive pending intent before a hidden row can consume the queue cap.
    // Each selected direction belongs to a locked account and has at most 100
    // rows. No peer identity is returned, and later reinstatement cannot revive it.
    sqlx::query("WITH stale AS ((SELECT r.id FROM friend_requests r JOIN users peer ON peer.id=r.recipient_id WHERE r.sender_id=$1 AND (peer.deleted_at IS NOT NULL OR peer.banned_until>$3) ORDER BY r.id LIMIT 100) UNION (SELECT r.id FROM friend_requests r JOIN users peer ON peer.id=r.sender_id WHERE r.recipient_id=$2 AND (peer.deleted_at IS NOT NULL OR peer.banned_until>$3) ORDER BY r.id LIMIT 100)) DELETE FROM friend_requests r USING stale s WHERE r.id=s.id")
        .bind(actor.user_id).bind(other).bind(state.clock.now())
        .execute(&mut *tx).await.map_err(unavailable(&id))?;
    let saved: Option<(Uuid, OffsetDateTime)> = sqlx::query_as(
        "SELECT id,created_at FROM friend_requests WHERE sender_id=$1 AND recipient_id=$2",
    )
    .bind(actor.user_id)
    .bind(other)
    .fetch_optional(&mut *tx)
    .await
    .map_err(unavailable(&id))?;
    let (request_id, created_at) = if let Some(saved) = saved {
        saved
    } else {
        let full: bool = sqlx::query_scalar("SELECT (SELECT count(*) FROM friend_requests WHERE sender_id=$1)>=100 OR (SELECT count(*) FROM friend_requests WHERE recipient_id=$2)>=100")
            .bind(actor.user_id).bind(other).fetch_one(&mut *tx).await.map_err(unavailable(&id))?;
        if full {
            return Err(invalid(
                "The pending friend request limit was reached.",
                &id,
            ));
        }
        let request_id = Uuid::now_v7();
        let created_at = state.clock.now();
        sqlx::query(
            "INSERT INTO friend_requests(id,sender_id,recipient_id,created_at) VALUES($1,$2,$3,$4)",
        )
        .bind(request_id)
        .bind(actor.user_id)
        .bind(other)
        .bind(created_at)
        .execute(&mut *tx)
        .await
        .map_err(unavailable(&id))?;
        (request_id, created_at)
    };
    let response = models::FriendRequest {
        id: request_id.to_string(),
        from: friend(
            rows.iter()
                .find(|row| row.get::<Uuid, _>("id") == actor.user_id)
                .expect("locked actor"),
        ),
        to: friend(target),
        created_at: http::time(created_at),
    };
    tx.commit().await.map_err(unavailable(&id))?;
    Ok((StatusCode::CREATED, Json(response)))
}

async fn parties(
    connection: &mut PgConnection,
    request_id: Uuid,
    actor: Uuid,
    accept: bool,
    id: &RequestId,
) -> Result<(Uuid, Uuid), Failure> {
    let pair: Option<(Uuid, Uuid)> =
        sqlx::query_as("SELECT sender_id,recipient_id FROM friend_requests WHERE id=$1")
            .bind(request_id)
            .fetch_optional(connection)
            .await
            .map_err(unavailable(id))?;
    pair.filter(|(sender, recipient)| *recipient == actor || (!accept && *sender == actor))
        .ok_or_else(|| Failure::new(ApiError::NotFound, id))
}
pub async fn accept(
    State(state): State<AppState>,
    Extension(id): Extension<RequestId>,
    headers: HeaderMap,
    Path(value): Path<String>,
) -> Result<Json<models::Friend>, Failure> {
    let actor = session(&state, &headers, &id).await?;
    let request_id = uuid(&value, &id)?;
    let mut tx = begin(&state, &id).await?;
    let (sender, _) = parties(&mut tx, request_id, actor.user_id, true, &id).await?;
    let rows = pair(&mut tx, &state, &actor, sender, &id).await?;
    let target = rows
        .iter()
        .find(|row| row.get::<Uuid, _>("id") == sender)
        .filter(|row| active(row, state.clock.now()))
        .ok_or_else(|| Failure::new(ApiError::NotFound, &id))?;
    // Cancellation, another acceptance or account cleanup can win the row wait.
    parties(&mut tx, request_id, actor.user_id, true, &id).await?;
    cogore_db::notice_history::accept_friendship(&mut tx, actor.user_id, sender, state.clock.now())
        .await
        .map_err(unavailable(&id))?;
    sqlx::query("DELETE FROM friend_requests WHERE (sender_id=$1 AND recipient_id=$2) OR (sender_id=$2 AND recipient_id=$1)")
        .bind(actor.user_id).bind(sender).execute(&mut *tx).await.map_err(unavailable(&id))?;
    let response = friend(target);
    cogore_db::notice_history::finalize(&mut tx, state.clock.now())
        .await
        .map_err(unavailable(&id))?;
    tx.commit().await.map_err(unavailable(&id))?;
    Ok(Json(response))
}
pub async fn cancel(
    State(state): State<AppState>,
    Extension(id): Extension<RequestId>,
    headers: HeaderMap,
    Path(value): Path<String>,
) -> Result<StatusCode, Failure> {
    let actor = session(&state, &headers, &id).await?;
    let request_id = uuid(&value, &id)?;
    let mut tx = begin(&state, &id).await?;
    let (sender, recipient) = parties(&mut tx, request_id, actor.user_id, false, &id).await?;
    let other = if sender == actor.user_id {
        recipient
    } else {
        sender
    };
    pair(&mut tx, &state, &actor, other, &id).await?;
    parties(&mut tx, request_id, actor.user_id, false, &id).await?;
    sqlx::query("DELETE FROM friend_requests WHERE id=$1")
        .bind(request_id)
        .execute(&mut *tx)
        .await
        .map_err(unavailable(&id))?;
    tx.commit().await.map_err(unavailable(&id))?;
    Ok(StatusCode::NO_CONTENT)
}
pub async fn remove(
    State(state): State<AppState>,
    Extension(id): Extension<RequestId>,
    headers: HeaderMap,
    Path(value): Path<String>,
) -> Result<StatusCode, Failure> {
    let actor = session(&state, &headers, &id).await?;
    let other = uuid(&value, &id)?;
    if other == actor.user_id {
        return Err(invalid("An account cannot be its own friend.", &id));
    }
    let mut tx = begin(&state, &id).await?;
    pair(&mut tx, &state, &actor, other, &id).await?;
    cogore_db::notice_history::remove_friendship(&mut tx, actor.user_id, other)
        .await
        .map_err(unavailable(&id))?;
    tx.commit().await.map_err(unavailable(&id))?;
    Ok(StatusCode::NO_CONTENT)
}
