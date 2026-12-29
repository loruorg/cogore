use super::*;
use axum::extract::ws::WebSocket;

#[derive(serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TicketQuery {
    ticket: String,
}

pub async fn socket(
    State(state): State<AppState>,
    Extension(id): Extension<RequestId>,
    ApiQuery(query): ApiQuery<TicketQuery>,
    headers: HeaderMap,
    upgrade: WebSocketUpgrade,
) -> Result<Response, Failure> {
    if headers.get_all("origin").iter().count() != 1
        || headers.get("origin").and_then(|h| h.to_str().ok())
            != Some(state.config.public_site_url.trim_end_matches('/'))
    {
        return Err(Failure::new(ApiError::Csrf, &id));
    }
    let actor = http::session(&state, &headers, &id).await?;
    if query.ticket.len() != 43 {
        return Err(Failure::new(ApiError::Unauthorized, &id));
    }
    let token = cogore_auth::crypto::digest(query.ticket.as_bytes());
    let queue:Uuid=sqlx::query_scalar("SELECT t.queue_id FROM duel_tickets t JOIN duel_queue q ON q.id=t.queue_id WHERE token_hash=$1 AND t.user_id=$2 AND t.session_id=$3 AND q.session_id=$3 AND expires_at>$4")
        .bind(&token).bind(actor.user_id).bind(actor.id).bind(state.clock.now()).fetch_optional(pool(&state,&id)?).await.map_err(|e|db(e,&id))?.ok_or_else(||Failure::new(ApiError::Unauthorized,&id))?;
    Ok(upgrade
        .max_message_size(16 * 1024)
        .max_frame_size(16 * 1024)
        .on_upgrade(move |socket| serve(socket, state, id, headers, actor.user_id, queue, token))
        .into_response())
}
async fn send(socket: &mut WebSocket, event: &DuelEvent) -> bool {
    let Ok(body) = serde_json::to_string(event) else {
        return false;
    };
    body.len() <= 2 * 1024 * 1024 && socket.send(Message::Text(body.into())).await.is_ok()
}
async fn serve(
    mut socket: WebSocket,
    state: AppState,
    id: RequestId,
    headers: HeaderMap,
    user: Uuid,
    queue: Uuid,
    token: Vec<u8>,
) {
    let mut timer = tokio::time::interval(std::time::Duration::from_secs(1));
    timer.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Skip);
    let mut seen_match = None;
    let mut commands = 0;
    let mut window = std::time::Instant::now();
    loop {
        let result = tokio::select! {
            _=timer.tick()=>heartbeat(&state,&id,&headers,(user,queue),&token,&mut socket,&mut seen_match).await,
            incoming=socket.recv()=>match incoming {
                Some(Ok(Message::Text(text)))=>{
                    if window.elapsed()>=std::time::Duration::from_secs(1){window=std::time::Instant::now();commands=0;}
                    commands+=1;
                    if commands>10 {Err(Failure::new(ApiError::RateLimited,&id))}else{
                        match serde_json::from_str::<DuelCommand>(&text) {
                            Ok(command)=>match validate(&state,&id,&headers,user,queue,&token).await {Ok(())=>command_event(&state,&id,user,command).await,Err(error)=>Err(error)},
                            Err(_)=>Err(Failure::new(ApiError::Validation("Duel command is invalid.".into()),&id)),
                        }
                    }
                },
                Some(Ok(Message::Ping(bytes)))=>{if socket.send(Message::Pong(bytes)).await.is_err(){break}Ok(true)},
                Some(Ok(Message::Pong(_)))=>Ok(true),
                _=>break,
            }
        };
        match result {
            Ok(true) => {}
            Ok(false) => break,
            Err(error) => {
                let _ = send(&mut socket, &DuelEvent::Error(error.error.problem(&id.0))).await;
                let _ = socket
                    .send(Message::Close(Some(CloseFrame {
                        code: 1008,
                        reason: "Duel connection is closed.".into(),
                    })))
                    .await;
                break;
            }
        }
    }
}
async fn heartbeat(
    state: &AppState,
    id: &RequestId,
    headers: &HeaderMap,
    identity: (Uuid, Uuid),
    token: &[u8],
    socket: &mut WebSocket,
    seen: &mut Option<Uuid>,
) -> Result<bool, Failure> {
    let (user, queue) = identity;
    validate(state, id, headers, user, queue, token).await?;
    let now = state.clock.now();
    sqlx::query("UPDATE duel_queue SET last_seen_at=$2 WHERE id=$1")
        .bind(queue)
        .bind(now)
        .execute(pool(state, id)?)
        .await
        .map_err(|e| db(e, id))?;
    matchmaking::advance(state, user, id).await?;
    let row=sqlx::query("SELECT q.duel_id,q.queued_at,o.id AS ghost_id,o.rating AS ghost_rating FROM duel_queue q LEFT JOIN duel_ghost_offers o ON o.queue_id=q.id AND o.expires_at>$2 WHERE q.id=$1").bind(queue).bind(now).fetch_optional(pool(state,id)?).await.map_err(|e|db(e,id))?.ok_or_else(||Failure::new(ApiError::NotFound,id))?;
    let matched: Option<Uuid> = row.get("duel_id");
    let duel = if let Some(matched) = matched {
        Some(load(state, matched, user, id).await?)
    } else {
        None
    };
    let queued: time::OffsetDateTime = row.get("queued_at");
    let offer = row
        .get::<Option<Uuid>, _>("ghost_id")
        .map(|offer| DuelGhostOffer {
            id: offer.to_string(),
            rating: row.get("ghost_rating"),
        });
    let current = DuelState {
        server_time: http::time(now),
        duel: duel.clone(),
        queued_at: matched.is_none().then(|| http::time(queued)),
        rating_window: matched
            .is_none()
            .then(|| rating_window((now - queued).whole_seconds())),
        ghost_offer: offer,
        chaos: if let Some(duel) = matched {
            chaos::state(state, duel, user, id).await?
        } else {
            None
        },
    };
    if !send(socket, &DuelEvent::State(current)).await {
        return Ok(false);
    }
    if let Some(duel) = duel {
        if *seen != matched {
            *seen = matched;
            if !send(socket, &DuelEvent::Matched(duel.clone())).await {
                return Ok(false);
            }
        }
        if matches!(duel.status, DuelStatus::Finished) {
            send(socket, &DuelEvent::Finished(duel)).await;
            return Ok(false);
        }
        if matches!(duel.status, DuelStatus::Cancelled) {
            send(
                socket,
                &DuelEvent::Cancelled {
                    reason: "The duel was cancelled.".into(),
                },
            )
            .await;
            return Ok(false);
        }
        let duel_id = matched.unwrap();
        let ended: bool = sqlx::query_scalar("SELECT ends_at<=$2 FROM duels WHERE id=$1")
            .bind(duel_id)
            .bind(now)
            .fetch_one(pool(state, id)?)
            .await
            .map_err(|e| db(e, id))?;
        if ended && !matches!(duel.phase, DuelPhase::Chaos) {
            send(socket, &DuelEvent::Judging { duel_id: duel.id }).await;
        } else {
            for meter in meters(state, duel_id, now, id).await? {
                if !send(socket, &DuelEvent::Meters(meter)).await {
                    return Ok(false);
                }
            }
        }
    }
    Ok(true)
}
async fn meters(
    state: &AppState,
    duel: Uuid,
    now: time::OffsetDateTime,
    id: &RequestId,
) -> Result<Vec<DuelMeters>, Failure> {
    let rows=sqlx::query("SELECT p.user_id,p.is_ghost,p.practice_report,p.initial_update,COALESCE((SELECT part_count FROM duel_updates u WHERE u.duel_id=p.duel_id AND u.user_id=p.user_id ORDER BY seq DESC LIMIT 1),-1) AS part_count FROM duel_players p WHERE p.duel_id=$1 ORDER BY p.user_id").bind(duel).fetch_all(pool(state,id)?).await.map_err(|e|db(e,id))?;
    let mut result = Vec::new();
    for row in rows {
        let user: Uuid = row.get("user_id");
        let mut count: i32 = row.get("part_count");
        if row.get::<bool, _>("is_ghost") {
            count=sqlx::query_scalar("SELECT u.part_count FROM duel_players p JOIN runs r ON r.id=p.ghost_run_id JOIN duels d ON d.id=r.duel_id JOIN duels live ON live.id=p.duel_id JOIN duel_updates u ON u.duel_id=d.id AND u.user_id=p.user_id WHERE p.duel_id=$1 AND p.user_id=$2 AND u.received_at<=d.started_at+($3-live.started_at) ORDER BY u.seq DESC LIMIT 1").bind(duel).bind(user).bind(now).fetch_optional(pool(state,id)?).await.map_err(|e|db(e,id))?.unwrap_or(-1);
        }
        if count < 0 {
            let doc = cogore_sync::document::decode(&row.get::<Vec<u8>, _>("initial_update"))
                .map_err(|_| Failure::new(ApiError::Internal, id))?;
            count = cogore_sync::document::simulation_snapshot(&doc)
                .map_err(|_| Failure::new(ApiError::Internal, id))?
                .parts
                .len() as i32;
        }
        let report: Option<Value> = if row.get::<bool, _>("is_ghost") {
            sqlx::query_scalar("SELECT m.report FROM duel_players p JOIN runs r ON r.id=p.ghost_run_id JOIN duels d ON d.id=r.duel_id JOIN duels live ON live.id=p.duel_id JOIN duel_meters m ON m.duel_id=d.id AND m.user_id=p.user_id WHERE p.duel_id=$1 AND p.user_id=$2 AND m.received_at<=d.started_at+($3-live.started_at) AND m.through_seq>=COALESCE((SELECT max(u.seq) FROM duel_updates u WHERE u.duel_id=d.id AND u.user_id=p.user_id AND u.physics_changed AND u.received_at<=d.started_at+($3-live.started_at)),0) ORDER BY m.seq DESC LIMIT 1").bind(duel).bind(user).bind(now).fetch_optional(pool(state,id)?).await.map_err(|e|db(e,id))?
        } else {
            row.get("practice_report")
        };
        let passes = report
            .and_then(|report| serde_json::from_value::<cogore_sim::TestReport>(report).ok())
            .map(|report| {
                BTreeMap::from([
                    (
                        "targets".into(),
                        report.targets.iter().all(|target| target.pass),
                    ),
                    (
                        "limits".into(),
                        report.limits.iter().all(|limit| limit.pass),
                    ),
                ])
            })
            .unwrap_or_default();
        result.push(DuelMeters {
            player_id: user.to_string(),
            part_count: count.max(0) as u32,
            slo_passes: passes,
        });
    }
    Ok(result)
}
async fn command_event(
    state: &AppState,
    id: &RequestId,
    user: Uuid,
    command: DuelCommand,
) -> Result<bool, Failure> {
    match command {
        DuelCommand::Ping => {}
        DuelCommand::AcceptGhost { ghost_id } => {
            let ghost = Uuid::parse_str(&ghost_id).map_err(|_| {
                Failure::new(ApiError::Validation("Ghost ID is invalid.".into()), id)
            })?;
            matchmaking::accept_ghost(state, user, ghost, id).await?;
        }
        DuelCommand::Submit { run_id } => {
            let run = Uuid::parse_str(&run_id)
                .map_err(|_| Failure::new(ApiError::Validation("Run ID is invalid.".into()), id))?;
            let changed=sqlx::query("UPDATE duel_players p SET submitted_at=$3 FROM runs r,duels d WHERE p.user_id=$1 AND NOT p.is_ghost AND r.id=$2 AND r.user_id=p.user_id AND r.duel_id=p.duel_id AND r.verified AND r.board_hash=p.report_hash AND d.id=p.duel_id AND d.status='building' AND $3>=d.started_at AND $3<d.ends_at").bind(user).bind(run).bind(state.clock.now()).execute(pool(state,id)?).await.map_err(|e|db(e,id))?;
            if changed.rows_affected() != 1 {
                return Err(Failure::new(
                    ApiError::Validation("This run does not match the active duel board.".into()),
                    id,
                ));
            }
        }
        DuelCommand::Chaos { card_id, target_id } => {
            chaos::play(state, user, &card_id, &target_id, id).await?
        }
    }
    Ok(true)
}

async fn validate(
    state: &AppState,
    id: &RequestId,
    headers: &HeaderMap,
    user: Uuid,
    queue: Uuid,
    token: &[u8],
) -> Result<(), Failure> {
    let actor = http::session(state, headers, id).await?;
    let now = state.clock.now();
    let valid:bool=sqlx::query_scalar("SELECT EXISTS(SELECT 1 FROM duel_tickets t JOIN duel_queue q ON q.id=t.queue_id JOIN users u ON u.id=q.user_id WHERE t.token_hash=$1 AND t.queue_id=$2 AND t.user_id=$3 AND t.session_id=$4 AND q.session_id=$4 AND t.expires_at>$5 AND (q.duel_id IS NOT NULL OR COALESCE((u.prefs->>'duelMatchmaking')::boolean,true)))").bind(token).bind(queue).bind(user).bind(actor.id).bind(now).fetch_one(pool(state,id)?).await.map_err(|e|db(e,id))?;
    if !valid {
        return Err(Failure::new(ApiError::Unauthorized, id));
    }
    Ok(())
}
