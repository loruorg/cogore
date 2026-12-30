use crate::{
    AppState, RequestId,
    http::{self, ApiJson, Failure},
    models,
};
use axum::{
    Extension, Json,
    extract::{ConnectInfo, Path, State},
    http::{HeaderMap, HeaderValue, StatusCode, header},
    response::{IntoResponse, Response},
};
use cogore_common::error::ApiError;
use cogore_content::{BuiltLevel, CorePack};
use cogore_sim::{SimInput, SimOptions, Simulator};
use object_store::{ObjectStoreExt, path::Path as ObjectPath};
use sqlx::Row;
use std::{net::SocketAddr, sync::Arc};
use uuid::Uuid;

/// Keep exact board number tokens until the sealed Path reader checks them.
/// The public request model still owns the complete closed wire contract.
pub struct RunSubmission {
    body: models::RunRequest,
    board: Box<serde_json::value::RawValue>,
}
impl<'de> serde::Deserialize<'de> for RunSubmission {
    fn deserialize<D: serde::Deserializer<'de>>(decoder: D) -> Result<Self, D::Error> {
        use serde::Deserialize;
        let raw = Box::<serde_json::value::RawValue>::deserialize(decoder)?;
        let body = serde_json::from_str(raw.get()).map_err(serde::de::Error::custom)?;
        #[derive(Deserialize)]
        struct Board {
            board: Box<serde_json::value::RawValue>,
        }
        let Board { board } = serde_json::from_str(raw.get()).map_err(serde::de::Error::custom)?;
        Ok(Self { body, board })
    }
}

/// Read a stored result without exposing its private board or update proof.
pub async fn run_get(
    State(state): State<AppState>,
    Extension(id): Extension<RequestId>,
    headers: HeaderMap,
    Path(run): Path<String>,
) -> Result<Response, Failure> {
    let run = Uuid::parse_str(&run).map_err(|_| Failure::new(ApiError::NotFound, &id))?;
    if is_challenge(&state, run, &id).await? {
        return Ok(super::challenges::replay(&state, &id, &headers, run, false).await);
    }
    let user = if http::cookie(&headers).is_some() {
        Some(http::session(&state, &headers, &id).await?.user_id)
    } else {
        None
    };
    let pool = state
        .pool
        .as_ref()
        .ok_or_else(|| Failure::new(ApiError::NotReady, &id))?;
    super::shares::full_run_access(&state, run, user, &id).await?;
    let row=sqlx::query("SELECT r.id,r.user_id,r.level_ref,r.report,r.verified,r.board_hash,d.status AS duel_status,r.duel_id FROM runs r LEFT JOIN duels d ON d.id=r.duel_id WHERE r.id=$1 AND (r.user_id=$2 OR EXISTS(SELECT 1 FROM shares s WHERE s.kind IN ('run','daily') AND s.ref_id=r.id::text))").bind(run).bind(user).fetch_optional(pool).await.map_err(|_|Failure::new(ApiError::NotReady,&id))?.ok_or_else(||Failure::new(ApiError::NotFound,&id))?;
    if row.get::<Option<Uuid>, _>("duel_id").is_some()
        && row.get::<Option<&str>, _>("duel_status") != Some("finished")
    {
        return Err(Failure::new(
            ApiError::Validation("The duel result opens after judgment.".into()),
            &id,
        ));
    }
    let report: Option<cogore_sim::TestReport> = serde_json::from_value(row.get("report"))
        .map_err(|_| Failure::new(ApiError::Internal, &id))?;
    let report = report.ok_or_else(|| {
        Failure::new(
            ApiError::Validation("This run has invalid input. Open its replay for details.".into()),
            &id,
        )
    })?;
    let mut connection = pool
        .acquire()
        .await
        .map_err(|_| Failure::new(ApiError::NotReady, &id))?;
    let percentiles = percentiles(
        &mut connection,
        row.get("level_ref"),
        &report,
        row.get::<Option<Uuid>, _>("user_id").is_none(),
        &id,
    )
    .await?;
    // RET-08: equal scores share a rank.
    let rank:Option<i64>=sqlx::query_scalar("SELECT (SELECT count(*)+1 FROM daily_results other WHERE other.n=current.n AND other.score>current.score) FROM daily_results current WHERE current.run_id=$1").bind(run).fetch_optional(&mut *connection).await.map_err(|_|Failure::new(ApiError::NotReady,&id))?;
    let path_selection: Option<serde_json::Value> =
        sqlx::query_scalar("SELECT selection FROM run_path_inputs WHERE run_id=$1")
            .bind(run)
            .fetch_optional(&mut *connection)
            .await
            .map_err(|_| Failure::new(ApiError::NotReady, &id))?;
    let path_selection = path_selection
        .map(serde_json::from_value)
        .transpose()
        .map_err(|_| Failure::new(ApiError::Internal, &id))?;
    Ok(Json(models::RunResponse {
        id: run.to_string(),
        path_selection,
        stars: report.stars,
        report,
        verified: row.get("verified"),
        board_hash: row.get("board_hash"),
        rank: rank.map(|value| value as u32),
        percentiles,
        practice_reason: None,
    })
    .into_response())
}

pub(crate) async fn is_challenge(
    state: &AppState,
    run: Uuid,
    id: &RequestId,
) -> Result<bool, Failure> {
    let pool = state
        .pool
        .as_ref()
        .ok_or_else(|| Failure::new(ApiError::NotReady, id))?;
    let mode: Option<String> = sqlx::query_scalar("SELECT mode FROM runs WHERE id=$1")
        .bind(run)
        .fetch_optional(pool)
        .await
        .map_err(|_| Failure::new(ApiError::NotReady, id))?;
    Ok(mode.as_deref() == Some("challenge"))
}

