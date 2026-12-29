//! Real local HTTP, PostgreSQL, and Redis tests for the provider adapters.
use axum::{
    Json, Router,
    extract::State,
    http::{HeaderMap, StatusCode},
    response::IntoResponse,
    routing::post,
};
use cogore_common::clock::{Clock, ManualClock};
use cogore_llm::{
    ChatClient, ChatRequest, Error, JevClient, Ledger, Transport, chat::TokenPrices, jev,
};
use serde_json::{Value, json};
use std::{
    collections::{BTreeMap, VecDeque},
    sync::Arc,
    time::Duration,
};
use tokio::sync::Mutex;
use uuid::Uuid;

#[derive(Clone)]
struct Reply {
    status: u16,
    body: Value,
    delay: Duration,
    retry_after: Option<&'static str>,
}
#[derive(Default)]
struct ServerState {
    replies: VecDeque<Reply>,
    requests: Vec<(HeaderMap, Value)>,
}
async fn provider(
    State(state): State<Arc<Mutex<ServerState>>>,
    headers: HeaderMap,
    Json(body): Json<Value>,
) -> impl IntoResponse {
    if body.get("response_format").is_some()
        && (!body["model"].is_string()
            || body.as_object().unwrap().keys().any(|key| {
                !["model", "messages", "max_tokens", "response_format"].contains(&key.as_str())
            }))
    {
        return (
            StatusCode::BAD_REQUEST,
            HeaderMap::new(),
            Json(json!({"error":"Unknown compatible-host request field"})),
        );
    }
    let reply = {
        let mut state = state.lock().await;
        if let Some(questions) = body.get("questions").and_then(Value::as_object) {
            for question in questions.values() {
                if question["type"] == "noul" {
                    assert!(!question.get("criteria").is_some_and(Value::is_null));
                }
            }
        }
        state.requests.push((headers, body));
        state
            .replies
            .pop_front()
            .expect("No fixture response remains")
    };
    tokio::time::sleep(reply.delay).await;
    let mut headers = HeaderMap::new();
    if let Some(delay) = reply.retry_after {
        headers.insert("retry-after", delay.parse().unwrap());
    }
    (
        StatusCode::from_u16(reply.status).unwrap(),
        headers,
        Json(reply.body),
    )
}
struct Fixture {
    pool: sqlx::PgPool,
    admin: sqlx::PgPool,
    database: String,
    redis: cogore_common::redis_conn::Redis,
    clock: Arc<ManualClock>,
    state: Arc<Mutex<ServerState>>,
    server: tokio::task::JoinHandle<()>,
    url: String,
}
impl Fixture {
    async fn new() -> Self {
        let url = std::env::var("TEST_DATABASE_URL").unwrap_or_else(|_| {
            "postgres://cogore:local-development-only@127.0.0.1:55432/cogore".into()
        });
        let admin = cogore_db::connect(&url)
            .await
            .expect("Real PostgreSQL is required");
        let database = format!("cogore_llm_test_{}", Uuid::now_v7().simple());
        sqlx::query(sqlx::AssertSqlSafe(format!("CREATE DATABASE {database}")))
            .execute(&admin)
            .await
            .unwrap();
        let pool = cogore_db::connect(&format!("{}/{}", url.rsplit_once('/').unwrap().0, database))
            .await
            .unwrap();
        cogore_db::migrate(&pool).await.unwrap();
        let redis = cogore_common::redis_conn::Redis::connect(
            redis::Client::open(
                std::env::var("TEST_REDIS_URL")
                    .unwrap_or_else(|_| "redis://127.0.0.1:56379".into()),
            )
            .unwrap(),
        )
        .await
        .expect("Real Redis is required");
        let clock = Arc::new(ManualClock::new(1_791_000_000));
        let state = Arc::new(Mutex::new(ServerState::default()));
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let url = format!("http://{}", listener.local_addr().unwrap());
        let app = Router::new()
            .route("/v1/chat/completions", post(provider))
            .route("/api/alpha/decisions", post(provider))
            .route("/v1/systemone", post(provider))
            .with_state(state.clone());
        let server = tokio::spawn(async move { axum::serve(listener, app).await.unwrap() });
        Self {
            pool,
            admin,
            database,
            redis,
            clock,
            state,
            server,
            url,
        }
    }
    fn transport(&self, budget: f64) -> Transport {
        Transport::new(
            "fixture-key-never-use-outside-local-tests".into(),
            Ledger::new(
                self.pool.clone(),
                self.redis.clone(),
                self.database.clone(),
                self.clock.clone(),
                budget,
            )
            .unwrap(),
        )
        .unwrap()
    }
    fn chat(&self, budget: f64) -> ChatClient {
        ChatClient::new(
            self.transport(budget),
            &format!("{}/v1", self.url),
            vec!["fixture/model".into(), "fixture/fallback".into()],
            TokenPrices {
                input: 1.,
                output: 1.,
            },
        )
        .unwrap()
    }
    fn jev(&self, path: &str) -> JevClient {
        JevClient::new(
            self.transport(5.),
            &format!("{}{}", self.url, path),
            "typesafe/jev-1.13".into(),
            1.,
        )
        .unwrap()
    }
    async fn replies(&self, replies: Vec<Reply>) {
        self.state.lock().await.replies.extend(replies)
    }
    async fn close(self) {
        self.server.abort();
        self.pool.close().await;
        sqlx::query(sqlx::AssertSqlSafe(format!(
            "DROP DATABASE {} WITH (FORCE)",
            self.database
        )))
        .execute(&self.admin)
        .await
        .unwrap();
        self.admin.close().await;
    }
}
fn request() -> ChatRequest<'static> {
    ChatRequest {
        purpose: "hint",
        schema_name: "CoachHint",
        schema: json!({"type":"object","properties":{"hint":{"type":"string","maxLength":220}},"required":["hint"],"additionalProperties":false}),
        instructions: "Give one short hint. Do not give a full solution.",
        input: json!({"level":"signal-01","parts":{"svc.api.node":1},"hintTiers":[]}),
        max_output_tokens: 100,
    }
}
fn chat_reply(content: Value) -> Reply {
    Reply {
        status: 200,
        body: json!({"model":"fixture/fallback","choices":[{"finish_reason":"stop","message":{"content":content.to_string()}}],"usage":{"prompt_tokens":40,"completion_tokens":20,"cost":0.0001}}),
        delay: Duration::ZERO,
        retry_after: None,
    }
}
fn error(status: u16, source: Option<&str>) -> Reply {
    Reply {
        status,
        body: json!({"error":{"code":status,"metadata":{"limit_source":source}}}),
        delay: Duration::ZERO,
        retry_after: Some("0"),
    }
}
fn jev_reply(answers: Value) -> Reply {
    Reply {
        status: 200,
        body: json!({"model":"typesafe/jev-1.13-20260917","answers":answers,"usage":{"input_tokens":123,"output_tokens":14,"cost":0.00002}}),
        delay: Duration::ZERO,
        retry_after: None,
    }
}

