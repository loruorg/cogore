use crate::{
    AppState, RequestId,
    http::{self, Failure},
    models,
};
use axum::{
    Extension, Json,
    extract::{ConnectInfo, State},
    http::{HeaderMap, HeaderValue, StatusCode, header},
    response::{IntoResponse, Redirect, Response},
};
use cogore_auth::{
    AuthError, SignIn,
    github::{GithubError, GithubOutcome},
};
use cogore_common::{config::Environment, error::ApiError};
use serde::Deserialize;
use std::net::SocketAddr;
#[derive(Deserialize)]
pub struct Start {
    #[serde(default = "root")]
    return_to: String,
    /// The sign-up answer "I am 16 or older". Only a first sign-in needs it.
    #[serde(default)]
    age_confirmed: bool,
}
fn root() -> String {
    "/".into()
}
/// GitHub sends `error` in place of `code` when the person cancels.
#[derive(Deserialize)]
pub struct Callback {
    code: Option<String>,
    state: Option<String>,
    error: Option<String>,
}

/// The sign-in methods that the site can show. GitHub is on only when the
/// API has both OAuth values.
pub async fn auth_methods(State(state): State<AppState>) -> Json<models::AuthMethods> {
    Json(models::AuthMethods {
        github: state.config.github_enabled(),
    })
}
/// GitHub routes answer 503 `service.not_configured` before any other check
/// when GitHub sign-in is off.
fn github_on(state: &AppState, id: &RequestId) -> Result<(), Failure> {
    if state.config.github_enabled() {
        Ok(())
    } else {
        Err(Failure::new(ApiError::NotConfigured, id))
    }
}

