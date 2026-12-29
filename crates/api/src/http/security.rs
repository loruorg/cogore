//! Response security headers and request time limits.

use axum::{
    Json,
    extract::{MatchedPath, Request},
    http::{HeaderMap, HeaderName, HeaderValue, Method, StatusCode, header},
    middleware::Next,
    response::{IntoResponse, Response},
};
use cogore_common::error::Problem;
use std::time::Duration;

/// The default limit for one request, from the first byte to the response head.
pub const REQUEST_TIMEOUT: Duration = Duration::from_secs(15);
/// Run verification re-runs the simulator. Coach hints call a model with a fallback.
pub const LONG_REQUEST_TIMEOUT: Duration = Duration::from_secs(60);
/// A client must send the complete request head in this time.
pub const HEADER_READ_TIMEOUT: Duration = Duration::from_secs(10);

pub const API_CSP: &str = "default-src 'none'; frame-ancestors 'none'";
pub const HSTS: &str = "max-age=63072000; includeSubDomains; preload";
/// The site values. The site Worker sends share, embed, daily and profile
/// pages to the API, and static `_headers` rules do not apply to them.
pub const PAGE_COOP: &str = "same-origin-allow-popups";
pub const PAGE_PERMISSIONS: &str = "camera=(), microphone=(), geolocation=(), payment=(), usb=(), publickey-credentials-get=(self), publickey-credentials-create=(self)";

/// The time limit for one matched route.
pub fn time_limit(method: &Method, route: &str) -> Duration {
    let long = (method == Method::POST && matches!(route, "/v1/runs" | "/v1/hints"))
        || (matches!(*method, Method::POST | Method::PUT) && route.starts_with("/v1/admin/daily/"));
    if long {
        LONG_REQUEST_TIMEOUT
    } else {
        REQUEST_TIMEOUT
    }
}

/// Public HTML pages and their images set their own policy. They can be indexed.
pub fn is_public_page(route: &str) -> bool {
    !(route.starts_with("/v1/") || matches!(route, "unmatched" | "/healthz" | "/readyz"))
}

/// Adds the API defaults. A value that a handler set stays unchanged.
pub fn apply_headers(route: &str, headers: &mut HeaderMap) {
    let mut default = |name: HeaderName, value: &'static str| {
        if !headers.contains_key(&name) {
            headers.insert(name, HeaderValue::from_static(value));
        }
    };
    default(header::STRICT_TRANSPORT_SECURITY, HSTS);
    default(header::CONTENT_SECURITY_POLICY, API_CSP);
    if is_public_page(route) {
        default(
            HeaderName::from_static("cross-origin-opener-policy"),
            PAGE_COOP,
        );
        default(
            HeaderName::from_static("permissions-policy"),
            PAGE_PERMISSIONS,
        );
    } else {
        default(HeaderName::from_static("x-robots-tag"), "noindex");
    }
}

pub fn timeout_problem(request_id: &str) -> Response {
    let problem = Problem {
        type_uri: "https://api.cogore.com/problems/service.timeout".into(),
        title: "The request took too long.".into(),
        status: StatusCode::SERVICE_UNAVAILABLE.as_u16(),
        detail: "The request took too long. Try again.".into(),
        code: "service.timeout".into(),
        request_id: request_id.into(),
    };
    let mut response = (StatusCode::SERVICE_UNAVAILABLE, Json(problem)).into_response();
    let headers = response.headers_mut();
    headers.insert(
        header::CONTENT_TYPE,
        HeaderValue::from_static("application/problem+json"),
    );
    headers.insert(header::RETRY_AFTER, HeaderValue::from_static("5"));
    response
}

/// Stops a handler that runs longer than its limit. The client gets 503 with Retry-After.
pub async fn request_timeout(request: Request, next: Next) -> Response {
    let route = request
        .extensions()
        .get::<MatchedPath>()
        .map(|path| path.as_str().to_owned())
        .unwrap_or_else(|| "unmatched".into());
    let limit = time_limit(request.method(), &route);
    let id = request
        .extensions()
        .get::<crate::RequestId>()
        .map(|id| id.0.clone())
        .unwrap_or_default();
    within(limit, &id, &route, next.run(request)).await
}

/// Runs `response` with a time limit. After the limit the client gets a 503 problem.
pub async fn within(
    limit: Duration,
    request_id: &str,
    route: &str,
    response: impl std::future::Future<Output = Response>,
) -> Response {
    match tokio::time::timeout(limit, response).await {
        Ok(response) => response,
        Err(_) => {
            tracing::warn!(request_id = %request_id, path = %route, limit_ms = limit.as_millis(), "request timeout");
            timeout_problem(request_id)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn run_verification_and_hints_get_the_long_limit() {
        assert_eq!(time_limit(&Method::POST, "/v1/runs"), LONG_REQUEST_TIMEOUT);
        assert_eq!(time_limit(&Method::POST, "/v1/hints"), LONG_REQUEST_TIMEOUT);
        assert_eq!(
            time_limit(&Method::PUT, "/v1/admin/daily/{date}"),
            LONG_REQUEST_TIMEOUT
        );
        assert_eq!(time_limit(&Method::GET, "/v1/runs/{id}"), REQUEST_TIMEOUT);
        assert_eq!(
            time_limit(&Method::GET, "/v1/admin/daily/queue"),
            REQUEST_TIMEOUT
        );
        assert_eq!(time_limit(&Method::POST, "/v1/shares"), REQUEST_TIMEOUT);
        assert_eq!(time_limit(&Method::GET, "unmatched"), REQUEST_TIMEOUT);
    }

    #[test]
    fn handler_values_win_and_pages_stay_indexable() {
        let mut headers = HeaderMap::new();
        headers.insert(
            header::CONTENT_SECURITY_POLICY,
            HeaderValue::from_static("default-src 'self'"),
        );
        apply_headers("/s/{id}", &mut headers);
        assert_eq!(
            headers[header::CONTENT_SECURITY_POLICY],
            "default-src 'self'"
        );
        assert_eq!(headers[header::STRICT_TRANSPORT_SECURITY], HSTS);
        assert!(!headers.contains_key("x-robots-tag"));
        assert_eq!(headers["cross-origin-opener-policy"], PAGE_COOP);
        assert_eq!(headers["permissions-policy"], PAGE_PERMISSIONS);

        let mut headers = HeaderMap::new();
        apply_headers("/v1/me", &mut headers);
        assert_eq!(headers[header::CONTENT_SECURITY_POLICY], API_CSP);
        assert_eq!(headers["x-robots-tag"], "noindex");
        assert!(!headers.contains_key("permissions-policy"));
    }
}