#[tokio::test]
async fn configured_jev_keeps_foreign_keys_separate_and_can_run_without_chat() {
    use cogore_common::config::Config;
    use cogore_llm::configured::Clients;
    use std::collections::BTreeMap;
    let f = Fixture::new().await;
    let base = BTreeMap::from([
        ("APP_ENV".into(), "dev".into()),
        ("REDIS_NAMESPACE".into(), f.database.clone()),
        ("OPENROUTER_BASE_URL".into(), format!("{}/v1", f.url)),
        ("JEV_BASE_URL".into(), f.url.clone()),
        ("JEV_MODEL".into(), "jev-latest".into()),
        ("LLM_MODEL_HINT".into(), "fixture/model".into()),
    ]);
    for (chat_key, jev_key, expected) in [
        (Some("chat-private-fixture"), None, None),
        (
            None,
            Some("jev-private-fixture"),
            Some("Bearer jev-private-fixture"),
        ),
        (
            Some("chat-private-fixture"),
            Some("jev-private-fixture"),
            Some("Bearer jev-private-fixture"),
        ),
    ] {
        let mut values = base.clone();
        if let Some(key) = chat_key {
            values.insert("OPENROUTER_API_KEY".into(), key.into());
        }
        if let Some(key) = jev_key {
            values.insert("JEV_API_KEY".into(), key.into());
        }
        let config = Config::from_values(values).unwrap();
        let clients = Clients::new(&config, f.pool.clone(), f.redis.clone(), f.clock.clone())
            .unwrap()
            .unwrap();
        assert_eq!(clients.hint.is_some(), chat_key.is_some());
        f.replies(vec![jev_reply(json!({"ready":{"type":"noul","noul":0.9}}))])
            .await;
        clients
            .jev
            .as_ref()
            .unwrap()
            .decide(
                json!({"ready":true}),
                BTreeMap::from([(
                    "ready".into(),
                    jev::Question::Noul {
                        instructions: "Is it ready?".into(),
                        criteria: None,
                    },
                )]),
            )
            .await
            .unwrap();
        let state = f.state.lock().await;
        let headers = &state.requests.last().unwrap().0;
        assert_eq!(
            headers.get("authorization").and_then(|v| v.to_str().ok()),
            expected
        );
        drop(state);
        if let Some(chat) = clients.hint {
            f.replies(vec![chat_reply(json!({"hint":"Check the queue."}))])
                .await;
            let _: Value = chat.complete(request()).await.unwrap();
            let state = f.state.lock().await;
            assert_eq!(
                state.requests.last().unwrap().0["authorization"],
                "Bearer chat-private-fixture"
            );
        }
    }
    let config = Config::from_values(BTreeMap::from([("APP_ENV".into(), "dev".into())])).unwrap();
    assert!(!Clients::jev_enabled(&config).unwrap());
    assert!(
        Clients::new(&config, f.pool.clone(), f.redis.clone(), f.clock.clone())
            .unwrap()
            .is_none()
    );
    f.close().await;
}

