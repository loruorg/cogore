use super::*;

#[cfg(feature = "storage-integration-tests")]
#[tokio::test]
async fn midnight_worker_reserve_is_visible_over_http_at_one_second() {
    let root = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..");
    let shell = std::env::temp_dir().join(format!("cogore-daily-shell-{}", Uuid::now_v7()));
    std::fs::create_dir_all(&shell).unwrap();
    std::fs::write(shell.join("daily.html"), "<html lang=\"en\"><head><title>COGORE_DAILY_TITLE</title><meta name=\"description\" content=\"COGORE_DAILY_DESCRIPTION\"></head><body><!--COGORE_DAILY_BODY--><script id=\"cogore-daily\" type=\"application/json\">COGORE_DAILY_DATA</script></body></html>").unwrap();
    let f = Fixture::with_config(vec![
        ("WEB_DIST_PATH".into(), shell.display().to_string()),
        ("DAILY_SOURCE_PATH".into(), root.display().to_string()),
        (
            "GLOSSARY_PATH".into(),
            root.join("packages/i18n/glossary.json")
                .display()
                .to_string(),
        ),
    ])
    .await;
    let worker =
        cogore_worker::Worker::new(f.pool.clone(), f.clock.clone(), &f.state.config).unwrap();
    let date = f.clock.now().date() + time::Duration::days(1);
    worker.schedule_daily().await.unwrap();
    sqlx::query("DELETE FROM jobs WHERE kind<>'daily.publish' OR run_at<$1")
        .bind(date.midnight().assume_utc())
        .execute(&f.pool)
        .await
        .unwrap();
    assert!(!worker.run_once().await.unwrap());
    assert_status(
        f.request("GET", "/v1/daily/today", None)
            .send()
            .await
            .unwrap(),
        404,
    )
    .await;
    let midnight = date.midnight().assume_utc() + time::Duration::seconds(1);
    f.clock
        .advance(midnight.unix_timestamp() - f.clock.unix_seconds());
    assert!(worker.run_once().await.unwrap());
    let response = f
        .request("GET", "/v1/daily/today", None)
        .send()
        .await
        .unwrap();
    assert_eq!(response.headers()["cache-control"], "no-store");
    let day = assert_status(response, 200).await;
    assert_eq!(day["serverTime"], cogore_api::http::time(midnight));
    assert!(day["serverTime"].as_str().unwrap().ends_with("00:00:01Z"));
    assert!(day["packUrls"]["core"].is_string());
    assert!(day["packUrls"]["en"].is_string());
    assert!(day["packUrls"].get("fr").is_none());
    assert!(day.get("genMeta").is_none());
    let number = day["n"].as_u64().unwrap();
    let archived = assert_status(
        f.request("GET", &format!("/v1/daily/{number}"), None)
            .send()
            .await
            .unwrap(),
        200,
    )
    .await;
    assert_eq!(archived["packUrls"], day["packUrls"]);
    let alerts: Value = sqlx::query_scalar("SELECT gen_meta->'alert' FROM daily_levels WHERE n=$1")
        .bind(number as i32)
        .fetch_one(&f.pool)
        .await
        .unwrap();
    assert_eq!(alerts["kind"], "daily.reserve_published");
    let response = f
        .request("GET", &format!("/daily/{number}"), None)
        .send()
        .await
        .unwrap();
    assert_eq!(response.status(), 200);
    assert_eq!(response.headers()["cache-control"], "no-store");
    let csp = response.headers()["content-security-policy"]
        .to_str()
        .unwrap()
        .to_owned();
    assert!(csp.contains("base-uri 'none'"));
    let html = response.text().await.unwrap();
    for expected in [
        "rel=\"canonical\"",
        "og:image",
        "twitter:card",
        "<h1>",
        "<img ",
        "cogore-daily",
        "nonce=",
    ] {
        assert!(html.contains(expected), "{expected}");
    }
    assert!(!html.contains("referenceBoard"));
    assert!(!html.contains("validated"));
    assert!(!html.contains("translationProofs"));
    for path in [
        format!("/fr/daily/{number}"),
        "/fr/daily".into(),
        format!("/xx/daily/{number}"),
    ] {
        assert_status(f.request("GET", &path, None).send().await.unwrap(), 404).await;
    }
    sqlx::query("UPDATE daily_levels SET texts=jsonb_set(jsonb_set(texts,'{en,title}',to_jsonb($2::text)),'{en,brief}',to_jsonb($3::text)) WHERE n=$1")
        .bind(number as i32).bind("COGORE_DAILY_DATA <script>").bind("</script><script>alert('x')</script> & \"title\"").execute(&f.pool).await.unwrap();
    let escaped = f
        .request("GET", &format!("/daily/{number}"), None)
        .send()
        .await
        .unwrap();
    assert_eq!(escaped.status(), 200);
    let escaped = escaped.text().await.unwrap();
    assert!(escaped.contains("COGORE_DAILY_DATA &lt;script&gt;"));
    assert!(escaped.contains("\\u003c/script\\u003e"));
    assert!(!escaped.contains("<script>alert"));
    // This proves the specified ManualClock boundary, not one-second wall-clock rendering.
    f.close().await;
    std::fs::remove_dir_all(shell).unwrap();
}

