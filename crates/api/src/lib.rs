use axum::{
    Extension, Json, Router,
    body::{Body, to_bytes},
    extract::{MatchedPath, Request, State},
    http::{HeaderValue, Method, StatusCode, header},
    middleware::{self, Next},
    response::{IntoResponse, Response},
    routing::get,
};
use cogore_common::{config::Config, error::ApiError};
use tower_http::cors::CorsLayer;

pub mod content;
pub mod handlers;
pub mod http;
pub mod state;
pub mod storage;
pub use state::AppState;
pub mod models;
pub mod openapi;
pub mod routes;
mod routing;

#[derive(Clone)]
pub struct RequestId(pub String);

pub fn problem_response(error: ApiError, request_id: &str) -> Response {
    let status = StatusCode::from_u16(error.status()).unwrap_or(StatusCode::INTERNAL_SERVER_ERROR);
    let mut response = (status, Json(error.problem(request_id))).into_response();
    response.headers_mut().insert(
        header::CONTENT_TYPE,
        HeaderValue::from_static("application/problem+json"),
    );
    response
}

/// The crate version. All manifests keep one release version (docs/release.md).
pub const VERSION: &str = env!("CARGO_PKG_VERSION");

/// The Git revision that the release image sets in `COGORE_REVISION`, or `unknown`.
pub fn revision() -> &'static str {
    cogore_common::config::build_revision()
}

/// Liveness with the build identity. It contains no secret or host data.
#[derive(Clone, Debug, serde::Serialize, serde::Deserialize, utoipa::ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct Liveness {
    pub status: String,
    pub version: String,
    pub revision: String,
}

#[utoipa::path(get, path = "/healthz", tag = "operations", responses((status = 200, description = "Process is alive", body = Liveness)))]
pub async fn health() -> Json<Liveness> {
    Json(Liveness {
        status: "alive".into(),
        version: VERSION.into(),
        revision: revision().into(),
    })
}

/// Each storage check of [`storage_ready`] ends in this time. The container health check
/// waits 3 seconds.
pub const READY_CHECK_TIMEOUT: std::time::Duration = std::time::Duration::from_secs(2);

/// True when Postgres and Redis answer. `/readyz` and the readiness guard use it.
pub async fn storage_ready(state: &AppState) -> bool {
    let (Some(pool), Some(redis)) = (&state.pool, &state.redis) else {
        return false;
    };
    let database = tokio::time::timeout(READY_CHECK_TIMEOUT, cogore_db::ready(pool));
    let (database, cache) = tokio::join!(database, redis.ping(READY_CHECK_TIMEOUT));
    database.unwrap_or(false) && cache
}

#[utoipa::path(get, path = "/readyz", tag = "operations", responses((status = 200, description = "Postgres and Redis are available", body = models::Health), (status = 503, description = "Storage is unavailable", body = cogore_common::error::Problem, content_type = "application/problem+json")))]
pub async fn ready(State(state): State<AppState>, Extension(id): Extension<RequestId>) -> Response {
    if storage_ready(&state).await {
        Json(models::Health {
            status: "ready".into(),
        })
        .into_response()
    } else {
        problem_response(ApiError::NotReady, &id.0)
    }
}

async fn fallback(Extension(id): Extension<RequestId>) -> Response {
    problem_response(ApiError::NotFound, &id.0)
}

async fn request_context(mut request: Request, next: Next) -> Response {
    let id = uuid::Uuid::now_v7().to_string();
    request.extensions_mut().insert(RequestId(id.clone()));
    let method = request.method().clone();
    // Route templates keep tokens, user handles, and IDs out of logs.
    let path = request
        .extensions()
        .get::<MatchedPath>()
        .map(|path| path.as_str())
        .unwrap_or("unmatched")
        .to_owned();
    let started = std::time::Instant::now();
    let mut response = next.run(request).await;
    response.headers_mut().insert(
        "x-request-id",
        HeaderValue::from_str(&id).expect("UUID is a header value"),
    );
    response.headers_mut().insert(
        header::REFERRER_POLICY,
        HeaderValue::from_static("no-referrer"),
    );
    response.headers_mut().insert(
        header::X_CONTENT_TYPE_OPTIONS,
        HeaderValue::from_static("nosniff"),
    );
    if !response.headers().contains_key(header::CACHE_CONTROL) {
        response
            .headers_mut()
            .insert(header::CACHE_CONTROL, HeaderValue::from_static("no-store"));
    }
    if path == "/v1/unsubscribe/{token}" {
        // Include early body/rate-limit failures from the request guard.
        response.headers_mut().insert(
            "x-robots-tag",
            HeaderValue::from_static("noindex, nofollow"),
        );
    }
    http::security::apply_headers(&path, response.headers_mut());
    http::metrics::record(
        &method,
        &path,
        response.status().as_u16(),
        started.elapsed(),
    );
    tracing::info!(request_id = %id, %method, %path, status = response.status().as_u16(), duration_ms = started.elapsed().as_millis(), "request");
    response
}

