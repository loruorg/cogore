//! LLM privacy: room titles, room chat and share titles pass the local filter
//! (`cogore_llm::pii`) before any Jev call, and chat context uses speaker
//! letters. A stand-in Jev server records every request body.
//! Run with the same services and environment as the CI api-integration job:
//! `cargo test -p cogore-api --features storage-integration-tests --test llm_privacy_moderation`.
#![cfg(feature = "storage-integration-tests")]
use std::{net::SocketAddr, sync::Arc};

use axum::{Json, Router, extract::State, routing::post};
use cogore_common::{
    clock::{Clock, ManualClock},
    config::Config,
};
use reqwest::{Client, Response};
use serde_json::{Value, json};
use tokio::{sync::Mutex, task::JoinHandle};
use uuid::Uuid;

type Calls = Arc<Mutex<Vec<Value>>>;

/// Jev allows every text, so a held item shows that the local filter held it.
async fn decisions(State(calls): State<Calls>, Json(body): Json<Value>) -> Json<Value> {
    calls.lock().await.push(body.clone());
    let answers: serde_json::Map<String, Value> = body["questions"]
        .as_object()
        .unwrap()
        .iter()
        .map(|(key, question)| {
            let value = if question["type"] == "choice" {
                let probabilities: serde_json::Map<String, Value> = question["criteria"]
                    .as_object()
                    .unwrap()
                    .keys()
                    .map(|label| (label.clone(), json!(if label == "none" { 1.0 } else { 0.0 })))
                    .collect();
                json!({"type":"choice","choice":"none","probabilities":probabilities,"confidence":1.0})
            } else {
                json!({"type":"noul","noul":0.05})
            };
            (key.clone(), value)
        })
        .collect();
    Json(json!({"answers":answers,"usage":{"input_tokens":100,"output_tokens":10,"cost":0.000001}}))
}

struct Fixture {
    state: cogore_api::AppState,
    client: Client,
    base: String,
    pool: sqlx::PgPool,
    admin: sqlx::PgPool,
    database: String,
    clock: Arc<ManualClock>,
    calls: Calls,
    tasks: Vec<JoinHandle<()>>,
}

impl Fixture {
    async fn new() -> Self {
        let database_url = std::env::var("TEST_DATABASE_URL").unwrap_or_else(|_| {
            "postgres://cogore:local-development-only@127.0.0.1:55432/cogore".into()
        });
        let redis_url =
            std::env::var("TEST_REDIS_URL").unwrap_or_else(|_| "redis://127.0.0.1:56379".into());
        let admin = cogore_db::connect(&database_url)
            .await
            .expect("Postgres is required for LLM privacy tests");
        let database = format!("cogore_llmpriv_{}", Uuid::now_v7().simple());
        eprintln!("Isolated LLM privacy database: {database}");
        sqlx::query(sqlx::AssertSqlSafe(format!("CREATE DATABASE {database}")))
            .execute(&admin)
            .await
            .unwrap();
        let prefix = database_url.rsplit_once('/').unwrap().0;
        let calls = Calls::default();
        let jev_listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let jev_url = format!("http://{}/v1/systemone", jev_listener.local_addr().unwrap());
        let jev = Router::new()
            .route("/v1/systemone", post(decisions))
            .with_state(calls.clone());
        let jev_task = tokio::spawn(async move { axum::serve(jev_listener, jev).await.unwrap() });
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let base = format!("http://{}", listener.local_addr().unwrap());
        let value = |name: &str| {
            std::env::var(name).unwrap_or_else(|_| {
                match name {
                    "TEST_S3_ENDPOINT" => "http://127.0.0.1:59000",
                    "TEST_S3_ACCESS_KEY_ID" => "cogore-local",
                    _ => "local-development-only",
                }
                .into()
            })
        };
        let mut config = Config::from_values([
            ("APP_ENV".into(), "dev".into()),
            ("DATABASE_URL".into(), format!("{prefix}/{database}")),
            ("REDIS_URL".into(), redis_url),
            ("REDIS_NAMESPACE".into(), database.clone()),
            ("PUBLIC_API_URL".into(), base.clone()),
            ("PUBLIC_SITE_URL".into(), "http://localhost:4321".into()),
            (
                "SESSION_PEPPER".into(),
                "local-development-only-session-pepper-32bytes".into(),
            ),
            (
                "EMAIL_CODE_PEPPER".into(),
                "local-development-only-code-pepper-32bytes".into(),
            ),
            (
                "TOTP_ENC_KEY".into(),
                "AAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAA".into(),
            ),
            ("TURNSTILE_SECRET".into(), "fixture-secret".into()),
            (
                "DOC_TOKEN_KEY".into(),
                "local-test-document-signing-key-32bytes".into(),
            ),
            ("OPENROUTER_API_KEY".into(), "fixture-key".into()),
            ("JEV_BASE_URL".into(), jev_url),
            ("R2_ENDPOINT".into(), value("TEST_S3_ENDPOINT")),
            ("R2_ACCESS_KEY_ID".into(), value("TEST_S3_ACCESS_KEY_ID")),
            (
                "R2_SECRET_ACCESS_KEY".into(),
                value("TEST_S3_SECRET_ACCESS_KEY"),
            ),
        ])
        .unwrap();
        let content = std::env::var("TEST_CONTENT_MANIFEST").unwrap_or_else(|_| {
            format!(
                "{}/../../apps/web/public/packs/manifest.json",
                env!("CARGO_MANIFEST_DIR")
            )
        });
        if std::path::Path::new(&content).exists() {
            config.content_pack_path = Some(content);
        }
        let clock = Arc::new(ManualClock::new(1_791_000_000));
        let state = cogore_api::AppState::connect(config, clock.clone())
            .await
            .unwrap();
        let pool = state.pool.clone().unwrap();
        let served = state.clone();
        let server = tokio::spawn(async move {
            axum::serve(
                listener,
                cogore_api::app_with_state(served)
                    .unwrap()
                    .into_make_service_with_connect_info::<SocketAddr>(),
            )
            .await
            .unwrap();
        });
        Self {
            state,
            client: Client::builder()
                .redirect(reqwest::redirect::Policy::none())
                .build()
                .unwrap(),
            base,
            pool,
            admin,
            database,
            clock,
            calls,
            tasks: vec![server, jev_task],
        }
    }

