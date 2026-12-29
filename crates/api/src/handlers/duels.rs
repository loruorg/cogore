//! Private duel queues and tickets. Postgres owns match state; Redis mirrors queue ratings.
use crate::{
    AppState, RequestId,
    http::{self, ApiJson, ApiQuery, Failure, PageQuery},
    models::*,
};
use axum::{
    Extension, Json,
    extract::{
        Path, State, WebSocketUpgrade,
        ws::{CloseFrame, Message},
    },
    http::{HeaderMap, StatusCode},
    response::{IntoResponse, Response},
};
use cogore_common::{error::ApiError, rating::Rating};
use serde_json::{Value, json};
use sqlx::Row;
use std::collections::BTreeMap;
use uuid::Uuid;

mod chaos;
mod matchmaking;
mod replay;
pub(crate) mod run;
mod socket;
pub use replay::{ghost, replay};
pub use socket::socket;

pub(crate) const BUILD_SECONDS: i64 = 240;
pub(crate) fn rating_window(wait_seconds: i64) -> u32 {
    if wait_seconds < 5 {
        100
    } else if wait_seconds < 10 {
        200
    } else {
        400
    }
}
fn db(_: sqlx::Error, id: &RequestId) -> Failure {
    Failure::new(ApiError::NotReady, id)
}
fn pool<'a>(state: &'a AppState, id: &RequestId) -> Result<&'a sqlx::PgPool, Failure> {
    state
        .pool
        .as_ref()
        .ok_or_else(|| Failure::new(ApiError::NotReady, id))
}
fn mode(value: &str) -> DuelMode {
    if value == "chaos" {
        DuelMode::Chaos
    } else {
        DuelMode::Live
    }
}
fn mode_name(value: DuelMode) -> &'static str {
    if matches!(value, DuelMode::Chaos) {
        "chaos"
    } else {
        "live"
    }
}
fn status(value: &str) -> DuelStatus {
    match value {
        "building" => DuelStatus::Building,
        "judging" => DuelStatus::Judging,
        "finished" => DuelStatus::Finished,
        "cancelled" => DuelStatus::Cancelled,
        _ => DuelStatus::Queued,
    }
}
fn pack<'a>(state: &'a AppState, id: &RequestId) -> Result<&'a cogore_content::CorePack, Failure> {
    state
        .content
        .as_deref()
        .filter(|pack| !pack.duel_pool.is_empty())
        .ok_or_else(|| Failure::new(ApiError::NotConfigured, id))
}