pub async fn github_start(
    State(state): State<AppState>,
    Extension(id): Extension<RequestId>,
    headers: HeaderMap,
    peer: Option<Extension<ConnectInfo<SocketAddr>>>,
    query: Result<http::ApiQuery<Start>, Failure>,
) -> Result<Response, Failure> {
    start(&state, &id, &headers, peer, query, false).await
}
pub async fn github_link_start(
    State(state): State<AppState>,
    Extension(id): Extension<RequestId>,
    headers: HeaderMap,
    peer: Option<Extension<ConnectInfo<SocketAddr>>>,
    query: Result<http::ApiQuery<Start>, Failure>,
) -> Result<Response, Failure> {
    start(&state, &id, &headers, peer, query, true).await
}
async fn start(
    state: &AppState,
    id: &RequestId,
    headers: &HeaderMap,
    peer: Option<Extension<ConnectInfo<SocketAddr>>>,
    query: Result<http::ApiQuery<Start>, Failure>,
    link: bool,
) -> Result<Response, Failure> {
    github_on(state, id)?;
    let http::ApiQuery(query) = query?;
    let auth = state
        .auth
        .as_ref()
        .ok_or_else(|| Failure::new(ApiError::NotConfigured, id))?;
    let actor = if link {
        Some(http::session(state, headers, id).await?)
    } else {
        None
    };
    let result = match auth
        .github_start(
            &query.return_to,
            actor.as_ref(),
            query.age_confirmed,
            &http::meta(state, headers, peer),
        )
        .await
    {
        // A person follows a link to this route, so these need a page.
        Err(AuthError::RateLimited) => return stopped(state, id, "busy"),
        Err(AuthError::Unavailable) => return stopped(state, id, "unavailable"),
        result => result.map_err(|error| Failure::auth(error, id))?,
    };
    let mut response = Redirect::to(&result.url).into_response();
    response.headers_mut().insert(
        header::SET_COOKIE,
        HeaderValue::from_str(&state_cookie(state, &result.browser_state, 600))
            .map_err(|_| Failure::new(ApiError::Internal, id))?,
    );
    Ok(response)
}
fn state_cookie(state: &AppState, token: &str, max_age: u32) -> String {
    let secure = if state.config.environment == Environment::Dev {
        ""
    } else {
        "; Secure"
    };
    format!(
        "cg_oauth={token}; HttpOnly{secure}; SameSite=Lax; Path=/v1/auth/github; Max-Age={max_age}"
    )
}
/// The browser comes from GitHub, so each answer is a page of the site, never JSON.
pub async fn github_callback(
    State(state): State<AppState>,
    Extension(id): Extension<RequestId>,
    headers: HeaderMap,
    peer: Option<Extension<ConnectInfo<SocketAddr>>>,
    query: Result<http::ApiQuery<Callback>, Failure>,
) -> Result<Response, Failure> {
    github_on(&state, &id)?;
    let auth = state
        .auth
        .as_ref()
        .ok_or_else(|| Failure::new(ApiError::NotConfigured, &id))?;
    let Ok(http::ApiQuery(query)) = query else {
        return stopped(&state, &id, "expired");
    };
    if let Some(error) = query.error {
        let reason = if error == "access_denied" {
            "cancelled"
        } else {
            "unavailable"
        };
        return stopped(&state, &id, reason);
    }
    let (Some(code), Some(flow), Some(browser_state)) =
        (query.code, query.state, oauth_cookie(&headers))
    else {
        return stopped(&state, &id, "expired");
    };
    let session = http::session(&state, &headers, &id).await.ok();
    let result = auth
        .github_callback(
            &flow,
            browser_state,
            &code,
            session.as_ref(),
            &http::meta(&state, &headers, peer),
        )
        .await;
    let complete = match result {
        Ok(complete) => complete,
        // A first sign-in needs the age answer. The sign-in page asks for it
        // and starts GitHub again. No GitHub data was kept.
        Err(GithubError::AgeRequired { return_to }) => {
            return leave(&state, &id, &signin_page(&return_to, "age=github"));
        }
        Err(error) => return stopped(&state, &id, reason(&error)),
    };
    if let GithubOutcome::SignedIn(signin) = &complete.outcome {
        state.count_sign_up(signin, &headers, peer);
    }
    match complete.outcome {
        GithubOutcome::Linked => leave(&state, &id, &complete.return_to),
        GithubOutcome::Confirm { flow_token } => leave(
            &state,
            &id,
            &signin_page(
                &complete.return_to,
                &format!("github=confirm&flow={flow_token}"),
            ),
        ),
        GithubOutcome::SignedIn(SignIn::Mfa { pending_token }) => leave(
            &state,
            &id,
            &format!("/settings#signin=2fa&pending={pending_token}"),
        ),
        GithubOutcome::SignedIn(SignIn::Session { token, .. }) => {
            let mut response = leave(&state, &id, &complete.return_to)?;
            response.headers_mut().append(
                header::SET_COOKIE,
                HeaderValue::from_str(&auth.session_cookie(&token))
                    .map_err(|_| Failure::new(ApiError::Internal, &id))?,
            );
            Ok(response)
        }
    }
}
pub async fn github_confirm(
    State(state): State<AppState>,
    Extension(id): Extension<RequestId>,
    headers: HeaderMap,
    peer: Option<Extension<ConnectInfo<SocketAddr>>>,
    http::ApiJson(body): http::ApiJson<models::GithubConfirm>,
) -> Result<Response, Failure> {
    github_on(&state, &id)?;
    let auth = state
        .auth
        .as_ref()
        .ok_or_else(|| Failure::new(ApiError::NotConfigured, &id))?;
    let result = auth
        .github_confirm(&body.flow, &body.code, &http::meta(&state, &headers, peer))
        .await
        .map_err(|error| Failure::auth(error, &id))?;
    super::auth::sign_in_response(&state, &id, result).await
}
/// The one `cg_oauth` cookie of the request. Two are as bad as none.
fn oauth_cookie(headers: &HeaderMap) -> Option<&str> {
    let mut cookies = headers
        .get_all(header::COOKIE)
        .iter()
        .filter_map(|value| value.to_str().ok())
        .flat_map(|value| value.split(';'))
        .filter_map(|part| part.trim().strip_prefix("cg_oauth="));
    let first = cookies.next()?;
    cookies.next().is_none().then_some(first)
}
/// The site has the sentence for each reason (`auth.github.*`).
fn reason(error: &GithubError) -> &'static str {
    match error {
        GithubError::Expired => "expired",
        GithubError::EmailNeeded => "email",
        GithubError::Taken => "taken",
        GithubError::OtherConnected => "other",
        GithubError::Auth(AuthError::RateLimited) => "busy",
        GithubError::Auth(AuthError::Required) => "suspended",
        GithubError::Provider | GithubError::Auth(_) | GithubError::AgeRequired { .. } => {
            "unavailable"
        }
    }
}
fn stopped(state: &AppState, id: &RequestId, reason: &str) -> Result<Response, Failure> {
    leave(state, id, &format!("/signin/link#github={reason}"))
}
/// The sign-in page with the query of `return_to`, which says where the person came from.
fn signin_page(return_to: &str, fragment: &str) -> String {
    let page = return_to.split('#').next().unwrap_or_default();
    let page = if page.starts_with("/signin/link?") {
        page
    } else {
        "/signin/link"
    };
    format!("{page}#{fragment}")
}
/// Go to a page of the site and drop the browser state of the GitHub step.
fn leave(state: &AppState, id: &RequestId, path: &str) -> Result<Response, Failure> {
    let mut response = checked_redirect(&format!("{}{path}", state.config.public_site_url), id)?;
    response.headers_mut().append(
        header::SET_COOKIE,
        HeaderValue::from_str(&state_cookie(state, "", 0))
            .map_err(|_| Failure::new(ApiError::Internal, id))?,
    );
    Ok(response)
}
fn checked_redirect(location: &str, id: &RequestId) -> Result<Response, Failure> {
    let location = HeaderValue::from_str(location).map_err(|_| {
        Failure::new(
            ApiError::Validation("The return path is invalid.".into()),
            id,
        )
    })?;
    let mut response = StatusCode::SEE_OTHER.into_response();
    response.headers_mut().insert(header::LOCATION, location);
    Ok(response)
}
pub async fn github_unlink(
    State(state): State<AppState>,
    Extension(id): Extension<RequestId>,
    headers: HeaderMap,
) -> Result<StatusCode, Failure> {
    // Unlink does not call GitHub, so it works when GitHub sign-in is off.
    let auth = state
        .auth
        .as_ref()
        .ok_or_else(|| Failure::new(ApiError::NotConfigured, &id))?;
    let actor = http::session(&state, &headers, &id).await?;
    auth.github_unlink(&actor)
        .await
        .map_err(|error| Failure::auth(error, &id))?;
    Ok(StatusCode::NO_CONTENT)
}
