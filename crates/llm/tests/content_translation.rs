//! Real local HTTP, PostgreSQL, and Redis tests for the provider adapters.
use axum::{
    Json, Router,
    extract::State,
    http::{HeaderMap, StatusCode},
    response::IntoResponse,
    routing::post,
};
use cogore_common::clock::ManualClock;
use cogore_llm::{ChatClient, Error, JevClient, Ledger, Transport, chat::TokenPrices, jev};
use serde_json::{Value, json};
use std::{collections::VecDeque, sync::Arc, time::Duration};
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

use cogore_content::{LevelSpec, LevelText, Locale};
use cogore_llm::content_translation::{self, TranslationError, TranslationInput};
use std::collections::BTreeMap;
fn source(id: &str) -> (LevelSpec, LevelText) {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../packages/content");
    (
        serde_json::from_slice(
            &std::fs::read(root.join(format!("levels/signal/{id}.json"))).unwrap(),
        )
        .unwrap(),
        serde_json::from_slice(
            &std::fs::read(root.join(format!("text/en/levels/signal/{id}.json"))).unwrap(),
        )
        .unwrap(),
    )
}
fn terms() -> BTreeMap<String, String> {
    BTreeMap::from([("cache".into(), "cache".into())])
}
fn decisions(pass: bool) -> Value {
    let task = jev::task(content_translation::QA_TASK).unwrap();
    let mut answers = serde_json::Map::new();
    for (key, question) in task.questions {
        let value = match question {
            jev::Question::Noul { .. } => json!({"type":"noul","noul":if pass {0.99} else {0.1}}),
            jev::Question::Score { criteria, .. } => {
                let legend: BTreeMap<_, _> = criteria
                    .iter()
                    .enumerate()
                    .map(|(i, label)| (i.to_string(), label))
                    .collect();
                let probabilities: BTreeMap<_, _> = criteria
                    .iter()
                    .enumerate()
                    .map(|(i, _)| {
                        (
                            i.to_string(),
                            if i + 1 == criteria.len() { 1.0 } else { 0.0 },
                        )
                    })
                    .collect();
                json!({"type":"score","score":criteria.len()-1,"confidence":0.99,"legend":legend,"probabilities":probabilities})
            }
            _ => panic!("unexpected translation question"),
        };
        answers.insert(key, value);
    }
    Value::Object(answers)
}
#[derive(schemars::JsonSchema)]
#[serde(deny_unknown_fields)]
struct BatchSchema {
    #[allow(dead_code)]
    texts: BTreeMap<String, LevelText>,
}
fn translation(texts: Value) -> Reply {
    let schema = cogore_llm::schema::StrictSchema::new(
        serde_json::to_value(schemars::schema_for!(BatchSchema)).unwrap(),
    )
    .unwrap();
    chat_reply(schema.prepare(json!({"texts":texts})).unwrap())
}

#[tokio::test]
async fn only_failed_texts_retry_and_every_paid_call_has_a_cost_record() {
    let f = Fixture::new().await;
    let (a, mut at) = source("signal-01");
    at.hints[0] = "Keep {count} of {count}.".into();
    let (b, bt) = source("signal-02");
    let mut fr_a = at.clone();
    fr_a.title = "Ce serveur chauffe".into();
    fr_a.hints[0] = "Garder {count} sur {count}.".into();
    let mut fr_b = bt.clone();
    fr_b.title = "Deux travailleurs".into();
    f.replies(vec![
        translation(json!({a.id.clone():fr_a,b.id.clone():fr_b})),
        jev_reply(decisions(true)),
        jev_reply(decisions(false)),
        translation(json!({b.id.clone():fr_b})),
        jev_reply(decisions(true)),
    ])
    .await;
    let result = content_translation::translate_batch(
        &f.chat(5.),
        &f.jev("/api/alpha/decisions"),
        Locale::Fr,
        &terms(),
        &[
            TranslationInput {
                level: &a,
                english: &at,
            },
            TranslationInput {
                level: &b,
                english: &bt,
            },
        ],
    )
    .await
    .unwrap();
    assert_eq!(result.accepted.len(), 2);
    assert!(result.review.is_empty());
    let accepted = &result.accepted[&a.id];
    assert!(
        content_translation::proof_matches(
            &a,
            &at,
            Locale::Fr,
            &terms(),
            &accepted.text,
            &accepted.proof
        )
        .unwrap()
    );
    let mut changed = at.clone();
    changed.title = "A changed source".into();
    assert!(
        !content_translation::proof_matches(
            &a,
            &changed,
            Locale::Fr,
            &terms(),
            &accepted.text,
            &accepted.proof
        )
        .unwrap()
    );
    let mut glossary = terms();
    glossary.insert("cache".into(), "mémoire cache".into());
    assert!(
        !content_translation::proof_matches(
            &a,
            &at,
            Locale::Fr,
            &glossary,
            &accepted.text,
            &accepted.proof
        )
        .unwrap()
    );
    let mut proof = accepted.proof.clone();
    proof.task_hash = "old".into();
    assert!(
        !content_translation::proof_matches(&a, &at, Locale::Fr, &terms(), &accepted.text, &proof)
            .unwrap()
    );
    let requests = f.state.lock().await.requests.clone();
    assert_eq!(requests.len(), 5);
    assert_eq!(
        requests[1].1["state"]["placeholder_counts"],
        json!({
            "source":{"/hints/0":{"count":2}},
            "translation":{"/hints/0":{"count":2}},
        })
    );
    let retry: Value =
        serde_json::from_str(requests[3].1["messages"][1]["content"].as_str().unwrap()).unwrap();
    assert_eq!(
        retry["source_en"]
            .as_object()
            .unwrap()
            .keys()
            .collect::<Vec<_>>(),
        vec![&b.id]
    );
    assert!(
        retry["previousFailures"][&b.id]
            .as_str()
            .unwrap()
            .contains("quality gate")
    );
    for (_, request) in &requests {
        assert!(request.to_string().find("referenceBoard").is_none());
    }
    let rows: (i64, i64) =
        sqlx::query_as("SELECT count(*),sum(cost_usd * 1000000)::bigint FROM llm_calls")
            .fetch_one(&f.pool)
            .await
            .unwrap();
    assert_eq!(rows, (5, 260));
    let spent: i64 = sqlx::query_scalar("SELECT spent_micro_usd FROM llm_daily_budget")
        .fetch_one(&f.pool)
        .await
        .unwrap();
    assert_eq!(spent, 260);
    f.close().await;
}

