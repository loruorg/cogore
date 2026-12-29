use crate::{
    AppState, RequestId,
    http::{self, ApiJson, Failure},
    models,
};
use axum::{
    Extension, Json,
    body::Bytes,
    extract::{Path, State},
    http::{HeaderMap, StatusCode, header},
    response::{Html, IntoResponse, Response},
};
use cogore_auth::{
    AuthSession,
    notices::{self, Purpose},
};
use cogore_common::error::ApiError;
use sqlx::{PgConnection, Row};

fn invalid(id: &RequestId) -> Failure {
    Failure::new(
        ApiError::Validation("The notice token is invalid.".into()),
        id,
    )
}
fn auth_error(error: cogore_auth::AuthError, id: &RequestId) -> Failure {
    if matches!(error, cogore_auth::AuthError::Invalid) {
        invalid(id)
    } else {
        Failure::auth(error, id)
    }
}
fn safe(response: impl IntoResponse) -> Response {
    let mut response = response.into_response();
    for (name, value) in [
        (header::CACHE_CONTROL, "no-store"),
        (header::REFERRER_POLICY, "no-referrer"),
        (
            header::CONTENT_SECURITY_POLICY,
            "default-src 'none'; base-uri 'none'; form-action 'self'; frame-ancestors 'none'",
        ),
        (
            header::HeaderName::from_static("x-robots-tag"),
            "noindex, nofollow",
        ),
    ] {
        response
            .headers_mut()
            .insert(name, header::HeaderValue::from_static(value));
    }
    response
}

fn confirmation_html(
    texts: &cogore_common::notice_text::NoticeText,
    token: &str,
    nonce: &str,
) -> String {
    let stop = cogore_common::notice_text::escape(&texts.stop);
    let confirmation = cogore_common::notice_text::escape(&texts.confirmation);
    let tag = texts.tag;
    // These fixed local tokens support both house themes without a network
    // request. The form also works when JavaScript is disabled.
    let tokens = include_str!("../../../../packages/ui/src/tokens.css");
    let style = "*{box-sizing:border-box}body{margin:0;min-width:320px;background:var(--background);color:var(--foreground);font:1rem/1.5 var(--font-ui)}main{max-width:38rem;margin:clamp(2rem,12vh,8rem) auto;padding:1.5rem}h1{font-size:clamp(1.75rem,6vw,2.5rem);line-height:1.15;font-weight:600;margin:0 0 1rem}p{margin:0 0 1.5rem}button{min-height:44px;min-width:44px;border:1px solid transparent;border-radius:.4rem;padding:.65rem 1rem;font:inherit;font-weight:600;background:var(--primary);color:var(--primary-foreground);cursor:pointer}button:focus-visible{outline:2px solid var(--ring);outline-offset:4px}button:hover{background:var(--primary-hover)}";
    // Checked token syntax and the generated nonce permit no HTML delimiter.
    // No account state enters this page. HEAD follows the same read-only path.
    format!(
        r#"<!doctype html><html lang="{tag}"><head><meta charset="utf-8"><meta name="viewport" content="width=device-width,initial-scale=1"><meta name="robots" content="noindex,nofollow"><title>{stop} | Cogore</title><style nonce="{nonce}">{tokens}{style}</style></head><body><main><h1>{stop}</h1><p>{confirmation}</p><form method="post" action="/v1/unsubscribe/{token}"><input type="hidden" name="List-Unsubscribe" value="One-Click"><button type="submit">{stop}</button></form></main></body></html>"#
    )
}

pub async fn confirmation(
    State(state): State<AppState>,
    Extension(id): Extension<RequestId>,
    Path(token): Path<String>,
    headers: HeaderMap,
) -> Response {
    let checked = async {
        let keys = state.config.unsubscribe_keys.as_ref().ok_or_else(|| Failure::new(ApiError::NotConfigured, &id))?;
        let pool = state.pool.as_ref().ok_or_else(|| Failure::new(ApiError::NotReady, &id))?;
        let mut connection = pool.acquire().await.map_err(|_| Failure::new(ApiError::NotReady, &id))?;
        notices::check_registry(&mut connection, Some(keys), state.clock.now()).await.map_err(|error| auth_error(error, &id))?;
        cogore_auth::unsubscribe::check(keys, &token).map_err(|error| auth_error(error, &id))?;
        let nonce = cogore_auth::crypto::token().map_err(|error| auth_error(error, &id))?;
        let locale = cogore_common::notice_text::select_language(if headers.get_all(header::ACCEPT_LANGUAGE).iter().count() == 1 { headers.get(header::ACCEPT_LANGUAGE).and_then(|value| value.to_str().ok()) } else { None });
        let texts = cogore_common::notice_text::load(locale).ok_or_else(|| Failure::new(ApiError::NotReady, &id))?;
        let html = confirmation_html(&texts, &token, &nonce);
        let mut response = safe(Html(html));
        response.headers_mut().insert(header::CONTENT_LANGUAGE, header::HeaderValue::from_static(texts.tag));
        response.headers_mut().insert(header::VARY, header::HeaderValue::from_static("Accept-Language"));
        response.headers_mut().insert(header::CONTENT_SECURITY_POLICY, header::HeaderValue::from_str(&format!("default-src 'none'; style-src 'nonce-{nonce}'; base-uri 'none'; form-action 'self'; frame-ancestors 'none'")).map_err(|_| Failure::new(ApiError::NotReady, &id))?);
        Ok::<_, Failure>(response)
    }.await;
    checked.unwrap_or_else(safe)
}

