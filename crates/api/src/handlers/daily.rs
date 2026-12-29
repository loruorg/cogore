use crate::{
    AppState, RequestId,
    http::{self, Failure},
    models,
};
use axum::{
    Extension, Json,
    extract::{Path, State},
    http::{HeaderMap, HeaderValue, header},
    response::{IntoResponse, Response},
};
use cogore_common::error::ApiError;
use cogore_content::{LevelSpec, LevelText, Locale};
use serde::Deserialize;
use sqlx::{Row, postgres::PgRow};
use std::collections::BTreeMap;
use time::{Date, Duration, OffsetDateTime};
use uuid::Uuid;

pub(super) fn number(value: &str, id: &RequestId) -> Result<i32, Failure> {
    if value.is_empty()
        || value.len() > 10
        || value.starts_with('0')
        || !value.bytes().all(|byte| byte.is_ascii_digit())
    {
        return Err(Failure::new(
            ApiError::Validation("Daily number is invalid.".into()),
            id,
        ));
    }
    value
        .parse::<i32>()
        .ok()
        .filter(|value| *value > 0)
        .ok_or_else(|| Failure::new(ApiError::Validation("Daily number is invalid.".into()), id))
}

pub async fn today(
    State(state): State<AppState>,
    Extension(id): Extension<RequestId>,
) -> Result<Json<models::Daily>, Failure> {
    load(&state, None, &id).await.map(Json)
}
pub async fn archive(
    State(state): State<AppState>,
    Extension(id): Extension<RequestId>,
    Path(n): Path<String>,
) -> Result<Json<models::Daily>, Failure> {
    load(&state, Some(number(&n, &id)?), &id).await.map(Json)
}

/// A ready row can open on its UTC day even before the publish worker wakes.
/// Future rows stay private. All API responses have no-store by default.
pub(super) async fn load(
    state: &AppState,
    n: Option<i32>,
    id: &RequestId,
) -> Result<models::Daily, Failure> {
    load_row(state, n, id).await.map(|(day, _)| day)
}

/// Return the checked metadata and its exact database row as one snapshot.
pub(super) async fn load_row(
    state: &AppState,
    n: Option<i32>,
    id: &RequestId,
) -> Result<(models::Daily, PgRow), Failure> {
    let pool = state
        .pool
        .as_ref()
        .ok_or_else(|| Failure::new(ApiError::NotReady, id))?;
    let now = state.clock.now();
    let row = sqlx::query("SELECT n,date,level_spec,texts,gen_meta FROM daily_levels WHERE (status='published' OR (status='ready' AND date=$1)) AND date<=$1 AND (($2::int IS NULL AND date=$1) OR n=$2)")
        .bind(now.date()).bind(n).fetch_optional(pool).await.map_err(|_| Failure::new(ApiError::NotReady, id))?
        .ok_or_else(|| Failure::new(ApiError::NotFound, id))?;
    let day = from_row(&row, now, &glossaries(state).await, id)?;
    Ok((day, row))
}

type Glossaries = BTreeMap<Locale, BTreeMap<String, String>>;
async fn glossaries(state: &AppState) -> Glossaries {
    let Some(path) = state.config.glossary_path.as_deref() else {
        return BTreeMap::new();
    };
    let Ok(bytes) = tokio::fs::read(path).await else {
        return BTreeMap::new();
    };
    if bytes.len() > 1_000_000 {
        return BTreeMap::new();
    }
    serde_json::from_slice(&bytes).unwrap_or_default()
}

