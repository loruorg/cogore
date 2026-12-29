use super::*;

pub async fn replay(
    State(state): State<AppState>,
    Extension(id): Extension<RequestId>,
    headers: HeaderMap,
    Path(duel): Path<String>,
) -> Result<Json<DuelReplay>, Failure> {
    let actor = http::session(&state, &headers, &id).await?;
    let duel = Uuid::parse_str(&duel).map_err(|_| Failure::new(ApiError::NotFound, &id))?;
    let view = load(&state, duel, actor.user_id, &id).await?;
    if !matches!(view.status, DuelStatus::Finished) {
        return Err(Failure::new(
            ApiError::Validation("The duel replay opens after the result.".into()),
            &id,
        ));
    }
    let seed: String = sqlx::query_scalar("SELECT seed FROM duels WHERE id=$1")
        .bind(duel)
        .fetch_one(pool(&state, &id)?)
        .await
        .map_err(|e| db(e, &id))?;
    let rows =
        sqlx::query("SELECT user_id,run_id FROM duel_players WHERE duel_id=$1 ORDER BY user_id")
            .bind(duel)
            .fetch_all(pool(&state, &id)?)
            .await
            .map_err(|e| db(e, &id))?;
    let mut players = vec![];
    for row in rows {
        players.push(PlayerReplay {
            user_id: row.get::<Uuid, _>("user_id").to_string(),
            replay: read(&state, row.get("run_id"), &id).await?,
        });
    }
    Ok(Json(DuelReplay {
        duel_id: duel.to_string(),
        burn_in_seed: seed
            .parse()
            .map_err(|_| Failure::new(ApiError::Internal, &id))?,
        players,
    }))
}
pub async fn ghost(
    State(state): State<AppState>,
    Extension(id): Extension<RequestId>,
    headers: HeaderMap,
    Path(run): Path<String>,
) -> Result<Response, Failure> {
    let run = Uuid::parse_str(&run).map_err(|_| Failure::new(ApiError::NotFound, &id))?;
    if super::super::runs::is_challenge(&state, run, &id).await? {
        return Ok(super::super::challenges::replay(&state, &id, &headers, run, true).await);
    }
    let user = if http::cookie(&headers).is_some() {
        Some(http::session(&state, &headers, &id).await?.user_id)
    } else {
        None
    };
    super::super::shares::full_run_access(&state, run, user, &id).await?;
    Ok(Json(read(&state, run, &id).await?).into_response())
}
async fn read(state: &AppState, run: Uuid, id: &RequestId) -> Result<GhostReplay, Failure> {
    let row=sqlx::query("SELECT r.*,p.initial_update,p.ghost_run_id,p.invalid_reason,d.started_at,d.ends_at,d.status AS duel_status,d.mode AS duel_mode,COALESCE(d.content_version,r.content_version) AS replay_content_version FROM runs r LEFT JOIN duel_players p ON p.duel_id=r.duel_id AND p.user_id=r.user_id LEFT JOIN duels d ON d.id=r.duel_id WHERE r.id=$1").bind(run).fetch_optional(pool(state,id)?).await.map_err(|e|db(e,id))?.ok_or_else(||Failure::new(ApiError::NotFound,id))?;
    let duel: Option<Uuid> = row.get("duel_id");
    if duel.is_some() && row.get::<Option<&str>, _>("duel_status") != Some("finished") {
        return Err(Failure::new(
            ApiError::Validation("The duel replay opens after the result.".into()),
            id,
        ));
    }
    let duration = row.get::<i64, _>("duration_ms").max(0) as u64;
    let board =
        super::super::runs::load_board(state, row.get("board"), row.get("board_key"), id).await?;
    let mut frames = vec![];
    let mut frame_bytes = 0;
    if let Some(duel) = duel {
        let user: Uuid = row.get("user_id");
        let mut doc = cogore_sync::document::decode(&row.get::<Vec<u8>, _>("initial_update"))
            .map_err(|_| Failure::new(ApiError::Internal, id))?;
        push_frame(
            &mut frames,
            &mut frame_bytes,
            BuildFrame {
                at_ms: 0,
                board: cogore_sync::document::simulation_snapshot(&doc)
                    .map_err(|_| Failure::new(ApiError::Internal, id))?,
            },
        );
        let (source, started, ends) = if let Some(ghost) =
            row.get::<Option<Uuid>, _>("ghost_run_id")
        {
            let original=sqlx::query("SELECT d.id,d.started_at,d.ends_at FROM runs r JOIN duels d ON d.id=r.duel_id WHERE r.id=$1").bind(ghost).fetch_one(pool(state,id)?).await.map_err(|e|db(e,id))?;
            (
                original.get("id"),
                original.get::<time::OffsetDateTime, _>("started_at"),
                original.get::<time::OffsetDateTime, _>("ends_at"),
            )
        } else {
            (duel, row.get("started_at"), row.get("ends_at"))
        };
        let updates=sqlx::query("SELECT update_data,received_at FROM duel_updates WHERE duel_id=$1 AND user_id=$2 AND received_at>=$3 AND received_at<$4 ORDER BY seq").bind(source).bind(user).bind(started).bind(ends).fetch_all(pool(state,id)?).await.map_err(|e|db(e,id))?;
        for update in updates {
            doc = cogore_sync::document::candidate(&doc, &update.get::<Vec<u8>, _>("update_data"))
                .map_err(|_| Failure::new(ApiError::Internal, id))?;
            let board = cogore_sync::document::simulation_snapshot(&doc)
                .map_err(|_| Failure::new(ApiError::Internal, id))?;
            if frames.last().is_none_or(|last| last.board != board) {
                push_frame(
                    &mut frames,
                    &mut frame_bytes,
                    BuildFrame {
                        at_ms: (update.get::<time::OffsetDateTime, _>("received_at") - started)
                            .whole_milliseconds()
                            .max(0) as u64,
                        board,
                    },
                );
            }
        }
    }
    if frames.last().is_none_or(|frame| frame.board != board) {
        push_frame(
            &mut frames,
            &mut frame_bytes,
            BuildFrame {
                at_ms: duration,
                board,
            },
        );
    }
    let report: Option<cogore_sim::TestReport> = serde_json::from_value(row.get("report"))
        .map_err(|_| Failure::new(ApiError::Internal, id))?;
    let invalid_input = if report.is_none() {
        Some(ReplayInvalidInput {
            code: ReplayInvalidCode::InvalidBoard,
            message: row
                .get::<Option<String>, _>("invalid_reason")
                .ok_or_else(|| Failure::new(ApiError::Internal, id))?,
        })
    } else {
        None
    };
    let chaos = row.get::<Option<&str>, _>("duel_mode") == Some("chaos");
    let injected_events = if chaos {
        let events:Vec<Value>=sqlx::query_scalar("SELECT event FROM duel_chaos_cards WHERE duel_id=$1 AND target_user_id=$2 AND used_at IS NOT NULL ORDER BY used_at,id").bind(duel).bind(row.get::<Uuid,_>("user_id")).fetch_all(pool(state,id)?).await.map_err(|e|db(e,id))?;
        events
            .into_iter()
            .map(|event| {
                serde_json::from_value(event).map_err(|_| Failure::new(ApiError::Internal, id))
            })
            .collect::<Result<Vec<_>, _>>()?
    } else {
        vec![]
    };
    Ok(GhostReplay {
        content_version: row.get("replay_content_version"),
        run_id: run.to_string(),
        level_ref: row.get("level_ref"),
        seed: row
            .get::<String, _>("seed")
            .parse()
            .map_err(|_| Failure::new(ApiError::Internal, id))?,
        duration_ms: duration,
        frames,
        report,
        invalid_input,
        injected_events,
        simulation_seconds: chaos.then_some(60.0),
    })
}

// Bound response memory while retaining the first and final board.
// Large builds receive a less frequent time-lapse, with original server times.
fn push_frame(frames: &mut Vec<BuildFrame>, bytes: &mut usize, frame: BuildFrame) {
    let size = serde_json::to_vec(&frame.board)
        .expect("board serializes")
        .len();
    while frames.len() > 2 && (*bytes + size > 8 * 1024 * 1024 || frames.len() >= 256) {
        let mut index = 0;
        frames.retain(|_| {
            let keep = index % 2 == 0;
            index += 1;
            keep
        });
        *bytes = frames
            .iter()
            .map(|f| {
                serde_json::to_vec(&f.board)
                    .expect("board serializes")
                    .len()
            })
            .sum();
    }
    *bytes += size;
    frames.push(frame);
}
