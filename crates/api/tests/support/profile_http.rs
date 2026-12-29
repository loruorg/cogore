use super::*;

async fn setup() -> (Fixture, std::path::PathBuf, String, Value) {
    let root = std::env::temp_dir().join(format!("cogore-profile-shell-{}", Uuid::now_v7()));
    std::fs::create_dir_all(&root).unwrap();
    std::fs::write(root.join("u.html"),r#"<!doctype html><html lang="en"><head><title>COGORE_PROFILE_TITLE | Cogore</title><meta name="description" content="COGORE_PROFILE_DESCRIPTION"></head><body><main id="main"><div id="profile-initial"><!--COGORE_PROFILE_BODY--></div></main><script type="application/json" id="cogore-profile">COGORE_PROFILE_DATA</script><script src="/_astro/profile.js"></script></body></html>"#).unwrap();
    let f = Fixture::with_config(vec![(
        "WEB_DIST_PATH".into(),
        root.to_string_lossy().into_owned(),
    )])
    .await;
    let cookie = f.signin("public-profile-owner@example.test").await;
    let user = assert_status(
        f.request("GET", "/v1/me", Some(&cookie))
            .send()
            .await
            .unwrap(),
        200,
    )
    .await;
    (f, root, cookie, user)
}
fn user_id(user: &Value) -> Uuid {
    Uuid::parse_str(user["id"].as_str().unwrap()).unwrap()
}
fn local_image(image: &str) -> String {
    let url = reqwest::Url::parse(image).unwrap();
    format!("{}?{}", url.path(), url.query().unwrap())
}

#[tokio::test]
async fn public_profile_html_png_and_head_have_one_live_privacy_boundary() {
    let (f, root, cookie, user) = setup().await;
    let path = format!("/u/{}", user["handle"].as_str().unwrap());
    for route in [
        &path,
        &format!("{path}/preview.png"),
        &format!("/v1/profiles/{}", user["handle"].as_str().unwrap()),
    ] {
        for method in ["GET", "HEAD"] {
            let response = f.request(method, route, None).send().await.unwrap();
            assert_eq!(response.status(), 404);
            assert_eq!(response.headers()["cache-control"], "no-store");
            assert!(!response.text().await.unwrap().contains("ProfilePage"));
        }
    }
    assert_status(
        f.request("POST", "/v1/runs", Some(&cookie))
            .json(&run_request())
            .send()
            .await
            .unwrap(),
        201,
    )
    .await;
    sqlx::query("UPDATE users SET public_profile=true,country='AM',display_name=$2 WHERE id=$1")
        .bind(user_id(&user))
        .bind("COGORE_PROFILE_DATA </script><script>bad()</script> & \"name\"")
        .execute(&f.pool)
        .await
        .unwrap();
    let mut mark_tx = f.pool.begin().await.unwrap();
    sqlx::query("SELECT id FROM users WHERE id=$1 FOR UPDATE")
        .bind(user_id(&user))
        .execute(&mut *mark_tx)
        .await
        .unwrap();
    for kind in [
        cogore_db::marks::Kind::World,
        cogore_db::marks::Kind::Streak,
        cogore_db::marks::Kind::Duel,
        cogore_db::marks::Kind::Daily,
    ] {
        cogore_db::marks::award(
            &mut mark_tx,
            user_id(&user),
            kind,
            f.clock.now(),
            json!({"rule":1,"source":"private-profile-history-canary"}),
        )
        .await
        .unwrap();
    }
    mark_tx.commit().await.unwrap();
    let response = f.request("GET", &path, None).send().await.unwrap();
    assert_eq!(response.status(), 200);
    assert_eq!(response.headers()["cache-control"], "no-store");
    assert_eq!(response.headers()["x-content-type-options"], "nosniff");
    let csp = response.headers()["content-security-policy"]
        .to_str()
        .unwrap()
        .to_owned();
    assert!(csp.contains("base-uri 'none'"));
    assert!(csp.contains("frame-ancestors 'self'"));
    let html = response.text().await.unwrap();
    assert!(html.contains("COGORE_PROFILE_DATA &lt;/script&gt;"));
    assert!(html.contains("\\u003c/script\\u003e"));
    assert!(!html.contains("<script>bad"));
    assert!(html.contains("ProfilePage"));
    assert!(html.contains("Member since"));
    assert_eq!(html.matches("class=\"profile-mark-symbol\"").count(), 4);
    for label in [
        "Three stars across a world",
        "30-day Daily streak",
        "100 rated duel wins",
        "Daily top 1%",
    ] {
        assert!(html.contains(label));
    }
    assert!(!html.contains("private-profile-history-canary"));

    assert!(html.contains("AM"));
    for heading in ["Concept board", "Stats", "Recent runs", "Marks"] {
        assert!(html.contains(heading));
    }
    assert!(html.contains("data-mastery=\"mastered\""));
    assert!(!html.contains("public-profile-owner@example.test"));
    // No board leaves the account. Concept titles can contain the word "snapshot",
    // so look for board fields instead.
    for private in ["catalogVersion", "priceTable", "\"board\"", "\"parts\":["] {
        assert!(!html.contains(private), "the public page holds {private}");
    }
    let profile = assert_status(
        f.request(
            "GET",
            &format!("/v1/profiles/{}", user["handle"].as_str().unwrap()),
            None,
        )
        .send()
        .await
        .unwrap(),
        200,
    )
    .await;
    assert_eq!(
        html.matches("class=\"profile-footprint\"").count(),
        profile["progression"]["concepts"].as_array().unwrap().len()
    );
    let image = html
        .split("property=\"og:image\" content=\"")
        .nth(1)
        .unwrap()
        .split('"')
        .next()
        .unwrap()
        .replace("&amp;", "&");
    let image_path = local_image(&image);
    let png = f.request("GET", &image_path, None).send().await.unwrap();
    assert_eq!(png.status(), 200);
    assert_eq!(png.headers()["content-type"], "image/png");
    assert_eq!(png.headers()["cache-control"], "no-store");
    let bytes = png.bytes().await.unwrap();
    assert_eq!(&bytes[16..24], &[0, 0, 4, 176, 0, 0, 2, 118]);
    for route in [&path, &image_path] {
        let response = f.request("HEAD", route, None).send().await.unwrap();
        assert_eq!(response.status(), 200);
        assert_eq!(response.headers()["cache-control"], "no-store");
        assert!(response.bytes().await.unwrap().is_empty());
    }
    for condition in [
        "public_profile=false",
        "public_profile=true,banned_until='2100-01-01'",
        "banned_until=NULL,deleted_at=now()",
    ] {
        sqlx::query(sqlx::AssertSqlSafe(format!(
            "UPDATE users SET {condition} WHERE id=$1"
        )))
        .bind(user_id(&user))
        .execute(&f.pool)
        .await
        .unwrap();
        for route in [&path, &image_path] {
            for method in ["GET", "HEAD"] {
                let response = f.request(method, route, None).send().await.unwrap();
                assert_eq!(response.status(), 404);
                assert_eq!(response.headers()["cache-control"], "no-store");
            }
        }
    }
    f.close().await;
    std::fs::remove_dir_all(root).unwrap();
}

#[tokio::test]
async fn public_profile_image_rejects_stale_versions_and_locale_aliases() {
    let (f, root, cookie, user) = setup().await;
    sqlx::query("UPDATE users SET public_profile=true WHERE id=$1")
        .bind(user_id(&user))
        .execute(&f.pool)
        .await
        .unwrap();
    let share = assert_status(
        f.request("POST", "/v1/shares", Some(&cookie))
            .json(&json!({"kind":"profile","userId":user["id"],"public":true,"theme":"white-mask"}))
            .send()
            .await
            .unwrap(),
        201,
    )
    .await;
    let image = share["ogUrl"].as_str().unwrap();
    assert!(image.contains("/u/"));
    assert!(!image.contains("cogore-public"));
    assert!(image.contains("theme=white-mask"));
    let image_path = local_image(image);
    // Build the URL through the URL query API to preserve its exact data value.
    let mut svg_url = reqwest::Url::parse(&format!(
        "{}/v1/shares/{}/preview.svg",
        f.base,
        share["id"].as_str().unwrap()
    ))
    .unwrap();
    svg_url.query_pairs_mut().append_pair("image", image);
    let svg = f.client.get(svg_url.clone()).send().await.unwrap();
    assert_eq!(svg.status(), 200);
    let svg = svg.text().await.unwrap();
    assert!(!svg.contains("<text"));
    assert!(!svg.contains("href="));
    assert!(svg.contains("width=\"1200\""));
    let jobs: i64 = sqlx::query_scalar(
        "SELECT count(*) FROM jobs WHERE kind='og.render' AND payload->>'shareId'=$1",
    )
    .bind(share["id"].as_str().unwrap())
    .fetch_one(&f.pool)
    .await
    .unwrap();
    assert_eq!(jobs, 0);
    assert_status(
        f.request("POST", "/v1/runs", Some(&cookie))
            .json(&run_request())
            .send()
            .await
            .unwrap(),
        201,
    )
    .await;
    assert_eq!(
        f.request("GET", &image_path, None)
            .send()
            .await
            .unwrap()
            .status(),
        404
    );
    assert_eq!(f.client.get(svg_url).send().await.unwrap().status(), 404);
    let path = format!("/u/{}", user["handle"].as_str().unwrap());
    for route in [
        format!("/fr{path}"),
        format!("/en{path}"),
        format!("{path}/preview.png?v={}", "0".repeat(64)),
        format!("{path}/preview.png?theme=evil"),
        format!("{path}/preview.png?v=x"),
        format!("{path}/preview.png?url=http://localhost"),
    ] {
        assert!(
            !f.request("GET", &route, None)
                .send()
                .await
                .unwrap()
                .status()
                .is_success()
        );
    }
    sqlx::query("UPDATE users SET banned_until='2100-01-01' WHERE id=$1")
        .bind(user_id(&user))
        .execute(&f.pool)
        .await
        .unwrap();
    assert_eq!(
        f.request(
            "GET",
            &format!("/v1/shares/{}", share["id"].as_str().unwrap()),
            None
        )
        .send()
        .await
        .unwrap()
        .status(),
        404
    );
    assert_eq!(
        f.request(
            "GET",
            &format!("/v1/shares/{}/preview.svg", share["id"].as_str().unwrap()),
            None
        )
        .send()
        .await
        .unwrap()
        .status(),
        404
    );
    f.close().await;
    std::fs::remove_dir_all(root).unwrap();
}

#[tokio::test]
async fn public_profile_rechecks_privacy_after_a_waiting_account_update() {
    let (f, root, _cookie, user) = setup().await;
    sqlx::query("UPDATE users SET public_profile=true WHERE id=$1")
        .bind(user_id(&user))
        .execute(&f.pool)
        .await
        .unwrap();
    let mut tx = f.pool.begin().await.unwrap();
    sqlx::query("UPDATE users SET public_profile=false WHERE id=$1")
        .bind(user_id(&user))
        .execute(&mut *tx)
        .await
        .unwrap();
    let client = f.client.clone();
    let url = format!("{}/u/{}", f.base, user["handle"].as_str().unwrap());
    let waiting = tokio::spawn(async move { client.get(url).send().await.unwrap() });
    tokio::time::sleep(std::time::Duration::from_millis(100)).await;
    assert!(!waiting.is_finished());
    tx.commit().await.unwrap();
    let response = waiting.await.unwrap();
    assert_eq!(response.status(), 404);
    assert!(!response.text().await.unwrap().contains("ProfilePage"));
    f.close().await;
    std::fs::remove_dir_all(root).unwrap();
}

#[tokio::test]
async fn profile_share_and_image_do_not_follow_reused_handles() {
    let (f, root, cookie, user) = setup().await;
    let replacement_cookie = f.signin("replacement-profile@example.test").await;
    let replacement = assert_status(
        f.request("GET", "/v1/me", Some(&replacement_cookie))
            .send()
            .await
            .unwrap(),
        200,
    )
    .await;
    sqlx::query("UPDATE users SET public_profile=true WHERE id=ANY($1)")
        .bind(vec![user_id(&user), user_id(&replacement)])
        .execute(&f.pool)
        .await
        .unwrap();
    let share = assert_status(
        f.request("POST", "/v1/shares", Some(&cookie))
            .json(&json!({"kind":"profile","userId":user["id"],"public":true}))
            .send()
            .await
            .unwrap(),
        201,
    )
    .await;
    let image_path = local_image(share["ogUrl"].as_str().unwrap());
    let share_path = format!("/v1/shares/{}", share["id"].as_str().unwrap());
    let svg_path = format!("{share_path}/preview.svg");
    let mut tx = f.pool.begin().await.unwrap();
    sqlx::query("SELECT id FROM users WHERE id=$1 FOR UPDATE")
        .bind(user_id(&user))
        .fetch_one(&mut *tx)
        .await
        .unwrap();
    let client = f.client.clone();
    let url = format!("{}{share_path}", f.base);
    let waiting = tokio::spawn(async move { client.get(url).send().await.unwrap() });
    // Prove that this exact request reached the checked row read before the rename.
    let mut locked = false;
    for _ in 0..100 {
        let count:i64 = sqlx::query_scalar("SELECT count(*) FROM pg_stat_activity WHERE datname=current_database() AND wait_event_type='Lock' AND query LIKE '%FROM users WHERE handle=$1%FOR SHARE%'").fetch_one(&f.pool).await.unwrap();
        if count > 0 {
            locked = true;
            break;
        }
        tokio::time::sleep(std::time::Duration::from_millis(10)).await;
    }
    assert!(
        locked,
        "The checked profile request must wait on the owner row"
    );
    assert!(!waiting.is_finished());
    sqlx::query("UPDATE users SET handle=$2 WHERE id=$1")
        .bind(user_id(&user))
        .bind(format!(
            "renamed_{}",
            &user_id(&user).simple().to_string()[..10]
        ))
        .execute(&mut *tx)
        .await
        .unwrap();
    sqlx::query("UPDATE users SET handle=$2 WHERE id=$1")
        .bind(user_id(&replacement))
        .bind(user["handle"].as_str().unwrap())
        .execute(&mut *tx)
        .await
        .unwrap();
    tx.commit().await.unwrap();
    assert_eq!(waiting.await.unwrap().status(), 404);
    // Even equal public stats cannot make an old identity's image version valid.
    assert_eq!(
        f.request("GET", &image_path, None)
            .send()
            .await
            .unwrap()
            .status(),
        404
    );
    let current = assert_status(
        f.request("GET", &share_path, None).send().await.unwrap(),
        200,
    )
    .await;
    assert_eq!(current["payload"]["userId"], user["id"]);
    assert_ne!(current["payload"]["handle"], user["handle"]);
    let old_svg = f
        .request("GET", &svg_path, None)
        .query(&[("image", share["ogUrl"].as_str().unwrap())])
        .send()
        .await
        .unwrap();
    assert_eq!(old_svg.status(), 404);
    assert_eq!(
        f.request(
            "GET",
            &local_image(current["ogUrl"].as_str().unwrap()),
            None
        )
        .send()
        .await
        .unwrap()
        .status(),
        200
    );
    f.close().await;
    std::fs::remove_dir_all(root).unwrap();
}

#[tokio::test]
async fn checked_profile_reads_use_only_the_locked_pool_connection() {
    let (f, root, _cookie, user) = setup().await;
    sqlx::query("UPDATE users SET public_profile=true WHERE id=$1")
        .bind(user_id(&user))
        .execute(&f.pool)
        .await
        .unwrap();
    let pool = sqlx::postgres::PgPoolOptions::new()
        .max_connections(1)
        .acquire_timeout(std::time::Duration::from_millis(300))
        .connect(f.state.config.database_url.as_ref().unwrap().expose())
        .await
        .unwrap();
    let mut state = f.state.clone();
    state.pool = Some(pool.clone());
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let url = format!(
        "http://{}/v1/profiles/{}",
        listener.local_addr().unwrap(),
        user["handle"].as_str().unwrap()
    );
    let server = tokio::spawn(async move {
        axum::serve(
            listener,
            cogore_api::app_with_state(state)
                .unwrap()
                .into_make_service_with_connect_info::<std::net::SocketAddr>(),
        )
        .await
        .unwrap()
    });
    let mut tasks = tokio::task::JoinSet::new();
    for _ in 0..8 {
        let client = f.client.clone();
        let url = url.clone();
        tasks.spawn(async move { client.get(url).send().await.unwrap() });
    }
    while let Some(response) = tasks.join_next().await {
        assert_eq!(response.unwrap().status(), 200);
    }
    server.abort();
    let _ = server.await;
    pool.close().await;
    f.close().await;
    std::fs::remove_dir_all(root).unwrap();
}
