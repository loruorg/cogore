use super::{
    context::{self, Metadata},
    *,
};
use crate::{http, models};
use cogore_sim::{SimInput, SimOptions, Simulator};
use sqlx::{PgConnection, Row, postgres::PgRow};
use uuid::Uuid;

/// The run handler dispatches here before its campaign resolver or rewards.
pub async fn submit(
    state: &AppState,
    id: &RequestId,
    headers: &HeaderMap,
    body: models::RunRequest,
) -> Response {
    match accept(state, id, headers, body).await {
        Ok(response) => private(response),
        Err(error) => private(error.response(id)),
    }
}
async fn accept(
    state: &AppState,
    id: &RequestId,
    headers: &HeaderMap,
    body: models::RunRequest,
) -> Result<Response, Error> {
    let actor = http::session(state, headers, id).await?;
    let meta = Metadata::parse(headers, &body, id)?;
    let pool = pool(state, id)?;
    // A revoked, deleted or banned owner cannot replay a saved response.
    let mut early = pool.begin().await.map_err(|_| unavailable(id))?;
    cogore_db::notice_history::bounds(&mut early)
        .await
        .map_err(|_| unavailable(id))?;
    context::account(&mut early, &actor, state.clock.as_ref(), id).await?;
    if let Some(response) = idempotent(&mut early, actor.user_id, &meta, id).await? {
        return Ok(response);
    }
    early.commit().await.map_err(|_| unavailable(id))?;
    state
        .auth
        .as_ref()
        .ok_or_else(|| unavailable(id))?
        .rate_limit("runs", actor.user_id.as_bytes(), 60, 3600)
        .await
        .map_err(|e| Error::from(Failure::auth(e, id)))?;
    let pack = state.content.as_ref().ok_or_else(|| unavailable(id))?;
    let source = state.challenge_sources.prepare(pack, id).await?;
    let target = source.resolve(&body.level_ref, id)?;
    target.check_body(pack, &body, &meta, id)?;
    let resources = cogore_sim::resources::Resources::for_pack(pack, &target.built.spec)
        .map_err(|_| unavailable(id))?;
    let canonical = cogore_content::board::canonical_json(&body.board, &resources.catalog)
        .map_err(|_| invalid(id, "Challenge board is invalid."))?;
    if canonical.len() > 262_144 {
        return Err(Failure::new(ApiError::PayloadTooLarge, id).into());
    }
    let board: serde_json::Value = serde_json::from_str(&canonical).map_err(|_| unavailable(id))?;
    let board_hash = blake3::hash(canonical.as_bytes()).to_hex().to_string();
    let simulator = Simulator::new(
        resources.catalog.clone(),
        resources.protocols.clone(),
        resources.network.clone(),
        resources.prices.clone(),
    );
    let input = SimInput {
        level: target.built.spec.clone(),
        board: body.board.clone(),
        seed: target.built.spec.seed,
        options: SimOptions {
            hint_tier: body.hint_tier,
            timeline: false,
            visual: false,
            ..Default::default()
        },
        answer: None,
        checkpoints: vec![],
        lab: None,
        par: Some(target.built.par.clone()),
    };
    let claimed = body.client_report.clone();
    let permit = state
        .simulations
        .clone()
        .try_acquire_owned()
        .map_err(|_| Error::from(Failure::new(ApiError::RateLimited, id)))?;
    let (verdict, input_hash) = tokio::task::spawn_blocking(move || {
        let _permit = permit;
        let queue = simulator.checked_work_queue(&input)?;
        let hash = blake3::Hash::from_hex(queue.input_hash())
            .map_err(|error| cogore_sim::SimError::Invalid(error.to_string()))?;
        drop(queue);
        let verdict = simulator.verify(&input, &claimed)?;
        Ok::<_, cogore_sim::SimError>((verdict, *hash.as_bytes()))
    })
    .await
    .map_err(|_| unavailable(id))?
    .map_err(|e| invalid(id, &e.to_string()))?;
    // The global verdict also requires a passing report. A challenge must retain
    // an exact failed final. Compare every typed field, then use pass separately.
    let verified = verdict.report == body.client_report;
    let mut tx = pool.begin().await.map_err(|_| unavailable(id))?;
    cogore_db::notice_history::bounds(&mut tx)
        .await
        .map_err(|_| unavailable(id))?;
    // Match the existing run idempotency lock order before the owner lock.
    let lock = blake3::hash(format!("{}:{}", actor.user_id, meta.key).as_bytes());
    sqlx::query("SELECT pg_advisory_xact_lock($1)")
        .bind(i64::from_be_bytes(lock.as_bytes()[..8].try_into().unwrap()))
        .execute(&mut *tx)
        .await
        .map_err(|_| unavailable(id))?;
    context::account(&mut tx, &actor, state.clock.as_ref(), id).await?;
    if let Some(response) = idempotent(&mut tx, actor.user_id, &meta, id).await? {
        return Ok(response);
    }
    context::current(&mut tx, pack, id).await?;
    if !source.matches(state.content.as_ref().ok_or_else(|| unavailable(id))?) {
        return Err(Error::Version);
    }
    let checked = source.resolve(&body.level_ref, id)?;
    if checked.source_hash != target.source_hash {
        return Err(Error::Version);
    }
    let mut attempt =
        sqlx::query("SELECT * FROM challenge_attempts WHERE user_id=$1 AND id=$2 FOR UPDATE")
            .bind(actor.user_id)
            .bind(meta.attempt)
            .fetch_optional(&mut *tx)
            .await
            .map_err(|_| unavailable(id))?;
    if attempt.is_none() {
        if target.ordinal != Some(1) {
            return Err(Error::Changed);
        }
        sqlx::query("INSERT INTO challenge_attempts(user_id,id,challenge_id,content_version,sim_version,source_hash,burn_seed,stage_count,created_at,updated_at) VALUES($1,$2,$3,$4,$5,$6,$7,$8,$9,$9)")
            .bind(actor.user_id).bind(meta.attempt).bind(&target.challenge).bind(&pack.content_version).bind(&pack.sim_version)
            .bind(target.source_hash.as_slice()).bind(&target.burn_seed).bind(target.count).bind(state.clock.now())
            .execute(&mut *tx).await.map_err(|_|unavailable(id))?;
        attempt =
            sqlx::query("SELECT * FROM challenge_attempts WHERE user_id=$1 AND id=$2 FOR UPDATE")
                .bind(actor.user_id)
                .bind(meta.attempt)
                .fetch_optional(&mut *tx)
                .await
                .map_err(|_| unavailable(id))?;
    }
    let attempt = attempt.ok_or_else(|| unavailable(id))?;
    if attempt.get::<String, _>("challenge_id") != target.challenge
        || attempt.get::<String, _>("content_version") != pack.content_version
        || attempt.get::<String, _>("sim_version") != pack.sim_version
        || attempt.get::<Vec<u8>, _>("source_hash") != target.source_hash
        || attempt.get::<String, _>("burn_seed") != target.burn_seed
        || attempt.get::<i16, _>("stage_count") != target.count
    {
        return Err(Error::Version);
    }
    let existing=if let Some(ordinal)=target.ordinal {
        sqlx::query("SELECT run_id,submission_hash FROM challenge_stage_results WHERE user_id=$1 AND attempt_id=$2 AND ordinal=$3")
            .bind(actor.user_id).bind(meta.attempt).bind(ordinal).fetch_optional(&mut *tx).await
    }else{
        sqlx::query("SELECT run_id,submission_hash FROM challenge_final_results WHERE user_id=$1 AND attempt_id=$2")
            .bind(actor.user_id).bind(meta.attempt).fetch_optional(&mut *tx).await
    }.map_err(|_|unavailable(id))?;
    if let Some(existing) = existing {
        if existing.get::<Vec<u8>, _>("submission_hash") != meta.request_hash {
            return Err(Error::Changed);
        }
        let response = stored_response(&mut tx, existing.get("run_id"), id).await?;
        save_key(
            &mut tx,
            actor.user_id,
            &meta,
            201,
            &response,
            state.clock.now(),
            id,
        )
        .await?;
        tx.commit().await.map_err(|_| unavailable(id))?;
        return Ok(completed(201, response));
    }
    if attempt.get::<String, _>("state") != "open"
        || attempt.get::<i16, _>("next_stage") != target.ordinal.map_or(target.count, |n| n - 1)
    {
        return Err(Error::Changed);
    }
    let final_stage = if target.ordinal.is_none() {
        let last=sqlx::query("SELECT r.id,r.board,r.board_hash FROM challenge_stage_results s JOIN runs r ON r.id=s.run_id WHERE s.user_id=$1 AND s.attempt_id=$2 AND s.ordinal=$3")
            .bind(actor.user_id).bind(meta.attempt).bind(target.count).fetch_one(&mut *tx).await.map_err(|_|unavailable(id))?;
        if last.get::<String, _>("board_hash") != board_hash
            || last.get::<serde_json::Value, _>("board") != board
        {
            return Err(Error::Changed);
        }
        Some(last.get::<Uuid, _>("id"))
    } else {
        None
    };
    let now = state.clock.now();
    let run = Uuid::now_v7();
    sqlx::query("INSERT INTO runs(id,user_id,level_ref,mode,board_hash,board,seed,sim_version,content_version,report,client_report,score,verified,duration_ms,answer,checkpoints,lab,hint_tier,created_at,challenge_attempt_id,challenge_input_hash,challenge_source_hash) VALUES($1,$2,$3,'challenge',$4,$5,$6,$7,$8,$9,$10,$11,$12,$13,'null','[]','null',$14,$15,$16,$17,$18)")
        .bind(run).bind(actor.user_id).bind(&body.level_ref).bind(&board_hash).bind(board).bind(body.seed.to_string())
        .bind(&pack.sim_version).bind(&pack.content_version).bind(serde_json::to_value(&verdict.report).map_err(|_|unavailable(id))?)
        .bind(serde_json::to_value(&body.client_report).map_err(|_|unavailable(id))?).bind(verdict.report.composite_score as i32)
        .bind(verified).bind(body.duration_ms as i64).bind(i16::from(body.hint_tier)).bind(now)
        .bind(meta.attempt).bind(input_hash.as_slice()).bind(target.source_hash.as_slice())
        .execute(&mut *tx).await.map_err(|_|unavailable(id))?;
    if verified {
        if let Some(ordinal) = target.ordinal {
            if verdict.report.pass {
                sqlx::query("INSERT INTO challenge_stage_results(user_id,attempt_id,ordinal,stage_id,run_id,input_hash,submission_hash) VALUES($1,$2,$3,$4,$5,$6,$7)")
                    .bind(actor.user_id).bind(meta.attempt).bind(ordinal).bind(&target.stage).bind(run).bind(input_hash.as_slice())
                    .bind(meta.request_hash.as_slice()).execute(&mut *tx).await.map_err(|_|unavailable(id))?;
                sqlx::query("UPDATE challenge_attempts SET next_stage=$3,updated_at=$4 WHERE user_id=$1 AND id=$2")
                    .bind(actor.user_id).bind(meta.attempt).bind(ordinal).bind(now).execute(&mut *tx).await.map_err(|_|unavailable(id))?;
            }
        } else {
            sqlx::query("INSERT INTO challenge_final_results(user_id,attempt_id,run_id,final_stage_run_id,board_hash,input_hash,submission_hash,completed_at) VALUES($1,$2,$3,$4,$5,$6,$7,$8)")
                .bind(actor.user_id).bind(meta.attempt).bind(run).bind(final_stage).bind(&board_hash).bind(input_hash.as_slice())
                .bind(meta.request_hash.as_slice()).bind(now).execute(&mut *tx).await.map_err(|_|unavailable(id))?;
            sqlx::query("UPDATE challenge_attempts SET state='finished',updated_at=$3 WHERE user_id=$1 AND id=$2")
                .bind(actor.user_id).bind(meta.attempt).bind(now).execute(&mut *tx).await.map_err(|_|unavailable(id))?;
        }
    }
    let (status, response) = if verified {
        (
            201,
            serde_json::to_value(models::RunResponse {
                path_selection: None,
                id: run.to_string(),
                stars: verdict.report.stars,
                report: verdict.report,
                verified: true,
                rank: None,
                percentiles: empty_percentiles(),
                board_hash,
                practice_reason: None,
            })
            .map_err(|_| unavailable(id))?,
        )
    } else {
        (
            409,
            serde_json::to_value(ApiError::VerifyMismatch.problem(&id.0))
                .map_err(|_| unavailable(id))?,
        )
    };
    save_key(&mut tx, actor.user_id, &meta, status, &response, now, id).await?;
    cogore_db::notice_history::finalize(&mut tx, state.clock.now())
        .await
        .map_err(|_| unavailable(id))?;
    tx.commit().await.map_err(|_| unavailable(id))?;
    Ok(completed(status, response))
}
pub(super) fn empty_percentiles() -> models::Percentiles {
    models::Percentiles {
        cost: None,
        p99: None,
        parts: None,
        estimated: false,
    }
}
pub(super) async fn stored_response(
    connection: &mut PgConnection,
    run: Uuid,
    id: &RequestId,
) -> Result<serde_json::Value, Error> {
    let row = sqlx::query(
        "SELECT id,report,verified,board_hash FROM runs WHERE id=$1 AND mode='challenge'",
    )
    .bind(run)
    .fetch_one(connection)
    .await
    .map_err(|_| unavailable(id))?;
    let report: cogore_sim::TestReport =
        serde_json::from_value(row.get("report")).map_err(|_| unavailable(id))?;
    serde_json::to_value(models::RunResponse {
        path_selection: None,
        id: run.to_string(),
        stars: report.stars,
        report,
        verified: row.get("verified"),
        rank: None,
        percentiles: empty_percentiles(),
        board_hash: row.get("board_hash"),
        practice_reason: None,
    })
    .map_err(|_| unavailable(id))
}
async fn idempotent(
    connection: &mut PgConnection,
    user: Uuid,
    meta: &Metadata,
    id: &RequestId,
) -> Result<Option<Response>, Error> {
    let row:Option<PgRow>=sqlx::query("SELECT body_hash,response_status,response_body FROM run_idempotency WHERE user_id=$1 AND request_key=$2")
        .bind(user).bind(&meta.key).fetch_optional(connection).await.map_err(|_|unavailable(id))?;
    row.map(|row| {
        if row.get::<Vec<u8>, _>("body_hash") != meta.request_hash {
            return Err(Failure::new(ApiError::IdempotencyConflict, id).into());
        }
        Ok(completed(
            row.get("response_status"),
            row.get("response_body"),
        ))
    })
    .transpose()
}
async fn save_key(
    connection: &mut PgConnection,
    user: Uuid,
    meta: &Metadata,
    status: i16,
    response: &serde_json::Value,
    now: time::OffsetDateTime,
    id: &RequestId,
) -> Result<(), Error> {
    sqlx::query("INSERT INTO run_idempotency(user_id,request_key,body_hash,response_status,response_body,created_at) VALUES($1,$2,$3,$4,$5,$6)")
        .bind(user).bind(&meta.key).bind(meta.request_hash.as_slice()).bind(status).bind(response).bind(now).execute(connection).await.map_err(|_|unavailable(id))?;
    Ok(())
}
fn completed(status: i16, body: serde_json::Value) -> Response {
    let mut response = (StatusCode::from_u16(status as u16).unwrap(), Json(body)).into_response();
    if status >= 400 {
        response.headers_mut().insert(
            header::CONTENT_TYPE,
            "application/problem+json".parse().unwrap(),
        );
    }
    response
}
