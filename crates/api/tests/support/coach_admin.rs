use super::*;
use std::sync::atomic::{AtomicUsize, Ordering};
struct CoachProvider {
    calls: Mutex<Vec<Value>>,
    mode: AtomicUsize,
}
async fn chat(State(state): State<Arc<CoachProvider>>, Json(body): Json<Value>) -> Json<Value> {
    state.calls.lock().await.push(body.clone());
    let output = if state.mode.load(Ordering::SeqCst) == 2 {
        json!({"hint":"x".repeat(221),"focusPartType":null,"concept":null})
    } else {
        json!({"hint":"Check which service is full.","focusPartType":null,"concept":null})
    };
    Json(
        json!({"choices":[{"finish_reason":"stop","message":{"content":output.to_string()}}],"usage":{"prompt_tokens":100,"completion_tokens":20,"cost":0.00001}}),
    )
}
async fn jev(State(state): State<Arc<CoachProvider>>, Json(body): Json<Value>) -> Json<Value> {
    state.calls.lock().await.push(body.clone());
    if body["questions"].get("kind").is_some() {
        let mut answers = serde_json::Map::new();
        for (key, question) in body["questions"].as_object().unwrap() {
            let mut answer = if question["type"] == "choice" {
                let selected = if key == "kind" { "bug" } else { "board" };
                let probabilities: serde_json::Map<String, Value> = question["criteria"]
                    .as_object()
                    .unwrap()
                    .keys()
                    .map(|label| {
                        (
                            label.clone(),
                            json!(if label == selected { 1.0 } else { 0.0 }),
                        )
                    })
                    .collect();
                json!({"type":"choice","choice":selected,"probabilities":probabilities,"confidence":1.0})
            } else if question["type"] == "noul" {
                json!({"type":"noul","noul":if key == "abuse" {0.0} else {1.0}})
            } else {
                let criteria = question["criteria"].as_array().unwrap();
                let legend: serde_json::Map<String, Value> = criteria
                    .iter()
                    .enumerate()
                    .map(|(i, v)| (i.to_string(), v.clone()))
                    .collect();
                let probabilities: serde_json::Map<String, Value> = criteria
                    .iter()
                    .enumerate()
                    .map(|(i, _)| (i.to_string(), json!(if i == 2 { 1.0 } else { 0.0 })))
                    .collect();
                json!({"type":"score","score":2.0,"legend":legend,"probabilities":probabilities,"confidence":1.0})
            };
            if state.mode.load(Ordering::SeqCst) == 3 {
                answer.as_object_mut().unwrap().remove("confidence");
            }
            answers.insert(key.clone(), answer);
        }
        return Json(
            json!({"answers":answers,"usage":{"input_tokens":100,"output_tokens":10,"cost":0.000001}}),
        );
    }
    Json(
        json!({"answers":{"leak":{"type":"noul","noul":if state.mode.load(Ordering::SeqCst)==1{0.5}else{0.1}},"relevant":{"type":"noul","noul":1.0},"actionable":{"type":"noul","noul":1.0},"tone":{"type":"noul","noul":1.0}},"usage":{"input_tokens":100,"output_tokens":10,"cost":0.000001}}),
    )
}
async fn setup() -> (Fixture, Arc<CoachProvider>, JoinHandle<()>) {
    let state = Arc::new(CoachProvider {
        calls: Mutex::new(vec![]),
        mode: AtomicUsize::new(0),
    });
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let url = format!("http://{}", listener.local_addr().unwrap());
    let app = Router::new()
        .route("/v1/chat/completions", post(chat))
        .route("/v1/systemone", post(jev))
        .with_state(state.clone());
    let server = tokio::spawn(async move { axum::serve(listener, app).await.unwrap() });
    let f = Fixture::with_config(vec![
        ("OPENROUTER_API_KEY".into(), "fixture-only-key".into()),
        ("OPENROUTER_BASE_URL".into(), format!("{url}/v1")),
        ("JEV_BASE_URL".into(), format!("{url}/v1/systemone")),
        ("LLM_MODEL_HINT".into(), "fixture/coach".into()),
    ])
    .await;
    (f, state, server)
}
fn hint() -> Value {
    json!({"levelRef":"signal-01","parts":[{"partType":"svc.api.node","count":1}],"postmortem":[{"metric":"p99","partType":"svc.api.node","value":300,"threshold":200}],"tiersSeen":[1],"turnstile":"fixture-proof"})
}
#[tokio::test]
async fn coach_is_private_gated_and_uses_offline_content_at_real_limits() {
    let (f, provider, server) = setup().await;
    let mut invalid = hint();
    invalid["turnstile"] = json!("bad");
    assert_status(
        f.request("POST", "/v1/hints", None)
            .json(&invalid)
            .send()
            .await
            .unwrap(),
        403,
    )
    .await;
    invalid = hint();
    invalid["parts"][0]["partType"] = json!("secret@example.com");
    assert_status(
        f.request("POST", "/v1/hints", None)
            .json(&invalid)
            .send()
            .await
            .unwrap(),
        400,
    )
    .await;
    assert_eq!(provider.calls.lock().await.len(), 0);
    let first = assert_status(
        f.request("POST", "/v1/hints", None)
            .json(&hint())
            .send()
            .await
            .unwrap(),
        200,
    )
    .await;
    assert_eq!(first["source"], "coach");
    assert!(first["focusPartId"].is_null());
    provider.mode.store(1, Ordering::SeqCst);
    let fallback = assert_status(
        f.request("POST", "/v1/hints", None)
            .json(&hint())
            .send()
            .await
            .unwrap(),
        200,
    )
    .await;
    assert_eq!(fallback["source"], "offline");
    assert_eq!(
        fallback["hint"],
        f.state.texts[&cogore_content::Locale::En].levels["signal-01"].hints[1]
    );
    provider.mode.store(2, Ordering::SeqCst);
    let invalid = assert_status(
        f.request("POST", "/v1/hints", None)
            .json(&hint())
            .send()
            .await
            .unwrap(),
        200,
    )
    .await;
    assert_eq!(invalid["source"], "offline");
    let calls = provider.calls.lock().await.len();
    assert_eq!(
        assert_status(
            f.request("POST", "/v1/hints", None)
                .json(&hint())
                .send()
                .await
                .unwrap(),
            200
        )
        .await["source"],
        "offline"
    );
    assert_eq!(
        provider.calls.lock().await.len(),
        calls,
        "guest limit must stop paid work"
    );
    provider.mode.store(0, Ordering::SeqCst);
    let cookie = f.signin("private-coach@example.com").await;
    for _ in 0..20 {
        assert_eq!(
            assert_status(
                f.request("POST", "/v1/hints", Some(&cookie))
                    .json(&hint())
                    .send()
                    .await
                    .unwrap(),
                200
            )
            .await["source"],
            "coach"
        )
    }
    let calls = provider.calls.lock().await.len();
    assert_eq!(
        assert_status(
            f.request("POST", "/v1/hints", Some(&cookie))
                .json(&hint())
                .send()
                .await
                .unwrap(),
            200
        )
        .await["source"],
        "offline"
    );
    assert_eq!(provider.calls.lock().await.len(), calls);
    let serialized = serde_json::to_string(&*provider.calls.lock().await).unwrap();
    assert!(!serialized.contains("private-coach"));
    assert!(!serialized.contains("fixture-proof"));
    assert!(!serialized.contains("127.0.0.1"));
    assert!(
        sqlx::query_scalar::<_, i64>(
            "SELECT count(*) FROM llm_calls WHERE completed_at IS NOT NULL"
        )
        .fetch_one(&f.pool)
        .await
        .unwrap()
            > 40
    );
    sqlx::query("UPDATE llm_daily_budget SET spent_micro_usd=1000000000")
        .execute(&f.pool)
        .await
        .unwrap();
    let second = f.signin("budget-coach@example.com").await;
    let before_budget = provider.calls.lock().await.len();
    assert_eq!(
        assert_status(
            f.request("POST", "/v1/hints", Some(&second))
                .json(&hint())
                .send()
                .await
                .unwrap(),
            200
        )
        .await["source"],
        "offline"
    );
    assert_eq!(
        provider.calls.lock().await.len(),
        before_budget,
        "The global budget must stop provider requests."
    );
    f.clock.advance(86400); // A UTC boundary also resets each user's quota.
    assert_eq!(
        assert_status(
            f.request("POST", "/v1/hints", Some(&cookie))
                .json(&hint())
                .send()
                .await
                .unwrap(),
            200
        )
        .await["source"],
        "coach"
    );
    server.abort();
    f.close().await;
}
pub(super) async fn admin_cookie(f: &Fixture) -> String {
    let cookie = f.signin("admin@example.com").await;
    email_step_up(f, &cookie).await;
    let setup = assert_status(
        f.request("POST", "/v1/me/totp/setup", Some(&cookie))
            .send()
            .await
            .unwrap(),
        200,
    )
    .await;
    let totp = totp_rs::Builder::new()
        .with_secret(totp_rs::Secret::try_from_base32(setup["secret"].as_str().unwrap()).unwrap())
        .build()
        .unwrap();
    let response = f
        .request("POST", "/v1/me/totp/confirm", Some(&cookie))
        .json(&json!({"code":totp.generate(f.clock.unix_seconds() as u64).to_string()}))
        .send()
        .await
        .unwrap();
    let cookie = response_cookie(&response);
    assert_status(response, 200).await;
    f.clock.advance(30);
    assert_status(f.request("POST","/v1/me/step-up",Some(&cookie)).json(&json!({"method":"totp","code":totp.generate(f.clock.unix_seconds() as u64).to_string()})).send().await.unwrap(),200).await;
    // Business-route fixtures use an explicit admin role after a real second-factor proof.
    sqlx::query("UPDATE users SET role='admin' WHERE email='admin@example.com'")
        .execute(&f.pool)
        .await
        .unwrap();
    cookie
}

