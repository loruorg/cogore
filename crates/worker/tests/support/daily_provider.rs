use super::*;
use axum::{Json, Router, extract::State, http::StatusCode, routing::post};
use std::sync::atomic::{AtomicUsize, Ordering};

struct Provider {
    candidate: Candidate,
    generation_calls: AtomicUsize,
    quality_calls: AtomicUsize,
    translation_calls: AtomicUsize,
    translation_status: AtomicUsize,
    qa_status: AtomicUsize,
    qa_calls: AtomicUsize,
    qa_reject_remaining: AtomicUsize,
    fail_quality: bool,
    duplicate_mode: AtomicUsize,
    duplicates: tokio::sync::Mutex<Vec<Value>>,
    quality_plan: tokio::sync::Mutex<std::collections::VecDeque<u16>>,
    quality_retry_after: AtomicUsize,
    prompts: tokio::sync::Mutex<Vec<Value>>,
}
#[derive(schemars::JsonSchema)]
#[serde(deny_unknown_fields)]
struct TranslationBatchSchema {
    #[allow(dead_code)]
    texts: std::collections::BTreeMap<String, LevelText>,
}
async fn chat(
    State(state): State<Arc<Provider>>,
    Json(body): Json<Value>,
) -> (StatusCode, Json<Value>) {
    assert!(body.get("provider").is_none());
    assert!(body.get("models").is_none());
    assert_eq!(body["response_format"]["json_schema"]["strict"], true);
    let input: Value =
        serde_json::from_str(body["messages"][1]["content"].as_str().unwrap()).unwrap();
    let output = if body["response_format"]["json_schema"]["name"] == "DailyLevel" {
        let count = state.generation_calls.fetch_add(1, Ordering::SeqCst);
        assert_eq!(input["examples"].as_array().unwrap().len(), 3);
        state.prompts.lock().await.push(input.clone());
        if count > 0 && state.fail_quality {
            assert!(!input["failures"].as_array().unwrap().is_empty())
        }
        let mut candidate = state.candidate.clone();
        candidate.level.world = serde_json::from_value(input["slot"]["world"].clone()).unwrap();
        candidate.level.level_type =
            serde_json::from_value(input["slot"]["levelType"].clone()).unwrap();
        candidate.level.difficulty = input["slot"]["difficulty"].as_u64().unwrap() as u8;
        cogore_llm::schema::StrictSchema::new(
            serde_json::to_value(schemars::schema_for!(Candidate)).unwrap(),
        )
        .unwrap()
        .prepare(json!(candidate))
        .unwrap()
    } else {
        state.translation_calls.fetch_add(1, Ordering::SeqCst);
        let status = state.translation_status.load(Ordering::SeqCst);
        if status != 0 {
            return (
                StatusCode::from_u16(status as u16).unwrap(),
                Json(json!({"error":"Credits exhausted"})),
            );
        }
        assert_eq!(input["glossary_terms"].as_object().unwrap().len(), 40);
        assert!(input["glossary_terms"].is_object());
        // Deterministic fixture text checks the pipeline contract, not translation quality.
        cogore_llm::schema::StrictSchema::new(
            serde_json::to_value(schemars::schema_for!(TranslationBatchSchema)).unwrap(),
        )
        .unwrap()
        .prepare(json!({"texts":input["source_en"]}))
        .unwrap()
    };
    (
        StatusCode::OK,
        Json(
            json!({"model":"fixture/local","choices":[{"finish_reason":"stop","message":{"content":output.to_string()}}],"usage":{"prompt_tokens":300,"completion_tokens":150,"cost":0.0001}}),
        ),
    )
}
async fn jev(
    State(state): State<Arc<Provider>>,
    Json(body): Json<Value>,
) -> (StatusCode, axum::http::HeaderMap, Json<Value>) {
    let questions = body["questions"].as_object().unwrap();
    let mut answers = serde_json::Map::new();
    let quality = questions.contains_key("clear");
    let duplicate = questions
        .values()
        .any(|question| question["type"] == "choice");
    if duplicate {
        state.duplicates.lock().await.push(body["state"].clone());
    }
    if quality {
        state.quality_calls.fetch_add(1, Ordering::SeqCst);
    } else if !duplicate {
        state.qa_calls.fetch_add(1, Ordering::SeqCst);
    }
    let plan = if quality {
        state.quality_plan.lock().await.pop_front()
    } else {
        None
    };
    let mut headers = axum::http::HeaderMap::new();
    let delay = state.quality_retry_after.load(Ordering::SeqCst);
    if delay > 0 {
        headers.insert("retry-after", delay.to_string().parse().unwrap());
    }
    let qa_status = state.qa_status.load(Ordering::SeqCst);
    if !quality && !duplicate && qa_status != 0 {
        return (
            StatusCode::from_u16(qa_status as u16).unwrap(),
            headers,
            Json(json!({"error":"Credits exhausted"})),
        );
    }
    if plan == Some(503) {
        return (
            StatusCode::SERVICE_UNAVAILABLE,
            headers.clone(),
            Json(json!({"error":"Temporary local fixture failure"})),
        );
    }
    let reject_qa = !quality
        && !duplicate
        && state
            .qa_reject_remaining
            .try_update(Ordering::SeqCst, Ordering::SeqCst, |value| {
                value.checked_sub(1)
            })
            .is_ok();
    for (key, question) in questions {
        let answer = match question["type"].as_str().unwrap() {
            "noul" => {
                json!({"type":"noul","noul":if (quality&&state.fail_quality)||plan==Some(0)||reject_qa{0.0}else{1.0}})
            }
            "score" => {
                let criteria = question["criteria"].as_array().unwrap();
                let legend: serde_json::Map<String, Value> = criteria
                    .iter()
                    .enumerate()
                    .map(|(i, v)| (i.to_string(), v.clone()))
                    .collect();
                let probabilities: serde_json::Map<String, Value> = criteria
                    .iter()
                    .enumerate()
                    .map(|(i, _)| {
                        (
                            i.to_string(),
                            json!(if i == criteria.len() - 1 { 1.0 } else { 0.0 }),
                        )
                    })
                    .collect();
                json!({"type":"score","score":criteria.len()-1,"legend":legend,"probabilities":probabilities,"confidence":1.0})
            }
            "choice" => {
                let mode = state.duplicate_mode.load(Ordering::SeqCst);
                let choice = if mode == 1 || mode == 3 {
                    "same"
                } else {
                    "different"
                };
                let probabilities: serde_json::Map<String, Value> = question["criteria"]
                    .as_object()
                    .unwrap()
                    .keys()
                    .map(|key| (key.clone(), json!(if key == choice { 1.0 } else { 0.0 })))
                    .collect();
                let mut answer = json!({"type":"choice","choice":choice,"probabilities":probabilities,"confidence":0.9});
                if mode == 2 || mode == 3 {
                    answer.as_object_mut().unwrap().remove("confidence");
                }
                answer
            }
            _ => panic!("Unexpected fixture question"),
        };
        answers.insert(key.clone(), answer);
    }
    (
        StatusCode::OK,
        headers,
        Json(
            json!({"model":"typesafe/fixture","answers":answers,"usage":{"input_tokens":100,"output_tokens":40,"cost":0.000001}}),
        ),
    )
}
async fn setup(
    fail_quality: bool,
) -> (Fixture, Arc<Provider>, tokio::task::JoinHandle<()>, PathBuf) {
    let state = Arc::new(Provider {
        candidate: candidate(&source()),
        generation_calls: AtomicUsize::new(0),
        quality_calls: AtomicUsize::new(0),
        translation_calls: AtomicUsize::new(0),
        translation_status: AtomicUsize::new(0),
        qa_status: AtomicUsize::new(0),
        qa_calls: AtomicUsize::new(0),
        qa_reject_remaining: AtomicUsize::new(0),
        fail_quality,
        duplicate_mode: AtomicUsize::new(0),
        duplicates: tokio::sync::Mutex::new(vec![]),
        quality_plan: tokio::sync::Mutex::new(std::collections::VecDeque::new()),
        quality_retry_after: AtomicUsize::new(0),
        prompts: tokio::sync::Mutex::new(vec![]),
    });
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let url = format!("http://{}", listener.local_addr().unwrap());
    let app = Router::new()
        .route("/v1/chat/completions", post(chat))
        .route("/v1/systemone", post(jev))
        .with_state(state.clone());
    let server = tokio::spawn(async move { axum::serve(listener, app).await.unwrap() });
    let glossary = std::env::temp_dir().join(format!("cogore-glossary-{}.json", Uuid::now_v7()));
    std::fs::copy(
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../packages/i18n/glossary.json"),
        &glossary,
    )
    .unwrap();
    let f = Fixture::with_config(vec![
        ("OPENROUTER_API_KEY".into(), "local-daily-fixture".into()),
        ("OPENROUTER_BASE_URL".into(), format!("{url}/v1")),
        ("JEV_BASE_URL".into(), format!("{url}/v1/systemone")),
        ("LLM_MODEL_GENERATE".into(), "fixture/generate".into()),
        ("LLM_MODEL_TRANSLATE".into(), "fixture/translate".into()),
        ("GLOSSARY_PATH".into(), glossary.to_string_lossy().into()),
    ])
    .await;
    (f, state, server, glossary)
}
#[tokio::test]
async fn generated_daily_uses_native_validation_typed_gates_and_ten_translation_gates() {
    let (f, state, server, glossary) = setup(false).await;
    let date = time::macros::date!(2026 - 10 - 05);
    f.enqueue("daily.generate", date).await;
    f.worker.run_once().await.unwrap();
    let row = sqlx::query("SELECT status,gen_meta FROM daily_levels WHERE date=$1")
        .bind(date)
        .fetch_one(&f.worker.pool)
        .await
        .unwrap();
    assert_eq!(
        row.get::<String, _>("status"),
        "validated",
        "{}",
        row.get::<Value, _>("gen_meta")
    );
    assert!(
        row.get::<Value, _>("gen_meta")["validated"]["mutationsFailed"]
            .as_u64()
            .unwrap()
            >= 6
    );
    f.worker.run_once().await.unwrap();
    let row = sqlx::query("SELECT status,source,gen_meta FROM daily_levels WHERE date=$1")
        .bind(date)
        .fetch_one(&f.worker.pool)
        .await
        .unwrap();
    assert_eq!(row.get::<String, _>("status"), "ready");
    assert_eq!(row.get::<String, _>("source"), "llm");
    assert!(
        row.get::<Value, _>("gen_meta")["reviewLocales"]
            .as_array()
            .unwrap()
            .is_empty()
    );
    assert_eq!(state.generation_calls.load(Ordering::SeqCst), 1);
    assert_eq!(state.quality_calls.load(Ordering::SeqCst), 1);
    assert_eq!(state.translation_calls.load(Ordering::SeqCst), 10);
    assert_eq!(state.qa_calls.load(Ordering::SeqCst), 10);
    let calls: i64 = sqlx::query_scalar("SELECT count(*) FROM llm_calls WHERE ok")
        .fetch_one(&f.worker.pool)
        .await
        .unwrap();
    assert_eq!(calls, 22);
    server.abort();
    std::fs::remove_file(glossary).unwrap();
    f.close().await;
}
#[tokio::test]
async fn quality_rejection_retries_three_times_then_uses_the_real_reserve() {
    let (f, state, server, glossary) = setup(true).await;
    let date = time::macros::date!(2026 - 10 - 05);
    f.enqueue("daily.generate", date).await;
    f.worker.run_once().await.unwrap();
    let status: String = sqlx::query_scalar("SELECT status FROM daily_levels WHERE date=$1")
        .bind(date)
        .fetch_one(&f.worker.pool)
        .await
        .unwrap();
    assert_eq!(status, "failed");
    assert_eq!(state.generation_calls.load(Ordering::SeqCst), 3);
    assert_eq!(state.quality_calls.load(Ordering::SeqCst), 3);
    f.enqueue("daily.fallback", date).await;
    f.worker.run_once().await.unwrap();
    f.worker.run_once().await.unwrap();
    let row = sqlx::query("SELECT status,source FROM daily_levels WHERE date=$1")
        .bind(date)
        .fetch_one(&f.worker.pool)
        .await
        .unwrap();
    assert_eq!(row.get::<String, _>("status"), "ready");
    assert_eq!(row.get::<String, _>("source"), "reserve");
    server.abort();
    std::fs::remove_file(glossary).unwrap();
    f.close().await;
}

