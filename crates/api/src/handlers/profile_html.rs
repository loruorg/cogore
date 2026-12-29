//! Public profiles use a live privacy check for HTML, JSON and local images.
use crate::{AppState, RequestId, http::Failure, models};
use axum::{
    Extension,
    extract::{Path, Query, State},
    http::{HeaderValue, header},
    response::{Html, IntoResponse, Response},
};
use cogore_common::error::ApiError;
use cogore_content::{ConceptId, Locale, concept::core_concept};
use cogore_render::profile::ProfileCard;
use serde::Deserialize;
use serde_json::{Value, json};
use std::{
    collections::BTreeMap,
    fmt::Write,
    sync::{Arc, OnceLock},
};

#[derive(Default, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ImageQuery {
    theme: Option<String>,
    v: Option<String>,
}
fn unavailable(id: &RequestId) -> Failure {
    Failure::new(ApiError::NotReady, id)
}
fn escape(value: &str) -> String {
    value
        .replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
        .replace('\'', "&#39;")
}
fn inline_json(value: &Value) -> String {
    value
        .to_string()
        .replace('<', "\\u003c")
        .replace('>', "\\u003e")
        .replace('&', "\\u0026")
        .replace('\u{2028}', "\\u2028")
        .replace('\u{2029}', "\\u2029")
}
fn words() -> &'static BTreeMap<String, String> {
    static WORDS: OnceLock<BTreeMap<String, String>> = OnceLock::new();
    WORDS.get_or_init(|| {
        serde_json::from_str(include_str!("../../../../packages/i18n/messages/en.json"))
            .expect("checked English catalog")
    })
}
fn label(key: &str, id: &RequestId) -> Result<&'static str, Failure> {
    words()
        .get(&format!("profile.{key}"))
        .map(String::as_str)
        .ok_or_else(|| unavailable(id))
}
pub(crate) fn card(profile: &models::PublicProfile, theme: &str) -> ProfileCard {
    ProfileCard {
        subject_id: profile.id.clone(),
        handle: profile.handle.clone(),
        rev: profile.rev.clone(),
        concepts: profile
            .progression
            .concepts
            .iter()
            .map(|c| c.mastery >= 0.6)
            .collect(),
        levels: profile.progression.stats.levels_passed,
        stars: profile.progression.stats.stars,
        daily: profile.progression.stats.daily_passes,
        theme: theme.into(),
    }
}
pub(crate) fn image_url(
    state: &AppState,
    card: &ProfileCard,
    id: &RequestId,
) -> Result<String, Failure> {
    let version = card.version().map_err(|_| unavailable(id))?;
    Ok(format!(
        "{}/u/{}/preview.png?theme={}&v={version}",
        state.config.public_site_url.trim_end_matches('/'),
        card.handle,
        card.theme
    ))
}
fn render_slots() -> Arc<tokio::sync::Semaphore> {
    static SLOTS: OnceLock<Arc<tokio::sync::Semaphore>> = OnceLock::new();
    SLOTS
        .get_or_init(|| Arc::new(tokio::sync::Semaphore::new(2)))
        .clone()
}
pub(crate) async fn svg(card: ProfileCard, id: &RequestId) -> Result<Response, Failure> {
    let permit = render_slots()
        .try_acquire_owned()
        .map_err(|_| unavailable(id))?;
    let svg = tokio::task::spawn_blocking(move || {
        let _permit = permit;
        card.svg()
    })
    .await
    .map_err(|_| unavailable(id))?
    .map_err(|_| unavailable(id))?;
    let mut response = svg.into_response();
    response.headers_mut().insert(
        header::CONTENT_TYPE,
        HeaderValue::from_static("image/svg+xml; charset=utf-8"),
    );
    response
        .headers_mut()
        .insert(header::CACHE_CONTROL, HeaderValue::from_static("no-store"));
    response.headers_mut().insert(
        header::CONTENT_SECURITY_POLICY,
        HeaderValue::from_static("default-src 'none'; sandbox"),
    );
    Ok(response)
}
pub async fn preview(
    State(state): State<AppState>,
    Extension(id): Extension<RequestId>,
    Path(handle): Path<String>,
    Query(query): Query<ImageQuery>,
) -> Result<Response, Failure> {
    let checked = super::learning::public_profile(&state, &handle, &id).await?;
    let theme = query.theme.as_deref().unwrap_or("oxblood");
    if !["oxblood", "white-mask"].contains(&theme) {
        return Err(Failure::new(ApiError::NotFound, &id));
    }
    let card = card(&checked.value, theme);
    if let Some(version) = query.v
        && (version.len() != 64
            || !version
                .bytes()
                .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
            || card.version().map_err(|_| unavailable(&id))? != version)
    {
        return Err(Failure::new(ApiError::NotFound, &id));
    }
    let permit = render_slots()
        .try_acquire_owned()
        .map_err(|_| unavailable(&id))?;
    let bytes = tokio::task::spawn_blocking(move || {
        let _permit = permit;
        card.png()
    })
    .await
    .map_err(|_| unavailable(&id))?
    .map_err(|_| unavailable(&id))?;
    let mut response = bytes.into_response();
    response
        .headers_mut()
        .insert(header::CONTENT_TYPE, HeaderValue::from_static("image/png"));
    response
        .headers_mut()
        .insert(header::CACHE_CONTROL, HeaderValue::from_static("no-store"));
    response.headers_mut().insert(
        "cross-origin-resource-policy",
        HeaderValue::from_static("same-origin"),
    );
    Ok(response)
}
pub async fn page(
    State(state): State<AppState>,
    Extension(id): Extension<RequestId>,
    Path(handle): Path<String>,
) -> Result<Response, Failure> {
    let checked = super::learning::public_profile(&state, &handle, &id).await?;
    let profile = &checked.value;
    let root = state
        .config
        .web_dist_path
        .as_deref()
        .ok_or_else(|| Failure::new(ApiError::NotConfigured, &id))?;
    let path = std::path::Path::new(root).join("u.html");
    if tokio::fs::metadata(&path)
        .await
        .map_err(|_| unavailable(&id))?
        .len()
        > 512 * 1024
    {
        return Err(unavailable(&id));
    }
    let shell = tokio::fs::read_to_string(path)
        .await
        .map_err(|_| unavailable(&id))?;
    let site = state.config.public_site_url.trim_end_matches('/');
    let canonical = format!("{site}/u/{}", profile.handle);
    let title = format!("{} · {}", profile.handle, label("title", &id)?);
    let description = format!(
        "{} on Cogore. REV {}. {} levels passed, {} stars and {} daily passes. View the concept board, recent runs and earned marks.",
        profile.handle,
        profile.rev,
        profile.progression.stats.levels_passed,
        profile.progression.stats.stars,
        profile.progression.stats.daily_passes
    );
    let image = image_url(&state, &card(profile, "oxblood"), &id)?;
    let structured = json!({"@context":"https://schema.org","@type":"ProfilePage","url":canonical,"dateCreated":profile.created_at,"mainEntity":{"@type":"Person","identifier":profile.id,"name":profile.display_name,"alternateName":profile.handle,"url":canonical}});
    let head = format!(
        r#"<meta name="robots" content="index, follow"><link rel="canonical" href="{}"><link rel="alternate" hreflang="en" href="{}"><link rel="alternate" hreflang="x-default" href="{}"><meta property="og:type" content="profile"><meta property="og:title" content="{}"><meta property="og:description" content="{}"><meta property="og:url" content="{}"><meta property="og:locale" content="en_US"><meta property="og:image" content="{}"><meta property="og:image:width" content="1200"><meta property="og:image:height" content="630"><meta property="og:image:alt" content="{}"><meta name="twitter:card" content="summary_large_image"><script type="application/ld+json">{}</script>"#,
        escape(&canonical),
        escape(&canonical),
        escape(&canonical),
        escape(&title),
        escape(&description),
        escape(&canonical),
        escape(&image),
        escape(&title),
        inline_json(&structured)
    );
    let body = body(&state, profile, &id)?;
    let nonce = cogore_auth::crypto::token().map_err(|error| Failure::auth(error, &id))?;
    let safe = json!({"id":profile.id,"handle":profile.handle,"words":{"share":label("share",&id)?,"unavailable":label("unavailable",&id)?,"retry":label("retry",&id)?,"checking":label("checking",&id)?}});
    let html = fill(&shell, &title, &description, &head, &body, &safe, &nonce)
        .ok_or_else(|| unavailable(&id))?;
    let mut response = Html(html).into_response();
    let api = reqwest::Url::parse(&state.config.public_api_url)
        .map_err(|_| unavailable(&id))?
        .origin()
        .ascii_serialization();
    let socket = api
        .replacen("https://", "wss://", 1)
        .replacen("http://", "ws://", 1);
    let csp = format!(
        "default-src 'self'; script-src 'self' 'nonce-{nonce}' https://api.micaforge.com https://challenges.cloudflare.com; style-src 'self' 'unsafe-inline'; img-src 'self' data: blob:; connect-src 'self' {api} {socket} https://api.micaforge.com; worker-src 'self'; font-src 'self'; frame-src https://challenges.cloudflare.com; object-src 'none'; base-uri 'none'; form-action 'self'; frame-ancestors 'self'"
    );
    response.headers_mut().insert(
        header::CONTENT_SECURITY_POLICY,
        HeaderValue::from_str(&csp).map_err(|_| unavailable(&id))?,
    );
    response
        .headers_mut()
        .insert(header::CACHE_CONTROL, HeaderValue::from_static("no-store"));
    Ok(response)
}
fn body(
    state: &AppState,
    profile: &models::PublicProfile,
    id: &RequestId,
) -> Result<String, Failure> {
    let t = |key| label(key, id).map(escape);
    let member = profile.created_at.get(..10).unwrap_or(&profile.created_at);
    let mut body = format!(
        r#"<header class="profile-header"><div class="profile-who"><h1>{}</h1><p class="profile-display">{}</p><p class="profile-member">{} <time datetime="{}">{}</time></p>"#,
        escape(&profile.handle),
        escape(&profile.display_name),
        t("memberSince")?,
        escape(member),
        escape(member)
    );
    if let Some(country) = &profile.country {
        let _ = write!(body, "<p>{}: {}</p>", t("country")?, escape(country));
    }
    let _ = write!(
        body,
        r#"</div><div class="profile-rev"><p>REV</p><p class="profile-rev-letter">{}</p></div></header><section aria-labelledby="profile-concepts"><h2 id="profile-concepts">{}</h2><ul class="profile-concepts" role="list">"#,
        escape(&profile.rev),
        t("concepts")?
    );
    let text = state.texts.get(&Locale::En);
    let parents: BTreeMap<&str, &str> = state
        .content
        .iter()
        .flat_map(|pack| &pack.concepts)
        .filter_map(|(page, spec)| Some((page.as_str(), spec.parent.as_deref()?)))
        .collect();
    body.push_str(&concept_items(
        &profile.progression.concepts,
        &parents,
        text,
        id,
    )?);
    let stats = &profile.progression.stats;
    let _ = write!(
        body,
        r#"</ul></section><section aria-labelledby="profile-stats"><h2 id="profile-stats">{}</h2><dl class="profile-stats">"#,
        t("stats")?
    );
    for (key, value) in [
        ("levels", u64::from(stats.levels_passed)),
        ("stars", u64::from(stats.stars)),
        ("daily", u64::from(stats.daily_passes)),
        ("duels", u64::from(stats.duel_wins)),
        ("xp", profile.progression.xp),
        ("streak", u64::from(profile.progression.streak.current)),
    ] {
        let _ = write!(body, "<div><dt>{}</dt><dd>{value}</dd></div>", t(key)?);
    }
    body.push_str("</dl>");
    // RET-16: one line with the final standing of the last season.
    if let Some(season) = &profile.progression.season {
        let line = t("season")?
            .replace("{season}", &season.season.to_string())
            .replace("{percent}", &season.top_percent.to_string());
        let _ = write!(body, r#"<p class="profile-season">{line}</p>"#);
    }
    let _ = write!(
        body,
        r#"</section><section aria-labelledby="profile-recent"><h2 id="profile-recent">{}</h2>"#,
        t("recent")?
    );
    if profile.recent_runs.is_empty() {
        let _ = write!(body, "<p class=\"profile-empty\">{}</p>", t("noRuns")?);
    } else {
        body.push_str("<ol class=\"profile-runs\" role=\"list\">");
        for run in &profile.recent_runs {
            let title = text
                .and_then(|pack| pack.levels.get(&run.level_ref))
                .map(|item| item.title.clone())
                .unwrap_or_else(|| run.level_ref.clone());
            let url = if state
                .content
                .as_ref()
                .is_some_and(|pack| pack.levels.contains_key(&run.level_ref))
            {
                Some(format!("/play/{}", run.level_ref))
            } else {
                run.level_ref
                    .strip_prefix("daily:")
                    .and_then(|n| n.parse::<u32>().ok())
                    .map(|n| format!("/daily/{n}"))
            };
            body.push_str("<li><div>");
            if let Some(url) = url {
                let _ = write!(body, "<a href=\"{}\">{}</a>", escape(&url), escape(&title));
            } else {
                let _ = write!(body, "<p>{}</p>", escape(&title));
            }
            let date = run.created_at.get(..10).unwrap_or(&run.created_at);
            let _ = write!(
                body,
                "<p class=\"profile-run-date\"><time datetime=\"{}\">{}</time></p></div><p>{}: {} · {} / 3 {}</p></li>",
                escape(date),
                escape(date),
                t("score")?,
                run.score,
                run.stars,
                t("stars")?
            );
        }
        body.push_str("</ol>");
    }
    let _ = write!(
        body,
        r#"</section><section aria-labelledby="profile-marks"><h2 id="profile-marks">{}</h2>"#,
        t("marks")?
    );
    if profile.progression.marks.is_empty() {
        let _ = write!(body, "<p class=\"profile-empty\">{}</p>", t("noMarks")?);
    } else {
        body.push_str("<ul class=\"profile-marks\" role=\"list\">");
        for mark in &profile.progression.marks {
            let Some((key, paths)) = mark_symbol(&mark.id) else {
                continue;
            };
            let _ = write!(
                body,
                "<li data-mark=\"{}\"><svg class=\"profile-mark-symbol\" viewBox=\"0 0 24 24\" aria-hidden=\"true\" focusable=\"false\">{}</svg><div><p>{}</p><time datetime=\"{}\">{}</time></div></li>",
                escape(&mark.id),
                paths,
                t(key)?,
                escape(&mark.earned_at),
                escape(mark.earned_at.get(..10).unwrap_or(&mark.earned_at))
            );
        }
        body.push_str("</ul>");
    }
    body.push_str("</section>");
    Ok(body)
}
/// The state of one concept from its mastery score: mastered, learning or not yet.
fn mastery_state(mastery: f64) -> &'static str {
    let mastery = mastery.clamp(0., 1.);
    if mastery >= 0.6 {
        "mastered"
    } else if mastery > 0. {
        "learning"
    } else {
        "unknown"
    }
}
/// The state of a core concept that has no score of its own, from its sub-concepts:
/// mastered when every sub-concept that is present is mastered, learning when one or
/// more is learning or mastered, else not yet.
fn derived_state(subs: &[&models::ConceptMastery]) -> &'static str {
    let states: Vec<&str> = subs.iter().map(|sub| mastery_state(sub.mastery)).collect();
    if !states.is_empty() && states.iter().all(|state| *state == "mastered") {
        "mastered"
    } else if states.iter().any(|state| *state != "unknown") {
        "learning"
    } else {
        "unknown"
    }
}
/// The concept board of the public page (RET-11): each concept shows its state only
/// (mastered, learning, not yet). Numbers stay private: the owner's browser adds them
/// from `/v1/me/progression` into the empty `data-percent` slot of every concept.
///
/// The board shows the 40 core taxonomy concepts in taxonomy order. A core concept
/// uses its own score when the API sends one, else `derived_state` of its
/// sub-concepts. Its sub-concepts go in a closed native `<details>`, so the board is
/// short on phones and works with JavaScript off. A concept that is not core and has
/// no known core parent shows as a chip after the core concepts.
fn concept_items(
    concepts: &[models::ConceptMastery],
    parents: &BTreeMap<&str, &str>,
    text: Option<&cogore_content::LocalePack>,
    id: &RequestId,
) -> Result<String, Failure> {
    let title = |concept: &str| {
        text.and_then(|pack| pack.concepts.get(concept))
            .map(|item| item.title.clone())
            .unwrap_or_else(|| concept.replace('-', " "))
    };
    let mut own = BTreeMap::new();
    let mut subs = BTreeMap::<&str, Vec<&models::ConceptMastery>>::new();
    let mut loose = Vec::new();
    for concept in concepts {
        let key = concept.concept_id.as_str();
        if core_concept(key).is_some() {
            own.insert(key, concept);
        } else if let Some(parent) = parents
            .get(key)
            .copied()
            .filter(|parent| core_concept(parent).is_some())
        {
            subs.entry(parent).or_default().push(concept);
        } else {
            loose.push(concept);
        }
    }
    let mut items = String::new();
    for core in ConceptId::ALL {
        let key = core.as_str();
        let children = subs.get(key).map(Vec::as_slice).unwrap_or_default();
        let state = match own.get(key) {
            Some(concept) => mastery_state(concept.mastery),
            None if children.is_empty() => continue,
            None => derived_state(children),
        };
        if children.is_empty() {
            chip(&mut items, key, &title(key), state, id)?;
            continue;
        }
        let _ = write!(
            items,
            r#"<li class="profile-core"><details class="profile-group"><summary class="profile-footprint" data-mastery="{state}" data-concept="{}"><span class="profile-concept-chip"><span class="profile-concept">{}</span> <span class="profile-chip-foot"><span class="profile-mastery">{}<span class="profile-percent" data-percent></span></span> {}</span></span></summary><ul class="profile-subs" role="list">"#,
            escape(key),
            escape(&title(key)),
            label(state, id).map(escape)?,
            count(children.len(), id)?,
        );
        for sub in children {
            let state = mastery_state(sub.mastery);
            let _ = write!(
                items,
                r#"<li class="profile-footprint" data-mastery="{state}" data-concept="{}"><p class="profile-concept">{}</p><p class="profile-mastery">{}<span class="profile-percent" data-percent></span></p></li>"#,
                escape(&sub.concept_id),
                escape(&title(&sub.concept_id)),
                label(state, id).map(escape)?,
            );
        }
        items.push_str("</ul></details></li>");
    }
    for concept in loose {
        let key = concept.concept_id.as_str();
        chip(
            &mut items,
            key,
            &title(key),
            mastery_state(concept.mastery),
            id,
        )?;
    }
    Ok(items)
}
/// The sub-concept count of a summary. The chip shows the number only, as space on a
/// phone is short; the words of the label are for screen readers.
fn count(count: usize, id: &RequestId) -> Result<String, Failure> {
    let words = label("subConcepts", id)?;
    let (before, after) = words.split_once("{count}").unwrap_or((words, ""));
    let hidden = |text: &str| {
        if text.is_empty() {
            String::new()
        } else {
            format!(r#"<span class="sr-only">{}</span>"#, escape(text))
        }
    };
    Ok(format!(
        r#"<span class="profile-count">{}{count}{}</span>"#,
        hidden(before),
        hidden(after)
    ))
}
/// One board chip with no sub-concepts.
fn chip(
    items: &mut String,
    concept: &str,
    title: &str,
    state: &str,
    id: &RequestId,
) -> Result<(), Failure> {
    let _ = write!(
        items,
        r#"<li class="profile-core"><div class="profile-footprint" data-mastery="{state}" data-concept="{}"><div class="profile-concept-chip"><p class="profile-concept">{}</p><p class="profile-mastery">{}<span class="profile-percent" data-percent></span></p></div></div></li>"#,
        escape(concept),
        escape(title),
        label(state, id).map(escape)?,
    );
    Ok(())
}
// Four fixed silkscreen symbols. No user SVG,
// network reference, arbitrary mark label, or font glyph enters this output.
fn mark_symbol(id: &str) -> Option<(&'static str, &'static str)> {
    Some(match id {
        "first-three-star-world" => (
            "mark.world",
            r#"<path d="M12 2l2.5 5 5.5.8-4 3.9.9 5.5-4.9-2.6-4.9 2.6.9-5.5-4-3.9L9.5 7 12 2ZM3 21h18M3 19v2m18-2v2"/>"#,
        ),
        "thirty-day-streak" => (
            "mark.streak",
            r#"<path d="M3 21h18M4 18v-4h5V9h5V4h6M4 14V7m5 2V4m5 0V2"/>"#,
        ),
        "hundred-duel-wins" => (
            "mark.duels",
            r#"<path d="M3 4h6l12 16M21 4h-6L3 20M3 4v5m18-5v5M3 20h5m13 0h-5"/>"#,
        ),
        "daily-top-one-percent" => (
            "mark.daily",
            r#"<path d="M4 20h16M6 17V9h5V4h7v13M11 17V9m4-8v3m-2-2 2-1 2 1"/>"#,
        ),
        _ => return None,
    })
}

#[allow(clippy::too_many_arguments)]
fn fill(
    shell: &str,
    title: &str,
    description: &str,
    head: &str,
    body: &str,
    data: &Value,
    nonce: &str,
) -> Option<String> {
    let replacements = [
        ("COGORE_PROFILE_TITLE", escape(title)),
        ("COGORE_PROFILE_DESCRIPTION", escape(description)),
        ("<!--COGORE_PROFILE_BODY-->", body.into()),
        ("COGORE_PROFILE_DATA", inline_json(data)),
        ("</head>", format!("{head}</head>")),
    ];
    if replacements.iter().any(|(key, _)| !shell.contains(key)) {
        return None;
    }
    let mut rest = shell;
    let mut result = String::with_capacity(shell.len() + body.len() + head.len());
    while let Some((at, key, value)) = replacements
        .iter()
        .filter_map(|(key, value)| rest.find(key).map(|at| (at, *key, value)))
        .min_by_key(|(at, _, _)| *at)
    {
        result.push_str(&rest[..at]);
        result.push_str(value);
        rest = &rest[at + key.len()..];
    }
    result.push_str(rest);
    Some(result.replace("<script", &format!("<script nonce=\"{nonce}\"")))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn concept(id: &str, mastery: f64) -> models::ConceptMastery {
        models::ConceptMastery {
            concept_id: id.into(),
            mastery,
            updated_at: "2026-10-01T00:00:00Z".into(),
        }
    }

    #[test]
    fn the_public_concept_board_shows_states_and_no_percent() {
        let id = RequestId("test".into());
        let html = concept_items(
            &[
                concept("caching", 0.82),
                concept("quorum-reads", 0.31),
                concept("sharding", 0.0),
            ],
            &BTreeMap::new(),
            None,
            &id,
        )
        .unwrap_or_else(|_| panic!("the English catalog has every state word"));
        assert!(!html.contains('%'));
        assert!(!html.contains("82"));
        assert!(html.contains(r#"data-mastery="mastered" data-concept="caching""#));
        assert!(html.contains(r#"data-mastery="learning" data-concept="quorum-reads""#));
        assert!(html.contains(r#"data-mastery="unknown" data-concept="sharding""#));
        assert!(html.contains(">quorum reads<"));
        for word in ["Mastered", "Learning", "Not yet learned"] {
            assert!(html.contains(word), "{word}");
        }
        // With no known parent, a concept that is not core is a chip after the core ones.
        assert!(!html.contains("<details"));
        assert!(html.find("\"caching\"") < html.find("\"quorum-reads\""));
    }

    #[test]
    fn core_concepts_hold_their_sub_concepts_in_closed_details() {
        let id = RequestId("test".into());
        let concepts = [
            concept("cache-aside", 0.9),
            concept("cache-stampede", 0.0),
            concept("caching", 0.0),
            concept("little-law", 0.3),
            concept("queue-depth", 0.0),
            concept("tail-latency", 0.7),
            concept("p99-budget", 0.65),
            concept("headroom", 0.0),
            concept("orphan-page", 0.4),
        ];
        let parents = BTreeMap::from([
            ("cache-aside", "caching"),
            ("cache-stampede", "caching"),
            ("little-law", "queueing"),
            ("queue-depth", "queueing"),
            ("tail-latency", "latency"),
            ("p99-budget", "latency"),
            ("headroom", "capacity"),
            ("orphan-page", "not-a-core-concept"),
        ]);
        let html = concept_items(&concepts, &parents, None, &id)
            .unwrap_or_else(|_| panic!("the English catalog has every board word"));
        // A core concept with its own score keeps it, even when a sub-concept is mastered.
        assert!(html.contains(r#"data-mastery="unknown" data-concept="caching""#));
        // With no own score: all present sub-concepts mastered, any one started, none.
        assert!(html.contains(r#"data-mastery="mastered" data-concept="latency""#));
        assert!(html.contains(r#"data-mastery="learning" data-concept="queueing""#));
        assert!(html.contains(r#"data-mastery="unknown" data-concept="capacity""#));
        // A core concept with no score and no sub-concept is not on the board.
        assert!(!html.contains(r#"data-concept="cost""#));
        // Taxonomy order, then the concept with an unknown parent.
        let at = |concept: &str| html.find(&format!("data-concept=\"{concept}\""));
        assert!(at("latency") < at("capacity"));
        assert!(at("capacity") < at("queueing"));
        assert!(at("queueing") < at("caching"));
        assert!(at("caching") < at("orphan-page"));
        // Closed native details, one per core concept with sub-concepts, with a count.
        assert_eq!(html.matches("<details class=\"profile-group\">").count(), 4);
        assert!(!html.contains(" open"));
        let count = |n: u8| format!(r#"<span class="sr-only">Sub-concepts: </span>{n}</span>"#);
        assert_eq!(html.matches(&count(2)).count(), 3);
        assert_eq!(html.matches(&count(1)).count(), 1);
        let caching = &html[at("caching").unwrap_or_default()..];
        let group = &caching[..caching.find("</details>").unwrap_or_default()];
        assert!(group.contains(r#"data-mastery="mastered" data-concept="cache-aside""#));
        assert!(group.contains(r#"data-mastery="unknown" data-concept="cache-stampede""#));
        // Each concept, core and sub, has one percent slot for the owner's view.
        let shown = concepts.len() + 3;
        assert_eq!(html.matches("data-concept=").count(), shown);
        assert_eq!(html.matches("data-percent").count(), shown);
        assert_eq!(html.matches("class=\"profile-footprint\"").count(), shown);
        assert!(!html.contains('%'));
    }
}
