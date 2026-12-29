use crate::{
    AppState, RequestId,
    http::{self, ApiJson, ApiQuery, Failure, PageQuery},
    models::*,
};
use axum::{
    Extension, Json,
    extract::{Path, State},
    http::{HeaderMap, StatusCode},
};
use cogore_auth::AuthSession;
use cogore_common::error::ApiError;
use cogore_llm::jev::{Answer, Gate, gate, task};
use serde_json::{Value, json};
use sqlx::Row;
use std::collections::BTreeMap;
use uuid::Uuid;

fn db(_: sqlx::Error, id: &RequestId) -> Failure {
    Failure::new(ApiError::NotReady, id)
}
fn pool<'a>(state: &'a AppState, id: &RequestId) -> Result<&'a sqlx::PgPool, Failure> {
    state
        .pool
        .as_ref()
        .ok_or_else(|| Failure::new(ApiError::NotReady, id))
}
async fn access(
    state: &AppState,
    room: &str,
    actor: Uuid,
    closed: bool,
    id: &RequestId,
) -> Result<sqlx::postgres::PgRow, Failure> {
    let row=sqlx::query("SELECT r.*,CASE WHEN owner_id=$2 THEN 'owner' ELSE m.role END AS member_role FROM rooms r LEFT JOIN room_members m ON m.room_id=r.id AND m.user_id=$2 WHERE r.id=$1 AND (r.owner_id=$2 OR m.user_id=$2) AND ($3 OR r.closed_at IS NULL)").bind(room).bind(actor).bind(closed).fetch_optional(pool(state,id)?).await.map_err(|e|db(e,id))?.ok_or_else(||Failure::new(ApiError::NotFound,id))?;
    Ok(row)
}
async fn load(state: &AppState, room: &str, actor: Uuid, id: &RequestId) -> Result<Room, Failure> {
    let row = access(state, room, actor, true, id).await?;
    let members=sqlx::query("SELECT u.id,u.handle,m.role FROM room_members m JOIN users u ON u.id=m.user_id WHERE m.room_id=$1 ORDER BY m.role='owner' DESC,u.id").bind(room).fetch_all(pool(state,id)?).await.map_err(|e|db(e,id))?.into_iter().map(|row|RoomMember{user_id:row.get::<Uuid,_>("id").to_string(),handle:row.get("handle"),role:match row.get::<&str,_>("role"){"owner"=>RoomRole::Owner,"editor"=>RoomRole::Editor,_=>RoomRole::Viewer}}).collect();
    Ok(Room {
        id: room.into(),
        owner_id: row.get::<Uuid, _>("owner_id").to_string(),
        board_id: row.get("board_id"),
        title: row.get("title"),
        max_members: row.get::<i16, _>("max_members") as u8,
        members,
        driver_id: row
            .get::<Option<Uuid>, _>("driver_id")
            .map(|id| id.to_string()),
        created_at: http::time(row.get("created_at")),
        closed_at: row
            .get::<Option<time::OffsetDateTime>, _>("closed_at")
            .map(http::time),
    })
}
pub(crate) async fn event(state: &AppState, doc: &str, event: RoomEvent) {
    if let Some(sync) = &state.sync {
        if let RoomEvent::Chat(message) = event {
            if let Ok(id) = Uuid::parse_str(&message.id) {
                let _ = sync.room_notification(doc, id).await;
            }
        } else {
            let _ = sync
                .room_event(doc, serde_json::to_value(event).expect("room event"))
                .await;
        }
    }
}
/// Jev sees speaker letters, never handles or account ids. The author of the
/// message under review is always A. Other authors get B, C and so on in the
/// order of their first earlier message.
fn chat_state(message: String, author: Uuid, earlier: Vec<(Uuid, String)>) -> Value {
    let mut speakers = vec![author];
    let recent: Vec<Value> = earlier
        .into_iter()
        .map(|(user, text)| {
            let index = speakers
                .iter()
                .position(|speaker| *speaker == user)
                .unwrap_or_else(|| {
                    speakers.push(user);
                    speakers.len() - 1
                });
            json!({"speaker":speaker(index),"text":text})
        })
        .collect();
    json!({"speaker":speaker(0),"message":message,"recent_messages":recent})
}
fn speaker(index: usize) -> String {
    char::from(b'A' + index.min(25) as u8).to_string()
}
/// `input` is `None` when the local filter keeps the text in this service.
/// That text waits for a local review and never reaches a provider.
async fn classify(
    state: &AppState,
    name: &str,
    input: Option<Value>,
) -> (Gate, BTreeMap<String, f64>) {
    let Some(input) = input else {
        return (Gate::Review, BTreeMap::new());
    };
    let Some(jev) = state.llm.as_ref().and_then(|clients| clients.jev.as_ref()) else {
        return (Gate::Review, BTreeMap::new());
    };
    let Ok(result) = jev
        .decide_for(
            &format!("moderation.{name}"),
            input,
            task(name).expect("embedded task").questions,
        )
        .await
    else {
        return (Gate::Review, BTreeMap::new());
    };
    let verdict = gate(name, &result);
    let scores = result
        .answers
        .into_iter()
        .filter_map(|(key, answer)| {
            if let Answer::Noul { noul } = answer {
                Some((key, noul))
            } else {
                None
            }
        })
        .collect();
    (verdict, scores)
}
pub async fn create(
    State(state): State<AppState>,
    Extension(id): Extension<RequestId>,
    headers: HeaderMap,
    ApiJson(body): ApiJson<RoomCreate>,
) -> Result<(StatusCode, Json<Room>), Failure> {
    let actor = http::session(&state, &headers, &id).await?;
    if !(2..=8).contains(&body.max_members)
        || body.title.trim().is_empty()
        || body.title.chars().count() > 80
        || body.title.len() > 200
        || body.title.chars().any(char::is_control)
    {
        return Err(Failure::new(
            ApiError::Validation("Room details are invalid.".into()),
            &id,
        ));
    }
    let sync = state
        .sync
        .as_ref()
        .ok_or_else(|| Failure::new(ApiError::NotConfigured, &id))?;
    state
        .auth
        .as_ref()
        .expect("auth exists")
        .rate_limit("room.create", actor.user_id.as_bytes(), 10, 3600)
        .await
        .map_err(|e| Failure::auth(e, &id))?;
    let input = super::moderation::jev_subject(pool(&state, &id)?, body.title.trim())
        .await
        .map_err(|e| db(e, &id))?
        .map(|text| json!({"text":text}));
    let (verdict, scores) = classify(&state, "room_name_moderation", input).await;
    if verdict == Gate::Reject {
        return Err(Failure::new(ApiError::ModerationRejected, &id));
    }
    let title = if verdict == Gate::Pass {
        body.title.trim()
    } else {
        "Private room"
    };
    let initial = if let Some(level) = &body.level_ref {
        let pack = state
            .content
            .as_ref()
            .ok_or_else(|| Failure::new(ApiError::NotConfigured, &id))?;
        super::runs::resolve_level(&state, pack, level, &id)
            .await?
            .0
            .spec
            .given
    } else {
        cogore_content::BoardSnapshot::default()
    };
    let room = cogore_auth::crypto::public_id().map_err(|e| Failure::auth(e, &id))?;
    let board = cogore_auth::crypto::public_id().map_err(|e| Failure::auth(e, &id))?;
    let doc = cogore_sync::document::from_board(
        &initial,
        title,
        body.level_ref.as_deref(),
        &http::time(state.clock.now()),
    )
    .map_err(|_| {
        Failure::new(
            ApiError::Validation("The room board is invalid.".into()),
            &id,
        )
    })?;
    let mut tx = pool(&state, &id)?.begin().await.map_err(|e| db(e, &id))?;
    sqlx::query("SELECT id FROM users WHERE id=$1 FOR UPDATE")
        .bind(actor.user_id)
        .execute(&mut *tx)
        .await
        .map_err(|e| db(e, &id))?;
    let count: i64 =
        sqlx::query_scalar("SELECT count(*) FROM boards WHERE owner_id=$1 AND deleted_at IS NULL")
            .bind(actor.user_id)
            .fetch_one(&mut *tx)
            .await
            .map_err(|e| db(e, &id))?;
    if count >= 1000 {
        return Err(Failure::new(ApiError::RateLimited, &id));
    }
    sqlx::query("INSERT INTO board_ids(id) VALUES($1)")
        .bind(&board)
        .execute(&mut *tx)
        .await
        .map_err(|e| db(e, &id))?;
    let (key, size) = sync
        .initial_snapshot(&board, &doc)
        .await
        .map_err(|_| Failure::new(ApiError::NotReady, &id))?;
    sqlx::query("INSERT INTO boards(id,owner_id,title,level_ref,kind,r2_key,size_bytes,updated_at) VALUES($1,$2,$3,$4,'room',$5,$6,$7)").bind(&board).bind(actor.user_id).bind(title).bind(body.level_ref).bind(key).bind(size as i64).bind(state.clock.now()).execute(&mut *tx).await.map_err(|e|db(e,&id))?;
    let unused = cogore_auth::crypto::token().map_err(|e| Failure::auth(e, &id))?;
    sqlx::query("INSERT INTO rooms(id,owner_id,board_id,title,invite_code,max_members,created_at) VALUES($1,$2,$3,$4,$5,$6,$7)").bind(&room).bind(actor.user_id).bind(&board).bind(title).bind(unused).bind(body.max_members as i16).bind(state.clock.now()).execute(&mut *tx).await.map_err(|e|db(e,&id))?;
    sqlx::query("INSERT INTO room_members(room_id,user_id,role) VALUES($1,$2,'owner')")
        .bind(&room)
        .bind(actor.user_id)
        .execute(&mut *tx)
        .await
        .map_err(|e| db(e, &id))?;
    if verdict == Gate::Review {
        sqlx::query("INSERT INTO moderation_flags(id,subject_kind,subject_id,reason,scores,details,created_at) VALUES($1,'room_text',$2,'classifier_review',$3,$4,$5)").bind(Uuid::now_v7()).bind(&room).bind(json!(scores)).bind(json!({"proposed":{"title":body.title.trim()},"previous":{"title":title}})).bind(state.clock.now()).execute(&mut *tx).await.map_err(|e|db(e,&id))?;
    }
    tx.commit().await.map_err(|e| db(e, &id))?;
    Ok((
        StatusCode::CREATED,
        Json(load(&state, &room, actor.user_id, &id).await?),
    ))
}
pub async fn get(
    State(state): State<AppState>,
    Extension(id): Extension<RequestId>,
    headers: HeaderMap,
    Path(room): Path<String>,
) -> Result<Json<Room>, Failure> {
    let actor = http::session(&state, &headers, &id).await?;
    Ok(Json(load(&state, &room, actor.user_id, &id).await?))
}
pub async fn invite(
    State(state): State<AppState>,
    Extension(id): Extension<RequestId>,
    headers: HeaderMap,
    Path(room): Path<String>,
    ApiJson(body): ApiJson<RoomInviteRequest>,
) -> Result<(StatusCode, Json<RoomInvite>), Failure> {
    let actor = http::session(&state, &headers, &id).await?;
    let row = access(&state, &room, actor.user_id, false, &id).await?;
    if row.get::<Uuid, _>("owner_id") != actor.user_id {
        return Err(Failure::new(ApiError::Forbidden, &id));
    }
    state
        .auth
        .as_ref()
        .expect("auth exists")
        .rate_limit("room.invite", actor.user_id.as_bytes(), 30, 3600)
        .await
        .map_err(|e| Failure::auth(e, &id))?;
    let code = cogore_auth::crypto::token().map_err(|e| Failure::auth(e, &id))?;
    let expires = state.clock.now() + time::Duration::days(7);
    let role = if matches!(body.role, DocRole::Editor) {
        "editor"
    } else {
        "viewer"
    };
    sqlx::query("INSERT INTO room_invites(token_hash,room_id,role,created_by,expires_at,created_at) VALUES($1,$2,$3,$4,$5,$6)").bind(cogore_auth::crypto::digest(code.as_bytes())).bind(&room).bind(role).bind(actor.user_id).bind(expires).bind(state.clock.now()).execute(pool(&state,&id)?).await.map_err(|e|db(e,&id))?;
    Ok((
        StatusCode::CREATED,
        Json(RoomInvite {
            url: format!(
                "{}/room/{room}#invite={code}",
                state.config.public_site_url.trim_end_matches('/')
            ),
            code,
            expires_at: http::time(expires),
            role: body.role,
        }),
    ))
}
pub async fn join(
    State(state): State<AppState>,
    Extension(id): Extension<RequestId>,
    headers: HeaderMap,
    Path(room): Path<String>,
    ApiJson(body): ApiJson<RoomJoin>,
) -> Result<Json<Room>, Failure> {
    let actor = http::session(&state, &headers, &id).await?;
    if body.invite_code.len() != 43 {
        return Err(Failure::new(
            ApiError::Validation("The invite code is invalid.".into()),
            &id,
        ));
    }
    state
        .auth
        .as_ref()
        .expect("auth exists")
        .rate_limit("room.join", actor.user_id.as_bytes(), 30, 3600)
        .await
        .map_err(|e| Failure::auth(e, &id))?;
    let mut tx = pool(&state, &id)?.begin().await.map_err(|e| db(e, &id))?;
    let row = sqlx::query("SELECT r.* FROM rooms r WHERE id=$1 AND closed_at IS NULL FOR UPDATE")
        .bind(&room)
        .fetch_optional(&mut *tx)
        .await
        .map_err(|e| db(e, &id))?
        .ok_or_else(|| Failure::new(ApiError::NotFound, &id))?;
    let role: Option<String> = sqlx::query_scalar(
        "SELECT role FROM room_invites WHERE room_id=$1 AND token_hash=$2 AND expires_at>$3",
    )
    .bind(&room)
    .bind(cogore_auth::crypto::digest(body.invite_code.as_bytes()))
    .bind(state.clock.now())
    .fetch_optional(&mut *tx)
    .await
    .map_err(|e| db(e, &id))?;
    let role = role.ok_or_else(|| {
        Failure::new(
            ApiError::Validation("The invite code is invalid or expired.".into()),
            &id,
        )
    })?;
    let exists: bool = sqlx::query_scalar(
        "SELECT EXISTS(SELECT 1 FROM room_members WHERE room_id=$1 AND user_id=$2)",
    )
    .bind(&room)
    .bind(actor.user_id)
    .fetch_one(&mut *tx)
    .await
    .map_err(|e| db(e, &id))?;
    if !exists {
        let count: i64 = sqlx::query_scalar("SELECT count(*) FROM room_members WHERE room_id=$1")
            .bind(&room)
            .fetch_one(&mut *tx)
            .await
            .map_err(|e| db(e, &id))?;
        if count >= i64::from(row.get::<i16, _>("max_members")) {
            return Err(Failure::new(ApiError::RateLimited, &id));
        }
        sqlx::query("INSERT INTO room_members(room_id,user_id,role) VALUES($1,$2,$3)")
            .bind(&room)
            .bind(actor.user_id)
            .bind(role)
            .execute(&mut *tx)
            .await
            .map_err(|e| db(e, &id))?;
    }
    tx.commit().await.map_err(|e| db(e, &id))?;
    let value = load(&state, &room, actor.user_id, &id).await?;
    if !exists
        && let Some(member) = value
            .members
            .iter()
            .find(|member| member.user_id == actor.user_id.to_string())
    {
        event(
            &state,
            &value.board_id,
            RoomEvent::MemberJoined(member.clone()),
        )
        .await;
    }
    Ok(Json(value))
}
pub async fn close(
    State(state): State<AppState>,
    Extension(id): Extension<RequestId>,
    headers: HeaderMap,
    Path(room): Path<String>,
) -> Result<StatusCode, Failure> {
    let actor = http::session(&state, &headers, &id).await?;
    close_room(&state, &actor, &room, &id).await
}
async fn close_room(
    state: &AppState,
    actor: &AuthSession,
    room: &str,
    id: &RequestId,
) -> Result<StatusCode, Failure> {
    let row = access(state, room, actor.user_id, true, id).await?;
    if row.get::<Uuid, _>("owner_id") != actor.user_id {
        return Err(Failure::new(ApiError::Forbidden, id));
    }
    sqlx::query("UPDATE rooms SET closed_at=COALESCE(closed_at,$2),driver_id=NULL WHERE id=$1")
        .bind(room)
        .bind(state.clock.now())
        .execute(pool(state, id)?)
        .await
        .map_err(|e| db(e, id))?;
    event(state, &row.get::<String, _>("board_id"), RoomEvent::Closed).await;
    Ok(StatusCode::NO_CONTENT)
}
pub async fn leave(
    State(state): State<AppState>,
    Extension(id): Extension<RequestId>,
    headers: HeaderMap,
    Path(room): Path<String>,
) -> Result<StatusCode, Failure> {
    let actor = http::session(&state, &headers, &id).await?;
    let row = access(&state, &room, actor.user_id, false, &id).await?;
    if row.get::<Uuid, _>("owner_id") == actor.user_id {
        return Err(Failure::new(
            ApiError::Validation("The owner must close the room.".into()),
            &id,
        ));
    }
    remove(
        &state,
        &room,
        actor.user_id,
        &row.get::<String, _>("board_id"),
        &id,
    )
    .await?;
    Ok(StatusCode::NO_CONTENT)
}
async fn remove(
    state: &AppState,
    room: &str,
    user: Uuid,
    board: &str,
    id: &RequestId,
) -> Result<(), Failure> {
    let mut tx = pool(state, id)?.begin().await.map_err(|e| db(e, id))?;
    sqlx::query("UPDATE rooms SET driver_id=NULL WHERE id=$1 AND driver_id=$2")
        .bind(room)
        .bind(user)
        .execute(&mut *tx)
        .await
        .map_err(|e| db(e, id))?;
    sqlx::query("DELETE FROM room_members WHERE room_id=$1 AND user_id=$2")
        .bind(room)
        .bind(user)
        .execute(&mut *tx)
        .await
        .map_err(|e| db(e, id))?;
    tx.commit().await.map_err(|e| db(e, id))?;
    event(
        state,
        board,
        RoomEvent::MemberLeft {
            user_id: user.to_string(),
        },
    )
    .await;
    Ok(())
}
pub async fn member_remove(
    State(state): State<AppState>,
    Extension(id): Extension<RequestId>,
    headers: HeaderMap,
    Path((room, user)): Path<(String, String)>,
) -> Result<StatusCode, Failure> {
    let actor = http::session(&state, &headers, &id).await?;
    let row = access(&state, &room, actor.user_id, false, &id).await?;
    let user = Uuid::parse_str(&user).map_err(|_| Failure::new(ApiError::NotFound, &id))?;
    if row.get::<Uuid, _>("owner_id") != actor.user_id || user == actor.user_id {
        return Err(Failure::new(ApiError::Forbidden, &id));
    }
    remove(&state, &room, user, &row.get::<String, _>("board_id"), &id).await?;
    Ok(StatusCode::NO_CONTENT)
}
pub async fn member_role(
    State(state): State<AppState>,
    Extension(id): Extension<RequestId>,
    headers: HeaderMap,
    Path((room, user)): Path<(String, String)>,
    ApiJson(body): ApiJson<RoomMemberRole>,
) -> Result<Json<RoomMember>, Failure> {
    let actor = http::session(&state, &headers, &id).await?;
    let row = access(&state, &room, actor.user_id, false, &id).await?;
    let user = Uuid::parse_str(&user).map_err(|_| Failure::new(ApiError::NotFound, &id))?;
    if row.get::<Uuid, _>("owner_id") != actor.user_id || user == actor.user_id {
        return Err(Failure::new(ApiError::Forbidden, &id));
    }
    let role = if matches!(body.role, DocRole::Editor) {
        "editor"
    } else {
        "viewer"
    };
    let mut tx = pool(&state, &id)?.begin().await.map_err(|e| db(e, &id))?;
    let changed = sqlx::query("UPDATE room_members SET role=$3 WHERE room_id=$1 AND user_id=$2")
        .bind(&room)
        .bind(user)
        .bind(role)
        .execute(&mut *tx)
        .await
        .map_err(|e| db(e, &id))?
        .rows_affected();
    if changed != 1 {
        return Err(Failure::new(ApiError::NotFound, &id));
    }
    if role == "viewer" {
        sqlx::query("UPDATE rooms SET driver_id=NULL WHERE id=$1 AND driver_id=$2")
            .bind(&room)
            .bind(user)
            .execute(&mut *tx)
            .await
            .map_err(|e| db(e, &id))?;
    }
    tx.commit().await.map_err(|e| db(e, &id))?;
    let room = load(&state, &room, actor.user_id, &id).await?;
    let member = room
        .members
        .into_iter()
        .find(|member| member.user_id == user.to_string())
        .ok_or_else(|| Failure::new(ApiError::NotFound, &id))?;
    event(
        &state,
        &room.board_id,
        RoomEvent::MemberRoleChanged(member.clone()),
    )
    .await;
    Ok(Json(member))
}
pub(crate) fn chat(row: &sqlx::postgres::PgRow) -> ChatMessage {
    ChatMessage {
        id: row.get::<Uuid, _>("id").to_string(),
        room_id: row.get("room_id"),
        user_id: row.get::<Uuid, _>("user_id").to_string(),
        text: row.get("text"),
        status: if row.get::<&str, _>("status") == "ok" {
            ChatStatus::Ok
        } else {
            ChatStatus::Hidden
        },
        created_at: http::time(row.get("created_at")),
    }
}
pub async fn chat_history(
    State(state): State<AppState>,
    Extension(id): Extension<RequestId>,
    headers: HeaderMap,
    Path(room): Path<String>,
    ApiQuery(query): ApiQuery<PageQuery>,
) -> Result<Json<ChatHistory>, Failure> {
    let actor = http::session(&state, &headers, &id).await?;
    access(&state, &room, actor.user_id, true, &id).await?;
    let cursor = query
        .cursor
        .map(|value| Uuid::parse_str(&value))
        .transpose()
        .map_err(|_| {
            Failure::new(
                ApiError::Validation("The chat cursor is invalid.".into()),
                &id,
            )
        })?;
    let rows=sqlx::query("SELECT * FROM room_messages WHERE room_id=$1 AND (status='ok' OR user_id=$2) AND ($3::uuid IS NULL OR id<$3) ORDER BY id DESC LIMIT 51").bind(&room).bind(actor.user_id).bind(cursor).fetch_all(pool(&state,&id)?).await.map_err(|e|db(e,&id))?;
    let next_cursor = if rows.len() > 50 {
        Some(rows[49].get::<Uuid, _>("id").to_string())
    } else {
        None
    };
    Ok(Json(ChatHistory {
        items: rows.iter().take(50).map(chat).collect(),
        next_cursor,
    }))
}
pub async fn chat_send(
    State(state): State<AppState>,
    Extension(id): Extension<RequestId>,
    headers: HeaderMap,
    Path(room): Path<String>,
    ApiJson(body): ApiJson<ChatCreate>,
) -> Result<(StatusCode, Json<ChatMessage>), Failure> {
    let actor = http::session(&state, &headers, &id).await?;
    let room_row = access(&state, &room, actor.user_id, false, &id).await?;
    if body.text.trim().is_empty()
        || body.text.chars().count() > 2000
        || body
            .text
            .chars()
            .any(|c| c.is_control() && c != '\n' && c != '\t')
    {
        return Err(Failure::new(
            ApiError::Validation("Chat text must contain 1 to 2000 characters.".into()),
            &id,
        ));
    }
    let muted: bool = sqlx::query_scalar(
        "SELECT muted_until IS NOT NULL AND muted_until>$2 FROM users WHERE id=$1",
    )
    .bind(actor.user_id)
    .bind(state.clock.now())
    .fetch_one(pool(&state, &id)?)
    .await
    .map_err(|e| db(e, &id))?;
    if muted {
        return Err(Failure::new(ApiError::Forbidden, &id));
    }
    state
        .auth
        .as_ref()
        .expect("auth exists")
        .rate_limit("rooms.chat", actor.user_id.as_bytes(), 10, 10)
        .await
        .map_err(|e| Failure::auth(e, &id))?;
    let jev = state
        .llm
        .as_ref()
        .is_some_and(|clients| clients.jev.is_some());
    let subject = if jev {
        super::moderation::jev_subject(pool(&state, &id)?, body.text.trim())
            .await
            .map_err(|e| db(e, &id))?
    } else {
        None
    };
    let input = match subject {
        Some(message) => {
            // Up to 5 earlier visible messages from any member give Jev context.
            // Each one passes the same local filter; one that names an account stays out.
            let rows = sqlx::query("SELECT user_id,text FROM room_messages WHERE room_id=$1 AND status='ok' ORDER BY created_at DESC,id DESC LIMIT 5")
                .bind(&room)
                .fetch_all(pool(&state, &id)?)
                .await
                .map_err(|e| db(e, &id))?;
            let mut earlier = vec![];
            for row in rows.into_iter().rev() {
                if let Some(filtered) =
                    super::moderation::jev_text(pool(&state, &id)?, row.get("text"))
                        .await
                        .map_err(|e| db(e, &id))?
                {
                    earlier.push((row.get::<Uuid, _>("user_id"), filtered.text));
                }
            }
            Some(chat_state(message, actor.user_id, earlier))
        }
        None => None,
    };
    let (verdict, scores) = classify(&state, "chat_moderation", input).await;
    let status = if verdict == Gate::Pass {
        "ok"
    } else {
        "hidden"
    };
    let message = Uuid::now_v7();
    let mut tx = pool(&state, &id)?.begin().await.map_err(|e| db(e, &id))?;
    // Recheck access and mute after provider latency, before any message becomes visible.
    let active:bool=sqlx::query_scalar("SELECT EXISTS(SELECT 1 FROM room_members m JOIN rooms r ON r.id=m.room_id JOIN users u ON u.id=m.user_id WHERE r.id=$1 AND m.user_id=$2 AND r.closed_at IS NULL AND u.deleted_at IS NULL AND (u.muted_until IS NULL OR u.muted_until<=$3) AND (u.banned_until IS NULL OR u.banned_until<=$3))").bind(&room).bind(actor.user_id).bind(state.clock.now()).fetch_one(&mut *tx).await.map_err(|e|db(e,&id))?;
    if !active {
        return Err(Failure::new(ApiError::Forbidden, &id));
    }
    let row=sqlx::query("INSERT INTO room_messages(id,room_id,user_id,text,status,created_at) VALUES($1,$2,$3,$4,$5,$6) RETURNING *").bind(message).bind(&room).bind(actor.user_id).bind(body.text.trim()).bind(status).bind(state.clock.now()).fetch_one(&mut *tx).await.map_err(|e|db(e,&id))?;
    if verdict != Gate::Pass {
        sqlx::query("INSERT INTO moderation_flags(id,subject_kind,subject_id,reason,scores,details,created_at) VALUES($1,'chat_message',$2,$3,$4,$5,$6)").bind(Uuid::now_v7()).bind(message.to_string()).bind(if verdict==Gate::Reject{"chat_rejected"}else{"chat_review"}).bind(json!(scores)).bind(json!({"text":body.text.trim(),"roomId":room})).bind(state.clock.now()).execute(&mut *tx).await.map_err(|e|db(e,&id))?;
        if verdict == Gate::Reject {
            sqlx::query("SELECT id FROM users WHERE id=$1 FOR UPDATE")
                .bind(actor.user_id)
                .execute(&mut *tx)
                .await
                .map_err(|e| db(e, &id))?;
            let count:i64=sqlx::query_scalar("SELECT count(*) FROM moderation_flags f JOIN room_messages m ON m.id::text=f.subject_id WHERE f.subject_kind='chat_message' AND f.reason='chat_rejected' AND m.user_id=$1 AND f.created_at>=$2").bind(actor.user_id).bind(state.clock.now()-time::Duration::hours(1)).fetch_one(&mut *tx).await.map_err(|e|db(e,&id))?;
            if count >= 3 {
                sqlx::query("UPDATE users SET muted_until=$2 WHERE id=$1")
                    .bind(actor.user_id)
                    .bind(state.clock.now() + time::Duration::days(1))
                    .execute(&mut *tx)
                    .await
                    .map_err(|e| db(e, &id))?;
            }
        }
    }
    tx.commit().await.map_err(|e| db(e, &id))?;
    let message = chat(&row);
    if verdict == Gate::Pass {
        event(
            &state,
            &room_row.get::<String, _>("board_id"),
            RoomEvent::Chat(message.clone()),
        )
        .await;
    }
    Ok((StatusCode::CREATED, Json(message)))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn chat_state_labels_speakers_and_keeps_account_ids_local() {
        let (author, other, third) = (Uuid::now_v7(), Uuid::now_v7(), Uuid::now_v7());
        let state = chat_state(
            "Check the queue.".into(),
            author,
            vec![
                (other, "The cache is cold.".into()),
                (author, "I see it.".into()),
                (third, "Add a replica.".into()),
                (other, "Agreed.".into()),
            ],
        );
        assert_eq!(
            state,
            json!({"speaker":"A","message":"Check the queue.","recent_messages":[
                {"speaker":"B","text":"The cache is cold."},
                {"speaker":"A","text":"I see it."},
                {"speaker":"C","text":"Add a replica."},
                {"speaker":"B","text":"Agreed."}
            ]})
        );
        let wire = state.to_string();
        for user in [author, other, third] {
            assert!(!wire.contains(&user.to_string()));
            assert!(!wire.contains(&user.simple().to_string()));
        }
        assert_eq!(
            chat_state("Hi.".into(), author, vec![])["recent_messages"],
            json!([])
        );
        assert_eq!(speaker(5), "F");
        assert_eq!(speaker(99), "Z");
    }
}
