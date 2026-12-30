use crate::{
    AppState, RequestId,
    http::{self, ApiJson, Failure},
    models,
};
use axum::{
    Extension, Json,
    extract::{ConnectInfo, Path, State},
    http::{HeaderMap, StatusCode},
    response::{IntoResponse, Response},
};
use cogore_auth::{
    AuthService,
    passkey::{PasskeyAuthentication, PasskeyFinish, PasskeyInfo},
};
use cogore_common::error::ApiError;
use std::net::SocketAddr;

fn service<'a>(state: &'a AppState, id: &RequestId) -> Result<&'a AuthService, Failure> {
    state
        .auth
        .as_deref()
        .ok_or_else(|| Failure::new(ApiError::NotConfigured, id))
}
fn challenge(value: cogore_auth::passkey::PasskeyChallenge) -> Json<models::PasskeyChallenge> {
    Json(models::PasskeyChallenge {
        challenge_id: value.id,
        public_key: value.public_key,
    })
}
fn info(key: PasskeyInfo) -> models::Passkey {
    models::Passkey {
        id: key.id.to_string(),
        name: key.name,
        created_at: http::time(key.created_at),
        last_used_at: key.last_used_at.map(http::time),
    }
}
async fn authentication(
    state: &AppState,
    id: &RequestId,
    result: PasskeyAuthentication,
) -> Result<Response, Failure> {
    match result {
        PasskeyAuthentication::Signin(signin) => {
            super::auth::sign_in_response(state, id, signin).await
        }
        PasskeyAuthentication::StepUp(until) => Ok(Json(models::StepUpResult {
            expires_at: http::time(until),
        })
        .into_response()),
    }
}