#[tokio::test]
async fn strict_chat_headers_fallbacks_retries_and_costs() {
    let f = Fixture::new().await;
    f.replies(vec![
        error(429, None),
        error(503, None),
        error(502, None),
        chat_reply(json!({"hint":"Look at the database wait time."})),
    ])
    .await;
    let result: Value = f.chat(5.).complete(request()).await.unwrap();
    assert_eq!(result["hint"], "Look at the database wait time.");
    let state = f.state.lock().await;
    assert_eq!(state.requests.len(), 4);
    for (headers, body) in &state.requests {
        assert_eq!(
            headers["authorization"],
            "Bearer fixture-key-never-use-outside-local-tests"
        );
        assert_eq!(headers["http-referer"], "https://cogore.com");
        assert_eq!(headers["x-title"], "Cogore");
        assert_eq!(body["model"], "fixture/model");
        assert!(body.get("models").is_none());
        assert_eq!(body["response_format"]["json_schema"]["strict"], true);
        assert!(body.get("provider").is_none());
    }
    drop(state);
    let counts: (i64, i64, i64) = sqlx::query_as(
        "SELECT count(*),count(*) FILTER(WHERE ok),sum(input_tokens)::bigint FROM llm_calls",
    )
    .fetch_one(&f.pool)
    .await
    .unwrap();
    assert_eq!(counts, (4, 1, 40));
    let spent: i64 = sqlx::query_scalar("SELECT spent_micro_usd FROM llm_daily_budget")
        .fetch_one(&f.pool)
        .await
        .unwrap();
    assert_eq!(spent, 100);
    let cached: i64 = redis::cmd("GET")
        .arg(format!(
            "{}:llm:budget:{}",
            f.database,
            f.clock.now().date()
        ))
        .query_async(&mut f.redis.clone())
        .await
        .unwrap();
    assert_eq!(cached, 1);
    f.close().await;
}

#[tokio::test]
async fn strict_schema_restores_maps_and_checks_the_original_local_rules() {
    let f = Fixture::new().await;
    f.replies(vec![chat_reply(json!({"labels":[{"key":"en","value":"Cache"}],"note":null})),chat_reply(json!({"labels":[{"key":"en","value":"Cache"},{"key":"en","value":"Again"}],"note":null}))]).await;
    for valid in [true, false] {
        let mut request = request();
        request.schema = json!({"type":"object","properties":{"labels":{"type":"object","additionalProperties":{"type":"string"}},"note":{"type":"string","default":""}},"required":["labels"],"additionalProperties":false});
        let result = f.chat(5.).complete::<Value>(request).await;
        if valid {
            assert_eq!(result.unwrap(), json!({"labels":{"en":"Cache"}}));
        } else {
            assert!(matches!(result, Err(Error::Response)));
        }
    }
    let state = f.state.lock().await;
    let sent = &state.requests[0].1["response_format"]["json_schema"]["schema"];
    assert_eq!(sent["properties"]["labels"]["type"], "array");
    assert_eq!(sent["required"], json!(["labels", "note"]));
    drop(state);
    f.close().await;
}

