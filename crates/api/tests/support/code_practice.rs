//! Code practice over real HTTP, Postgres, Redis and the worker. The model is a
//! local fixture server. No paid call is made.
use super::*;

#[derive(Default)]
struct Provider {
    calls: Mutex<Vec<Value>>,
}

/// Reads the schema of the request and gives a valid reply for it.
async fn chat(State(state): State<Arc<Provider>>, Json(body): Json<Value>) -> Json<Value> {
    state.calls.lock().await.push(body.clone());
    let format = &body["response_format"]["json_schema"];
    let output = if format["name"] == "code_debrief" {
        json!({"questions":[
            "In src/locker.rs, why does Locker own the slot state?",
            "Walk through two drivers who open the same slot at once.",
            "What changes in your design when pickup codes expire?"]})
    } else {
        let properties = &format["schema"]["properties"];
        let rubric: Vec<Value> = properties["rubric"]["items"]["properties"]["id"]["enum"]
            .as_array()
            .unwrap()
            .iter()
            .map(|id| json!({"id":id,"score":3,"note":"Clear and tested."}))
            .collect();
        let debrief: Vec<Value> = properties["debrief"]["items"]["properties"]["id"]["enum"]
            .as_array()
            .unwrap()
            .iter()
            .map(|id| json!({"id":id,"note":"You named the race."}))
            .collect();
        json!({"verdict":"at","summary":"A sound model with one gap.","rubric":rubric,"strengths":["Small types."],"improvements":["Add a race test."],"debrief":debrief})
    };
    Json(json!({
        "model":"deepseek/deepseek-v4.1-flash",
        "choices":[{"finish_reason":"stop","message":{"content":output.to_string()}}],
        "usage":{"prompt_tokens":2000,"completion_tokens":200,"cost":0.0002}
    }))
}

async fn setup() -> (Fixture, Arc<Provider>, JoinHandle<()>) {
    let provider = Arc::new(Provider::default());
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let url = format!("http://{}", listener.local_addr().unwrap());
    let app = Router::new()
        .route("/v1/chat/completions", post(chat))
        .with_state(provider.clone());
    let server = tokio::spawn(async move { axum::serve(listener, app).await.unwrap() });
    let f = Fixture::with_config(vec![
        ("OPENROUTER_API_KEY".into(), "fixture-only-key".into()),
        ("OPENROUTER_BASE_URL".into(), format!("{url}/v1")),
    ])
    .await;
    (f, provider, server)
}

const PROBLEM: &str = "parcel-locker";

fn files() -> Value {
    json!([
        {"path":"src/locker.rs","content":"// Owner: ana@example.test\npub struct Locker { slots: Vec<Slot> }\n"},
        {"path":"Cargo.lock","content":"[[package]]\n"},
        {"path":"target/debug/build.rs","content":"fn main() {}\n"}
    ])
}

async fn run_jobs(f: &Fixture) {
    let worker =
        cogore_worker::Worker::new(f.pool.clone(), f.clock.clone(), &f.state.config).unwrap();
    let mut runs = 0;
    while worker.run_once().await.unwrap() {
        runs += 1;
        assert!(runs < 20, "the jobs did not finish");
    }
}

async fn create(f: &Fixture, cookie: Option<&str>, guest: Option<&str>) -> Response {
    let mut request = f.request("POST", "/v1/code/sessions", cookie);
    if let Some(guest) = guest {
        request = request.header("X-Cogore-Guest", guest);
    }
    request
        .json(&json!({"problemId":PROBLEM,"level":"senior","language":"Rust"}))
        .send()
        .await
        .unwrap()
}

/// The upload command: no cookie, no Origin, no CSRF header.
async fn upload(f: &Fixture, session: &Value, body: Value) -> Response {
    f.client
        .post(format!(
            "{}/v1/code/sessions/{}/bundle",
            f.base,
            session["sessionId"].as_str().unwrap()
        ))
        .bearer_auth(session["uploadToken"].as_str().unwrap())
        .json(&body)
        .send()
        .await
        .unwrap()
}

async fn read(f: &Fixture, session: &Value, cookie: Option<&str>, guest: Option<&str>) -> Response {
    let mut request = f.request(
        "GET",
        &format!(
            "/v1/code/sessions/{}",
            session["sessionId"].as_str().unwrap()
        ),
        cookie,
    );
    if let Some(guest) = guest {
        request = request.header("X-Cogore-Guest", guest);
    }
    request.send().await.unwrap()
}