pub async fn run_submit(
    State(state): State<AppState>,
    Extension(id): Extension<RequestId>,
    headers: HeaderMap,
    peer: Option<Extension<ConnectInfo<SocketAddr>>>,
    ApiJson(submission): ApiJson<RunSubmission>,
) -> Result<Response, Failure> {
    let RunSubmission {
        body,
        board: raw_board,
    } = submission;
    if body.level_ref.starts_with("challenge:") || matches!(body.mode, models::RunMode::Challenge) {
        if body.path_selection.is_some() {
            return Err(Failure::new(
                ApiError::Validation("Path controls require a configured Path level.".into()),
                &id,
            ));
        }
        return Ok(super::challenges::submit(&state, &id, &headers, body).await);
    }
    let auth = state
        .auth
        .as_ref()
        .ok_or_else(|| Failure::new(ApiError::NotConfigured, &id))?;
    let pool = state
        .pool
        .as_ref()
        .ok_or_else(|| Failure::new(ApiError::NotReady, &id))?;
    let pack = state
        .content
        .as_ref()
        .ok_or_else(|| Failure::new(ApiError::NotConfigured, &id))?;
    let actor = if http::cookie(&headers).is_some() {
        Some(http::session(&state, &headers, &id).await?)
    } else {
        None
    };
    let request_key = headers
        .get("idempotency-key")
        .map(|value| value.to_str().map(str::to_owned))
        .transpose()
        .map_err(|_| {
            Failure::new(
                ApiError::Validation("Idempotency-Key is invalid.".into()),
                &id,
            )
        })?;
    if headers.get_all("idempotency-key").iter().count() > 1
        || request_key.as_ref().is_some_and(|key| {
            key.is_empty() || key.len() > 128 || !key.bytes().all(|byte| byte.is_ascii_graphic())
        })
    {
        return Err(Failure::new(
            ApiError::Validation(
                "Idempotency-Key must contain 1 to 128 visible ASCII bytes.".into(),
            ),
            &id,
        ));
    }
    if request_key.is_some() && actor.is_none() {
        return Err(Failure::new(ApiError::Unauthorized, &id));
    }
    // Check exact Path numeric tokens before a typed-body hash can match a
    // cached request. A rounded fraction must never reuse a valid old response.
    if let Some(path) = state.path_content.get(&body.level_ref) {
        path.check_board_tokens(&raw_board)
            .map_err(|e| Failure::new(ApiError::Validation(e.to_string()), &id))?;
    }
    let body_hash = blake3::hash(
        &serde_json::to_vec(&body).map_err(|_| Failure::new(ApiError::Internal, &id))?,
    )
    .as_bytes()
    .to_vec();
    if let (Some(key), Some(actor)) = (&request_key, &actor) {
        let row=sqlx::query("SELECT body_hash,response_status,response_body FROM run_idempotency WHERE user_id=$1 AND request_key=$2").bind(actor.user_id).bind(key).fetch_optional(pool).await.map_err(|_|Failure::new(ApiError::NotReady,&id))?;
        if let Some(response) = replay(row, &body_hash, &id)? {
            return Ok(response);
        }
    }
    let meta = http::meta(&state, &headers, peer);
    let subject = actor
        .as_ref()
        .map(|actor| actor.user_id.as_bytes().to_vec())
        .unwrap_or_else(|| auth.ip_hash(&meta.ip));
    auth.rate_limit("runs", &subject, 60, 3600)
        .await
        .map_err(|error| Failure::auth(error, &id))?;
    if matches!(body.mode, models::RunMode::Ranked | models::RunMode::Duel) && actor.is_none() {
        return Err(Failure::new(ApiError::Unauthorized, &id));
    }
    if body.hint_tier > 3
        || body.duration_ms > 7 * 86400 * 1000
        || body.edit_log.as_ref().is_some_and(|log| {
            log.len() > 10000
                || log
                    .iter()
                    .any(|entry| entry.at_ms > body.duration_ms || entry.kind.len() > 64)
        })
    {
        return Err(Failure::new(
            ApiError::Validation("Run metadata is invalid.".into()),
            &id,
        ));
    }
    let duel = if matches!(body.mode, models::RunMode::Duel) {
        Some(super::duels::run::context(&state, actor.as_ref().unwrap().user_id, &body, &id).await?)
    } else {
        None
    };
    let (built, daily) = if let Some(duel) = &duel {
        (duel.built.clone(), None)
    } else {
        resolve_level(&state, pack, &body.level_ref, &id).await?
    };
    if matches!(body.mode, models::RunMode::Daily) && daily.is_none() {
        return Err(Failure::new(
            ApiError::Validation("Daily mode requires a daily level.".into()),
            &id,
        ));
    }
    let fixed_seed = !matches!(body.mode, models::RunMode::Practice);
    if fixed_seed && body.seed != built.spec.seed {
        return Err(Failure::new(
            ApiError::Validation("This level requires its fixed seed.".into()),
            &id,
        ));
    }
    let path_content = if matches!(built.spec.lab, Some(cogore_content::LabSpec::Path { .. })) {
        Some(
            state
                .path_content
                .get(&built.spec.id)
                .cloned()
                .ok_or_else(|| Failure::new(ApiError::NotConfigured, &id))?,
        )
    } else {
        None
    };
    let pack = path_content
        .as_ref()
        .map(|path| Arc::clone(&path.core))
        .unwrap_or_else(|| Arc::clone(pack));
    let price = pack
        .prices
        .get(&built.spec.price_table)
        .ok_or_else(|| Failure::new(ApiError::NotConfigured, &id))?;
    let simulator = Simulator::new(
        pack.catalog.clone(),
        pack.protocols.clone(),
        pack.network.clone(),
        price.clone(),
    );
    if path_content.is_none() && body.path_selection.is_some() {
        return Err(Failure::new(
            ApiError::Validation("Path controls require a configured Path level.".into()),
            &id,
        ));
    }
    let board_hash = if let Some(path) = &path_content {
        path.board_hash(&body.board)
            .map_err(|error| Failure::new(ApiError::Validation(error.to_string()), &id))?
    } else {
        let canonical = cogore_content::board::canonical_json(&body.board, &pack.catalog)
            .map_err(|error| Failure::new(ApiError::Validation(error.to_string()), &id))?;
        blake3::hash(canonical.as_bytes()).to_hex().to_string()
    };
    let options = SimOptions {
        sandbox: false,
        edits: body.edits,
        hint_tier: body.hint_tier,
        timeline: false,
        visual: false,
        ..Default::default()
    };
    let input = SimInput {
        level: built.spec.clone(),
        board: body.board.clone(),
        seed: body.seed,
        options,
        answer: body.answer.clone(),
        checkpoints: body.checkpoints.clone(),
        lab: body.lab.clone(),
        par: Some(built.par),
    };
    let path_selection = body.path_selection.clone();
    let claimed = body.client_report.clone();
    let permit = state
        .simulations
        .clone()
        .try_acquire_owned()
        .map_err(|_| Failure::new(ApiError::RateLimited, &id))?;
    let verdict = tokio::task::spawn_blocking(move || {
        let _permit = permit;
        if let Some(path) = path_content {
            path.verify(&input, &claimed, path_selection.as_ref(), Some(&raw_board))
        } else {
            simulator.verify(&input, &claimed)
        }
    })
    .await
    .map_err(|_| Failure::new(ApiError::Internal, &id))?
    .map_err(|error| {
        Failure::new(
            match error {
                cogore_sim::SimError::Unsupported(_) => ApiError::NotImplemented,
                cogore_sim::SimError::Invalid(reason) => ApiError::Validation(reason),
            },
            &id,
        )
    })?;
    let verified = verdict.differences.is_empty();
    let report = &verdict.report;
    let now = state.clock.now();
    let run_id = Uuid::now_v7();
    let board_bytes =
        serde_json::to_vec(&body.board).map_err(|_| Failure::new(ApiError::Internal, &id))?;
    let board_key = if board_bytes.len() > 8192 {
        if state.private_storage.is_none() {
            return Err(Failure::new(ApiError::NotConfigured, &id));
        }
        let key = format!(
            "runs/{}/{:02}/{run_id}.json.zst",
            now.year(),
            u8::from(now.month())
        );
        // A durable guard removes an upload if the run transaction does not commit.
        sqlx::query("INSERT INTO jobs(id,kind,payload,run_at,dedupe_key) VALUES($1,'storage.delete_unclaimed',$2,$3,$4)")
            .bind(Uuid::now_v7()).bind(serde_json::json!({"bucket":"private","key":key})).bind(now+time::Duration::hours(1)).bind(format!("run.upload:{run_id}")).execute(pool).await.map_err(|_|Failure::new(ApiError::NotReady,&id))?;
        Some(key)
    } else {
        None
    };
    let mut tx = pool
        .begin()
        .await
        .map_err(|_| Failure::new(ApiError::NotReady, &id))?;
    if let (Some(key), Some(actor)) = (&request_key, &actor) {
        let lock = blake3::hash(format!("{}:{key}", actor.user_id).as_bytes());
        let lock = i64::from_be_bytes(lock.as_bytes()[..8].try_into().expect("hash has 32 bytes"));
        sqlx::query("SELECT pg_advisory_xact_lock($1)")
            .bind(lock)
            .execute(&mut *tx)
            .await
            .map_err(|_| Failure::new(ApiError::NotReady, &id))?;
        let row=sqlx::query("SELECT body_hash,response_status,response_body FROM run_idempotency WHERE user_id=$1 AND request_key=$2").bind(actor.user_id).bind(key).fetch_optional(&mut *tx).await.map_err(|_|Failure::new(ApiError::NotReady,&id))?;
        if let Some(response) = replay(row, &body_hash, &id)? {
            return Ok(response);
        }
    }
    // The close worker takes this row exclusively. Acquire it before the
    // account lock so deletion checks never create an account/date lock cycle.
    if let Some((n, date)) = daily {
        let row =
            sqlx::query("SELECT date,status,level_spec FROM daily_levels WHERE n=$1 FOR SHARE")
                .bind(n)
                .fetch_optional(&mut *tx)
                .await
                .map_err(|_| Failure::new(ApiError::NotReady, &id))?
                .ok_or_else(|| Failure::new(ApiError::NotFound, &id))?;
        let locked_level: cogore_content::LevelSpec = serde_json::from_value(row.get("level_spec"))
            .map_err(|_| Failure::new(ApiError::Internal, &id))?;
        if row.get::<time::Date, _>("date") != date
            || !matches!(row.get::<&str, _>("status"), "ready" | "published")
            || serde_json::to_value(locked_level).unwrap()
                != serde_json::to_value(&built.spec).unwrap()
        {
            return Err(Failure::new(ApiError::NotFound, &id));
        }
    }
    if let Some(actor) = &actor {
        sqlx::query("SELECT id FROM users WHERE id=$1 FOR NO KEY UPDATE")
            .bind(actor.user_id)
            .execute(&mut *tx)
            .await
            .map_err(|_| Failure::new(ApiError::NotReady, &id))?;
    }
    if let Some(duel) = &duel {
        super::duels::run::commit(
            &mut tx,
            duel,
            actor.as_ref().unwrap().user_id,
            state.clock.now(),
            &id,
        )
        .await?;
    }
    // A request can cross UTC midnight while it waits for either row lock.
    let now = state.clock.now();
    let mut mode = match body.mode {
        models::RunMode::Practice => "practice",
        models::RunMode::Ranked => "ranked",
        models::RunMode::Daily => "daily",
        models::RunMode::Duel => "duel",
        models::RunMode::Challenge => {
            return Err(Failure::new(
                ApiError::Validation("Challenge input requires its own verifier.".into()),
                &id,
            ));
        }
    };
    let mut practice_reason = None;
    let daily_ranked = if let (Some((n, date)), Some(actor)) = (daily, &actor) {
        let already: bool = sqlx::query_scalar(
            "SELECT EXISTS(SELECT 1 FROM daily_results WHERE n=$1 AND user_id=$2)",
        )
        .bind(n)
        .bind(actor.user_id)
        .fetch_one(&mut *tx)
        .await
        .map_err(|_| Failure::new(ApiError::NotReady, &id))?;
        let requested = matches!(body.mode, models::RunMode::Daily) && verified && report.pass;
        // RET-15: a Daily pass that arrives after 00:00 UTC of the next day is practice.
        if requested && date != now.date() {
            practice_reason = Some(models::PracticeReason::DayEnded);
        } else if requested && already {
            practice_reason = Some(models::PracticeReason::AlreadyRanked);
        }
        requested && date == now.date() && !already
    } else {
        false
    };
    if mode == "daily" && !daily_ranked {
        mode = "practice";
    }
    if let Some(key) = &board_key {
        let compressed = tokio::task::spawn_blocking(move || {
            zstd::stream::encode_all(board_bytes.as_slice(), 3)
        })
        .await
        .map_err(|_| Failure::new(ApiError::Internal, &id))?
        .map_err(|_| Failure::new(ApiError::Internal, &id))?;
        state
            .private_storage
            .as_ref()
            .expect("storage was checked")
            .put(&ObjectPath::from(key.clone()), compressed.into())
            .await
            .map_err(|_| Failure::new(ApiError::NotReady, &id))?;
    }
    let inline_board = board_key
        .is_none()
        .then(|| serde_json::to_value(&body.board).expect("board serializes"));
    sqlx::query("INSERT INTO runs(id,user_id,level_ref,mode,board_hash,board,seed,sim_version,report,client_report,score,verified,duration_ms,edit_log,answer,checkpoints,lab,hint_tier,created_at,board_key,content_version) VALUES($1,$2,$3,$4,$5,$6,$7,$8,$9,$10,$11,$12,$13,$14,$15,$16,$17,$18,$19,$20,$21)")
        .bind(run_id).bind(actor.as_ref().map(|actor|actor.user_id)).bind(&body.level_ref).bind(mode).bind(&board_hash).bind(inline_board).bind(body.seed.to_string()).bind(&report.sim_version).bind(serde_json::to_value(report).unwrap()).bind(serde_json::to_value(&body.client_report).unwrap()).bind(report.composite_score as i32).bind(verified).bind(body.duration_ms as i64).bind(serde_json::to_value(&body.edit_log).unwrap()).bind(serde_json::to_value(&body.answer).unwrap()).bind(serde_json::to_value(&body.checkpoints).unwrap()).bind(serde_json::to_value(&body.lab).unwrap()).bind(body.hint_tier as i16).bind(now).bind(&board_key).bind(Some(&pack.content_version)).execute(&mut *tx).await.map_err(|_|Failure::new(ApiError::NotReady,&id))?;
    if let Some(selection) = &body.path_selection {
        let selection =
            serde_json::to_value(selection).map_err(|_| Failure::new(ApiError::Internal, &id))?;
        sqlx::query("INSERT INTO run_path_inputs(run_id,selection) VALUES($1,$2)")
            .bind(run_id)
            .bind(selection)
            .execute(&mut *tx)
            .await
            .map_err(|_| Failure::new(ApiError::NotReady, &id))?;
    }

    if let Some(duel) = &duel {
        sqlx::query("UPDATE runs SET duel_id=$2 WHERE id=$1")
            .bind(run_id)
            .bind(duel.duel)
            .execute(&mut *tx)
            .await
            .map_err(|_| Failure::new(ApiError::NotReady, &id))?;
        if verified {
            sqlx::query("UPDATE duel_players SET practice_report=$3,report_hash=$4 WHERE duel_id=$1 AND user_id=$2").bind(duel.duel).bind(actor.as_ref().unwrap().user_id).bind(serde_json::to_value(report).unwrap()).bind(&board_hash).execute(&mut *tx).await.map_err(|_|Failure::new(ApiError::NotReady,&id))?;
            sqlx::query("INSERT INTO duel_meters(duel_id,user_id,received_at,through_seq,report) VALUES($1,$2,$3,$4,$5)").bind(duel.duel).bind(actor.as_ref().unwrap().user_id).bind(now).bind(duel.last_seq).bind(serde_json::to_value(report).unwrap()).execute(&mut *tx).await.map_err(|_|Failure::new(ApiError::NotReady,&id))?;
        }
    }
    let mut first_pass = false;
    if verified
        && duel.is_none()
        && let Some(actor) = &actor
    {
        save_progress(&mut tx, actor.user_id, &body.level_ref, report, now, &id).await?;
        super::learning::record_concepts(
            &mut tx,
            actor.user_id,
            &built.spec.concepts,
            report.pass,
            now,
            &id,
        )
        .await?;
        if report.pass && body.seed == built.spec.seed {
            let previous=sqlx::query("SELECT b.cost,b.p99,b.parts,b.stars,b.best_run_id,r.report AS best_report FROM verified_level_bests b JOIN runs r ON r.id=b.best_run_id WHERE b.user_id=$1 AND b.level_ref=$2").bind(actor.user_id).bind(&body.level_ref).fetch_optional(&mut *tx).await.map_err(|_|Failure::new(ApiError::NotReady,&id))?;
            first_pass = previous.is_none();
            let old_stars = previous
                .as_ref()
                .map(|row| row.get::<i16, _>("stars") as u8)
                .unwrap_or(0);
            let reward = if daily.is_some() {
                0
            } else if old_stars == 0 {
                50 * i64::from(built.spec.difficulty)
                    + 25 * i64::from(report.stars.saturating_sub(1))
            } else {
                25 * i64::from(report.stars.saturating_sub(old_stars))
            };
            sqlx::query("UPDATE users SET xp=xp+$1 WHERE id=$2")
                .bind(reward)
                .bind(actor.user_id)
                .execute(&mut *tx)
                .await
                .map_err(|_| Failure::new(ApiError::NotReady, &id))?;
            for (metric, new) in [
                ("cost", report.cost_usd_month),
                ("p99", report.p99_ms),
                ("parts", f64::from(report.parts)),
            ] {
                let old = previous.as_ref().map(|row| {
                    if metric == "parts" {
                        f64::from(row.get::<i32, _>(metric))
                    } else {
                        row.get::<f64, _>(metric)
                    }
                });
                if old.is_none_or(|old| new < old) {
                    if let Some(old) = old {
                        sqlx::query("UPDATE level_stats SET count=count-1 WHERE level_ref=$1 AND metric=$2 AND bucket=$3").bind(&body.level_ref).bind(metric).bind(bucket(metric,old)).execute(&mut *tx).await.map_err(|_|Failure::new(ApiError::NotReady,&id))?;
                    }
                    sqlx::query("INSERT INTO level_stats(level_ref,metric,bucket,count) VALUES($1,$2,$3,1) ON CONFLICT(level_ref,metric,bucket) DO UPDATE SET count=level_stats.count+1").bind(&body.level_ref).bind(metric).bind(bucket(metric,new)).execute(&mut *tx).await.map_err(|_|Failure::new(ApiError::NotReady,&id))?;
                }
            }
            let best_run_id = if let Some(previous) = &previous {
                let best: cogore_sim::TestReport =
                    serde_json::from_value(previous.get("best_report"))
                        .map_err(|_| Failure::new(ApiError::Internal, &id))?;
                if (report.cost_usd_month, report.p99_ms, report.parts)
                    < (best.cost_usd_month, best.p99_ms, best.parts)
                {
                    run_id
                } else {
                    previous.get("best_run_id")
                }
            } else {
                run_id
            };
            sqlx::query("INSERT INTO verified_level_bests(user_id,level_ref,cost,p99,parts,stars,best_run_id,updated_at) VALUES($1,$2,$3,$4,$5,$6,$7,$8) ON CONFLICT(user_id,level_ref) DO UPDATE SET cost=LEAST(verified_level_bests.cost,EXCLUDED.cost),p99=LEAST(verified_level_bests.p99,EXCLUDED.p99),parts=LEAST(verified_level_bests.parts,EXCLUDED.parts),stars=GREATEST(verified_level_bests.stars,EXCLUDED.stars),best_run_id=EXCLUDED.best_run_id,updated_at=EXCLUDED.updated_at")
                .bind(actor.user_id).bind(&body.level_ref).bind(report.cost_usd_month).bind(report.p99_ms).bind(report.parts as i32).bind(report.stars as i16).bind(best_run_id).bind(now).execute(&mut *tx).await.map_err(|_|Failure::new(ApiError::NotReady,&id))?;
            if daily.is_none() && report.stars == 3 && old_stars < 3 {
                super::marks::world(&mut tx, actor.user_id, &body.level_ref, run_id, now, &id)
                    .await?;
            }
        }
        if daily_ranked && let Some((n, _)) = daily {
            let streak = save_daily_streak(&mut tx, actor.user_id, now.date(), &id).await?;
            sqlx::query("UPDATE users SET xp=xp+$1 WHERE id=$2")
                .bind(100_i64)
                .bind(actor.user_id)
                .execute(&mut *tx)
                .await
                .map_err(|_| Failure::new(ApiError::NotReady, &id))?;
            sqlx::query("INSERT INTO daily_results(n,user_id,run_id,score,created_at) VALUES($1,$2,$3,$4,$5)").bind(n).bind(actor.user_id).bind(run_id).bind(report.composite_score as i32).bind(now).execute(&mut *tx).await.map_err(|_|Failure::new(ApiError::NotReady,&id))?;
            if streak == 30 {
                cogore_db::marks::award(&mut tx, actor.user_id, cogore_db::marks::Kind::Streak, now,
                    serde_json::json!({"rule":1,"n":n,"runId":run_id,"streak":streak,"source":"first_ranked_daily_passes_with_freezes"}))
                    .await.map_err(|_| Failure::new(ApiError::NotReady, &id))?;
            }
        }
    }
    if verified
        && duel.is_none()
        && let Some(actor) = &actor
    {
        super::learning::update_revision(&state, &mut tx, actor.user_id, &id).await?;
    }
    if verified && let Some(actor) = &actor {
        cogore_auth::notice_delivery::refresh(&mut tx, actor.user_id, state.clock.now())
            .await
            .map_err(|_| Failure::new(ApiError::NotReady, &id))?;
    }
    let (status, response_body) = if verified {
        let percentiles =
            percentiles(&mut tx, &body.level_ref, report, actor.is_none(), &id).await?;
        let rank = if daily_ranked && let Some((n, _)) = daily {
            // RET-08: equal scores share a rank.
            Some(
                sqlx::query_scalar::<_, i64>(
                    "SELECT count(*)+1 FROM daily_results WHERE n=$1 AND score>$2",
                )
                .bind(n)
                .bind(report.composite_score as i32)
                .fetch_one(&mut *tx)
                .await
                .map_err(|_| Failure::new(ApiError::NotReady, &id))? as u32,
            )
        } else {
            None
        };
        let response = models::RunResponse {
            path_selection: body.path_selection.clone(),
            id: run_id.to_string(),
            stars: report.stars,
            report: verdict.report,
            verified,
            rank,
            percentiles,
            board_hash,
            practice_reason,
        };
        (
            201_i16,
            serde_json::to_value(response).map_err(|_| Failure::new(ApiError::Internal, &id))?,
        )
    } else {
        (
            409_i16,
            serde_json::to_value(ApiError::VerifyMismatch.problem(&id.0))
                .expect("problem serializes"),
        )
    };
    if let (Some(key), Some(actor)) = (&request_key, &actor) {
        sqlx::query("INSERT INTO run_idempotency(user_id,request_key,body_hash,response_status,response_body,created_at) VALUES($1,$2,$3,$4,$5,$6)")
            .bind(actor.user_id).bind(key).bind(body_hash).bind(status).bind(&response_body).bind(now).execute(&mut *tx).await.map_err(|_|Failure::new(ApiError::NotReady,&id))?;
    }
    cogore_db::notice_history::finalize(&mut tx, state.clock.now())
        .await
        .map_err(|_| Failure::new(ApiError::NotReady, &id))?;
    tx.commit()
        .await
        .map_err(|_| Failure::new(ApiError::NotReady, &id))?;
    if first_pass {
        state.count(http::visits::Event::LevelPassed, &headers, peer);
    }
    Ok(completed_response(status, response_body))
}

