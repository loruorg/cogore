use super::*;
use std::sync::atomic::{AtomicUsize, Ordering};
struct Provider {
    calls: Mutex<Vec<Value>>,
    spam: AtomicUsize,
}
async fn decisions(State(state): State<Arc<Provider>>, Json(body): Json<Value>) -> Json<Value> {
    state.calls.lock().await.push(body.clone());
    let answers:serde_json::Map<String,Value>=body["questions"].as_object().unwrap().keys().map(|key|(key.clone(),json!({"type":"noul","noul":if key=="spam"{state.spam.load(Ordering::SeqCst) as f64/10.}else{0.}}))).collect();
    Json(json!({"answers":answers,"usage":{"input_tokens":100,"output_tokens":10,"cost":0.000001}}))
}
async fn setup() -> (Fixture, Arc<Provider>, JoinHandle<()>) {
    let provider = Arc::new(Provider {
        calls: Mutex::new(vec![]),
        spam: AtomicUsize::new(0),
    });
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let url = format!("http://{}/v1/systemone", listener.local_addr().unwrap());
    let app = Router::new()
        .route("/v1/systemone", post(decisions))
        .with_state(provider.clone());
    let task = tokio::spawn(async move { axum::serve(listener, app).await.unwrap() });
    let f = Fixture::with_config(vec![
        ("OPENROUTER_API_KEY".into(), "local-fixture-key".into()),
        ("JEV_BASE_URL".into(), url),
    ])
    .await;
    (f, provider, task)
}
async fn share(f: &Fixture, cookie: Option<&str>, body: &Value) -> Value {
    for _ in 0..15 {
        let response = f
            .request("POST", "/v1/shares", cookie)
            .json(body)
            .send()
            .await
            .unwrap();
        if response.status() == 503 {
            assert_eq!(response.headers()["retry-after"], "2");
            tokio::time::sleep(std::time::Duration::from_millis(200)).await;
            continue;
        }
        return assert_status(response, 201).await;
    }
    panic!("The bounded fallback was not ready");
}
fn canonical(f: &Fixture, value: &Value) -> Value {
    json!(
        cogore_content::canonicalize(
            &serde_json::from_value(value.clone()).unwrap(),
            &f.state.content.as_ref().unwrap().catalog
        )
        .unwrap()
    )
}
fn guest_run() -> Value {
    let run = run_request();
    json!({"kind":"run","source":{"type":"snapshot","levelRef":"signal-01","board":run["board"],"seed":run["seed"],"checkpoints":[]},"turnstile":"fixture-proof","public":true})
}
fn assert_share_head(html: &str, document: &str, canonical: &str, robots: &str) {
    let head = html
        .split_once("<head>")
        .unwrap()
        .1
        .split_once("</head>")
        .unwrap()
        .0;
    for (tag, selector, attribute, value) in [
        ("meta", "name=\"robots\"", "content", robots),
        ("meta", "property=\"og:url\"", "content", document),
        ("link", "rel=\"canonical\"", "href", canonical),
    ] {
        let prefix = format!("<{tag} ");
        let values: Vec<_> = head
            .split(&prefix)
            .skip(1)
            .filter_map(|part| {
                let attrs = part.split_once('>').unwrap().0;
                attrs.contains(selector).then(|| {
                    let key = format!("{attribute}=\"");
                    attrs.split_once(&key).unwrap().1.split_once('"').unwrap().0
                })
            })
            .collect();
        assert_eq!(values, [value], "One exact {selector} is required");
    }
    if robots.starts_with("noindex") {
        assert_eq!(canonical, document, "Noindex pages must be self-canonical");
    }
    assert!(!canonical.ends_with('/'));
}
#[tokio::test]
async fn shares_hide_solutions_and_full_run_routes_until_exact_version_pass() {
    let (f, _provider, server) = setup().await;
    let owner = f.signin("share-owner@example.test").await;
    let viewer = f.signin("share-reader@example.test").await;
    let run = run_request();
    let saved = assert_status(
        f.request("POST", "/v1/runs", Some(&owner))
            .json(&run)
            .send()
            .await
            .unwrap(),
        201,
    )
    .await;
    let body = json!({"kind":"run","source":{"type":"saved","runId":saved["id"]},"public":true});
    let created = share(&f, Some(&owner), &body).await;
    assert_eq!(created["payload"]["designAccess"], "available");
    assert_eq!(created["payload"]["snapshot"], run["board"]);
    let path = format!("/v1/shares/{}", created["id"].as_str().unwrap());
    let public = assert_status(f.request("GET", &path, None).send().await.unwrap(), 200).await;
    assert_eq!(public["payload"]["designAccess"], "pass_required");
    assert!(public["payload"]["snapshot"].is_null());
    assert!(public["payload"]["report"].is_null());
    assert_eq!(
        public["payload"]["previewBoard"],
        json!(
            f.state.content.as_ref().unwrap().levels["signal-01"]
                .spec
                .given
        )
    );
    assert_eq!(public["result"]["p99Ms"], saved["report"]["p99Ms"]);
    for suffix in ["", "/ghost"] {
        let path = format!("/v1/runs/{}{suffix}", saved["id"].as_str().unwrap());
        assert_status(f.request("GET", &path, None).send().await.unwrap(), 403).await;
        assert_status(
            f.request("GET", &path, Some(&viewer)).send().await.unwrap(),
            403,
        )
        .await;
        assert_status(
            f.request("GET", &path, Some(&owner)).send().await.unwrap(),
            200,
        )
        .await;
    }
    let passed = assert_status(
        f.request("POST", "/v1/runs", Some(&viewer))
            .json(&run)
            .send()
            .await
            .unwrap(),
        201,
    )
    .await;
    let mut tx = f.pool.begin().await.unwrap();
    sqlx::query("UPDATE runs SET content_version='old-same-level' WHERE id=$1")
        .bind(Uuid::parse_str(passed["id"].as_str().unwrap()).unwrap())
        .execute(&mut *tx)
        .await
        .unwrap();
    cogore_db::notice_history::finalize(&mut tx, f.clock.now())
        .await
        .unwrap();
    tx.commit().await.unwrap();
    let blocked = assert_status(
        f.request("GET", &path, Some(&viewer)).send().await.unwrap(),
        200,
    )
    .await;
    assert!(blocked["payload"]["snapshot"].is_null());
    let mut tx = f.pool.begin().await.unwrap();
    sqlx::query("UPDATE runs SET content_version=$2 WHERE id=$1")
        .bind(Uuid::parse_str(passed["id"].as_str().unwrap()).unwrap())
        .bind(&f.state.content.as_ref().unwrap().content_version)
        .execute(&mut *tx)
        .await
        .unwrap();
    cogore_db::notice_history::finalize(&mut tx, f.clock.now())
        .await
        .unwrap();
    tx.commit().await.unwrap();
    let open = assert_status(
        f.request("GET", &path, Some(&viewer)).send().await.unwrap(),
        200,
    )
    .await;
    assert_eq!(open["payload"]["snapshot"], run["board"]);
    for suffix in ["", "/ghost"] {
        assert_status(
            f.request(
                "GET",
                &format!("/v1/runs/{}{suffix}", saved["id"].as_str().unwrap()),
                Some(&viewer),
            )
            .send()
            .await
            .unwrap(),
            200,
        )
        .await;
    }
    let stored: Value = sqlx::query_scalar("SELECT snapshot FROM shares WHERE id=$1")
        .bind(created["id"].as_str().unwrap())
        .fetch_one(&f.pool)
        .await
        .unwrap();
    assert_eq!(
        stored["card"]["board"],
        canonical(&f, &public["payload"]["previewBoard"])
    );
    assert!(
        !stored["card"]["board"]["parts"]
            .as_array()
            .unwrap()
            .iter()
            .any(|part| part["id"] == "cache")
    );
    assert_ne!(stored["card"]["board"], stored["board"]);
    assert_status(
        f.request("POST", "/v1/shares", Some(&viewer))
            .json(&body)
            .send()
            .await
            .unwrap(),
        404,
    )
    .await;
    server.abort();
    f.close().await;
}
#[tokio::test]
async fn shares_verify_guest_numbers_filter_titles_and_enforce_oembed_bounds() {
    let (f, provider, server) = setup().await;
    let mut body = guest_run();
    body["turnstile"] = json!("bad");
    assert_status(
        f.request("POST", "/v1/shares", None)
            .json(&body)
            .send()
            .await
            .unwrap(),
        403,
    )
    .await;
    body["turnstile"] = json!("fixture-proof");
    body["clientReport"] = json!({"pass":true,"p99Ms":0.00001,"stars":99});
    body["title"] = json!("A small system");
    let created = share(&f, None, &body).await;
    assert_eq!(created["title"], "A small system");
    assert_eq!(created["titleStatus"], "approved");
    assert_eq!(
        created["result"]["p99Ms"],
        run_request()["clientReport"]["p99Ms"]
    );
    assert!(created["result"]["stars"].as_u64().unwrap() <= 3);
    assert!(created["payload"]["snapshot"].is_null());
    let embed = assert_status(
        f.request("GET", "/v1/oembed", None)
            .query(&[
                ("url", created["url"].as_str().unwrap()),
                ("maxwidth", "500"),
                ("maxheight", "300"),
                ("format", "json"),
            ])
            .send()
            .await
            .unwrap(),
        200,
    )
    .await;
    assert_eq!(embed["type"], "rich");
    assert_eq!(embed["width"], 496);
    assert_eq!(embed["height"], 279);
    for url in [
        "https://evil.test/s/Abc123456789",
        "http://user@localhost:4321/s/Abc123456789",
        "http://localhost:4321/s/Abc123456789?token=private",
    ] {
        assert_status(
            f.request("GET", "/v1/oembed", None)
                .query(&[("url", url)])
                .send()
                .await
                .unwrap(),
            400,
        )
        .await;
    }
    assert_status(
        f.request("GET", "/v1/oembed", None)
            .query(&[
                ("url", created["url"].as_str().unwrap()),
                ("maxwidth", "319"),
            ])
            .send()
            .await
            .unwrap(),
        400,
    )
    .await;
    provider.spam.store(9, Ordering::SeqCst);
    body["title"] = json!("Buy cheap pills now");
    body["public"] = json!(false);
    let blocked = share(&f, None, &body).await;
    assert_eq!(blocked["titleStatus"], "blocked");
    assert_eq!(
        blocked["title"],
        f.state.texts[&cogore_content::Locale::En].levels["signal-01"].title
    );
    assert_status(
        f.request("GET", "/v1/oembed", None)
            .query(&[("url", blocked["url"].as_str().unwrap())])
            .send()
            .await
            .unwrap(),
        404,
    )
    .await;
    let before = provider.calls.lock().await.len();
    body["title"] = json!("email secret@example.test");
    let private = share(&f, None, &body).await;
    assert_eq!(private["titleStatus"], "held");
    assert_eq!(provider.calls.lock().await.len(), before);
    assert!(!private.to_string().contains("secret@example.test"));
    body["title"] = json!("x".repeat(61));
    assert_status(
        f.request("POST", "/v1/shares", None)
            .json(&body)
            .send()
            .await
            .unwrap(),
        400,
    )
    .await;
    for seed in ["0", "18446744073709551615"] {
        body["title"] = Value::Null;
        body["source"]["seed"] = json!(seed);
        let result = share(&f, None, &body).await;
        let stored: String = sqlx::query_scalar("SELECT seed FROM shares WHERE id=$1")
            .bind(result["id"].as_str().unwrap())
            .fetch_one(&f.pool)
            .await
            .unwrap();
        assert_eq!(stored, seed);
    }
    server.abort();
    f.close().await;
}
#[tokio::test]
async fn shares_daily_close_and_board_ownership_cannot_bypass_gates() {
    let (f, _provider, server) = setup().await;
    let owner = f.signin("daily-share@example.test").await;
    let foreign = f.signin("foreign-share@example.test").await;
    let core = f.state.content.as_ref().unwrap();
    let built = &core.levels["signal-01"];
    sqlx::query("INSERT INTO daily_levels(n,date,status,level_spec,texts,gen_meta,source) VALUES(142,$1,'ready',$2,'{}',$3,'manual')").bind(f.clock.now().date()).bind(json!(built.spec)).bind(json!({"par":built.par,"contentVersion":core.content_version})).execute(&f.pool).await.unwrap();
    let mut daily = guest_run();
    daily["kind"] = json!("daily");
    daily["dailyNumber"] = json!(142);
    daily["source"]["levelRef"] = json!("daily:142");
    let created = share(&f, None, &daily).await;
    assert_eq!(created["payload"]["designAccess"], "daily_open");
    assert!(created["payload"]["snapshot"].is_null());
    let path = format!("/v1/shares/{}", created["id"].as_str().unwrap());
    f.clock.advance(86400);
    let open = assert_status(f.request("GET", &path, None).send().await.unwrap(), 200).await;
    assert_eq!(open["payload"]["designAccess"], "available");
    assert_eq!(
        open["payload"]["snapshot"],
        canonical(&f, &run_request()["board"])
    );
    let request = json!({"title":"Sandbox","levelRef":null,"kind":"sandbox","snapshot":{"parts":[],"zones":[],"connections":[]}});
    let board = assert_status(
        f.request("POST", "/v1/boards", Some(&owner))
            .json(&request)
            .send()
            .await
            .unwrap(),
        201,
    )
    .await;
    let saved = json!({"kind":"board","source":{"type":"saved","boardId":board["id"]}});
    assert_status(
        f.request("POST", "/v1/shares", Some(&foreign))
            .json(&saved)
            .send()
            .await
            .unwrap(),
        404,
    )
    .await;
    let shared = share(&f, Some(&owner), &saved).await;
    assert_eq!(
        shared["payload"]["snapshot"],
        canonical(&f, &request["snapshot"])
    );
    let mut guest = json!({"kind":"board","source":{"type":"snapshot","title":"Sandbox","levelRef":"signal-01","snapshot":run_request()["board"]},"turnstile":"fixture-proof"});
    assert_status(
        f.request("POST", "/v1/shares", None)
            .json(&guest)
            .send()
            .await
            .unwrap(),
        400,
    )
    .await;
    guest["source"]["levelRef"] = Value::Null;
    guest["source"]["snapshot"]["parts"][0]["id"] = json!("buy-cheap-pills.example");
    assert_status(
        f.request("POST", "/v1/shares", None)
            .json(&guest)
            .send()
            .await
            .unwrap(),
        400,
    )
    .await;
    server.abort();
    f.close().await;
}
#[tokio::test]
async fn shares_have_a_real_thirty_per_user_limit_and_profile_visibility() {
    let (f, provider, server) = setup().await;
    let owner = f.signin("profile-share@example.test").await;
    let me = assert_status(
        f.request("GET", "/v1/me", Some(&owner))
            .send()
            .await
            .unwrap(),
        200,
    )
    .await;
    let user = me["id"].as_str().unwrap();
    let body = json!({"kind":"profile","userId":user,"public":true});
    assert_status(
        f.request("POST", "/v1/shares", Some(&owner))
            .json(&body)
            .send()
            .await
            .unwrap(),
        404,
    )
    .await;
    sqlx::query("UPDATE users SET public_profile=true WHERE id=$1")
        .bind(Uuid::parse_str(user).unwrap())
        .execute(&f.pool)
        .await
        .unwrap();
    let mut count = 1;
    let mut latest = None;
    loop {
        let response = f
            .request("POST", "/v1/shares", Some(&owner))
            .json(&body)
            .send()
            .await
            .unwrap();
        count += 1;
        if response.status() == 429 {
            assert_eq!(count, 31);
            break;
        }
        if response.status() == 503 {
            tokio::time::sleep(std::time::Duration::from_millis(300)).await;
        } else {
            latest = Some(assert_status(response, 201).await);
        }
    }
    assert!(provider.calls.lock().await.is_empty());
    let latest = latest.expect("Fallback and render must finish within the real limit");
    sqlx::query("UPDATE users SET public_profile=false WHERE id=$1")
        .bind(Uuid::parse_str(user).unwrap())
        .execute(&f.pool)
        .await
        .unwrap();
    assert_status(
        f.request(
            "GET",
            &format!("/v1/shares/{}", latest["id"].as_str().unwrap()),
            None,
        )
        .send()
        .await
        .unwrap(),
        404,
    )
    .await;
    server.abort();
    f.close().await;
}

