//! Real native verification and HTTP for notice activity. Fixtures only supply
//! the old clock/account state; each tested play goes through POST /v1/runs.
use super::*;
#[path = "notice_play_races.rs"]
mod play_races;

async fn settings(f: &Fixture, cookie: &str) -> Value {
    assert_status(
        f.request("GET", "/v1/me/notice-settings", Some(cookie))
            .send()
            .await
            .unwrap(),
        200,
    )
    .await
}
fn failing_request() -> Value {
    let manifest = std::env::var("TEST_CONTENT_MANIFEST").unwrap_or_else(|_| {
        format!(
            "{}/../../apps/web/public/packs/manifest.json",
            env!("CARGO_MANIFEST_DIR")
        )
    });
    let pack = cogore_api::content::load(std::path::Path::new(&manifest)).unwrap();
    let built = &pack.levels["signal-01"];
    let simulator = cogore_sim::Simulator::new(
        pack.catalog.clone(),
        pack.protocols.clone(),
        pack.network.clone(),
        pack.prices[&built.spec.price_table].clone(),
    );
    let input = cogore_sim::SimInput {
        level: built.spec.clone(),
        board: built.spec.given.clone(),
        seed: built.spec.seed,
        options: cogore_sim::SimOptions {
            timeline: false,
            ..Default::default()
        },
        answer: None,
        checkpoints: vec![],
        lab: None,
        par: Some(built.par.clone()),
    };
    let report = simulator.run(&input).unwrap().report;
    assert!(
        !report.pass,
        "The given Signal01 board must fail this activity test."
    );
    json!({"levelRef":"signal-01","board":input.board,"seed":built.spec.seed.to_string(),"mode":"practice","clientReport":report,"durationMs":12000,"hintTier":0,"checkpoints":[]})
}

#[tokio::test]
async fn real_failed_and_passing_play_resume_activity_but_never_opt_in() {
    let f = Fixture::new().await;
    let email = "notice-idle-play@example.com";
    let mut cookie = f.signin(email).await;
    let me = assert_status(
        f.request("GET", "/v1/me", Some(&cookie))
            .send()
            .await
            .unwrap(),
        200,
    )
    .await;
    let uid = Uuid::parse_str(me["id"].as_str().unwrap()).unwrap();
    assert_status(
        f.request("POST", "/v1/me/notices/dailyReminder/enable", Some(&cookie))
            .json(&json!({"expectedGeneration":"0"}))
            .send()
            .await
            .unwrap(),
        200,
    )
    .await;
    f.clock.advance(336 * 3600);
    cookie = f.signin(email).await;
    let paused = settings(&f, &cookie).await;
    assert_eq!(paused["items"][0]["idlePaused"], true);
    assert_eq!(paused["items"][0]["enabled"], true);
    let failure = failing_request();
    let mut mismatch = failure.clone();
    mismatch["clientReport"]["p99Ms"] = json!(999999.0);
    assert_status(
        f.request("POST", "/v1/runs", Some(&cookie))
            .json(&mismatch)
            .send()
            .await
            .unwrap(),
        409,
    )
    .await;
    assert_eq!(settings(&f, &cookie).await["items"][0]["idlePaused"], true);
    let reply = assert_status(
        f.request("POST", "/v1/runs", Some(&cookie))
            .header("Idempotency-Key", "notice-failing-play")
            .json(&failure)
            .send()
            .await
            .unwrap(),
        201,
    )
    .await;
    assert_eq!(reply["verified"], true);
    assert_eq!(reply["report"], failure["clientReport"]);
    assert_eq!(reply["report"]["pass"], false);
    assert_eq!(settings(&f, &cookie).await["items"][0]["idlePaused"], false);
    let played = f.clock.now();
    f.clock.advance(60);
    let retried = assert_status(
        f.request("POST", "/v1/runs", Some(&cookie))
            .header("Idempotency-Key", "notice-failing-play")
            .json(&failure)
            .send()
            .await
            .unwrap(),
        201,
    )
    .await;
    assert_eq!(retried, reply);
    let stored: time::OffsetDateTime = sqlx::query_scalar(
        "SELECT last_verified_run_at FROM retention_notice_state WHERE user_id=$1",
    )
    .bind(uid)
    .fetch_one(&f.pool)
    .await
    .unwrap();
    assert_eq!(stored, played);
    assert_status(
        f.request("PATCH", "/v1/me", Some(&cookie))
            .json(&json!({"prefs":{"dailyReminder":false}}))
            .send()
            .await
            .unwrap(),
        200,
    )
    .await;
    f.clock.advance(336 * 3600);
    cookie = f.signin(email).await;
    assert_eq!(settings(&f, &cookie).await["items"][0]["idlePaused"], true);
    let passing = run_request();
    let reply = assert_status(
        f.request("POST", "/v1/runs", Some(&cookie))
            .json(&passing)
            .send()
            .await
            .unwrap(),
        201,
    )
    .await;
    assert_eq!(reply["verified"], true);
    assert_eq!(reply["report"], passing["clientReport"]);
    let final_state = settings(&f, &cookie).await;
    assert_eq!(final_state["items"][0]["enabled"], false);
    assert_eq!(final_state["items"][0]["idlePaused"], false);
    let pauses: i64 = sqlx::query_scalar(
        "SELECT count(*) FROM retention_notices WHERE user_id=$1 AND kind='reminderPaused'",
    )
    .bind(uid)
    .fetch_one(&f.pool)
    .await
    .unwrap();
    assert_eq!(pauses, 1);
    f.close().await;
}
