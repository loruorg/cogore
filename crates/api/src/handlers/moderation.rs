use crate::{
    AppState, RequestId,
    http::{self, ApiJson, ApiQuery, Failure},
    models::*,
};
use axum::{
    Extension, Json,
    extract::{ConnectInfo, Path, State},
    http::{HeaderMap, StatusCode},
};
use base64::{Engine, engine::general_purpose::URL_SAFE_NO_PAD};
use cogore_auth::AuthSession;
use cogore_common::error::ApiError;
use cogore_llm::jev::Gate;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use sqlx::Row;
use std::{collections::BTreeMap, net::SocketAddr};
use uuid::Uuid;

use super::admin_guard::admin;

/// The local filter that runs before any Jev call. It removes
/// emails, phone numbers, links and long numbers, then keeps text that names a
/// known account in this service. `None` means the text must not leave it.
pub async fn jev_text(
    pool: &sqlx::PgPool,
    text: &str,
) -> Result<Option<cogore_llm::pii::Scrubbed>, sqlx::Error> {
    let Ok(filtered) = cogore_llm::pii::scrub(text) else {
        return Ok(None);
    };
    if cogore_db::text_has_identity(pool, &filtered.text).await? {
        return Ok(None);
    }
    Ok(Some(filtered))
}

/// The text under review, as Jev may see it. Jev cannot judge removed parts,
/// so text with personal data waits for a local review (`None`).
pub async fn jev_subject(pool: &sqlx::PgPool, text: &str) -> Result<Option<String>, sqlx::Error> {
    Ok(jev_text(pool, text)
        .await?
        .filter(|filtered| !filtered.redacted)
        .map(|filtered| filtered.text))
}