#[tokio::test]
async fn shares_keep_auth_ready_retry_fallback_and_finish_a_real_timed_out_card() {
    use object_store::{ObjectStoreExt, path::Path};
    let (f, _provider, server) = setup().await;
    let mut body = guest_run();
    // This new daily needs its own trusted given-board fallback.
    let core = f.state.content.as_ref().unwrap();
    let built = &core.levels["signal-01"];
    sqlx::query("INSERT INTO daily_levels(n,date,status,level_spec,texts,gen_meta,source) VALUES(321,$1,'published',$2,'{}',$3,'manual')").bind(f.clock.now().date()).bind(json!(built.spec)).bind(json!({"par":built.par,"contentVersion":core.content_version})).execute(&f.pool).await.unwrap();
    body["kind"] = json!("daily");
    body["dailyNumber"] = json!(321);
    body["source"]["levelRef"] = json!("daily:321");
    let first = f
        .request("POST", "/v1/shares", None)
        .json(&body)
        .send()
        .await
        .unwrap();
    assert_eq!(first.status(), 503);
    assert_eq!(first.headers()["retry-after"], "2");
    assert!(
        first.headers()["access-control-expose-headers"]
            .to_str()
            .unwrap()
            .contains("retry-after")
    );
    assert!(
        first.json::<Value>().await.unwrap()["detail"]
            .as_str()
            .unwrap()
            .contains("safe preview")
    );
    assert_status(f.request("GET", "/readyz", None).send().await.unwrap(), 200).await;
    assert_eq!(
        sqlx::query_scalar::<_, i64>("SELECT count(*) FROM shares")
            .fetch_one(&f.pool)
            .await
            .unwrap(),
        0
    );
    let initial = share(&f, None, &body).await;
    let cards = f.state.share_cards.as_ref().unwrap();
    let held = cards.worker.hold_card_renderers_for_test().await;
    let unique: String = Uuid::now_v7()
        .as_bytes()
        .iter()
        .flat_map(|byte| [char::from(b'a' + byte / 16), char::from(b'a' + byte % 16)])
        .collect();
    body["title"] = json!(format!("System {unique}"));
    let before = std::time::Instant::now();
    let timed = assert_status(
        f.request("POST", "/v1/shares", None)
            .json(&body)
            .send()
            .await
            .unwrap(),
        201,
    )
    .await;
    assert!(before.elapsed() >= std::time::Duration::from_millis(1900));
    assert!(before.elapsed() < std::time::Duration::from_secs(5));
    let row = sqlx::query("SELECT snapshot,og_key FROM shares WHERE id=$1")
        .bind(timed["id"].as_str().unwrap())
        .fetch_one(&f.pool)
        .await
        .unwrap();
    let stored: Value = row.get("snapshot");
    let card: cogore_render::card::CardInput =
        serde_json::from_value(stored["card"].clone()).unwrap();
    let fallback: String = row.get("og_key");
    assert_ne!(fallback, card.key().unwrap());
    let public = cogore_common::storage::public(&f.state.config)
        .unwrap()
        .unwrap();
    assert!(
        public
            .get(&Path::from(fallback.clone()))
            .await
            .unwrap()
            .bytes()
            .await
            .unwrap()
            .starts_with(b"\x89PNG")
    );
    let jobs:i64=sqlx::query_scalar("SELECT count(*) FROM jobs WHERE kind='og.render' AND status='pending' AND payload->>'shareId'=$1").bind(timed["id"].as_str().unwrap()).fetch_one(&f.pool).await.unwrap();
    assert_eq!(jobs, 1);
    drop(held);
    while cards.worker.run_once().await.unwrap() {}
    let finished = assert_status(
        f.request(
            "GET",
            &format!("/v1/shares/{}", timed["id"].as_str().unwrap()),
            None,
        )
        .send()
        .await
        .unwrap(),
        200,
    )
    .await;
    assert!(
        finished["ogUrl"]
            .as_str()
            .unwrap()
            .ends_with(&card.key().unwrap())
    );
    assert_ne!(initial["ogUrl"], finished["ogUrl"]);
    assert!(finished["payload"]["snapshot"].is_null());
    let preview = format!("/v1/shares/{}/preview.svg", timed["id"].as_str().unwrap());
    // A real render job changed the key after POST. The old immutable PNG stays valid,
    // but it must not be paired with the new SVG.
    for wrong in [
        timed["ogUrl"].as_str().unwrap(),
        initial["ogUrl"].as_str().unwrap(),
        "https://example.invalid/not-fetched.png",
    ] {
        assert_status(
            f.request("GET", &preview, None)
                .query(&[("image", wrong)])
                .send()
                .await
                .unwrap(),
            404,
        )
        .await;
    }
    let matching = f
        .request("GET", &preview, None)
        .query(&[("image", finished["ogUrl"].as_str().unwrap())])
        .send()
        .await
        .unwrap();
    assert_eq!(matching.status(), 200);
    assert!(matching.text().await.unwrap().contains("<svg"));
    assert_status(
        f.request("GET", &preview, None)
            .query(&[("image", "x".repeat(2049))])
            .send()
            .await
            .unwrap(),
        400,
    )
    .await;
    server.abort();
    f.close().await;
}