pub async fn passkey_signup_start(
    State(state): State<AppState>,
    Extension(id): Extension<RequestId>,
    headers: HeaderMap,
    peer: Option<Extension<ConnectInfo<SocketAddr>>>,
    ApiJson(body): ApiJson<models::PasskeySignup>,
) -> Result<Json<models::PasskeyChallenge>, Failure> {
    Ok(challenge(
        service(&state, &id)?
            .passkey_signup_start(
                &body.locale,
                &body.turnstile,
                body.age_confirmed == Some(true),
                &http::meta(&state, &headers, peer),
            )
            .await
            .map_err(|error| Failure::auth(error, &id))?,
    ))
}
pub async fn passkey_signup_finish(
    State(state): State<AppState>,
    Extension(id): Extension<RequestId>,
    headers: HeaderMap,
    peer: Option<Extension<ConnectInfo<SocketAddr>>>,
    ApiJson(body): ApiJson<models::PasskeyFinish>,
) -> Result<Response, Failure> {
    let PasskeyFinish::Signup {
        signin,
        recovery_codes,
    } = service(&state, &id)?
        .passkey_register_finish(
            None,
            &body.challenge_id,
            body.credential,
            &http::meta(&state, &headers, peer),
        )
        .await
        .map_err(|error| Failure::auth(error, &id))?
    else {
        return Err(Failure::new(ApiError::Internal, &id));
    };
    state.count_sign_up(&signin, &headers, peer);
    super::auth::sign_in_response_with_codes(&state, &id, signin, Some(recovery_codes)).await
}
pub async fn passkey_register_start(
    State(state): State<AppState>,
    Extension(id): Extension<RequestId>,
    headers: HeaderMap,
    peer: Option<Extension<ConnectInfo<SocketAddr>>>,
    ApiJson(body): ApiJson<models::PasskeyStart>,
) -> Result<Json<models::PasskeyChallenge>, Failure> {
    let actor = http::session(&state, &headers, &id).await?;
    let user = super::account::load_user(&state, actor.user_id, &id).await?;
    Ok(challenge(
        service(&state, &id)?
            .passkey_register_start(
                Some(&actor),
                body.name.as_deref(),
                &user.locale,
                None,
                &http::meta(&state, &headers, peer),
            )
            .await
            .map_err(|error| Failure::auth(error, &id))?,
    ))
}
pub async fn passkey_register_finish(
    State(state): State<AppState>,
    Extension(id): Extension<RequestId>,
    headers: HeaderMap,
    peer: Option<Extension<ConnectInfo<SocketAddr>>>,
    ApiJson(body): ApiJson<models::PasskeyFinish>,
) -> Result<Response, Failure> {
    let actor = http::session(&state, &headers, &id).await?;
    let auth = service(&state, &id)?;
    let PasskeyFinish::Registered {
        key,
        signin,
        recovery_codes,
    } = auth
        .passkey_register_finish(
            Some(&actor),
            &body.challenge_id,
            body.credential,
            &http::meta(&state, &headers, peer),
        )
        .await
        .map_err(|error| Failure::auth(error, &id))?
    else {
        return Err(Failure::new(ApiError::Internal, &id));
    };
    super::security::rotated(
        Json(models::PasskeyRegistration {
            passkey: info(key),
            recovery_codes,
        })
        .into_response(),
        signin,
        auth,
        &id,
    )
}
pub async fn passkey_login_start(
    State(state): State<AppState>,
    Extension(id): Extension<RequestId>,
    headers: HeaderMap,
    peer: Option<Extension<ConnectInfo<SocketAddr>>>,
) -> Result<Json<models::PasskeyChallenge>, Failure> {
    Ok(challenge(
        service(&state, &id)?
            .passkey_auth_start(None, None, &http::meta(&state, &headers, peer))
            .await
            .map_err(|error| Failure::auth(error, &id))?,
    ))
}
pub async fn passkey_login_finish(
    State(state): State<AppState>,
    Extension(id): Extension<RequestId>,
    headers: HeaderMap,
    peer: Option<Extension<ConnectInfo<SocketAddr>>>,
    ApiJson(body): ApiJson<models::PasskeyFinish>,
) -> Result<Response, Failure> {
    let result = service(&state, &id)?
        .passkey_auth_finish(
            None,
            None,
            &body.challenge_id,
            body.credential,
            &http::meta(&state, &headers, peer),
        )
        .await
        .map_err(|error| Failure::auth(error, &id))?;
    authentication(&state, &id, result).await
}
pub async fn mfa_passkey_start(
    State(state): State<AppState>,
    Extension(id): Extension<RequestId>,
    headers: HeaderMap,
    peer: Option<Extension<ConnectInfo<SocketAddr>>>,
    ApiJson(body): ApiJson<models::PendingMfa>,
) -> Result<Json<models::PasskeyChallenge>, Failure> {
    Ok(challenge(
        service(&state, &id)?
            .passkey_auth_start(
                None,
                Some(&body.pending_token),
                &http::meta(&state, &headers, peer),
            )
            .await
            .map_err(|error| Failure::auth(error, &id))?,
    ))
}
pub async fn mfa_passkey_finish(
    State(state): State<AppState>,
    Extension(id): Extension<RequestId>,
    headers: HeaderMap,
    peer: Option<Extension<ConnectInfo<SocketAddr>>>,
    ApiJson(body): ApiJson<models::MfaPasskeyFinish>,
) -> Result<Response, Failure> {
    let result = service(&state, &id)?
        .passkey_auth_finish(
            None,
            Some(&body.pending_token),
            &body.challenge_id,
            body.credential,
            &http::meta(&state, &headers, peer),
        )
        .await
        .map_err(|error| Failure::auth(error, &id))?;
    authentication(&state, &id, result).await
}
pub async fn step_up_passkey_start(
    State(state): State<AppState>,
    Extension(id): Extension<RequestId>,
    headers: HeaderMap,
    peer: Option<Extension<ConnectInfo<SocketAddr>>>,
) -> Result<Json<models::PasskeyChallenge>, Failure> {
    let actor = http::session(&state, &headers, &id).await?;
    Ok(challenge(
        service(&state, &id)?
            .passkey_auth_start(Some(&actor), None, &http::meta(&state, &headers, peer))
            .await
            .map_err(|error| Failure::auth(error, &id))?,
    ))
}
pub async fn step_up_passkey_finish(
    State(state): State<AppState>,
    Extension(id): Extension<RequestId>,
    headers: HeaderMap,
    peer: Option<Extension<ConnectInfo<SocketAddr>>>,
    ApiJson(body): ApiJson<models::PasskeyFinish>,
) -> Result<Response, Failure> {
    let actor = http::session(&state, &headers, &id).await?;
    let result = service(&state, &id)?
        .passkey_auth_finish(
            Some(&actor),
            None,
            &body.challenge_id,
            body.credential,
            &http::meta(&state, &headers, peer),
        )
        .await
        .map_err(|error| Failure::auth(error, &id))?;
    authentication(&state, &id, result).await
}
pub async fn passkeys(
    State(state): State<AppState>,
    Extension(id): Extension<RequestId>,
    headers: HeaderMap,
) -> Result<Json<models::PasskeyList>, Failure> {
    let actor = http::session(&state, &headers, &id).await?;
    let items = service(&state, &id)?
        .passkeys(&actor)
        .await
        .map_err(|error| Failure::auth(error, &id))?
        .into_iter()
        .map(info)
        .collect();
    Ok(Json(models::PasskeyList { items }))
}
pub async fn passkey_remove(
    State(state): State<AppState>,
    Extension(id): Extension<RequestId>,
    headers: HeaderMap,
    peer: Option<Extension<ConnectInfo<SocketAddr>>>,
    Path(key): Path<String>,
) -> Result<Response, Failure> {
    let actor = http::session(&state, &headers, &id).await?;
    let auth = service(&state, &id)?;
    let key = key
        .parse()
        .map_err(|_| Failure::new(ApiError::Validation("Invalid passkey ID".into()), &id))?;
    let signin = auth
        .passkey_remove(&actor, key, &http::meta(&state, &headers, peer))
        .await
        .map_err(|error| Failure::auth(error, &id))?;
    super::security::rotated(StatusCode::NO_CONTENT.into_response(), signin, auth, &id)
}