fn replay(
    row: Option<sqlx::postgres::PgRow>,
    hash: &[u8],
    id: &RequestId,
) -> Result<Option<Response>, Failure> {
    let Some(row) = row else { return Ok(None) };
    if row.get::<Vec<u8>, _>("body_hash") != hash {
        return Err(Failure::new(ApiError::IdempotencyConflict, id));
    }
    Ok(Some(completed_response(
        row.get("response_status"),
        row.get("response_body"),
    )))
}
fn completed_response(status: i16, body: serde_json::Value) -> Response {
    let mut response = (
        StatusCode::from_u16(status as u16).expect("stored response status is valid"),
        Json(body),
    )
        .into_response();
    if status >= 400 {
        response.headers_mut().insert(
            header::CONTENT_TYPE,
            HeaderValue::from_static("application/problem+json"),
        );
    }
    response
}

pub(crate) async fn resolve_level(
    state: &AppState,
    pack: &CorePack,
    level_ref: &str,
    id: &RequestId,
) -> Result<(BuiltLevel, Option<(i32, time::Date)>), Failure> {
    if let Some(value) = level_ref.strip_prefix("daily:") {
        let n = value.parse::<i32>().map_err(|_| {
            Failure::new(ApiError::Validation("Daily number is invalid.".into()), id)
        })?;
        let row = sqlx::query(
            "SELECT date,level_spec,gen_meta FROM daily_levels WHERE n=$1 AND (status='published' OR (status='ready' AND date=$2)) AND date<=$2",
        )
        .bind(n)
        .bind(state.clock.now().date())
        .fetch_optional(state.pool.as_ref().expect("pool exists"))
        .await
        .map_err(|_| Failure::new(ApiError::NotReady, id))?
        .ok_or_else(|| Failure::new(ApiError::NotFound, id))?;
        let spec = serde_json::from_value(row.get("level_spec"))
            .map_err(|_| Failure::new(ApiError::Internal, id))?;
        let meta: serde_json::Value = row.get("gen_meta");
        let par = serde_json::from_value(
            meta.get("par")
                .cloned()
                .ok_or_else(|| Failure::new(ApiError::NotReady, id))?,
        )
        .map_err(|_| Failure::new(ApiError::Internal, id))?;
        Ok((
            BuiltLevel {
                spec,
                par,
                boards: Default::default(),
            },
            Some((n, row.get("date"))),
        ))
    } else {
        pack.levels
            .get(level_ref)
            .or_else(|| {
                state
                    .path_content
                    .get(level_ref)
                    .and_then(|path| path.core.levels.get(level_ref))
            })
            .cloned()
            .map(|level| (level, None))
            .ok_or_else(|| Failure::new(ApiError::NotFound, id))
    }
}

