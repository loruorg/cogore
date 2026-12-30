//! Request-time metadata over fixed Astro shells. Initial HTML never contains a solution.
use super::*;
use axum::response::{Html, Redirect};
use cogore_content::Locale;

pub async fn page(
    State(state): State<AppState>,
    Extension(id): Extension<RequestId>,
    Path(share): Path<String>,
) -> Result<Response, Failure> {
    render(&state, &share, Locale::En, false, false, &id).await
}
pub async fn embed(
    State(state): State<AppState>,
    Extension(id): Extension<RequestId>,
    Path(share): Path<String>,
) -> Result<Response, Failure> {
    render(&state, &share, Locale::En, true, false, &id).await
}
pub async fn locale_page(
    State(state): State<AppState>,
    Extension(id): Extension<RequestId>,
    Path((locale, share)): Path<(String, String)>,
) -> Result<Response, Failure> {
    render(&state, &share, parse(&locale, &id)?, false, true, &id).await
}
pub async fn locale_embed(
    State(state): State<AppState>,
    Extension(id): Extension<RequestId>,
    Path((locale, share)): Path<(String, String)>,
) -> Result<Response, Failure> {
    render(&state, &share, parse(&locale, &id)?, true, true, &id).await
}
pub async fn daily(
    State(state): State<AppState>,
    Extension(id): Extension<RequestId>,
    Path(number): Path<u32>,
) -> Result<Redirect, Failure> {
    daily_redirect(&state, number, Locale::En, &id).await
}
pub async fn locale_daily(
    State(state): State<AppState>,
    Extension(id): Extension<RequestId>,
    Path((locale, number)): Path<(String, u32)>,
) -> Result<Redirect, Failure> {
    daily_redirect(&state, number, parse(&locale, &id)?, &id).await
}
async fn daily_redirect(
    state: &AppState,
    number: u32,
    locale: Locale,
    id: &RequestId,
) -> Result<Redirect, Failure> {
    published(state, locale, id)?;
    let n = i32::try_from(number).map_err(|_| Failure::new(ApiError::NotFound, id))?;
    let exists: bool = sqlx::query_scalar(
        "SELECT EXISTS(SELECT 1 FROM daily_levels WHERE n=$1 AND status='published')",
    )
    .bind(n)
    .fetch_one(pool(state, id)?)
    .await
    .map_err(|_| unavailable(id))?;
    if !exists {
        return Err(Failure::new(ApiError::NotFound, id));
    }
    Ok(Redirect::permanent(&format!(
        "{}{}/daily/{number}",
        state.config.public_site_url.trim_end_matches('/'),
        prefix(locale)
    )))
}
fn prefix(locale: Locale) -> String {
    if locale == Locale::En {
        String::new()
    } else {
        format!("/{}", wire(&locale))
    }
}
fn published(state: &AppState, locale: Locale, id: &RequestId) -> Result<(), Failure> {
    if !state.texts.contains_key(&locale) {
        return Err(Failure::new(ApiError::NotFound, id));
    }
    Ok(())
}
/// UI words from the message catalog of the page locale (English fills a gap).
fn word(locale: Locale, key: &str, id: &RequestId) -> Result<&'static str, Failure> {
    cogore_common::messages::text(&wire(&locale), key).ok_or_else(|| unavailable(id))
}
/// Fills `{name}` placeholders in one pass, so a value never becomes a placeholder.
fn fill(template: &str, values: &[(&str, &str)]) -> String {
    let mut output = String::with_capacity(template.len());
    let mut rest = template;
    while let Some(open) = rest.find('{') {
        output.push_str(&rest[..open]);
        let after = &rest[open + 1..];
        let value = after.find('}').and_then(|close| {
            values
                .iter()
                .find(|(name, _)| *name == &after[..close])
                .map(|(_, value)| (close, *value))
        });
        match value {
            Some((close, value)) => {
                output.push_str(value);
                rest = &after[close + 1..];
            }
            None => {
                output.push('{');
                rest = after;
            }
        }
    }
    output.push_str(rest);
    output
}
fn escape(text: &str) -> String {
    text.replace('&', "&amp;")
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
async fn render(
    state: &AppState,
    share_id: &str,
    locale: Locale,
    embed: bool,
    locale_route: bool,
    id: &RequestId,
) -> Result<Response, Failure> {
    published(state, locale, id)?;
    // Ignore session state: a crawler or a cached initial document gets the same safe view.
    let share = read::load(state, share_id, None, id).await?;
    if embed && !share.public {
        return Err(Failure::new(ApiError::NotFound, id));
    }
    let root = state
        .config
        .web_dist_path
        .as_deref()
        .ok_or_else(|| Failure::new(ApiError::NotConfigured, id))?;
    let template_path =
        std::path::Path::new(root).join(if embed { "embed.html" } else { "s.html" });
    let metadata = tokio::fs::metadata(&template_path)
        .await
        .map_err(|_| unavailable(id))?;
    if metadata.len() > 512 * 1024 {
        return Err(unavailable(id));
    }
    let template = tokio::fs::read_to_string(template_path)
        .await
        .map_err(|_| unavailable(id))?;
    let site = state.config.public_site_url.trim_end_matches('/');
    let path_prefix = if locale_route {
        format!("/{}", wire(&locale))
    } else {
        prefix(locale)
    };
    let share_url = format!("{site}{path_prefix}/s/{share_id}");
    let document_url = if embed {
        format!("{site}{path_prefix}/embed/{share_id}")
    } else {
        share_url.clone()
    };
    let action_url = match &share.payload {
        SharePayload::Run { design } => {
            format!("{site}{}/play/{}", prefix(locale), design.level_ref)
        }
        SharePayload::Daily { daily_number, .. } => {
            format!("{site}{}/daily/{daily_number}", prefix(locale))
        }
        SharePayload::Profile { handle, .. } => format!("{site}/u/{handle}"),
        SharePayload::Board { .. } => format!("{site}/sandbox"),
    };
    let canonical = if !share.public || embed {
        document_url.clone()
    } else {
        match &share.payload {
            SharePayload::Daily { .. } | SharePayload::Profile { .. } => action_url.clone(),
            // A public run share stays self-canonical until its published /l page exists.
            // /play is noindex and must remain only the current action target.
            SharePayload::Run { .. } | SharePayload::Board { .. } => document_url.clone(),
        }
    };
    let t = |key: &str| word(locale, key, id);
    let profile = matches!(share.payload, SharePayload::Profile { .. });
    let description = match share.result.as_ref() {
        Some(result) => {
            let latency = if result.p99_ms >= 1000. {
                format!("{:.1} s", result.p99_ms / 1000.)
            } else {
                format!("{:.0} ms", result.p99_ms)
            };
            fill(
                t("share.page.summary")?,
                &[
                    (
                        "result",
                        t(if result.pass {
                            "share.page.passed"
                        } else {
                            "share.page.failed"
                        })?,
                    ),
                    ("cost", format!("{:.2}", result.cost_usd_month).as_str()),
                    ("latency", latency.as_str()),
                    ("parts", result.parts.to_string().as_str()),
                ],
            )
        }
        None if profile => t("share.page.profileDescription")?.into(),
        None => t("share.page.description")?.into(),
    };
    let image_label = fill(
        t(if profile {
            "share.page.profileCardAlt"
        } else {
            "share.page.cardAlt"
        })?,
        &[("title", share.title.as_str())],
    );
    let mut head = format!(
        "<meta name=\"robots\" content=\"{}\"><link rel=\"canonical\" href=\"{}\"><meta property=\"og:type\" content=\"website\"><meta property=\"og:title\" content=\"{}\"><meta property=\"og:description\" content=\"{}\"><meta property=\"og:url\" content=\"{}\"><meta name=\"twitter:card\" content=\"summary_large_image\">",
        if share.public && !embed {
            "index, follow"
        } else {
            "noindex, follow"
        },
        escape(&canonical),
        escape(&share.title),
        escape(&description),
        escape(&document_url)
    );
    if let Some(image) = &share.og_url {
        let parsed = reqwest::Url::parse(image).map_err(|_| unavailable(id))?;
        if !["http", "https"].contains(&parsed.scheme())
            || !parsed.username().is_empty()
            || parsed.password().is_some()
        {
            return Err(unavailable(id));
        }
        head.push_str(&format!("<meta property=\"og:image\" content=\"{}\"><meta property=\"og:image:width\" content=\"1200\"><meta property=\"og:image:height\" content=\"630\"><meta property=\"og:image:alt\" content=\"{}\">",escape(image),escape(&image_label)));
    }
    let mut discovery = reqwest::Url::parse(&format!(
        "{}/v1/oembed",
        state.config.public_api_url.trim_end_matches('/')
    ))
    .map_err(|_| unavailable(id))?;
    discovery
        .query_pairs_mut()
        .append_pair("url", &share_url)
        .append_pair("format", "json");
    head.push_str(&format!(
        "<link rel=\"alternate\" type=\"application/json+oembed\" href=\"{}\" title=\"{}\">",
        escape(discovery.as_str()),
        escape(&share.title)
    ));
    let (preview, level_ref) = match &share.payload {
        SharePayload::Run { design } | SharePayload::Daily { design, .. } => {
            (Some(&design.preview_board), Some(design.level_ref.as_str()))
        }
        _ => (None, None),
    };
    let board_svg = if let (Some(board), Some(core)) = (preview, state.content.as_ref()) {
        // A card can outlive its current catalog. Keep the image fallback when resources differ.
        if share.content_version.as_deref() == Some(core.content_version.as_str()) {
            cogore_render::board_svg(board, &core.catalog, t("share.page.whatGiven")?)
                .unwrap_or_default()
        } else {
            String::new()
        }
    } else {
        String::new()
    };
    let body = if profile {
        format!(
            "<section class=\"share-initial\"><h1>{}</h1><p>{}</p><a href=\"{}\">{}</a></section>",
            escape(&share.title),
            escape(&description),
            escape(&action_url),
            escape(t("profile.title")?)
        )
    } else {
        format!(
            "<section class=\"share-initial\"><h1>{}</h1><p>{}</p>{}<p>{}</p><a href=\"{}\">{}</a></section>",
            escape(&share.title),
            escape(&description),
            board_svg,
            escape(t("share.page.gate")?),
            escape(&action_url),
            escape(t("share.page.play")?)
        )
    };
    let safe = json!({"id":share.id,"kind":share.kind,"title":share.title,"locale":locale,"public":share.public,"result":share.result,"ogUrl":share.og_url,"contentVersion":share.content_version,"levelRef":level_ref,"previewBoard":preview,"embed":embed});
    let nonce = cogore_auth::crypto::token().map_err(|error| Failure::auth(error, id))?;
    let html = fill_template(
        &template,
        &share.title,
        &description,
        &head,
        &body,
        &safe,
        &nonce,
        locale,
    )
    .ok_or_else(|| unavailable(id))?;
    let mut response = Html(html).into_response();
    let api = reqwest::Url::parse(&state.config.public_api_url)
        .map_err(|_| unavailable(id))?
        .origin()
        .ascii_serialization();
    let cdn = reqwest::Url::parse(&state.config.public_cdn_url)
        .map_err(|_| unavailable(id))?
        .origin()
        .ascii_serialization();
    let socket = api
        .replacen("https://", "wss://", 1)
        .replacen("http://", "ws://", 1);
    // Visit statistics run on share pages, never in an embed on another site.
    let visits = if embed {
        ""
    } else {
        " https://api.micaforge.com"
    };
    let csp = format!(
        "default-src 'self'; script-src 'self' 'nonce-{nonce}' 'wasm-unsafe-eval'{visits} https://challenges.cloudflare.com; style-src 'self' 'unsafe-inline'; img-src 'self' {cdn} data: blob:; connect-src 'self' {api} {socket} {cdn}{visits}; worker-src 'self' blob:; font-src 'self'; frame-src https://challenges.cloudflare.com; object-src 'none'; base-uri 'none'; form-action 'self'{}",
        // `frame-ancestors *` would refuse desktop apps with their own scheme, such as app://.
        if embed {
            ""
        } else {
            "; frame-ancestors 'self'"
        }
    );
    response.headers_mut().insert(
        header::CONTENT_SECURITY_POLICY,
        HeaderValue::from_str(&csp).map_err(|_| unavailable(id))?,
    );
    response.headers_mut().insert(
        header::CACHE_CONTROL,
        HeaderValue::from_static("private, no-store"),
    );
    response.headers_mut().insert(
        "cross-origin-resource-policy",
        HeaderValue::from_static("cross-origin"),
    );
    Ok(response)
}
#[allow(clippy::too_many_arguments)]
fn fill_template(
    template: &str,
    title: &str,
    description: &str,
    head: &str,
    body: &str,
    data: &Value,
    nonce: &str,
    locale: Locale,
) -> Option<String> {
    for marker in [
        "COGORE_SHARE_TITLE",
        "COGORE_SHARE_DESCRIPTION",
        "<!--COGORE_SHARE_BODY-->",
        "COGORE_SHARE_DATA",
        "</head>",
    ] {
        if !template.contains(marker) {
            return None;
        }
    }
    // Insert only into the original shell. A title can contain a marker word.
    // It must never become a second template instruction.
    let shell = template
        .replace(
            "<html lang=\"en\"",
            &format!("<html lang=\"{}\"", wire(&locale)),
        )
        .replace("<script", &format!("<script nonce=\"{nonce}\""));
    let replacements = [
        ("COGORE_SHARE_TITLE", escape(title)),
        ("COGORE_SHARE_DESCRIPTION", escape(description)),
        ("<!--COGORE_SHARE_BODY-->", body.to_owned()),
        ("COGORE_SHARE_DATA", inline_json(data)),
        ("</head>", format!("{head}</head>")),
    ];
    let mut remaining = shell.as_str();
    let mut output = String::with_capacity(shell.len() + body.len());
    while let Some((at, marker, value)) = replacements
        .iter()
        .filter_map(|(marker, value)| remaining.find(marker).map(|at| (at, *marker, value)))
        .min_by_key(|(at, _, _)| *at)
    {
        output.push_str(&remaining[..at]);
        output.push_str(value);
        remaining = &remaining[at + marker.len()..];
    }
    output.push_str(remaining);
    Some(output)
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn share_words_come_from_the_catalog_and_fill_once() {
        let id = RequestId("test".into());
        let summary = fill(
            word(Locale::En, "share.page.summary", &id).unwrap_or_default(),
            &[
                (
                    "result",
                    word(Locale::En, "share.page.passed", &id).unwrap_or_default(),
                ),
                ("cost", "12.00"),
                ("latency", "{cost}"),
                ("parts", "3"),
            ],
        );
        assert_eq!(summary, "Passed · 12.00 USD/mo · p99 {cost} · 3 parts");
        assert_eq!(fill("{a} {b} {", &[("a", "x")]), "x {b} {");
        for key in [
            "share.page.summary",
            "share.page.passed",
            "share.page.failed",
            "share.page.description",
            "share.page.profileDescription",
            "share.page.profileCardAlt",
            "share.page.cardAlt",
            "share.page.whatGiven",
            "share.page.gate",
            "share.page.play",
            "profile.title",
        ] {
            for locale in [Locale::En, Locale::Fr, Locale::Ja] {
                assert!(
                    word(locale, key, &id).is_ok_and(|text| !text.is_empty()),
                    "{key}"
                );
            }
        }
        assert_eq!(
            word(Locale::Fr, "profile.title", &id).ok(),
            Some("Profil public")
        );
    }
    #[test]
    fn html_and_json_escape_script_closes_and_attributes() {
        let template = "<html lang=\"en\"><head><title>COGORE_SHARE_TITLE</title><meta content=\"COGORE_SHARE_DESCRIPTION\"></head><body><!--COGORE_SHARE_BODY--><script type=\"application/json\">COGORE_SHARE_DATA</script></body></html>";
        let unsafe_text = "COGORE_SHARE_DATA </script><script>alert(1)</script>\"&\u{2028}";
        let output = fill_template(
            template,
            unsafe_text,
            unsafe_text,
            "",
            "",
            &json!({"title":unsafe_text}),
            "fixture",
            Locale::Ja,
        )
        .unwrap();
        assert!(!output.contains("<script>alert"));
        assert!(output.contains("<title>COGORE_SHARE_DATA &lt;/script&gt;"));
        assert!(output.contains("\\u003c/script\\u003e"));
        assert!(output.contains("&lt;/script&gt;"));
        assert!(output.contains("<html lang=\"ja\""));
        assert_eq!(output.matches("<script").count(), 1);
        assert!(output.contains("nonce=\"fixture\""));
    }
}
