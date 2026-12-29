//! Discord connects to an account for points, the streak and a path role. It is
//! never a sign-in method, and the access token is revoked after one use.
mod estimate;
mod interaction;
mod oauth;
mod quiz;
mod streak;

use crate::{
    AppState, RequestId,
    http::{self, Failure},
};
use axum::{
    Extension, Json,
    body::Bytes,
    extract::State,
    http::{HeaderMap, HeaderValue, StatusCode, header},
    response::{IntoResponse, Response},
};
use cogore_auth::crypto;
use cogore_common::{
    discord as server,
    error::{ApiError, Problem},
};
use cogore_db::discord as db;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use utoipa::ToSchema;

#[derive(Serialize, ToSchema)]
pub struct DiscordSettings {
    available: bool,
    linked: bool,
    /// The learning path of the role on the server.
    #[schema(required = true)]
    path: Option<String>,
}

#[derive(Serialize, ToSchema)]
pub struct DiscordStart {
    /// The consent page of Discord. It works once, for 10 minutes.
    url: String,
}

#[derive(Deserialize, ToSchema)]
pub struct DiscordRole {
    /// A path ID, or null for no role.
    #[schema(required = true)]
    path: Option<String>,
}

#[derive(Deserialize)]
pub struct Callback {
    code: Option<String>,
    state: Option<String>,
    error: Option<String>,
}

fn pool<'a>(state: &'a AppState, id: &RequestId) -> Result<&'a sqlx::PgPool, Failure> {
    state
        .pool
        .as_ref()
        .ok_or_else(|| Failure::new(ApiError::NotReady, id))
}

fn redirect_uri(state: &AppState) -> String {
    format!("{}/v1/me/discord/callback", state.config.public_api_url)
}

#[utoipa::path(
    get,path="/v1/me/discord",operation_id="discord_settings",tag="game",
    description="Authorization: session. Read your Discord connection and the path of your role.",
    security(("session"=[])),responses((status=200,body=DiscordSettings),(status=401,body=Problem))
)]
pub async fn settings(
    State(state): State<AppState>,
    Extension(id): Extension<RequestId>,
    headers: HeaderMap,
) -> Result<Json<DiscordSettings>, Failure> {
    let actor = http::session(&state, &headers, &id).await?;
    let current = db::settings(pool(&state, &id)?, actor.user_id)
        .await
        .map_err(|_| Failure::new(ApiError::NotReady, &id))?;
    Ok(Json(DiscordSettings {
        available: state.config.discord_client_secret.is_some(),
        linked: current.is_some(),
        path: current.flatten(),
    }))
}

#[utoipa::path(
    post,path="/v1/me/discord",operation_id="discord_link",tag="game",
    description="Authorization: session. Start a Discord connection. Discord shares only the user ID, name and picture, and Cogore keeps the ID.",
    params(("X-Cogore-CSRF"=String,Header,description="Required value: 1. The Origin must match the site.")),
    security(("session"=[])),responses((status=200,body=DiscordStart),(status=401,body=Problem),(status=403,body=Problem),(status=429,body=Problem),(status=503,body=Problem))
)]
pub async fn link(
    State(state): State<AppState>,
    Extension(id): Extension<RequestId>,
    headers: HeaderMap,
) -> Result<Response, Failure> {
    let actor = http::session(&state, &headers, &id).await?;
    if state.config.discord_client_secret.is_none() {
        return Err(Failure::new(ApiError::NotConfigured, &id));
    }
    let auth = state
        .auth
        .as_ref()
        .ok_or_else(|| Failure::new(ApiError::NotConfigured, &id))?;
    auth.rate_limit("discord.link", actor.user_id.as_bytes(), 10, 600)
        .await
        .map_err(|e| Failure::auth(e, &id))?;
    let internal = |_| Failure::new(ApiError::Internal, &id);
    let flow = crypto::token().map_err(internal)?;
    let verifier = crypto::token().map_err(internal)?;
    db::begin_link(
        pool(&state, &id)?,
        actor.user_id,
        &crypto::digest(flow.as_bytes()),
        &verifier,
    )
    .await
    .map_err(|_| Failure::new(ApiError::NotReady, &id))?;
    let url = oauth::consent(&redirect_uri(&state), &flow, &verifier);
    Ok((
        [(header::CACHE_CONTROL, "private, no-store")],
        Json(DiscordStart { url }),
    )
        .into_response())
}