#[tokio::test]
async fn translation_retries_once_then_keeps_english_with_a_review_flag() {
    let (f, state, server, glossary) = setup(false).await;
    state.qa_reject_remaining.store(2, Ordering::SeqCst);
    let date = time::macros::date!(2026 - 10 - 05);
    f.enqueue("daily.generate", date).await;
    f.worker.run_once().await.unwrap();
    f.worker.run_once().await.unwrap();
    let row = sqlx::query("SELECT status,texts,gen_meta FROM daily_levels WHERE date=$1")
        .bind(date)
        .fetch_one(&f.worker.pool)
        .await
        .unwrap();
    assert_eq!(row.get::<String, _>("status"), "ready");
    assert_eq!(
        row.get::<Value, _>("gen_meta")["reviewLocales"],
        json!(["fr"])
    );
    let texts: Value = row.get("texts");
    assert_eq!(texts["fr"], texts["en"]);
    assert_eq!(state.translation_calls.load(Ordering::SeqCst), 11);
    assert_eq!(state.qa_calls.load(Ordering::SeqCst), 11);
    server.abort();
    std::fs::remove_file(glossary).unwrap();
    f.close().await;
}

async fn seed_past(f: &Fixture, date: time::Date) {
    let original = candidate(&source());
    for offset in 1..=7 {
        let mut spec = original.level.clone();
        if offset > 5 {
            spec.concepts = vec!["unrelated-fixture-concept".into()];
        }
        let target = date - time::Duration::days(offset);
        let mut text = original.text.clone();
        text.title = format!("Past {offset}");
        text.brief = "A past fixture.".into();
        sqlx::query("INSERT INTO daily_levels(n,date,status,level_spec,texts,gen_meta,source) VALUES($1,$2,'published',$3,$4,$5,'manual')")
            .bind(-offset as i32).bind(target).bind(json!(spec)).bind(json!({"en":text})).bind(json!({"slot":{"theme":format!("past-{offset}")}})).execute(&f.worker.pool).await.unwrap();
    }
}
#[tokio::test]
async fn duplicate_gate_checks_only_five_nearest_past_dailies_before_publication() {
    let (f, state, server, glossary) = setup(false).await;
    let date = time::macros::date!(2026 - 10 - 05);
    seed_past(&f, date).await;
    f.enqueue("daily.generate", date).await;
    f.worker.run_once().await.unwrap();
    f.worker.run_once().await.unwrap();
    let status: String = sqlx::query_scalar("SELECT status FROM daily_levels WHERE date=$1")
        .bind(date)
        .fetch_one(&f.worker.pool)
        .await
        .unwrap();
    assert_eq!(status, "ready");
    let records = state.duplicates.lock().await;
    assert_eq!(records.len(), 5);
    for record in records.iter() {
        assert!(!["Past 6", "Past 7"].contains(&record["previous"]["title"].as_str().unwrap()));
    }
    drop(records);
    assert_eq!(state.generation_calls.load(Ordering::SeqCst), 1);
    server.abort();
    std::fs::remove_file(glossary).unwrap();
    f.close().await;
}
#[tokio::test]
async fn same_or_low_confidence_high_probability_duplicate_keeps_the_reserve_path() {
    for mode in [1, 3] {
        let (f, state, server, glossary) = setup(false).await;
        state.duplicate_mode.store(mode, Ordering::SeqCst);
        let date = time::macros::date!(2026 - 10 - 05);
        seed_past(&f, date).await;
        f.enqueue("daily.generate", date).await;
        f.worker.run_once().await.unwrap();
        assert_eq!(
            sqlx::query_scalar::<_, String>("SELECT status FROM daily_levels WHERE date=$1")
                .bind(date)
                .fetch_one(&f.worker.pool)
                .await
                .unwrap(),
            "failed"
        );
        assert_eq!(state.generation_calls.load(Ordering::SeqCst), 3);
        assert_eq!(state.duplicates.lock().await.len(), 3);
        assert_eq!(state.translation_calls.load(Ordering::SeqCst), 0);
        f.enqueue("daily.fallback", date).await;
        f.worker.run_once().await.unwrap();
        f.worker.run_once().await.unwrap();
        assert_eq!(
            sqlx::query_scalar::<_, String>(
                "SELECT source FROM daily_levels WHERE date=$1 AND status='ready'"
            )
            .bind(date)
            .fetch_one(&f.worker.pool)
            .await
            .unwrap(),
            "reserve"
        );
        server.abort();
        std::fs::remove_file(glossary).unwrap();
        f.close().await;
    }
}