#[tokio::test]
async fn archive_pages_are_bounded_and_midnight_ready_time_is_fresh() {
    let f = Fixture::new().await;
    let now = f.clock.now();
    let today = now.date();
    for n in 1..=65 {
        let date = today + time::Duration::days(i64::from(n - 63));
        let status = if n == 63 || n == 64 {
            "ready"
        } else {
            "published"
        };
        sqlx::query("INSERT INTO daily_levels(n,date,status,level_spec,gen_meta,source) VALUES($1,$2,$3,'{}',$4,'manual')")
            .bind(n).bind(date).bind(status).bind(json!({"packUrls":{"core":"http://localhost:59000/cogore-public/test.json"}})).execute(&f.pool).await.unwrap();
    }
    let response = f
        .request("GET", "/v1/daily/today", None)
        .send()
        .await
        .unwrap();
    assert_eq!(response.headers()["cache-control"], "no-store");
    let day = assert_status(response, 200).await;
    assert_eq!(day["n"], 63);
    assert_eq!(day["serverTime"], cogore_api::http::time(now));
    for n in [64, 65] {
        assert_status(
            f.request("GET", &format!("/v1/daily/{n}"), None)
                .send()
                .await
                .unwrap(),
            404,
        )
        .await;
    }
    let first = assert_status(
        f.request("GET", "/v1/daily", None).send().await.unwrap(),
        200,
    )
    .await;
    assert_eq!(first["items"].as_array().unwrap().len(), 31);
    assert_eq!(first["items"][0]["n"], 62);
    assert_eq!(first["nextCursor"], "32");
    let second = assert_status(
        f.request("GET", "/v1/daily?cursor=32", None)
            .send()
            .await
            .unwrap(),
        200,
    )
    .await;
    assert_eq!(second["items"].as_array().unwrap().len(), 31);
    assert_eq!(second["items"][0]["n"], 31);
    assert_eq!(second["items"][30]["n"], 1);
    assert!(second["nextCursor"].is_null());
    for cursor in [
        "0",
        "01",
        "-1",
        "2147483648",
        "999999999999999999999",
        "1x",
        "%2B1",
    ] {
        assert_status(
            f.request("GET", &format!("/v1/daily?cursor={cursor}"), None)
                .send()
                .await
                .unwrap(),
            400,
        )
        .await;
    }
    let midnight =
        (today + time::Duration::days(1)).midnight().assume_utc() + time::Duration::seconds(1);
    f.clock
        .advance(midnight.unix_timestamp() - now.unix_timestamp());
    let next = assert_status(
        f.request("GET", "/v1/daily/today", None)
            .send()
            .await
            .unwrap(),
        200,
    )
    .await;
    assert_eq!(next["n"], 64);
    assert_eq!(next["serverTime"], cogore_api::http::time(midnight));
    assert!(next["serverTime"].as_str().unwrap().ends_with("00:00:01Z"));
    f.close().await;
}

