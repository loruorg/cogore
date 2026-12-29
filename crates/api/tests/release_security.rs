//! Release gates for SEC-24: API response headers, request time limits and the
//! build identity in /healthz. No storage service is needed.

use axum::{
    Router,
    body::{Body, to_bytes},
    http::{Request, StatusCode, header},
    middleware,
    routing::get,
};
use cogore_api::http::security::{API_CSP, HSTS, within};
use cogore_common::config::Config;
use std::time::Duration;

async fn call(router: &mut Router, request: Request<Body>) -> axum::response::Response {
    tower_service::Service::call(router, request).await.unwrap()
}

fn app() -> Router {
    let config = Config::from_values([("APP_ENV".into(), "dev".into())]).unwrap();
    cogore_api::app(config).unwrap()
}

/// The header snapshot for API responses.
#[tokio::test]
async fn api_responses_carry_the_release_headers() {
    let mut router = app();
    for uri in ["/healthz", "/v1/daily/today", "/v1/no-such-route"] {
        let response = call(&mut router, Request::get(uri).body(Body::empty()).unwrap()).await;
        let headers = response.headers();
        let snapshot = [
            (header::CONTENT_SECURITY_POLICY.as_str(), API_CSP),
            (header::STRICT_TRANSPORT_SECURITY.as_str(), HSTS),
            ("x-robots-tag", "noindex"),
            (header::X_CONTENT_TYPE_OPTIONS.as_str(), "nosniff"),
            (header::REFERRER_POLICY.as_str(), "no-referrer"),
            (header::CACHE_CONTROL.as_str(), "no-store"),
        ];
        for (name, value) in snapshot {
            assert_eq!(
                headers.get(name).and_then(|value| value.to_str().ok()),
                Some(value),
                "{uri}: {name}"
            );
        }
        assert!(headers.contains_key("x-request-id"), "{uri}");
    }
}

#[tokio::test]
async fn health_reports_version_and_revision() {
    let mut router = app();
    let response = call(
        &mut router,
        Request::get("/healthz").body(Body::empty()).unwrap(),
    )
    .await;
    assert_eq!(response.status(), StatusCode::OK);
    let body: serde_json::Value =
        serde_json::from_slice(&to_bytes(response.into_body(), 4096).await.unwrap()).unwrap();
    assert_eq!(body["status"], "alive");
    assert_eq!(body["version"], env!("CARGO_PKG_VERSION"));
    let revision = body["revision"].as_str().unwrap();
    assert!(
        revision == "unknown"
            || (revision.len() >= 7 && revision.bytes().all(|byte| byte.is_ascii_hexdigit())),
        "{revision}"
    );
}

/// A handler that runs past its limit ends with 503, a problem body and Retry-After.
/// The route limits (15 s, 60 s for run verification) have unit tests in `security.rs`.
#[tokio::test]
async fn slow_requests_end_with_a_problem() {
    let mut router = Router::new()
        .route(
            "/v1/slow",
            get(|| async {
                tokio::time::sleep(Duration::from_secs(5)).await;
                "late"
            }),
        )
        .route("/v1/fast", get(|| async { "fast" }))
        .layer(middleware::from_fn(
            |request: Request<Body>, next: middleware::Next| async move {
                within(
                    Duration::from_millis(100),
                    "test-request",
                    "/v1/slow",
                    next.run(request),
                )
                .await
            },
        ));
    let response = call(
        &mut router,
        Request::get("/v1/slow").body(Body::empty()).unwrap(),
    )
    .await;
    assert_eq!(response.status(), StatusCode::SERVICE_UNAVAILABLE);
    assert_eq!(
        response.headers()[header::CONTENT_TYPE],
        "application/problem+json"
    );
    assert_eq!(response.headers()[header::RETRY_AFTER], "5");
    let body: serde_json::Value =
        serde_json::from_slice(&to_bytes(response.into_body(), 4096).await.unwrap()).unwrap();
    assert_eq!(body["code"], "service.timeout");
    assert_eq!(body["status"], 503);
    assert_eq!(body["requestId"], "test-request");
    let response = call(
        &mut router,
        Request::get("/v1/fast").body(Body::empty()).unwrap(),
    )
    .await;
    assert_eq!(response.status(), StatusCode::OK);
}

#[test]
fn route_limits_follow_the_plan() {
    use axum::http::Method;
    use cogore_api::http::security::{LONG_REQUEST_TIMEOUT, REQUEST_TIMEOUT, time_limit};
    assert_eq!(REQUEST_TIMEOUT, Duration::from_secs(15));
    assert_eq!(LONG_REQUEST_TIMEOUT, Duration::from_secs(60));
    assert_eq!(time_limit(&Method::POST, "/v1/runs"), LONG_REQUEST_TIMEOUT);
    assert_eq!(time_limit(&Method::GET, "/v1/me"), REQUEST_TIMEOUT);
}
