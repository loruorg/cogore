#![allow(
    clippy::duplicate_mod,
    reason = "The two independent author fixtures each include the same read-only catalog hash helper."
)]
//! Real local HTTP, native Path grading, and isolated Postgres/Redis storage.
//! The minimal module bytes are native loader fixtures, not browser proof.
#![cfg(feature = "integration-tests")]
#[path = "../../cli/tests/support/light_routes.rs"]
mod light_routes;
#[path = "../../cli/tests/support/metal01.rs"]
mod metal;
use cogore_api::AppState;
use cogore_auth::{RequestMeta, SignIn};
use cogore_common::{
    clock::{Clock, ManualClock},
    config::Config,
};
use futures_util::FutureExt;
use serde_json::{Value, json};
use std::{fs, net::SocketAddr, panic::AssertUnwindSafe, sync::Arc};
use uuid::Uuid;

async fn value(response: reqwest::Response, expected: u16) -> Value {
    let status = response.status().as_u16();
    let value: Value = response.json().await.unwrap();
    assert_eq!(status, expected, "Unexpected response: {value}");
    value
}
fn local(url: &str, scheme: &str) {
    let url = reqwest::Url::parse(url).unwrap();
    assert_eq!(url.scheme(), scheme);
    assert!(matches!(
        url.host_str(),
        Some("127.0.0.1" | "localhost" | "[::1]")
    ));
}
fn write_pack(
    directory: &std::path::Path,
    checked: &cogore_cli::path_pack::ValidatedPathAuthorPack,
    modules: &cogore_content::PathModuleAssets,
) -> cogore_content::PackAsset {
    fs::create_dir_all(directory).unwrap();
    for (name, bytes) in checked.draft().files() {
        let file = directory.join(name);
        fs::create_dir_all(file.parent().unwrap()).unwrap();
        fs::write(file, bytes).unwrap();
    }
    let manifest = checked.draft().manifest_bytes();
    let descriptor = cogore_content::PackAsset {
        path: "manifest.json".into(),
        sha256: cogore_content::sha256(manifest),
        bytes: manifest.len() as u64,
    };
    fs::write(directory.join("manifest.json"), manifest).unwrap();
    fs::write(
        directory.join("path-deployment.json"),
        serde_json::to_vec(&json!({"schema":1,"manifest":descriptor,"modules":modules})).unwrap(),
    )
    .unwrap();
    descriptor
}
#[tokio::test]
async fn path_grades_store_controls_and_replay_with_real_http() {
    let author = metal::Fixture::load(false);
    let checked = author.check().unwrap();
    let directory = std::env::temp_dir().join(format!("cogore-path-http-{}", Uuid::now_v7()));
    write_pack(&directory, &checked, &author.modules);
    let light = light_routes::Fixture::load("light-02");
    let light_checked = light.check().unwrap();
    let version = &light_checked.draft().manifest().content_version;
    let light_directory = directory.join("path").join(version);
    let mut descriptor = write_pack(&light_directory, &light_checked, &light.modules);
    descriptor.path = format!("path/{version}/manifest.json");
    fs::write(
        directory.join("path-builds.json"),
        serde_json::to_vec(&json!({"schema":1,"packs":[descriptor]})).unwrap(),
    )
    .unwrap();
    let url = std::env::var("TEST_DATABASE_URL").unwrap_or_else(|_| {
        "postgres://cogore:local-development-only@127.0.0.1:55432/cogore".into()
    });
    let redis_url =
        std::env::var("TEST_REDIS_URL").unwrap_or_else(|_| "redis://127.0.0.1:56379".into());
    local(&url, "postgres");
    local(&redis_url, "redis");
    let admin = cogore_db::connect(&url).await.unwrap();
    let database = format!("cogore_path_{}", Uuid::now_v7().simple());
    sqlx::query(sqlx::AssertSqlSafe(format!("CREATE DATABASE {database}")))
        .execute(&admin)
        .await
        .unwrap();
    let prefix = url.rsplit_once('/').unwrap().0;
    let config = Config::from_values([
        ("APP_ENV".into(), "dev".into()),
        ("DATABASE_URL".into(), format!("{prefix}/{database}")),
        ("REDIS_URL".into(), redis_url),
        ("REDIS_NAMESPACE".into(), database.clone()),
        ("PUBLIC_API_URL".into(), "http://localhost:8081".into()),
        ("PUBLIC_SITE_URL".into(), "http://localhost:4321".into()),
        (
            "CONTENT_PACK_PATH".into(),
            directory.join("manifest.json").display().to_string(),
        ),
        ("SESSION_PEPPER".into(), Uuid::now_v7().simple().to_string()),
        (
            "EMAIL_CODE_PEPPER".into(),
            Uuid::now_v7().simple().to_string(),
        ),
        ("DOC_TOKEN_KEY".into(), Uuid::now_v7().simple().to_string()),
        (
            "TOTP_ENC_KEY".into(),
            "AAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAA".into(),
        ),
    ])
    .unwrap();
    let clock = Arc::new(ManualClock::new(1_791_000_000));
    let state = AppState::connect(config, clock.clone()).await.unwrap();
    let pool = state.pool.clone().unwrap();
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let base = format!("http://{}", listener.local_addr().unwrap());
    let app = cogore_api::app_with_state(state.clone()).unwrap();
    let server = tokio::spawn(async move {
        axum::serve(
            listener,
            app.into_make_service_with_connect_info::<SocketAddr>(),
        )
        .await
        .unwrap();
    });
    let result = AssertUnwindSafe(async {
        let user = Uuid::now_v7();
        sqlx::query("INSERT INTO users(id,handle,created_at) VALUES($1,$2,$3)")
            .bind(user).bind(format!("p{}", &user.simple().to_string()[12..])).bind(clock.now()).execute(&pool).await.unwrap();
        let signin = state.auth.as_ref().unwrap().create_session(user, true, &RequestMeta { ip:"127.0.0.1".into(),device_label:"Path test".into(),country:None }).await.unwrap();
        let SignIn::Session { token, .. } = signin else { panic!("Session required") };
        let cookie = format!("cg_session={token}");
        let client = reqwest::Client::new();
        let request = |method: &str, path: &str| client.request(method.parse().unwrap(), format!("{base}{path}"))
            .header("Origin", "http://localhost:4321").header("X-Cogore-CSRF", "1").header("Cookie", &cookie);
        let initial_progress = value(request("GET", "/v1/me/progression").send().await.unwrap(), 200).await;
        assert_eq!(initial_progress["worldsPassed"], 0);
        assert_eq!(initial_progress["stats"]["levelsPassed"], 0);
        for concept in ["memory-hierarchy", "latency", "propagation"] {
            let row = initial_progress["concepts"].as_array().unwrap().iter()
                .find(|row| row["conceptId"] == concept).unwrap();
            assert_eq!(row["mastery"], 0.0);
        }
        let spec = &author.core.levels["metal-01"].spec;
        let f = &author.fixtures["metal-01"];
        let evidence = &checked.evidence()["metal-01"];
        let mut body = json!({"levelRef":"metal-01","board":spec.given,"seed":spec.seed.to_string(),"mode":"practice",
            "clientReport":evidence.reference().report(),"answer":f.answers[&spec.reference.board],"durationMs":0,"pathSelection":{"controls":[]}});
        let first = value(request("POST", "/v1/runs").header("Idempotency-Key", "path-reference").json(&body).send().await.unwrap(), 201).await;
        assert_eq!(first["verified"], true); assert_eq!(first["stars"], 3);
        assert_eq!(first["pathSelection"], body["pathSelection"]);
        let run = Uuid::parse_str(first["id"].as_str().unwrap()).unwrap();
        let saved: Value = sqlx::query_scalar("SELECT selection FROM run_path_inputs WHERE run_id=$1").bind(run).fetch_one(&pool).await.unwrap();
        assert_eq!(saved, body["pathSelection"]);
        let version: String = sqlx::query_scalar("SELECT content_version FROM runs WHERE id=$1").bind(run).fetch_one(&pool).await.unwrap();
        assert_eq!(version, author.core.content_version);
        // One GET must complete with only one pool connection free.
        let mut held_connections = Vec::new();
        for _ in 1..pool.options().get_max_connections() {
            held_connections.push(pool.acquire().await.unwrap());
        }
        let constrained = request("GET", &format!("/v1/runs/{run}"))
            .timeout(std::time::Duration::from_secs(10)).send().await;
        drop(held_connections);
        let read = value(constrained.unwrap(), 200).await;
        assert_eq!(read["pathSelection"], saved); assert_eq!(read["report"], first["report"]);
        let repeated = value(request("POST", "/v1/runs").header("Idempotency-Key", "path-reference").json(&body).send().await.unwrap(), 201).await;
        assert_eq!(repeated, first);
        let count: i64 = sqlx::query_scalar("SELECT count(*) FROM runs WHERE user_id=$1").bind(user).fetch_one(&pool).await.unwrap();
        assert_eq!(count, 1);
        let root_progress = value(request("GET", "/v1/me/progression").send().await.unwrap(), 200).await;
        assert_eq!(root_progress["worldsPassed"], 1);
        assert_eq!(root_progress["stats"]["levelsPassed"], 1);
        assert_eq!(root_progress["stats"]["stars"], 3);
        assert_eq!(root_progress["xp"], 100);
        for selection in [Value::Null, json!({"controls":[],"source":{}}), json!({"controls":[{"kind":"distance","controlId":"foreign","valueUm":1}]})] {
            let mut changed = body.clone(); changed["pathSelection"] = selection;
            let response = value(request("POST", "/v1/runs").json(&changed).send().await.unwrap(), 400).await;
            assert_eq!(response["code"], "request.invalid");
        }
        let mut changed = body.clone(); changed["lab"] = serde_json::to_value(&spec.lab).unwrap();
        value(request("POST", "/v1/runs").json(&changed).send().await.unwrap(), 400).await;
        let raw = serde_json::to_string(&body).unwrap().replacen("\"board\":{", "\"board\":{\"parts\":[],", 1);
        value(request("POST", "/v1/runs").header("Content-Type", "application/json").body(raw).send().await.unwrap(), 400).await;
        let light_spec = &light.core.levels["light-02"].spec;
        let light_body = json!({"levelRef":"light-02","board":light_spec.given,"seed":light_spec.seed.to_string(),"mode":"practice",
            "clientReport":light_checked.evidence()["light-02"].reference().report(),"answer":light.fixtures["light-02"].answers[&light_spec.reference.board],"durationMs":0});
        let correct = value(request("POST", "/v1/runs").header("Idempotency-Key", "light-reference").json(&light_body).send().await.unwrap(), 201).await;
        assert_eq!(correct["report"]["pass"], true);
        // The child Path pack has another content version than the root pack.
        // Both must use their own exact authority for current campaign ranks.
        assert_ne!(author.core.content_version, light.core.content_version);
        for (level, report) in [("metal-01", &first["report"]), ("light-02", &correct["report"])] {
            for (metric, field) in [("cost", "costUsdMonth"), ("p99", "p99Ms"), ("parts", "parts")] {
                let leaderboard = value(request("GET", &format!("/v1/leaderboards/level:{level}:{metric}"))
                    .send().await.unwrap(), 200).await;
                let items = leaderboard["items"].as_array().unwrap();
                assert_eq!(items.len(), 1, "Missing current {level} {metric} result: {leaderboard}");
                assert_eq!(items[0]["userId"], user.to_string());
                assert_eq!(items[0]["score"].as_f64(), report[field].as_f64());
                assert_eq!(leaderboard["me"]["userId"], user.to_string());
            }
        }
        let raw = serde_json::to_string(&light_body).unwrap();
        assert!(raw.contains("35786000000.0"));
        let changed = raw.replacen("35786000000.0", "35786000000.0000000000001", 1);
        assert_eq!(serde_json::from_str::<Value>(&changed).unwrap(),light_body);
        value(request("POST", "/v1/runs").header("Idempotency-Key", "light-reference").header("Content-Type", "application/json").body(changed).send().await.unwrap(),400).await;
        body["answer"] = serde_json::to_value(&f.answers[&spec.naive.board]).unwrap();
        value(request("POST", "/v1/runs").json(&body).send().await.unwrap(), 409).await;
        let mismatch: Uuid = sqlx::query_scalar("SELECT id FROM runs WHERE user_id=$1 AND NOT verified").bind(user).fetch_one(&pool).await.unwrap();
        let before: bool = sqlx::query_scalar("SELECT EXISTS(SELECT 1 FROM run_path_inputs WHERE run_id=$1)").bind(mismatch).fetch_one(&pool).await.unwrap();
        assert!(before);
        let mut cleanup = pool.begin().await.unwrap();
        sqlx::query("DELETE FROM runs WHERE id=$1").bind(mismatch).execute(&mut *cleanup).await.unwrap();
        cogore_db::notice_history::finalize(&mut cleanup, clock.now()).await.unwrap();
        cleanup.commit().await.unwrap();
        let after: bool = sqlx::query_scalar("SELECT EXISTS(SELECT 1 FROM run_path_inputs WHERE run_id=$1)").bind(mismatch).fetch_one(&pool).await.unwrap();
        assert!(!after);
        body["clientReport"] = serde_json::to_value(evidence.naive().report()).unwrap();
        let failed = value(request("POST", "/v1/runs").json(&body).send().await.unwrap(), 201).await;
        assert_eq!(failed["verified"], true); assert_eq!(failed["report"]["pass"], false);
        // The checked child pack contributes the same learning metadata as the
        // root pack. Failed and repeated runs do not add another best or reward.
        let learned = value(request("GET", "/v1/me/progression").send().await.unwrap(), 200).await;
        assert_eq!(learned["worldsPassed"], 2);
        assert_eq!(learned["stats"]["levelsPassed"], 2);
        assert_eq!(learned["stats"]["stars"], 6);
        assert_eq!(learned["xp"], 250);
        assert_eq!(learned["rev"], "B");
        let stored_revision: String = sqlx::query_scalar("SELECT rev FROM users WHERE id=$1")
            .bind(user).fetch_one(&pool).await.unwrap();
        assert_eq!(stored_revision, "B");
        for concept in ["memory-hierarchy", "latency", "propagation"] {
            let row = learned["concepts"].as_array().unwrap().iter()
                .find(|row| row["conceptId"] == concept).unwrap();
            assert_eq!(row["mastery"], 1.0);
        }
        assert_eq!(learned["reviewQueue"], json!([]));
        clock.advance(30 * 86400);
        let fresh = state.auth.as_ref().unwrap().create_session(user, true, &RequestMeta {
            ip: "127.0.0.1".into(), device_label: "Path review test".into(), country: None,
        }).await.unwrap();
        let SignIn::Session { token, .. } = fresh else { panic!("Session required") };
        let fresh_cookie = format!("cg_session={token}");
        let fresh_request = |method: &str, path: &str| client.request(method.parse().unwrap(), format!("{base}{path}"))
            .header("Origin", "http://localhost:4321").header("X-Cogore-CSRF", "1").header("Cookie", &fresh_cookie);
        let decayed = value(fresh_request("GET", "/v1/me/progression").send().await.unwrap(), 200).await;
        assert_eq!(decayed["stats"], learned["stats"]);
        assert_eq!(decayed["worldsPassed"], learned["worldsPassed"]);
        assert_eq!(decayed["xp"], learned["xp"]);
        // One pass gives a stability of 3 days: 30 days later the mastery has halved 10 times.
        let faded = 0.5_f64.powi(10);
        for concept in ["memory-hierarchy", "latency", "propagation"] {
            let row = decayed["concepts"].as_array().unwrap().iter()
                .find(|row| row["conceptId"] == concept).unwrap();
            assert_eq!(row["mastery"], faded);
        }
        assert_eq!(decayed["reviewQueue"], json!([
            {"conceptId":"latency", "levelRef":"metal-01", "mastery":faded},
            {"conceptId":"memory-hierarchy", "levelRef":"metal-01", "mastery":faded},
            {"conceptId":"propagation", "levelRef":"light-02", "mastery":faded}
        ]));
        value(fresh_request("POST", "/v1/runs").header("Idempotency-Key", "light-review")
            .json(&light_body).send().await.unwrap(), 201).await;
        let reviewed = value(fresh_request("GET", "/v1/me/progression").send().await.unwrap(), 200).await;
        assert_eq!(reviewed["stats"], learned["stats"]);
        assert_eq!(reviewed["xp"], learned["xp"]);
        assert_eq!(reviewed["reviewQueue"], json!([
            {"conceptId":"memory-hierarchy", "levelRef":"metal-01", "mastery":faded}
        ]));
        for concept in ["latency", "propagation"] {
            let row = reviewed["concepts"].as_array().unwrap().iter()
                .find(|row| row["conceptId"] == concept).unwrap();
            assert_eq!(row["mastery"], 1.0);
        }
    }).catch_unwind().await;
    server.abort();
    let _ = server.await;
    let mut redis = state.redis.clone().unwrap();
    let mut cursor = 0u64;
    loop {
        let (next, keys): (u64, Vec<String>) = redis::cmd("SCAN")
            .arg(cursor)
            .arg("MATCH")
            .arg(format!("{database}:*"))
            .arg("COUNT")
            .arg(1000)
            .query_async(&mut redis)
            .await
            .unwrap();
        if !keys.is_empty() {
            let _: u64 = redis::cmd("DEL")
                .arg(keys)
                .query_async(&mut redis)
                .await
                .unwrap();
        }
        cursor = next;
        if cursor == 0 {
            break;
        }
    }
    pool.close().await;
    sqlx::query(sqlx::AssertSqlSafe(format!(
        "DROP DATABASE {database} WITH (FORCE)"
    )))
    .execute(&admin)
    .await
    .unwrap();
    let remains: bool =
        sqlx::query_scalar("SELECT EXISTS(SELECT 1 FROM pg_database WHERE datname=$1)")
            .bind(&database)
            .fetch_one(&admin)
            .await
            .unwrap();
    assert!(!remains);
    admin.close().await;
    fs::remove_dir_all(directory).unwrap();
    if let Err(error) = result {
        std::panic::resume_unwind(error);
    }
}
