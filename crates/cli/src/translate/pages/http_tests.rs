//! Full local HTTP, durable attempt store and isolated cost-ledger test.
use super::*;
use axum::{Json, Router, extract::State, http::StatusCode, routing::post};
use cogore_common::clock::ManualClock;
use cogore_llm::{JevClient, Ledger, Transport};
use serde_json::{Value, json};
use std::sync::{Arc, Mutex};

#[derive(Clone)]
struct Provider {
    root: PathBuf,
    requests: Arc<Mutex<Vec<Value>>>,
}
async fn respond(
    State(state): State<Provider>,
    Json(request): Json<Value>,
) -> (StatusCode, Json<Value>) {
    let number = {
        let mut requests = state.requests.lock().unwrap();
        requests.push(request);
        requests.len()
    };
    if number == 2 {
        // The index approval must be durable before the detail request starts.
        let proofs: Value = serde_json::from_slice(
            &fs::read(state.root.join("packages/content/text/fr/_qa.json")).unwrap(),
        )
        .unwrap();
        assert!(proofs.get("challenge-index").is_some());
        assert!(
            state
                .root
                .join("packages/content/text/fr/pages/challenge-index.json")
                .is_file()
        );
        return (
            StatusCode::PAYMENT_REQUIRED,
            Json(json!({"error":"Local fixture stop"})),
        );
    }
    (
        StatusCode::OK,
        Json(
            json!({"model":"fixture/jev","answers":decisions().answers,"usage":{"input_tokens":123,"output_tokens":14,"cost":0.00002}}),
        ),
    )
}

#[tokio::test]
async fn page_qa_payment_stop_resume_and_release_keep_existing_level_proof_bytes() {
    let f = fixture();
    let name = format!(
        "cogore_page_qa_{}_{}",
        std::process::id(),
        NEXT.fetch_add(1, Ordering::Relaxed)
    );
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
            std::env::var("TEST_REDIS_URL").unwrap_or_else(|_| "redis://127.0.0.1:56379".into()),
        )
        .unwrap(),
    )
    .await
    .unwrap();
    let transport = Transport::new(
        "local-page-fixture-only".into(),
        Ledger::new(
            pool.clone(),
            redis,
            name.clone(),
            Arc::new(ManualClock::new(1_791_000_000)),
            5.,
        )
        .unwrap(),
    )
    .unwrap();
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let endpoint = format!("http://{}/v1/systemone", listener.local_addr().unwrap());
    let state = Provider {
        root: f.root.clone(),
        requests: Arc::new(Mutex::new(vec![])),
    };
    let app = Router::new()
        .route("/v1/systemone", post(respond))
        .with_state(state.clone());
    let server = tokio::spawn(async move { axum::serve(listener, app).await.unwrap() });
    let jev = JevClient::new(transport, &endpoint, "fixture/jev".into(), 1.).unwrap();
    let ids = vec!["work-queue".into()];
    let old_proofs: BTreeMap<String, TranslationProof> =
        serde_json::from_str(include_str!(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../packages/content/text/fr/_qa.json"
        )))
        .unwrap();
    let old_proof = old_proofs["signal-01"].clone();
    let qa_file = f.root.join("packages/content/text/fr/_qa.json");
    json(
        &qa_file,
        &BTreeMap::from([("signal-01", old_proof.clone())]),
    );
    let old_bytes = serde_json::to_vec(&old_proof).unwrap();
    let result = qa::with_client(&f.source, &f.inputs, &ids, "fr", &jev).await;
    assert!(result.unwrap_err().to_string().contains("402"));
    assert_eq!(state.requests.lock().unwrap().len(), 2);
    let index = f
        .root
        .join("packages/content/text/fr/pages/challenge-index.json");
    let index_bytes = fs::read(&index).unwrap();
    assert!(release::derive(&f.source, &f.inputs, &f.dated).is_err());
    assert_eq!(
        qa::with_client(&f.source, &f.inputs, &ids, "fr", &jev)
            .await
            .unwrap(),
        (2, 0)
    );
    assert_eq!(fs::read(&index).unwrap(), index_bytes);
    assert_eq!(state.requests.lock().unwrap().len(), 3);
    let proofs: BTreeMap<String, TranslationProof> = read_json(&qa_file).unwrap();
    assert_eq!(serde_json::to_vec(&proofs["signal-01"]).unwrap(), old_bytes);
    let release = release::derive(&f.source, &f.inputs, &f.dated).unwrap();
    release::verify(&f.source, &f.inputs, &f.dated, &release).unwrap();
    let before = fs::read(&qa_file).unwrap();
    assert_eq!(
        qa::with_client(&f.source, &f.inputs, &ids, "fr", &jev)
            .await
            .unwrap(),
        (2, 0)
    );
    assert_eq!(state.requests.lock().unwrap().len(), 3);
    assert_eq!(fs::read(&qa_file).unwrap(), before);
    let requests = state.requests.lock().unwrap().clone();
    for request in &requests {
        assert!(request.get("messages").is_none());
        let input = &request["state"];
        assert!(!input["translation"]["ui"].as_object().unwrap().is_empty());
        assert!(input["translation"]["seo"]["description"].is_string());
    }
    let calls: (i64, i64) = sqlx::query_as(
        "SELECT count(*),count(*) FILTER(WHERE completed_at IS NULL) FROM llm_calls",
    )
    .fetch_one(&pool)
    .await
    .unwrap();
    assert_eq!(calls, (3, 0));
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