#[tokio::test]
async fn pinned_row_uses_the_same_country_friends_privacy_and_page_ranks() {
    let f = Fixture::new().await;
    let cookie = f.signin("pinned@example.test").await;
    let me = assert_status(
        f.request("GET", "/v1/me", Some(&cookie))
            .send()
            .await
            .unwrap(),
        200,
    )
    .await;
    let user = Uuid::parse_str(me["id"].as_str().unwrap()).unwrap();
    sqlx::query("UPDATE users SET country='FR' WHERE id=$1")
        .bind(user)
        .execute(&f.pool)
        .await
        .unwrap();
    sqlx::query("INSERT INTO ratings(user_id,rating,games,updated_at) VALUES($1,1,1,$2)")
        .bind(user)
        .bind(f.clock.now())
        .execute(&f.pool)
        .await
        .unwrap();
    let mut others = vec![];
    for index in 0..55 {
        let other = Uuid::now_v7();
        sqlx::query("INSERT INTO users(id,handle,country,created_at) VALUES($1,$2,$3,$4)")
            .bind(other)
            .bind(format!("rank-fixture-{index}"))
            .bind(if index < 3 { "FR" } else { "US" })
            .bind(f.clock.now())
            .execute(&f.pool)
            .await
            .unwrap();
        sqlx::query("INSERT INTO ratings(user_id,rating,games,updated_at) VALUES($1,$2,1,$3)")
            .bind(other)
            .bind(f64::from(100 - index))
            .bind(f.clock.now())
            .execute(&f.pool)
            .await
            .unwrap();
        others.push(other);
    }
    let get = |query: &str| {
        f.request(
            "GET",
            &format!("/v1/leaderboards/duel{query}"),
            Some(&cookie),
        )
        .send()
    };
    let all = assert_status(get("").await.unwrap(), 200).await;
    assert_eq!(all["items"].as_array().unwrap().len(), 50);
    assert_eq!(all["nextCursor"], "50");
    assert_eq!(all["me"]["rank"], 56);
    assert!(
        !all["items"]
            .as_array()
            .unwrap()
            .iter()
            .any(|row| row["userId"] == me["id"])
    );
    let last = assert_status(get("?cursor=50").await.unwrap(), 200).await;
    assert_eq!(last["items"].as_array().unwrap().len(), 6);
    assert_eq!(last["items"][5], last["me"]);
    assert!(last["nextCursor"].is_null());
    let country = assert_status(get("?country=FR").await.unwrap(), 200).await;
    assert_eq!(country["items"].as_array().unwrap().len(), 4);
    assert_eq!(country["me"]["rank"], 4);
    assert!(assert_status(get("?country=US").await.unwrap(), 200).await["me"].is_null());
    befriend(&f, user, others[0]).await;
    let friends = assert_status(get("?friends=1&country=FR").await.unwrap(), 200).await;
    assert_eq!(friends["items"].as_array().unwrap().len(), 2);
    assert_eq!(friends["me"]["rank"], 2);
    for country in ["fr", "F", "FRA", "12"] {
        assert_status(get(&format!("?country={country}")).await.unwrap(), 400).await;
    }
    sqlx::query("UPDATE users SET show_on_leaderboards=false WHERE id=$1")
        .bind(user)
        .execute(&f.pool)
        .await
        .unwrap();
    assert!(assert_status(get("").await.unwrap(), 200).await["me"].is_null());
    let guest = assert_status(
        f.request("GET", "/v1/leaderboards/duel", None)
            .send()
            .await
            .unwrap(),
        200,
    )
    .await;
    assert!(guest["me"].is_null());
    assert_status(
        f.request("GET", "/v1/leaderboards/duel?friends=1", None)
            .send()
            .await
            .unwrap(),
        401,
    )
    .await;
    f.close().await;
}

#[path = "daily_fixture.rs"]
mod daily_fixture;

