use axum::{Extension, Json, extract::State, http::HeaderMap};
use cogore_common::error::ApiError;
use sqlx::Row;
use uuid::Uuid;

use crate::{
    AppState, RequestId,
    http::{self, ApiJson, Failure},
    models::*,
};

pub async fn progress(
    State(state): State<AppState>,
    Extension(id): Extension<RequestId>,
    headers: HeaderMap,
) -> Result<Json<Progress>, Failure> {
    let session = http::session(&state, &headers, &id).await?;
    Ok(Json(load(&state, session.user_id, &id).await?))
}

pub async fn load(state: &AppState, user_id: Uuid, id: &RequestId) -> Result<Progress, Failure> {
    let rows = sqlx::query("SELECT * FROM progress WHERE user_id=$1 ORDER BY level_ref")
        .bind(user_id)
        .fetch_all(
            state
                .pool
                .as_ref()
                .ok_or_else(|| Failure::new(ApiError::NotReady, id))?,
        )
        .await
        .map_err(|_| Failure::new(ApiError::NotReady, id))?;
    let entries = rows
        .iter()
        .map(|row| -> Result<ProgressEntry, Failure> {
            Ok(ProgressEntry {
                level_ref: row.get("level_ref"),
                best_report: serde_json::from_value(row.get("best_report"))
                    .map_err(|_| Failure::new(ApiError::Internal, id))?,
                stars: row.get::<i16, _>("stars") as u8,
                best_cost: row.get("best_cost"),
                best_p99: row.get("best_p99"),
                best_parts: row.get::<i32, _>("best_parts") as u32,
                attempts: row.get::<i32, _>("attempts") as u32,
                first_pass_at: row
                    .get::<Option<time::OffsetDateTime>, _>("first_pass_at")
                    .map(http::time),
                updated_at: http::time(row.get("updated_at")),
            })
        })
        .collect::<Result<Vec<_>, _>>()?;
    Ok(Progress { entries })
}

pub async fn claim(
    State(state): State<AppState>,
    Extension(id): Extension<RequestId>,
    headers: HeaderMap,
    ApiJson(body): ApiJson<ProgressClaim>,
) -> Result<Json<Progress>, Failure> {
    let session = http::session(&state, &headers, &id).await?;
    if Uuid::parse_str(&body.guest_id).is_err() || body.entries.len() > 1000 {
        return Err(Failure::new(
            ApiError::Validation("Guest progress is invalid.".into()),
            &id,
        ));
    }
    let now = state.clock.now();
    let mut tx = state
        .pool
        .as_ref()
        .expect("pool exists")
        .begin()
        .await
        .map_err(|_| Failure::new(ApiError::NotReady, &id))?;
    for entry in body.entries {
        if entry.level_ref.is_empty()
            || entry.level_ref.starts_with("challenge:")
            || entry.level_ref.len() > 128
            || entry.stars > 3
            || entry.best_report.stars != entry.stars
            || (!entry.best_report.pass && entry.stars != 0)
            || entry.best_cost < 0.0
            || entry.best_p99 < 0.0
            || entry.attempts > i32::MAX as u32
            || entry.best_parts > 500
        {
            return Err(Failure::new(
                ApiError::Validation("A progress entry is invalid.".into()),
                &id,
            ));
        }
        let first_pass = if entry.best_report.pass {
            Some(now)
        } else {
            None
        };
        // A claim changes private progress only. A board must be re-run before it can rank.
        sqlx::query("INSERT INTO progress(user_id,level_ref,best_report,stars,best_cost,best_p99,best_parts,attempts,first_pass_at,updated_at,verified) VALUES($1,$2,$3,$4,$5,$6,$7,$8,$9,$10,false) ON CONFLICT(user_id,level_ref) DO UPDATE SET best_report=EXCLUDED.best_report,stars=EXCLUDED.stars,best_cost=EXCLUDED.best_cost,best_p99=EXCLUDED.best_p99,best_parts=EXCLUDED.best_parts,attempts=GREATEST(progress.attempts,EXCLUDED.attempts),first_pass_at=COALESCE(progress.first_pass_at,EXCLUDED.first_pass_at),updated_at=EXCLUDED.updated_at,verified=false WHERE (EXCLUDED.stars,-EXCLUDED.best_cost,-EXCLUDED.best_p99,-EXCLUDED.best_parts) > (progress.stars,-progress.best_cost,-progress.best_p99,-progress.best_parts)")
            .bind(session.user_id).bind(&entry.level_ref).bind(serde_json::to_value(entry.best_report).expect("report serializes"))
            .bind(entry.stars as i16).bind(entry.best_cost).bind(entry.best_p99).bind(entry.best_parts as i32).bind(entry.attempts as i32)
            .bind(first_pass).bind(now).execute(&mut *tx).await.map_err(|_| Failure::new(ApiError::NotReady, &id))?;
        sqlx::query(
            "UPDATE progress SET attempts=GREATEST(attempts,$1) WHERE user_id=$2 AND level_ref=$3",
        )
        .bind(entry.attempts as i32)
        .bind(session.user_id)
        .bind(&entry.level_ref)
        .execute(&mut *tx)
        .await
        .map_err(|_| Failure::new(ApiError::NotReady, &id))?;
    }
    tx.commit()
        .await
        .map_err(|_| Failure::new(ApiError::NotReady, &id))?;
    Ok(Json(load(&state, session.user_id, &id).await?))
}