#[tokio::test]
async fn share_html_has_safe_metadata_without_solution_bytes_for_crawlers_and_owners() {
    let root = std::env::temp_dir().join(format!("cogore-share-shell-{}", Uuid::now_v7()));
    let shell = "<!doctype html><html lang=\"en\"><head><title>COGORE_SHARE_TITLE | Cogore</title><meta name=\"description\" content=\"COGORE_SHARE_DESCRIPTION\"></head><body><!--COGORE_SHARE_BODY--><script type=\"application/json\" id=\"cogore-share\">COGORE_SHARE_DATA</script><script src=\"/_astro/app.js\"></script></body></html>";
    for name in ["s", "embed"] {
        tokio::fs::create_dir_all(&root).await.unwrap();
        tokio::fs::write(root.join(format!("{name}.html")), shell)
            .await
            .unwrap();
    }
    let f = Fixture::with_config(vec![(
        "WEB_DIST_PATH".into(),
        root.to_string_lossy().into_owned(),
    )])
    .await;
    let owner = f.signin("share-html-owner@example.test").await;
    let made = share(&f, Some(&owner), &guest_run()).await;
    let sid = made["id"].as_str().unwrap();
    let dangerous = "COGORE_SHARE_DATA </script><script>bad()</script>\"&";
    sqlx::query("UPDATE shares SET title=$1 WHERE id=$2")
        .bind(dangerous)
        .bind(sid)
        .execute(&f.pool)
        .await
        .unwrap();
    for cookie in [None, Some(owner.as_str())] {
        let response = f
            .request("GET", &format!("/s/{sid}"), cookie)
            .send()
            .await
            .unwrap();
        assert_eq!(response.status(), 200);
        assert_eq!(response.headers()["cache-control"], "private, no-store");
        let csp = response.headers()["content-security-policy"]
            .to_str()
            .unwrap()
            .to_owned();
        assert!(csp.contains("object-src 'none'"));
        assert!(csp.contains("frame-ancestors 'self'"));
        let html = response.text().await.unwrap();
        assert!(!html.contains("<script>bad()"));
        assert!(html.contains("COGORE_SHARE_DATA &lt;/script&gt;"));
        assert!(html.contains("\\u003c/script\\u003e"));
        let document = format!("http://localhost:4321/s/{sid}");
        assert_share_head(&html, &document, &document, "index, follow");
        assert!(html.contains("href=\"http://localhost:4321/play/signal-01\">Play this level</a>"));
        assert!(!html.contains("http://localhost:4321/l/"));
        assert!(html.contains("property=\"og:image\""));
        assert!(html.contains("application/json+oembed"));
        assert!(html.contains("<svg"));
        assert!(!html.contains("\"snapshot\":"));
        assert!(!html.contains("\"report\":"));
        assert!(!html.contains("cache.redis"));
        let nonce = html
            .split("nonce=\"")
            .nth(1)
            .unwrap()
            .split('"')
            .next()
            .unwrap();
        assert!(csp.contains(&format!("'nonce-{nonce}'")));
    }
    let embed = f
        .request("GET", &format!("/embed/{sid}"), None)
        .send()
        .await
        .unwrap();
    assert_eq!(embed.status(), 200);
    assert!(
        embed.headers()["content-security-policy"]
            .to_str()
            .unwrap()
            .contains("frame-ancestors *")
    );
    let document = format!("http://localhost:4321/embed/{sid}");
    assert_share_head(
        &embed.text().await.unwrap(),
        &document,
        &document,
        "noindex, follow",
    );
    let en = f
        .request("GET", &format!("/en/s/{sid}"), None)
        .send()
        .await
        .unwrap();
    assert_eq!(en.status(), 200);
    let en_html = en.text().await.unwrap();
    assert!(en_html.contains("<html lang=\"en\""));
    let document = format!("http://localhost:4321/en/s/{sid}");
    assert_share_head(&en_html, &document, &document, "index, follow");
    for route in [
        format!("/s/{sid}"),
        format!("/embed/{sid}"),
        format!("/en/s/{sid}"),
        format!("/en/embed/{sid}"),
    ] {
        let head = f.request("HEAD", &route, None).send().await.unwrap();
        assert_eq!(head.status(), 200);
        assert_eq!(head.headers()["cache-control"], "private, no-store");
        assert!(
            head.headers()["content-security-policy"]
                .to_str()
                .unwrap()
                .contains("object-src 'none'")
        );
        assert!(head.bytes().await.unwrap().is_empty());
        let html = f
            .request("GET", &route, None)
            .send()
            .await
            .unwrap()
            .text()
            .await
            .unwrap();
        let document = format!("http://localhost:4321{route}");
        assert_share_head(
            &html,
            &document,
            &document,
            if route.contains("/embed/") {
                "noindex, follow"
            } else {
                "index, follow"
            },
        );
    }
    // Pin the absent locale in this test. A full content pack can contain Japanese.
    let mut missing_locale_state = f.state.clone();
    Arc::make_mut(&mut missing_locale_state.texts).remove(&cogore_content::Locale::Ja);
    let missing_listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let missing_base = format!("http://{}", missing_listener.local_addr().unwrap());
    let missing_server = tokio::spawn(async move {
        axum::serve(
            missing_listener,
            cogore_api::app_with_state(missing_locale_state)
                .unwrap()
                .into_make_service_with_connect_info::<SocketAddr>(),
        )
        .await
        .unwrap();
    });
    for method in [reqwest::Method::GET, reqwest::Method::HEAD] {
        let response = f
            .client
            .request(method, format!("{missing_base}/ja/s/{sid}"))
            .send()
            .await
            .unwrap();
        assert_eq!(response.status(), 404);
    }
    missing_server.abort();
    let _ = missing_server.await;
    sqlx::query("UPDATE shares SET public=false WHERE id=$1")
        .bind(sid)
        .execute(&f.pool)
        .await
        .unwrap();
    let unlisted = f
        .request("GET", &format!("/s/{sid}"), None)
        .send()
        .await
        .unwrap();
    assert_eq!(unlisted.status(), 200);
    let document = format!("http://localhost:4321/s/{sid}");
    assert_share_head(
        &unlisted.text().await.unwrap(),
        &document,
        &document,
        "noindex, follow",
    );
    let route = format!("/en/s/{sid}");
    let html = f
        .request("GET", &route, None)
        .send()
        .await
        .unwrap()
        .text()
        .await
        .unwrap();
    let document = format!("http://localhost:4321{route}");
    assert_share_head(&html, &document, &document, "noindex, follow");
    for route in [format!("/s/{sid}"), format!("/en/s/{sid}")] {
        let head = f.request("HEAD", &route, None).send().await.unwrap();
        assert_eq!(head.status(), 200);
        assert_eq!(head.headers()["cache-control"], "private, no-store");
        assert!(head.bytes().await.unwrap().is_empty());
    }
    for path in [format!("/embed/{sid}"), format!("/en/embed/{sid}")] {
        for cookie in [None, Some(owner.as_str())] {
            assert_status(f.request("GET", &path, cookie).send().await.unwrap(), 404).await;
            let head = f.request("HEAD", &path, cookie).send().await.unwrap();
            assert_eq!(head.status(), 404);
            assert!(head.bytes().await.unwrap().is_empty());
        }
    }
    assert_status(
        f.request("GET", "/v1/oembed", None)
            .query(&[("url", format!("http://localhost:4321/s/{sid}"))])
            .send()
            .await
            .unwrap(),
        404,
    )
    .await;
    // This in-memory locale entry tests URL policy only; it publishes no locale pack.
    let mut locale_state = f.state.clone();
    let mut locale_text = locale_state.texts[&cogore_content::Locale::En].clone();
    locale_text.locale = cogore_content::Locale::Fr;
    Arc::make_mut(&mut locale_state.texts).insert(cogore_content::Locale::Fr, locale_text);
    let locale_listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let locale_base = format!("http://{}", locale_listener.local_addr().unwrap());
    let locale_server = tokio::spawn(async move {
        axum::serve(
            locale_listener,
            cogore_api::app_with_state(locale_state)
                .unwrap()
                .into_make_service_with_connect_info::<SocketAddr>(),
        )
        .await
        .unwrap();
    });
    for public in [false, true] {
        sqlx::query("UPDATE shares SET public=$1 WHERE id=$2")
            .bind(public)
            .bind(sid)
            .execute(&f.pool)
            .await
            .unwrap();
        for kind in ["s", "embed"] {
            let route = format!("/fr/{kind}/{sid}");
            let expected_status = if kind == "embed" && !public { 404 } else { 200 };
            let head = f
                .client
                .head(format!("{locale_base}{route}"))
                .send()
                .await
                .unwrap();
            assert_eq!(head.status(), expected_status);
            assert!(head.bytes().await.unwrap().is_empty());
            let response = f
                .client
                .get(format!("{locale_base}{route}"))
                .send()
                .await
                .unwrap();
            assert_eq!(response.status(), expected_status);
            if expected_status == 200 {
                let html = response.text().await.unwrap();
                let document = format!("http://localhost:4321{route}");
                assert_share_head(
                    &html,
                    &document,
                    &document,
                    if public && kind == "s" {
                        "index, follow"
                    } else {
                        "noindex, follow"
                    },
                );
                // The page uses the UI words of its locale catalog.
                let play = cogore_common::messages::text("fr", "share.page.play").unwrap();
                assert!(html.contains(&format!(
                    "href=\"http://localhost:4321/fr/play/signal-01\">{play}</a>"
                )));
                assert!(!html.contains("\"snapshot\":"));
            }
        }
    }
    locale_server.abort();
    let _ = locale_server.await;
    let built = &f.state.content.as_ref().unwrap().levels["signal-01"];
    sqlx::query("INSERT INTO daily_levels(n,date,status,level_spec,texts,gen_meta,source) VALUES(999,$1,'published',$2,'{}','{}','manual')").bind(f.clock.now().date()).bind(json!(built.spec)).execute(&f.pool).await.unwrap();
    let redirect = f.request("GET", "/d/999", None).send().await.unwrap();
    assert_eq!(redirect.status(), 308);
    assert_eq!(
        redirect.headers()["location"],
        "http://localhost:4321/daily/999"
    );
    assert_status(f.request("GET", "/d/998", None).send().await.unwrap(), 404).await;
    // Existing public Daily/profile/board canonical targets stay unchanged.
    sqlx::query("UPDATE shares SET kind='daily',daily_number=999,daily_closes_at=$1 WHERE id=$2")
        .bind(f.clock.now() + time::Duration::days(1))
        .bind(sid)
        .execute(&f.pool)
        .await
        .unwrap();
    let document = format!("http://localhost:4321/s/{sid}");
    let html = f
        .request("GET", &format!("/s/{sid}"), None)
        .send()
        .await
        .unwrap()
        .text()
        .await
        .unwrap();
    assert_share_head(
        &html,
        &document,
        "http://localhost:4321/daily/999",
        "index, follow",
    );
    assert!(html.contains("href=\"http://localhost:4321/daily/999\">Play this level</a>"));
    sqlx::query("UPDATE shares SET kind='board' WHERE id=$1")
        .bind(sid)
        .execute(&f.pool)
        .await
        .unwrap();
    let html = f
        .request("GET", &format!("/s/{sid}"), None)
        .send()
        .await
        .unwrap()
        .text()
        .await
        .unwrap();
    assert_share_head(&html, &document, &document, "index, follow");
    assert!(html.contains("href=\"http://localhost:4321/sandbox\">Play this level</a>"));
    let handle: String = sqlx::query_scalar("UPDATE users SET public_profile=true WHERE id=(SELECT owner_id FROM shares WHERE id=$1) RETURNING handle::text")
        .bind(sid).fetch_one(&f.pool).await.unwrap();
    sqlx::query("UPDATE shares SET kind='profile' WHERE id=$1")
        .bind(sid)
        .execute(&f.pool)
        .await
        .unwrap();
    let html = f
        .request("GET", &format!("/s/{sid}"), None)
        .send()
        .await
        .unwrap()
        .text()
        .await
        .unwrap();
    let profile = format!("http://localhost:4321/u/{handle}");
    assert_share_head(&html, &document, &profile, "index, follow");
    assert!(html.contains(&format!("href=\"{profile}\">Public profile</a>")));
    f.close().await;
    tokio::fs::remove_dir_all(root).await.unwrap();
}