pub async fn unsubscribe(
    State(state): State<AppState>,
    Extension(id): Extension<RequestId>,
    Path(token): Path<String>,
    body: Bytes,
) -> Response {
    let result = async {
        if body.len() > 64 || !(body.is_empty() || body.as_ref() == b"List-Unsubscribe=One-Click") {
            return Err(invalid(&id));
        }
        let keys = state
            .config
            .unsubscribe_keys
            .as_ref()
            .ok_or_else(|| Failure::new(ApiError::NotConfigured, &id))?;
        let pool = state
            .pool
            .as_ref()
            .ok_or_else(|| Failure::new(ApiError::NotReady, &id))?;
        let auth = state
            .auth
            .as_ref()
            .ok_or_else(|| Failure::new(ApiError::NotConfigured, &id))?;
        cogore_auth::unsubscribe::syntax(&token).map_err(|error| auth_error(error, &id))?;
        auth.rate_limit(
            "unsubscribe-token",
            &cogore_auth::crypto::digest(token.as_bytes()),
            20,
            600,
        )
        .await
        .map_err(|error| auth_error(error, &id))?;
        notices::consume(pool, keys, &token, state.clock.as_ref())
            .await
            .map_err(|error| auth_error(error, &id))?;
        Ok::<_, Failure>(StatusCode::NO_CONTENT)
    }
    .await;
    safe(result)
}

pub(crate) async fn lock_account(
    connection: &mut PgConnection,
    state: &AppState,
    actor: &AuthSession,
    id: &RequestId,
) -> Result<serde_json::Value, Failure> {
    let row = sqlx::query(
        "SELECT prefs,deleted_at,banned_until FROM users WHERE id=$1 FOR NO KEY UPDATE",
    )
    .bind(actor.user_id)
    .fetch_optional(&mut *connection)
    .await
    .map_err(|_| Failure::new(ApiError::NotReady, id))?
    .ok_or_else(|| Failure::new(ApiError::Unauthorized, id))?;
    let now = state.clock.now();
    if row
        .get::<Option<time::OffsetDateTime>, _>("deleted_at")
        .is_some()
        || row
            .get::<Option<time::OffsetDateTime>, _>("banned_until")
            .is_some_and(|at| at > now)
    {
        return Err(Failure::new(ApiError::Unauthorized, id));
    }
    let live: bool=sqlx::query_scalar("SELECT EXISTS(SELECT 1 FROM sessions WHERE id=$1 AND user_id=$2 AND token_hash=$3 AND expires_at>$4 AND idle_expires_at>$4)")
        .bind(actor.id).bind(actor.user_id).bind(&actor.token_hash).bind(now).fetch_one(connection).await.map_err(|_|Failure::new(ApiError::NotReady,id))?;
    if !live {
        return Err(Failure::new(ApiError::Unauthorized, id));
    }
    Ok(row.get("prefs"))
}

async fn state_value(
    connection: &mut PgConnection,
    user: uuid::Uuid,
    prefs: &serde_json::Value,
    purpose: Purpose,
    idle_paused: bool,
    id: &RequestId,
) -> Result<models::NoticeState, Failure> {
    let generation = notices::generation(connection, user, purpose)
        .await
        .map_err(|error| auth_error(error, id))?;
    Ok(models::NoticeState {
        purpose: match purpose {
            Purpose::DailyReminder => models::NoticePurpose::DailyReminder,
            Purpose::FriendRecordNotices => models::NoticePurpose::FriendRecordNotices,
            Purpose::FriendDigest => models::NoticePurpose::FriendDigest,
        },
        enabled: prefs
            .get(purpose.preference())
            .and_then(serde_json::Value::as_bool)
            .unwrap_or(false),
        generation: models::NoticeGeneration(generation.to_string()),
        idle_paused: purpose == Purpose::DailyReminder && idle_paused,
    })
}