#[tokio::test]
async fn strict_schema_restores_fixed_fields_with_dynamic_settings_over_http() {
    let f = Fixture::new().await;
    let valid = json!({"props":{"fields":{"region":"eu-central"},
        "entries":[{"key":"replicas","value":2},{"key":"fields","value":3}]}});
    let mut collision = valid.clone();
    collision["props"]["entries"] = json!([{"key":"region","value":2}]);
    let mut invalid_region = valid.clone();
    invalid_region["props"]["fields"]["region"] = json!("unknown-region");
    f.replies(vec![
        chat_reply(valid),
        chat_reply(collision),
        chat_reply(invalid_region),
    ])
    .await;
    for accepted in [true, false, false] {
        let mut request = request();
        request.schema = json!({"type":"object","properties":{
            "props":{"type":"object","properties":{
                "region":{"type":"string","enum":["eu-central","us-east"]}},
                "required":["region"],"additionalProperties":{"type":"integer","minimum":1}}
        },"required":["props"],"additionalProperties":false});
        let result = f.chat(5.).complete::<Value>(request).await;
        if accepted {
            assert_eq!(
                result.unwrap(),
                json!({"props":{
                "region":"eu-central","replicas":2,"fields":3}})
            );
        } else {
            assert!(matches!(result, Err(Error::Response)));
        }
    }
    let state = f.state.lock().await;
    assert_eq!(state.requests.len(), 3);
    for (_, body) in &state.requests {
        let schema = &body["response_format"]["json_schema"]["schema"];
        let props = &schema["properties"]["props"];
        assert_eq!(props["required"], json!(["fields", "entries"]));
        assert_eq!(props["additionalProperties"], false);
        assert_eq!(props["properties"]["fields"]["additionalProperties"], false);
        assert_eq!(props["properties"]["entries"]["type"], "array");
        assert_eq!(
            props["properties"]["entries"]["items"]["additionalProperties"],
            false
        );
    }
    drop(state);
    let calls: (i64, i64) =
        sqlx::query_as("SELECT count(*), count(*) FILTER(WHERE ok) FROM llm_calls")
            .fetch_one(&f.pool)
            .await
            .unwrap();
    assert_eq!(calls, (3, 1));
    f.close().await;
}

#[tokio::test]
async fn unexpanded_jev_templates_send_no_request_and_make_no_cost_reservation() {
    let f = Fixture::new().await;
    for name in ["level_concepts", "failed_run_concept"] {
        assert!(matches!(
            f.jev("/v1/systemone")
                .decide(
                    json!({"brief":"A local fixture."}),
                    jev::task(name).unwrap().questions
                )
                .await,
            Err(Error::Request)
        ));
    }
    assert!(f.state.lock().await.requests.is_empty());
    let count: i64 = sqlx::query_scalar("SELECT count(*) FROM llm_calls")
        .fetch_one(&f.pool)
        .await
        .unwrap();
    assert_eq!(count, 0);
    f.close().await;
}

#[tokio::test]
async fn rejected_schema_and_refusal_fail_but_missing_usage_reserves_full_cost() {
    let f = Fixture::new().await;
    let mut refusal = chat_reply(json!({"hint":"No"}));
    refusal.body["choices"][0]["message"]["refusal"] = json!("Refused");
    let mut no_usage = chat_reply(json!({"hint":"No"}));
    no_usage.body.as_object_mut().unwrap().remove("usage");
    f.replies(vec![
        chat_reply(json!({"hint":"x".repeat(221)})),
        chat_reply(json!({"hint":"valid","extra":1})),
        refusal,
        no_usage,
    ])
    .await;
    for _ in 0..3 {
        assert!(matches!(
            f.chat(5.).complete::<Value>(request()).await,
            Err(Error::Response)
        ))
    }
    assert_eq!(
        f.chat(5.).complete::<Value>(request()).await.unwrap(),
        json!({"hint":"No"})
    );
    let (ok, count): (i64, i64) = sqlx::query_as(
        "SELECT count(*) FILTER(WHERE ok),count(*) FROM llm_calls WHERE completed_at IS NOT NULL",
    )
    .fetch_one(&f.pool)
    .await
    .unwrap();
    assert_eq!((ok, count), (1, 4));
    let unknown: i64 =
        sqlx::query_scalar("SELECT count(*) FROM llm_calls WHERE input_tokens=0 AND cost_usd>0")
            .fetch_one(&f.pool)
            .await
            .unwrap();
    assert_eq!(unknown, 1);
    let mut unsafe_request = request();
    unsafe_request.schema = json!({"$ref":"file:///etc/passwd"});
    assert!(matches!(
        f.chat(5.).complete::<Value>(unsafe_request).await,
        Err(Error::Schema)
    ));
    assert_eq!(f.state.lock().await.requests.len(), 4);
    f.close().await;
}