    fn request(&self, method: &str, path: &str, cookie: Option<&str>) -> reqwest::RequestBuilder {
        let mut request = self
            .client
            .request(method.parse().unwrap(), format!("{}{path}", self.base))
            .header("Origin", "http://localhost:4321")
            .header("X-Cogore-CSRF", "1");
        if let Some(cookie) = cookie {
            request = request.header("Cookie", cookie);
        }
        request
    }

    /// An account with a session. Returns the user id and the session cookie.
    async fn account(&self, handle: &str) -> (Uuid, String) {
        let user = Uuid::now_v7();
        sqlx::query("INSERT INTO users(id,handle,display_name,email,email_verified_at,created_at,public_profile,show_on_leaderboards) VALUES($1,$2,$3,$4,$5,$5,false,false)")
            .bind(user)
            .bind(handle)
            .bind(format!("Name {handle}"))
            .bind(format!("{handle}@example.test"))
            .bind(self.clock.now())
            .execute(&self.pool)
            .await
            .unwrap();
        let meta = cogore_auth::RequestMeta {
            ip: "127.0.0.1".into(),
            device_label: "Browser".into(),
            country: None,
        };
        let cogore_auth::SignIn::Session { token, .. } = self
            .state
            .auth
            .as_ref()
            .unwrap()
            .create_session(user, false, &meta)
            .await
            .unwrap()
        else {
            panic!("A new account has no second factor");
        };
        (user, format!("cg_session={token}"))
    }

    async fn calls(&self) -> Vec<Value> {
        self.calls.lock().await.clone()
    }