pub async fn settings(
    State(state): State<AppState>,
    Extension(id): Extension<RequestId>,
    headers: HeaderMap,
) -> Result<Response, Failure> {
    let actor = http::session(&state, &headers, &id).await?;
    let mut tx = state
        .pool
        .as_ref()
        .ok_or_else(|| Failure::new(ApiError::NotReady, &id))?
        .begin()
        .await
        .map_err(|_| Failure::new(ApiError::NotReady, &id))?;
    let prefs = lock_account(&mut tx, &state, &actor, &id).await?;
    notices::ensure(&mut tx, actor.user_id)
        .await
        .map_err(|error| auth_error(error, &id))?;
    let idle = cogore_auth::notice_delivery::refresh(&mut tx, actor.user_id, state.clock.now())
        .await
        .map_err(|error| auth_error(error, &id))?
        .is_some_and(|value| value.idle);
    let mut items = Vec::with_capacity(3);
    for purpose in Purpose::ALL {
        items.push(state_value(&mut tx, actor.user_id, &prefs, purpose, idle, &id).await?);
    }
    tx.commit()
        .await
        .map_err(|_| Failure::new(ApiError::NotReady, &id))?;
    Ok((
        [(header::CACHE_CONTROL, "private, no-store")],
        Json(models::NoticeSettings { items }),
    )
        .into_response())
}

pub async fn enable(
    State(state): State<AppState>,
    Extension(id): Extension<RequestId>,
    headers: HeaderMap,
    Path(purpose): Path<String>,
    ApiJson(body): ApiJson<models::EnableNotice>,
) -> Result<Response, Failure> {
    let purpose = Purpose::parse(&purpose).ok_or_else(|| Failure::new(ApiError::NotFound, &id))?;
    let expected = body
        .expected_generation
        .0
        .parse::<i64>()
        .map_err(|_| invalid(&id))?;
    let actor = http::session(&state, &headers, &id).await?;
    let mut tx = state
        .pool
        .as_ref()
        .ok_or_else(|| Failure::new(ApiError::NotReady, &id))?
        .begin()
        .await
        .map_err(|_| Failure::new(ApiError::NotReady, &id))?;
    let mut prefs = lock_account(&mut tx, &state, &actor, &id).await?;
    notices::ensure(&mut tx, actor.user_id)
        .await
        .map_err(|error| auth_error(error, &id))?;
    if notices::generation(&mut tx, actor.user_id, purpose)
        .await
        .map_err(|error| auth_error(error, &id))?
        != expected
    {
        return Err(Failure::new(ApiError::NoticeStaleGeneration, &id));
    }
    if purpose != Purpose::FriendRecordNotices {
        let verified: bool = sqlx::query_scalar(
            "SELECT email IS NOT NULL AND email_verified_at IS NOT NULL FROM users WHERE id=$1",
        )
        .bind(actor.user_id)
        .fetch_one(&mut *tx)
        .await
        .map_err(|_| Failure::new(ApiError::NotReady, &id))?;
        if !verified {
            return Err(Failure::new(
                ApiError::Validation("A verified email address is required.".into()),
                &id,
            ));
        }
    }
    notices::advance(&mut tx, actor.user_id, purpose)
        .await
        .map_err(|error| auth_error(error, &id))?;
    prefs[purpose.preference()] = serde_json::Value::Bool(true);
    sqlx::query("UPDATE users SET prefs=$2 WHERE id=$1")
        .bind(actor.user_id)
        .bind(&prefs)
        .execute(&mut *tx)
        .await
        .map_err(|_| Failure::new(ApiError::NotReady, &id))?;
    let idle = cogore_auth::notice_delivery::refresh(&mut tx, actor.user_id, state.clock.now())
        .await
        .map_err(|error| auth_error(error, &id))?
        .is_some_and(|value| value.idle);
    let value = state_value(&mut tx, actor.user_id, &prefs, purpose, idle, &id).await?;
    tx.commit()
        .await
        .map_err(|_| Failure::new(ApiError::NotReady, &id))?;
    Ok(([(header::CACHE_CONTROL, "private, no-store")], Json(value)).into_response())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn confirmation_escapes_every_catalog_text_context() {
        let mut text = cogore_common::notice_text::load("en").unwrap();
        text.stop = "<img src=x onerror=bad()> & \" ".into();
        text.confirmation = "</p><script>bad()</script>".into();
        let page = confirmation_html(&text, "v1.checked", "safe");
        assert!(!page.contains("<img"));
        assert!(!page.contains("<script"));
        assert!(page.contains("&lt;img src=x onerror=bad()&gt; &amp; &quot;"));
        assert!(page.contains("&lt;/p&gt;&lt;script&gt;bad()&lt;/script&gt;"));
    }
}