#[tokio::test]
async fn transient_quality_errors_retry_without_spending_completed_attempts() {
    let (f, state, server, glossary) = setup(false).await;
    state
        .quality_plan
        .lock()
        .await
        .extend([0, 503, 503, 503, 503]);
    let date = time::macros::date!(2026 - 10 - 05);
    let job = f.enqueue("daily.generate", date).await;
    f.worker.run_once().await.unwrap();
    let row = sqlx::query("SELECT status,attempts,payload FROM jobs WHERE id=$1")
        .bind(job)
        .fetch_one(&f.worker.pool)
        .await
        .unwrap();
    assert_eq!(row.get::<String, _>("status"), "pending");
    assert_eq!(row.get::<i32, _>("attempts"), 0);
    assert_eq!(row.get::<Value, _>("payload")["generation"]["completed"], 1);
    assert_eq!(
        row.get::<Value, _>("payload")["generation"]["transientRetries"],
        1
    );
    let prompts = state.prompts.lock().await;
    assert!(
        prompts[1]["failures"]
            .as_array()
            .unwrap()
            .iter()
            .any(|v| v.as_str().unwrap().contains("clear 0.000 < 0.700"))
    );
    drop(prompts);
    f.clock.advance(30);
    f.worker.run_once().await.unwrap();
    f.worker.run_once().await.unwrap();
    assert_eq!(
        sqlx::query_scalar::<_, String>("SELECT status FROM daily_levels WHERE date=$1")
            .bind(date)
            .fetch_one(&f.worker.pool)
            .await
            .unwrap(),
        "ready"
    );
    assert_eq!(state.generation_calls.load(Ordering::SeqCst), 3);
    assert_eq!(state.quality_calls.load(Ordering::SeqCst), 6);
    server.abort();
    std::fs::remove_file(glossary).unwrap();
    f.close().await;
}

