//! RET-17 and RET-18: weekly goal (off, 3 or 5 active days) and rivals (up to
//! 3 friends; results only on levels that both players passed).
use axum::{
    Extension, Json,
    extract::{Path, State},
    http::HeaderMap,
};
use cogore_common::error::ApiError;
use sqlx::{Row, postgres::PgRow};
use time::Duration;
use uuid::Uuid;

use crate::{
    AppState, RequestId,
    http::{self, ApiJson, Failure},
    models,
};

const MAX_RIVALS: usize = 3;

fn unavailable(id: &RequestId) -> impl FnOnce(sqlx::Error) -> Failure + '_ {
    |_| Failure::new(ApiError::NotReady, id)
}
fn invalid(message: &str, id: &RequestId) -> Failure {
    Failure::new(ApiError::Validation(message.into()), id)
}
fn pool<'a>(state: &'a AppState, id: &RequestId) -> Result<&'a sqlx::PgPool, Failure> {
    state
        .pool
        .as_ref()
        .ok_or_else(|| Failure::new(ApiError::NotReady, id))
}

async fn weekly_goal(
    state: &AppState,
    user: Uuid,
    connection: &mut sqlx::PgConnection,
    id: &RequestId,
) -> Result<models::WeeklyGoal, Failure> {
    let today = state.clock.now().date();
    // The week starts on Monday 00:00 UTC. A new week starts with no penalty.
    let start = today - Duration::days(i64::from(today.weekday().number_days_from_monday()));
    let days: Option<i16> = sqlx::query_scalar("SELECT days FROM weekly_goals WHERE user_id=$1")
        .bind(user)
        .fetch_optional(&mut *connection)
        .await
        .map_err(unavailable(id))?;
    // Any verified pass makes a day active.
    let active: Vec<time::Date> = sqlx::query_scalar("SELECT DISTINCT (created_at AT TIME ZONE 'UTC')::date AS day FROM runs WHERE user_id=$1 AND verified AND report->>'pass'='true' AND created_at>=$2 AND created_at<$3 ORDER BY day")
        .bind(user).bind(start.midnight().assume_utc()).bind((start + Duration::days(7)).midnight().assume_utc())
        .fetch_all(&mut *connection).await.map_err(unavailable(id))?;
    let goal = days.map(|days| days as u8);
    Ok(models::WeeklyGoal {
        days: goal,
        week_start: start.to_string(),
        active_days: active.len() as u32,
        active: active.iter().map(ToString::to_string).collect(),
        met: goal.is_some_and(|goal| active.len() >= usize::from(goal)),
    })
}

pub async fn goal_get(
    State(state): State<AppState>,
    Extension(id): Extension<RequestId>,
    headers: HeaderMap,
) -> Result<Json<models::WeeklyGoal>, Failure> {
    let actor = http::session(&state, &headers, &id).await?;
    let mut connection = pool(&state, &id)?
        .acquire()
        .await
        .map_err(unavailable(&id))?;
    Ok(Json(
        weekly_goal(&state, actor.user_id, &mut connection, &id).await?,
    ))
}

pub async fn goal_set(
    State(state): State<AppState>,
    Extension(id): Extension<RequestId>,
    headers: HeaderMap,
    ApiJson(body): ApiJson<models::WeeklyGoalSet>,
) -> Result<Json<models::WeeklyGoal>, Failure> {
    let actor = http::session(&state, &headers, &id).await?;
    let mut tx = pool(&state, &id)?.begin().await.map_err(unavailable(&id))?;
    match body.days {
        None => {
            sqlx::query("DELETE FROM weekly_goals WHERE user_id=$1")
                .bind(actor.user_id)
                .execute(&mut *tx)
                .await
                .map_err(unavailable(&id))?;
        }
        Some(days @ (3 | 5)) => {
            sqlx::query("INSERT INTO weekly_goals(user_id,days,updated_at) VALUES($1,$2,$3) ON CONFLICT(user_id) DO UPDATE SET days=EXCLUDED.days,updated_at=EXCLUDED.updated_at")
                .bind(actor.user_id).bind(i16::from(days)).bind(state.clock.now())
                .execute(&mut *tx).await.map_err(unavailable(&id))?;
        }
        Some(_) => return Err(invalid("The weekly goal must be off, 3 or 5 days.", &id)),
    }
    let goal = weekly_goal(&state, actor.user_id, &mut tx, &id).await?;
    tx.commit().await.map_err(unavailable(&id))?;
    Ok(Json(goal))
}

/// Current rivals: chosen rows that are still accepted friends and active accounts.
const RIVALS: &str = "SELECT u.id,u.handle::text FROM rivals r JOIN friends f ON f.user_id=r.user_id AND f.friend_id=r.rival_id JOIN users u ON u.id=r.rival_id WHERE r.user_id=$1 AND u.deleted_at IS NULL AND (u.banned_until IS NULL OR u.banned_until<=$2) ORDER BY r.created_at,r.rival_id";

fn rival(row: &PgRow) -> models::Rival {
    models::Rival {
        user_id: row.get::<Uuid, _>("id").to_string(),
        handle: row.get("handle"),
    }
}

pub async fn rivals_get(
    State(state): State<AppState>,
    Extension(id): Extension<RequestId>,
    headers: HeaderMap,
) -> Result<Json<models::Rivals>, Failure> {
    let actor = http::session(&state, &headers, &id).await?;
    let rows = sqlx::query(RIVALS)
        .bind(actor.user_id)
        .bind(state.clock.now())
        .fetch_all(pool(&state, &id)?)
        .await
        .map_err(unavailable(&id))?;
    Ok(Json(models::Rivals {
        items: rows.iter().map(rival).collect(),
    }))
}