#[tokio::test]
async fn profile_review_reports_admin_actions_and_feedback_are_real() {
    let (f, provider, server) = setup().await;
    let cookie = f.signin("profile@example.com").await;
    let before = assert_status(
        f.request("GET", "/v1/me", Some(&cookie))
            .send()
            .await
            .unwrap(),
        200,
    )
    .await;
    let result = assert_status(
        f.request("PATCH", "/v1/me", Some(&cookie))
            .json(&json!({"handle":"quiet-trace","displayName":"Example Person"}))
            .send()
            .await
            .unwrap(),
        409,
    )
    .await;
    assert_eq!(result["code"], "moderation.review_required");
    assert_eq!(
        provider.calls.lock().await.len(),
        0,
        "profile identity must stay local"
    );
    assert_eq!(
        assert_status(
            f.request("GET", "/v1/me", Some(&cookie))
                .send()
                .await
                .unwrap(),
            200
        )
        .await["handle"],
        before["handle"]
    );
    assert_status(
        f.request("GET", "/v1/admin/moderation", Some(&cookie))
            .send()
            .await
            .unwrap(),
        403,
    )
    .await;
    let admin = admin_cookie(&f).await;
    let queue = assert_status(
        f.request("GET", "/v1/admin/moderation", Some(&admin))
            .send()
            .await
            .unwrap(),
        200,
    )
    .await;
    let flag = queue["items"][0]["id"].as_str().unwrap();
    assert_eq!(
        queue["items"][0]["details"]["proposed"]["displayName"],
        "Example Person"
    );
    let resolve = format!("/v1/admin/moderation/{flag}/resolve");
    for _ in 0..2 {
        assert_status(
            f.request("POST", &resolve, Some(&admin))
                .json(&json!({"action":"allow","reason":"Reviewed locally."}))
                .send()
                .await
                .unwrap(),
            200,
        )
        .await;
    }
    let after = assert_status(
        f.request("GET", "/v1/me", Some(&cookie))
            .send()
            .await
            .unwrap(),
        200,
    )
    .await;
    assert_eq!(after["handle"], "quiet-trace");
    assert_eq!(
        sqlx::query_scalar::<_, i64>(
            "SELECT count(*) FROM audit_log WHERE kind='moderation.resolve'"
        )
        .fetch_one(&f.pool)
        .await
        .unwrap(),
        1
    );
    let blocked = assert_status(
        f.request("PATCH", "/v1/me", Some(&cookie))
            .json(&json!({"handle":"cogore-support"}))
            .send()
            .await
            .unwrap(),
        400,
    )
    .await;
    assert_eq!(blocked["code"], "moderation.rejected");
    assert_status(
        f.request("PATCH", "/v1/me", Some(&cookie))
            .json(&json!({"publicProfile":true}))
            .send()
            .await
            .unwrap(),
        200,
    )
    .await;
    let report=assert_status(f.request("POST","/v1/reports",Some(&admin)).json(&json!({"subjectKind":"profile","subjectId":before["id"],"reason":"Review this profile."})).send().await.unwrap(),201).await;
    assert_status(
        f.request(
            "POST",
            &format!(
                "/v1/admin/moderation/{}/resolve",
                report["id"].as_str().unwrap()
            ),
            Some(&admin),
        )
        .json(&json!({"action":"ban","reason":"Repeated abuse."}))
        .send()
        .await
        .unwrap(),
        200,
    )
    .await;
    assert_status(
        f.request("GET", "/v1/me", Some(&cookie))
            .send()
            .await
            .unwrap(),
        401,
    )
    .await;
    let feedback=assert_status(f.request("POST","/v1/feedback",None).json(&json!({"kind":"bug","text":"The button has no effect.","context":{"route":"/play/signal-01"}})).send().await.unwrap(),201).await;
    assert!(sqlx::query_scalar::<_,bool>("SELECT EXISTS(SELECT 1 FROM jobs WHERE kind='feedback.triage' AND payload->>'feedbackId'=$1)").bind(feedback["id"].as_str()).fetch_one(&f.pool).await.unwrap());
    f.clock.advance(16 * 60);
    assert_status(
        f.request("GET", "/v1/admin/moderation", Some(&admin))
            .send()
            .await
            .unwrap(),
        403,
    )
    .await;
    server.abort();
    f.close().await;
}
#[cfg(feature = "storage-integration-tests")]
#[tokio::test]
async fn daily_admin_validates_both_designs_fences_old_jobs_and_publishes_real_assets() {
    let f = Fixture::new().await;
    let admin = admin_cookie(&f).await;
    let worker =
        cogore_worker::Worker::new(f.pool.clone(), f.clock.clone(), &f.state.config).unwrap();
    // Deliver the real factor notice before this test captures a daily job lease.
    while worker.run_once().await.unwrap() {}
    let target = f.clock.now().date() + time::Duration::days(1);
    let route = format!("/v1/admin/daily/{target}");
    assert_status(
        f.request("POST", &format!("{route}/regenerate"), Some(&admin))
            .send()
            .await
            .unwrap(),
        202,
    )
    .await;
    let queue = assert_status(
        f.request("GET", "/v1/admin/daily/queue", Some(&admin))
            .send()
            .await
            .unwrap(),
        200,
    )
    .await;
    assert!(queue["items"][0]["levelSpec"].is_null());
    assert_status(
        f.request("POST", &format!("{route}/approve"), Some(&admin))
            .send()
            .await
            .unwrap(),
        400,
    )
    .await;
    let old = worker.claim().await.unwrap().unwrap();
    assert_eq!(old.kind, "daily.generate");
    for kind in ["daily.fallback", "daily.publish"] {
        sqlx::query("INSERT INTO jobs(id,kind,payload,run_at,dedupe_key) VALUES($1,$2,$3,$4,$5)")
            .bind(Uuid::now_v7())
            .bind(kind)
            .bind(json!({"date":target}))
            .bind(target.midnight().assume_utc())
            .bind(format!("{kind}:{target}"))
            .execute(&f.pool)
            .await
            .unwrap();
    }

    let pack = f.state.content.as_ref().unwrap();
    let level = &pack.levels["signal-01"];
    let source = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../packages/content/levels/signal");
    let board = |file: &str| {
        serde_json::from_slice::<Value>(&std::fs::read(source.join(file)).unwrap()).unwrap()
    };
    let mut body = json!({"levelSpec":level.spec,"texts":{"en":f.state.texts[&cogore_content::Locale::En].levels["signal-01"]},"referenceBoard":board(&level.spec.reference.board),"naiveBoard":board(&level.spec.naive.board),"referenceCheckpoints":[],"naiveCheckpoints":[]});
    let correct = body.clone();
    body["naiveBoard"] = body["referenceBoard"].clone();
    assert_status(
        f.request("PUT", &route, Some(&admin))
            .json(&body)
            .send()
            .await
            .unwrap(),
        400,
    )
    .await;
    let saved = assert_status(
        f.request("PUT", &route, Some(&admin))
            .json(&correct)
            .send()
            .await
            .unwrap(),
        200,
    )
    .await;
    assert_eq!(saved["source"], "manual");
    assert_eq!(saved["status"], "validated");
    assert!(saved["generation"]["par"]["costUsdMonth"].as_f64().unwrap() > 0.);
    let old_result = worker.dispatch(&old).await;
    assert!(matches!(
        worker.finish(&old, old_result).await,
        Err(cogore_worker::JobError::LeaseLost)
    ));
    assert_eq!(
        sqlx::query_scalar::<_, Value>(
            "SELECT gen_meta->'revision' FROM daily_levels WHERE date=$1"
        )
        .bind(target)
        .fetch_one(&f.pool)
        .await
        .unwrap(),
        saved["generation"]["revision"]
    );
    assert_eq!(sqlx::query_scalar::<_,i64>("SELECT count(*) FROM jobs WHERE kind IN ('daily.fallback','daily.publish') AND status='pending'").fetch_one(&f.pool).await.unwrap(),2);
    worker.run_once().await.unwrap();
    let row = sqlx::query("SELECT n,status,gen_meta FROM daily_levels WHERE date=$1")
        .bind(target)
        .fetch_one(&f.pool)
        .await
        .unwrap();
    assert_eq!(row.get::<String, _>("status"), "ready");
    let meta: Value = row.get("gen_meta");
    let url = meta["packUrls"]["og"].as_str().unwrap();
    assert!(url.ends_with(".png"));
    assert_status(
        f.request("POST", &format!("{route}/approve"), Some(&admin))
            .send()
            .await
            .unwrap(),
        200,
    )
    .await;
    f.clock.advance(86400);
    worker.schedule_daily().await.unwrap();
    for _ in 0..3 {
        worker.run_once().await.unwrap();
    }
    let status: String = sqlx::query_scalar("SELECT status FROM daily_levels WHERE date=$1")
        .bind(target)
        .fetch_one(&f.pool)
        .await
        .unwrap();
    assert_eq!(status, "published");
    let public = assert_status(
        f.request("GET", "/v1/daily/today", None)
            .send()
            .await
            .unwrap(),
        200,
    )
    .await;
    assert_eq!(public["n"], row.get::<i32, _>("n"));
    assert!(public.get("referenceBoard").is_none());
    assert_eq!(
        sqlx::query_scalar::<_, i64>("SELECT count(*) FROM audit_log WHERE kind LIKE 'daily.%'")
            .fetch_one(&f.pool)
            .await
            .unwrap(),
        3
    );
    // Remove only the immutable objects made by this isolated test.
    use object_store::ObjectStoreExt;
    let store = cogore_common::storage::public(&f.state.config)
        .unwrap()
        .unwrap();
    for value in meta["packUrls"].as_object().unwrap().values() {
        let key = value
            .as_str()
            .unwrap()
            .strip_prefix(&format!(
                "{}/",
                f.state.config.public_cdn_url.trim_end_matches('/')
            ))
            .unwrap();
        store
            .delete(&object_store::path::Path::from(key))
            .await
            .unwrap();
    }
    f.close().await;
}
#[tokio::test]
async fn feedback_filters_contact_text_and_missing_provider_goes_to_review() {
    let f = Fixture::new().await;
    let cookie = f.signin("feedback@example.com").await;
    for text in [
        "The button has no effect.",
        "Contact feedback@example.com for a test.",
    ] {
        let result = assert_status(
            f.request("POST", "/v1/feedback", Some(&cookie))
                .json(&json!({"kind":"bug","text":text,"context":{}}))
                .send()
                .await
                .unwrap(),
            201,
        )
        .await;
        let worker =
            cogore_worker::Worker::new(f.pool.clone(), f.clock.clone(), &f.state.config).unwrap();
        worker.run_once().await.unwrap();
        let value: Value = sqlx::query_scalar("SELECT triage FROM feedback WHERE id::text=$1")
            .bind(result["id"].as_str())
            .fetch_one(&f.pool)
            .await
            .unwrap();
        assert_eq!(value["needsReview"], true);
        assert_eq!(value["reason"], "provider_unavailable");
        assert_eq!(value["redacted"], text.contains('@'));
    }
    assert_eq!(
        sqlx::query_scalar::<_, i64>("SELECT count(*) FROM llm_calls")
            .fetch_one(&f.pool)
            .await
            .unwrap(),
        0
    );
    f.close().await;
}