async fn save_progress(
    tx: &mut sqlx::Transaction<'_, sqlx::Postgres>,
    user: Uuid,
    level: &str,
    report: &cogore_sim::TestReport,
    now: time::OffsetDateTime,
    id: &RequestId,
) -> Result<(), Failure> {
    let value = serde_json::to_value(report).unwrap();
    sqlx::query("INSERT INTO progress(user_id,level_ref,best_report,stars,best_cost,best_p99,best_parts,attempts,first_pass_at,updated_at,verified) VALUES($1,$2,$3,$4,$5,$6,$7,1,$8,$9,true) ON CONFLICT(user_id,level_ref) DO UPDATE SET best_report=EXCLUDED.best_report,stars=EXCLUDED.stars,best_cost=EXCLUDED.best_cost,best_p99=EXCLUDED.best_p99,best_parts=EXCLUDED.best_parts,first_pass_at=COALESCE(progress.first_pass_at,EXCLUDED.first_pass_at),updated_at=EXCLUDED.updated_at,verified=true WHERE (EXCLUDED.stars,-EXCLUDED.best_cost,-EXCLUDED.best_p99,-EXCLUDED.best_parts)>=(progress.stars,-progress.best_cost,-progress.best_p99,-progress.best_parts)")
        .bind(user).bind(level).bind(value).bind(report.stars as i16).bind(report.cost_usd_month).bind(report.p99_ms).bind(report.parts as i32).bind(report.pass.then_some(now)).bind(now).execute(&mut **tx).await.map_err(|_|Failure::new(ApiError::NotReady,id))?;
    // Run count is derived from stored verified submissions; guest attempts remain private.
    sqlx::query("UPDATE progress SET attempts=GREATEST(attempts,(SELECT count(*)::integer FROM runs WHERE user_id=$1 AND level_ref=$2 AND verified)),updated_at=$3 WHERE user_id=$1 AND level_ref=$2").bind(user).bind(level).bind(now).execute(&mut **tx).await.map_err(|_|Failure::new(ApiError::NotReady,id))?;
    Ok(())
}
fn bucket(metric: &str, value: f64) -> i32 {
    if metric == "parts" {
        value as i32
    } else if value <= 0.0 {
        -100
    } else {
        value.log2().floor().clamp(-99.0, 100.0) as i32
    }
}
pub(crate) async fn percentiles(
    pool: &mut sqlx::PgConnection,
    level: &str,
    report: &cogore_sim::TestReport,
    estimated: bool,
    id: &RequestId,
) -> Result<models::Percentiles, Failure> {
    let row=sqlx::query("SELECT count(*) AS total,count(*) FILTER(WHERE cost>=$2) AS cost,count(*) FILTER(WHERE p99>=$3) AS p99,count(*) FILTER(WHERE parts>=$4) AS parts FROM verified_level_bests WHERE level_ref=$1").bind(level).bind(report.cost_usd_month).bind(report.p99_ms).bind(report.parts as i32).fetch_one(pool).await.map_err(|_|Failure::new(ApiError::NotReady,id))?;
    let total = row.get::<i64, _>("total") as f64;
    let percent =
        |metric: &str| (total > 0.0).then(|| row.get::<i64, _>(metric) as f64 / total * 100.0);
    Ok(models::Percentiles {
        cost: percent("cost"),
        p99: percent("p99"),
        parts: percent("parts"),
        estimated,
    })
}