#[tokio::test]
async fn two_transient_quality_responses_reach_ready_and_two_hour_window_stops_calls() {
    for expired in [false, true] {
        let (f, state, server, glossary) = setup(false).await;
        state
            .quality_plan
            .lock()
            .await
            .extend(if expired { vec![503; 4] } else { vec![503; 2] });
        let date = time::macros::date!(2026 - 10 - 05);
        let job = f.enqueue("daily.generate", date).await;
        f.worker.run_once().await.unwrap();
        if expired {
            f.clock.advance(7201);
            f.worker.run_once().await.unwrap();
            assert_eq!(
                sqlx::query_scalar::<_, String>("SELECT status FROM daily_levels WHERE date=$1")
                    .bind(date)
                    .fetch_one(&f.worker.pool)
                    .await
                    .unwrap(),
                "failed"
            );
            assert_eq!(state.quality_calls.load(Ordering::SeqCst), 4);
            assert_eq!(state.generation_calls.load(Ordering::SeqCst), 1);
        } else {
            f.worker.run_once().await.unwrap();
            assert_eq!(
                sqlx::query_scalar::<_, String>("SELECT status FROM daily_levels WHERE date=$1")
                    .bind(date)
                    .fetch_one(&f.worker.pool)
                    .await
                    .unwrap(),
                "ready"
            );
            assert_eq!(state.quality_calls.load(Ordering::SeqCst), 3);
        }
        assert_eq!(
            sqlx::query_scalar::<_, String>("SELECT status FROM jobs WHERE id=$1")
                .bind(job)
                .fetch_one(&f.worker.pool)
                .await
                .unwrap(),
            "done"
        );
        server.abort();
        std::fs::remove_file(glossary).unwrap();
        f.close().await;
    }
}

