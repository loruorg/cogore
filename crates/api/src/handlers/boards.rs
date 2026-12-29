mod proxy;
use crate::{
    AppState, RequestId,
    http::{self, ApiJson, ApiQuery, Failure, PageQuery},
    models,
};
use axum::{
    Extension, Json,
    extract::{
        Path, State, WebSocketUpgrade,
        ws::{CloseFrame, Message},
    },
    http::{HeaderMap, StatusCode},
    response::{IntoResponse, Response},
};
use base64::{Engine, engine::general_purpose::URL_SAFE_NO_PAD};
use cogore_common::error::ApiError;
use cogore_sync::{
    service::{Event, Service},
    token::{Claims, Role},
};
use sqlx::Row;

fn fail(error: cogore_sync::Error, id: &RequestId) -> Failure {
    Failure::new(
        match error {
            cogore_sync::Error::Invalid | cogore_sync::Error::Causal => {
                ApiError::Validation("Document data is invalid.".into())
            }
            cogore_sync::Error::Limit => ApiError::PayloadTooLarge,
            cogore_sync::Error::Busy => ApiError::RateLimited,
            cogore_sync::Error::Permission => ApiError::Forbidden,
            cogore_sync::Error::Missing => ApiError::NotFound,
            cogore_sync::Error::Storage | cogore_sync::Error::Ownership => ApiError::NotReady,
        },
        id,
    )
}
fn service<'a>(state: &'a AppState, id: &RequestId) -> Result<&'a Service, Failure> {
    state
        .sync
        .as_ref()
        .ok_or_else(|| Failure::new(ApiError::NotConfigured, id))
}
fn pool<'a>(state: &'a AppState, id: &RequestId) -> Result<&'a sqlx::PgPool, Failure> {
    state
        .pool
        .as_ref()
        .ok_or_else(|| Failure::new(ApiError::NotConfigured, id))
}
fn db(_: sqlx::Error, id: &RequestId) -> Failure {
    Failure::new(ApiError::NotReady, id)
}
fn board(row: sqlx::postgres::PgRow) -> models::Board {
    models::Board {
        id: row.get("id"),
        owner_id: row.get::<uuid::Uuid, _>("owner_id").to_string(),
        title: row.get("title"),
        level_ref: row.get("level_ref"),
        kind: match row.get::<String, _>("kind").as_str() {
            "room" => models::BoardKind::Room,
            "duel" => models::BoardKind::Duel,
            "level" => models::BoardKind::Level,
            _ => models::BoardKind::Sandbox,
        },
        size_bytes: row.get::<i64, _>("size_bytes") as u64,
        updated_at: http::time(row.get("updated_at")),
    }
}

