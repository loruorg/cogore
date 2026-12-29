//! Complete command flow with local HTTP, isolated PostgreSQL, and real Redis.
use axum::{Json, Router, extract::State, routing::post};
use cogore_cli::source::{Source, write_json};
use cogore_content::LevelText;
use cogore_llm::{jev, schema::StrictSchema};
use serde_json::{Value, json};
use std::{
    collections::BTreeMap,
    fs,
    path::{Path, PathBuf},
    process::Command,
    sync::{
        Arc,
        atomic::{AtomicUsize, Ordering},
    },
};

#[derive(Clone)]
struct Provider {
    requests: Arc<AtomicUsize>,
    batches: Arc<std::sync::Mutex<Vec<usize>>>,
}
#[derive(schemars::JsonSchema)]
#[serde(deny_unknown_fields)]
struct BatchSchema {
    #[allow(dead_code)]
    texts: BTreeMap<String, LevelText>,
}
async fn respond(State(state): State<Provider>, Json(request): Json<Value>) -> Json<Value> {
    state.requests.fetch_add(1, Ordering::SeqCst);
    if request.get("messages").is_some() {
        let input: Value =
            serde_json::from_str(request["messages"][1]["content"].as_str().unwrap()).unwrap();
        assert_eq!(input["locale"], "fr");
        let size = input["source_en"].as_object().unwrap().len();
        assert!((1..=20).contains(&size));
        state.batches.lock().unwrap().push(size);
        let mut texts = input["source_en"].clone();
        for text in texts.as_object_mut().unwrap().values_mut() {
            text["title"] = json!("Ce serveur chauffe");
        }
        let schema =
            StrictSchema::new(serde_json::to_value(schemars::schema_for!(BatchSchema)).unwrap())
                .unwrap();
        let example = schema
            .restore(input["output_shape_example"].clone())
            .unwrap();
        let examples = example["texts"].as_object().unwrap();
        assert_eq!(examples.len(), 1);
        let (id, text) = examples.iter().next().unwrap();
        assert_eq!(input["source_en"][id], *text);
        let content = schema.prepare(json!({"texts":texts})).unwrap();
        Json(
            json!({"model":"fixture/translate","choices":[{"finish_reason":"stop","message":{"content":content.to_string()}}],"usage":{"prompt_tokens":40,"completion_tokens":20,"cost":0.0001}}),
        )
    } else {
        assert_eq!(
            request["state"]["placeholder_counts"],
            json!({"source":{},"translation":{}})
        );
        assert_eq!(
            request["state"]["translation"]["title"],
            "Ce serveur chauffe"
        );
        let mut answers = serde_json::Map::new();
        for (key, question) in jev::task("translation_qa").unwrap().questions {
            let answer = match question {
                jev::Question::Noul { .. } => json!({"type":"noul","noul":0.99}),
                jev::Question::Score { criteria, .. } => {
                    let legend: BTreeMap<_, _> = criteria
                        .iter()
                        .enumerate()
                        .map(|(i, s)| (i.to_string(), s))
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
            answers.insert(key, answer);
        }
        Json(
            json!({"model":"fixture/jev","answers":answers,"usage":{"input_tokens":123,"output_tokens":14,"cost":0.00002}}),
        )
    }
}
struct Scratch(PathBuf);
impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}
fn copy_tree(from: &Path, to: &Path) {
    fs::create_dir_all(to).unwrap();
    for entry in fs::read_dir(from).unwrap() {
        let entry = entry.unwrap();
        let target = to.join(entry.file_name());
        if entry.path().is_dir() {
            copy_tree(&entry.path(), &target)
        } else {
            fs::copy(entry.path(), target).unwrap();
        }
    }
}
#[tokio::test]
async fn command_batches_twenty_texts_and_reuses_current_proofs_without_provider_calls() {
    let original = Source::load(&PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..")).unwrap();
    let name = format!(
        "cogore_translation_{}_{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    );
    let scratch = Scratch(std::env::temp_dir().join(&name));
    let content = scratch.0.join("packages/content");
    for folder in ["catalog", "prices"] {
        copy_tree(&original.content.join(folder), &content.join(folder));
    }
    copy_tree(
        &original.content.join("levels/signal"),
        &content.join("levels/signal"),
    );
    fs::create_dir_all(content.join("daily-reserve")).unwrap();
    for entry in fs::read_dir(original.content.join("daily-reserve")).unwrap() {
        let entry = entry.unwrap();
        if entry
            .file_name()
            .to_string_lossy()
            .starts_with("reserve-01.")
        {
            fs::copy(
                entry.path(),
                content.join("daily-reserve").join(entry.file_name()),
            )
            .unwrap();
        }
    }
    let selected = original.selected_levels(Some("signal,reserve-01")).unwrap();
    for level in &selected {
        let suffix = if original.is_reserve(level) {
            format!("daily-reserve/{}.json", level.spec.id)
        } else {
            format!("levels/signal/{}.json", level.spec.id)
        };
        write_json(
            &content.join("text/en").join(suffix),
            &original.text(level, "en").unwrap(),
        )
        .unwrap();
    }
    write_json(
        &scratch.0.join("packages/i18n/glossary.json"),
        &json!({"fr":{"cache":"cache"}}),
    )
    .unwrap();
    let admin_url = std::env::var("TEST_DATABASE_URL").unwrap_or_else(|_| {
        "postgres://cogore:local-development-only@127.0.0.1:55432/cogore".into()
    });
    let admin = cogore_db::connect(&admin_url).await.unwrap();
    sqlx::query(sqlx::AssertSqlSafe(format!("CREATE DATABASE {name}")))
        .execute(&admin)
        .await
        .unwrap();
    let database_url = format!("{}/{}", admin_url.rsplit_once('/').unwrap().0, name);
    let pool = cogore_db::connect(&database_url).await.unwrap();
    cogore_db::migrate(&pool).await.unwrap();
    let state = Provider {
        requests: Arc::new(AtomicUsize::new(0)),
        batches: Arc::new(std::sync::Mutex::new(Vec::new())),
    };
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let url = format!("http://{}", listener.local_addr().unwrap());
    let app = Router::new()
        .route("/v1/chat/completions", post(respond))
        .route("/api/alpha/decisions", post(respond))
        .route("/v1/systemone", post(respond))
        .with_state(state.clone());
    let server = tokio::spawn(async move { axum::serve(listener, app).await.unwrap() });
    let mut command = Command::new(env!("CARGO_BIN_EXE_cogore"));
    command
        .env_clear()
        .envs([
            ("APP_ENV", "dev"),
            ("DATABASE_URL", &database_url),
            ("REDIS_NAMESPACE", &name),
            (
                "REDIS_URL",
                &std::env::var("TEST_REDIS_URL")
                    .unwrap_or_else(|_| "redis://127.0.0.1:56379".into()),
            ),
            ("OPENROUTER_API_KEY", "local-cli-fixture"),
            ("JEV_API_KEY", "local-jev-fixture"),
            ("OPENROUTER_BASE_URL", &format!("{url}/v1")),
            ("JEV_BASE_URL", &url),
            ("LLM_MODEL_TRANSLATE", "fixture/translate"),
            ("JEV_MODEL", "fixture/jev"),
            ("LLM_DAILY_BUDGET_USD", "5"),
        ])
        .args([
            "content",
            "translate",
            "signal,reserve-01",
            "--locale",
            "fr",
            "--root",
        ])
        .arg(&scratch.0);
    // Use a blocking thread so the local HTTP server remains active.
    let (mut command, first) = tokio::task::spawn_blocking(move || {
        let out = command.output().unwrap();
        (command, out)
    })
    .await
    .unwrap();
    assert!(
        first.status.success(),
        "{}; {}; review={}",
        String::from_utf8_lossy(&first.stderr),
        String::from_utf8_lossy(&first.stdout),
        fs::read_to_string(content.join("text/fr/_review.json")).unwrap_or_default()
    );
    assert!(String::from_utf8_lossy(&first.stdout).contains("21 texts passed translation QA"));
    assert_eq!(state.requests.load(Ordering::SeqCst), 23);
    let loaded = Source::load(&scratch.0).unwrap();
    let level = loaded.load_level("signal-01").unwrap();
    assert_eq!(
        loaded.text(&level, "fr").unwrap().title,
        "Ce serveur chauffe"
    );
    cogore_cli::translate::require_publication_proof(&loaded, &[level], "fr").unwrap();
    let second = tokio::task::spawn_blocking(move || command.output().unwrap())
        .await
        .unwrap();
    assert!(
        second.status.success(),
        "{}",
        String::from_utf8_lossy(&second.stderr)
    );
    assert!(String::from_utf8_lossy(&second.stdout).contains("0 texts passed translation QA"));
    assert_eq!(state.requests.load(Ordering::SeqCst), 23);
    let counts: (i64, i64) =
        sqlx::query_as("SELECT count(*),sum(cost_usd*1000000)::bigint FROM llm_calls")
            .fetch_one(&pool)
            .await
            .unwrap();
    assert_eq!(counts, (23, 620));
    assert_eq!(*state.batches.lock().unwrap(), vec![20, 1]);
    server.abort();
    pool.close().await;
    sqlx::query(sqlx::AssertSqlSafe(format!(
        "DROP DATABASE {name} WITH (FORCE)"
    )))
    .execute(&admin)
    .await
    .unwrap();
    admin.close().await;
}