pub async fn histograms(
    State(state): State<AppState>,
    Extension(id): Extension<RequestId>,
    Path(level): Path<String>,
) -> Result<Response, Failure> {
    let pool = state
        .pool
        .as_ref()
        .ok_or_else(|| Failure::new(ApiError::NotReady, &id))?;
    let rows=sqlx::query("SELECT metric,bucket,count FROM level_stats WHERE level_ref=$1 AND count>0 ORDER BY bucket").bind(&level).fetch_all(pool).await.map_err(|_|Failure::new(ApiError::NotReady,&id))?;
    let mut result = models::Histograms {
        level_ref: level,
        cost: vec![],
        p99: vec![],
        parts: vec![],
        updated_at: http::time(state.clock.now()),
    };
    for row in rows {
        let metric: &str = row.get("metric");
        let bin: i32 = row.get("bucket");
        let (lower, upper) = if metric == "parts" {
            (f64::from(bin), f64::from(bin + 1))
        } else if bin == -100 {
            (0.0, 0.0)
        } else {
            (2_f64.powi(bin), 2_f64.powi(bin + 1))
        };
        let bucket = models::HistogramBucket {
            lower,
            upper,
            count: row.get::<i64, _>("count") as u64,
        };
        match metric {
            "cost" => result.cost.push(bucket),
            "p99" => result.p99.push(bucket),
            _ => result.parts.push(bucket),
        }
    }
    let mut response = Json(result).into_response();
    response.headers_mut().insert(
        header::CACHE_CONTROL,
        HeaderValue::from_static("public, max-age=600"),
    );
    Ok(response)
}