pub(crate) async fn audit(
    tx: &mut sqlx::Transaction<'_, sqlx::Postgres>,
    actor: Uuid,
    kind: &str,
    meta: Value,
    now: time::OffsetDateTime,
    id: &RequestId,
) -> Result<(), Failure> {
    sqlx::query("INSERT INTO audit_log(id,user_id,kind,meta,created_at) VALUES($1,$2,$3,$4,$5)")
        .bind(Uuid::now_v7())
        .bind(actor)
        .bind(kind)
        .bind(meta)
        .bind(now)
        .execute(&mut **tx)
        .await
        .map_err(|_| Failure::new(ApiError::NotReady, id))?;
    Ok(())
}
pub(crate) async fn profile_text(
    state: &AppState,
    actor: &AuthSession,
    current: &User,
    handle: &str,
    name: &str,
    id: &RequestId,
) -> Result<(), Failure> {
    if handle == current.handle && name == current.display_name {
        return Ok(());
    }
    if !(3..=24).contains(&handle.len())
        || !handle
            .bytes()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == b'-')
        || !handle.as_bytes()[0].is_ascii_alphanumeric()
        || !handle.as_bytes()[handle.len() - 1].is_ascii_alphanumeric()
        || (name != current.display_name
            && (name.trim() != name
                || name.is_empty()
                || name.chars().count() > 40
                || name.chars().any(char::is_control)))
    {
        return Err(Failure::new(
            ApiError::Validation("The handle or display name is invalid.".into()),
            id,
        ));
    }
    state
        .auth
        .as_ref()
        .expect("auth exists")
        .rate_limit("profile.text", actor.user_id.as_bytes(), 10, 3600)
        .await
        .map_err(|error| Failure::auth(error, id))?;
    let local = local_handle(handle);
    // Profile identity fields never leave this service. A changed display name
    // uses private admin review unless it is the locally checked handle itself.
    let decision = if local == Gate::Reject {
        Gate::Reject
    } else if local == Gate::Review || (name != current.display_name && name != handle) {
        Gate::Review
    } else {
        Gate::Pass
    };
    let scores = BTreeMap::<String, f64>::new();
    if decision == Gate::Pass {
        return Ok(());
    }
    let blocked = decision == Gate::Reject;
    sqlx::query("INSERT INTO moderation_flags(id,subject_kind,subject_id,reason,scores,status,details,created_at) VALUES($1,'profile_text',$2,$3,$4,'new',$5,$6)")
        .bind(Uuid::now_v7()).bind(actor.user_id.to_string()).bind(if blocked{"local_policy_rejected"}else{"private_profile_review"}).bind(json!(scores))
        .bind(json!({"proposed":{"handle":handle,"displayName":name},"previous":{"handle":current.handle,"displayName":current.display_name}})).bind(state.clock.now()).execute(state.pool.as_ref().expect("pool exists")).await.map_err(|_|Failure::new(ApiError::NotReady,id))?;
    Err(Failure::new(
        if blocked {
            ApiError::ModerationRejected
        } else {
            ApiError::ModerationReview
        },
        id,
    ))
}
fn local_handle(handle: &str) -> Gate {
    let compact = handle.replace('-', "");
    if [
        "admin",
        "administrator",
        "support",
        "moderator",
        "cogore",
        "official",
        "staff",
    ]
    .iter()
    .any(|word| compact.contains(word))
    {
        return Gate::Reject;
    }
    if ["fuck", "shit", "nigger", "nazi", "porn", "sex"]
        .iter()
        .any(|word| compact.contains(word))
    {
        return Gate::Review;
    }
    if handle.bytes().filter(u8::is_ascii_digit).count() >= 7 {
        return Gate::Review;
    }
    Gate::Pass
}
#[derive(Deserialize)]
pub struct QueueQuery {
    cursor: Option<String>,
}
#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct QueueCursor {
    v: u8,
    priority: f64,
    id: Uuid,
}
// Check both component types and bounds before arithmetic. Malformed imported
// scores have zero priority; JSON strings such as "NaN" are never cast.
const QUEUE_PRIORITY: &str = "CASE WHEN jsonb_typeof(scores->'breaksRules')='number' AND jsonb_typeof(scores->'severity')='number' THEN CASE WHEN (scores->>'breaksRules')::numeric BETWEEN 0 AND 1 AND (scores->>'severity')::numeric BETWEEN 0 AND 3 THEN ((scores->>'breaksRules')::numeric*(scores->>'severity')::numeric)::double precision ELSE 0::double precision END ELSE 0::double precision END";
fn invalid_cursor(id: &RequestId) -> Failure {
    Failure::new(ApiError::Validation("The cursor is invalid.".into()), id)
}
async fn queue_cursor(
    pool: &sqlx::PgPool,
    cursor: Option<String>,
    id: &RequestId,
) -> Result<Option<QueueCursor>, Failure> {
    let Some(cursor) = cursor else {
        return Ok(None);
    };
    if cursor.len() > 256 || cursor.is_empty() {
        return Err(invalid_cursor(id));
    }
    if let Ok(legacy) = Uuid::parse_str(&cursor) {
        let priority = sqlx::query_scalar(sqlx::AssertSqlSafe(format!(
            "SELECT {QUEUE_PRIORITY} FROM moderation_flags WHERE id=$1"
        )))
        .bind(legacy)
        .fetch_optional(pool)
        .await
        .map_err(|_| Failure::new(ApiError::NotReady, id))?
        .ok_or_else(|| invalid_cursor(id))?;
        return Ok(Some(QueueCursor {
            v: 1,
            priority,
            id: legacy,
        }));
    }
    let bytes = URL_SAFE_NO_PAD
        .decode(cursor)
        .map_err(|_| invalid_cursor(id))?;
    if bytes.len() > 160 {
        return Err(invalid_cursor(id));
    }
    let cursor: QueueCursor = serde_json::from_slice(&bytes).map_err(|_| invalid_cursor(id))?;
    if cursor.v != 1 || !cursor.priority.is_finite() || !(0.0..=3.0).contains(&cursor.priority) {
        return Err(invalid_cursor(id));
    }
    Ok(Some(cursor))
}
pub async fn queue(
    State(state): State<AppState>,
    Extension(id): Extension<RequestId>,
    headers: HeaderMap,
    ApiQuery(query): ApiQuery<QueueQuery>,
) -> Result<Json<ModerationQueue>, Failure> {
    admin(&state, &headers, &id).await?;
    let pool = state.pool.as_ref().expect("pool exists");
    let cursor = queue_cursor(pool, query.cursor, &id).await?;
    let rows=sqlx::query(sqlx::AssertSqlSafe(format!("WITH queue AS (SELECT *,{QUEUE_PRIORITY} AS queue_priority FROM moderation_flags WHERE status='new') SELECT * FROM queue WHERE $1::double precision IS NULL OR queue_priority<$1 OR (queue_priority=$1 AND id<$2) ORDER BY queue_priority DESC,id DESC LIMIT 51")))
        .bind(cursor.as_ref().map(|cursor|cursor.priority)).bind(cursor.as_ref().map(|cursor|cursor.id))
        .fetch_all(pool).await.map_err(|_|Failure::new(ApiError::NotReady,&id))?;
    let next_cursor = if rows.len() > 50 {
        Some(
            URL_SAFE_NO_PAD.encode(
                serde_json::to_vec(&QueueCursor {
                    v: 1,
                    priority: rows[49].get("queue_priority"),
                    id: rows[49].get("id"),
                })
                .map_err(|_| Failure::new(ApiError::Internal, &id))?,
            ),
        )
    } else {
        None
    };
    let items = rows
        .into_iter()
        .take(50)
        .map(|row| ModerationFlag {
            id: row.get::<Uuid, _>("id").to_string(),
            subject_kind: row.get("subject_kind"),
            subject_id: row.get("subject_id"),
            reason: row.get("reason"),
            scores: row
                .try_get::<Value, _>("scores")
                .ok()
                .and_then(|value| serde_json::from_value(value).ok())
                .unwrap_or_default(),
            status: row.get("status"),
            details: serde_json::from_value(row.get("details")).unwrap_or_default(),
        })
        .collect();
    Ok(Json(ModerationQueue { items, next_cursor }))
}
pub async fn resolve(
    State(state): State<AppState>,
    Extension(id): Extension<RequestId>,
    headers: HeaderMap,
    Path(flag): Path<String>,
    ApiJson(body): ApiJson<ModerationResolve>,
) -> Result<Json<Accepted>, Failure> {
    let actor = admin(&state, &headers, &id).await?;
    let flag = Uuid::parse_str(&flag).map_err(|_| Failure::new(ApiError::NotFound, &id))?;
    if body.reason.trim().is_empty() || body.reason.chars().count() > 1000 {
        return Err(Failure::new(
            ApiError::Validation("A short reason is required.".into()),
            &id,
        ));
    }
    let mut tx = state
        .pool
        .as_ref()
        .expect("pool exists")
        .begin()
        .await
        .map_err(|_| Failure::new(ApiError::NotReady, &id))?;
    // Accepted duel review changes native run verification. Lock all affected
    // accounts before the duel and flag, in the same order as its judge.
    let review_target: Option<(String, String)> =
        sqlx::query_as("SELECT subject_kind,subject_id FROM moderation_flags WHERE id=$1")
            .bind(flag)
            .fetch_optional(&mut *tx)
            .await
            .map_err(|_| Failure::new(ApiError::NotReady, &id))?;
    if let Some((kind, target)) = &review_target
        && kind == "duel"
        && matches!(body.action, ModerationAction::Allow)
    {
        let duel = Uuid::parse_str(target).map_err(|_| Failure::new(ApiError::Internal, &id))?;
        let players: Vec<Uuid> = sqlx::query_scalar(
            "SELECT user_id FROM duel_players WHERE duel_id=$1 ORDER BY user_id LIMIT 3",
        )
        .bind(duel)
        .fetch_all(&mut *tx)
        .await
        .map_err(|_| Failure::new(ApiError::NotReady, &id))?;
        if players.len() != 2 {
            return Err(Failure::new(ApiError::NotReady, &id));
        }
        let mut accounts = players.clone();
        accounts.push(actor.user_id);
        accounts.sort_unstable();
        accounts.dedup();
        let locked: Vec<Uuid> = sqlx::query_scalar(
            "SELECT id FROM users WHERE id=ANY($1) ORDER BY id FOR NO KEY UPDATE",
        )
        .bind(&accounts)
        .fetch_all(&mut *tx)
        .await
        .map_err(|_| Failure::new(ApiError::NotReady, &id))?;
        sqlx::query("SELECT id FROM duels WHERE id=$1 FOR UPDATE")
            .bind(duel)
            .fetch_optional(&mut *tx)
            .await
            .map_err(|_| Failure::new(ApiError::NotReady, &id))?;
        let current: Vec<Uuid> = sqlx::query_scalar(
            "SELECT user_id FROM duel_players WHERE duel_id=$1 ORDER BY user_id LIMIT 3",
        )
        .bind(duel)
        .fetch_all(&mut *tx)
        .await
        .map_err(|_| Failure::new(ApiError::NotReady, &id))?;
        if current != players || locked != accounts {
            return Err(Failure::new(ApiError::NotReady, &id));
        }
    }
    let row = sqlx::query("SELECT * FROM moderation_flags WHERE id=$1 FOR UPDATE")
        .bind(flag)
        .fetch_optional(&mut *tx)
        .await
        .map_err(|_| Failure::new(ApiError::NotReady, &id))?
        .ok_or_else(|| Failure::new(ApiError::NotFound, &id))?;
    if review_target.as_ref()
        != Some(&(
            row.get::<String, _>("subject_kind"),
            row.get::<String, _>("subject_id"),
        ))
    {
        return Err(Failure::new(ApiError::NotReady, &id));
    }
    let action = serde_json::to_value(body.action)
        .unwrap()
        .as_str()
        .unwrap()
        .to_owned();
    let status: String = row.get("status");
    if status != "new" {
        if status == action {
            return Ok(Json(Accepted { accepted: true }));
        }
        return Err(Failure::new(
            ApiError::Validation("The item is already resolved.".into()),
            &id,
        ));
    }
    let kind: String = row.get("subject_kind");
    let target: String = row.get("subject_id");
    let details: Value = row.get("details");
    let target_user = match kind.as_str() {
        "profile" | "profile_text" => Uuid::parse_str(&target).ok(),
        "room" | "room_text" => sqlx::query_scalar("SELECT owner_id FROM rooms WHERE id=$1")
            .bind(&target)
            .fetch_optional(&mut *tx)
            .await
            .map_err(|_| Failure::new(ApiError::NotReady, &id))?,
        "chat_message" => sqlx::query_scalar("SELECT user_id FROM room_messages WHERE id::text=$1")
            .bind(&target)
            .fetch_optional(&mut *tx)
            .await
            .map_err(|_| Failure::new(ApiError::NotReady, &id))?,
        "user_level" => {
            sqlx::query_scalar::<_, Option<Uuid>>("SELECT owner_id FROM user_levels WHERE id=$1")
                .bind(&target)
                .fetch_optional(&mut *tx)
                .await
                .map_err(|_| Failure::new(ApiError::NotReady, &id))?
                .flatten()
        }
        _ => None,
    };
    let mut events = vec![];
    match body.action {
        ModerationAction::Allow if kind == "profile_text" => {
            let proposed = &details["proposed"];
            let previous = &details["previous"];
            let changed=sqlx::query("UPDATE users SET handle=$1,display_name=$2 WHERE id=$3 AND handle=$4 AND display_name=$5 AND deleted_at IS NULL")
                .bind(proposed["handle"].as_str().ok_or_else(||Failure::new(ApiError::Internal,&id))?).bind(proposed["displayName"].as_str().ok_or_else(||Failure::new(ApiError::Internal,&id))?).bind(target_user)
                .bind(previous["handle"].as_str()).bind(previous["displayName"].as_str()).execute(&mut *tx).await.map_err(|error|profile_error(error,&id))?.rows_affected();
            if changed != 1 {
                return Err(Failure::new(
                    ApiError::Validation(
                        "The profile changed after this review was created.".into(),
                    ),
                    &id,
                ));
            }
        }
        ModerationAction::Allow if kind == "room_text" => {
            let changed = sqlx::query(
                "UPDATE rooms SET title=$2 WHERE id=$1 AND title=$3 AND closed_at IS NULL",
            )
            .bind(&target)
            .bind(
                details["proposed"]["title"]
                    .as_str()
                    .ok_or_else(|| Failure::new(ApiError::Internal, &id))?,
            )
            .bind(details["previous"]["title"].as_str())
            .execute(&mut *tx)
            .await
            .map_err(|_| Failure::new(ApiError::NotReady, &id))?
            .rows_affected();
            if changed != 1 {
                return Err(Failure::new(
                    ApiError::Validation("The room changed after this review was created.".into()),
                    &id,
                ));
            }
        }
        ModerationAction::Allow if kind == "chat_message" => {
            let row =
                sqlx::query("UPDATE room_messages SET status='ok' WHERE id::text=$1 RETURNING *")
                    .bind(&target)
                    .fetch_optional(&mut *tx)
                    .await
                    .map_err(|_| Failure::new(ApiError::NotReady, &id))?
                    .ok_or_else(|| Failure::new(ApiError::NotFound, &id))?;
            cogore_db::enqueue_room_notification(&mut tx, row.get("id"), state.clock.now())
                .await
                .map_err(|_| Failure::new(ApiError::NotReady, &id))?;
            let board: String = sqlx::query_scalar("SELECT board_id FROM rooms WHERE id=$1")
                .bind(row.get::<String, _>("room_id"))
                .fetch_one(&mut *tx)
                .await
                .map_err(|_| Failure::new(ApiError::NotReady, &id))?;
            events.push((board, row.get::<Uuid, _>("id")));
        }
        ModerationAction::Hide => {
            match kind.as_str() {
                "profile" => {
                    sqlx::query("UPDATE users SET public_profile=false,show_on_leaderboards=false WHERE id=$1").bind(target_user).execute(&mut *tx).await.map_err(|_|Failure::new(ApiError::NotReady,&id))?;
                }
                "profile_text" | "room_text" => {} // The held text has never been public.
                "room" => {
                    sqlx::query("UPDATE rooms SET closed_at=$2 WHERE id=$1")
                        .bind(&target)
                        .bind(state.clock.now())
                        .execute(&mut *tx)
                        .await
                        .map_err(|_| Failure::new(ApiError::NotReady, &id))?;
                }
                "chat_message" => {
                    if let Some(row) = sqlx::query(
                        "UPDATE room_messages SET status='hidden' WHERE id::text=$1 RETURNING *",
                    )
                    .bind(&target)
                    .fetch_optional(&mut *tx)
                    .await
                    .map_err(|_| Failure::new(ApiError::NotReady, &id))?
                    {
                        cogore_db::enqueue_room_notification(
                            &mut tx,
                            row.get("id"),
                            state.clock.now(),
                        )
                        .await
                        .map_err(|_| Failure::new(ApiError::NotReady, &id))?;
                        let board: String =
                            sqlx::query_scalar("SELECT board_id FROM rooms WHERE id=$1")
                                .bind(row.get::<String, _>("room_id"))
                                .fetch_one(&mut *tx)
                                .await
                                .map_err(|_| Failure::new(ApiError::NotReady, &id))?;
                        events.push((board, row.get::<Uuid, _>("id")));
                    }
                }
                "user_level" => {
                    sqlx::query("UPDATE user_levels SET status='rejected' WHERE id=$1")
                        .bind(&target)
                        .execute(&mut *tx)
                        .await
                        .map_err(|_| Failure::new(ApiError::NotReady, &id))?;
                }
                "duel" => {
                    let duel = Uuid::parse_str(&target)
                        .map_err(|_| Failure::new(ApiError::Internal, &id))?;
                    sqlx::query("UPDATE duels SET rating_status='unranked' WHERE id=$1 AND rating_status='review'").bind(duel).execute(&mut *tx).await.map_err(|_|Failure::new(ApiError::NotReady,&id))?;
                }
                _ => {
                    return Err(Failure::new(
                        ApiError::Validation("This item cannot be hidden.".into()),
                        &id,
                    ));
                }
            }
        }
        ModerationAction::Mute | ModerationAction::Ban => {
            let target = target_user.ok_or_else(|| {
                Failure::new(ApiError::Validation("The item has no account.".into()), &id)
            })?;
            let role: Option<String> =
                sqlx::query_scalar("SELECT role FROM users WHERE id=$1 FOR UPDATE")
                    .bind(target)
                    .fetch_optional(&mut *tx)
                    .await
                    .map_err(|_| Failure::new(ApiError::NotReady, &id))?;
            if role.as_deref() != Some("player") {
                return Err(Failure::new(ApiError::Forbidden, &id));
            }
            if matches!(body.action, ModerationAction::Mute) {
                sqlx::query("UPDATE users SET muted_until=$2 WHERE id=$1")
                    .bind(target)
                    .bind(state.clock.now() + time::Duration::days(1))
                    .execute(&mut *tx)
                    .await
                    .map_err(|_| Failure::new(ApiError::NotReady, &id))?;
            } else {
                sqlx::query("UPDATE users SET banned_until=$2,public_profile=false,show_on_leaderboards=false WHERE id=$1").bind(target).bind(state.clock.now()+time::Duration::days(30)).execute(&mut *tx).await.map_err(|_|Failure::new(ApiError::NotReady,&id))?;
                sqlx::query("DELETE FROM sessions WHERE user_id=$1")
                    .bind(target)
                    .execute(&mut *tx)
                    .await
                    .map_err(|_| Failure::new(ApiError::NotReady, &id))?;
            }
        }
        ModerationAction::Allow => {}
    }
    if kind == "duel" {
        let duel = Uuid::parse_str(&target).map_err(|_| Failure::new(ApiError::Internal, &id))?;
        if matches!(body.action, ModerationAction::Allow) {
            sqlx::query("UPDATE duels SET review_required=false,rating_status='pending' WHERE id=$1 AND rating_status='review'").bind(duel).execute(&mut *tx).await.map_err(|_|Failure::new(ApiError::NotReady,&id))?;
            sqlx::query("UPDATE duel_players SET review_required=false WHERE duel_id=$1")
                .bind(duel)
                .execute(&mut *tx)
                .await
                .map_err(|_| Failure::new(ApiError::NotReady, &id))?;
            sqlx::query("UPDATE runs r SET verified=true FROM duel_players p WHERE p.duel_id=$1 AND p.run_id=r.id AND r.report<>'null'::jsonb AND (p.is_ghost OR EXISTS(SELECT 1 FROM duel_updates u WHERE u.duel_id=p.duel_id AND u.user_id=p.user_id AND u.physics_changed))").bind(duel).execute(&mut *tx).await.map_err(|_|Failure::new(ApiError::NotReady,&id))?;
            let real_players: Vec<Uuid> = sqlx::query_scalar(
                "SELECT user_id FROM duel_players WHERE duel_id=$1 AND NOT is_ghost ORDER BY user_id",
            )
            .bind(duel)
            .fetch_all(&mut *tx)
            .await
            .map_err(|_| Failure::new(ApiError::NotReady, &id))?;
            for user in real_players {
                cogore_auth::notice_delivery::refresh(&mut tx, user, state.clock.now())
                    .await
                    .map_err(|_| Failure::new(ApiError::NotReady, &id))?;
            }
            sqlx::query("INSERT INTO jobs(id,kind,payload,run_at,dedupe_key) VALUES($1,'duel.settle',$2,$3,$4) ON CONFLICT(dedupe_key) DO NOTHING").bind(Uuid::now_v7()).bind(serde_json::json!({"duelId":duel})).bind(state.clock.now()).bind(format!("duel.settle:{duel}")).execute(&mut *tx).await.map_err(|_|Failure::new(ApiError::NotReady,&id))?;
        }
    }
    sqlx::query("UPDATE moderation_flags SET status=$2,resolved_at=$3,resolved_by=$4 WHERE id=$1")
        .bind(flag)
        .bind(&action)
        .bind(state.clock.now())
        .bind(actor.user_id)
        .execute(&mut *tx)
        .await
        .map_err(|_| Failure::new(ApiError::NotReady, &id))?;
    audit(
        &mut tx,
        actor.user_id,
        "moderation.resolve",
        json!({"flagId":flag,"action":action,"reason":body.reason}),
        state.clock.now(),
        &id,
    )
    .await?;
    cogore_db::notice_history::finalize(&mut tx, state.clock.now())
        .await
        .map_err(|_| Failure::new(ApiError::NotReady, &id))?;
    tx.commit()
        .await
        .map_err(|_| Failure::new(ApiError::NotReady, &id))?;
    for (board, message) in events {
        if let Some(sync) = &state.sync {
            // The durable outbox also delivers this notice. This local path
            // uses the same current SQL lookup, never a captured older status.
            let _ = sync.room_notification(&board, message).await;
        }
    }
    Ok(Json(Accepted { accepted: true }))
}
pub(crate) fn profile_error(error: sqlx::Error, id: &RequestId) -> Failure {
    Failure::new(
        if error
            .as_database_error()
            .is_some_and(|error| error.is_unique_violation())
        {
            ApiError::Validation("The handle is already in use.".into())
        } else {
            ApiError::NotReady
        },
        id,
    )
}

