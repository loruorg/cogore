//! Public Daily HTML contains authored text and the given-board preview only.
use crate::{AppState, RequestId, http::Failure};
use axum::{
    Extension,
    extract::{Path, State},
    http::{HeaderValue, header},
    response::{Html, IntoResponse, Response},
};
use cogore_common::error::ApiError;
use cogore_content::{LevelSpec, LevelText, Locale};
use serde_json::{Value, json};
use sqlx::Row;

pub async fn today(
    State(state): State<AppState>,
    Extension(id): Extension<RequestId>,
) -> Result<Response, Failure> {
    render(&state, None, Locale::En, &id).await
}
pub async fn number(
    State(state): State<AppState>,
    Extension(id): Extension<RequestId>,
    Path(n): Path<String>,
) -> Result<Response, Failure> {
    render(
        &state,
        Some(super::daily::number(&n, &id)?),
        Locale::En,
        &id,
    )
    .await
}
pub async fn locale_today(
    State(state): State<AppState>,
    Extension(id): Extension<RequestId>,
    Path(locale): Path<String>,
) -> Result<Response, Failure> {
    render(&state, None, parse_locale(&locale, &id)?, &id).await
}
pub async fn locale_number(
    State(state): State<AppState>,
    Extension(id): Extension<RequestId>,
    Path((locale, n)): Path<(String, String)>,
) -> Result<Response, Failure> {
    render(
        &state,
        Some(super::daily::number(&n, &id)?),
        parse_locale(&locale, &id)?,
        &id,
    )
    .await
}
fn parse_locale(value: &str, id: &RequestId) -> Result<Locale, Failure> {
    serde_json::from_value(json!(value)).map_err(|_| Failure::new(ApiError::NotFound, id))
}
fn escape(value: &str) -> String {
    value
        .replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
        .replace('\'', "&#39;")
}
fn safe_json(value: &Value) -> String {
    value
        .to_string()
        .replace('<', "\\u003c")
        .replace('>', "\\u003e")
        .replace('&', "\\u0026")
        .replace('\u{2028}', "\\u2028")
        .replace('\u{2029}', "\\u2029")
}
fn asset<'a>(
    value: Option<&'a String>,
    state: &AppState,
    id: &RequestId,
    name: &str,
    extension: &str,
) -> Result<&'a str, Failure> {
    let value = value.ok_or_else(|| Failure::new(ApiError::NotReady, id))?;
    let prefix = format!(
        "{}/daily/",
        state.config.public_cdn_url.trim_end_matches('/')
    );
    let tail = value
        .strip_prefix(&prefix)
        .ok_or_else(|| Failure::new(ApiError::NotReady, id))?;
    let Some((hash, file)) = tail.split_once('/') else {
        return Err(Failure::new(ApiError::NotReady, id));
    };
    if hash.len() != 64
        || !hash
            .bytes()
            .all(|byte| byte.is_ascii_digit() || (b'a'..=b'f').contains(&byte))
        || file != format!("{name}.{extension}")
    {
        return Err(Failure::new(ApiError::NotReady, id));
    }
    Ok(value)
}
async fn render(
    state: &AppState,
    n: Option<i32>,
    locale: Locale,
    id: &RequestId,
) -> Result<Response, Failure> {
    let (day, row) = super::daily::load_row(state, n, id).await?;
    #[cfg(feature = "integration-tests")]
    {
        let gate = state.daily_html_read_gate.lock().await.take();
        if let Some((entered, release)) = gate {
            entered.notify_one();
            release
                .acquire()
                .await
                .map_err(|_| Failure::new(ApiError::Internal, id))?
                .forget();
        }
    }
    let locale_id =
        serde_json::to_value(locale).map_err(|_| Failure::new(ApiError::Internal, id))?;
    let locale_id = locale_id
        .as_str()
        .ok_or_else(|| Failure::new(ApiError::Internal, id))?;
    let texts: Value = row.get("texts");
    let meta: Value = row.get("gen_meta");
    let level: LevelSpec = serde_json::from_value(row.get("level_spec"))
        .map_err(|_| Failure::new(ApiError::NotReady, id))?;
    let words: LevelText = serde_json::from_value(
        texts
            .get(locale_id)
            .cloned()
            .ok_or_else(|| Failure::new(ApiError::NotFound, id))?,
    )
    .map_err(|_| Failure::new(ApiError::NotReady, id))?;
    if !day.pack_urls.contains_key(locale_id)
        || meta["reviewLocales"]
            .as_array()
            .is_some_and(|items| items.contains(&json!(locale)))
    {
        return Err(Failure::new(ApiError::NotFound, id));
    }
    cogore_content::validate::validate_level_text(&level, &words)
        .map_err(|_| Failure::new(ApiError::NotReady, id))?;
    let preview_key = if locale == Locale::En {
        "preview".into()
    } else {
        format!("preview-{locale_id}")
    };
    let og_key = if locale == Locale::En {
        "og".into()
    } else {
        format!("og-{locale_id}")
    };
    let preview = asset(
        day.pack_urls.get(&preview_key),
        state,
        id,
        &preview_key,
        "svg",
    )?;
    let og = asset(day.pack_urls.get(&og_key), state, id, &og_key, "png")?;
    asset(day.pack_urls.get("core"), state, id, "core", "json")?;
    asset(day.pack_urls.get(locale_id), state, id, locale_id, "json")?;
    let path = std::path::Path::new(
        state
            .config
            .web_dist_path
            .as_deref()
            .ok_or_else(|| Failure::new(ApiError::NotConfigured, id))?,
    )
    .join("daily.html");
    let metadata = tokio::fs::metadata(&path)
        .await
        .map_err(|_| Failure::new(ApiError::NotReady, id))?;
    if metadata.len() > 512 * 1024 {
        return Err(Failure::new(ApiError::NotReady, id));
    }
    let shell = tokio::fs::read_to_string(path)
        .await
        .map_err(|_| Failure::new(ApiError::NotReady, id))?;
    let prefix = if locale == Locale::En {
        String::new()
    } else {
        format!("/{locale_id}")
    };
    let canonical = format!(
        "{}{prefix}/daily/{}",
        state.config.public_site_url.trim_end_matches('/'),
        day.n
    );
    // The number is an address, not a count of boards, so the title names the day.
    let title = format!("{} · {}", words.title, day.date);
    let head = format!(
        "<meta name=\"robots\" content=\"index, follow\"><link rel=\"canonical\" href=\"{}\"><meta property=\"og:type\" content=\"website\"><meta property=\"og:title\" content=\"{}\"><meta property=\"og:description\" content=\"{}\"><meta property=\"og:url\" content=\"{}\"><meta property=\"og:image\" content=\"{}\"><meta property=\"og:image:width\" content=\"1200\"><meta property=\"og:image:height\" content=\"630\"><meta property=\"og:locale\" content=\"{}\"><meta name=\"twitter:card\" content=\"summary_large_image\">",
        escape(&canonical),
        escape(&title),
        escape(&words.brief),
        escape(&canonical),
        escape(og),
        locale_id
    );
    let body = format!(
        "<h1>{}</h1><p>{}</p><p><time datetime=\"{}\">{} · UTC</time></p><img crossorigin=\"anonymous\" src=\"{}\" alt=\"{}\" width=\"960\" height=\"540\">",
        escape(&title),
        escape(&words.brief),
        escape(&day.date),
        escape(&day.date),
        escape(preview),
        escape(&words.title)
    );
    let nonce = uuid::Uuid::now_v7().simple().to_string();
    let mut public_day = json!(day);
    public_day
        .as_object_mut()
        .ok_or_else(|| Failure::new(ApiError::Internal, id))?
        .remove("serverTime");
    let data = json!({"day":public_day,"locale":locale,"title":words.title,"brief":words.brief});
    let replacements = [
        ("COGORE_DAILY_TITLE", escape(&title)),
        ("COGORE_DAILY_DESCRIPTION", escape(&words.brief)),
        ("<!--COGORE_DAILY_BODY-->", body),
        ("COGORE_DAILY_DATA", safe_json(&data)),
        ("</head>", format!("{head}</head>")),
    ];
    if replacements
        .iter()
        .any(|(marker, _)| !shell.contains(marker))
    {
        return Err(Failure::new(ApiError::NotReady, id));
    }
    let shell = shell
        .replace("<html lang=\"en\"", &format!("<html lang=\"{locale_id}\""))
        .replace("<script", &format!("<script nonce=\"{nonce}\""));
    let mut tail = shell.as_str();
    let mut html = String::with_capacity(shell.len() + 4096);
    while let Some((offset, marker, value)) = replacements
        .iter()
        .filter_map(|(marker, value)| tail.find(marker).map(|at| (at, *marker, value)))
        .min_by_key(|(at, _, _)| *at)
    {
        html.push_str(&tail[..offset]);
        html.push_str(value);
        tail = &tail[offset + marker.len()..];
    }
    html.push_str(tail);
    let origin = |value: &str| {
        reqwest::Url::parse(value)
            .map(|url| url.origin().ascii_serialization())
            .map_err(|_| Failure::new(ApiError::NotReady, id))
    };
    let api = origin(&state.config.public_api_url)?;
    let cdn = origin(&state.config.public_cdn_url)?;
    let csp = format!(
        "default-src 'self'; script-src 'self' 'nonce-{nonce}' 'wasm-unsafe-eval' https://api.micaforge.com https://challenges.cloudflare.com; style-src 'self' 'unsafe-inline'; img-src 'self' {cdn} data: blob:; connect-src 'self' {api} {cdn} https://api.micaforge.com; worker-src 'self' blob:; font-src 'self'; frame-src https://challenges.cloudflare.com; object-src 'none'; base-uri 'none'; form-action 'self'; frame-ancestors 'self'"
    );
    let mut response = Html(html).into_response();
    response.headers_mut().insert(
        header::CONTENT_SECURITY_POLICY,
        HeaderValue::from_str(&csp).map_err(|_| Failure::new(ApiError::Internal, id))?,
    );
    response
        .headers_mut()
        .insert(header::CACHE_CONTROL, HeaderValue::from_static("no-store"));
    Ok(response)
}
