pub mod html;
pub mod images;
mod read;
mod source;
mod title;
use crate::{
    AppState, RequestId,
    http::{self, ApiJson, ApiQuery, Failure},
    models::*,
};
use axum::{
    Extension, Json,
    extract::{ConnectInfo, Path, State},
    http::{HeaderMap, HeaderValue, StatusCode, header},
    response::{IntoResponse, Response},
};
use cogore_common::error::ApiError;
use cogore_render::card::CardInput;
pub(crate) use read::full_run_access;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use sqlx::Row;
use std::net::SocketAddr;
use uuid::Uuid;

#[derive(Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct Stored {
    card: CardInput,
    board: cogore_content::BoardSnapshot,
    preview: cogore_content::BoardSnapshot,
    result: Option<ShareResult>,
    run_id: Option<String>,
    handle: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    answer: Option<cogore_content::PlayerAnswer>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    hint_tier: Option<u8>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    path_selection: Option<cogore_content::path::PathSelection>,
}
fn pool<'a>(state: &'a AppState, id: &RequestId) -> Result<&'a sqlx::PgPool, Failure> {
    state.pool.as_ref().ok_or_else(|| unavailable(id))
}
fn unavailable(id: &RequestId) -> Failure {
    Failure::new(ApiError::NotReady, id)
}
fn invalid(message: &str, id: &RequestId) -> Failure {
    Failure::new(ApiError::Validation(message.into()), id)
}
fn parse<T: serde::de::DeserializeOwned>(value: &str, id: &RequestId) -> Result<T, Failure> {
    serde_json::from_value(json!(value)).map_err(|_| Failure::new(ApiError::NotFound, id))
}
fn wire(value: &impl Serialize) -> String {
    serde_json::to_value(value)
        .expect("wire enum")
        .as_str()
        .expect("wire string")
        .into()
}
async fn viewer(
    state: &AppState,
    headers: &HeaderMap,
    id: &RequestId,
) -> Result<Option<Uuid>, Failure> {
    if http::cookie(headers).is_some() {
        Ok(Some(http::session(state, headers, id).await?.user_id))
    } else {
        Ok(None)
    }
}

/// Keep original Path board number tokens through the share request decoder.
pub struct ShareSubmission {
    body: ShareCreate,
    board: Option<Box<serde_json::value::RawValue>>,
}
impl<'de> Deserialize<'de> for ShareSubmission {
    fn deserialize<D: serde::Deserializer<'de>>(decoder: D) -> Result<Self, D::Error> {
        let raw = Box::<serde_json::value::RawValue>::deserialize(decoder)?;
        let body: ShareCreate =
            serde_json::from_str(raw.get()).map_err(serde::de::Error::custom)?;
        let board = if matches!(
            &body,
            ShareCreate::Run {
                source: RunShareSource::Snapshot { .. },
                ..
            } | ShareCreate::Daily {
                source: RunShareSource::Snapshot { .. },
                ..
            }
        ) {
            #[derive(Deserialize)]
            struct Envelope {
                source: Box<serde_json::value::RawValue>,
            }
            #[derive(Deserialize)]
            struct Snapshot {
                board: Box<serde_json::value::RawValue>,
                #[serde(
                    rename = "pathSelection",
                    default,
                    deserialize_with = "crate::models::path_selection"
                )]
                _selection: Option<cogore_content::path::PathSelection>,
            }
            let envelope: Envelope =
                serde_json::from_str(raw.get()).map_err(serde::de::Error::custom)?;
            let source: Snapshot =
                serde_json::from_str(envelope.source.get()).map_err(serde::de::Error::custom)?;
            Some(source.board)
        } else {
            None
        };
        Ok(Self { body, board })
    }
}