#[tokio::test]
async fn feedback_uses_typed_local_jev_and_reviews_missing_confidence() {
    let (f, provider, server) = setup().await;
    for mode in [0, 3] {
        provider.mode.store(mode, Ordering::SeqCst);
        let result=assert_status(f.request("POST","/v1/feedback",None).json(&json!({"kind":"bug","text":"The Run button has no effect. Contact private@example.test.","context":{"privateNote":"never send context"}})).send().await.unwrap(),201).await;
        let worker =
            cogore_worker::Worker::new(f.pool.clone(), f.clock.clone(), &f.state.config).unwrap();
        worker.run_once().await.unwrap();
        let row = sqlx::query("SELECT triage,status FROM feedback WHERE id::text=$1")
            .bind(result["id"].as_str())
            .fetch_one(&f.pool)
            .await
            .unwrap();
        assert_eq!(
            row.get::<String, _>("status"),
            if mode == 3 { "review" } else { "triaged" }
        );
        let triage: Value = row.get("triage");
        assert_eq!(triage["decisions"]["answers"]["kind"]["choice"], "bug");
        assert_eq!(triage["redacted"], true);
    }
    let calls = provider.calls.lock().await;
    assert_eq!(calls.len(), 2);
    assert!(
        !serde_json::to_string(&*calls)
            .unwrap()
            .contains("privateNote")
    );
    assert!(
        !serde_json::to_string(&*calls)
            .unwrap()
            .contains("private@example.test")
    );
    drop(calls);
    server.abort();
    f.close().await;
}

