use crate::{
    AppState, RequestId,
    http::{self, Failure},
    models,
};
use axum::{
    Extension, Json,
    extract::{Path, State},
    http::HeaderMap,
};
use cogore_common::error::ApiError;
use serde::Deserialize;
use sqlx::Row;
use time::{Date, Duration};
use uuid::Uuid;

/// RET-09: the numbers of a ranked run (alias `r`). Daily rows use the stored report.
const RUN_NUMBERS: &str = "(r.report->>'costUsdMonth')::float8 AS cost_usd_month,(r.report->>'p99Ms')::float8 AS p99_ms,(r.report->>'parts')::int AS parts,r.duration_ms::bigint AS solve_ms";
/// Level rows use the report of the current content version.
const CURRENT_RUN_NUMBERS: &str = "(r.current_report->>'costUsdMonth')::float8 AS cost_usd_month,(r.current_report->>'p99Ms')::float8 AS p99_ms,(r.current_report->>'parts')::int AS parts,r.duration_ms::bigint AS solve_ms";
const NO_RUN_NUMBERS: &str = "NULL::float8 AS cost_usd_month,NULL::float8 AS p99_ms,NULL::int AS parts,NULL::bigint AS solve_ms";

#[derive(Deserialize)]
pub struct LeaderboardQuery {
    period: Option<String>,
    cursor: Option<String>,
    friends: Option<u8>,
    country: Option<String>,
}
pub async fn leaderboard(
    State(state): State<AppState>,
    Extension(id): Extension<RequestId>,
    headers: HeaderMap,
    Path(scope): Path<String>,
    http::ApiQuery(query): http::ApiQuery<LeaderboardQuery>,
) -> Result<Json<models::Leaderboard>, Failure> {
    let pool = state
        .pool
        .as_ref()
        .ok_or_else(|| Failure::new(ApiError::NotReady, &id))?;
    let caller = if http::cookie(&headers).is_some() {
        Some(http::session(&state, &headers, &id).await?.user_id)
    } else {
        None
    };
    let friends = match query.friends.unwrap_or(0) {
        0 => None,
        1 => Some(caller.ok_or_else(|| Failure::new(ApiError::Unauthorized, &id))?),
        _ => {
            return Err(Failure::new(
                ApiError::Validation("friends must be 0 or 1.".into()),
                &id,
            ));
        }
    };
    if query.country.as_ref().is_some_and(|country| {
        country.len() != 2 || !country.bytes().all(|byte| byte.is_ascii_uppercase())
    }) {
        return Err(Failure::new(
            ApiError::Validation("Country must have two uppercase letters.".into()),
            &id,
        ));
    }
    let period = query.period.unwrap_or_else(|| "all".into());
    let today = state.clock.now().date();
    let since = match period.as_str() {
        "all" => None,
        "day" => Some(today),
        "week" => {
            Some(today - Duration::days(i64::from(today.weekday().number_days_from_monday())))
        }
        "month" => Some(
            Date::from_calendar_date(today.year(), today.month(), 1).expect("valid month start"),
        ),
        _ => {
            return Err(Failure::new(
                ApiError::Validation("period must be all, day, week, or month.".into()),
                &id,
            ));
        }
    };
    let mut sql = sqlx::QueryBuilder::<sqlx::Postgres>::new("WITH entries AS (");
    let ascending;
    if let Some(n) = scope.strip_prefix("daily:") {
        let n = n.parse::<i32>().ok().filter(|n| *n > 0).ok_or_else(|| {
            Failure::new(ApiError::Validation("Daily scope is invalid.".into()), &id)
        })?;
        let published:bool=sqlx::query_scalar("SELECT EXISTS(SELECT 1 FROM daily_levels WHERE n=$1 AND (status='published' OR (status='ready' AND date=$2)) AND date<=$2)").bind(n).bind(today).fetch_one(pool).await.map_err(|_|Failure::new(ApiError::NotReady,&id))?;
        if !published {
            return Err(Failure::new(ApiError::NotFound, &id));
        }
        sql.push("SELECT d.user_id,d.score::float8 AS score,d.created_at AS submitted_at,(SELECT count(DISTINCT x.user_id) FROM daily_results x JOIN runs xr ON xr.id=x.run_id WHERE x.n=d.n AND xr.board_hash=r.board_hash) AS identical_designs,").push(RUN_NUMBERS).push(" FROM daily_results d JOIN runs r ON r.id=d.run_id WHERE d.n=").push_bind(n);
        ascending = false;
    } else if let Some(level_metric) = scope.strip_prefix("level:") {
        let (level, metric) = level_metric.rsplit_once(':').ok_or_else(|| {
            Failure::new(
                ApiError::Validation("Level scope needs a metric.".into()),
                &id,
            )
        })?;
        let field = match metric {
            "cost" => "costUsdMonth",
            "p99" => "p99Ms",
            "parts" => "parts",
            _ => {
                return Err(Failure::new(
                    ApiError::Validation("Metric must be cost, p99, or parts.".into()),
                    &id,
                ));
            }
        };
        let pack = state
            .content
            .as_ref()
            .ok_or_else(|| Failure::new(ApiError::NotConfigured, &id))?;
        let pack = state
            .path_content
            .get(level)
            .map(|path| &path.core)
            .unwrap_or(pack);
        let (built, _) = super::runs::resolve_level(&state, pack, level, &id).await?;
        sql.push("WITH current_results AS (SELECT r.*,c.report AS current_report FROM campaign_run_results(").push_bind(level).push(",").push_bind(built.spec.seed.to_string()).push(",").push_bind(&pack.sim_version).push(",").push_bind(&pack.content_version).push(") c JOIN runs r ON r.id=c.run_id) SELECT DISTINCT ON(r.user_id) r.user_id,(r.current_report->>").push_bind(field).push(")::float8 AS score,r.created_at AS submitted_at,(SELECT count(DISTINCT x.user_id) FROM current_results x WHERE x.board_hash=r.board_hash) AS identical_designs,").push(CURRENT_RUN_NUMBERS).push(" FROM current_results r WHERE r.user_id IS NOT NULL");
        if let Some(since) = since {
            sql.push(" AND r.created_at>=")
                .push_bind(since.midnight().assume_utc());
        }
        sql.push(" ORDER BY r.user_id,score,r.created_at,r.id");
        ascending = true;
    } else if scope == "duel" {
        sql.push("SELECT user_id,rating AS score,updated_at AS submitted_at,NULL::bigint AS identical_designs,").push(NO_RUN_NUMBERS).push(" FROM ratings WHERE games>0");
        ascending = false;
    } else if let Some(league) = scope.strip_prefix("league:") {
        let league = Uuid::parse_str(league).map_err(|_| {
            Failure::new(ApiError::Validation("League scope is invalid.".into()), &id)
        })?;
        let exists: bool = sqlx::query_scalar("SELECT EXISTS(SELECT 1 FROM leagues WHERE id=$1)")
            .bind(league)
            .fetch_one(pool)
            .await
            .map_err(|_| Failure::new(ApiError::NotReady, &id))?;
        if !exists {
            return Err(Failure::new(ApiError::NotFound, &id));
        }
        sql.push("SELECT m.user_id,m.xp::float8 AS score,l.starts_at AS submitted_at,NULL::bigint AS identical_designs,").push(NO_RUN_NUMBERS).push(" FROM league_members m JOIN leagues l ON l.id=m.league_id WHERE m.league_id=").push_bind(league);
        ascending = false;
    } else {
        return Err(Failure::new(
            ApiError::Validation("Leaderboard scope is invalid.".into()),
            &id,
        ));
    }
    sql.push("), filtered AS (SELECT e.*,u.handle::text,u.country,(e.submitted_at>=u.created_at+INTERVAL '24 hours') AS highlight_eligible FROM entries e JOIN users u ON u.id=e.user_id WHERE u.show_on_leaderboards AND u.deleted_at IS NULL AND (u.banned_until IS NULL OR u.banned_until<=").push_bind(state.clock.now()).push(")");
    if let Some(since) = since {
        sql.push(" AND e.submitted_at>=")
            .push_bind(since.midnight().assume_utc());
    }
    if let Some(user) = friends {
        sql.push(" AND (e.user_id=")
            .push_bind(user)
            .push(" OR EXISTS(SELECT 1 FROM friends f WHERE f.user_id=")
            .push_bind(user)
            .push(" AND f.friend_id=e.user_id))");
    }
    if let Some(country) = query.country {
        sql.push(" AND u.country=").push_bind(country);
    }
    // RET-08: equal scores share a rank. The position orders the pages only.
    let order = if ascending { "ASC" } else { "DESC" };
    sql.push("), ranked AS (SELECT row_number() OVER(ORDER BY score ")
        .push(order)
        .push(",submitted_at,user_id) AS row_position,rank() OVER(ORDER BY score ")
        .push(order)
        .push(") AS rank,* FROM filtered), page AS (SELECT * FROM ranked WHERE (row_position>");
    let offset = http::PageQuery {
        cursor: query.cursor,
    }
    .offset(&id)?;
    sql.push_bind(offset)
        .push(" AND row_position<=")
        .push_bind(offset + 51)
        .push(") OR user_id=")
        .push_bind(caller)
        // One row with the count also when the page is empty.
        .push(") SELECT c.total_count,p.* FROM (SELECT count(*) AS total_count FROM filtered) c LEFT JOIN page p ON true ORDER BY p.row_position");
    let rows = sql
        .build()
        .fetch_all(pool)
        .await
        .map_err(|_| Failure::new(ApiError::NotReady, &id))?;
    let total = rows
        .first()
        .map(|row| row.get::<i64, _>("total_count").max(0) as u64)
        .unwrap_or(0);
    let rows: Vec<_> = rows
        .into_iter()
        .filter(|row| row.get::<Option<i64>, _>("row_position").is_some())
        .collect();
    let more = rows
        .iter()
        .any(|row| row.get::<i64, _>("row_position") == offset + 51);
    let entry = |row: &sqlx::postgres::PgRow| models::LeaderboardEntry {
        rank: row.get::<i64, _>("rank") as u32,
        user_id: row.get::<Uuid, _>("user_id").to_string(),
        handle: row.get("handle"),
        country: row.get("country"),
        score: row.get("score"),
        submitted_at: http::time(row.get("submitted_at")),
        identical_designs: row
            .get::<Option<i64>, _>("identical_designs")
            .map(|n| n as u32),
        highlight_eligible: !scope.starts_with("daily:") || row.get("highlight_eligible"),
        cost_usd_month: row.get("cost_usd_month"),
        p99_ms: row.get("p99_ms"),
        parts: row
            .get::<Option<i32>, _>("parts")
            .map(|parts| parts.max(0) as u32),
        solve_ms: row
            .get::<Option<i64>, _>("solve_ms")
            .map(|time| time.max(0) as u64),
    };
    let items = rows
        .iter()
        .filter(|row| {
            let position: i64 = row.get("row_position");
            position > offset && position <= offset + 50
        })
        .map(entry)
        .collect();
    let me = rows
        .iter()
        .find(|row| Some(row.get::<Uuid, _>("user_id")) == caller)
        .map(entry);
    Ok(Json(models::Leaderboard {
        scope,
        period,
        items,
        next_cursor: more.then(|| (offset + 50).to_string()),
        me,
        total,
    }))
}