pub async fn board_create(
    State(state): State<AppState>,
    Extension(id): Extension<RequestId>,
    headers: HeaderMap,
    ApiJson(body): ApiJson<models::BoardCreate>,
) -> Result<impl IntoResponse, Failure> {
    let board_id = cogore_auth::crypto::public_id().map_err(|e| Failure::auth(e, &id))?;
    create(&state, &id, &headers, body, board_id).await
}
pub async fn board_claim(
    State(state): State<AppState>,
    Extension(id): Extension<RequestId>,
    Path(board_id): Path<String>,
    headers: HeaderMap,
    ApiJson(body): ApiJson<models::BoardCreate>,
) -> Result<impl IntoResponse, Failure> {
    create(&state, &id, &headers, body, board_id).await
}
async fn create(
    state: &AppState,
    id: &RequestId,
    headers: &HeaderMap,
    body: models::BoardCreate,
    board_id: String,
) -> Result<(StatusCode, Json<models::Board>), Failure> {
    let actor = http::session(state, headers, id).await?;
    let service = service(state, id)?;
    if !cogore_sync::token::valid_id(&board_id)
        || body.title.trim().is_empty()
        || body.title.len() > 200
        || body
            .level_ref
            .as_ref()
            .is_some_and(|value| value.len() > 200)
        || !matches!(
            body.kind,
            models::BoardKind::Sandbox | models::BoardKind::Level
        )
    {
        return Err(Failure::new(
            ApiError::Validation("Board details are invalid.".into()),
            id,
        ));
    }
    let doc = if let Some(update) = body.sync_update_v2 {
        if update.len() > 2 * 1024 * 1024 {
            return Err(Failure::new(ApiError::PayloadTooLarge, id));
        }
        let bytes = URL_SAFE_NO_PAD.decode(update).map_err(|_| {
            Failure::new(
                ApiError::Validation("Document encoding is invalid.".into()),
                id,
            )
        })?;
        cogore_sync::document::decode(&bytes).map_err(|e| fail(e, id))?
    } else {
        cogore_sync::document::from_board(
            &body.snapshot,
            &body.title,
            body.level_ref.as_deref(),
            &http::time(state.clock.now()),
        )
        .map_err(|e| fail(e, id))?
    };
    let mut tx = pool(state, id)?.begin().await.map_err(|e| db(e, id))?;
    // Lock the account to serialize quota checks for concurrent board claims.
    sqlx::query("SELECT id FROM users WHERE id=$1 FOR UPDATE")
        .bind(actor.user_id)
        .execute(&mut *tx)
        .await
        .map_err(|e| db(e, id))?;
    let count: i64 =
        sqlx::query_scalar("SELECT count(*) FROM boards WHERE owner_id=$1 AND deleted_at IS NULL")
            .bind(actor.user_id)
            .fetch_one(&mut *tx)
            .await
            .map_err(|e| db(e, id))?;
    if count >= 1000 {
        return Err(Failure::new(ApiError::RateLimited, id));
    }
    let exists: bool = sqlx::query_scalar("SELECT EXISTS(SELECT 1 FROM board_ids WHERE id=$1)")
        .bind(&board_id)
        .fetch_one(&mut *tx)
        .await
        .map_err(|e| db(e, id))?;
    if exists {
        return Err(Failure::new(
            ApiError::Validation("Board id is already in use.".into()),
            id,
        ));
    }
    sqlx::query("INSERT INTO board_ids(id) VALUES($1)")
        .bind(&board_id)
        .execute(&mut *tx)
        .await
        .map_err(|_| {
            Failure::new(
                ApiError::Validation("Board id is already in use.".into()),
                id,
            )
        })?;
    let (key, size) = service
        .initial_snapshot(&board_id, &doc)
        .await
        .map_err(|e| fail(e, id))?;
    let kind = if matches!(body.kind, models::BoardKind::Level) {
        "level"
    } else {
        "sandbox"
    };
    let row=sqlx::query("INSERT INTO boards(id,owner_id,title,level_ref,kind,r2_key,size_bytes,updated_at) VALUES($1,$2,$3,$4,$5,$6,$7,$8) RETURNING *").bind(&board_id).bind(actor.user_id).bind(body.title.trim()).bind(body.level_ref).bind(kind).bind(key).bind(size as i64).bind(state.clock.now()).fetch_one(&mut *tx).await.map_err(|e|db(e,id))?;
    tx.commit().await.map_err(|e| db(e, id))?;
    Ok((StatusCode::CREATED, Json(board(row))))
}
pub async fn boards(
    State(state): State<AppState>,
    Extension(id): Extension<RequestId>,
    headers: HeaderMap,
    ApiQuery(query): ApiQuery<PageQuery>,
) -> Result<Json<models::Boards>, Failure> {
    let actor = http::session(&state, &headers, &id).await?;
    let offset = query.offset(&id)?;
    let rows=sqlx::query("SELECT * FROM boards WHERE owner_id=$1 AND deleted_at IS NULL ORDER BY updated_at DESC,id LIMIT 51 OFFSET $2").bind(actor.user_id).bind(offset).fetch_all(pool(&state,&id)?).await.map_err(|e|db(e,&id))?;
    let next_cursor = (rows.len() > 50).then(|| (offset + 50).to_string());
    Ok(Json(models::Boards {
        items: rows.into_iter().take(50).map(board).collect(),
        next_cursor,
    }))
}
pub async fn board_get(
    State(state): State<AppState>,
    Extension(id): Extension<RequestId>,
    Path(board_id): Path<String>,
    headers: HeaderMap,
) -> Result<Json<models::Board>, Failure> {
    let actor = http::session(&state, &headers, &id).await?;
    // Check membership in the same statement that reads the private metadata.
    // Closed room documents have the same access rule as the sync service.
    let row = sqlx::query(
        "SELECT b.* FROM boards b
         JOIN users u ON u.id=$2 AND u.deleted_at IS NULL
         WHERE b.id=$1 AND b.deleted_at IS NULL
         AND (b.owner_id=u.id OR EXISTS (
             SELECT 1 FROM rooms r JOIN room_members m ON m.room_id=r.id
             WHERE r.board_id=b.id AND r.closed_at IS NULL AND m.user_id=u.id
         ))
         AND NOT EXISTS (
             SELECT 1 FROM rooms r WHERE r.board_id=b.id AND r.closed_at IS NOT NULL
         )",
    )
    .bind(board_id)
    .bind(actor.user_id)
    .fetch_optional(pool(&state, &id)?)
    .await
    .map_err(|e| db(e, &id))?
    .ok_or_else(|| Failure::new(ApiError::NotFound, &id))?;
    Ok(Json(board(row)))
}
pub async fn board_delete(
    State(state): State<AppState>,
    Extension(id): Extension<RequestId>,
    Path(board_id): Path<String>,
    headers: HeaderMap,
) -> Result<StatusCode, Failure> {
    let actor = http::session(&state, &headers, &id).await?;
    let mut tx = pool(&state, &id)?.begin().await.map_err(|e| db(e, &id))?;
    let active:bool=sqlx::query_scalar("SELECT EXISTS(SELECT 1 FROM boards b JOIN duel_players p ON p.board_id=b.id JOIN duels d ON d.id=p.duel_id WHERE b.id=$1 AND b.owner_id=$2 AND d.status IN ('building','judging'))").bind(&board_id).bind(actor.user_id).fetch_one(&mut *tx).await.map_err(|e|db(e,&id))?;
    if active {
        return Err(Failure::new(
            ApiError::Validation("Active duel boards cannot be deleted.".into()),
            &id,
        ));
    }
    let row=sqlx::query("UPDATE boards SET deleted_at=$3 WHERE id=$1 AND owner_id=$2 AND deleted_at IS NULL RETURNING r2_key").bind(&board_id).bind(actor.user_id).bind(state.clock.now()).fetch_optional(&mut *tx).await.map_err(|e|db(e,&id))?.ok_or_else(||Failure::new(ApiError::NotFound,&id))?;
    if let Some(key) = row.get::<Option<String>, _>("r2_key") {
        sqlx::query("INSERT INTO jobs(id,kind,payload,run_at,dedupe_key) VALUES($1,'storage.delete',$2,$3,$4) ON CONFLICT(dedupe_key) DO NOTHING").bind(uuid::Uuid::now_v7()).bind(serde_json::json!({"bucket":"private","key":key})).bind(state.clock.now()).bind(format!("board-delete:{board_id}")).execute(&mut *tx).await.map_err(|e|db(e,&id))?;
    }
    sqlx::query("INSERT INTO jobs(id,kind,payload,run_at,dedupe_key) VALUES($1,'sync.delete',$2,$3,$4) ON CONFLICT(dedupe_key) DO NOTHING").bind(uuid::Uuid::now_v7()).bind(serde_json::json!({"docId":board_id})).bind(state.clock.now()).bind(format!("sync-delete:{board_id}")).execute(&mut *tx).await.map_err(|e|db(e,&id))?;
    tx.commit().await.map_err(|e| db(e, &id))?;
    if let Some(sync) = &state.sync {
        let _ = sync.delete_document(&board_id).await;
    }
    Ok(StatusCode::NO_CONTENT)
}
pub async fn board_token(
    State(state): State<AppState>,
    Extension(id): Extension<RequestId>,
    Path(board_id): Path<String>,
    headers: HeaderMap,
) -> Result<Json<models::SyncToken>, Failure> {
    issue(&state, &id, &headers, board_id).await
}
pub async fn room_token(
    State(state): State<AppState>,
    Extension(id): Extension<RequestId>,
    Path(room_id): Path<String>,
    headers: HeaderMap,
) -> Result<Json<models::SyncToken>, Failure> {
    http::session(&state, &headers, &id).await?;
    let board_id =
        sqlx::query_scalar("SELECT board_id FROM rooms WHERE id=$1 AND closed_at IS NULL")
            .bind(room_id)
            .fetch_optional(pool(&state, &id)?)
            .await
            .map_err(|e| db(e, &id))?
            .ok_or_else(|| Failure::new(ApiError::NotFound, &id))?;
    issue(&state, &id, &headers, board_id).await
}
async fn issue(
    state: &AppState,
    id: &RequestId,
    headers: &HeaderMap,
    board_id: String,
) -> Result<Json<models::SyncToken>, Failure> {
    let actor = http::session(state, headers, id).await?;
    let role = service(state, id)?
        .role(&board_id, actor.user_id, actor.id)
        .await
        .map_err(|e| fail(e, id))?;
    let expires = state.clock.now() + time::Duration::minutes(10);
    let claims = Claims {
        doc_id: board_id.clone(),
        user_id: actor.user_id,
        session_id: actor.id,
        role: role.clone(),
        exp: expires.unix_timestamp(),
    };
    let token = cogore_sync::token::issue(&claims, key(state, id)?).map_err(|e| fail(e, id))?;
    let base = state
        .config
        .public_api_url
        .replacen("https://", "wss://", 1)
        .replacen("http://", "ws://", 1);
    Ok(Json(models::SyncToken {
        token,
        doc_id: board_id.clone(),
        role: if role == Role::Editor {
            models::DocRole::Editor
        } else {
            models::DocRole::Viewer
        },
        expires_at: http::time(expires),
        url: format!("{}/v1/sync/{board_id}", base.trim_end_matches('/')),
    }))
}
fn key<'a>(state: &'a AppState, id: &RequestId) -> Result<&'a [u8], Failure> {
    state
        .config
        .doc_token_key
        .as_ref()
        .map(|key| key.expose().as_bytes())
        .filter(|key| key.len() >= 32)
        .ok_or_else(|| Failure::new(ApiError::NotConfigured, id))
}
pub async fn sync_socket(
    State(state): State<AppState>,
    Extension(id): Extension<RequestId>,
    Path(doc_id): Path<String>,
    uri: axum::extract::OriginalUri,
    headers: HeaderMap,
    upgrade: WebSocketUpgrade,
) -> Result<Response, Failure> {
    if headers.get_all("origin").iter().count() != 1
        || headers.get("origin").and_then(|v| v.to_str().ok())
            != Some(state.config.public_site_url.trim_end_matches('/'))
    {
        return Err(Failure::new(ApiError::Csrf, &id));
    }
    if uri.0.query().is_some() {
        return Err(Failure::new(ApiError::Forbidden, &id));
    }
    let values: Vec<_> = headers.get_all("sec-websocket-protocol").iter().collect();
    if values.len() != 1 {
        return Err(Failure::new(ApiError::Forbidden, &id));
    }
    let protocols: Vec<_> = values[0]
        .to_str()
        .map_err(|_| Failure::new(ApiError::Forbidden, &id))?
        .split(',')
        .map(str::trim)
        .collect();
    if protocols.len() != 2 || protocols[0] != "cogore.v1" || protocols[1].is_empty() {
        return Err(Failure::new(ApiError::Forbidden, &id));
    }
    let token = protocols[1].to_owned();
    let upgrade = upgrade.protocols(["cogore.v1"]);
    let claims = cogore_sync::token::verify(
        &token,
        key(&state, &id)?,
        state.clock.now().unix_timestamp(),
    )
    .map_err(|e| fail(e, &id))?;
    if claims.doc_id != doc_id {
        return Err(Failure::new(ApiError::Forbidden, &id));
    }
    let forwarded = proxy::check_hop(&state, &id, &headers, &token, &doc_id).await?;
    let route = service(&state, &id)?
        .route(claims)
        .await
        .map_err(|e| fail(e, &id))?;
    let mut connection = match route {
        cogore_sync::service::Route::Local(connection) => connection,
        cogore_sync::service::Route::Remote(owner) => {
            if forwarded {
                return Err(Failure::new(ApiError::NotReady, &id));
            }
            return proxy::forward(&state, &id, owner, &doc_id, &token, upgrade).await;
        }
    };
    Ok(upgrade.max_message_size(cogore_sync::MAX_DOCUMENT_BYTES+16).max_frame_size(cogore_sync::MAX_DOCUMENT_BYTES+16).on_upgrade(move|mut socket|async move{
        loop{tokio::select!{
            message=socket.recv()=>match message{Some(Ok(Message::Binary(bytes)))=>{if connection.send(bytes.to_vec()).await.is_err(){break}},Some(Ok(Message::Ping(bytes)))=>{if socket.send(Message::Pong(bytes)).await.is_err(){break}},Some(Ok(Message::Pong(_)))=>{},_=>break},
            event=connection.events.recv()=>match event{Some(Event::Binary(bytes))=>{if socket.send(Message::Binary(bytes.into())).await.is_err(){break}},Some(Event::Close(code,reason))=>{let _=socket.send(Message::Close(Some(CloseFrame{code,reason:reason.into()}))).await;break},None=>break},
        }}connection.leave().await;
    }).into_response())
}