pub async fn queue(
    State(state): State<AppState>,
    Extension(id): Extension<RequestId>,
    headers: HeaderMap,
    ApiJson(body): ApiJson<DuelQueueRequest>,
) -> Result<(StatusCode, Json<DuelTicket>), Failure> {
    let actor = http::session(&state, &headers, &id).await?;
    pack(&state, &id)?;
    if matchmaking::allowed(&state, body.mode, &id)?.is_empty() {
        return Err(Failure::new(ApiError::NotConfigured, &id));
    }
    if state.sync.is_none() {
        return Err(Failure::new(ApiError::NotConfigured, &id));
    }
    state
        .auth
        .as_ref()
        .unwrap()
        .rate_limit("duel.queue", actor.user_id.as_bytes(), 30, 60)
        .await
        .map_err(|error| Failure::auth(error, &id))?;
    let now = state.clock.now();
    let mut tx = pool(&state, &id)?.begin().await.map_err(|e| db(e, &id))?;
    let user = sqlx::query("SELECT prefs FROM users WHERE id=$1 FOR UPDATE")
        .bind(actor.user_id)
        .fetch_one(&mut *tx)
        .await
        .map_err(|e| db(e, &id))?;
    let current=sqlx::query("SELECT q.*,d.status AS duel_status FROM duel_queue q LEFT JOIN duels d ON d.id=q.duel_id WHERE user_id=$1").bind(actor.user_id).fetch_optional(&mut *tx).await.map_err(|e|db(e,&id))?;
    if user.get::<Value, _>("prefs")["duelMatchmaking"] == false {
        return Err(Failure::new(ApiError::Forbidden, &id));
    }
    let active =
        current
            .as_ref()
            .is_some_and(|row| match row.get::<Option<&str>, _>("duel_status") {
                None => {
                    now - row.get::<time::OffsetDateTime, _>("last_seen_at")
                        < time::Duration::seconds(90)
                }
                Some(status) => matches!(status, "building" | "judging"),
            });
    let queue_id = if active {
        let row = current.as_ref().unwrap();
        if row.get::<&str, _>("mode") != mode_name(body.mode) {
            return Err(Failure::new(
                ApiError::Validation("Leave the current queue before changing mode.".into()),
                &id,
            ));
        }
        sqlx::query("UPDATE duel_queue SET session_id=$2,last_seen_at=$3 WHERE user_id=$1")
            .bind(actor.user_id)
            .bind(actor.id)
            .bind(now)
            .execute(&mut *tx)
            .await
            .map_err(|e| db(e, &id))?;
        row.get::<Uuid, _>("id")
    } else {
        if user.get::<Value, _>("prefs")["duelMatchmaking"] == false {
            return Err(Failure::new(ApiError::Forbidden, &id));
        }
        sqlx::query("DELETE FROM duel_queue WHERE user_id=$1")
            .bind(actor.user_id)
            .execute(&mut *tx)
            .await
            .map_err(|e| db(e, &id))?;
        sqlx::query(
            "INSERT INTO ratings(user_id,updated_at) VALUES($1,$2) ON CONFLICT(user_id) DO NOTHING",
        )
        .bind(actor.user_id)
        .bind(now)
        .execute(&mut *tx)
        .await
        .map_err(|e| db(e, &id))?;
        let rating: f64 = sqlx::query_scalar("SELECT rating FROM ratings WHERE user_id=$1")
            .bind(actor.user_id)
            .fetch_one(&mut *tx)
            .await
            .map_err(|e| db(e, &id))?;
        let queue_id = Uuid::now_v7();
        sqlx::query("INSERT INTO duel_queue(user_id,id,session_id,mode,rating,queued_at,last_seen_at) VALUES($1,$2,$3,$4,$5,$6,$6)").bind(actor.user_id).bind(queue_id).bind(actor.id).bind(mode_name(body.mode)).bind(rating).bind(now).execute(&mut *tx).await.map_err(|e|db(e,&id))?;
        queue_id
    };
    let ticket = cogore_auth::crypto::token().map_err(|e| Failure::auth(e, &id))?;
    let expires = now + time::Duration::minutes(15);
    sqlx::query("INSERT INTO duel_tickets(token_hash,queue_id,user_id,session_id,expires_at) VALUES($1,$2,$3,$4,$5)").bind(cogore_auth::crypto::digest(ticket.as_bytes())).bind(queue_id).bind(actor.user_id).bind(actor.id).bind(expires).execute(&mut *tx).await.map_err(|e|db(e,&id))?;
    tx.commit().await.map_err(|e| db(e, &id))?;
    mirror_queue(&state).await;
    Ok((
        StatusCode::ACCEPTED,
        Json(DuelTicket {
            ticket,
            expires_at: http::time(expires),
            url: format!(
                "{}/v1/duel",
                state
                    .config
                    .public_api_url
                    .replacen("https://", "wss://", 1)
                    .replacen("http://", "ws://", 1)
                    .trim_end_matches('/')
            ),
        }),
    ))
}
pub async fn leave(
    State(state): State<AppState>,
    Extension(id): Extension<RequestId>,
    headers: HeaderMap,
) -> Result<StatusCode, Failure> {
    let actor = http::session(&state, &headers, &id).await?;
    let mut tx = pool(&state, &id)?.begin().await.map_err(|e| db(e, &id))?;
    let row=sqlx::query("SELECT q.id,d.status FROM duel_queue q LEFT JOIN duels d ON d.id=q.duel_id WHERE q.user_id=$1 FOR UPDATE OF q").bind(actor.user_id).fetch_optional(&mut *tx).await.map_err(|e|db(e,&id))?;
    if row.as_ref().is_some_and(|row| {
        row.get::<Option<&str>, _>("status")
            .is_some_and(|status| matches!(status, "building" | "judging"))
    }) {
        return Err(Failure::new(
            ApiError::Validation("The duel has already started.".into()),
            &id,
        ));
    }
    sqlx::query("DELETE FROM duel_queue WHERE user_id=$1")
        .bind(actor.user_id)
        .execute(&mut *tx)
        .await
        .map_err(|e| db(e, &id))?;
    tx.commit().await.map_err(|e| db(e, &id))?;
    mirror_queue(&state).await;
    Ok(StatusCode::NO_CONTENT)
}
pub(crate) async fn load(
    state: &AppState,
    duel: Uuid,
    user: Uuid,
    id: &RequestId,
) -> Result<Duel, Failure> {
    let row=sqlx::query("SELECT d.*,p.board_id FROM duels d JOIN duel_players p ON p.duel_id=d.id AND p.user_id=$2 AND NOT p.is_ghost WHERE d.id=$1").bind(duel).bind(user).fetch_optional(pool(state,id)?).await.map_err(|e|db(e,id))?.ok_or_else(||Failure::new(ApiError::NotFound,id))?;
    let players=sqlx::query("SELECT p.*,u.handle FROM duel_players p JOIN users u ON u.id=p.user_id WHERE p.duel_id=$1 ORDER BY p.user_id").bind(duel).fetch_all(pool(state,id)?).await.map_err(|e|db(e,id))?.into_iter().map(|p|DuelPlayer{user_id:p.get::<Uuid,_>("user_id").to_string(),handle:if p.get("is_ghost"){"Ghost".into()}else{p.get("handle")},score:p.get::<Option<i32>,_>("score").map(|value|value.max(0) as u32),rating_before:p.get("rating_before"),rating_after:p.get("rating_after")}).collect();
    Ok(Duel {
        id: duel.to_string(),
        level_ref: row.get("level_ref"),
        mode: mode(row.get("mode")),
        phase: match row.get::<&str, _>("status") {
            "finished" | "cancelled" => DuelPhase::Finished,
            "judging"
                if row
                    .get::<Option<time::OffsetDateTime>, _>("chaos_ends_at")
                    .is_some_and(|end| state.clock.now() < end) =>
            {
                DuelPhase::Chaos
            }
            "judging" => DuelPhase::Judging,
            _ => {
                if row
                    .get::<Option<time::OffsetDateTime>, _>("ends_at")
                    .is_some_and(|end| state.clock.now() >= end)
                {
                    DuelPhase::Judging
                } else {
                    DuelPhase::Building
                }
            }
        },
        rating_status: match row.get::<&str, _>("rating_status") {
            "review" => DuelRatingStatus::Review,
            "rated" => DuelRatingStatus::Rated,
            "unranked" => DuelRatingStatus::Unranked,
            _ => DuelRatingStatus::Pending,
        },
        my_board_id: row.get("board_id"),
        status: status(row.get("status")),
        started_at: row
            .get::<Option<time::OffsetDateTime>, _>("started_at")
            .map(http::time),
        ends_at: row
            .get::<Option<time::OffsetDateTime>, _>("ends_at")
            .map(http::time),
        winner_id: row
            .get::<Option<Uuid>, _>("winner_id")
            .map(|id| id.to_string()),
        is_ghost: row.get("is_ghost"),
        players,
        practice_seed: row.get("practice_seed"),
    })
}
pub async fn get(
    State(state): State<AppState>,
    Extension(id): Extension<RequestId>,
    headers: HeaderMap,
    Path(duel): Path<String>,
) -> Result<Json<Duel>, Failure> {
    let actor = http::session(&state, &headers, &id).await?;
    let duel = Uuid::parse_str(&duel).map_err(|_| Failure::new(ApiError::NotFound, &id))?;
    Ok(Json(load(&state, duel, actor.user_id, &id).await?))
}
pub async fn history(
    State(state): State<AppState>,
    Extension(id): Extension<RequestId>,
    headers: HeaderMap,
    ApiQuery(query): ApiQuery<PageQuery>,
) -> Result<Json<DuelHistory>, Failure> {
    let actor = http::session(&state, &headers, &id).await?;
    let cursor = query
        .cursor
        .map(|value| Uuid::parse_str(&value))
        .transpose()
        .map_err(|_| {
            Failure::new(
                ApiError::Validation("The duel cursor is invalid.".into()),
                &id,
            )
        })?;
    let rows:Vec<Uuid>=sqlx::query_scalar("SELECT d.id FROM duels d JOIN duel_players p ON p.duel_id=d.id WHERE p.user_id=$1 AND NOT p.is_ghost AND ($2::uuid IS NULL OR d.id<$2) ORDER BY d.id DESC LIMIT 51").bind(actor.user_id).bind(cursor).fetch_all(pool(&state,&id)?).await.map_err(|e|db(e,&id))?;
    let next_cursor = if rows.len() > 50 {
        Some(rows[49].to_string())
    } else {
        None
    };
    let mut items = vec![];
    for duel in rows.into_iter().take(50) {
        items.push(load(&state, duel, actor.user_id, &id).await?)
    }
    Ok(Json(DuelHistory { items, next_cursor }))
}
async fn mirror_queue(state: &AppState) {
    let (Some(pool), Some(redis)) = (&state.pool, &state.redis) else {
        return;
    };
    let Ok(rows) = sqlx::query("SELECT user_id,mode,rating FROM duel_queue WHERE duel_id IS NULL")
        .fetch_all(pool)
        .await
    else {
        return;
    };
    let mut pipe = redis::pipe();
    pipe.atomic();
    for mode in ["live", "chaos"] {
        pipe.del(format!("{}:duel:q:{mode}", state.config.redis_namespace))
            .ignore();
    }
    for row in rows {
        pipe.cmd("ZADD")
            .arg(format!(
                "{}:duel:q:{}",
                state.config.redis_namespace,
                row.get::<&str, _>("mode")
            ))
            .arg(row.get::<f64, _>("rating"))
            .arg(row.get::<Uuid, _>("user_id").to_string())
            .ignore();
    }
    let _: Result<(), _> = pipe.query_async(&mut redis.clone()).await;
}

#[cfg(test)]
mod tests {
    #[test]
    fn rating_windows_change_at_exact_boundaries() {
        for (wait, window) in [(0, 100), (4, 100), (5, 200), (9, 200), (10, 400), (25, 400)] {
            assert_eq!(super::rating_window(wait), window)
        }
    }
}