pub async fn rivals_set(
    State(state): State<AppState>,
    Extension(id): Extension<RequestId>,
    headers: HeaderMap,
    ApiJson(body): ApiJson<models::RivalsSet>,
) -> Result<Json<models::Rivals>, Failure> {
    let actor = http::session(&state, &headers, &id).await?;
    if body.user_ids.len() > MAX_RIVALS {
        return Err(invalid("Choose up to 3 rivals.", &id));
    }
    let mut chosen = Vec::with_capacity(body.user_ids.len());
    for value in &body.user_ids {
        let user = Uuid::parse_str(value)
            .ok()
            .filter(|user| user.to_string() == *value)
            .ok_or_else(|| invalid("A rival ID is invalid.", &id))?;
        if chosen.contains(&user) || user == actor.user_id {
            return Err(invalid("Each rival must be a different friend.", &id));
        }
        chosen.push(user);
    }
    let now = state.clock.now();
    let mut tx = pool(&state, &id)?.begin().await.map_err(unavailable(&id))?;
    // One writer per account keeps the 3-rival limit exact.
    sqlx::query("SELECT id FROM users WHERE id=$1 FOR NO KEY UPDATE")
        .bind(actor.user_id)
        .execute(&mut *tx)
        .await
        .map_err(unavailable(&id))?;
    let friends: i64 = sqlx::query_scalar("SELECT count(*) FROM friends f JOIN users u ON u.id=f.friend_id WHERE f.user_id=$1 AND f.friend_id=ANY($2) AND u.deleted_at IS NULL AND (u.banned_until IS NULL OR u.banned_until<=$3)")
        .bind(actor.user_id).bind(&chosen).bind(now).fetch_one(&mut *tx).await.map_err(unavailable(&id))?;
    if friends != chosen.len() as i64 {
        return Err(invalid("Rivals must be your friends.", &id));
    }
    sqlx::query("DELETE FROM rivals WHERE user_id=$1 AND NOT (rival_id=ANY($2))")
        .bind(actor.user_id)
        .bind(&chosen)
        .execute(&mut *tx)
        .await
        .map_err(unavailable(&id))?;
    for (index, user) in chosen.iter().enumerate() {
        // Keep the order of the request for new rows; old rows keep their place.
        sqlx::query("INSERT INTO rivals(user_id,rival_id,created_at) VALUES($1,$2,$3) ON CONFLICT DO NOTHING")
            .bind(actor.user_id).bind(user).bind(now + Duration::microseconds(index as i64))
            .execute(&mut *tx).await.map_err(unavailable(&id))?;
    }
    let rows = sqlx::query(RIVALS)
        .bind(actor.user_id)
        .bind(now)
        .fetch_all(&mut *tx)
        .await
        .map_err(unavailable(&id))?;
    tx.commit().await.map_err(unavailable(&id))?;
    Ok(Json(models::Rivals {
        items: rows.iter().map(rival).collect(),
    }))
}

fn result(row: &PgRow) -> models::RivalResult {
    models::RivalResult {
        user_id: row.get::<Uuid, _>("user_id").to_string(),
        handle: row.get("handle"),
        cost_usd_month: row.get("cost"),
        p99_ms: row.get("p99"),
        parts: row.get::<i32, _>("parts").max(0) as u32,
        run_id: row.get::<Uuid, _>("best_run_id").to_string(),
    }
}

/// "@ana: 38 USD/mo. You: 41." Rival rows show only when both players passed the level.
pub async fn level(
    State(state): State<AppState>,
    Extension(id): Extension<RequestId>,
    headers: HeaderMap,
    Path(level): Path<String>,
) -> Result<Json<models::LevelRivals>, Failure> {
    let actor = http::session(&state, &headers, &id).await?;
    if level.is_empty() || level.len() > 128 {
        return Err(Failure::new(ApiError::NotFound, &id));
    }
    let now = state.clock.now();
    let mut connection = pool(&state, &id)?
        .acquire()
        .await
        .map_err(unavailable(&id))?;
    let me = sqlx::query("SELECT b.user_id,u.handle::text,b.cost,b.p99,b.parts,b.best_run_id FROM verified_level_bests b JOIN users u ON u.id=b.user_id WHERE b.user_id=$1 AND b.level_ref=$2")
        .bind(actor.user_id).bind(&level).fetch_optional(&mut *connection).await.map_err(unavailable(&id))?
        .as_ref().map(result);
    let items = if me.is_some() {
        sqlx::query("SELECT b.user_id,u.handle::text,b.cost,b.p99,b.parts,b.best_run_id FROM rivals r JOIN friends f ON f.user_id=r.user_id AND f.friend_id=r.rival_id JOIN users u ON u.id=r.rival_id JOIN verified_level_bests b ON b.user_id=r.rival_id AND b.level_ref=$2 WHERE r.user_id=$1 AND u.deleted_at IS NULL AND (u.banned_until IS NULL OR u.banned_until<=$3) ORDER BY b.cost,b.p99,b.parts,u.id")
            .bind(actor.user_id).bind(&level).bind(now).fetch_all(&mut *connection).await.map_err(unavailable(&id))?
            .iter().map(result).collect()
    } else {
        Vec::new()
    };
    Ok(Json(models::LevelRivals {
        level_ref: level,
        me,
        items,
    }))
}
