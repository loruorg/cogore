//! Account challenge results. Local guest progress has no authority here.
use crate::{AppState, RequestId, http::Failure};
use axum::{
    Json,
    http::{HeaderMap, StatusCode, header},
    response::{IntoResponse, Response},
};
use cogore_common::error::{ApiError, Problem};

mod context;
mod read;
mod submit;
pub(crate) use context::SourceCache;
pub use read::{ChallengeProgress, ChallengeReplay, FinalResult, StageResult, progress, replay};
pub use submit::submit;

enum Error {
    Service(Failure),
    Changed,
    Version,
}
impl From<Failure> for Error {
    fn from(value: Failure) -> Self {
        Self::Service(value)
    }
}
impl Error {
    fn response(self, id: &RequestId) -> Response {
        match self {
            Self::Service(value) => value.into_response(),
            Self::Changed => problem(
                id,
                "challenge.changed",
                "The challenge attempt changed. Load it again.",
            ),
            Self::Version => problem(
                id,
                "challenge.version",
                "This challenge needs its exact content and simulation version.",
            ),
        }
    }
}
fn problem(id: &RequestId, code: &str, detail: &str) -> Response {
    let mut response = (
        StatusCode::CONFLICT,
        Json(Problem {
            type_uri: format!("https://api.cogore.com/problems/{code}"),
            title: detail.into(),
            status: 409,
            detail: detail.into(),
            code: code.into(),
            request_id: id.0.clone(),
        }),
    )
        .into_response();
    response.headers_mut().insert(
        header::CONTENT_TYPE,
        "application/problem+json".parse().unwrap(),
    );
    private(response)
}
fn private(mut response: Response) -> Response {
    response
        .headers_mut()
        .insert(header::CACHE_CONTROL, "private, no-store".parse().unwrap());
    response
}
fn invalid(id: &RequestId, detail: &str) -> Error {
    Failure::new(ApiError::Validation(detail.into()), id).into()
}
fn unavailable(id: &RequestId) -> Error {
    Failure::new(ApiError::NotReady, id).into()
}
fn missing(id: &RequestId) -> Error {
    Failure::new(ApiError::NotFound, id).into()
}
fn pool<'a>(state: &'a AppState, id: &RequestId) -> Result<&'a sqlx::PgPool, Error> {
    state.pool.as_ref().ok_or_else(|| unavailable(id))
}
fn header<'a>(headers: &'a HeaderMap, name: &str, id: &RequestId) -> Result<&'a str, Error> {
    if headers.get_all(name).iter().count() != 1 {
        return Err(invalid(id, "Challenge headers are invalid."));
    }
    headers
        .get(name)
        .and_then(|v| v.to_str().ok())
        .ok_or_else(|| invalid(id, "Challenge headers are invalid."))
}