pub async fn report(
    State(state): State<AppState>,
    Extension(id): Extension<RequestId>,
    headers: HeaderMap,
    ApiJson(body): ApiJson<ReportCreate>,
) -> Result<(StatusCode, Json<Created>), Failure> {
    let actor = http::session(&state, &headers, &id).await?;
    if body.subject_id.is_empty()
        || body.subject_id.len() > 64
        || body.reason.trim().is_empty()
        || body.reason.chars().count() > 1000
    {
        return Err(Failure::new(
            ApiError::Validation("The report is invalid.".into()),
            &id,
        ));
    }
    state
        .auth
        .as_ref()
        .expect("auth exists")
        .rate_limit("reports", actor.user_id.as_bytes(), 10, 3600)
        .await
        .map_err(|error| Failure::auth(error, &id))?;
    let pool = state.pool.as_ref().expect("pool exists");
    let query = match body.subject_kind {
        ReportSubject::Profile => {
            "SELECT jsonb_build_object('handle',handle,'displayName',display_name) FROM users WHERE id::text=$1 AND deleted_at IS NULL AND (public_profile OR id=$2)"
        }
        ReportSubject::Room => {
            "SELECT jsonb_build_object('title',r.title) FROM rooms r JOIN room_members m ON m.room_id=r.id WHERE r.id=$1 AND m.user_id=$2"
        }
        ReportSubject::ChatMessage => {
            "SELECT jsonb_build_object('text',m.text,'roomId',m.room_id) FROM room_messages m JOIN room_members r ON r.room_id=m.room_id WHERE m.id::text=$1 AND r.user_id=$2"
        }
        ReportSubject::UserLevel => {
            "SELECT jsonb_build_object('title',left(texts->'en'->>'title',40),'brief',left(texts->'en'->>'brief',280)) FROM user_levels WHERE id=$1 AND (status='published' OR owner_id=$2)"
        }
    };
    let details = sqlx::query_scalar::<_, Value>(sqlx::AssertSqlSafe(query))
        .bind(&body.subject_id)
        .bind(actor.user_id)
        .fetch_optional(pool)
        .await
        .map_err(|_| Failure::new(ApiError::NotReady, &id))?
        .ok_or_else(|| Failure::new(ApiError::NotFound, &id))?;
    let flag = Uuid::now_v7();
    let kind = serde_json::to_value(body.subject_kind).unwrap();
    let mut tx = pool
        .begin()
        .await
        .map_err(|_| Failure::new(ApiError::NotReady, &id))?;
    sqlx::query("INSERT INTO moderation_flags(id,reporter_id,subject_kind,subject_id,reason,created_at,details) VALUES($1,$2,$3,$4,$5,$6,$7)").bind(flag).bind(actor.user_id).bind(kind.as_str()).bind(body.subject_id).bind(body.reason).bind(state.clock.now()).bind(details).execute(&mut *tx).await.map_err(|_|Failure::new(ApiError::NotReady,&id))?;
    sqlx::query("INSERT INTO jobs(id,kind,payload,run_at,dedupe_key) VALUES($1,'report.triage',$2,$3,$4) ON CONFLICT(dedupe_key) DO NOTHING")
        .bind(Uuid::now_v7()).bind(json!({"reportId":flag})).bind(state.clock.now())
        .bind(format!("report.triage:{flag}")).execute(&mut *tx).await.map_err(|_|Failure::new(ApiError::NotReady,&id))?;
    tx.commit()
        .await
        .map_err(|_| Failure::new(ApiError::NotReady, &id))?;
    Ok((
        StatusCode::CREATED,
        Json(Created {
            id: flag.to_string(),
        }),
    ))
}
pub async fn feedback(
    State(state): State<AppState>,
    Extension(id): Extension<RequestId>,
    headers: HeaderMap,
    peer: Option<Extension<ConnectInfo<SocketAddr>>>,
    ApiJson(body): ApiJson<FeedbackCreate>,
) -> Result<(StatusCode, Json<Created>), Failure> {
    let auth = state
        .auth
        .as_ref()
        .ok_or_else(|| Failure::new(ApiError::NotConfigured, &id))?;
    let actor = if http::cookie(&headers).is_some() {
        Some(http::session(&state, &headers, &id).await?)
    } else {
        None
    };
    if body.text.trim().is_empty()
        || body.text.chars().count() > 4000
        || serde_json::to_vec(&body.context)
            .map_err(|_| Failure::new(ApiError::Internal, &id))?
            .len()
            > 8192
    {
        return Err(Failure::new(
            ApiError::Validation("The feedback is too long or empty.".into()),
            &id,
        ));
    }
    let subject = actor
        .as_ref()
        .map(|actor| actor.user_id.as_bytes().to_vec())
        .unwrap_or_else(|| auth.ip_hash(&http::meta(&state, &headers, peer).ip));
    auth.rate_limit("feedback", &subject, 5, 3600)
        .await
        .map_err(|error| Failure::auth(error, &id))?;
    let feedback = Uuid::now_v7();
    let kind = serde_json::to_value(body.kind).unwrap();
    let mut tx = state
        .pool
        .as_ref()
        .ok_or_else(|| Failure::new(ApiError::NotReady, &id))?
        .begin()
        .await
        .map_err(|_| Failure::new(ApiError::NotReady, &id))?;
    sqlx::query(
        "INSERT INTO feedback(id,user_id,kind,text,context,created_at) VALUES($1,$2,$3,$4,$5,$6)",
    )
    .bind(feedback)
    .bind(actor.map(|actor| actor.user_id))
    .bind(kind.as_str())
    .bind(body.text)
    .bind(json!(body.context))
    .bind(state.clock.now())
    .execute(&mut *tx)
    .await
    .map_err(|_| Failure::new(ApiError::NotReady, &id))?;
    sqlx::query(
        "INSERT INTO jobs(id,kind,payload,run_at,dedupe_key) VALUES($1,'feedback.triage',$2,$3,$4)",
    )
    .bind(Uuid::now_v7())
    .bind(json!({"feedbackId":feedback}))
    .bind(state.clock.now())
    .bind(format!("feedback.triage:{feedback}"))
    .execute(&mut *tx)
    .await
    .map_err(|_| Failure::new(ApiError::NotReady, &id))?;
    tx.commit()
        .await
        .map_err(|_| Failure::new(ApiError::NotReady, &id))?;
    Ok((
        StatusCode::CREATED,
        Json(Created {
            id: feedback.to_string(),
        }),
    ))
}