#[tokio::test]
async fn invalid_structure_retries_once_then_stays_in_review_without_qa() {
    let f = Fixture::new().await;
    let (level, mut english) = source("signal-01");
    english.hints[0] = "Keep {p99} below {p99}.".into();
    let mut invalid = english.clone();
    invalid.hints[0] = "Garder {p99}.".into();
    f.replies(vec![
        translation(json!({level.id.clone():invalid})),
        translation(json!({level.id.clone():invalid})),
    ])
    .await;
    let result = content_translation::translate_batch(
        &f.chat(5.),
        &f.jev("/api/alpha/decisions"),
        Locale::Fr,
        &terms(),
        &[TranslationInput {
            level: &level,
            english: &english,
        }],
    )
    .await
    .unwrap();
    assert!(result.accepted.is_empty());
    assert_eq!(result.review[&level.id].attempts, 2);
    assert_eq!(f.state.lock().await.requests.len(), 2);
    f.close().await;
}

#[tokio::test]
async fn payment_and_budget_stops_do_not_start_another_translation() {
    let f = Fixture::new().await;
    let (level, english) = source("signal-01");
    f.replies(vec![error(402, None)]).await;
    let inputs = [TranslationInput {
        level: &level,
        english: &english,
    }];
    let error = content_translation::translate_batch(
        &f.chat(5.),
        &f.jev("/api/alpha/decisions"),
        Locale::Fr,
        &terms(),
        &inputs,
    )
    .await
    .unwrap_err();
    assert!(matches!(
        error,
        TranslationError::Provider(Error::Provider(402))
    ));
    assert_eq!(f.state.lock().await.requests.len(), 1);
    let error = content_translation::translate_batch(
        &f.chat(0.000001),
        &f.jev("/api/alpha/decisions"),
        Locale::Fr,
        &terms(),
        &inputs,
    )
    .await
    .unwrap_err();
    assert!(matches!(error, TranslationError::Provider(Error::Budget)));
    assert_eq!(f.state.lock().await.requests.len(), 1);
    f.close().await;
}

#[tokio::test]
async fn batch_bounds_fail_before_network_and_qa_payment_stop_is_final() {
    let f = Fixture::new().await;
    let (level, english) = source("signal-01");
    let chat = f.chat(5.);
    let jev = f.jev("/api/alpha/decisions");
    for length in [0, 21] {
        let inputs: Vec<_> = (0..length)
            .map(|_| TranslationInput {
                level: &level,
                english: &english,
            })
            .collect();
        assert!(matches!(
            content_translation::translate_batch(&chat, &jev, Locale::Fr, &terms(), &inputs).await,
            Err(TranslationError::Input(_))
        ));
    }
    assert!(f.state.lock().await.requests.is_empty());
    f.replies(vec![
        translation(json!({level.id.clone():english})),
        error(402, None),
    ])
    .await;
    let result = content_translation::translate_batch(
        &chat,
        &jev,
        Locale::Fr,
        &terms(),
        &[TranslationInput {
            level: &level,
            english: &english,
        }],
    )
    .await;
    assert!(matches!(
        result,
        Err(TranslationError::Provider(Error::Provider(402)))
    ));
    assert_eq!(f.state.lock().await.requests.len(), 2);
    f.close().await;
}