#[tokio::test]
async fn moderation_review_cannot_overwrite_a_newer_profile_and_hide_and_mute_are_scoped() {
    let f = Fixture::new().await;
    let user = f.signin("moderated@example.com").await;
    let admin = admin_cookie(&f).await;
    let before = assert_status(
        f.request("GET", "/v1/me", Some(&user))
            .send()
            .await
            .unwrap(),
        200,
    )
    .await;
    assert_status(
        f.request("GET", "/v1/admin/moderation", None)
            .send()
            .await
            .unwrap(),
        401,
    )
    .await;
    assert_status(
        f.request("GET", "/v1/admin/moderation?cursor=bad", Some(&admin))
            .send()
            .await
            .unwrap(),
        400,
    )
    .await;
    assert_status(
        f.request("PATCH", "/v1/me", Some(&user))
            .json(&json!({"displayName":"A private name"}))
            .send()
            .await
            .unwrap(),
        409,
    )
    .await;
    let flags = assert_status(
        f.request("GET", "/v1/admin/moderation", Some(&admin))
            .send()
            .await
            .unwrap(),
        200,
    )
    .await;
    let flag = flags["items"][0]["id"].as_str().unwrap();
    assert_status(
        f.request("PATCH", "/v1/me", Some(&user))
            .json(&json!({"handle":"new-current-handle","publicProfile":true}))
            .send()
            .await
            .unwrap(),
        200,
    )
    .await;
    assert_status(
        f.request(
            "POST",
            &format!("/v1/admin/moderation/{flag}/resolve"),
            Some(&admin),
        )
        .json(&json!({"action":"allow","reason":"An old review."}))
        .send()
        .await
        .unwrap(),
        400,
    )
    .await;
    assert_eq!(
        assert_status(
            f.request("GET", "/v1/me", Some(&user))
                .send()
                .await
                .unwrap(),
            200
        )
        .await["handle"],
        "new-current-handle"
    );
    for action in ["mute", "hide"] {
        let report=assert_status(f.request("POST","/v1/reports",Some(&admin)).json(&json!({"subjectKind":"profile","subjectId":before["id"],"reason":"Check the profile."})).send().await.unwrap(),201).await;
        let route = format!(
            "/v1/admin/moderation/{}/resolve",
            report["id"].as_str().unwrap()
        );
        assert_status(
            f.request("POST", &route, Some(&user))
                .json(&json!({"action":action,"reason":"Not an admin."}))
                .send()
                .await
                .unwrap(),
            403,
        )
        .await;
        assert_status(
            f.request("POST", &route, Some(&admin))
                .json(&json!({"action":action,"reason":"Reviewed locally."}))
                .send()
                .await
                .unwrap(),
            200,
        )
        .await;
    }
    let row = sqlx::query("SELECT public_profile,muted_until FROM users WHERE id::text=$1")
        .bind(before["id"].as_str())
        .fetch_one(&f.pool)
        .await
        .unwrap();
    assert!(!row.get::<bool, _>("public_profile"));
    assert_eq!(
        row.get::<time::OffsetDateTime, _>("muted_until"),
        f.clock.now() + time::Duration::days(1)
    );
    assert_status(f.request("POST","/v1/reports",Some(&admin)).json(&json!({"subjectKind":"profile","subjectId":before["id"],"reason":"Cannot see private profile."})).send().await.unwrap(),404).await;
    // A mute preserves account access. Room chat will enforce the mute on send.
    assert_status(
        f.request("GET", "/v1/me", Some(&user))
            .send()
            .await
            .unwrap(),
        200,
    )
    .await;
    f.close().await;
}
#[tokio::test]
async fn report_visibility_and_hide_cover_rooms_messages_and_shared_levels() {
    let f = Fixture::new().await;
    let owner = f.signin("report-owner@example.com").await;
    let outsider = f.signin("report-outsider@example.com").await;
    let admin = admin_cookie(&f).await;
    let user = assert_status(
        f.request("GET", "/v1/me", Some(&owner))
            .send()
            .await
            .unwrap(),
        200,
    )
    .await;
    let user = Uuid::parse_str(user["id"].as_str().unwrap()).unwrap();
    let board = "ReviewBoard1";
    let room = "ReviewRoom01";
    let level = "ReviewLevel1";
    let message = Uuid::now_v7();
    sqlx::query("INSERT INTO boards(id,owner_id,title,kind,updated_at) VALUES($1,$2,'Review board','room',$3)").bind(board).bind(user).bind(f.clock.now()).execute(&f.pool).await.unwrap();
    sqlx::query("INSERT INTO rooms(id,owner_id,board_id,title,invite_code,created_at) VALUES($1,$2,$3,'Review room','private-fixture-invite',$4)").bind(room).bind(user).bind(board).bind(f.clock.now()).execute(&f.pool).await.unwrap();
    sqlx::query("INSERT INTO room_members(room_id,user_id,role) VALUES($1,$2,'owner')")
        .bind(room)
        .bind(user)
        .execute(&f.pool)
        .await
        .unwrap();
    sqlx::query("INSERT INTO room_messages(id,room_id,user_id,text,status,created_at) VALUES($1,$2,$3,'Review this message.','ok',$4)").bind(message).bind(room).bind(user).bind(f.clock.now()).execute(&f.pool).await.unwrap();
    sqlx::query("INSERT INTO user_levels(id,owner_id,review_token_hash,spec,texts,reference_board,naive_board,status,created_at) VALUES($1,$2,$3,'{}',$4,'{}','{}','pending',$5)").bind(level).bind(user).bind(vec![9u8;32]).bind(json!({"en":{"title":"Review level","brief":"Private draft."}})).bind(f.clock.now()).execute(&f.pool).await.unwrap();
    for (kind, target, field, text) in [
        ("room", room.to_string(), "title", "Review room"),
        (
            "chat_message",
            message.to_string(),
            "text",
            "Review this message.",
        ),
        ("user_level", level.to_string(), "title", "Review level"),
    ] {
        let body = json!({"subjectKind":kind,"subjectId":target,"reason":"Review this item."});
        assert_status(
            f.request("POST", "/v1/reports", Some(&outsider))
                .json(&body)
                .send()
                .await
                .unwrap(),
            404,
        )
        .await;
        let report = assert_status(
            f.request("POST", "/v1/reports", Some(&owner))
                .json(&body)
                .send()
                .await
                .unwrap(),
            201,
        )
        .await;
        let queue = assert_status(
            f.request("GET", "/v1/admin/moderation", Some(&admin))
                .send()
                .await
                .unwrap(),
            200,
        )
        .await;
        let saved = queue["items"]
            .as_array()
            .unwrap()
            .iter()
            .find(|flag| flag["id"] == report["id"])
            .unwrap();
        assert_eq!(saved["details"][field], text);
        assert_status(
            f.request(
                "POST",
                &format!(
                    "/v1/admin/moderation/{}/resolve",
                    report["id"].as_str().unwrap()
                ),
                Some(&admin),
            )
            .json(&json!({"action":"hide","reason":"Reviewed locally."}))
            .send()
            .await
            .unwrap(),
            200,
        )
        .await;
    }
    assert!(
        sqlx::query_scalar::<_, bool>("SELECT closed_at IS NOT NULL FROM rooms WHERE id=$1")
            .bind(room)
            .fetch_one(&f.pool)
            .await
            .unwrap()
    );
    assert_eq!(
        sqlx::query_scalar::<_, String>("SELECT status FROM room_messages WHERE id=$1")
            .bind(message)
            .fetch_one(&f.pool)
            .await
            .unwrap(),
        "hidden"
    );
    assert_eq!(
        sqlx::query_scalar::<_, String>("SELECT status FROM user_levels WHERE id=$1")
            .bind(level)
            .fetch_one(&f.pool)
            .await
            .unwrap(),
        "rejected"
    );
    f.close().await;
}