#[utoipa::path(
    get,path="/v1/me/discord/callback",operation_id="discord_callback",tag="game",
    description="Authorization: session. Discord sends the browser here. Each result is a redirect to /settings with discord=connected, cancelled, taken, expired or failed.",
    params(("code"=Option<String>,Query),("state"=Option<String>,Query),("error"=Option<String>,Query)),
    security(("session"=[])),responses((status=303,description="Back to the settings"))
)]
pub async fn callback(
    State(state): State<AppState>,
    Extension(id): Extension<RequestId>,
    headers: HeaderMap,
    query: Result<http::ApiQuery<Callback>, Failure>,
) -> Result<Response, Failure> {
    let result = finish(&state, &id, &headers, query).await;
    let location = format!(
        "{}/settings?discord={result}#discord",
        state.config.public_site_url
    );
    let mut response = StatusCode::SEE_OTHER.into_response();
    response.headers_mut().insert(
        header::LOCATION,
        HeaderValue::from_str(&location).map_err(|_| Failure::new(ApiError::Internal, &id))?,
    );
    Ok(response)
}

/// The site has one sentence for each result.
async fn finish(
    state: &AppState,
    id: &RequestId,
    headers: &HeaderMap,
    query: Result<http::ApiQuery<Callback>, Failure>,
) -> &'static str {
    let Ok(http::ApiQuery(query)) = query else {
        return "expired";
    };
    // The flow belongs to an account, so another signed-in person cannot finish it.
    let (Ok(actor), Some(pool)) = (http::session(state, headers, id).await, &state.pool) else {
        return "expired";
    };
    let Some(flow) = query.state else {
        return "expired";
    };
    let verifier = match db::take_flow(pool, actor.user_id, &crypto::digest(flow.as_bytes())).await
    {
        Ok(Some(verifier)) => verifier,
        Ok(None) => return "expired",
        Err(_) => return "failed",
    };
    if let Some(error) = query.error {
        return if error == "access_denied" {
            "cancelled"
        } else {
            "failed"
        };
    }
    let (Some(code), Some(secret)) = (query.code, &state.config.discord_client_secret) else {
        return "failed";
    };
    let Some(user) = oauth::identify(secret, &redirect_uri(state), &code, &verifier).await else {
        tracing::warn!(request_id=%id.0,"Discord did not confirm a connection. Check the client secret and the redirect address.");
        return "failed";
    };
    match db::link(pool, actor.user_id, user).await {
        Ok(true) => "connected",
        Ok(false) => "taken",
        Err(_) => "failed",
    }
}

#[utoipa::path(
    patch,path="/v1/me/discord",operation_id="discord_role",tag="game",
    description="Authorization: session. Choose the learning path of your role on the server.",
    params(("X-Cogore-CSRF"=String,Header,description="Required value: 1. The Origin must match the site.")),
    request_body=DiscordRole,
    security(("session"=[])),responses((status=204,description="Saved"),(status=400,body=Problem),(status=401,body=Problem),(status=403,body=Problem),(status=404,body=Problem))
)]
pub async fn role(
    State(state): State<AppState>,
    Extension(id): Extension<RequestId>,
    headers: HeaderMap,
    http::ApiJson(body): http::ApiJson<DiscordRole>,
) -> Result<StatusCode, Failure> {
    let actor = http::session(&state, &headers, &id).await?;
    if body
        .path
        .as_deref()
        .is_some_and(|path| server::role(path).is_none())
    {
        return Err(Failure::new(
            ApiError::Validation("Choose a path from the list.".into()),
            &id,
        ));
    }
    match db::set_path(pool(&state, &id)?, actor.user_id, body.path.as_deref()).await {
        Ok(true) => Ok(StatusCode::NO_CONTENT),
        Ok(false) => Err(Failure::new(ApiError::NotFound, &id)),
        Err(_) => Err(Failure::new(ApiError::NotReady, &id)),
    }
}

#[utoipa::path(
    delete,path="/v1/me/discord",operation_id="discord_unlink",tag="game",
    description="Authorization: session. Delete the Discord user ID of your account.",
    params(("X-Cogore-CSRF"=String,Header,description="Required value: 1. The Origin must match the site.")),
    security(("session"=[])),responses((status=204,description="Disconnected"),(status=401,body=Problem),(status=403,body=Problem))
)]
pub async fn unlink(
    State(state): State<AppState>,
    Extension(id): Extension<RequestId>,
    headers: HeaderMap,
) -> Result<StatusCode, Failure> {
    let actor = http::session(&state, &headers, &id).await?;
    db::unlink(pool(&state, &id)?, actor.user_id)
        .await
        .map_err(|_| Failure::new(ApiError::NotReady, &id))?;
    Ok(StatusCode::NO_CONTENT)
}

fn hex<const N: usize>(text: &str) -> Option<[u8; N]> {
    if text.len() != N * 2 || !text.is_ascii() {
        return None;
    }
    let mut bytes = [0; N];
    for (byte, pair) in bytes.iter_mut().zip(text.as_bytes().as_chunks::<2>().0) {
        *byte = u8::from_str_radix(std::str::from_utf8(pair).ok()?, 16).ok()?;
    }
    Some(bytes)
}

