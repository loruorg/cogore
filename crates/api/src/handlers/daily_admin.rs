use crate::{
    AppState, RequestId,
    http::{ApiJson, Failure},
    models::*,
};
use axum::{
    Extension, Json,
    extract::{Path, State},
    http::{HeaderMap, StatusCode},
};
use cogore_common::error::ApiError;
use cogore_worker::daily::{self, Candidate, Source};
use serde_json::{Value, json};
use sqlx::Row;
use time::Date;
use uuid::Uuid;

fn date(value: &str, state: &AppState, id: &RequestId) -> Result<Date, Failure> {
    let format = time::macros::format_description!("[year]-[month]-[day]");
    let date = Date::parse(value, format)
        .map_err(|_| Failure::new(ApiError::Validation("Use a YYYY-MM-DD date.".into()), id))?;
    let today = state.clock.now().date();
    if date <= today || date > today + time::Duration::days(7) {
        return Err(Failure::new(
            ApiError::Validation("Choose one of the next seven days.".into()),
            id,
        ));
    }
    Ok(date)
}
fn row(row: &sqlx::postgres::PgRow) -> Result<DailyAdmin, ApiError> {
    let level: Value = row.get("level_spec");
    let status: DailyStatus = serde_json::from_value(json!(row.get::<String, _>("status")))
        .map_err(|_| ApiError::Internal)?;
    let level_spec = if level.as_object().is_some_and(|object| object.is_empty())
        && matches!(status, DailyStatus::Draft | DailyStatus::Failed)
    {
        None
    } else {
        Some(serde_json::from_value(level).map_err(|_| ApiError::Internal)?)
    };
    Ok(DailyAdmin {
        date: row.get::<Date, _>("date").to_string(),
        status,
        level_spec,
        texts: serde_json::from_value(row.get("texts")).map_err(|_| ApiError::Internal)?,
        source: serde_json::from_value(json!(row.get::<String, _>("source")))
            .map_err(|_| ApiError::Internal)?,
        generation: serde_json::from_value(row.get("gen_meta")).map_err(|_| ApiError::Internal)?,
    })
}
async fn lock<'a>(
    state: &'a AppState,
    date: Date,
    id: &RequestId,
) -> Result<sqlx::Transaction<'a, sqlx::Postgres>, Failure> {
    let mut tx = state
        .pool
        .as_ref()
        .expect("pool exists")
        .begin()
        .await
        .map_err(|_| Failure::new(ApiError::NotReady, id))?;
    sqlx::query("SELECT pg_advisory_xact_lock(81734,$1)")
        .bind(date.to_julian_day())
        .execute(&mut *tx)
        .await
        .map_err(|_| Failure::new(ApiError::NotReady, id))?;
    // The date can pass while validation or the advisory lock waits.
    if date <= state.clock.now().date() {
        return Err(Failure::new(
            ApiError::Validation("An open daily cannot change.".into()),
            id,
        ));
    }
    let published: bool = sqlx::query_scalar(
        "SELECT EXISTS(SELECT 1 FROM daily_levels WHERE date=$1 AND status='published')",
    )
    .bind(date)
    .fetch_one(&mut *tx)
    .await
    .map_err(|_| Failure::new(ApiError::NotReady, id))?;
    if published {
        return Err(Failure::new(
            ApiError::Validation("A published daily cannot change.".into()),
            id,
        ));
    }
    Ok(tx)
}
async fn cancel_jobs(
    tx: &mut sqlx::Transaction<'_, sqlx::Postgres>,
    date: Date,
    id: &RequestId,
) -> Result<(), Failure> {
    sqlx::query("UPDATE jobs SET status=CASE WHEN kind='daily.fallback' THEN 'pending' ELSE 'failed' END,lease_id=NULL,locked_until=NULL,last_error='Replaced by admin' WHERE payload->'date'=$1 AND status IN ('pending','running') AND (kind IN ('daily.generate','daily.translate') OR (kind='daily.fallback' AND status='running'))").bind(json!(date)).execute(&mut **tx).await.map_err(|_|Failure::new(ApiError::NotReady,id))?;
    Ok(())
}
pub async fn queue(
    State(state): State<AppState>,
    Extension(id): Extension<RequestId>,
    headers: HeaderMap,
) -> Result<Json<DailyQueue>, Failure> {
    super::admin_guard::admin(&state, &headers, &id).await?;
    let today = state.clock.now().date();
    let rows = sqlx::query("SELECT * FROM daily_levels WHERE date>$1 AND date<=$2 ORDER BY date")
        .bind(today)
        .bind(today + time::Duration::days(7))
        .fetch_all(state.pool.as_ref().expect("pool exists"))
        .await
        .map_err(|_| Failure::new(ApiError::NotReady, &id))?;
    let items = rows
        .iter()
        .map(row)
        .collect::<Result<_, _>>()
        .map_err(|error| Failure::new(error, &id))?;
    Ok(Json(DailyQueue { items }))
}
pub async fn regenerate(
    State(state): State<AppState>,
    Extension(id): Extension<RequestId>,
    headers: HeaderMap,
    Path(target): Path<String>,
) -> Result<(StatusCode, Json<Accepted>), Failure> {
    let actor = super::admin_guard::admin(&state, &headers, &id).await?;
    let target = date(&target, &state, &id)?;
    let mut tx = lock(&state, target, &id).await?;
    cancel_jobs(&mut tx, target, &id).await?;
    let revision = Uuid::now_v7();
    sqlx::query("INSERT INTO daily_levels(n,date,status,level_spec,texts,gen_meta,source) VALUES($1,$2,'draft','{}','{}',$3,'llm') ON CONFLICT(date) DO UPDATE SET status='draft',level_spec='{}',texts='{}',gen_meta=EXCLUDED.gen_meta,source='llm'").bind(number(target)).bind(target).bind(json!({"revision":revision})).execute(&mut *tx).await.map_err(|_|Failure::new(ApiError::NotReady,&id))?;
    sqlx::query(
        "INSERT INTO jobs(id,kind,payload,run_at,dedupe_key) VALUES($1,'daily.generate',$2,$3,$4)",
    )
    .bind(Uuid::now_v7())
    .bind(json!({"date":target}))
    .bind(state.clock.now())
    .bind(format!("daily.generate:{target}:{revision}"))
    .execute(&mut *tx)
    .await
    .map_err(|_| Failure::new(ApiError::NotReady, &id))?;
    super::moderation::audit(
        &mut tx,
        actor.user_id,
        "daily.regenerate",
        json!({"date":target.to_string(),"revision":revision}),
        state.clock.now(),
        &id,
    )
    .await?;
    tx.commit()
        .await
        .map_err(|_| Failure::new(ApiError::NotReady, &id))?;
    Ok((StatusCode::ACCEPTED, Json(Accepted { accepted: true })))
}
pub async fn approve(
    State(state): State<AppState>,
    Extension(id): Extension<RequestId>,
    headers: HeaderMap,
    Path(target): Path<String>,
) -> Result<Json<Accepted>, Failure> {
    let actor = super::admin_guard::admin(&state, &headers, &id).await?;
    let target = date(&target, &state, &id)?;
    let mut tx = lock(&state, target, &id).await?;
    let changed=sqlx::query("UPDATE daily_levels SET gen_meta=jsonb_set(gen_meta,'{approvedAt}',to_jsonb($2::text)) WHERE date=$1 AND status='ready' AND gen_meta->'packUrls'->>'core' IS NOT NULL").bind(target).bind(crate::http::time(state.clock.now())).execute(&mut *tx).await.map_err(|_|Failure::new(ApiError::NotReady,&id))?.rows_affected();
    if changed != 1 {
        return Err(Failure::new(
            ApiError::Validation("Only a ready daily can be approved.".into()),
            &id,
        ));
    }
    super::moderation::audit(
        &mut tx,
        actor.user_id,
        "daily.approve",
        json!({"date":target.to_string()}),
        state.clock.now(),
        &id,
    )
    .await?;
    tx.commit()
        .await
        .map_err(|_| Failure::new(ApiError::NotReady, &id))?;
    Ok(Json(Accepted { accepted: true }))
}
pub async fn override_daily(
    State(state): State<AppState>,
    Extension(id): Extension<RequestId>,
    headers: HeaderMap,
    Path(target): Path<String>,
    ApiJson(body): ApiJson<DailyOverrideRequest>,
) -> Result<Json<DailyAdmin>, Failure> {
    let actor = super::admin_guard::admin(&state, &headers, &id).await?;
    let target = date(&target, &state, &id)?;
    let english = body
        .texts
        .get("en")
        .ok_or_else(|| {
            Failure::new(
                ApiError::Validation("English text is required.".into()),
                &id,
            )
        })?
        .clone();
    if body.texts.len() > 11 {
        return Err(Failure::new(
            ApiError::Validation("The locale set is invalid.".into()),
            &id,
        ));
    }
    for (locale, text) in &body.texts {
        if serde_json::from_value::<cogore_content::Locale>(json!(locale)).is_err()
            || cogore_content::validate::validate_level_text(&body.level_spec, text).is_err()
            || daily::placeholders(&english) != daily::placeholders(text)
        {
            return Err(Failure::new(
                ApiError::Validation("The daily text is invalid.".into()),
                &id,
            ));
        }
    }
    let source = Source {
        core: state
            .content
            .as_deref()
            .ok_or_else(|| Failure::new(ApiError::NotConfigured, &id))?
            .clone(),
        english: state
            .texts
            .get(&cogore_content::Locale::En)
            .ok_or_else(|| Failure::new(ApiError::NotConfigured, &id))?
            .clone(),
        reserve_candidates: Default::default(),
        reserve_texts: Default::default(),
        reserve_translation_proofs: Default::default(),
    };
    let candidate = Candidate {
        level: body.level_spec,
        reference_board: body.reference_board,
        naive_board: body.naive_board,
        text: english,
        reference_checkpoints: body.reference_checkpoints,
        naive_checkpoints: body.naive_checkpoints,
    };
    let _permit = state
        .simulations
        .acquire()
        .await
        .map_err(|_| Failure::new(ApiError::NotReady, &id))?;
    let valid = tokio::task::spawn_blocking(move || daily::validate(&source, candidate))
        .await
        .map_err(|_| Failure::new(ApiError::Internal, &id))?
        .map_err(|_| {
            Failure::new(
                ApiError::Validation(
                    "The daily failed design, target, mutation, or text validation.".into(),
                ),
                &id,
            )
        })?;
    let revision = Uuid::now_v7();
    let mut tx = lock(&state, target, &id).await?;
    cancel_jobs(&mut tx, target, &id).await?;
    let meta = json!({"validated":valid,"par":valid.built.par,"revision":revision,"contentVersion":state.content.as_ref().expect("content exists").content_version,"manualTexts":body.texts});
    let saved=sqlx::query("INSERT INTO daily_levels(n,date,status,level_spec,texts,gen_meta,source) VALUES($1,$2,'validated',$3,$4,$5,'manual') ON CONFLICT(date) DO UPDATE SET status='validated',level_spec=EXCLUDED.level_spec,texts=EXCLUDED.texts,gen_meta=EXCLUDED.gen_meta,source='manual' RETURNING *")
        .bind(number(target)).bind(target).bind(json!(valid.built.spec)).bind(json!(body.texts)).bind(meta).fetch_one(&mut *tx).await.map_err(|_|Failure::new(ApiError::NotReady,&id))?;
    sqlx::query(
        "INSERT INTO jobs(id,kind,payload,run_at,dedupe_key) VALUES($1,'daily.translate',$2,$3,$4)",
    )
    .bind(Uuid::now_v7())
    .bind(json!({"date":target,"revision":revision}))
    .bind(state.clock.now())
    .bind(format!("daily.translate:{target}:{revision}"))
    .execute(&mut *tx)
    .await
    .map_err(|_| Failure::new(ApiError::NotReady, &id))?;
    super::moderation::audit(
        &mut tx,
        actor.user_id,
        "daily.override",
        json!({"date":target.to_string(),"revision":revision}),
        state.clock.now(),
        &id,
    )
    .await?;
    tx.commit()
        .await
        .map_err(|_| Failure::new(ApiError::NotReady, &id))?;
    Ok(Json(row(&saved).map_err(|error| Failure::new(error, &id))?))
}
fn number(date: Date) -> i32 {
    (date - time::Date::from_calendar_date(2026, time::Month::January, 1).expect("epoch"))
        .whole_days() as i32
        + 1
}