#[tokio::test]
async fn daily_admin_waiting_for_date_lock_cannot_change_an_open_day() {
    let f = Fixture::new().await;
    let admin = admin_cookie(&f).await;
    let target = f.clock.now().date() + time::Duration::days(1);
    let mut lock = f.pool.begin().await.unwrap();
    sqlx::query("SELECT pg_advisory_xact_lock(81734,$1)")
        .bind(target.to_julian_day())
        .execute(&mut *lock)
        .await
        .unwrap();
    let request = f.request(
        "POST",
        &format!("/v1/admin/daily/{target}/regenerate"),
        Some(&admin),
    );
    let pending = tokio::spawn(async move { request.send().await.unwrap() });
    tokio::time::timeout(std::time::Duration::from_secs(5), async {
        loop {
            let waiting: bool = sqlx::query_scalar("SELECT EXISTS(SELECT 1 FROM pg_locks WHERE locktype='advisory' AND database=(SELECT oid FROM pg_database WHERE datname=current_database()) AND classid=81734 AND NOT granted)").fetch_one(&f.pool).await.unwrap();
            if waiting { break; }
            tokio::time::sleep(std::time::Duration::from_millis(10)).await;
        }
    }).await.unwrap();
    f.clock
        .advance(target.midnight().assume_utc().unix_timestamp() + 1 - f.clock.unix_seconds());
    lock.commit().await.unwrap();
    assert_status(pending.await.unwrap(), 400).await;
    let count: i64 = sqlx::query_scalar("SELECT count(*) FROM daily_levels WHERE date=$1")
        .bind(target)
        .fetch_one(&f.pool)
        .await
        .unwrap();
    assert_eq!(count, 0);
    f.close().await;
}