pub async fn top_designs(
    State(state): State<AppState>,
    Extension(id): Extension<RequestId>,
    headers: HeaderMap,
    Path(level): Path<String>,
    http::ApiQuery(page): http::ApiQuery<http::PageQuery>,
) -> Result<Json<models::TopDesigns>, Failure> {
    let actor = http::session(&state, &headers, &id).await?;
    let pool = state.pool.as_ref().expect("pool exists");
    let pack = state
        .content
        .as_ref()
        .ok_or_else(|| Failure::new(ApiError::NotConfigured, &id))?;
    let pack = state
        .path_content
        .get(&level)
        .map(|path| &path.core)
        .unwrap_or(pack);
    let built = pack
        .levels
        .get(&level)
        .ok_or_else(|| Failure::new(ApiError::NotFound, &id))?;
    let passed: bool = sqlx::query_scalar("SELECT EXISTS(SELECT 1 FROM campaign_run_results($1,$2,$3,$4) c JOIN runs r ON r.id=c.run_id WHERE r.user_id=$5)")
        .bind(&level).bind(built.spec.seed.to_string()).bind(&pack.sim_version).bind(&pack.content_version).bind(actor.user_id).fetch_one(pool).await.map_err(|_|Failure::new(ApiError::NotReady,&id))?;
    if !passed {
        return Err(Failure::new(ApiError::Forbidden, &id));
    }
    let offset = page.offset(&id)?;
    let rows=sqlx::query("WITH current_results AS (SELECT r.id,r.user_id,r.board,r.board_key,r.board_hash,r.created_at,c.report FROM campaign_run_results($1,$2,$3,$4) c JOIN runs r ON r.id=c.run_id), best AS (SELECT DISTINCT ON(user_id) * FROM current_results WHERE user_id IS NOT NULL ORDER BY user_id,(report->>'compositeScore')::float8 DESC,created_at,id) SELECT r.id,r.board,r.board_key,r.report,(SELECT count(DISTINCT x.user_id) FROM current_results x WHERE x.board_hash=r.board_hash) AS identical FROM best r JOIN users u ON u.id=r.user_id WHERE u.show_on_leaderboards AND u.deleted_at IS NULL AND (u.banned_until IS NULL OR u.banned_until<=$5) ORDER BY (r.report->>'costUsdMonth')::float8,(r.report->>'p99Ms')::float8,(r.report->>'parts')::int,r.created_at,r.id LIMIT 21 OFFSET $6")
        .bind(&level).bind(built.spec.seed.to_string()).bind(&pack.sim_version).bind(&pack.content_version).bind(state.clock.now()).bind(offset).fetch_all(pool).await.map_err(|_|Failure::new(ApiError::NotReady,&id))?;
    let has_more = rows.len() > 20;
    let mut items = Vec::new();
    for row in rows.iter().take(20) {
        items.push(models::TopDesign {
            run_id: row.get::<Uuid, _>("id").to_string(),
            board: load_board(&state, row.get("board"), row.get("board_key"), &id).await?,
            report: serde_json::from_value(row.get("report"))
                .map_err(|_| Failure::new(ApiError::Internal, &id))?,
            identical_players: row.get::<i64, _>("identical") as u32,
        });
    }
    Ok(Json(models::TopDesigns {
        items,
        next_cursor: has_more.then(|| (offset + 20).to_string()),
    }))
}

