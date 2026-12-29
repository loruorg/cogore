//! A Telegram link lets a private quiz contribute to study progress. It is
//! never a sign-in credential, and creating one never enables reminders.
mod update;

use crate::{
    AppState, RequestId,
    http::{self, Failure},
};
use axum::{
    Extension, Json,
    body::Bytes,
    extract::State,
    http::{HeaderMap, StatusCode, header},
};
use cogore_auth::crypto;
use cogore_common::error::{ApiError, Problem};
use cogore_db::telegram as db;
use serde::Serialize;
use serde_json::Value;
use utoipa::ToSchema;

#[derive(Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct TelegramSettings {
    available: bool,
    linked: bool,
    #[schema(required = true)]
    hour_utc: Option<i16>,
}

#[derive(Serialize, ToSchema)]
pub struct TelegramLink {
    /// A single-use private start parameter. Do not store it on the device.
    token: String,
}

fn pool<'a>(state: &'a AppState, id: &RequestId) -> Result<&'a sqlx::PgPool, Failure> {
    state
        .pool
        .as_ref()
        .ok_or_else(|| Failure::new(ApiError::NotReady, id))
}

fn secret(state: &AppState) -> Option<&str> {
    state
        .config
        .telegram_webhook_secret
        .as_ref()
        .map(|s| s.expose())
        .filter(|s| {
            (32..=256).contains(&s.len())
                && s.bytes()
                    .all(|b| b.is_ascii_alphanumeric() || b"_-".contains(&b))
        })
}

#[utoipa::path(
    get,path="/v1/me/telegram",operation_id="telegram_settings",tag="game",
    description="Authorization: session. Read your Telegram connection and daily hour in UTC.",
    security(("session"=[])),responses((status=200,body=TelegramSettings),(status=401,body=Problem))
)]
pub async fn settings(
    State(state): State<AppState>,
    Extension(id): Extension<RequestId>,
    headers: HeaderMap,
) -> Result<Json<TelegramSettings>, Failure> {
    let actor = http::session(&state, &headers, &id).await?;
    let current = db::settings(pool(&state, &id)?, actor.user_id)
        .await
        .map_err(|_| Failure::new(ApiError::NotReady, &id))?;
    Ok(Json(TelegramSettings {
        available: secret(&state).is_some(),
        linked: current.is_some(),
        hour_utc: current.flatten(),
    }))
}

#[utoipa::path(
    post,path="/v1/me/telegram",operation_id="telegram_link",tag="game",
    description="Authorization: session. Issue a single-use link valid for ten minutes. Replaces any pending link.",
    params(("X-Cogore-CSRF"=String,Header,description="Required value: 1. The Origin must match the site.")),
    security(("session"=[])),responses((status=200,body=TelegramLink),(status=401,body=Problem),(status=403,body=Problem),(status=429,body=Problem))
)]
pub async fn link(
    State(state): State<AppState>,
    Extension(id): Extension<RequestId>,
    headers: HeaderMap,
) -> Result<([(header::HeaderName, &'static str); 1], Json<TelegramLink>), Failure> {
    let actor = http::session(&state, &headers, &id).await?;
    secret(&state).ok_or_else(|| Failure::new(ApiError::NotConfigured, &id))?;
    state
        .auth
        .as_ref()
        .ok_or_else(|| Failure::new(ApiError::NotConfigured, &id))?
        .rate_limit("telegram.link", actor.user_id.as_bytes(), 10, 600)
        .await
        .map_err(|e| Failure::auth(e, &id))?;
    let token = crypto::token().map_err(|_| Failure::new(ApiError::Internal, &id))?;
    if !db::create_link(
        pool(&state, &id)?,
        actor.user_id,
        &crypto::digest(token.as_bytes()),
    )
    .await
    .map_err(|_| Failure::new(ApiError::NotReady, &id))?
    {
        return Err(Failure::new(
            ApiError::Validation("Refresh your Telegram settings.".into()),
            &id,
        ));
    }
    Ok((
        [(header::CACHE_CONTROL, "private, no-store")],
        Json(TelegramLink { token }),
    ))
}

#[utoipa::path(
    delete,path="/v1/me/telegram",operation_id="telegram_unlink",tag="game",
    description="Authorization: session. Cancel pending links, stop reminders and remove the chat.",
    params(("X-Cogore-CSRF"=String,Header,description="Required value: 1. The Origin must match the site.")),
    security(("session"=[])),responses((status=204,description="Disconnected"),(status=401,body=Problem),(status=403,body=Problem))
)]
pub async fn unlink(
    State(state): State<AppState>,
    Extension(id): Extension<RequestId>,
    headers: HeaderMap,
) -> Result<StatusCode, Failure> {
    let actor = http::session(&state, &headers, &id).await?;
    db::unlink(pool(&state, &id)?, actor.user_id)
        .await
        .map_err(|_| Failure::new(ApiError::NotReady, &id))?;
    Ok(StatusCode::NO_CONTENT)
}

pub(crate) fn verified(state: &AppState, headers: &HeaderMap) -> bool {
    authentic(headers, secret(state))
}

fn authentic(headers: &HeaderMap, expected: Option<&str>) -> bool {
    const HEADER: &str = "x-telegram-bot-api-secret-token";
    let mut tokens = headers.get_all(HEADER).iter();
    let (Some(token), None, Some(secret)) = (tokens.next(), tokens.next(), expected) else {
        return false;
    };
    blake3::hash(token.as_bytes()) == blake3::hash(secret.as_bytes())
}

#[utoipa::path(
    post,path="/v1/telegram/webhook",operation_id="telegram_webhook",tag="game",
    description="Authorization: Telegram webhook secret. Each update ID is processed once.",
    params(("X-Telegram-Bot-Api-Secret-Token"=String,Header,description="Webhook secret")),
    request_body=Object,
    responses((status=200,description="Accepted",body=Object),(status=400,body=Problem),(status=403,body=Problem),(status=503,body=Problem))
)]
pub async fn webhook(
    State(state): State<AppState>,
    Extension(id): Extension<RequestId>,
    headers: HeaderMap,
    body: Bytes,
) -> Result<Json<Value>, Failure> {
    if !verified(&state, &headers) {
        return Err(Failure::new(ApiError::Forbidden, &id));
    }
    let invalid = || {
        Failure::new(
            ApiError::Validation("Send a Telegram update with an update ID.".into()),
            &id,
        )
    };
    let update: Value = serde_json::from_slice(&body).map_err(|_| invalid())?;
    let number = update["update_id"]
        .as_i64()
        .filter(|n| *n >= 0)
        .ok_or_else(invalid)?;
    update::apply(pool(&state, &id)?, number, &update)
        .await
        .map(Json)
        .map_err(|_| Failure::new(ApiError::NotReady, &id))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn missing_wrong_and_duplicate_secrets_fail_closed() {
        let mut headers = HeaderMap::new();
        assert!(!authentic(&headers, Some("ok")));
        headers.insert("x-telegram-bot-api-secret-token", "ok".parse().unwrap());
        assert!(!authentic(&headers, None));
        assert!(!authentic(&headers, Some("no")));
        assert!(authentic(&headers, Some("ok")));
        headers.append("x-telegram-bot-api-secret-token", "ok".parse().unwrap());
        assert!(!authentic(&headers, Some("ok")));
    }
}

#[cfg(all(test, feature = "integration-tests"))]
mod integration;