#[tokio::test]
async fn code_practice_runs_two_cached_calls_and_deletes_on_request() {
    let (f, provider, server) = setup().await;
    let cookie = f.signin("coder@example.test").await;
    // The browser routes keep the CSRF rule.
    assert_status(
        f.client
            .post(format!("{}/v1/code/sessions", f.base))
            .header("Cookie", &cookie)
            .json(&json!({"problemId":PROBLEM,"level":"senior","language":"Rust"}))
            .send()
            .await
            .unwrap(),
        403,
    )
    .await;
    let mut wrong = json!({"problemId":"no-such-problem","level":"senior","language":"Rust"});
    assert_status(
        f.request("POST", "/v1/code/sessions", Some(&cookie))
            .json(&wrong)
            .send()
            .await
            .unwrap(),
        400,
    )
    .await;
    wrong = json!({"problemId":PROBLEM,"level":"lead","language":"Rust"});
    assert_status(
        f.request("POST", "/v1/code/sessions", Some(&cookie))
            .json(&wrong)
            .send()
            .await
            .unwrap(),
        400,
    )
    .await;
    let session = assert_status(create(&f, Some(&cookie), None).await, 201).await;
    let token = session["uploadToken"].as_str().unwrap();
    assert_eq!(token.len(), 43);
    let id: Uuid = session["sessionId"].as_str().unwrap().parse().unwrap();
    let stored: Vec<u8> =
        sqlx::query_scalar("SELECT upload_token_hash FROM code_sessions WHERE id=$1")
            .bind(id)
            .fetch_one(&f.pool)
            .await
            .unwrap();
    assert_ne!(stored, token.as_bytes());

    let open = assert_status(read(&f, &session, Some(&cookie), None).await, 200).await;
    assert_eq!(
        open,
        json!({"status":"open","problemId":PROBLEM,"level":"senior","language":"Rust"})
    );
    // Consent, the token and the filter are checked before storage.
    let refused = assert_status(
        upload(&f, &session, json!({"files":files(),"consent":false})).await,
        400,
    )
    .await;
    assert!(refused["detail"].as_str().unwrap().contains("consent"));
    let mut forged = session.clone();
    forged["uploadToken"] = json!(cogore_auth::crypto::token().unwrap());
    assert_status(
        upload(&f, &forged, json!({"files":files(),"consent":true})).await,
        401,
    )
    .await;
    let nothing = assert_status(
        upload(
            &f,
            &session,
            json!({"files":[{"path":"Cargo.lock","content":"x"}],"consent":true}),
        )
        .await,
        400,
    )
    .await;
    assert!(
        nothing["detail"]
            .as_str()
            .unwrap()
            .contains("No source files")
    );
    let notes = "n".repeat(2001);
    assert_status(
        upload(
            &f,
            &session,
            json!({"files":files(),"notes":notes,"consent":true}),
        )
        .await,
        400,
    )
    .await;
    assert_eq!(provider.calls.lock().await.len(), 0);

    let received = assert_status(
        upload(
            &f,
            &session,
            json!({"files":files(),"notes":"One lock per locker.","consent":true}),
        )
        .await,
        200,
    )
    .await;
    assert_eq!(received["status"], "received");
    let bundle: Value = sqlx::query_scalar("SELECT bundle FROM code_sessions WHERE id=$1")
        .bind(id)
        .fetch_one(&f.pool)
        .await
        .unwrap();
    assert_eq!(bundle["files"].as_array().unwrap().len(), 1);
    assert_eq!(bundle["skipped"], 2);
    assert_eq!(bundle["redacted"], true);
    assert!(!bundle.to_string().contains("ana@example.test"));
    // The token works once.
    assert_status(
        upload(&f, &session, json!({"files":files(),"consent":true})).await,
        400,
    )
    .await;

    run_jobs(&f).await;
    let debrief = assert_status(read(&f, &session, Some(&cookie), None).await, 200).await;
    assert_eq!(debrief["status"], "debrief");
    let questions = debrief["debrief"].as_array().unwrap();
    assert_eq!(questions.len(), 3);
    assert_eq!(questions[0]["id"], "q1");
    let path = format!("/v1/code/sessions/{id}/debrief");
    assert_status(
        f.request("POST", &path, Some(&cookie))
            .json(&json!({"answers":[{"id":"q1","answer":"A lock."}]}))
            .send()
            .await
            .unwrap(),
        400,
    )
    .await;
    let grading = assert_status(
        f.request("POST", &path, Some(&cookie))
            .json(&json!({"answers":[
                {"id":"q1","answer":"One lock per slot."},
                {"id":"q2","answer":"Only one wins. Mail me at ana@example.test."},
                {"id":"q3","answer":"A clock in the hold."}]}))
            .send()
            .await
            .unwrap(),
        200,
    )
    .await;
    assert_eq!(grading["status"], "grading");
    run_jobs(&f).await;
    let done = assert_status(read(&f, &session, Some(&cookie), None).await, 200).await;
    assert_eq!(done["status"], "done");
    let feedback = &done["feedback"];
    assert_eq!(feedback["verdict"], "at");
    assert_eq!(
        feedback["rubric"].as_array().unwrap().len(),
        cogore_llm::code_review::problem(PROBLEM)
            .unwrap()
            .spec
            .rubric
            .len()
    );
    assert_eq!(feedback["debrief"].as_array().unwrap().len(), 3);

    // Two calls; the second starts with the same bytes as the first.
    let calls = provider.calls.lock().await.clone();
    assert_eq!(calls.len(), 2);
    assert_eq!(calls[0]["max_tokens"], 400);
    assert_eq!(calls[1]["max_tokens"], 1500);
    assert_eq!(calls[0]["model"], "deepseek/deepseek-v4.1-flash");
    let shared =
        |call: &Value| serde_json::to_string(&call["messages"].as_array().unwrap()[..2]).unwrap();
    assert_eq!(shared(&calls[0]), shared(&calls[1]));
    assert!(
        calls[0]["messages"][2]["content"]
            .as_str()
            .unwrap()
            .starts_with("TASK: debrief")
    );
    let task = calls[1]["messages"][2]["content"].as_str().unwrap();
    assert!(task.starts_with("TASK: grade"));
    assert!(!task.contains("ana@example.test"));
    assert!(
        !calls
            .iter()
            .any(|call| call.to_string().contains("coder@example.test"))
    );
    let costs = sqlx::query("SELECT purpose,budget_purpose,ok FROM llm_calls WHERE code_session_id=$1 ORDER BY created_at")
        .bind(id)
        .fetch_all(&f.pool)
        .await
        .unwrap();
    assert_eq!(costs.len(), 2);
    assert_eq!(costs[0].get::<String, _>("purpose"), "code_review.debrief");
    assert_eq!(costs[1].get::<String, _>("purpose"), "code_review.grade");
    assert!(costs.iter().all(|row| row.get::<bool, _>("ok")
        && row.get::<Option<String>, _>("budget_purpose").as_deref() == Some("code_review")));
    let spent: i64 = sqlx::query_scalar(
        "SELECT spent_slice_micro_usd FROM llm_purpose_budget WHERE purpose='code_review'",
    )
    .fetch_one(&f.pool)
    .await
    .unwrap();
    assert!((400..=402).contains(&spent), "{spent}");

    // Another account cannot see or delete it.
    let other = f.signin("other-coder@example.test").await;
    assert_status(read(&f, &session, Some(&other), None).await, 404).await;
    assert_status(
        f.request("DELETE", &format!("/v1/code/sessions/{id}"), Some(&other))
            .send()
            .await
            .unwrap(),
        404,
    )
    .await;
    // Withdraw consent: the session goes at once, and the cost rows lose the link.
    assert_status(
        f.request("DELETE", &format!("/v1/code/sessions/{id}"), Some(&cookie))
            .send()
            .await
            .unwrap(),
        204,
    )
    .await;
    assert_status(read(&f, &session, Some(&cookie), None).await, 404).await;
    let linked: i64 =
        sqlx::query_scalar("SELECT count(*) FROM llm_calls WHERE code_session_id IS NOT NULL")
            .fetch_one(&f.pool)
            .await
            .unwrap();
    assert_eq!(linked, 0);
    server.abort();
    f.close().await;
}

