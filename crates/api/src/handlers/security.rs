use crate::{
    AppState, RequestId,
    http::{self, ApiJson, Failure},
    models,
};
use axum::{
    Extension, Json,
    extract::{ConnectInfo, State},
    http::{HeaderMap, HeaderValue, StatusCode, header},
    response::{IntoResponse, Response},
};
use cogore_auth::SignIn;
use cogore_common::error::ApiError;
use std::net::SocketAddr;

pub async fn totp_setup(
    State(state): State<AppState>,
    Extension(id): Extension<RequestId>,
    headers: HeaderMap,
) -> Result<Json<models::TotpSetup>, Failure> {
    let session = http::session(&state, &headers, &id).await?;
    let setup = state
        .auth
        .as_ref()
        .expect("auth exists")
        .setup_totp(&session)
        .await
        .map_err(|error| Failure::auth(error, &id))?;
    Ok(Json(models::TotpSetup {
        secret: setup.secret,
        otpauth_uri: setup.uri,
        qr_svg: setup.svg,
    }))
}

pub async fn totp_confirm(
    State(state): State<AppState>,
    Extension(id): Extension<RequestId>,
    headers: HeaderMap,
    peer: Option<Extension<ConnectInfo<SocketAddr>>>,
    ApiJson(body): ApiJson<models::Code>,
) -> Result<Response, Failure> {
    let session = http::session(&state, &headers, &id).await?;
    let auth = state.auth.as_ref().expect("auth exists");
    let result = auth
        .confirm_totp(&session, &body.code, &http::meta(&state, &headers, peer))
        .await
        .map_err(|error| Failure::auth(error, &id))?;
    rotated(
        Json(models::RecoveryCodes {
            codes: result.codes,
        })
        .into_response(),
        result.signin,
        auth,
        &id,
    )
}

pub async fn totp_remove(
    State(state): State<AppState>,
    Extension(id): Extension<RequestId>,
    headers: HeaderMap,
    peer: Option<Extension<ConnectInfo<SocketAddr>>>,
) -> Result<Response, Failure> {
    let session = http::session(&state, &headers, &id).await?;
    let auth = state.auth.as_ref().expect("auth exists");
    let signin = auth
        .remove_totp(&session, &http::meta(&state, &headers, peer))
        .await
        .map_err(|error| Failure::auth(error, &id))?;
    rotated(StatusCode::NO_CONTENT.into_response(), signin, auth, &id)
}

pub fn rotated(
    mut response: Response,
    signin: SignIn,
    auth: &cogore_auth::AuthService,
    id: &RequestId,
) -> Result<Response, Failure> {
    let SignIn::Session { token, .. } = signin else {
        return Err(Failure::new(ApiError::Internal, id));
    };
    response.headers_mut().insert(
        header::SET_COOKIE,
        HeaderValue::from_str(&auth.session_cookie(&token))
            .map_err(|_| Failure::new(ApiError::Internal, id))?,
    );
    Ok(response)
}

pub async fn mfa_verify(
    State(state): State<AppState>,
    Extension(id): Extension<RequestId>,
    headers: HeaderMap,
    peer: Option<Extension<ConnectInfo<SocketAddr>>>,
    ApiJson(body): ApiJson<models::MfaVerify>,
) -> Result<Response, Failure> {
    let auth = state
        .auth
        .as_ref()
        .ok_or_else(|| Failure::new(ApiError::NotConfigured, &id))?;
    let signin = auth
        .verify_mfa(
            &body.pending_token,
            matches!(body.method, models::MfaMethod::Recovery),
            &body.code,
            &http::meta(&state, &headers, peer),
        )
        .await
        .map_err(|error| Failure::auth(error, &id))?;
    super::auth::sign_in_response(&state, &id, signin).await
}

pub async fn step_up_email_start(
    State(state): State<AppState>,
    Extension(id): Extension<RequestId>,
    headers: HeaderMap,
    peer: Option<Extension<ConnectInfo<SocketAddr>>>,
    ApiJson(body): ApiJson<models::StepUpEmailStart>,
) -> Result<impl IntoResponse, Failure> {
    let session = http::session(&state, &headers, &id).await?;
    state
        .auth
        .as_ref()
        .expect("auth exists")
        .step_up_email_start(
            &session,
            &body.turnstile,
            &http::meta(&state, &headers, peer),
        )
        .await
        .map_err(|error| Failure::auth(error, &id))?;
    Ok((
        StatusCode::ACCEPTED,
        Json(models::Accepted { accepted: true }),
    ))
}

pub async fn step_up(
    State(state): State<AppState>,
    Extension(id): Extension<RequestId>,
    headers: HeaderMap,
    peer: Option<Extension<ConnectInfo<SocketAddr>>>,
    ApiJson(body): ApiJson<models::StepUp>,
) -> Result<Json<models::StepUpResult>, Failure> {
    let session = http::session(&state, &headers, &id).await?;
    let auth = state.auth.as_ref().expect("auth exists");
    let meta = http::meta(&state, &headers, peer);
    let until = match body.method {
        models::StepUpMethod::Totp => {
            auth.step_up_totp(&session, body.code.as_deref().unwrap_or_default(), &meta)
                .await
        }
        models::StepUpMethod::Email => {
            auth.step_up_email(&session, body.code.as_deref().unwrap_or_default(), &meta)
                .await
        }
        models::StepUpMethod::Passkey => match auth
            .passkey_auth_finish(
                Some(&session),
                None,
                body.challenge_id.as_deref().unwrap_or_default(),
                body.credential.unwrap_or(serde_json::Value::Null),
                &meta,
            )
            .await
            .map_err(|error| Failure::auth(error, &id))?
        {
            cogore_auth::passkey::PasskeyAuthentication::StepUp(until) => Ok(until),
            _ => Err(cogore_auth::AuthError::Internal),
        },
    }
    .map_err(|error| Failure::auth(error, &id))?;
    Ok(Json(models::StepUpResult {
        expires_at: http::time(until),
    }))
}

pub async fn recovery_codes(
    State(state): State<AppState>,
    Extension(id): Extension<RequestId>,
    headers: HeaderMap,
) -> Result<Json<models::RecoveryCodes>, Failure> {
    let session = http::session(&state, &headers, &id).await?;
    let codes = state
        .auth
        .as_ref()
        .expect("auth exists")
        .regenerate_recovery(&session)
        .await
        .map_err(|error| Failure::auth(error, &id))?;
    Ok(Json(models::RecoveryCodes { codes }))
}