#[tokio::test]
async fn low_confidence_different_duplicate_does_not_reject_the_daily() {
    let (f, state, server, glossary) = setup(false).await;
    state.duplicate_mode.store(2, Ordering::SeqCst);
    let date = time::macros::date!(2026 - 10 - 05);
    seed_past(&f, date).await;
    f.enqueue("daily.generate", date).await;
    f.worker.run_once().await.unwrap();
    f.worker.run_once().await.unwrap();
    assert_eq!(
        sqlx::query_scalar::<_, String>("SELECT status FROM daily_levels WHERE date=$1")
            .bind(date)
            .fetch_one(&f.worker.pool)
            .await
            .unwrap(),
        "ready"
    );
    assert_eq!(state.generation_calls.load(Ordering::SeqCst), 1);
    assert_eq!(state.duplicates.lock().await.len(), 5);
    server.abort();
    std::fs::remove_file(glossary).unwrap();
    f.close().await;
}

#[tokio::test]
async fn daily_job_obeys_the_provider_retry_after_before_it_sends_again() {
    let (f, state, server, glossary) = setup(false).await;
    state.quality_plan.lock().await.push_back(503);
    state.quality_retry_after.store(600, Ordering::SeqCst);
    let date = time::macros::date!(2026 - 10 - 05);
    f.enqueue("daily.generate", date).await;
    f.worker.run_once().await.unwrap();
    assert_eq!(state.quality_calls.load(Ordering::SeqCst), 1);
    f.clock.advance(599);
    assert!(!f.worker.run_once().await.unwrap());
    assert_eq!(state.quality_calls.load(Ordering::SeqCst), 1);
    f.clock.advance(1);
    f.worker.run_once().await.unwrap();
    assert_eq!(state.quality_calls.load(Ordering::SeqCst), 2);
    assert_eq!(
        sqlx::query_scalar::<_, String>("SELECT status FROM daily_levels WHERE date=$1")
            .bind(date)
            .fetch_one(&f.worker.pool)
            .await
            .unwrap(),
        "validated"
    );
    server.abort();
    std::fs::remove_file(glossary).unwrap();
    f.close().await;
}

