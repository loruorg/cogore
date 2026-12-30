mod client_ip;
pub mod metrics;
pub mod security;
pub mod serve;
pub mod visits;
pub use client_ip::client_ip;
use std::net::SocketAddr;

use axum::{
    Json,
    extract::{ConnectInfo, FromRequest, Request},
    http::HeaderMap,
    response::{IntoResponse, Response},
};
use cogore_auth::{AuthError, AuthSession, RequestMeta};
use cogore_common::error::ApiError;
use serde::de::DeserializeOwned;

use crate::{AppState, RequestId, problem_response};

pub struct Failure {
    pub error: ApiError,
    pub request_id: String,
}

impl Failure {
    pub fn new(error: ApiError, id: &RequestId) -> Self {
        Self {
            error,
            request_id: id.0.clone(),
        }
    }
    pub fn auth(error: AuthError, id: &RequestId) -> Self {
        let error = match error {
            AuthError::Invalid => ApiError::CodeInvalid,
            AuthError::Required => ApiError::Unauthorized,
            AuthError::StepUp => ApiError::StepUp,
            AuthError::RateLimited => ApiError::RateLimited,
            AuthError::BotCheck => ApiError::BotCheck,
            AuthError::EmailInvalid => ApiError::Validation("Email address is invalid.".into()),
            AuthError::NotConfigured => ApiError::NotConfigured,
            AuthError::Unavailable => ApiError::NotReady,
            AuthError::Internal => ApiError::Internal,
            AuthError::AgeRequired => ApiError::AgeRequired,
        };
        Self::new(error, id)
    }
}

impl IntoResponse for Failure {
    fn into_response(self) -> Response {
        problem_response(self.error, &self.request_id)
    }
}

pub struct ApiJson<T>(pub T);

impl<S: Send + Sync, T: DeserializeOwned> FromRequest<S> for ApiJson<T> {
    type Rejection = Failure;
    async fn from_request(request: Request, state: &S) -> Result<Self, Self::Rejection> {
        let id = request
            .extensions()
            .get::<RequestId>()
            .cloned()
            .unwrap_or(RequestId(String::new()));
        Json::<T>::from_request(request, state)
            .await
            .map(|Json(value)| Self(value))
            .map_err(|_| Failure::new(ApiError::Validation("JSON body is invalid.".into()), &id))
    }
}

pub fn cookie(headers: &HeaderMap) -> Option<&str> {
    if headers.get_all(axum::http::header::COOKIE).iter().count() != 1 {
        return None;
    }
    let mut values = headers
        .get(axum::http::header::COOKIE)?
        .to_str()
        .ok()?
        .split(';')
        .filter_map(|part| part.trim().strip_prefix("cg_session="));
    let token = values.next()?;
    if values.next().is_some() {
        None
    } else {
        Some(token)
    }
}

pub fn meta(
    state: &AppState,
    headers: &HeaderMap,
    peer: Option<axum::Extension<ConnectInfo<SocketAddr>>>,
) -> RequestMeta {
    let agent = headers
        .get(axum::http::header::USER_AGENT)
        .and_then(|value| value.to_str().ok())
        .unwrap_or_default();
    let label = if agent.contains("Mobile") {
        "Mobile browser"
    } else {
        "Browser"
    };
    RequestMeta {
        // Middleware already rejected malformed forwarded headers.
        ip: client_ip(
            headers,
            peer.map(|peer| peer.0.0),
            &state.config.trusted_proxy_cidrs,
        )
        .ok()
        .flatten()
        .map(|ip| ip.to_string())
        .unwrap_or_else(|| "unknown".into()),
        device_label: label.into(),
        country: None,
    }
}

pub async fn session(
    state: &AppState,
    headers: &HeaderMap,
    id: &RequestId,
) -> Result<AuthSession, Failure> {
    let auth = state
        .auth
        .as_ref()
        .ok_or_else(|| Failure::new(ApiError::NotConfigured, id))?;
    let token = cookie(headers).ok_or_else(|| Failure::new(ApiError::Unauthorized, id))?;
    auth.authenticate(token)
        .await
        .map_err(|error| Failure::auth(error, id))
}

pub fn time(value: time::OffsetDateTime) -> String {
    value
        .format(&time::format_description::well_known::Rfc3339)
        .expect("timestamp is valid")
}

pub struct ApiQuery<T>(pub T);
impl<S: Send + Sync, T: DeserializeOwned> axum::extract::FromRequestParts<S> for ApiQuery<T> {
    type Rejection = Failure;
    async fn from_request_parts(
        parts: &mut axum::http::request::Parts,
        state: &S,
    ) -> Result<Self, Self::Rejection> {
        let id = parts
            .extensions
            .get::<RequestId>()
            .cloned()
            .unwrap_or(RequestId(String::new()));
        axum::extract::Query::<T>::from_request_parts(parts, state)
            .await
            .map(|axum::extract::Query(value)| Self(value))
            .map_err(|_| {
                Failure::new(
                    ApiError::Validation("Query parameters are invalid.".into()),
                    &id,
                )
            })
    }
}
#[derive(serde::Deserialize)]
pub struct PageQuery {
    pub cursor: Option<String>,
}
impl PageQuery {
    pub fn offset(&self, id: &RequestId) -> Result<i64, Failure> {
        self.cursor
            .as_deref()
            .unwrap_or("0")
            .parse::<u32>()
            .ok()
            .filter(|offset| *offset <= 100_000)
            .map(i64::from)
            .ok_or_else(|| Failure::new(ApiError::Validation("Page cursor is invalid.".into()), id))
    }
}