pub async fn create(
    State(state): State<AppState>,
    Extension(id): Extension<RequestId>,
    headers: HeaderMap,
    peer: Option<Extension<ConnectInfo<SocketAddr>>>,
    ApiJson(ShareSubmission {
        body,
        board: raw_board,
    }): ApiJson<ShareSubmission>,
) -> Result<Response, Failure> {
    let user = viewer(&state, &headers, &id).await?;
    let auth = state.auth.as_ref().ok_or_else(|| unavailable(&id))?;
    let (options, token) = match &body {
        ShareCreate::Run {
            options, turnstile, ..
        }
        | ShareCreate::Daily {
            options, turnstile, ..
        }
        | ShareCreate::Board {
            options, turnstile, ..
        } => (options, turnstile.as_deref()),
        ShareCreate::Profile { options, .. } => (options, None),
    };
    if user.is_none() {
        auth.bot_check(token.unwrap_or_default())
            .await
            .map_err(|error| Failure::auth(error, &id))?;
    }
    let meta = http::meta(&state, &headers, peer);
    let subject = user
        .map(|user| user.as_bytes().to_vec())
        .unwrap_or_else(|| auth.ip_hash(&meta.ip));
    auth.rate_limit("shares", &subject, 30, 3600)
        .await
        .map_err(|error| Failure::auth(error, &id))?;
    let mut options = options.clone();
    if options.title.is_none()
        && let ShareCreate::Board {
            source: BoardShareSource::Snapshot { title, .. },
            ..
        } = &body
    {
        options.title = Some(title.clone());
    }
    let theme = options.theme.as_deref().unwrap_or("oxblood");
    if !["oxblood", "white-mask"].contains(&theme) {
        return Err(invalid("The share theme is invalid.", &id));
    }
    let locale = options.locale.unwrap_or(cogore_content::Locale::En);
    let source = match body {
        ShareCreate::Run { source, .. } => {
            source::run(
                &state,
                source::RunInput {
                    source,
                    raw_board: raw_board.as_deref(),
                },
                user,
                None,
                locale,
                &id,
            )
            .await?
        }
        ShareCreate::Daily {
            source,
            daily_number,
            ..
        } => {
            source::run(
                &state,
                source::RunInput {
                    source,
                    raw_board: raw_board.as_deref(),
                },
                user,
                Some(daily_number),
                locale,
                &id,
            )
            .await?
        }
        ShareCreate::Board { source, .. } => source::board(&state, source, user, &id).await?,
        ShareCreate::Profile { user_id, .. } => source::profile(&state, user_id, user, &id).await?,
    };
    // Check the safe preview card before the title goes to moderation, so a retry after
    // "not ready" does not send the same title again.
    let fallback = CardInput {
        kind: if source.level_ref.is_some() {
            "level"
        } else {
            "board"
        }
        .into(),
        board: if source.level_ref.is_some() {
            source.preview.clone()
        } else {
            Default::default()
        },
        catalog: source.catalog.clone(),
        title: if source.level_ref.is_some() {
            source.fallback_title.clone()
        } else {
            "Cogore sandbox".into()
        },
        result_line: String::new(),
        theme: "oxblood".into(),
        locale: cogore_content::Locale::En,
        part_labels: None,
    };
    let profile_share = matches!(source.kind, ShareKind::Profile);
    let cards = state.share_cards.as_ref();
    let fallback_key = if profile_share {
        None
    } else {
        let cards = cards.ok_or_else(|| unavailable(&id))?;
        let Some(fallback_key) = cards.fallback(fallback).await else {
            let mut problem = ApiError::NotReady.problem(&id.0);
            problem.detail =
                "The safe preview card is being prepared. Retry in two seconds.".into();
            let mut response = (StatusCode::SERVICE_UNAVAILABLE, Json(problem)).into_response();
            response.headers_mut().insert(
                header::CONTENT_TYPE,
                HeaderValue::from_static("application/problem+json"),
            );
            response
                .headers_mut()
                .insert(header::RETRY_AFTER, HeaderValue::from_static("2"));
            return Ok(response);
        };
        Some(fallback_key)
    };
    let (title, title_status, review) =
        if matches!(source.kind, ShareKind::Profile) && options.title.is_some() {
            let proposed = options.title.as_deref().unwrap();
            if proposed.chars().count() > 60
                || proposed
                    .chars()
                    .any(cogore_render::card::forbidden_text_char)
            {
                return Err(invalid("The title is invalid.", &id));
            }
            (
                source.fallback_title.clone(),
                ShareTitleStatus::Held,
                Some(json!({"proposed":{"title":proposed},"private":true})),
            )
        } else {
            title::moderate(
                &state,
                options.title.as_deref(),
                &source.fallback_title,
                &id,
            )
            .await?
        };
    let kind = wire(&source.kind);
    let result_line = source
        .result
        .as_ref()
        .map(|result| {
            format!(
                "{} · {} stars · {:.2} USD/mo · p99 {} · {} parts",
                if result.pass { "Passed" } else { "Failed" },
                result.stars,
                result.cost_usd_month,
                cogore_render::duration::format_duration_ms(result.p99_ms, locale),
                result.parts
            )
        })
        .unwrap_or_default();
    let card = CardInput {
        kind: kind.clone(),
        board: source.preview.clone(),
        catalog: source.catalog.clone(),
        title: title.clone(),
        result_line,
        theme: theme.into(),
        locale,
        part_labels: None,
    }
    .checked()
    .map_err(|_| invalid("The share card input is invalid.", &id))?;
    let share = cogore_auth::crypto::public_id().map_err(|error| Failure::auth(error, &id))?;
    let stored = Stored {
        card: card.clone(),
        board: source.board,
        preview: source.preview,
        result: source.result,
        run_id: source.run_id,
        handle: source.handle,
        path_selection: source.path_selection,
        answer: source.answer,
        hint_tier: Some(source.hint_tier),
    };
    let mut tx = pool(&state, &id)?
        .begin()
        .await
        .map_err(|_| unavailable(&id))?;
    let reference = if source.ref_id.is_empty() {
        share.clone()
    } else {
        source.ref_id
    };
    sqlx::query("INSERT INTO shares(id,kind,ref_id,owner_id,snapshot,theme,og_key,created_at,public,report,percentile,locale,title,title_status,content_version,level_ref,daily_number,seed,daily_closes_at) VALUES($1,$2,$3,$4,$5,$6,$7,$8,$9,$10,$11,$12,$13,$14,$15,$16,$17,$18,$19)")
        .bind(&share).bind(&kind).bind(reference).bind(user).bind(json!(stored)).bind(theme).bind(&fallback_key).bind(state.clock.now()).bind(options.public).bind(source.report.map(|report|json!(report))).bind(stored.result.as_ref().map(|result|json!(result.percentiles))).bind(wire(&locale)).bind(&title).bind(wire(&title_status)).bind(&source.pack.content_version).bind(&source.level_ref).bind(source.daily.map(|(n,_)|n)).bind(source.seed.map(|seed|seed.to_string())).bind(source.daily.map(|(_,close)|close)).execute(&mut *tx).await.map_err(|_|unavailable(&id))?;
    if let Some(details) = review {
        sqlx::query("INSERT INTO moderation_flags(id,subject_kind,subject_id,reason,status,details,created_at) VALUES($1,'share_text',$2,'share_title_review','new',$3,$4)").bind(Uuid::now_v7()).bind(&share).bind(details).bind(state.clock.now()).execute(&mut *tx).await.map_err(|_|unavailable(&id))?;
    }
    if !profile_share {
        sqlx::query(
            "INSERT INTO jobs(id,kind,payload,run_at,dedupe_key) VALUES($1,'og.render',$2,$3,$4)",
        )
        .bind(Uuid::now_v7())
        .bind(json!({"shareId":share}))
        .bind(state.clock.now())
        .bind(format!("og.render:{share}"))
        .execute(&mut *tx)
        .await
        .map_err(|_| unavailable(&id))?;
    }
    tx.commit().await.map_err(|_| unavailable(&id))?;
    if !profile_share
        && let Some(cards) = cards
        && let Ok(Ok(key)) = tokio::time::timeout(
            std::time::Duration::from_secs(2),
            cards.worker.store_card(card),
        )
        .await
    {
        sqlx::query("UPDATE shares SET og_key=$2 WHERE id=$1")
            .bind(&share)
            .bind(key)
            .execute(pool(&state, &id)?)
            .await
            .map_err(|_| unavailable(&id))?;
    }
    Ok((
        StatusCode::CREATED,
        Json(read::load(&state, &share, user, &id).await?),
    )
        .into_response())
}
pub async fn get(
    State(state): State<AppState>,
    Extension(id): Extension<RequestId>,
    headers: HeaderMap,
    Path(share): Path<String>,
) -> Result<Response, Failure> {
    let user = viewer(&state, &headers, &id).await?;
    let mut response = Json(read::load(&state, &share, user, &id).await?).into_response();
    response.headers_mut().insert(
        header::CACHE_CONTROL,
        HeaderValue::from_static("private, no-store"),
    );
    Ok(response)
}
#[derive(Deserialize)]
pub struct OembedQuery {
    url: String,
    maxwidth: Option<u32>,
    maxheight: Option<u32>,
    format: Option<String>,
}
pub async fn oembed(
    State(state): State<AppState>,
    Extension(id): Extension<RequestId>,
    ApiQuery(query): ApiQuery<OembedQuery>,
) -> Result<Json<Oembed>, Failure> {
    let not_found = || Failure::new(ApiError::NotFound, &id);
    let target = embed_target(&state.config.public_site_url, &query)
        .map_err(|message| invalid(message, &id))?;
    let (title, path, size) = match target {
        EmbedTarget::Share(share) => {
            let result = read::load(&state, &share, None, &id).await?;
            if !result.public {
                return Err(not_found());
            }
            (result.title, format!("/embed/{share}"), board_size(&query))
        }
        EmbedTarget::Lab { lab, settings } => {
            let catalog = cogore_common::discord::catalog();
            let page = catalog.labs.iter().find(|page| page.id == lab);
            let heights = catalog.lab_heights.get(&lab);
            let (Some(page), Some(heights)) = (page, heights) else {
                return Err(not_found());
            };
            let path = format!("/embed/labs/{lab}{settings}");
            (page.title.clone(), path, lab_size(&query, *heights))
        }
    };
    let (width, height) = size.map_err(|message| invalid(message, &id))?;
    let site = state.config.public_site_url.trim_end_matches('/');
    let escape = |value: &str| {
        value
            .replace('&', "&amp;")
            .replace('"', "&quot;")
            .replace('<', "&lt;")
            .replace('>', "&gt;")
            .replace('\'', "&#39;")
    };
    Ok(Json(Oembed {
        kind: OembedKind::Rich,
        version: "1.0".into(),
        author_name: "Cogore".into(),
        provider_name: "Cogore".into(),
        provider_url: site.into(),
        html: format!(
            "<iframe src=\"{}{}\" title=\"{}\" width=\"{}\" height=\"{}\" frameborder=\"0\" loading=\"lazy\" allow=\"fullscreen\"></iframe>",
            escape(site),
            escape(&path),
            escape(&title),
            width,
            height
        ),
        title,
        width,
        height,
    }))
}
#[derive(Debug, PartialEq)]
enum EmbedTarget {
    Share(String),
    /// `settings` is the fragment of a shared lab link, with its `#`, or empty.
    Lab {
        lab: String,
        settings: String,
    },
}
fn embed_target(site: &str, query: &OembedQuery) -> Result<EmbedTarget, &'static str> {
    let site = reqwest::Url::parse(site).map_err(|_| "Invalid site URL.")?;
    let url = reqwest::Url::parse(&query.url).map_err(|_| "Invalid share URL.")?;
    if url.origin() != site.origin()
        || !url.username().is_empty()
        || url.password().is_some()
        || url.query().is_some()
        || query
            .format
            .as_deref()
            .is_some_and(|format| format != "json")
    {
        return Err("Invalid share URL or format.");
    }
    let mut segments: Vec<_> = url
        .path()
        .trim_end_matches('/')
        .split('/')
        .filter(|part| !part.is_empty())
        .collect();
    if let ["labs", lab] | ["embed", "labs", lab] = segments[..] {
        return Ok(EmbedTarget::Lab {
            lab: lab.into(),
            settings: lab_settings(url.fragment())?,
        });
    }
    if url.fragment().is_some() {
        return Err("Invalid share URL or format.");
    }
    if segments.len() == 3
        && serde_json::from_value::<cogore_content::Locale>(json!(segments[0])).is_ok()
    {
        segments.remove(0);
    }
    if segments.len() != 2
        || !["s", "embed"].contains(&segments[0])
        || segments[1].len() != 12
        || !segments[1].bytes().all(|c| c.is_ascii_alphanumeric())
    {
        return Err("Invalid share path.");
    }
    Ok(EmbedTarget::Share(segments[1].into()))
}
/// The settings of a shared lab, in the link format of `features/labs/kit/state.ts`.
fn lab_settings(fragment: Option<&str>) -> Result<String, &'static str> {
    let Some(fragment) = fragment else {
        return Ok(String::new());
    };
    let code = fragment
        .strip_prefix("v1:")
        .ok_or("Invalid lab settings.")?;
    if fragment.len() >= 2048
        || !code
            .bytes()
            .all(|c| c.is_ascii_alphanumeric() || c == b'-' || c == b'_')
    {
        return Err("Invalid lab settings.");
    }
    Ok(format!("#{fragment}"))
}
fn board_size(query: &OembedQuery) -> Result<(u32, u32), &'static str> {
    let width = query.maxwidth.unwrap_or(960).min(1920);
    let height = query.maxheight.unwrap_or(540).min(1080);
    let unit = (width / 16).min(height / 9);
    if unit < 20 {
        return Err("The embed is at least 320 by 180 pixels.");
    }
    Ok((unit * 16, unit * 9))
}
/// A lab page is at most 768 pixels wide. Its goal and its link need 140 pixels of height.
fn lab_size(query: &OembedQuery, [phone, wide]: [u32; 2]) -> Result<(u32, u32), &'static str> {
    let width = query.maxwidth.unwrap_or(768).min(768);
    let full = 140 + if width < 640 { phone } else { wide };
    let height = query.maxheight.unwrap_or(full).min(full);
    if width < 320 || height < 180 {
        return Err("The embed is at least 320 by 180 pixels.");
    }
    Ok((width, height))
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn oembed_bounds_and_origin() {
        let site = "https://cogore.com";
        let mut q = OembedQuery {
            url: "https://cogore.com/ja/s/Abc123456789".into(),
            maxwidth: Some(500),
            maxheight: Some(300),
            format: None,
        };
        assert_eq!(
            embed_target(site, &q).unwrap(),
            EmbedTarget::Share("Abc123456789".into())
        );
        assert_eq!(board_size(&q).unwrap(), (496, 279));
        q.maxwidth = Some(319);
        assert!(board_size(&q).is_err());
        for url in [
            "https://evil.test/s/Abc123456789",
            "https://user@cogore.com/s/Abc123456789",
            "https://cogore.com/s/Abc123456789?t=x",
            "https://cogore.com/s/Abc123456789#x",
            "https://cogore.com/no/s/Abc123456789",
        ] {
            q.url = url.into();
            assert!(embed_target(site, &q).is_err());
        }
    }
    #[test]
    fn oembed_labs_keep_their_settings() {
        let site = "https://cogore.com";
        let mut q = OembedQuery {
            url: "https://cogore.com/labs/kv-pages#v1:W10".into(),
            maxwidth: None,
            maxheight: None,
            format: Some("json".into()),
        };
        let shared = EmbedTarget::Lab {
            lab: "kv-pages".into(),
            settings: "#v1:W10".into(),
        };
        assert_eq!(embed_target(site, &q).unwrap(), shared);
        assert_eq!(lab_size(&q, [600, 400]).unwrap(), (768, 540));
        q.maxwidth = Some(390);
        assert_eq!(lab_size(&q, [600, 400]).unwrap(), (390, 740));
        q.maxheight = Some(500);
        assert_eq!(lab_size(&q, [600, 400]).unwrap(), (390, 500));
        q.maxheight = Some(100);
        assert!(lab_size(&q, [600, 400]).is_err());
        for url in [
            "https://cogore.com/labs/kv-pages#\"onload=x",
            "https://cogore.com/labs/kv-pages#main",
            "https://cogore.com/labs/kv-pages?x=1",
        ] {
            q.url = url.into();
            assert!(embed_target(site, &q).is_err());
        }
        let catalog = cogore_common::discord::catalog();
        assert!(
            catalog
                .labs
                .iter()
                .all(|lab| catalog.lab_heights.contains_key(&lab.id))
        );
    }
}