#[tokio::test]
async fn preview_svg_uses_fixed_safe_paths_and_retains_profile_privacy() {
    let (f, _provider, task) = setup().await;
    let made = share(&f, None, &guest_run()).await;
    let sid = made["id"].as_str().unwrap();
    let path = format!("/v1/shares/{sid}/preview.svg");
    let response = f.request("GET", &path, None).send().await.unwrap();
    assert_eq!(response.status(), 200);
    assert_eq!(
        response.headers()["content-type"],
        "image/svg+xml; charset=utf-8"
    );
    assert_eq!(
        response.headers()["content-security-policy"],
        "default-src 'none'; sandbox"
    );
    let svg = response.text().await.unwrap();
    assert!(svg.contains("viewBox=\"0 0 1200 630\""));
    for bad in [
        "<text",
        "font-family",
        "<script",
        "<image",
        "foreignObject",
        "href=",
        "onload=",
        "cache.redis",
    ] {
        assert!(!svg.contains(bad), "{bad}");
    }
    assert!(svg.contains("<path"));
    let cookie = f.signin("preview-profile@example.test").await;
    let me = assert_status(
        f.request("GET", "/v1/me", Some(&cookie))
            .send()
            .await
            .unwrap(),
        200,
    )
    .await;
    sqlx::query("UPDATE users SET public_profile=true WHERE id=$1")
        .bind(Uuid::parse_str(me["id"].as_str().unwrap()).unwrap())
        .execute(&f.pool)
        .await
        .unwrap();
    let profile = share(
        &f,
        Some(&cookie),
        &json!({"kind":"profile","userId":me["id"],"public":true}),
    )
    .await;
    sqlx::query("UPDATE users SET public_profile=false WHERE id=$1")
        .bind(Uuid::parse_str(me["id"].as_str().unwrap()).unwrap())
        .execute(&f.pool)
        .await
        .unwrap();
    assert_status(
        f.request(
            "GET",
            &format!("/v1/shares/{}/preview.svg", profile["id"].as_str().unwrap()),
            None,
        )
        .send()
        .await
        .unwrap(),
        404,
    )
    .await;
    task.abort();
    f.close().await;
}