async fn request_guard(State(state): State<AppState>, request: Request, next: Next) -> Response {
    let id = request
        .extensions()
        .get::<RequestId>()
        .expect("request context is installed")
        .0
        .clone();
    let changes_state = !matches!(
        *request.method(),
        Method::GET | Method::HEAD | Method::OPTIONS
    );
    let route = request
        .extensions()
        .get::<MatchedPath>()
        .map(|path| path.as_str().to_owned());
    let unsubscribe = route.as_deref() == Some("/v1/unsubscribe/{token}");
    // The upload command runs outside the browser. Its bearer token is the
    // proof, and it sends no cookie, so it needs no Origin or CSRF header.
    let code_upload = route.as_deref() == Some("/v1/code/sessions/{id}/bundle");
    // Discord sends all interactions from a few addresses and signs each one.
    let discord = route.as_deref() == Some("/v1/discord/interactions");
    let telegram = route.as_deref() == Some("/v1/telegram/webhook")
        && handlers::telegram::verified(&state, request.headers());
    if changes_state
        && request.uri().path().starts_with("/v1/")
        && !unsubscribe
        && !code_upload
        && !discord
        && !telegram
    {
        let origin = request
            .headers()
            .get(header::ORIGIN)
            .and_then(|value| value.to_str().ok());
        let csrf = request
            .headers()
            .get("x-cogore-csrf")
            .and_then(|value| value.to_str().ok());
        if request.headers().get_all(header::ORIGIN).iter().count() != 1
            || request.headers().get_all("x-cogore-csrf").iter().count() != 1
            || origin != Some(state.config.public_site_url.as_str())
            || csrf != Some("1")
        {
            return problem_response(ApiError::Csrf, &id);
        }
    }
    let ip = match crate::http::client_ip(
        request.headers(),
        request
            .extensions()
            .get::<axum::extract::ConnectInfo<std::net::SocketAddr>>()
            .map(|peer| peer.0),
        &state.config.trusted_proxy_cidrs,
    ) {
        Ok(ip) => ip
            .map(|ip| ip.to_string())
            .unwrap_or_else(|| "unknown".into()),
        Err(error) => return problem_response(error, &id),
    };
    if request.uri().path().starts_with("/v1/")
        && !discord
        && !telegram
        && let Some(auth) = state.auth.as_ref()
        && let Err(error) = auth
            .rate_limit("default", &auth.ip_hash(&ip), 600, 600)
            .await
    {
        return crate::http::Failure::auth(error, &RequestId(id)).into_response();
    }
    let path = request.uri().path();
    let limit = if unsubscribe {
        64
    } else if code_upload {
        300 * 1024
    } else if path == "/v1/boards" || (path.starts_with("/v1/boards/") && path.ends_with("/claim"))
    {
        2 * 1024 * 1024
    } else {
        256 * 1024
    };
    let (parts, body) = request.into_parts();
    match to_bytes(body, limit).await {
        Ok(bytes) => {
            next.run(Request::from_parts(parts, Body::from(bytes)))
                .await
        }
        Err(_) => problem_response(ApiError::PayloadTooLarge, &id),
    }
}

pub fn app(config: Config) -> Result<Router, axum::http::header::InvalidHeaderValue> {
    app_with_state(AppState::without_storage(config))
}

pub fn app_with_state(state: AppState) -> Result<Router, axum::http::header::InvalidHeaderValue> {
    let origin = HeaderValue::from_str(&state.config.public_site_url)?;
    let cors = CorsLayer::new()
        .allow_origin(origin)
        .allow_credentials(true)
        .allow_methods([
            Method::GET,
            Method::HEAD,
            Method::POST,
            Method::PATCH,
            Method::PUT,
            Method::DELETE,
            Method::OPTIONS,
        ])
        .allow_headers([
            header::CONTENT_TYPE,
            axum::http::HeaderName::from_static("x-cogore-csrf"),
            axum::http::HeaderName::from_static("idempotency-key"),
            axum::http::HeaderName::from_static("challenge-attempt"),
            axum::http::HeaderName::from_static("content-version"),
            axum::http::HeaderName::from_static(handlers::code::GUEST_HEADER),
        ])
        .expose_headers([
            axum::http::HeaderName::from_static("x-request-id"),
            axum::http::HeaderName::from_static("cogore-gpc"),
            header::RETRY_AFTER,
        ]);
    Ok(routing::feature_routes()
        .route("/healthz", get(health))
        .route("/readyz", get(ready))
        .fallback(fallback)
        .layer(middleware::from_fn_with_state(state.clone(), request_guard))
        .layer(cors)
        // Inside the request context, so a timeout keeps the request ID and log line.
        .layer(middleware::from_fn(http::security::request_timeout))
        .layer(middleware::from_fn(request_context))
        .with_state(state))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn storage_free_server_reports_missing_services_and_checks_csrf() {
        let config = Config::from_values([("APP_ENV".into(), "dev".into())]).unwrap();
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let address = listener.local_addr().unwrap();
        let server =
            tokio::spawn(async move { axum::serve(listener, app(config).unwrap()).await.unwrap() });
        let client = reqwest::Client::new();
        let origin = format!("http://{address}");
        assert_eq!(
            client
                .get(format!("{origin}/healthz"))
                .send()
                .await
                .unwrap()
                .status(),
            200
        );
        assert_eq!(
            client
                .get(format!("{origin}/readyz"))
                .send()
                .await
                .unwrap()
                .status(),
            503
        );
        let response = client
            .get(format!("{origin}/v1/daily/today"))
            .send()
            .await
            .unwrap();
        assert_eq!(response.status(), 503);
        assert_eq!(
            response.headers()[header::CONTENT_TYPE],
            "application/problem+json"
        );
        let problem: cogore_common::error::Problem = response.json().await.unwrap();
        assert_eq!(problem.code, "service.not_ready");
        assert!(!problem.request_id.is_empty());
        assert_eq!(
            client
                .post(format!("{origin}/v1/runs"))
                .send()
                .await
                .unwrap()
                .status(),
            403
        );
        assert_eq!(
            client
                .post(format!("{origin}/v1/runs"))
                .header("Origin", "http://localhost:4321")
                .header("X-Cogore-CSRF", "1")
                .send()
                .await
                .unwrap()
                .status(),
            400
        );
        server.abort();
    }
}