/// Discord signs the timestamp and the exact bytes of the body.
fn authentic(key: &str, headers: &HeaderMap, body: &[u8], now: i64) -> bool {
    let one = |name| {
        let mut values = headers.get_all(name).iter();
        let first = values.next()?.to_str().ok()?;
        values.next().is_none().then_some(first)
    };
    let (Some(signature), Some(timestamp), Some(key)) = (
        one("x-signature-ed25519").and_then(hex::<64>),
        one("x-signature-timestamp"),
        hex::<32>(key),
    ) else {
        return false;
    };
    if timestamp
        .parse::<i64>()
        .is_ok_and(|sent| now.abs_diff(sent) <= 300)
    {
        let message = [timestamp.as_bytes(), body].concat();
        ring::signature::UnparsedPublicKey::new(&ring::signature::ED25519, key)
            .verify(&message, &signature)
            .is_ok()
    } else {
        false
    }
}

#[utoipa::path(
    post,path="/v1/discord/interactions",operation_id="discord_interactions",tag="game",
    description="Authorization: Discord Ed25519 signature. Answers the commands and buttons of the server.",
    params(("X-Signature-Ed25519"=String,Header),("X-Signature-Timestamp"=String,Header)),
    request_body=Object,
    responses((status=200,description="The reply to show",body=Object),(status=400,body=Problem),(status=401,body=Problem),(status=503,body=Problem))
)]
pub async fn interactions(
    State(state): State<AppState>,
    Extension(id): Extension<RequestId>,
    headers: HeaderMap,
    body: Bytes,
) -> Result<Json<Value>, Failure> {
    let now = state.clock.now();
    if !authentic(server::PUBLIC_KEY, &headers, &body, now.unix_timestamp()) {
        return Err(Failure::new(ApiError::Unauthorized, &id));
    }
    let call: Value = serde_json::from_slice(&body).map_err(|_| {
        Failure::new(
            ApiError::Validation("Send a Discord interaction.".into()),
            &id,
        )
    })?;
    // Discord sends a ping before it accepts the address.
    if call["type"] == 1 {
        return Ok(Json(serde_json::json!({"type": 1})));
    }
    interaction::reply(pool(&state, &id)?, &call, now.date())
        .await
        .map(Json)
        .map_err(|_| Failure::new(ApiError::NotReady, &id))
}

#[cfg(test)]
mod tests {
    use super::*;
    use ring::signature::{Ed25519KeyPair, KeyPair};

    #[test]
    fn only_a_fresh_exact_signature_passes() {
        let pair = Ed25519KeyPair::from_seed_unchecked(&[7; 32]).unwrap();
        let text = |bytes: &[u8]| bytes.iter().map(|b| format!("{b:02x}")).collect::<String>();
        let key = text(pair.public_key().as_ref());
        let signed = |time: &str, body: &str| {
            let mut headers = HeaderMap::new();
            let signature = pair.sign(format!("{time}{body}").as_bytes());
            headers.insert(
                "x-signature-ed25519",
                text(signature.as_ref()).parse().unwrap(),
            );
            headers.insert("x-signature-timestamp", time.parse().unwrap());
            headers
        };
        let headers = signed("1000", "{}");
        assert!(authentic(&key, &headers, b"{}", 1200));
        assert!(!authentic(&key, &headers, b"{ }", 1200));
        assert!(!authentic(&key, &headers, b"{}", 1301));
        assert!(!authentic(server::PUBLIC_KEY, &headers, b"{}", 1200));
        assert!(!authentic(&key, &HeaderMap::new(), b"{}", 1200));
        let mut twice = headers.clone();
        twice.append("x-signature-timestamp", "1000".parse().unwrap());
        assert!(!authentic(&key, &twice, b"{}", 1200));
        let mut broken = headers;
        broken.insert("x-signature-ed25519", "zz".repeat(64).parse().unwrap());
        assert!(!authentic(&key, &broken, b"{}", 1200));
        assert!(hex::<32>(server::PUBLIC_KEY).is_some());
    }

    #[tokio::test]
    async fn an_unsigned_call_gets_401_with_no_site_headers() {
        let config =
            cogore_common::config::Config::from_values([("APP_ENV".into(), "dev".into())]).unwrap();
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let address = listener.local_addr().unwrap();
        tokio::spawn(async move {
            axum::serve(listener, crate::app(config).unwrap())
                .await
                .unwrap()
        });
        let reply = reqwest::Client::new()
            .post(format!("http://{address}/v1/discord/interactions"))
            .body("{\"type\":1}")
            .send()
            .await
            .unwrap();
        assert_eq!(reply.status(), 401);
    }
}

#[cfg(all(test, feature = "integration-tests"))]
mod integration;
