use std::collections::BTreeMap;

use axum::{
    Extension, Json,
    extract::{Path, State},
    http::{HeaderMap, StatusCode},
};
use cogore_common::error::ApiError;
use serde_json::Value;
use sqlx::Row;
use uuid::Uuid;

use crate::{
    AppState, RequestId,
    http::{self, ApiJson, Failure},
    models::*,
};

pub fn default_preferences() -> Preferences {
    Preferences {
        theme: "oxblood".into(),
        reduced_motion: false,
        sound: false,
        vibration: true,
        daily_reminder: false,
        timezone: None,
        web_push: false,
        follow_os_theme: true,
        board_label_size_px: 14,
        routing: RoutingStyle::Trace,
        key_bindings: BTreeMap::new(),
        duel_matchmaking: true,
    }
}

pub async fn load_user(state: &AppState, user_id: Uuid, id: &RequestId) -> Result<User, Failure> {
    let pool = state
        .pool
        .as_ref()
        .ok_or_else(|| Failure::new(ApiError::NotReady, id))?;
    let row = sqlx::query("SELECT u.*,EXISTS(SELECT 1 FROM totp_secrets t WHERE t.user_id=u.id AND t.confirmed_at IS NOT NULL) AS mfa_enabled,EXISTS(SELECT 1 FROM passkeys p WHERE p.user_id=u.id) AS has_passkeys FROM users u WHERE u.id=$1")
        .bind(user_id).fetch_optional(pool).await.map_err(|_| Failure::new(ApiError::NotReady, id))?.ok_or_else(|| Failure::new(ApiError::Unauthorized, id))?;
    let mut prefs = serde_json::to_value(default_preferences()).expect("preferences serialize");
    let stored: Value = row.get("prefs");
    if let Some(object) = stored.as_object() {
        for (key, value) in object {
            prefs[key] = value.clone();
        }
    }
    let deleted_at: Option<time::OffsetDateTime> = row.get("deleted_at");
    let verified_at: Option<time::OffsetDateTime> = row.get("email_verified_at");
    let xp: i64 = row.get("xp");
    let recovery:Option<(time::OffsetDateTime,time::OffsetDateTime)>=sqlx::query_as("SELECT eligible_at,expires_at FROM account_recovery WHERE user_id=$1 AND completed_at IS NULL AND cancelled_at IS NULL AND expires_at>$2")
        .bind(user_id).bind(state.clock.now()).fetch_optional(pool).await.map_err(|_|Failure::new(ApiError::NotReady,id))?;
    Ok(User {
        recovery: recovery.map(|(eligible, expires)| AccountRecovery {
            eligible_at: http::time(eligible),
            expires_at: http::time(expires),
        }),
        id: user_id.to_string(),
        handle: row.get("handle"),
        display_name: row.get("display_name"),
        locale: row.get("locale"),
        country: row.get("country"),
        avatar_url: row.get("avatar_url"),
        role: if row.get::<&str, _>("role") == "admin" {
            UserRole::Admin
        } else {
            UserRole::Player
        },
        rev: row.get("rev"),
        xp: xp as u64,
        public_profile: row.get("public_profile"),
        show_on_leaderboards: row.get("show_on_leaderboards"),
        prefs: serde_json::from_value(prefs).map_err(|_| Failure::new(ApiError::Internal, id))?,
        email: row.get("email"),
        email_verified: verified_at.is_some(),
        mfa_enabled: row.get("mfa_enabled"),
        has_passkeys: row.get("has_passkeys"),
        created_at: http::time(row.get("created_at")),
        deletion_scheduled_at: deleted_at.map(|at| http::time(at + time::Duration::days(7))),
    })
}