fn from_row(
    row: &PgRow,
    now: OffsetDateTime,
    glossaries: &Glossaries,
    id: &RequestId,
) -> Result<models::Daily, Failure> {
    let n = row.get::<i32, _>("n") as u32;
    let date: Date = row.get("date");
    let meta: serde_json::Value = row.get("gen_meta");
    let mut pack_urls: BTreeMap<String, String> = serde_json::from_value(
        meta.get("packUrls")
            .cloned()
            .ok_or_else(|| Failure::new(ApiError::NotReady, id))?,
    )
    .map_err(|_| Failure::new(ApiError::Internal, id))?;
    if !pack_urls.contains_key("core") {
        return Err(Failure::new(ApiError::NotReady, id));
    }
    let texts: serde_json::Value = row.get("texts");
    let level = serde_json::from_value::<LevelSpec>(row.get("level_spec")).ok();
    let english = texts
        .get("en")
        .and_then(|value| serde_json::from_value::<LevelText>(value.clone()).ok());
    for locale in Locale::ALL
        .into_iter()
        .filter(|locale| *locale != Locale::En)
    {
        let name = serde_json::to_value(locale).expect("Locale has a wire name");
        let name = name.as_str().expect("Locale is a string");
        let approved = (|| {
            if meta["reviewLocales"]
                .as_array()
                .is_some_and(|items| items.contains(&serde_json::json!(locale)))
            {
                return None;
            }
            let text = serde_json::from_value(texts.get(name)?.clone()).ok()?;
            let proof =
                serde_json::from_value(meta.get("translationProofs")?.get(name)?.clone()).ok()?;
            cogore_llm::content_translation::proof_matches(
                level.as_ref()?,
                english.as_ref()?,
                locale,
                glossaries.get(&locale)?,
                &text,
                &proof,
            )
            .ok()
        })()
        .unwrap_or(false);
        if !approved {
            pack_urls.remove(name);
            pack_urls.remove(&format!("preview-{name}"));
            pack_urls.remove(&format!("og-{name}"));
        }
    }
    Ok(models::Daily {
        n,
        date: date.to_string(),
        level_ref: format!("daily:{n}"),
        pack_urls,
        opens_at: http::time(date.midnight().assume_utc()),
        closes_at: http::time((date + Duration::days(1)).midnight().assume_utc()),
        server_time: http::time(now),
    })
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ArchiveQuery {
    cursor: Option<String>,
}

pub async fn list(
    State(state): State<AppState>,
    Extension(id): Extension<RequestId>,
    http::ApiQuery(query): http::ApiQuery<ArchiveQuery>,
) -> Result<Json<models::DailyArchive>, Failure> {
    let before = query
        .cursor
        .as_deref()
        .map(|value| number(value, &id))
        .transpose()?;
    let now = state.clock.now();
    let pool = state
        .pool
        .as_ref()
        .ok_or_else(|| Failure::new(ApiError::NotReady, &id))?;
    let rows = sqlx::query("SELECT n,date,level_spec,texts,gen_meta FROM daily_levels WHERE status='published' AND date<=$1 AND ($2::int IS NULL OR n<$2) ORDER BY n DESC LIMIT 32")
        .bind(now.date()).bind(before).fetch_all(pool).await.map_err(|_| Failure::new(ApiError::NotReady, &id))?;
    let glossaries = glossaries(&state).await;
    let items = rows
        .iter()
        .take(31)
        .map(|row| from_row(row, now, &glossaries, &id))
        .collect::<Result<Vec<_>, _>>()?;
    let next_cursor = if rows.len() > 31 {
        items.last().map(|item| item.n.to_string())
    } else {
        None
    };
    Ok(Json(models::DailyArchive { items, next_cursor }))
}

fn summary(row: &PgRow, id: &RequestId) -> Result<models::RunSummary, Failure> {
    let report: cogore_sim::TestReport = serde_json::from_value(row.get("report"))
        .map_err(|_| Failure::new(ApiError::Internal, id))?;
    Ok(models::RunSummary {
        id: row.get::<Uuid, _>("id").to_string(),
        level_ref: row.get("level_ref"),
        stars: report.stars,
        score: u32::from(report.composite_score),
        cost_usd_month: report.cost_usd_month,
        p99_ms: report.p99_ms,
        parts: report.parts,
        created_at: http::time(row.get("created_at")),
    })
}

pub async fn player_result(
    State(state): State<AppState>,
    Extension(id): Extension<RequestId>,
    headers: HeaderMap,
    Path(n): Path<String>,
) -> Result<Response, Failure> {
    let actor = http::session(&state, &headers, &id).await?;
    let n = number(&n, &id)?;
    load(&state, Some(n), &id).await?;
    let pool = state.pool.as_ref().expect("load checked the pool");
    let ranked = sqlx::query("SELECT r.id,r.level_ref,r.report,r.created_at FROM daily_results d JOIN runs r ON r.id=d.run_id WHERE d.n=$1 AND d.user_id=$2")
        .bind(n).bind(actor.user_id).fetch_optional(pool).await.map_err(|_| Failure::new(ApiError::NotReady, &id))?;
    let practice = sqlx::query("SELECT id,level_ref,report,created_at FROM runs WHERE user_id=$1 AND level_ref=$2 AND mode='practice' AND verified AND report->>'pass'='true' ORDER BY score DESC,created_at,id LIMIT 1")
        .bind(actor.user_id).bind(format!("daily:{n}")).fetch_optional(pool).await.map_err(|_| Failure::new(ApiError::NotReady, &id))?;
    let mut response = Json(models::DailyPlayerResult {
        daily_number: n as u32,
        ranked: ranked.as_ref().map(|row| summary(row, &id)).transpose()?,
        best_practice: practice.as_ref().map(|row| summary(row, &id)).transpose()?,
    })
    .into_response();
    response.headers_mut().insert(
        header::CACHE_CONTROL,
        HeaderValue::from_static("private, no-store"),
    );
    Ok(response)
}