async fn save_daily_streak(
    tx: &mut sqlx::Transaction<'_, sqlx::Postgres>,
    user: Uuid,
    date: time::Date,
    id: &RequestId,
) -> Result<u32, Failure> {
    let previous=sqlx::query("SELECT current_streak,last_pass_date,freezes FROM daily_streaks WHERE user_id=$1 FOR UPDATE").bind(user).fetch_optional(&mut **tx).await.map_err(|_|Failure::new(ApiError::NotReady,id))?;
    // RET-02: keep the number of freezes that covered the gap before this pass.
    let (streak, freezes, gap_freezes) = if let Some(row) = previous {
        let last: Option<time::Date> = row.get("last_pass_date");
        let old: i32 = row.get("current_streak");
        let freezes: i16 = row.get("freezes");
        let missed = last
            .map(|last| (date - last).whole_days() - 1)
            .unwrap_or(i64::MAX);
        if missed < 0 {
            return Ok(old as u32);
        }
        if missed <= i64::from(freezes) {
            (old + 1, freezes - missed as i16, missed as i16)
        } else {
            (1, freezes, 0)
        }
    } else {
        (1, 0, 0)
    };
    let freezes = (freezes + i16::from(streak % 7 == 0)).min(2);
    sqlx::query("INSERT INTO daily_streaks(user_id,current_streak,best_streak,last_pass_date,freezes,last_gap_freezes) VALUES($1,$2,$2,$3,$4,$5) ON CONFLICT(user_id) DO UPDATE SET current_streak=EXCLUDED.current_streak,best_streak=GREATEST(daily_streaks.best_streak,EXCLUDED.current_streak),last_pass_date=EXCLUDED.last_pass_date,freezes=EXCLUDED.freezes,last_gap_freezes=EXCLUDED.last_gap_freezes")
        .bind(user).bind(streak).bind(date).bind(freezes).bind(gap_freezes).execute(&mut **tx).await.map_err(|_|Failure::new(ApiError::NotReady,id))?;
    Ok(streak as u32)
}