#[tokio::test]
async fn reverified_campaign_reports_control_current_ranks_and_solution_access_without_changing_history()
 {
    let (f, _provider, provider_task) = setup().await;
    let owner = f.signin("eval-owner@example.test").await;
    let passing = f.signin("eval-pass@example.test").await;
    let failing = f.signin("eval-fail@example.test").await;
    let mut saved = Vec::new();
    for cookie in [&owner, &passing, &failing] {
        saved.push(
            assert_status(
                f.request("POST", "/v1/runs", Some(cookie))
                    .json(&run_request())
                    .send()
                    .await
                    .unwrap(),
                201,
            )
            .await,
        );
    }
    let share = share(
        &f,
        Some(&owner),
        &json!({"kind":"run","source":{"type":"saved","runId":saved[0]["id"]},"public":true}),
    )
    .await;
    let share_id = share["id"].as_str().unwrap();
    let share_path = format!("/v1/shares/{share_id}");
    let pack = f.state.content.as_ref().unwrap();
    let passing_id = Uuid::parse_str(saved[1]["id"].as_str().unwrap()).unwrap();
    let failing_id = Uuid::parse_str(saved[2]["id"].as_str().unwrap()).unwrap();
    let mut tx = f.pool.begin().await.unwrap();
    sqlx::query("UPDATE runs SET sim_version='0.9.0' WHERE id=ANY($1)")
        .bind(vec![passing_id, failing_id])
        .execute(&mut *tx)
        .await
        .unwrap();
    // Historical passing evidence under an older engine. The current native
    // engine must judge its submitted given board again, not copy that pass.
    sqlx::query("UPDATE runs SET board=$2 WHERE id=$1")
        .bind(failing_id)
        .bind(json!(pack.levels["signal-01"].spec.given))
        .execute(&mut *tx)
        .await
        .unwrap();
    cogore_db::notice_history::finalize(&mut tx, f.clock.now())
        .await
        .unwrap();
    tx.commit().await.unwrap();
    let history: Vec<Value> = sqlx::query_scalar("SELECT to_jsonb(r) FROM runs r ORDER BY id")
        .fetch_all(&f.pool)
        .await
        .unwrap();
    let progress: Vec<Value> =
        sqlx::query_scalar("SELECT to_jsonb(p) FROM progress p ORDER BY user_id,level_ref")
            .fetch_all(&f.pool)
            .await
            .unwrap();
    let xp: Vec<(Uuid, i64)> = sqlx::query_as("SELECT id,xp FROM users ORDER BY id")
        .fetch_all(&f.pool)
        .await
        .unwrap();
    let original_share: Value = sqlx::query_scalar("SELECT to_jsonb(s) FROM shares s WHERE id=$1")
        .bind(share_id)
        .fetch_one(&f.pool)
        .await
        .unwrap();
    for cookie in [&passing, &failing] {
        assert_status(
            f.request("GET", "/v1/levels/signal-01/top", Some(cookie))
                .send()
                .await
                .unwrap(),
            403,
        )
        .await;
        let response = assert_status(
            f.request("GET", &share_path, Some(cookie))
                .send()
                .await
                .unwrap(),
            200,
        )
        .await;
        assert!(response["payload"]["snapshot"].is_null());
    }
    let worker =
        cogore_worker::Worker::new(f.pool.clone(), f.clock.clone(), &f.state.config).unwrap();
    worker.set_leaderboard_source_version().await.unwrap();
    let job_id = Uuid::now_v7();
    sqlx::query("INSERT INTO jobs(id,kind,payload,run_at) VALUES($1,'runs.reverify',$2,$3)").bind(job_id).bind(json!({"type":"runs","sourceVersion":pack.content_version,"simVersion":pack.sim_version,"level":"signal-01","runs":[passing_id,failing_id]})).bind(f.clock.now()-time::Duration::days(1)).execute(&f.pool).await.unwrap();
    let job = worker.claim().await.unwrap().unwrap();
    assert_eq!(job.id, job_id);
    worker.dispatch(&job).await.unwrap();
    worker.finish(&job, Ok(())).await.unwrap();
    assert_eq!(
        sqlx::query_scalar::<_, String>("SELECT status FROM run_evaluations WHERE run_id=$1")
            .bind(passing_id)
            .fetch_one(&f.pool)
            .await
            .unwrap(),
        "pass"
    );
    assert_eq!(
        sqlx::query_scalar::<_, String>("SELECT status FROM run_evaluations WHERE run_id=$1")
            .bind(failing_id)
            .fetch_one(&f.pool)
            .await
            .unwrap(),
        "fail"
    );
    assert_status(
        f.request("GET", "/v1/levels/signal-01/top", Some(&failing))
            .send()
            .await
            .unwrap(),
        403,
    )
    .await;
    let top = assert_status(
        f.request("GET", "/v1/levels/signal-01/top", Some(&passing))
            .send()
            .await
            .unwrap(),
        200,
    )
    .await;
    assert_eq!(top["items"].as_array().unwrap().len(), 2);
    let rank = assert_status(
        f.request("GET", "/v1/leaderboards/level:signal-01:cost", None)
            .send()
            .await
            .unwrap(),
        200,
    )
    .await;
    assert_eq!(rank["items"].as_array().unwrap().len(), 2);
    for cookie in [&passing, &failing] {
        let allowed = cookie == &passing;
        let card = assert_status(
            f.request("GET", &share_path, Some(cookie))
                .send()
                .await
                .unwrap(),
            200,
        )
        .await;
        assert_eq!(!card["payload"]["snapshot"].is_null(), allowed);
        for suffix in ["", "/ghost"] {
            assert_status(
                f.request(
                    "GET",
                    &format!("/v1/runs/{}{suffix}", saved[0]["id"].as_str().unwrap()),
                    Some(cookie),
                )
                .send()
                .await
                .unwrap(),
                if allowed { 200 } else { 403 },
            )
            .await;
        }
    }
    // An evaluation from any other target is not a current pass.
    // Evaluation identities are immutable. Replace this fixture in one accepted write.
    let mut tx = f.pool.begin().await.unwrap();
    sqlx::query("WITH removed AS (DELETE FROM run_evaluations WHERE run_id=$1 RETURNING *) INSERT INTO run_evaluations(run_id,sim_version,content_version,status,report,input_hash,invalid_reason,evaluated_at) SELECT run_id,sim_version,'stale-target',status,report,input_hash,invalid_reason,evaluated_at FROM removed")
        .bind(passing_id)
        .execute(&mut *tx)
        .await
        .unwrap();
    cogore_db::notice_history::finalize(&mut tx, f.clock.now())
        .await
        .unwrap();
    tx.commit().await.unwrap();
    assert_status(
        f.request("GET", "/v1/levels/signal-01/top", Some(&passing))
            .send()
            .await
            .unwrap(),
        403,
    )
    .await;
    let hidden = assert_status(
        f.request("GET", &share_path, Some(&passing))
            .send()
            .await
            .unwrap(),
        200,
    )
    .await;
    assert!(hidden["payload"]["snapshot"].is_null());
    assert_eq!(
        sqlx::query_scalar::<_, Value>("SELECT to_jsonb(r) FROM runs r ORDER BY id")
            .fetch_all(&f.pool)
            .await
            .unwrap(),
        history
    );
    assert_eq!(
        sqlx::query_scalar::<_, Value>(
            "SELECT to_jsonb(p) FROM progress p ORDER BY user_id,level_ref"
        )
        .fetch_all(&f.pool)
        .await
        .unwrap(),
        progress
    );
    assert_eq!(
        sqlx::query_as::<_, (Uuid, i64)>("SELECT id,xp FROM users ORDER BY id")
            .fetch_all(&f.pool)
            .await
            .unwrap(),
        xp
    );
    assert_eq!(
        sqlx::query_scalar::<_, Value>("SELECT to_jsonb(s) FROM shares s WHERE id=$1")
            .bind(share_id)
            .fetch_one(&f.pool)
            .await
            .unwrap(),
        original_share
    );
    let old = assert_status(
        f.request(
            "GET",
            &format!("/v1/runs/{}", saved[2]["id"].as_str().unwrap()),
            Some(&failing),
        )
        .send()
        .await
        .unwrap(),
        200,
    )
    .await;
    assert_eq!(old["report"], saved[2]["report"]);
    provider_task.abort();
    f.close().await;
}