#[tokio::test]
async fn guests_limits_budget_expiry_and_provider_failures_end_in_self_review() {
    let (f, provider, server) = setup().await;
    let guest = Uuid::now_v7().to_string();
    assert_status(create(&f, None, None).await, 401).await;
    let session = assert_status(create(&f, None, Some(&guest)).await, 201).await;
    assert_status(read(&f, &session, None, None).await, 401).await;
    assert_status(
        read(&f, &session, None, Some(&Uuid::now_v7().to_string())).await,
        404,
    )
    .await;
    assert_eq!(
        assert_status(read(&f, &session, None, Some(&guest)).await, 200).await["status"],
        "open"
    );
    let received = assert_status(
        upload(&f, &session, json!({"files":files(),"consent":true})).await,
        200,
    )
    .await;
    assert_eq!(received["status"], "received");
    // One graded session per guest IP per day.
    let second = assert_status(create(&f, None, Some(&guest)).await, 201).await;
    assert_status(
        upload(&f, &second, json!({"files":files(),"consent":true})).await,
        429,
    )
    .await;
    let limited = assert_status(read(&f, &second, None, Some(&guest)).await, 200).await;
    assert_eq!(limited["status"], "failed");
    assert_eq!(limited["error"], "limit");

    // A used up slice stops the worker call before any request.
    sqlx::query("INSERT INTO llm_daily_budget(date) VALUES($1) ON CONFLICT DO NOTHING")
        .bind(f.clock.now().date())
        .execute(&f.pool)
        .await
        .unwrap();
    sqlx::query("INSERT INTO llm_purpose_budget(date,purpose,spent_slice_micro_usd) VALUES($1,'code_review',1000000) ON CONFLICT(date,purpose) DO UPDATE SET spent_slice_micro_usd=1000000")
        .bind(f.clock.now().date())
        .execute(&f.pool)
        .await
        .unwrap();
    run_jobs(&f).await;
    let budget = assert_status(read(&f, &session, None, Some(&guest)).await, 200).await;
    assert_eq!(budget["status"], "failed");
    assert_eq!(budget["error"], "budget");
    assert_eq!(provider.calls.lock().await.len(), 0);
    // New sessions are refused while the slice is used up.
    let cookie = f.signin("late@example.test").await;
    assert_status(create(&f, Some(&cookie), None).await, 503).await;

    // The next day the slice is open again. An upload after 24 hours is refused.
    f.clock.advance(86_400);
    let late = assert_status(create(&f, Some(&cookie), None).await, 201).await;
    f.clock.advance(86_400 + 1);
    assert_eq!(
        assert_status(read(&f, &late, Some(&cookie), None).await, 200).await["status"],
        "expired"
    );
    let expired = assert_status(
        upload(&f, &late, json!({"files":files(),"consent":true})).await,
        400,
    )
    .await;
    assert!(expired["detail"].as_str().unwrap().contains("expired"));

    // A body over 300 KB is refused before the handler.
    let fresh = assert_status(create(&f, Some(&cookie), None).await, 201).await;
    let big = json!({"files":[{"path":"a.rs","content":"x".repeat(310 * 1024)}],"consent":true});
    assert_status(upload(&f, &fresh, big).await, 413).await;
    let large =
        json!({"files":[{"path":"a.rs","content":"let a = 1;\n".repeat(19_000)}],"consent":true});
    let detail = assert_status(upload(&f, &fresh, large).await, 400).await;
    assert!(detail["detail"].as_str().unwrap().contains("200 KB"));

    // Review work that the worker does not end in 30 minutes reads as failed.
    let received = assert_status(
        upload(&f, &fresh, json!({"files":files(),"consent":true})).await,
        200,
    )
    .await;
    assert_eq!(received["status"], "received");
    f.clock.advance(31 * 60);
    let stale = assert_status(read(&f, &fresh, Some(&cookie), None).await, 200).await;
    assert_eq!(stale["status"], "failed");
    assert_eq!(stale["error"], "provider");

    // The retention job deletes sessions 30 days after they start.
    f.clock.advance(31 * 86_400);
    let worker =
        cogore_worker::Worker::new(f.pool.clone(), f.clock.clone(), &f.state.config).unwrap();
    worker.schedule_privacy_retention().await.unwrap();
    run_jobs(&f).await;
    let left: i64 = sqlx::query_scalar("SELECT count(*) FROM code_sessions")
        .fetch_one(&f.pool)
        .await
        .unwrap();
    assert_eq!(left, 0);
    server.abort();
    f.close().await;
}