#[derive(serde::Deserialize)]
pub struct PreviewQuery {
    image: Option<String>,
}

/// The exact generated card SVG, with fixed glyph paths and no solution data.
pub async fn preview_svg(
    State(state): State<AppState>,
    Extension(id): Extension<RequestId>,
    Path(share): Path<String>,
    ApiQuery(query): ApiQuery<PreviewQuery>,
) -> Result<Response, Failure> {
    if query.image.as_ref().is_some_and(|image| image.len() > 2048) {
        return Err(invalid("The preview image URL is too long.", &id));
    }
    let checked_share = read::load(&state, &share, None, &id).await?;
    if let SharePayload::Profile { handle, user_id } = &checked_share.payload {
        let owner = Uuid::parse_str(user_id).map_err(|_| Failure::new(ApiError::NotFound, &id))?;
        let checked = super::learning::public_profile_for_user(&state, handle, owner, &id).await?;
        let theme: String = sqlx::query_scalar("SELECT theme FROM shares WHERE id=$1")
            .bind(&share)
            .fetch_one(pool(&state, &id)?)
            .await
            .map_err(|_| unavailable(&id))?;
        let card = super::profile_html::card(&checked.value, &theme);
        let image = super::profile_html::image_url(&state, &card, &id)?;
        if query
            .image
            .as_ref()
            .is_some_and(|requested| requested != &image)
        {
            return Err(Failure::new(ApiError::NotFound, &id));
        }
        return super::profile_html::svg(card, &id).await;
    }
    let row = sqlx::query("SELECT snapshot,og_key FROM shares WHERE id=$1")
        .bind(&share)
        .fetch_one(pool(&state, &id)?)
        .await
        .map_err(|_| unavailable(&id))?;
    let stored: Stored =
        serde_json::from_value(row.get("snapshot")).map_err(|_| unavailable(&id))?;
    let current_key = stored.card.key().map_err(|_| unavailable(&id))?;
    let current_url = format!(
        "{}/{}",
        state.config.public_cdn_url.trim_end_matches('/'),
        current_key
    );
    // Compare the same checked card used below. Never fetch or redirect to this query value.
    if query
        .image
        .as_ref()
        .is_some_and(|image| image != &current_url)
    {
        return Err(Failure::new(ApiError::NotFound, &id));
    }
    if row.get::<Option<String>, _>("og_key").as_deref() != Some(current_key.as_str()) {
        // Keep an older/fallback PNG visible. Never claim a different SVG matches it.
        let pending: bool = sqlx::query_scalar("SELECT EXISTS(SELECT 1 FROM jobs WHERE kind='og.render' AND payload->>'shareId'=$1 AND status IN ('pending','running'))")
            .bind(&share).fetch_one(pool(&state,&id)?).await.map_err(|_|unavailable(&id))?;
        return Err(if pending {
            unavailable(&id)
        } else {
            Failure::new(ApiError::NotFound, &id)
        });
    }
    let cards = state.share_cards.as_ref().ok_or_else(|| unavailable(&id))?;
    let svg = tokio::time::timeout(
        std::time::Duration::from_secs(2),
        cards.worker.preview_card(stored.card),
    )
    .await
    .map_err(|_| unavailable(&id))?
    .map_err(|_| unavailable(&id))?;
    let mut response = svg.into_response();
    response.headers_mut().insert(
        header::CONTENT_TYPE,
        HeaderValue::from_static("image/svg+xml; charset=utf-8"),
    );
    response.headers_mut().insert(
        header::CACHE_CONTROL,
        HeaderValue::from_static("private, no-store"),
    );
    response.headers_mut().insert(
        header::CONTENT_SECURITY_POLICY,
        HeaderValue::from_static("default-src 'none'; sandbox"),
    );
    response.headers_mut().insert(
        "x-content-type-options",
        HeaderValue::from_static("nosniff"),
    );
    Ok(response)
}