    async fn close(self) {
        if let Some(sync) = &self.state.sync {
            sync.crash_for_test().await;
        }
        for task in self.tasks {
            task.abort();
            let _ = task.await;
        }
        let mut redis = redis::Client::open(self.state.config.redis_url.as_ref().unwrap().expose())
            .unwrap()
            .get_multiplexed_async_connection()
            .await
            .unwrap();
        let keys: Vec<String> = redis::cmd("KEYS")
            .arg(format!("{}:*", self.database))
            .query_async(&mut redis)
            .await
            .unwrap();
        if !keys.is_empty() {
            let _: usize = redis::cmd("DEL")
                .arg(keys)
                .query_async(&mut redis)
                .await
                .unwrap();
        }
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

async fn status(response: Response, expected: u16) -> Value {
    let actual = response.status().as_u16();
    let text = response.text().await.unwrap();
    assert_eq!(actual, expected, "HTTP body: {text}");
    if text.is_empty() {
        Value::Null
    } else {
        serde_json::from_str(&text).unwrap_or(Value::String(text))
    }
}

/// A self-hosted Jev server gets the plain body. No request may carry
/// contact data, account names or account ids.
fn assert_private(calls: &[Value], users: &[Uuid], handles: &[&str]) {
    for body in calls {
        let mut keys: Vec<&str> = body
            .as_object()
            .unwrap()
            .keys()
            .map(String::as_str)
            .collect();
        keys.sort_unstable();
        assert_eq!(keys, ["model", "questions", "state"], "{body}");
        let state = body["state"].to_string();
        for marker in ["@", "https://", "http://", "415", "555-1234", "userId"] {
            assert!(!state.contains(marker), "{marker} in {state}");
        }
        for user in users {
            assert!(!state.contains(&user.to_string()), "{state}");
        }
        for handle in handles {
            assert!(!state.contains(handle), "{state}");
        }
    }
}

async fn room(f: &Fixture, cookie: &str, title: &str) -> Value {
    status(
        f.request("POST", "/v1/rooms", Some(cookie))
            .json(&json!({"title":title,"levelRef":null,"maxMembers":3}))
            .send()
            .await
            .unwrap(),
        201,
    )
    .await
}

#[tokio::test]
async fn room_titles_with_personal_data_stay_local() {
    let f = Fixture::new().await;
    let (owner, cookie) = f.account("title-owner").await;
    let (_, _) = f.account("other-player").await;
    let plain = room(&f, &cookie, "Team board").await;
    assert_eq!(plain["title"], "Team board");
    let calls = f.calls().await;
    assert_eq!(calls.len(), 1);
    assert_eq!(calls[0]["state"], json!({"text":"Team board"}));
    for title in [
        "Call +1 (415) 555-1234 now",
        "Plan at https://example.test/board",
        "Mail title-owner@example.test",
        "Room for 1234567 people",
        "Ask other-player first",
        "Board of Name other-player",
    ] {
        let held = room(&f, &cookie, title).await;
        assert_eq!(held["title"], "Private room", "{title}");
        let flagged: Value = sqlx::query_scalar(
            "SELECT details FROM moderation_flags WHERE subject_kind='room_text' AND subject_id=$1",
        )
        .bind(held["id"].as_str().unwrap())
        .fetch_one(&f.pool)
        .await
        .unwrap();
        assert_eq!(flagged["proposed"]["title"], title);
    }
    let calls = f.calls().await;
    assert_eq!(calls.len(), 1, "Held titles must not reach Jev: {calls:?}");
    assert_private(&calls, &[owner], &["title-owner", "other-player"]);
    f.close().await;
}

#[tokio::test]
async fn room_chat_sends_filtered_text_and_labelled_context_only() {
    let f = Fixture::new().await;
    let (owner, owner_cookie) = f.account("chat-owner").await;
    let (guest, guest_cookie) = f.account("chat-guest").await;
    let created = room(&f, &owner_cookie, "Chat room").await;
    let id = created["id"].as_str().unwrap();
    let invite = status(
        f.request(
            "POST",
            &format!("/v1/rooms/{id}/invite"),
            Some(owner_cookie.as_str()),
        )
        .json(&json!({"role":"editor"}))
        .send()
        .await
        .unwrap(),
        201,
    )
    .await;
    status(
        f.request(
            "POST",
            &format!("/v1/rooms/{id}/join"),
            Some(guest_cookie.as_str()),
        )
        .json(&json!({"inviteCode":invite["code"]}))
        .send()
        .await
        .unwrap(),
        200,
    )
    .await;
    let send = async |cookie: &str, text: &str| {
        f.clock.advance(1);
        status(
            f.request("POST", &format!("/v1/rooms/{id}/chat"), Some(cookie))
                .json(&json!({"text":text}))
                .send()
                .await
                .unwrap(),
            201,
        )
        .await
    };
    let (owner_cookie, guest_cookie) = (owner_cookie.as_str(), guest_cookie.as_str());
    let first = send(owner_cookie, "The cache is cold.").await;
    assert_eq!(first["status"], "ok");
    let calls = f.calls().await;
    assert_eq!(calls.len(), 2);
    assert_eq!(
        calls[1]["state"],
        json!({"speaker":"A","message":"The cache is cold.","recent_messages":[]})
    );
    for (cookie, text) in [
        (guest_cookie, "Call me at +1 (415) 555-1234"),
        (owner_cookie, "See https://example.test/plan for the plan"),
        (guest_cookie, "Mail chat-guest@example.test"),
        (owner_cookie, "Ask chat-guest about it"),
    ] {
        let held = send(cookie, text).await;
        assert_eq!(held["status"], "hidden", "{text}");
        let reason: String = sqlx::query_scalar(
            "SELECT reason FROM moderation_flags WHERE subject_kind='chat_message' AND subject_id=$1",
        )
        .bind(held["id"].as_str().unwrap())
        .fetch_one(&f.pool)
        .await
        .unwrap();
        assert_eq!(reason, "chat_review");
    }
    assert_eq!(f.calls().await.len(), 2, "Held chat must not reach Jev");
    // Visible earlier messages, as after a local review allowed them.
    for (user, text) in [
        (owner, "Old note one."),
        (guest, "Approved link https://example.test/plan here"),
        (owner, "Ask chat-guest first."),
        (guest, "Add a replica."),
        (owner, "Queue depth is 40."),
    ] {
        f.clock.advance(1);
        sqlx::query("INSERT INTO room_messages(id,room_id,user_id,text,status,created_at) VALUES($1,$2,$3,$4,'ok',$5)")
            .bind(Uuid::now_v7())
            .bind(id)
            .bind(user)
            .bind(text)
            .bind(f.clock.now())
            .execute(&f.pool)
            .await
            .unwrap();
    }
    let reply = send(guest_cookie, "Agreed.").await;
    assert_eq!(reply["status"], "ok");
    let calls = f.calls().await;
    assert_eq!(calls.len(), 3);
    // The 5 newest visible messages, oldest first. The message that names an
    // account stays out; the link is removed; the author is always A.
    assert_eq!(
        calls[2]["state"],
        json!({"speaker":"A","message":"Agreed.","recent_messages":[
            {"speaker":"B","text":"Old note one."},
            {"speaker":"A","text":"Approved link [personal data removed] here"},
            {"speaker":"A","text":"Add a replica."},
            {"speaker":"B","text":"Queue depth is 40."}
        ]})
    );
    assert_private(&calls, &[owner, guest], &["chat-owner", "chat-guest"]);
    f.close().await;
}

#[tokio::test]
async fn share_titles_with_personal_data_stay_local() {
    let f = Fixture::new().await;
    assert!(
        f.state.content.is_some(),
        "Share tests need a content pack (TEST_CONTENT_MANIFEST)"
    );
    let (owner, cookie) = f.account("share-owner").await;
    let share = async |title: &str| {
        let body = json!({"kind":"board","source":{"type":"snapshot","title":title,"levelRef":null,"snapshot":{"parts":[],"zones":[],"connections":[]}}});
        for _ in 0..30 {
            let response = f
                .request("POST", "/v1/shares", Some(&cookie))
                .json(&body)
                .send()
                .await
                .unwrap();
            if response.status() == 503 {
                tokio::time::sleep(std::time::Duration::from_millis(300)).await;
                continue;
            }
            return status(response, 201).await;
        }
        panic!("The share card was not ready");
    };
    let plain = share("A small system").await;
    assert_eq!(plain["titleStatus"], "approved");
    assert_eq!(plain["title"], "A small system");
    let calls = f.calls().await;
    assert_eq!(calls.len(), 1);
    assert_eq!(
        calls[0]["state"],
        json!({"title":"A small system","caption":"","labels":[]})
    );
    for title in [
        "Call +1 (415) 555-1234 now",
        "See https://example.test/board",
        "Mail share-owner@example.test",
        "Built by share-owner",
    ] {
        let held = share(title).await;
        assert_eq!(held["titleStatus"], "held", "{title}");
        assert_ne!(held["title"], title);
        assert!(!held.to_string().contains(title), "{title}");
    }
    let calls = f.calls().await;
    assert_eq!(calls.len(), 1, "Held titles must not reach Jev: {calls:?}");
    assert_private(&calls, &[owner], &["share-owner"]);
    f.close().await;
}
