use super::*;
use crate::http;
use axum::{
    Extension,
    extract::{Path, RawQuery, State},
};
use serde::{Deserialize, Serialize};
use sqlx::Row;
use uuid::Uuid;

#[derive(Clone, Debug, Deserialize, Serialize, utoipa::ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct StageResult {
    pub stage_id: String,
    pub run_id: String,
    pub input_hash: String,
    pub hint_tier: u8,
    pub stars: u8,
}
#[derive(Clone, Debug, Deserialize, Serialize, utoipa::ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct FinalResult {
    pub run_id: String,
    pub input_hash: String,
    pub passed: bool,
    pub stars: u8,
}
#[derive(Clone, Debug, Deserialize, Serialize, utoipa::ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct ChallengeProgress {
    pub attempt_id: String,
    pub challenge_id: String,
    pub content_version: String,
    pub sim_version: String,
    pub current: bool,
    pub next_stage: u8,
    pub stages: Vec<StageResult>,
    pub final_result: Option<FinalResult>,
}
/// Private stored evidence. `current=false` forbids replay with the current pack.
#[derive(Clone, Debug, Deserialize, Serialize, utoipa::ToSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ChallengeReplay {
    pub run_id: String,
    pub attempt_id: String,
    pub level_ref: String,
    pub content_version: String,
    pub sim_version: String,
    pub current: bool,
    pub seed: String,
    pub hint_tier: u8,
    pub input_hash: String,
    pub board_hash: String,
    #[schema(value_type = crate::models::BoardSchema)]
    pub board: cogore_content::BoardSnapshot,
    #[schema(value_type = crate::models::ReportSchema)]
    pub report: cogore_sim::TestReport,
    pub verified: bool,
}
fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

pub async fn progress(
    State(state): State<AppState>,
    Extension(id): Extension<RequestId>,
    headers: HeaderMap,
    Path(challenge): Path<String>,
    RawQuery(query): RawQuery,
) -> Response {
    match load(&state, &id, &headers, &challenge, query.as_deref()).await {
        Ok(value) => private(Json(value).into_response()),
        Err(error) => private(error.response(&id)),
    }
}
async fn load(
    state: &AppState,
    id: &RequestId,
    headers: &HeaderMap,
    challenge: &str,
    query: Option<&str>,
) -> Result<Option<ChallengeProgress>, Error> {
    let session = http::session(state, headers, id).await?;
    if challenge != "work-queue" {
        return Err(missing(id));
    }
    let attempt = query
        .map(|query| {
            let raw = query
                .strip_prefix("attemptId=")
                .ok_or_else(|| invalid(id, "Challenge query is invalid."))?;
            let uuid =
                Uuid::parse_str(raw).map_err(|_| invalid(id, "Challenge attempt is invalid."))?;
            if uuid.to_string() != raw {
                return Err(invalid(id, "Challenge attempt is invalid."));
            }
            Ok::<_, Error>(uuid)
        })
        .transpose()?;
    let pack = state.content.as_ref().ok_or_else(|| unavailable(id))?;
    let source = state.challenge_sources.prepare(pack, id).await?;
    let mut tx = pool(state, id)?
        .begin()
        .await
        .map_err(|_| unavailable(id))?;
    cogore_db::notice_history::bounds(&mut tx)
        .await
        .map_err(|_| unavailable(id))?;
    context::account(&mut tx, &session, state.clock.as_ref(), id).await?;
    let row=if let Some(attempt)=attempt {
        sqlx::query("SELECT * FROM challenge_attempts WHERE user_id=$1 AND id=$2 AND challenge_id=$3")
            .bind(session.user_id).bind(attempt).bind(challenge).fetch_optional(&mut *tx).await
    }else{
        if !pack.challenges.contains_key(challenge){return Err(missing(id));}
        sqlx::query("SELECT * FROM challenge_attempts WHERE user_id=$1 AND challenge_id=$2 AND content_version=$3 AND sim_version=$4 ORDER BY created_at DESC,id DESC LIMIT 1")
            .bind(session.user_id).bind(challenge).bind(&pack.content_version).bind(&pack.sim_version).fetch_optional(&mut *tx).await
    }.map_err(|_|unavailable(id))?;
    let Some(row) = row else {
        return if attempt.is_some() {
            Err(missing(id))
        } else {
            Ok(None)
        };
    };
    let attempt: Uuid = row.get("id");
    let current = source
        .resolve(&format!("challenge:{challenge}:burn-in"), id)
        .is_ok_and(|target| {
            target.source_hash.as_slice() == row.get::<Vec<u8>, _>("source_hash")
                && row.get::<String, _>("content_version") == pack.content_version
                && row.get::<String, _>("sim_version") == pack.sim_version
        });
    let rows=sqlx::query("SELECT s.stage_id,s.run_id,s.input_hash,r.hint_tier,r.report FROM challenge_stage_results s JOIN runs r ON r.id=s.run_id WHERE s.user_id=$1 AND s.attempt_id=$2 ORDER BY s.ordinal LIMIT 7")
        .bind(session.user_id).bind(attempt).fetch_all(&mut *tx).await.map_err(|_|unavailable(id))?;
    if rows.len() > 6 {
        return Err(unavailable(id));
    }
    let stages = rows
        .into_iter()
        .map(|r| {
            let report: cogore_sim::TestReport =
                serde_json::from_value(r.get("report")).map_err(|_| unavailable(id))?;
            Ok(StageResult {
                stage_id: r.get("stage_id"),
                run_id: r.get::<Uuid, _>("run_id").to_string(),
                input_hash: hex(&r.get::<Vec<u8>, _>("input_hash")),
                hint_tier: r.get::<i16, _>("hint_tier") as u8,
                stars: report.stars,
            })
        })
        .collect::<Result<Vec<_>, Error>>()?;
    let final_row=sqlx::query("SELECT f.run_id,f.input_hash,r.report FROM challenge_final_results f JOIN runs r ON r.id=f.run_id WHERE f.user_id=$1 AND f.attempt_id=$2")
        .bind(session.user_id).bind(attempt).fetch_optional(&mut *tx).await.map_err(|_|unavailable(id))?;
    let final_result = final_row
        .map(|r| {
            let report: cogore_sim::TestReport =
                serde_json::from_value(r.get("report")).map_err(|_| unavailable(id))?;
            Ok::<_, Error>(FinalResult {
                run_id: r.get::<Uuid, _>("run_id").to_string(),
                input_hash: hex(&r.get::<Vec<u8>, _>("input_hash")),
                passed: report.pass,
                stars: report.stars,
            })
        })
        .transpose()?;
    Ok(Some(ChallengeProgress {
        attempt_id: attempt.to_string(),
        challenge_id: challenge.into(),
        content_version: row.get("content_version"),
        sim_version: row.get("sim_version"),
        current,
        next_stage: row.get::<i16, _>("next_stage") as u8,
        stages,
        final_result,
    }))
}