#[cfg(test)]
mod path_wire_tests {
    use super::*;

    fn snapshot(selection: &str, board: &str) -> String {
        format!(
            r#"{{"kind":"run","source":{{"type":"snapshot","levelRef":"light-02","seed":"1","board":{board}{selection}}}}}"#
        )
    }

    #[test]
    fn path_share_keeps_raw_board_numbers_and_checks_selection_tokens() {
        let board = r#"{"parts":[],"connections":[],"zones":[],"catalogVersion":"1","priceTable":"2026-10"}"#;
        for selection in ["", r#", "pathSelection":{"controls":[]}"#] {
            let parsed: ShareSubmission =
                serde_json::from_str(&snapshot(selection, board)).unwrap();
            assert_eq!(parsed.board.unwrap().get(), board);
        }
        for selection in [
            r#", "pathSelection":null"#,
            r#", "pathSelection":{"controls":[],"source":{}}"#,
            r#", "pathSelection":{"controls":[{"kind":"distance","controlId":"range","valueUm":1.00000000000000000001}]}"#,
            r#", "pathSelection":{"controls":[{"kind":"distance","controlId":"range","valueUm":1e-999}]}"#,
            r#", "pathSelection":{"controls":[],"controls":[]}"#,
        ] {
            assert!(
                serde_json::from_str::<ShareSubmission>(&snapshot(selection, board)).is_err(),
                "{selection}"
            );
        }
        // Exact integral decimals and exponents are valid Path numbers.
        for value in ["1.0", "1e3"] {
            let selection = format!(
                r#", "pathSelection":{{"controls":[{{"kind":"distance","controlId":"range","valueUm":{value}}}]}}"#
            );
            assert!(serde_json::from_str::<ShareSubmission>(&snapshot(&selection, board)).is_ok());
        }
        let numbered = board.replace(
            "\"parts\":[]",
            r#""parts":[{"id":"examplepart1","type":"hw.dram","props":{"count":1e3},"x":-0.0}]"#,
        );
        let parsed: ShareSubmission = serde_json::from_str(&snapshot("", &numbered)).unwrap();
        assert_eq!(parsed.board.unwrap().get(), numbered);
    }
}
