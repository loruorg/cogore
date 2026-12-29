use crate::{
    AppState, RequestId,
    http::{self, ApiJson, Failure},
    models,
};
use axum::{
    Extension, Json,
    extract::{ConnectInfo, State},
    http::{HeaderMap, StatusCode},
    response::{IntoResponse, Response},
};
use cogore_common::error::ApiError;
use std::net::SocketAddr;

pub async fn recovery_start(
    State(state): State<AppState>,
    Extension(id): Extension<RequestId>,
    headers: HeaderMap,
    peer: Option<Extension<ConnectInfo<SocketAddr>>>,
    ApiJson(body): ApiJson<models::EmailStart>,
) -> Result<impl IntoResponse, Failure> {
    let auth = state
        .auth
        .as_ref()
        .ok_or_else(|| Failure::new(ApiError::NotConfigured, &id))?;
    auth.start_email(
        &body.email,
        &body.locale,
        &body.turnstile,
        cogore_auth::EmailPurpose::Recovery,
        None,
        &http::meta(&state, &headers, peer),
    )
    .await
    .map_err(|error| Failure::auth(error, &id))?;
    Ok((
        StatusCode::ACCEPTED,
        Json(models::Accepted { accepted: true }),
    ))
}
pub async fn recovery_verify(
    State(state): State<AppState>,
    Extension(id): Extension<RequestId>,
    headers: HeaderMap,
    peer: Option<Extension<ConnectInfo<SocketAddr>>>,
    ApiJson(body): ApiJson<models::EmailVerify>,
) -> Result<impl IntoResponse, Failure> {
    let auth = state
        .auth
        .as_ref()
        .ok_or_else(|| Failure::new(ApiError::NotConfigured, &id))?;
    let result = auth
        .recovery_verify(&body.email, &body.code, &http::meta(&state, &headers, peer))
        .await
        .map_err(|error| Failure::auth(error, &id))?;
    Ok((
        StatusCode::ACCEPTED,
        Json(models::RecoveryWait {
            recovery_token: result.token,
            eligible_at: http::time(result.eligible_at),
            expires_at: http::time(result.expires_at),
        }),
    ))
}
pub async fn recovery_status(
    State(state): State<AppState>,
    Extension(id): Extension<RequestId>,
    ApiJson(query): ApiJson<models::RecoveryStatusRequest>,
) -> Result<Json<models::RecoveryStatus>, Failure> {
    let auth = state
        .auth
        .as_ref()
        .ok_or_else(|| Failure::new(ApiError::NotConfigured, &id))?;
    let result = auth
        .recovery_status(&query.recovery_token)
        .await
        .map_err(|error| Failure::auth(error, &id))?;
    let status = match result.state {
        "waiting" => models::RecoveryState::Waiting,
        "ready" => models::RecoveryState::Ready,
        "complete" => models::RecoveryState::Complete,
        "cancelled" => models::RecoveryState::Cancelled,
        _ => models::RecoveryState::Expired,
    };
    Ok(Json(models::RecoveryStatus {
        state: status,
        eligible_at: http::time(result.eligible_at),
        expires_at: http::time(result.expires_at),
    }))
}
pub async fn recovery_finish(
    State(state): State<AppState>,
    Extension(id): Extension<RequestId>,
    headers: HeaderMap,
    peer: Option<Extension<ConnectInfo<SocketAddr>>>,
    ApiJson(body): ApiJson<models::RecoveryFinish>,
) -> Result<Response, Failure> {
    let auth = state
        .auth
        .as_ref()
        .ok_or_else(|| Failure::new(ApiError::NotConfigured, &id))?;
    let result = auth
        .recovery_finish(
            &body.recovery_token,
            &body.code,
            &http::meta(&state, &headers, peer),
        )
        .await
        .map_err(|error| Failure::auth(error, &id))?;
    super::auth::sign_in_response(&state, &id, result).await
}
pub async fn recovery_finish_start(
    State(state): State<AppState>,
    Extension(id): Extension<RequestId>,
    headers: HeaderMap,
    peer: Option<Extension<ConnectInfo<SocketAddr>>>,
    ApiJson(body): ApiJson<models::RecoveryFinishStart>,
) -> Result<impl IntoResponse, Failure> {
    let auth = state
        .auth
        .as_ref()
        .ok_or_else(|| Failure::new(ApiError::NotConfigured, &id))?;
    let locale = serde_json::to_value(body.locale).expect("locale is serializable");
    auth.recovery_finish_start(
        &body.recovery_token,
        &body.turnstile,
        locale.as_str().expect("locale is a string"),
        &http::meta(&state, &headers, peer),
    )
    .await
    .map_err(|e| Failure::auth(e, &id))?;
    Ok((
        StatusCode::ACCEPTED,
        Json(models::Accepted { accepted: true }),
    ))
}
pub async fn recovery_cancel_session(
    State(state): State<AppState>,
    Extension(id): Extension<RequestId>,
    headers: HeaderMap,
) -> Result<StatusCode, Failure> {
    let session = http::session(&state, &headers, &id).await?;
    state
        .auth
        .as_ref()
        .expect("auth exists")
        .recovery_cancel_session(&session)
        .await
        .map_err(|e| Failure::auth(e, &id))?;
    Ok(StatusCode::NO_CONTENT)
}
pub async fn recovery_cancel(
    State(state): State<AppState>,
    Extension(id): Extension<RequestId>,
    ApiJson(body): ApiJson<models::RecoveryCancel>,
) -> Result<StatusCode, Failure> {
    let auth = state
        .auth
        .as_ref()
        .ok_or_else(|| Failure::new(ApiError::NotConfigured, &id))?;
    auth.recovery_cancel(&body.cancel_token)
        .await
        .map_err(|error| Failure::auth(error, &id))?;
    Ok(StatusCode::NO_CONTENT)
}