/// Existing report/replay handlers call this only for stored challenge runs.
/// A historical report remains readable. Its current flag forbids a new-pack replay.
pub async fn replay(
    state: &AppState,
    id: &RequestId,
    headers: &HeaderMap,
    run: Uuid,
    board: bool,
) -> Response {
    match read_run(state, id, headers, run, board).await {
        Ok(value) => private(Json(value).into_response()),
        Err(error) => private(error.response(id)),
    }
}
async fn read_run(
    state: &AppState,
    id: &RequestId,
    headers: &HeaderMap,
    run: Uuid,
    include_board: bool,
) -> Result<serde_json::Value, Error> {
    let session = http::session(state, headers, id).await?;
    let source = if include_board {
        match state.content.as_ref() {
            Some(pack) => Some(state.challenge_sources.prepare(pack, id).await?),
            None => None,
        }
    } else {
        None
    };
    let mut tx = pool(state, id)?
        .begin()
        .await
        .map_err(|_| unavailable(id))?;
    cogore_db::notice_history::bounds(&mut tx)
        .await
        .map_err(|_| unavailable(id))?;
    context::account(&mut tx, &session, state.clock.as_ref(), id).await?;
    let row =
        sqlx::query("SELECT r.* FROM runs r WHERE r.id=$1 AND r.user_id=$2 AND r.mode='challenge'")
            .bind(run)
            .bind(session.user_id)
            .fetch_optional(&mut *tx)
            .await
            .map_err(|_| unavailable(id))?
            .ok_or_else(|| missing(id))?;
    if !include_board {
        return super::submit::stored_response(&mut tx, run, id).await;
    }
    let report: cogore_sim::TestReport =
        serde_json::from_value(row.get("report")).map_err(|_| unavailable(id))?;
    let reference: String = row.get("level_ref");
    let current = state.content.as_ref().is_some_and(|pack| {
        source
            .as_ref()
            .filter(|source| source.matches(pack))
            .is_some_and(|source| {
                source.resolve(&reference, id).is_ok_and(|target| {
                    target.source_hash.as_slice() == row.get::<Vec<u8>, _>("challenge_source_hash")
                        && row.get::<String, _>("content_version") == pack.content_version
                        && row.get::<String, _>("sim_version") == pack.sim_version
                })
            })
    });
    serde_json::to_value(ChallengeReplay {
        run_id: run.to_string(),
        attempt_id: row.get::<Uuid, _>("challenge_attempt_id").to_string(),
        level_ref: reference,
        content_version: row.get("content_version"),
        sim_version: row.get("sim_version"),
        current,
        seed: row.get("seed"),
        hint_tier: row.get::<i16, _>("hint_tier") as u8,
        input_hash: hex(&row.get::<Vec<u8>, _>("challenge_input_hash")),
        board_hash: row.get("board_hash"),
        board: serde_json::from_value(row.get("board")).map_err(|_| unavailable(id))?,
        report,
        verified: row.get("verified"),
    })
    .map_err(|_| unavailable(id))
}