#[tokio::test]
async fn jev_both_endpoints_optional_confidence_and_payment_limits() {
    let f = Fixture::new().await;
    let answers = json!({"similarity":{"type":"choice","choice":"different","probabilities":{"same":0.0,"related":0.0,"different":1.0}}});
    f.replies(vec![
        error(402, Some("openrouter_in_flight_budget")),
        jev_reply(answers.clone()),
        jev_reply(answers),
        error(402, Some("credits")),
    ])
    .await;
    let questions = jev::task("daily_duplicate").unwrap().questions;
    let result = f
        .jev("/api/alpha/decisions")
        .decide(json!({"candidate":"A","previous":"B"}), questions.clone())
        .await
        .unwrap();
    assert!(result.needs_review());
    assert_eq!(jev::gate("daily_duplicate", &result), jev::Gate::Pass);
    f.jev("/v1/systemone")
        .decide(json!(["A", "B"]), questions.clone())
        .await
        .unwrap();
    assert!(matches!(
        f.jev("/v1/systemone").decide(json!({}), questions).await,
        Err(Error::Provider(402))
    ));
    assert_eq!(f.state.lock().await.requests.len(), 4);
    f.close().await;
}

#[tokio::test]
async fn exhausted_in_flight_budget_is_transient_but_credit_failure_is_not() {
    let f = Fixture::new().await;
    f.replies(vec![error(402, Some("openrouter_in_flight_budget")); 4])
        .await;
    let result = f
        .jev("/v1/systemone")
        .decide(
            json!({"ready":true}),
            BTreeMap::from([(
                "ready".into(),
                jev::Question::Noul {
                    instructions: "Is it ready?".into(),
                    criteria: None,
                },
            )]),
        )
        .await;
    assert!(matches!(result, Err(Error::InFlightBudget)));
    assert!(Error::InFlightBudget.is_transient());
    assert!(!Error::Provider(402).is_transient());
    assert_eq!(f.state.lock().await.requests.len(), 4);
    f.close().await;
}

#[tokio::test]
async fn long_retry_after_is_returned_to_the_job_without_an_early_second_call() {
    let f = Fixture::new().await;
    let mut reply = error(429, None);
    reply.retry_after = Some("600");
    f.replies(vec![reply]).await;
    let error = f.chat(5.).complete::<Value>(request()).await.unwrap_err();
    assert!(error.is_transient());
    assert_eq!(error.retry_after_seconds(), 600);
    assert_eq!(f.state.lock().await.requests.len(), 1);
    f.close().await;
}

#[tokio::test]
async fn jev_rejects_wrong_types_labels_ranges_and_score_legends() {
    let f = Fixture::new().await;
    let question = jev::task("level_difficulty").unwrap().questions;
    f.replies(vec![jev_reply(json!({"difficulty":{"type":"noul","noul":0.9}})),jev_reply(json!({"difficulty":{"type":"score","score":1.0,"legend":{"0":"wrong"},"probabilities":{"0":1.0},"confidence":0.8}})),jev_reply(json!({"difficulty":{"type":"noul","noul":1.1}}))]).await;
    for _ in 0..3 {
        assert!(matches!(
            f.jev("/v1/systemone")
                .decide(json!({}), question.clone())
                .await,
            Err(Error::Response)
        ))
    }
    f.close().await;
}

#[tokio::test]
async fn durable_budget_blocks_parallel_calls_and_survives_redis_loss() {
    let f = Fixture::new().await;
    let mut delayed = chat_reply(json!({"hint":"Check the queue."}));
    delayed.delay = Duration::from_millis(250);
    delayed.body["usage"]["cost"] = json!(0.005);
    f.replies(vec![delayed, chat_reply(json!({"hint":"A new UTC day."}))])
        .await;
    let client = f.chat(0.008);
    let (one, two) = tokio::join!(
        client.complete::<Value>(request()),
        client.complete::<Value>(request())
    );
    assert_eq!([&one, &two].iter().filter(|r| r.is_ok()).count(), 1);
    assert_eq!(
        [&one, &two]
            .iter()
            .filter(|r| matches!(r, Err(Error::Budget)))
            .count(),
        1
    );
    let _: i64 = redis::cmd("DEL")
        .arg(format!(
            "{}:llm:budget:{}",
            f.database,
            f.clock.now().date()
        ))
        .query_async(&mut f.redis.clone())
        .await
        .unwrap();
    assert!(matches!(
        client.complete::<Value>(request()).await,
        Err(Error::Budget)
    ));
    assert_eq!(f.state.lock().await.requests.len(), 1);
    f.clock.advance(86_400);
    client.complete::<Value>(request()).await.unwrap();
    f.close().await;
}

