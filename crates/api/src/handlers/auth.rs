use std::net::SocketAddr;

use axum::{
    Extension, Json,
    extract::{ConnectInfo, State},
    http::{HeaderMap, HeaderValue, StatusCode, header},
    response::{IntoResponse, Redirect, Response},
};
use cogore_auth::{EmailPurpose, SignIn};
use cogore_common::error::ApiError;
use serde::Deserialize;

use crate::{
    AppState, RequestId,
    http::{self, ApiJson, Failure},
    models,
};

pub async fn email_start(
    State(state): State<AppState>,
    Extension(id): Extension<RequestId>,
    headers: HeaderMap,
    peer: Option<axum::Extension<ConnectInfo<SocketAddr>>>,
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
        EmailPurpose::Signin,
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

pub async fn email_verify(
    State(state): State<AppState>,
    Extension(id): Extension<RequestId>,
    headers: HeaderMap,
    peer: Option<axum::Extension<ConnectInfo<SocketAddr>>>,
    ApiJson(body): ApiJson<models::EmailVerify>,
) -> Result<Response, Failure> {
    let auth = state
        .auth
        .as_ref()
        .ok_or_else(|| Failure::new(ApiError::NotConfigured, &id))?;
    let result = auth
        .verify_email(
            &body.email,
            &body.code,
            body.age_confirmed == Some(true),
            &http::meta(&state, &headers, peer),
        )
        .await
        .map_err(|error| Failure::auth(error, &id))?;
    state.count_sign_up(&result, &headers, peer);
    sign_in_response(&state, &id, result).await
}

pub async fn sign_in_response(
    state: &AppState,
    id: &RequestId,
    result: SignIn,
) -> Result<Response, Failure> {
    sign_in_response_with_codes(state, id, result, None).await
}
pub async fn sign_in_response_with_codes(
    state: &AppState,
    id: &RequestId,
    result: SignIn,
    recovery_codes: Option<Vec<String>>,
) -> Result<Response, Failure> {
    match result {
        SignIn::Mfa { pending_token } => Ok(Json(models::AuthResult {
            recovery_codes: None,
            needs2fa: true,
            pending_token: Some(pending_token),
            user: None,
        })
        .into_response()),
        SignIn::Session { token, session, .. } => {
            let user = super::account::load_user(state, session.user_id, id).await?;
            let mut response = Json(models::AuthResult {
                recovery_codes,
                needs2fa: false,
                pending_token: None,
                user: Some(user),
            })
            .into_response();
            let cookie = state
                .auth
                .as_ref()
                .expect("auth exists")
                .session_cookie(&token);
            response.headers_mut().insert(
                header::SET_COOKIE,
                HeaderValue::from_str(&cookie).map_err(|_| Failure::new(ApiError::Internal, id))?,
            );
            Ok(response)
        }
    }
}

#[derive(Deserialize)]
pub struct MagicQuery {
    t: Option<String>,
}

pub async fn email_link(
    State(state): State<AppState>,
    Extension(id): Extension<RequestId>,
    http::ApiQuery(query): http::ApiQuery<MagicQuery>,
) -> Result<Response, Failure> {
    // Compatibility redirect only. Mail scanners cannot consume a code or set a session.
    let token = query.t.unwrap_or_default();
    if token.len() > 512
        || !token
            .bytes()
            .all(|c| c.is_ascii_alphanumeric() || b"-_".contains(&c))
    {
        return Err(Failure::new(
            ApiError::Validation("Invalid link token".into()),
            &id,
        ));
    }
    Ok(Redirect::to(&format!(
        "{}/signin/link#t={}",
        state.config.public_site_url.trim_end_matches('/'),
        token
    ))
    .into_response())
}
pub async fn email_link_preview(
    State(state): State<AppState>,
    Extension(id): Extension<RequestId>,
    headers: HeaderMap,
    peer: Option<axum::Extension<ConnectInfo<SocketAddr>>>,
    ApiJson(body): ApiJson<models::EmailLink>,
) -> Result<Json<models::EmailLinkPreview>, Failure> {
    let auth = state
        .auth
        .as_ref()
        .ok_or_else(|| Failure::new(ApiError::NotConfigured, &id))?;
    let (masked_email, expires_at) = auth
        .preview_magic(&body.t, &http::meta(&state, &headers, peer))
        .await
        .map_err(|e| Failure::auth(e, &id))?;
    Ok(Json(models::EmailLinkPreview {
        masked_email,
        expires_at: http::time(expires_at),
    }))
}
pub async fn email_link_post(
    State(state): State<AppState>,
    Extension(id): Extension<RequestId>,
    headers: HeaderMap,
    peer: Option<axum::Extension<ConnectInfo<SocketAddr>>>,
    ApiJson(body): ApiJson<models::EmailLink>,
) -> Result<Response, Failure> {
    let auth = state
        .auth
        .as_ref()
        .ok_or_else(|| Failure::new(ApiError::NotConfigured, &id))?;
    let outcome = auth
        .verify_magic(
            &body.t,
            body.age_confirmed == Some(true),
            &http::meta(&state, &headers, peer),
        )
        .await
        .map_err(|e| Failure::auth(e, &id))?;
    state.count_sign_up(&outcome, &headers, peer);
    sign_in_response(&state, &id, outcome).await
}

pub async fn logout(
    State(state): State<AppState>,
    Extension(id): Extension<RequestId>,
    headers: HeaderMap,
) -> Result<Response, Failure> {
    let session = http::session(&state, &headers, &id).await?;
    let auth = state.auth.as_ref().expect("auth exists");
    auth.revoke_session(&session, session.id)
        .await
        .map_err(|error| Failure::auth(error, &id))?;
    cleared(auth.clear_cookie(), &id)
}

pub async fn logout_all(
    State(state): State<AppState>,
    Extension(id): Extension<RequestId>,
    headers: HeaderMap,
) -> Result<Response, Failure> {
    let session = http::session(&state, &headers, &id).await?;
    let auth = state.auth.as_ref().expect("auth exists");
    auth.revoke_all(&session)
        .await
        .map_err(|error| Failure::auth(error, &id))?;
    cleared(auth.clear_cookie(), &id)
}

fn cleared(cookie: String, id: &RequestId) -> Result<Response, Failure> {
    let mut response = StatusCode::NO_CONTENT.into_response();
    response.headers_mut().insert(
        header::SET_COOKIE,
        HeaderValue::from_str(&cookie).map_err(|_| Failure::new(ApiError::Internal, id))?,
    );
    Ok(response)
}
