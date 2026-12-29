//! Local HTTP and isolated cost ledger. No external translation service is used.
use axum::{Json, Router, extract::State, http::StatusCode, routing::post};
use cogore_cli::{source::Source, translate};
use cogore_common::clock::ManualClock;
use cogore_content::{LevelText, Locale};
use cogore_llm::{
    ChatClient, JevClient, Ledger, Transport,
    chat::TokenPrices,
    content_translation::{self, TranslationProof, TranslationReview},
    jev,
    schema::StrictSchema,
};
use serde_json::{Value, json};
use std::{
    collections::BTreeMap,
    fs,
    path::{Path, PathBuf},
    sync::{
        Arc, Mutex,
        atomic::{AtomicUsize, Ordering},
    },
};

struct Scratch(PathBuf);
static NEXT_FIXTURE: AtomicUsize = AtomicUsize::new(0);
impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}
fn copy_tree(from: &Path, to: &Path) {
    fs::create_dir_all(to).unwrap();
    for entry in fs::read_dir(from).unwrap() {
        let e = entry.unwrap();
        let target = to.join(e.file_name());
        if e.path().is_dir() {
            copy_tree(&e.path(), &target);
        } else {
            fs::copy(e.path(), target).unwrap();
        }
    }
}
#[derive(Clone)]
struct Provider {
    root: PathBuf,
    requests: Arc<Mutex<Vec<Value>>>,
    qa: Arc<AtomicUsize>,
    reject_all: bool,
}
#[derive(schemars::JsonSchema)]
#[serde(deny_unknown_fields)]
struct Batch {
    #[allow(dead_code)]
    texts: BTreeMap<String, LevelText>,
}
fn answers() -> Value {
    let mut answers = serde_json::Map::new();
    for (key, q) in jev::task("translation_qa").unwrap().questions {
        let v = match q {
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
                    .map(|(i, _)| (i.to_string(), if i + 1 == criteria.len() { 1. } else { 0. }))
                    .collect();
                json!({"type":"score","score":criteria.len()-1,"confidence":0.99,"legend":legend,"probabilities":probabilities})
            }
            _ => panic!("unexpected question"),
        };
        answers.insert(key, v);
    }
    Value::Object(answers)
}
async fn respond(
    State(s): State<Provider>,
    Json(request): Json<Value>,
) -> (StatusCode, Json<Value>) {
    s.requests.lock().unwrap().push(request.clone());
    if s.reject_all {
        return (
            StatusCode::PAYMENT_REQUIRED,
            Json(json!({"error":"No call permitted"})),
        );
    }
    if request.get("messages").is_some() {
        let input: Value =
            serde_json::from_str(request["messages"][1]["content"].as_str().unwrap()).unwrap();
        let schema =
            StrictSchema::new(serde_json::to_value(schemars::schema_for!(Batch)).unwrap()).unwrap();
        let content = schema.prepare(json!({"texts":input["source_en"]})).unwrap();
        (
            StatusCode::OK,
            Json(
                json!({"model":"fixture","choices":[{"finish_reason":"stop","message":{"content":content.to_string()}}],"usage":{"prompt_tokens":40,"completion_tokens":20,"cost":0.0001}}),
            ),
        )
    } else {
        let n = s.qa.fetch_add(1, Ordering::SeqCst);
        if n == 1 {
            // The first result must already be durable before this paid request.
            let proof: Value = serde_json::from_slice(
                &fs::read(s.root.join("packages/content/text/fr/_qa.json")).unwrap(),
            )
            .unwrap();
            assert!(proof.get("signal-01").is_some());
            assert!(
                s.root
                    .join("packages/content/text/fr/levels/signal/signal-01.json")
                    .is_file()
            );
            return (
                StatusCode::PAYMENT_REQUIRED,
                Json(json!({"error":"fixture payment stop"})),
            );
        }
        (
            StatusCode::OK,
            Json(
                json!({"model":"fixture/jev","answers":answers(),"usage":{"input_tokens":123,"output_tokens":14,"cost":0.00002}}),
            ),
        )
    }
}
struct Fixture {
    _scratch: Scratch,
    source: Source,
    pool: sqlx::PgPool,
    admin: sqlx::PgPool,
    name: String,
    chat: ChatClient,
    jev: JevClient,
    provider: Provider,
    server: tokio::task::JoinHandle<()>,
}
impl Fixture {
    async fn new(reject_all: bool) -> Self {
        let name = format!(
            "cogore_resume_{}_{}_{}",
            std::process::id(),
            NEXT_FIXTURE.fetch_add(1, Ordering::Relaxed),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        );
        let scratch = Scratch(std::env::temp_dir().join(&name));
        fs::create_dir(&scratch.0).unwrap();
        let mut source =
            Source::load(&PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..")).unwrap();
        for folder in ["levels/signal", "text/en/levels/signal"] {
            copy_tree(
                &source.content.join(folder),
                &scratch.0.join("packages/content").join(folder),
            );
        }
        fs::create_dir_all(scratch.0.join("packages/i18n")).unwrap();
        fs::copy(
            source.root.join("packages/i18n/glossary.json"),
            scratch.0.join("packages/i18n/glossary.json"),
        )
        .unwrap();
        source.root = scratch.0.canonicalize().unwrap();
        source.content = source.root.join("packages/content");
        let url = std::env::var("TEST_DATABASE_URL").unwrap_or_else(|_| {
            "postgres://cogore:local-development-only@127.0.0.1:55432/cogore".into()
        });
        let admin = cogore_db::connect(&url).await.unwrap();
        sqlx::query(sqlx::AssertSqlSafe(format!("CREATE DATABASE {name}")))
            .execute(&admin)
            .await
            .unwrap();
        let pool = cogore_db::connect(&format!("{}/{}", url.rsplit_once('/').unwrap().0, name))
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
        .unwrap();
        let ledger = Ledger::new(
            pool.clone(),
            redis,
            name.clone(),
            Arc::new(ManualClock::new(1_791_000_000)),
            5.,
        )
        .unwrap();
        let transport = Transport::new("local-fixture-only".into(), ledger).unwrap();
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let url = format!("http://{}", listener.local_addr().unwrap());
        let provider = Provider {
            root: source.root.clone(),
            requests: Arc::new(Mutex::new(vec![])),
            qa: Arc::new(AtomicUsize::new(0)),
            reject_all,
        };
        let app = Router::new()
            .route("/v1/chat/completions", post(respond))
            .route("/v1/systemone", post(respond))
            .with_state(provider.clone());
        let server = tokio::spawn(async move { axum::serve(listener, app).await.unwrap() });
        let chat = ChatClient::new(
            transport.clone(),
            &format!("{url}/v1"),
            vec!["fixture".into()],
            TokenPrices {
                input: 1.,
                output: 1.,
            },
        )
        .unwrap();
        let jev = JevClient::new(
            transport,
            &format!("{url}/v1/systemone"),
            "fixture/jev".into(),
            1.,
        )
        .unwrap();
        Self {
            _scratch: scratch,
            source,
            pool,
            admin,
            name,
            chat,
            jev,
            provider,
            server,
        }
    }
    async fn close(self) {
        self.server.abort();
        self.pool.close().await;
        sqlx::query(sqlx::AssertSqlSafe(format!(
            "DROP DATABASE {} WITH (FORCE)",
            self.name
        )))
        .execute(&self.admin)
        .await
        .unwrap();
        self.admin.close().await;
    }
}

#[tokio::test]
async fn payment_stop_keeps_first_approval_and_resume_does_not_repeat_it() {
    let f = Fixture::new(false).await;
    let levels = f
        .source
        .selected_levels(Some("signal-01,signal-02,signal-03"))
        .unwrap();
    let failed = translate::with_clients(&f.source, &levels, "fr", &f.chat, &f.jev)
        .await
        .unwrap_err();
    assert!(failed.to_string().contains("402"));
    assert_eq!(f.provider.requests.lock().unwrap().len(), 3);
    let first = f.source.text_path(&levels[0], "fr").unwrap();
    let before = fs::read(&first).unwrap();
    translate::require_publication_proof(&f.source, &levels[..1], "fr").unwrap();
    let resumed = translate::with_clients(&f.source, &levels, "fr", &f.chat, &f.jev)
        .await
        .unwrap();
    assert_eq!(resumed, (2, 0));
    assert_eq!(fs::read(first).unwrap(), before);
    translate::require_publication_proof(&f.source, &levels, "fr").unwrap();
    let requests = f.provider.requests.lock().unwrap().clone();
    assert_eq!(requests.len(), 6);
    let batches: Vec<_> = requests
        .iter()
        .filter(|r| r.get("messages").is_some())
        .map(|r| {
            serde_json::from_str::<Value>(r["messages"][1]["content"].as_str().unwrap())
                    .unwrap()["source_en"]
                    .as_object()
                    .unwrap()
                    .keys()
                    .cloned()
                    .collect::<Vec<_>>()
        })
        .collect();
    assert_eq!(
        batches,
        vec![
            vec!["signal-01", "signal-02", "signal-03"],
            vec!["signal-02"]
        ]
    );
    assert_eq!(
        translate::with_clients(&f.source, &levels, "fr", &f.chat, &f.jev)
            .await
            .unwrap(),
        (0, 0)
    );
    assert_eq!(f.provider.requests.lock().unwrap().len(), 6);
    let costs: (i64, i64) = sqlx::query_as(
        "SELECT count(*),count(*) FILTER(WHERE completed_at IS NULL) FROM llm_calls",
    )
    .fetch_one(&f.pool)
    .await
    .unwrap();
    assert_eq!(costs, (6, 0));
    f.close().await;
}

#[tokio::test]
async fn copied_exhausted_reviews_and_current_approvals_do_not_make_calls_or_change_bytes() {
    let f = Fixture::new(true).await;
    let original = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../packages/content/text");
    let levels = f.source.selected_levels(Some("signal")).unwrap();
    assert!(!levels.is_empty());
    let mut counts = (0, 0);
    let mut skipped = Vec::new();
    for locale in ["fr", "de", "es", "pt", "it", "ru", "tr"] {
        let to = f.source.content.join("text").join(locale);
        fs::create_dir_all(&to).unwrap();
        let mut protected = Vec::new();
        for level in &levels {
            let suffix = format!("levels/signal/{}.json", level.spec.id);
            let from = original.join(locale).join(&suffix);
            if from.exists() {
                let bytes = fs::read(from).unwrap();
                fs::create_dir_all(to.join("levels/signal")).unwrap();
                fs::write(to.join(&suffix), &bytes).unwrap();
                protected.push((to.join(suffix), bytes));
            }
        }
        let read = |name: &str| fs::read(original.join(locale).join(name)).unwrap();
        let mut proofs: BTreeMap<String, TranslationProof> =
            serde_json::from_slice(&read("_qa.json")).unwrap();
        let mut reviews: BTreeMap<String, TranslationReview> =
            serde_json::from_slice(&read("_review.json")).unwrap();
        // An English edit after a translation run makes the saved rows stale, and translate then
        // stops and keeps the attempts (attempts_tests covers this rule). The copies bind the
        // rows to the current English text, so this test checks the resume rules and does not
        // depend on later English edits or on the level count.
        for level in &levels {
            let english = f.source.text(level, "en").unwrap();
            let hash = content_translation::source_hash(&english).unwrap();
            if let Some(proof) = proofs.get_mut(&level.spec.id) {
                proof.source_hash = hash.clone();
            }
            if let Some(review) = reviews.get_mut(&level.spec.id) {
                review.source_hash = hash;
            }
        }
        for (name, bytes) in [
            ("_qa.json", serde_json::to_vec_pretty(&proofs).unwrap()),
            ("_review.json", serde_json::to_vec_pretty(&reviews).unwrap()),
        ] {
            fs::write(to.join(name), &bytes).unwrap();
            protected.push((to.join(name), bytes));
        }
        let terms = translate::glossary(&f.source, locale).unwrap();
        let value: Locale = serde_json::from_value(json!(locale)).unwrap();
        let (mut current, mut approved, mut exhausted) = (Vec::new(), 0, 0);
        for level in &levels {
            let english = f.source.text(level, "en").unwrap();
            let id = &level.spec.id;
            let approval = match (proofs.get(id), f.source.text(level, locale)) {
                (Some(proof), Ok(text)) => content_translation::proof_matches(
                    &level.spec,
                    &english,
                    value,
                    &terms,
                    &text,
                    proof,
                )
                .unwrap(),
                _ => false,
            };
            if approval {
                approved += 1;
            } else if reviews.get(id).is_some_and(|review| review.attempts == 2) {
                exhausted += 1;
            } else {
                skipped.push(format!("{locale}/{id}"));
                continue;
            }
            current.push(level.clone());
        }
        counts.0 += approved;
        counts.1 += exhausted;
        for _ in 0..2 {
            assert_eq!(
                translate::with_clients(&f.source, &current, locale, &f.chat, &f.jev)
                    .await
                    .unwrap(),
                (0, exhausted)
            );
        }
        for (path, bytes) in protected {
            assert_eq!(fs::read(path).unwrap(), bytes);
        }
    }
    assert!(f.provider.requests.lock().unwrap().is_empty());
    assert_eq!(
        sqlx::query_scalar::<_, i64>("SELECT count(*) FROM llm_calls")
            .fetch_one(&f.pool)
            .await
            .unwrap(),
        0
    );
    assert!(
        counts.0 > 0 && counts.1 > 0,
        "The copied rows need approvals and exhausted reviews: {counts:?}, skipped: {skipped:?}"
    );
    println!(
        "Preserved {} approvals and {} exhausted reviews with zero provider calls. Skipped: {skipped:?}",
        counts.0, counts.1
    );
    f.close().await;
}