pub(crate) async fn load_board(
    state: &AppState,
    inline: Option<serde_json::Value>,
    key: Option<String>,
    id: &RequestId,
) -> Result<cogore_content::BoardSnapshot, Failure> {
    if let Some(board) = inline {
        return serde_json::from_value(board).map_err(|_| Failure::new(ApiError::Internal, id));
    }
    let key = key.ok_or_else(|| Failure::new(ApiError::Internal, id))?;
    let store = state
        .private_storage
        .as_ref()
        .ok_or_else(|| Failure::new(ApiError::NotConfigured, id))?;
    let object = store
        .get(&ObjectPath::from(key))
        .await
        .map_err(|_| Failure::new(ApiError::NotReady, id))?;
    if object.meta.size > 512 * 1024 {
        return Err(Failure::new(ApiError::Internal, id));
    }
    let bytes = object
        .bytes()
        .await
        .map_err(|_| Failure::new(ApiError::NotReady, id))?;
    tokio::task::spawn_blocking(move || {
        use std::io::Read;
        let decoder = zstd::stream::read::Decoder::new(bytes.as_ref()).map_err(|_| ())?;
        let mut json = Vec::new();
        decoder
            .take(256 * 1024 + 1)
            .read_to_end(&mut json)
            .map_err(|_| ())?;
        if json.len() > 256 * 1024 {
            return Err(());
        }
        serde_json::from_slice(&json).map_err(|_| ())
    })
    .await
    .map_err(|_| Failure::new(ApiError::Internal, id))?
    .map_err(|_| Failure::new(ApiError::Internal, id))
}