#[tokio::test]
async fn daily_translation_stops_after_chat_or_qa_credit_failure() {
    for qa in [false, true] {
        let (f, state, server, glossary) = setup(false).await;
        let date = time::macros::date!(2026 - 10 - 05);
        f.enqueue("daily.generate", date).await;
        f.worker.run_once().await.unwrap();
        if qa {
            state.qa_status.store(402, Ordering::SeqCst);
        } else {
            state.translation_status.store(402, Ordering::SeqCst);
        }
        f.worker.run_once().await.unwrap();
        let row = sqlx::query("SELECT status,gen_meta,texts FROM daily_levels WHERE date=$1")
            .bind(date)
            .fetch_one(&f.worker.pool)
            .await
            .unwrap();
        assert_eq!(row.get::<String, _>("status"), "ready");
        let meta: Value = row.get("gen_meta");
        let texts: Value = row.get("texts");
        assert_eq!(meta["reviewLocales"].as_array().unwrap().len(), 10);
        assert!(meta["translationStop"].as_str().unwrap().contains("402"));
        assert_eq!(meta["translationProofs"], json!({}));
        assert_eq!(texts.as_object().unwrap().len(), 11);
        assert!(
            texts
                .as_object()
                .unwrap()
                .values()
                .all(|text| text == &texts["en"])
        );
        assert_eq!(state.translation_calls.load(Ordering::SeqCst), 1);
        assert_eq!(state.qa_calls.load(Ordering::SeqCst), usize::from(qa));
        server.abort();
        std::fs::remove_file(glossary).unwrap();
        f.close().await;
    }
}