#[tokio::test]
async fn a_provider_job_delay_returns_without_an_early_retry() {
    let f = Fixture::new().await;
    let (level, english) = source("signal-01");
    let mut reply = error(503, None);
    reply.retry_after = Some("181");
    f.replies(vec![reply]).await;
    let result = content_translation::translate_batch(
        &f.chat(5.),
        &f.jev("/api/alpha/decisions"),
        Locale::Fr,
        &terms(),
        &[TranslationInput {
            level: &level,
            english: &english,
        }],
    )
    .await;
    assert!(matches!(
        result,
        Err(TranslationError::Provider(Error::RetryLater(181)))
    ));
    assert_eq!(f.state.lock().await.requests.len(), 1);
    f.close().await;
}

#[tokio::test]
async fn second_attempts_are_singletons_and_do_not_repeat_a_pass() {
    let f = Fixture::new().await;
    let (a, at) = source("signal-01");
    let (b, bt) = source("signal-02");
    let (c, ct) = source("signal-03");
    let mut invalid = ct.clone();
    invalid.hints[0] = "x".repeat(141);
    f.replies(vec![
        translation(json!({a.id.clone():at,b.id.clone():bt,c.id.clone():invalid})),
        jev_reply(decisions(true)),
        jev_reply(decisions(false)),
        translation(json!({b.id.clone():bt})),
        jev_reply(decisions(true)),
        chat_reply(json!({"texts":[]})),
    ])
    .await;
    let result = content_translation::translate_batch(
        &f.chat(5.),
        &f.jev("/v1/systemone"),
        Locale::Fr,
        &terms(),
        &[
            TranslationInput {
                level: &a,
                english: &at,
            },
            TranslationInput {
                level: &b,
                english: &bt,
            },
            TranslationInput {
                level: &c,
                english: &ct,
            },
        ],
    )
    .await
    .unwrap();
    assert_eq!(result.accepted.keys().collect::<Vec<_>>(), [&a.id, &b.id]);
    assert_eq!(result.review[&c.id].attempts, 2);
    let requests = f.state.lock().await.requests.clone();
    assert_eq!(requests.len(), 6);
    for (index, id) in [(3, &b.id), (5, &c.id)] {
        let input: Value = serde_json::from_str(
            requests[index].1["messages"][1]["content"]
                .as_str()
                .unwrap(),
        )
        .unwrap();
        assert_eq!(
            input["source_en"]
                .as_object()
                .unwrap()
                .keys()
                .collect::<Vec<_>>(),
            [id]
        );
        assert_eq!(
            input["previousFailures"]
                .as_object()
                .unwrap()
                .keys()
                .collect::<Vec<_>>(),
            [id]
        );
        assert_eq!(input["output_shape_example"]["texts"][0]["key"], *id);
    }
    f.close().await;
}

#[tokio::test]
async fn malformed_batch_and_singleton_do_not_steal_other_ids_second_attempts() {
    let f = Fixture::new().await;
    let (a, at) = source("signal-01");
    let (b, bt) = source("signal-02");
    let (c, ct) = source("signal-03");
    f.replies(vec![
        chat_reply(json!({"texts":"invalid"})),
        chat_reply(json!({"texts":"invalid"})),
        translation(json!({b.id.clone():bt})),
        jev_reply(decisions(true)),
        translation(json!({c.id.clone():ct})),
        jev_reply(decisions(true)),
    ])
    .await;
    let result = content_translation::translate_batch(
        &f.chat(5.),
        &f.jev("/v1/systemone"),
        Locale::Fr,
        &terms(),
        &[
            TranslationInput {
                level: &a,
                english: &at,
            },
            TranslationInput {
                level: &b,
                english: &bt,
            },
            TranslationInput {
                level: &c,
                english: &ct,
            },
        ],
    )
    .await
    .unwrap();
    assert_eq!(result.accepted.keys().collect::<Vec<_>>(), [&b.id, &c.id]);
    assert_eq!(result.review[&a.id].attempts, 2);
    let requests = f.state.lock().await.requests.clone();
    assert_eq!(requests.len(), 6);
    let sizes: Vec<_> = requests
        .iter()
        .filter(|(_, r)| r.get("messages").is_some())
        .map(|(_, r)| {
            serde_json::from_str::<Value>(r["messages"][1]["content"].as_str().unwrap())
                    .unwrap()["source_en"]
                    .as_object()
                    .unwrap()
                    .len()
        })
        .collect();
    assert_eq!(sizes, [3, 1, 1, 1]);
    f.close().await;
}