#[tokio::test]
async fn daily_html_uses_one_approved_snapshot_and_exact_immutable_asset_slots() {
    use cogore_content::{LevelText, Locale};
    use std::{collections::BTreeMap, sync::Arc};
    let root = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..");
    let shell = std::env::temp_dir().join(format!("cogore-daily-snapshot-{}", Uuid::now_v7()));
    std::fs::create_dir_all(&shell).unwrap();
    std::fs::write(shell.join("daily.html"), "<html lang=\"en\"><head><title>COGORE_DAILY_TITLE</title><meta name=\"description\" content=\"COGORE_DAILY_DESCRIPTION\"></head><body><!--COGORE_DAILY_BODY--><script id=\"cogore-daily\" type=\"application/json\">COGORE_DAILY_DATA</script></body></html>").unwrap();
    let f = Fixture::with_config(vec![
        ("WEB_DIST_PATH".into(), shell.display().to_string()),
        (
            "GLOSSARY_PATH".into(),
            root.join("packages/i18n/glossary.json")
                .display()
                .to_string(),
        ),
    ])
    .await;
    let level = &f.state.content.as_ref().unwrap().levels["signal-01"].spec;
    let english: LevelText = serde_json::from_slice(
        &std::fs::read(root.join("packages/content/text/en/daily-reserve/reserve-01.json"))
            .unwrap(),
    )
    .unwrap();
    let glossaries: BTreeMap<Locale, BTreeMap<String, String>> =
        serde_json::from_slice(&std::fs::read(root.join("packages/i18n/glossary.json")).unwrap())
            .unwrap();
    let mut texts = serde_json::Map::new();
    let mut proofs = serde_json::Map::new();
    let mut urls = serde_json::Map::new();
    let base = format!("{}/daily/{}", f.state.config.public_cdn_url, "a".repeat(64));
    for locale in Locale::ALL {
        let name = json!(locale).as_str().unwrap().to_owned();
        let text: LevelText = serde_json::from_slice(
            &std::fs::read(root.join(format!(
                "packages/content/text/{name}/daily-reserve/reserve-01.json"
            )))
            .unwrap(),
        )
        .unwrap();
        texts.insert(name.clone(), json!(text));
        urls.insert(name.clone(), json!(format!("{base}/{name}.json")));
        let suffix = if locale == Locale::En {
            String::new()
        } else {
            format!("-{name}")
        };
        urls.insert(
            format!("preview{suffix}"),
            json!(format!("{base}/preview{suffix}.svg")),
        );
        urls.insert(
            format!("og{suffix}"),
            json!(format!("{base}/og{suffix}.png")),
        );
        if locale != Locale::En {
            proofs.insert(
                name,
                json!(daily_fixture::proof(
                    &level.id,
                    locale,
                    &english,
                    &text,
                    &glossaries[&locale]
                )),
            );
        }
    }
    urls.insert("core".into(), json!(format!("{base}/core.json")));
    let meta = json!({"packUrls":urls,"translationProofs":proofs,"reviewLocales":[]});
    sqlx::query("INSERT INTO daily_levels(n,date,status,level_spec,texts,gen_meta,source) VALUES(1,$1,'ready',$2,$3,$4,'reserve')")
        .bind(f.clock.now().date()).bind(json!(level)).bind(json!(texts)).bind(&meta).execute(&f.pool).await.unwrap();
    for locale in Locale::ALL {
        let name = json!(locale).as_str().unwrap().to_owned();
        let path = if locale == Locale::En {
            "/daily/1".into()
        } else {
            format!("/{name}/daily/1")
        };
        let response = f.request("GET", &path, None).send().await.unwrap();
        assert_eq!(response.status(), 200, "{name}");
        let html = response.text().await.unwrap();
        assert!(html.contains(&format!("<html lang=\"{name}\"")));
        assert!(!html.contains("translationProofs"));
        assert!(!html.contains("serverTime"));
    }
    let entered = Arc::new(tokio::sync::Notify::new());
    let release = Arc::new(tokio::sync::Semaphore::new(0));
    *f.state.daily_html_read_gate.lock().await = Some((entered.clone(), release.clone()));
    let request = f.request("GET", "/fr/daily/1", None);
    let pending = tokio::spawn(async move { request.send().await.unwrap() });
    tokio::time::timeout(std::time::Duration::from_secs(5), entered.notified())
        .await
        .unwrap();
    sqlx::query("UPDATE daily_levels SET texts=jsonb_set(texts,'{fr,title}',to_jsonb('Unapproved replacement'::text)),status='draft' WHERE n=1")
        .execute(&f.pool).await.unwrap();
    release.add_permits(1);
    let response = pending.await.unwrap();
    assert_eq!(response.status(), 200);
    assert!(
        !response
            .text()
            .await
            .unwrap()
            .contains("Unapproved replacement")
    );
    assert_status(
        f.request("GET", "/fr/daily/1", None).send().await.unwrap(),
        404,
    )
    .await;
    sqlx::query("UPDATE daily_levels SET status='ready',texts=$1 WHERE n=1")
        .bind(json!(texts))
        .execute(&f.pool)
        .await
        .unwrap();
    for (slot, bad) in [
        ("core", format!("{base}/%2e%2e/core.json")),
        ("core", format!("{base}/x%2fcore.json")),
        ("core", format!("{base}/core.json?x=1")),
        ("core", format!("{base}/CORE.json")),
        ("fr", format!("{base}/de.json")),
        ("preview-fr", format!("{base}/preview-fr.png")),
        ("og-fr", format!("{base}/og-fr.svg")),
    ] {
        let mut changed = meta.clone();
        changed["packUrls"][slot] = json!(bad);
        sqlx::query("UPDATE daily_levels SET gen_meta=$1 WHERE n=1")
            .bind(changed)
            .execute(&f.pool)
            .await
            .unwrap();
        assert_status(
            f.request("GET", "/fr/daily/1", None).send().await.unwrap(),
            503,
        )
        .await;
    }
    sqlx::query("UPDATE daily_levels SET gen_meta=$1,texts=jsonb_set(texts,'{fr,title}',to_jsonb('Unapproved replacement'::text)) WHERE n=1").bind(meta).execute(&f.pool).await.unwrap();
    let day = assert_status(
        f.request("GET", "/v1/daily/1", None).send().await.unwrap(),
        200,
    )
    .await;
    assert!(day["packUrls"].get("fr").is_none());
    assert!(day["packUrls"].get("preview-fr").is_none());
    assert_status(
        f.request("GET", "/fr/daily/1", None).send().await.unwrap(),
        404,
    )
    .await;
    f.close().await;
    std::fs::remove_dir_all(shell).unwrap();
}