#[tokio::test]
async fn process_loss_keeps_the_unsettled_reservation() {
    let f = Fixture::new().await;
    let mut delayed = chat_reply(json!({"hint":"Not returned."}));
    delayed.delay = Duration::from_secs(5);
    f.replies(vec![delayed]).await;
    let client = f.chat(0.008);
    let task_client = client.clone();
    let pending = tokio::spawn(async move { task_client.complete::<Value>(request()).await });
    for _ in 0..100 {
        if !f.state.lock().await.requests.is_empty() {
            break;
        }
        tokio::time::sleep(Duration::from_millis(10)).await;
    }
    assert_eq!(f.state.lock().await.requests.len(), 1);
    pending.abort();
    let _ = pending.await;
    assert!(matches!(
        client.complete::<Value>(request()).await,
        Err(Error::Budget)
    ));
    let unsettled: i64 =
        sqlx::query_scalar("SELECT count(*) FROM llm_calls WHERE completed_at IS NULL")
            .fetch_one(&f.pool)
            .await
            .unwrap();
    assert_eq!(unsettled, 1);
    f.close().await;
}

#[tokio::test]
async fn optional_usage_cost_uses_exact_token_prices_or_the_full_reservation() {
    let f = Fixture::new().await;
    let fixture: Value =
        serde_json::from_slice(include_bytes!("fixtures/self-hosted-decisions.json")).unwrap();
    let mut usage120 = fixture.clone();
    usage120["usage"]["input_tokens"] = json!(120);
    let mut no_usage = fixture.clone();
    no_usage.as_object_mut().unwrap().remove("usage");
    let mut chat = chat_reply(json!({"hint":"Try one change."}));
    chat.body["usage"].as_object_mut().unwrap().remove("cost");
    f.replies(vec![
        Reply {
            status: 200,
            body: fixture,
            delay: Duration::ZERO,
            retry_after: None,
        },
        Reply {
            status: 200,
            body: usage120,
            delay: Duration::ZERO,
            retry_after: None,
        },
        Reply {
            status: 200,
            body: no_usage,
            delay: Duration::ZERO,
            retry_after: None,
        },
        chat,
    ])
    .await;
    let jev = JevClient::new(
        f.transport(5.),
        &format!("{}/v1/systemone", f.url),
        "jev-latest".into(),
        0.042,
    )
    .unwrap();
    let questions:cogore_llm::Questions=serde_json::from_value(json!({"urgent":{"type":"noul","instructions":"Does this need an immediate response?","criteria":null}})).unwrap();
    for _ in 0..3 {
        assert_eq!(
            jev.decide(json!("A production service is down."), questions.clone())
                .await
                .unwrap()
                .noul("urgent"),
            Some(0.95)
        );
    }
    assert!(f.chat(5.).complete::<Value>(request()).await.is_ok());
    let rows: Vec<(i64, String, i64, bool)> = sqlx::query_as(
        "SELECT input_tokens,cost_usd::text,reservation_micro_usd,ok FROM llm_calls ORDER BY id",
    )
    .fetch_all(&f.pool)
    .await
    .unwrap();
    assert_eq!(rows.len(), 4);
    assert!(rows.iter().all(|row| row.3));
    assert_eq!(rows[0].1.parse::<f64>().unwrap(), 42. * 0.042 / 1_000_000.);
    assert_eq!(rows[1].1.parse::<f64>().unwrap(), 120. * 0.042 / 1_000_000.);
    assert_eq!(
        rows[2].1.parse::<f64>().unwrap(),
        rows[2].2 as f64 / 1_000_000.
    );
    assert_eq!(rows[3].1.parse::<f64>().unwrap(), 60. / 1_000_000.);
    f.close().await;
}