pub async fn me(
    State(state): State<AppState>,
    Extension(id): Extension<RequestId>,
    headers: HeaderMap,
) -> Result<axum::response::Response, Failure> {
    use axum::response::IntoResponse;
    let session = http::session(&state, &headers, &id).await?;
    let mut response = Json(load_user(&state, session.user_id, &id).await?).into_response();
    // Cogore does not sell or share personal data. The reply only tells Settings
    // that the signal arrived. Nothing stores it.
    if super::privacy::gpc(&headers) {
        response.headers_mut().insert(
            axum::http::HeaderName::from_static("cogore-gpc"),
            axum::http::HeaderValue::from_static("1"),
        );
    }
    Ok(response)
}

pub async fn me_update(
    State(state): State<AppState>,
    Extension(id): Extension<RequestId>,
    headers: HeaderMap,
    ApiJson(value): ApiJson<Value>,
) -> Result<Json<User>, Failure> {
    let session = http::session(&state, &headers, &id).await?;
    let patch: ProfilePatch = serde_json::from_value(value.clone()).map_err(|_| {
        Failure::new(
            ApiError::Validation("Profile fields are invalid.".into()),
            &id,
        )
    })?;
    let current = load_user(&state, session.user_id, &id).await?;
    let handle = patch.handle.as_deref().unwrap_or(&current.handle);
    let name = patch
        .display_name
        .as_deref()
        .unwrap_or(&current.display_name);
    super::moderation::profile_text(&state, &session, &current, handle, name, &id).await?;
    let has_locale = patch.locale.is_some();
    let has_prefs = patch.prefs.is_some();
    let has_country = value.get("country").is_some();
    let locale = patch.locale.unwrap_or(current.locale);
    if ![
        "en", "fr", "de", "zh", "ja", "es", "pt", "ko", "it", "ru", "tr",
    ]
    .contains(&locale.as_str())
    {
        return Err(Failure::new(
            ApiError::Validation("Locale is not supported.".into()),
            &id,
        ));
    }
    let country = if has_country {
        patch.country.map(|country| country.to_ascii_uppercase())
    } else {
        current.country
    };
    if country.as_ref().is_some_and(|value| {
        value.len() != 2 || !value.bytes().all(|letter| letter.is_ascii_uppercase())
    }) {
        return Err(Failure::new(
            ApiError::Validation("Country must have two letters.".into()),
            &id,
        ));
    }
    let requested = value
        .get("prefs")
        .cloned()
        .unwrap_or_else(|| serde_json::json!({}));
    let mut merged = serde_json::to_value(&current.prefs).expect("preferences serialize");
    if let Some(fields) = requested.as_object() {
        for (key, value) in fields {
            merged[key] = value.clone();
        }
    }
    let prefs: Preferences = serde_json::from_value(merged)
        .map_err(|_| Failure::new(ApiError::Validation("Preferences are invalid.".into()), &id))?;
    if has_prefs && let Some(zone) = &prefs.timezone {
        let known = if zone.is_empty() || zone.len() > 128 {
            false
        } else {
            sqlx::query_scalar::<_, bool>(
                "SELECT EXISTS(SELECT 1 FROM pg_timezone_names WHERE name=$1)",
            )
            .bind(zone)
            .fetch_one(state.pool.as_ref().expect("pool exists"))
            .await
            .map_err(|_| Failure::new(ApiError::NotReady, &id))?
        };
        if !known {
            return Err(Failure::new(
                ApiError::Validation("Time zone is not supported.".into()),
                &id,
            ));
        }
    }
    if prefs.theme.len() > 64
        || !(10..=32).contains(&prefs.board_label_size_px)
        || prefs.key_bindings.len() > 100
        || prefs
            .key_bindings
            .iter()
            .any(|(name, binding)| name.len() > 64 || binding.key.len() > 64)
    {
        return Err(Failure::new(
            ApiError::Validation("Settings are outside the allowed range.".into()),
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
    let locked = super::unsubscribe::lock_account(&mut tx, &state, &session, &id).await?;
    if has_prefs {
        cogore_auth::notices::ensure(&mut tx, session.user_id)
            .await
            .map_err(|error| Failure::auth(error, &id))?;
        for purpose in cogore_auth::notices::Purpose::ALL {
            if let Some(wanted) = requested.get(purpose.preference()) {
                let wanted = wanted.as_bool().ok_or_else(|| {
                    Failure::new(
                        ApiError::Validation("Notice preference must be a boolean.".into()),
                        &id,
                    )
                })?;
                if wanted
                    && !locked
                        .get(purpose.preference())
                        .and_then(Value::as_bool)
                        .unwrap_or(false)
                {
                    return Err(Failure::new(ApiError::NoticeExplicitEnable, &id));
                }
                if !wanted {
                    cogore_auth::notices::advance(&mut tx, session.user_id, purpose)
                        .await
                        .map_err(|error| Failure::auth(error, &id))?;
                }
            }
        }
    }
    // Omitted fields must remain unchanged at the UPDATE, not copied from the
    // earlier read. In particular, a concurrent preferences save cannot undo
    // an account's privacy opt-out.
    let changed = sqlx::query("UPDATE users SET locale=CASE WHEN $11 THEN $1 ELSE locale END,country=CASE WHEN $12 THEN $2 ELSE country END,public_profile=COALESCE($3,public_profile),show_on_leaderboards=COALESCE($4,show_on_leaderboards),prefs=CASE WHEN $13 THEN prefs || $5 ELSE prefs END,handle=$7,display_name=$8 WHERE id=$6 AND handle=$9 AND display_name=$10")
        .bind(locale).bind(country).bind(patch.public_profile)
        .bind(patch.show_on_leaderboards)
        .bind(requested).bind(session.user_id)
        .bind(handle).bind(name).bind(&current.handle).bind(&current.display_name)
        .bind(has_locale).bind(has_country).bind(has_prefs)
        .execute(&mut *tx).await.map_err(|error| super::moderation::profile_error(error, &id))?.rows_affected();
    if changed != 1 {
        return Err(Failure::new(
            ApiError::Validation("The profile changed. Load it and try again.".into()),
            &id,
        ));
    }
    tx.commit()
        .await
        .map_err(|_| Failure::new(ApiError::NotReady, &id))?;
    Ok(Json(load_user(&state, session.user_id, &id).await?))
}

pub async fn sessions(
    State(state): State<AppState>,
    Extension(id): Extension<RequestId>,
    headers: HeaderMap,
) -> Result<Json<SessionList>, Failure> {
    let session = http::session(&state, &headers, &id).await?;
    let rows = sqlx::query("SELECT id,device_label,country,created_at,last_seen_at FROM sessions WHERE user_id=$1 AND expires_at>$2 AND idle_expires_at>$2 ORDER BY last_seen_at DESC")
        .bind(session.user_id).bind(state.clock.now()).fetch_all(state.pool.as_ref().expect("pool exists")).await.map_err(|_| Failure::new(ApiError::NotReady, &id))?;
    let items = rows
        .iter()
        .map(|row| {
            let row_id: Uuid = row.get("id");
            Session {
                id: row_id.to_string(),
                device_label: row.get("device_label"),
                country: row.get("country"),
                created_at: http::time(row.get("created_at")),
                last_seen_at: http::time(row.get("last_seen_at")),
                current: row_id == session.id,
            }
        })
        .collect();
    Ok(Json(SessionList { items }))
}

pub async fn session_revoke(
    State(state): State<AppState>,
    Extension(id): Extension<RequestId>,
    headers: HeaderMap,
    Path(session_id): Path<String>,
) -> Result<StatusCode, Failure> {
    let session = http::session(&state, &headers, &id).await?;
    let target = Uuid::parse_str(&session_id)
        .map_err(|_| Failure::new(ApiError::Validation("Session ID is invalid.".into()), &id))?;
    state
        .auth
        .as_ref()
        .expect("auth exists")
        .revoke_session(&session, target)
        .await
        .map_err(|error| Failure::auth(error, &id))?;
    Ok(StatusCode::NO_CONTENT)
}

pub async fn identities(
    State(state): State<AppState>,
    Extension(id): Extension<RequestId>,
    headers: HeaderMap,
) -> Result<Json<IdentityList>, Failure> {
    let session = http::session(&state, &headers, &id).await?;
    let rows = sqlx::query("SELECT provider,provider_login,email,email_verified FROM identities WHERE user_id=$1 ORDER BY provider")
        .bind(session.user_id).fetch_all(state.pool.as_ref().expect("pool exists")).await.map_err(|_| Failure::new(ApiError::NotReady, &id))?;
    Ok(Json(IdentityList {
        items: rows
            .iter()
            .map(|row| Identity {
                provider: row.get("provider"),
                provider_login: row.get("provider_login"),
                email: row.get("email"),
                email_verified: row.get("email_verified"),
            })
            .collect(),
    }))
}

pub async fn security_events(
    State(state): State<AppState>,
    Extension(id): Extension<RequestId>,
    headers: HeaderMap,
    http::ApiQuery(page): http::ApiQuery<http::PageQuery>,
) -> Result<Json<SecurityEvents>, Failure> {
    let session = http::session(&state, &headers, &id).await?;
    let offset = page.offset(&id)?;
    let rows = sqlx::query("SELECT id,kind,meta,created_at FROM audit_log WHERE user_id=$1 ORDER BY created_at DESC,id DESC LIMIT 101 OFFSET $2")
        .bind(session.user_id).bind(offset).fetch_all(state.pool.as_ref().expect("pool exists")).await.map_err(|_| Failure::new(ApiError::NotReady, &id))?;
    let has_more = rows.len() > 100;
    let items = rows
        .iter()
        .take(100)
        .map(|row| SecurityEvent {
            id: row.get::<Uuid, _>("id").to_string(),
            kind: row.get("kind"),
            meta: serde_json::from_value(row.get("meta")).unwrap_or_default(),
            created_at: http::time(row.get("created_at")),
        })
        .collect();
    Ok(Json(SecurityEvents {
        items,
        next_cursor: has_more.then(|| (offset + 100).to_string()),
    }))
}

pub async fn email_change_start(
    State(state): State<AppState>,
    Extension(id): Extension<RequestId>,
    headers: HeaderMap,
    peer: Option<Extension<axum::extract::ConnectInfo<std::net::SocketAddr>>>,
    ApiJson(body): ApiJson<EmailChange>,
) -> Result<(StatusCode, Json<Accepted>), Failure> {
    let actor = http::session(&state, &headers, &id).await?;
    state
        .auth
        .as_ref()
        .expect("auth exists")
        .email_change_start(&actor, &body.email, &http::meta(&state, &headers, peer))
        .await
        .map_err(|error| Failure::auth(error, &id))?;
    Ok((StatusCode::ACCEPTED, Json(Accepted { accepted: true })))
}
pub async fn email_change_verify(
    State(state): State<AppState>,
    Extension(id): Extension<RequestId>,
    headers: HeaderMap,
    peer: Option<Extension<axum::extract::ConnectInfo<std::net::SocketAddr>>>,
    ApiJson(body): ApiJson<EmailVerify>,
) -> Result<axum::response::Response, Failure> {
    use axum::response::IntoResponse;
    let actor = http::session(&state, &headers, &id).await?;
    let auth = state.auth.as_ref().expect("auth exists");
    let signin = auth
        .email_change_finish(
            &actor,
            &body.email,
            &body.code,
            &http::meta(&state, &headers, peer),
        )
        .await
        .map_err(|error| Failure::auth(error, &id))?;
    super::security::rotated(
        Json(Accepted { accepted: true }).into_response(),
        signin,
        auth,
        &id,
    )
}
pub async fn account_delete(
    State(state): State<AppState>,
    Extension(id): Extension<RequestId>,
    headers: HeaderMap,
) -> Result<Json<Deletion>, Failure> {
    let actor = http::session(&state, &headers, &id).await?;
    let delete_at = state
        .auth
        .as_ref()
        .expect("auth exists")
        .schedule_deletion(&actor)
        .await
        .map_err(|error| Failure::auth(error, &id))?;
    Ok(Json(Deletion {
        delete_at: http::time(delete_at),
    }))
}
