//! Live HTTP, Postgres, Redis, SMTP, and provider contract tests.
//! Required services are explicit. A missing service fails this suite.
use std::{collections::BTreeMap, net::SocketAddr, sync::Arc};

use axum::{
    Form, Json, Router,
    extract::{Query, State},
    http::{HeaderMap, StatusCode},
    response::{IntoResponse, Redirect, Response as AxumResponse},
    routing::{get, post},
};
use cogore_common::{
    clock::{Clock, ManualClock},
    config::Config,
};
use reqwest::{Client, Response};
use serde_json::{Value, json};
use sqlx::Row;
use tokio::{
    io::{AsyncBufReadExt, AsyncWriteExt, BufReader},
    sync::Mutex,
    task::JoinHandle,
};
use uuid::Uuid;

struct Fixture {
    state: cogore_api::AppState,
    client: Client,
    base: String,
    pool: sqlx::PgPool,
    admin: sqlx::PgPool,
    database: String,
    clock: Arc<ManualClock>,
    mail: Arc<Mutex<Vec<String>>>,
    github: Arc<Mutex<Value>>,
    /// The names of the product events that the API sent.
    visits: Arc<Mutex<Vec<String>>>,
    tasks: Vec<JoinHandle<()>>,
}
type PriorFixture = Box<
    dyn FnOnce(sqlx::PgPool) -> std::pin::Pin<Box<dyn std::future::Future<Output = ()> + Send>>
        + Send,
>;

impl Fixture {
    async fn new() -> Self {
        Self::with_config(vec![]).await
    }
    async fn with_config(extra: Vec<(String, String)>) -> Self {
        Self::with_prior(extra, None).await
    }
    async fn with_prior(extra: Vec<(String, String)>, prior: Option<PriorFixture>) -> Self {
        let database_url = std::env::var("TEST_DATABASE_URL").unwrap_or_else(|_| {
            "postgres://cogore:local-development-only@127.0.0.1:55432/cogore".into()
        });
        let redis_url =
            std::env::var("TEST_REDIS_URL").unwrap_or_else(|_| "redis://127.0.0.1:56379".into());
        let admin = cogore_db::connect(&database_url)
            .await
            .expect("Postgres is required for API integration tests");
        let database = format!("cogore_test_{}", Uuid::now_v7().simple());
        eprintln!("Isolated retention auth database: {database}");
        sqlx::query(sqlx::AssertSqlSafe(format!("CREATE DATABASE {database}")))
            .execute(&admin)
            .await
            .unwrap();
        let (prefix, _) = database_url
            .rsplit_once('/')
            .expect("test database URL needs a database name");
        if let Some(prior) = prior {
            let pool = cogore_db::connect(&format!("{prefix}/{database}"))
                .await
                .unwrap();
            let migrator = sqlx::migrate::Migrator {
                migrations: std::borrow::Cow::Owned(
                    cogore_db::MIGRATOR
                        .iter()
                        .filter(|m| m.version <= 202610030024)
                        .cloned()
                        .collect(),
                ),
                ..sqlx::migrate::Migrator::DEFAULT
            };
            migrator.run(&pool).await.unwrap();
            prior(pool.clone()).await;
            pool.close().await;
        }
        let mail = Arc::new(Mutex::new(Vec::new()));
        let smtp_listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let smtp_port = smtp_listener.local_addr().unwrap().port();
        let received = mail.clone();
        let smtp = tokio::spawn(async move {
            loop {
                let (stream, _) = smtp_listener.accept().await.unwrap();
                let received = received.clone();
                tokio::spawn(async move {
                    let (read, mut write) = stream.into_split();
                    let mut lines = BufReader::new(read).lines();
                    write.write_all(b"220 test.local ESMTP\r\n").await.unwrap();
                    let mut data = false;
                    let mut letter = String::new();
                    while let Some(line) = lines.next_line().await.unwrap() {
                        if data {
                            if line == "." {
                                received.lock().await.push(letter.clone());
                                letter.clear();
                                data = false;
                                write.write_all(b"250 accepted\r\n").await.unwrap();
                            } else {
                                letter.push_str(&line);
                                letter.push('\n');
                            }
                        } else if line == "DATA" {
                            data = true;
                            write.write_all(b"354 send data\r\n").await.unwrap();
                        } else if line == "QUIT" {
                            write.write_all(b"221 bye\r\n").await.unwrap();
                            break;
                        } else {
                            write.write_all(b"250 test.local\r\n").await.unwrap();
                        }
                    }
                });
            }
        });
        async fn turnstile(Form(values): Form<BTreeMap<String, String>>) -> Json<Value> {
            Json(
                json!({"success": values.get("secret").map(String::as_str)==Some("fixture-secret") && values.get("response").map(String::as_str)==Some("fixture-proof")}),
            )
        }
        let github = Arc::new(Mutex::new(
            json!({"id":71,"login":"first-login","emails":[{"email":"github@example.com","verified":true,"primary":true}],"grants":{}}),
        ));
        async fn authorize(
            State(state): State<Arc<Mutex<Value>>>,
            Query(query): Query<BTreeMap<String, String>>,
        ) -> AxumResponse {
            if query.get("client_id").map(String::as_str) != Some("fixture-client")
                || query.get("code_challenge_method").map(String::as_str) != Some("S256")
            {
                return StatusCode::BAD_REQUEST.into_response();
            }
            let code = Uuid::now_v7().to_string();
            state.lock().await["grants"][&code] = json!(query.get("code_challenge").unwrap());
            Redirect::to(&format!(
                "{}?code={code}&state={}",
                query.get("redirect_uri").unwrap(),
                query.get("state").unwrap()
            ))
            .into_response()
        }
        async fn token(
            State(state): State<Arc<Mutex<Value>>>,
            Form(form): Form<BTreeMap<String, String>>,
        ) -> AxumResponse {
            let mut state = state.lock().await;
            let challenge = state["grants"]
                .as_object_mut()
                .unwrap()
                .remove(form.get("code").map(String::as_str).unwrap_or_default());
            let verifier = form
                .get("code_verifier")
                .map(String::as_str)
                .unwrap_or_default();
            let actual =
                cogore_auth::crypto::encode(&cogore_auth::crypto::digest(verifier.as_bytes()));
            if form.get("client_secret").map(String::as_str) != Some("fixture-client-secret")
                || challenge != Some(json!(actual))
            {
                return (
                    StatusCode::BAD_REQUEST,
                    Json(json!({"error":"invalid_grant"})),
                )
                    .into_response();
            }
            Json(json!({"access_token":"fixture-access-token","token_type":"bearer"}))
                .into_response()
        }
        async fn github_user(
            State(state): State<Arc<Mutex<Value>>>,
            headers: HeaderMap,
        ) -> AxumResponse {
            if headers
                .get("authorization")
                .and_then(|value| value.to_str().ok())
                != Some("Bearer fixture-access-token")
            {
                return StatusCode::UNAUTHORIZED.into_response();
            }
            let state = state.lock().await;
            Json(json!({"id":state["id"],"login":state["login"]})).into_response()
        }
        async fn github_emails(
            State(state): State<Arc<Mutex<Value>>>,
            headers: HeaderMap,
        ) -> AxumResponse {
            if headers
                .get("authorization")
                .and_then(|value| value.to_str().ok())
                != Some("Bearer fixture-access-token")
            {
                return StatusCode::UNAUTHORIZED.into_response();
            }
            Json(state.lock().await["emails"].clone()).into_response()
        }
        let provider_listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let provider_url = format!("http://{}", provider_listener.local_addr().unwrap());
        let visits = Arc::new(Mutex::new(Vec::new()));
        let received_visits = visits.clone();
        let visit = move |Json(body): Json<Value>| async move {
            let name = body["events"][0]["event_name"].as_str().unwrap();
            received_visits.lock().await.push(name.to_owned());
            StatusCode::ACCEPTED
        };
        let provider_router = Router::new()
            .route("/visits", post(visit))
            .route("/verify", post(turnstile))
            .route("/authorize", get(authorize))
            .route("/token", post(token))
            .route("/user", get(github_user))
            .route("/user/emails", get(github_emails))
            .with_state(github.clone());
        let provider = tokio::spawn(async move {
            axum::serve(provider_listener, provider_router)
                .await
                .unwrap();
        });
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let base = format!("http://{}", listener.local_addr().unwrap());
        let mut config = Config::from_values(
            [
                ("APP_ENV".into(), "dev".into()),
                ("DATABASE_URL".into(), format!("{prefix}/{database}")),
                ("REDIS_URL".into(), redis_url),
                ("REDIS_NAMESPACE".into(), database.clone()),
                ("PUBLIC_API_URL".into(), base.clone()),
                ("PUBLIC_SITE_URL".into(), "http://localhost:4321".into()),
                ("SMTP_PORT".into(), smtp_port.to_string()),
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
                (
                    "TURNSTILE_VERIFY_URL".into(),
                    format!("{provider_url}/verify"),
                ),
                ("GITHUB_CLIENT_ID".into(), "fixture-client".into()),
                (
                    "GITHUB_CLIENT_SECRET".into(),
                    "fixture-client-secret".into(),
                ),
                (
                    "GITHUB_AUTHORIZE_URL".into(),
                    format!("{provider_url}/authorize"),
                ),
                ("GITHUB_TOKEN_URL".into(), format!("{provider_url}/token")),
                ("GITHUB_API_URL".into(), provider_url.clone()),
            ]
            .into_iter()
            .chain(extra),
        )
        .unwrap();
        if cfg!(feature = "storage-integration-tests") {
            let storage = Config::from_values([
                ("APP_ENV".into(), "dev".into()),
                (
                    "R2_ENDPOINT".into(),
                    std::env::var("TEST_S3_ENDPOINT")
                        .expect("TEST_S3_ENDPOINT is required for storage tests"),
                ),
                (
                    "R2_ACCESS_KEY_ID".into(),
                    std::env::var("TEST_S3_ACCESS_KEY_ID")
                        .expect("TEST_S3_ACCESS_KEY_ID is required"),
                ),
                (
                    "R2_SECRET_ACCESS_KEY".into(),
                    std::env::var("TEST_S3_SECRET_ACCESS_KEY")
                        .expect("TEST_S3_SECRET_ACCESS_KEY is required"),
                ),
            ])
            .unwrap();
            config.r2_endpoint = storage.r2_endpoint;
            config.r2_access_key_id = storage.r2_access_key_id;
            config.r2_secret_access_key = storage.r2_secret_access_key;
        }
        let content_path = std::env::var("TEST_CONTENT_MANIFEST").unwrap_or_else(|_| {
            format!(
                "{}/../../apps/web/public/packs/manifest.json",
                env!("CARGO_MANIFEST_DIR")
            )
        });
        if config.content_pack_path.is_none() && std::path::Path::new(&content_path).exists() {
            config.content_pack_path = Some(content_path);
        }
        let clock = Arc::new(ManualClock::new(1_791_000_000));
        let mut state = cogore_api::AppState::connect(config, clock.clone())
            .await
            .unwrap();
        state.visits = Some(
            cogore_api::http::visits::Visits::to(&format!("{provider_url}/visits"), "fixture-key")
                .unwrap(),
        );
        let pool = state.pool.clone().unwrap();
        let saved_state = state.clone();
        let server = tokio::spawn(async move {
            axum::serve(
                listener,
                cogore_api::app_with_state(state)
                    .unwrap()
                    .into_make_service_with_connect_info::<SocketAddr>(),
            )
            .await
            .unwrap();
        });
        Self {
            state: saved_state,
            client: Client::builder()
                .redirect(reqwest::redirect::Policy::none())
                .build()
                .unwrap(),
            base,
            pool,
            admin,
            database,
            clock,
            mail,
            github,
            visits,
            tasks: vec![server, smtp, provider],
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

    async fn start(&self, email: &str) -> String {
        let count = self.mail.lock().await.len();
        let response = self
            .request("POST", "/v1/auth/email/start", None)
            .json(&json!({"email":email,"locale":"en","turnstile":"fixture-proof"}))
            .send()
            .await
            .unwrap();
        assert_status(response, 202).await;
        let letters = self.mail.lock().await;
        assert_eq!(
            letters.len(),
            count + 1,
            "the SMTP server must receive one message"
        );
        let letter = letters.last().unwrap();
        assert!(letter.contains("multipart/alternative"));
        assert!(!letter.contains("<img"));
        letter
            .lines()
            .find_map(|line| line.strip_prefix("Subject: Your Cogore code: "))
            .expect("localized subject with a code")
            .trim()
            .to_string()
    }

    async fn verify(&self, email: &str, code: &str) -> Response {
        // A new account needs the age answer. A returning account ignores it.
        self.request("POST", "/v1/auth/email/verify", None)
            .json(&json!({"email":email,"code":code,"ageConfirmed":true}))
            .send()
            .await
            .unwrap()
    }

    async fn signin(&self, email: &str) -> String {
        let returning: bool =
            sqlx::query_scalar("SELECT EXISTS(SELECT 1 FROM users WHERE email=$1)")
                .bind(email)
                .fetch_one(&self.pool)
                .await
                .unwrap();
        let code = self.start(email).await;
        let response = self.verify(email, &code).await;
        // New accounts start off the ranks (privacy by default). These fixture players
        // turned "Show me on ranks" on; privacy_http tests the real default.
        if !returning && response.status() == 200 {
            sqlx::query("UPDATE users SET show_on_leaderboards=true WHERE email=$1")
                .bind(email)
                .execute(&self.pool)
                .await
                .unwrap();
        }
        let cookie = response
            .headers()
            .get("set-cookie")
            .map(|header| header.to_str().unwrap().to_owned());
        let body = assert_status(response, 200).await;
        assert_eq!(body["needs2fa"], false);
        let cookie = cookie.expect("session cookie");
        assert!(cookie.contains("HttpOnly; SameSite=Lax; Path=/; Max-Age=15552000"));
        cookie.split(';').next().unwrap().to_string()
    }

    async fn close(self) {
        if let Some(sync) = &self.state.sync {
            sync.crash_for_test().await;
        }
        for task in self.tasks {
            task.abort();
            let _ = task.await;
        }
        if let Some(store) = &self.state.private_storage {
            use object_store::ObjectStoreExt;
            let keys:Vec<String>=sqlx::query_scalar("SELECT DISTINCT payload->>'key' FROM jobs WHERE kind IN ('storage.delete','storage.delete_unclaimed') AND payload->>'bucket'='private'").fetch_all(&self.pool).await.unwrap();
            for key in keys {
                match store.delete(&object_store::path::Path::from(key)).await {
                    Ok(()) | Err(object_store::Error::NotFound { .. }) => {}
                    Err(error) => panic!("test object cleanup failed: {error}"),
                }
            }
        }
        // Each test has its own namespace. Never clear unrelated service keys.
        assert_eq!(self.state.config.redis_namespace, self.database);
        let mut redis = redis::Client::open(self.state.config.redis_url.as_ref().unwrap().expose())
            .unwrap()
            .get_multiplexed_async_connection()
            .await
            .unwrap();
        let mut cursor = 0_u64;
        loop {
            let (next, keys): (u64, Vec<String>) = redis::cmd("SCAN")
                .arg(cursor)
                .arg("MATCH")
                .arg(format!("{}:*", self.database))
                .arg("COUNT")
                .arg(100)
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
            cursor = next;
            if cursor == 0 {
                break;
            }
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

async fn assert_status(response: Response, status: u16) -> Value {
    let actual = response.status().as_u16();
    let text = response.text().await.unwrap();
    assert_eq!(actual, status, "HTTP body: {text}");
    if text.is_empty() {
        Value::Null
    } else {
        serde_json::from_str(&text).expect("JSON response")
    }
}

/// Writes a test pack to one JSON file. One file has no Path build index, and the API accepts a
/// Path challenge stage only with its checked Path pack. Thus the file keeps only the challenges
/// that have no Path stage.
fn write_single_file_pack(file: &std::path::Path, pack: &cogore_content::CorePack) {
    let mut pack = pack.clone();
    pack.challenges.retain(|_, challenge| {
        !challenge
            .stages
            .values()
            .any(|stage| matches!(stage.spec.lab, Some(cogore_content::LabSpec::Path { .. })))
    });
    std::fs::write(file, serde_json::to_vec(&pack).unwrap()).unwrap();
}

#[tokio::test]
async fn concurrent_preferences_save_cannot_restore_omitted_privacy_or_country_fields() {
    let f = Fixture::new().await;
    let cookie = f.signin("privacy-race@example.com").await;
    let user = assert_status(
        f.request("GET", "/v1/me", Some(&cookie))
            .send()
            .await
            .unwrap(),
        200,
    )
    .await;
    let id = Uuid::parse_str(user["id"].as_str().unwrap()).unwrap();
    sqlx::query("UPDATE users SET public_profile=true,country='AM' WHERE id=$1")
        .bind(id)
        .execute(&f.pool)
        .await
        .unwrap();
    let mut lock = f.pool.begin().await.unwrap();
    sqlx::query("SELECT id FROM users WHERE id=$1 FOR UPDATE")
        .bind(id)
        .fetch_one(&mut *lock)
        .await
        .unwrap();
    let opt_out = f
        .request("PATCH", "/v1/me", Some(&cookie))
        .json(&json!({"publicProfile":false,"showOnLeaderboards":false,"country":null}));
    let first = tokio::spawn(async move { opt_out.send().await.unwrap() });
    async fn waiting(f: &Fixture, expected: i64) {
        tokio::time::timeout(std::time::Duration::from_secs(5), async {
            loop {
                let count:i64=sqlx::query_scalar("SELECT count(*) FROM pg_stat_activity WHERE datname=current_database() AND state='active' AND wait_event_type='Lock' AND (query LIKE 'UPDATE users SET locale=%' OR query='SELECT prefs,deleted_at,banned_until FROM users WHERE id=$1 FOR NO KEY UPDATE')").fetch_one(&f.pool).await.unwrap();
                if count >= expected { break; }
                tokio::time::sleep(std::time::Duration::from_millis(10)).await;
            }
        }).await.expect("Both HTTP updates must reach the real held row lock");
    }
    waiting(&f, 1).await;
    let mut prefs = user["prefs"].clone();
    prefs["vibration"] = json!(false);
    let settings = f
        .request("PATCH", "/v1/me", Some(&cookie))
        .json(&json!({"prefs":prefs}));
    let second = tokio::spawn(async move { settings.send().await.unwrap() });
    waiting(&f, 2).await;
    lock.commit().await.unwrap();
    assert_status(first.await.unwrap(), 200).await;
    assert_status(second.await.unwrap(), 200).await;
    let saved = assert_status(
        f.request("GET", "/v1/me", Some(&cookie))
            .send()
            .await
            .unwrap(),
        200,
    )
    .await;
    assert_eq!(saved["publicProfile"], false);
    assert_eq!(saved["showOnLeaderboards"], false);
    assert_eq!(saved["country"], Value::Null);
    assert_eq!(saved["prefs"]["vibration"], false);
    let mut invalid = saved["prefs"].clone();
    invalid["timezone"] = json!("Unknown/Zone");
    assert_status(
        f.request("PATCH", "/v1/me", Some(&cookie))
            .json(&json!({"prefs":invalid}))
            .send()
            .await
            .unwrap(),
        400,
    )
    .await;
    invalid["timezone"] = json!("Asia/Kathmandu");
    let zoned = assert_status(
        f.request("PATCH", "/v1/me", Some(&cookie))
            .json(&json!({"prefs":invalid}))
            .send()
            .await
            .unwrap(),
        200,
    )
    .await;
    assert_eq!(zoned["prefs"]["timezone"], "Asia/Kathmandu");
    assert_eq!(zoned["showOnLeaderboards"], false);
    f.close().await;
}

#[tokio::test]
async fn email_sessions_account_and_storage_are_real() {
    let f = Fixture::new().await;
    assert_status(f.request("GET", "/readyz", None).send().await.unwrap(), 200).await;
    let cookie = f.signin(" Player@EXAMPLE.com ").await;
    let user = assert_status(
        f.request("GET", "/v1/me", Some(&cookie))
            .send()
            .await
            .unwrap(),
        200,
    )
    .await;
    assert_eq!(user["email"], "Player@example.com");
    assert_eq!(user["publicProfile"], false);
    let id = Uuid::parse_str(user["id"].as_str().unwrap()).unwrap();
    let row = sqlx::query("SELECT token_hash FROM sessions WHERE user_id=$1")
        .bind(id)
        .fetch_one(&f.pool)
        .await
        .unwrap();
    assert_eq!(row.get::<Vec<u8>, _>("token_hash").len(), 32);
    assert_ne!(row.get::<Vec<u8>, _>("token_hash"), cookie.as_bytes());
    assert_status(
        f.request("PATCH", "/v1/me", Some(&cookie))
            .json(&json!({"locale":"de","country":"am","publicProfile":true}))
            .send()
            .await
            .unwrap(),
        200,
    )
    .await;
    let saved = assert_status(
        f.request("GET", "/v1/me", Some(&cookie))
            .send()
            .await
            .unwrap(),
        200,
    )
    .await;
    assert_eq!(saved["locale"], "de");
    assert_eq!(saved["country"], "AM");
    let second = f.signin("player@example.com").await;
    assert_ne!(cookie, second);
    let sessions = assert_status(
        f.request("GET", "/v1/me/sessions", Some(&second))
            .send()
            .await
            .unwrap(),
        200,
    )
    .await;
    assert_eq!(sessions["items"].as_array().unwrap().len(), 2);
    let identities = assert_status(
        f.request("GET", "/v1/me/identities", Some(&second))
            .send()
            .await
            .unwrap(),
        200,
    )
    .await;
    assert_eq!(identities["items"].as_array().unwrap().len(), 1);
    let events = assert_status(
        f.request("GET", "/v1/me/security-events", Some(&second))
            .send()
            .await
            .unwrap(),
        200,
    )
    .await;
    assert_eq!(events["items"].as_array().unwrap().len(), 2);
    assert_status(
        f.request("POST", "/v1/auth/logout-all", Some(&second))
            .send()
            .await
            .unwrap(),
        204,
    )
    .await;
    for cookie in [&cookie, &second] {
        assert_status(
            f.request("GET", "/v1/me", Some(cookie))
                .send()
                .await
                .unwrap(),
            401,
        )
        .await;
    }
    f.close().await;
}

#[tokio::test]
async fn codes_expire_lock_out_and_cannot_replay_or_race() {
    let f = Fixture::new().await;
    let old = f.start("resend@example.com").await;
    let current = f.start("resend@example.com").await;
    assert_status(f.verify("resend@example.com", &old).await, 400).await;
    let (a, b) = tokio::join!(
        f.verify("resend@example.com", &current),
        f.verify("resend@example.com", &current)
    );
    let statuses = [a.status().as_u16(), b.status().as_u16()];
    assert!(statuses == [200, 400] || statuses == [400, 200]);
    assert_status(f.verify("resend@example.com", &current).await, 400).await;
    let code = f.start("locked@example.com").await;
    let wrong = if code == "000000" { "000001" } else { "000000" };
    for _ in 0..5 {
        assert_status(f.verify("locked@example.com", wrong).await, 400).await;
    }
    assert_status(f.verify("locked@example.com", &code).await, 400).await;
    let code = f.start("expired@example.com").await;
    f.clock.advance(601);
    assert_status(f.verify("expired@example.com", &code).await, 400).await;
    let active: i64 = sqlx::query_scalar("SELECT count(*) FROM sessions")
        .fetch_one(&f.pool)
        .await
        .unwrap();
    assert_eq!(active, 1);
    f.close().await;
}

#[tokio::test]
async fn server_limits_and_csrf_apply_before_mail_or_session() {
    let f = Fixture::new().await;
    let bad = json!({"email":"limited@example.com","locale":"en","turnstile":"bad-proof"});
    for _ in 0..5 {
        assert_status(
            f.request("POST", "/v1/auth/email/start", None)
                .json(&bad)
                .send()
                .await
                .unwrap(),
            403,
        )
        .await;
    }
    assert!(f.mail.lock().await.is_empty());
    let body = json!({"email":"limited@example.com","locale":"en","turnstile":"fixture-proof"});
    assert_status(
        f.client
            .post(format!("{}/v1/auth/email/start", f.base))
            .json(&body)
            .send()
            .await
            .unwrap(),
        403,
    )
    .await;
    assert_status(
        f.request("POST", "/v1/auth/email/start", None)
            .header("Origin", "https://bad.example")
            .json(&body)
            .send()
            .await
            .unwrap(),
        403,
    )
    .await;
    f.start("limited@example.com").await;
    f.start("limited@example.com").await;
    f.start("limited@example.com").await;
    let problem = assert_status(
        f.request("POST", "/v1/auth/email/start", None)
            .json(&body)
            .send()
            .await
            .unwrap(),
        429,
    )
    .await;
    assert_eq!(problem["code"], "rate.limited");
    assert!(!problem["requestId"].as_str().unwrap().is_empty());
    assert_eq!(f.mail.lock().await.len(), 3);
    f.close().await;
}

#[tokio::test]
async fn sessions_have_owner_scope_and_idle_and_absolute_limits() {
    let f = Fixture::new().await;
    let a = f.signin("a@example.com").await;
    let b = f.signin("b@example.com").await;
    let sessions = assert_status(
        f.request("GET", "/v1/me/sessions", Some(&b))
            .send()
            .await
            .unwrap(),
        200,
    )
    .await;
    let id = sessions["items"][0]["id"].as_str().unwrap();
    assert_status(
        f.request("DELETE", &format!("/v1/me/sessions/{id}"), Some(&a))
            .send()
            .await
            .unwrap(),
        204,
    )
    .await;
    assert_status(
        f.request("GET", "/v1/me", Some(&b)).send().await.unwrap(),
        200,
    )
    .await;
    assert_status(
        f.request("GET", "/v1/me", Some(&format!("{a}; {b}")))
            .send()
            .await
            .unwrap(),
        401,
    )
    .await;
    f.clock.advance(29 * 86400);
    assert_status(
        f.request("GET", "/v1/me", Some(&a)).send().await.unwrap(),
        200,
    )
    .await;
    f.clock.advance(2 * 86400);
    assert_status(
        f.request("GET", "/v1/me", Some(&b)).send().await.unwrap(),
        401,
    )
    .await;
    assert_status(
        f.request("GET", "/v1/me", Some(&a)).send().await.unwrap(),
        200,
    )
    .await;
    for _ in 0..5 {
        f.clock.advance(29 * 86400);
        assert_status(
            f.request("GET", "/v1/me", Some(&a)).send().await.unwrap(),
            200,
        )
        .await;
    }
    f.clock.advance(5 * 86400);
    assert_status(
        f.request("GET", "/v1/me", Some(&a)).send().await.unwrap(),
        401,
    )
    .await;
    f.close().await;
}

#[tokio::test]
async fn guest_progress_merges_best_without_creating_ranked_runs() {
    let f = Fixture::new().await;
    let cookie = f.signin("progress@example.com").await;
    let report = cogore_sim::report::TestReport {
        pass: true,
        stars: 2,
        cost_usd_month: 20.0,
        p99_ms: 30.0,
        parts: 2,
        ..Default::default()
    };
    let mut entry = json!({"levelRef":"signal-01","bestReport":report,"stars":2,"bestCost":20.0,"bestP99":30.0,"bestParts":2,"attempts":2,"firstPassAt":null,"updatedAt":"2026-10-03T00:00:00Z"});
    let guest = Uuid::now_v7().to_string();
    let path = "/v1/me/progress/claim";
    let result = assert_status(
        f.request("POST", path, Some(&cookie))
            .json(&json!({"guestId":guest,"entries":[entry]}))
            .send()
            .await
            .unwrap(),
        200,
    )
    .await;
    assert_eq!(result["entries"][0]["stars"], 2);
    entry["stars"] = json!(1);
    entry["bestReport"]["stars"] = json!(1);
    let result = assert_status(
        f.request("POST", path, Some(&cookie))
            .json(&json!({"guestId":guest,"entries":[entry]}))
            .send()
            .await
            .unwrap(),
        200,
    )
    .await;
    assert_eq!(result["entries"][0]["stars"], 2);
    let runs: i64 = sqlx::query_scalar("SELECT count(*) FROM runs")
        .fetch_one(&f.pool)
        .await
        .unwrap();
    assert_eq!(runs, 0);
    let verified: bool = sqlx::query_scalar("SELECT verified FROM progress")
        .fetch_one(&f.pool)
        .await
        .unwrap();
    assert!(!verified);
    f.close().await;
}

fn response_cookie(response: &Response) -> String {
    response
        .headers()
        .get("set-cookie")
        .expect("rotated cookie")
        .to_str()
        .unwrap()
        .split(';')
        .next()
        .unwrap()
        .to_string()
}

#[tokio::test]
async fn magic_link_is_independent_single_use_and_has_no_open_redirect() {
    let f = Fixture::new().await;
    let code = f.start("magic@example.com").await;
    let letter = f
        .mail
        .lock()
        .await
        .last()
        .unwrap()
        .replace("=\n", "")
        .replace("=3D", "=");
    let link = letter
        .lines()
        .find_map(|line| line.strip_prefix("Sign in: "))
        .expect("plain text magic link");
    let token = link.split("#t=").nth(1).unwrap();
    let preview = assert_status(
        f.request("POST", "/v1/auth/email/link/preview", None)
            .json(&json!({"t":token}))
            .send()
            .await
            .unwrap(),
        200,
    )
    .await;
    assert_eq!(preview["maskedEmail"], "m***@example.com");
    assert!(preview.get("email").is_none());
    let compatibility = format!("{}/v1/auth/email/link?t={token}", f.base);
    let response = f.client.get(&compatibility).send().await.unwrap();
    assert_eq!(response.status(), 303);
    assert_eq!(response.headers()["location"], link);
    assert!(response.headers().get("set-cookie").is_none());
    let consumed: bool = sqlx::query_scalar(
        "SELECT consumed_at IS NOT NULL FROM email_codes ORDER BY created_at DESC LIMIT 1",
    )
    .fetch_one(&f.pool)
    .await
    .unwrap();
    assert!(!consumed);
    assert_eq!(
        f.client
            .post(format!("{}/v1/auth/email/link", f.base))
            .json(&json!({"t":token}))
            .send()
            .await
            .unwrap()
            .status(),
        403
    );
    let response = f
        .request("POST", "/v1/auth/email/link", None)
        .json(&json!({"t":token,"ageConfirmed":true}))
        .send()
        .await
        .unwrap();
    let cookie = response_cookie(&response);
    assert_status(response, 200).await;
    assert_status(
        f.request("GET", "/v1/me", Some(&cookie))
            .send()
            .await
            .unwrap(),
        200,
    )
    .await;
    assert_status(
        f.request("POST", "/v1/auth/email/link", None)
            .json(&json!({"t":token}))
            .send()
            .await
            .unwrap(),
        400,
    )
    .await;
    assert_status(f.verify("magic@example.com", &code).await, 400).await;
    f.close().await;
}

#[tokio::test]
async fn totp_recovery_and_step_up_have_single_use_proofs_and_rotate_sessions() {
    use cogore_common::clock::Clock;
    let f = Fixture::new().await;
    let first = f.signin("mfa@example.com").await;
    email_step_up(&f, &first).await;
    let setup = assert_status(
        f.request("POST", "/v1/me/totp/setup", Some(&first))
            .send()
            .await
            .unwrap(),
        200,
    )
    .await;
    assert!(setup["qrSvg"].as_str().unwrap().contains("<svg"));
    let secret = totp_rs::Secret::try_from_base32(setup["secret"].as_str().unwrap()).unwrap();
    let totp = totp_rs::Builder::new().with_secret(secret).build().unwrap();
    let code = totp.generate(f.clock.unix_seconds() as u64).to_string();
    let response = f
        .request("POST", "/v1/me/totp/confirm", Some(&first))
        .json(&json!({"code":code}))
        .send()
        .await
        .unwrap();
    let rotated = response_cookie(&response);
    let codes = assert_status(response, 200).await;
    assert_eq!(codes["codes"].as_array().unwrap().len(), 10);
    assert_ne!(rotated, first);
    assert_status(
        f.request("GET", "/v1/me", Some(&first))
            .send()
            .await
            .unwrap(),
        401,
    )
    .await;
    let user = assert_status(
        f.request("GET", "/v1/me", Some(&rotated))
            .send()
            .await
            .unwrap(),
        200,
    )
    .await;
    assert_eq!(user["mfaEnabled"], true);
    let stored: Vec<u8> = sqlx::query_scalar("SELECT secret_enc FROM totp_secrets")
        .fetch_one(&f.pool)
        .await
        .unwrap();
    assert_ne!(stored, totp.secret().as_bytes());
    let hashes: Vec<String> = sqlx::query_scalar("SELECT code_hash FROM recovery_codes")
        .fetch_all(&f.pool)
        .await
        .unwrap();
    assert!(hashes.iter().all(|hash| hash.starts_with("$argon2id$")));
    assert_status(
        f.request("DELETE", "/v1/me/totp", Some(&rotated))
            .send()
            .await
            .unwrap(),
        403,
    )
    .await;
    assert_status(
        f.request("POST", "/v1/me/step-up/email/start", Some(&rotated))
            .json(&json!({"turnstile":"fixture-proof"}))
            .send()
            .await
            .unwrap(),
        400,
    )
    .await;
    let email_code = f.start("mfa@example.com").await;
    let response = f.verify("mfa@example.com", &email_code).await;
    assert!(response.headers().get("set-cookie").is_none());
    let pending = assert_status(response, 200).await;
    assert_eq!(pending["needs2fa"], true);
    let proof = json!({"pendingToken":pending["pendingToken"],"method":"totp","code":code});
    assert_status(
        f.request("POST", "/v1/auth/2fa/verify", None)
            .json(&proof)
            .send()
            .await
            .unwrap(),
        400,
    )
    .await;
    f.clock.advance(30);
    let next_code = totp.generate(f.clock.unix_seconds() as u64).to_string();
    let proof = json!({"pendingToken":pending["pendingToken"],"method":"totp","code":next_code});
    let response = f
        .request("POST", "/v1/auth/2fa/verify", None)
        .json(&proof)
        .send()
        .await
        .unwrap();
    let strong = response_cookie(&response);
    assert_status(response, 200).await;
    assert_status(
        f.request("POST", "/v1/auth/2fa/verify", None)
            .json(&proof)
            .send()
            .await
            .unwrap(),
        400,
    )
    .await;
    f.clock.advance(16 * 60);
    let email_code = f.start("mfa@example.com").await;
    let pending = assert_status(f.verify("mfa@example.com", &email_code).await, 200).await;
    let proof = json!({"pendingToken":pending["pendingToken"],"method":"recovery","code":codes["codes"][0]});
    let response = f
        .request("POST", "/v1/auth/2fa/verify", None)
        .json(&proof)
        .send()
        .await
        .unwrap();
    assert_status(response, 200).await;
    let used: i64 =
        sqlx::query_scalar("SELECT count(*) FROM recovery_codes WHERE used_at IS NOT NULL")
            .fetch_one(&f.pool)
            .await
            .unwrap();
    assert_eq!(used, 1);
    f.clock.advance(30);
    let code = totp.generate(f.clock.unix_seconds() as u64).to_string();
    assert_status(
        f.request("POST", "/v1/me/step-up", Some(&strong))
            .json(&json!({"method":"totp","code":code}))
            .send()
            .await
            .unwrap(),
        200,
    )
    .await;
    let replacement = assert_status(
        f.request("POST", "/v1/me/recovery-codes/regenerate", Some(&strong))
            .send()
            .await
            .unwrap(),
        200,
    )
    .await;
    assert_ne!(replacement["codes"], codes["codes"]);
    f.clock.advance(601);
    assert_status(
        f.request("DELETE", "/v1/me/totp", Some(&strong))
            .send()
            .await
            .unwrap(),
        403,
    )
    .await;
    let code = totp.generate(f.clock.unix_seconds() as u64).to_string();
    assert_status(
        f.request("POST", "/v1/me/step-up", Some(&strong))
            .json(&json!({"method":"totp","code":code}))
            .send()
            .await
            .unwrap(),
        200,
    )
    .await;
    let response = f
        .request("DELETE", "/v1/me/totp", Some(&strong))
        .send()
        .await
        .unwrap();
    let final_cookie = response_cookie(&response);
    assert_status(response, 204).await;
    let user = assert_status(
        f.request("GET", "/v1/me", Some(&final_cookie))
            .send()
            .await
            .unwrap(),
        200,
    )
    .await;
    assert_eq!(user["mfaEnabled"], false);
    assert_status(
        f.request("GET", "/v1/me", Some(&strong))
            .send()
            .await
            .unwrap(),
        401,
    )
    .await;
    f.close().await;
}

#[tokio::test]
async fn email_step_up_cannot_use_a_signin_code() {
    let f = Fixture::new().await;
    let cookie = f.signin("step@example.com").await;
    let signin_code = f.start("step@example.com").await;
    assert_status(
        f.request("POST", "/v1/me/step-up", Some(&cookie))
            .json(&json!({"method":"email","code":signin_code}))
            .send()
            .await
            .unwrap(),
        400,
    )
    .await;
    assert_status(
        f.request("POST", "/v1/me/step-up/email/start", Some(&cookie))
            .json(&json!({"turnstile":"fixture-proof"}))
            .send()
            .await
            .unwrap(),
        202,
    )
    .await;
    let code = f
        .mail
        .lock()
        .await
        .last()
        .unwrap()
        .lines()
        .find_map(|line| line.strip_prefix("Subject: Your Cogore code: "))
        .unwrap()
        .trim()
        .to_owned();
    let proof = json!({"method":"email","code":code});
    assert_status(
        f.request("POST", "/v1/me/step-up", Some(&cookie))
            .json(&proof)
            .send()
            .await
            .unwrap(),
        200,
    )
    .await;
    assert_status(
        f.request("POST", "/v1/me/step-up", Some(&cookie))
            .json(&proof)
            .send()
            .await
            .unwrap(),
        400,
    )
    .await;
    f.close().await;
}

const SITE: &str = "http://localhost:4321";
/// One trip through GitHub: the start route, the provider and the callback.
/// Gives the site path of the last redirect and the session cookie, if one came.
async fn github_trip(
    f: &Fixture,
    start: &str,
    session: Option<&str>,
    callback_session: Option<&str>,
) -> (String, Option<String>) {
    let start = f.request("GET", start, session).send().await.unwrap();
    assert_eq!(start.status(), 303);
    let mut cookie = response_cookie(&start);
    let authorization = start.headers()["location"].to_str().unwrap();
    assert!(authorization.contains("code_challenge_method=S256"));
    assert!(authorization.contains("scope=user%3Aemail"));
    assert!(!authorization.contains("read%3Auser"));
    let provider = f.client.get(authorization).send().await.unwrap();
    let callback = provider.headers()["location"].to_str().unwrap();
    if let Some(session) = callback_session {
        cookie = format!("{session}; {cookie}");
    }
    github_landing(
        f.client
            .get(callback)
            .header("Cookie", cookie)
            .send()
            .await
            .unwrap(),
    )
}
fn github_landing(response: Response) -> (String, Option<String>) {
    assert_eq!(response.status(), 303);
    let cookies: Vec<&str> = response
        .headers()
        .get_all("set-cookie")
        .iter()
        .map(|value| value.to_str().unwrap())
        .collect();
    assert!(
        cookies
            .iter()
            .any(|value| value.starts_with("cg_oauth=;") && value.contains("Max-Age=0"))
    );
    let session = cookies
        .iter()
        .find(|value| value.starts_with("cg_session="))
        .map(|value| value.split(';').next().unwrap().to_owned());
    let location = response.headers()["location"].to_str().unwrap();
    (location.strip_prefix(SITE).unwrap().to_owned(), session)
}
async fn github_identity(f: &Fixture) -> Option<(Uuid, String)> {
    sqlx::query_as("SELECT user_id,provider_login FROM identities WHERE provider='github'")
        .fetch_optional(&f.pool)
        .await
        .unwrap()
}
async fn my_id(f: &Fixture, cookie: &str) -> Uuid {
    let me = f.request("GET", "/v1/me", Some(cookie)).send().await;
    let me = assert_status(me.unwrap(), 200).await;
    me["id"].as_str().unwrap().parse().unwrap()
}
async fn last_code(f: &Fixture) -> String {
    let letters = f.mail.lock().await;
    let letter = letters.last().unwrap();
    assert!(!letter.contains("/signin/link#t="));
    letter
        .lines()
        .find_map(|line| line.strip_prefix("Subject: Your Cogore code: "))
        .unwrap()
        .trim()
        .to_owned()
}
fn github_flow(path: &str) -> String {
    path.split_once("#github=confirm&flow=")
        .unwrap_or_else(|| panic!("no confirm step in {path}"))
        .1
        .to_owned()
}
async fn github_confirm(f: &Fixture, flow: &str, code: &str) -> Response {
    f.request("POST", "/v1/auth/github/confirm", None)
        .json(&json!({"flow":flow,"code":code}))
        .send()
        .await
        .unwrap()
}

#[tokio::test]
async fn github_joins_an_account_with_the_same_email_only_after_a_code() {
    let f = Fixture::new().await;
    let existing = f.signin("github@example.com").await;
    let user = my_id(&f, &existing).await;
    let from = "/v1/auth/github/start?return_to=/signin/link%3Ffrom%3D%252Fmap%23complete";
    let (path, session) = github_trip(&f, from, None, None).await;
    assert!(path.starts_with("/signin/link?from=%2Fmap#github=confirm&flow="));
    assert!(session.is_none(), "no session before the code");
    assert!(
        github_identity(&f).await.is_none(),
        "no link before the code"
    );
    let flow = github_flow(&path);
    let code = last_code(&f).await;
    let wrong = if code == "000000" { "000001" } else { "000000" };
    assert_status(github_confirm(&f, &flow, wrong).await, 400).await;
    assert_status(github_confirm(&f, "not-a-flow", &code).await, 400).await;
    // The code connects GitHub and does nothing else.
    assert_status(f.verify("github@example.com", &code).await, 400).await;
    assert!(github_identity(&f).await.is_none());
    let done = github_confirm(&f, &flow, &code).await;
    let cookie = response_cookie(&done);
    assert_status(done, 200).await;
    assert_eq!(my_id(&f, &cookie).await, user);
    assert_eq!(
        github_identity(&f).await,
        Some((user, "first-login".into()))
    );
    assert_status(github_confirm(&f, &flow, &code).await, 400).await;

    // Later sign-ins use the GitHub id: no code, and a new login name is saved.
    f.github.lock().await["login"] = json!("renamed-login");
    let mails = f.mail.lock().await.len();
    let (path, session) = github_trip(&f, "/v1/auth/github/start", None, None).await;
    assert_eq!(path, "/");
    assert_eq!(my_id(&f, &session.unwrap()).await, user);
    assert_eq!(f.mail.lock().await.len(), mails);
    assert_eq!(
        github_identity(&f).await,
        Some((user, "renamed-login".into()))
    );
    let notices: i64 = sqlx::query_scalar("SELECT count(*) FROM jobs WHERE kind='account.security_notice' AND payload->>'kind'='github.linked'")
        .fetch_one(&f.pool)
        .await
        .unwrap();
    assert_eq!(notices, 1);

    // A second GitHub account with this email does not join.
    f.github.lock().await["id"] = json!(72);
    let (path, session) = github_trip(&f, "/v1/auth/github/start", None, None).await;
    assert_eq!(path, "/signin/link#github=other");
    assert!(session.is_none());

    // The flow rows hold no access token.
    let states: Vec<Value> = sqlx::query_scalar("SELECT state FROM auth_flows")
        .fetch_all(&f.pool)
        .await
        .unwrap();
    assert!(
        states
            .iter()
            .all(|state| !state.to_string().contains("fixture-access-token"))
    );
    f.close().await;
}

#[tokio::test]
async fn github_confirm_expires_and_locks_after_wrong_codes() {
    let f = Fixture::new().await;
    f.signin("github@example.com").await;
    let (path, _) = github_trip(&f, "/v1/auth/github/start", None, None).await;
    let flow = github_flow(&path);
    let code = last_code(&f).await;
    let wrong = if code == "000000" { "000001" } else { "000000" };
    for _ in 0..5 {
        assert_status(github_confirm(&f, &flow, wrong).await, 400).await;
    }
    assert_status(github_confirm(&f, &flow, &code).await, 400).await;
    let (path, _) = github_trip(&f, "/v1/auth/github/start", None, None).await;
    let flow = github_flow(&path);
    let code = last_code(&f).await;
    f.clock.advance(601);
    assert_status(github_confirm(&f, &flow, &code).await, 400).await;
    assert!(github_identity(&f).await.is_none());
    f.close().await;
}

#[tokio::test]
async fn github_stops_on_a_page_with_a_reason() {
    let f = Fixture::new().await;
    let start = f
        .request("GET", "/v1/auth/github/start?age_confirmed=true", None)
        .send()
        .await
        .unwrap();
    let cookie = response_cookie(&start);
    let provider = f
        .client
        .get(start.headers()["location"].to_str().unwrap())
        .send()
        .await
        .unwrap();
    let callback = provider.headers()["location"].to_str().unwrap().to_owned();
    let bare = format!("{}/v1/auth/github/callback", f.base);
    for (url, cookie, reason) in [
        (callback.as_str(), "cg_oauth=wrong", "expired"),
        (callback.as_str(), "other=1", "expired"),
        (&callback, "cg_oauth=a; cg_oauth=b", "expired"),
        (&bare, cookie.as_str(), "expired"),
        (
            &format!("{bare}?error=access_denied&state=x"),
            &cookie,
            "cancelled",
        ),
        (
            &format!("{bare}?error=application_suspended"),
            &cookie,
            "unavailable",
        ),
    ] {
        let response = f.client.get(url).header("Cookie", cookie).send().await;
        let (path, session) = github_landing(response.unwrap());
        assert_eq!(path, format!("/signin/link#github={reason}"));
        assert!(session.is_none());
    }
    // The right browser still finishes, once.
    for path in ["/", "/signin/link#github=expired"] {
        let response = f.client.get(&callback).header("Cookie", &cookie).send();
        assert_eq!(github_landing(response.await.unwrap()).0, path);
    }
    // An address that is not primary, not verified or takes no mail makes no account.
    f.github.lock().await["id"] = json!(90);
    let other = json!({"email":"second@example.com","verified":true,"primary":false});
    for first in [
        json!({"email":"new@example.com","verified":false,"primary":true}),
        json!({"email":"90+new@users.noreply.github.com","verified":true,"primary":true}),
    ] {
        f.github.lock().await["emails"] = json!([first, other]);
        let trip = "/v1/auth/github/start?age_confirmed=true";
        let (path, session) = github_trip(&f, trip, None, None).await;
        assert_eq!(path, "/signin/link#github=email");
        assert!(session.is_none());
    }
    let users: i64 = sqlx::query_scalar("SELECT count(*) FROM users")
        .fetch_one(&f.pool)
        .await
        .unwrap();
    assert_eq!(users, 1);
    for path in [
        "https://bad.example",
        "/\u{1}",
        "/\t",
        "//x",
        "/\\x",
        &format!("/{}", "x".repeat(600)),
    ] {
        let mut url = reqwest::Url::parse(&format!("{}/v1/auth/github/start", f.base)).unwrap();
        url.query_pairs_mut().append_pair("return_to", path);
        assert_status(f.client.get(url).send().await.unwrap(), 400).await;
    }
    f.close().await;
}

#[tokio::test]
async fn github_only_accounts_can_step_up_unlink_and_come_back_from_deletion() {
    let f = Fixture::new().await;
    let trip = "/v1/auth/github/start?age_confirmed=true";
    let (_, session) = github_trip(&f, trip, None, None).await;
    let cookie = session.unwrap();
    let user = my_id(&f, &cookie).await;
    // The step-up code goes to the verified GitHub address.
    email_step_up(&f, &cookie).await;
    let answer = f.request("DELETE", "/v1/me", Some(&cookie)).send().await;
    assert!(answer.unwrap().status().is_success());
    let deleted = "SELECT deleted_at IS NOT NULL FROM users WHERE id=$1";
    let gone: bool = sqlx::query_scalar(deleted)
        .bind(user)
        .fetch_one(&f.pool)
        .await
        .unwrap();
    assert!(gone);
    // A sign-in in the seven days keeps the account.
    let (_, session) = github_trip(&f, "/v1/auth/github/start", None, None).await;
    let cookie = session.unwrap();
    assert_eq!(my_id(&f, &cookie).await, user);
    let gone: bool = sqlx::query_scalar(deleted)
        .bind(user)
        .fetch_one(&f.pool)
        .await
        .unwrap();
    assert!(!gone);
    // Unlink needs a step-up. The email code still opens the account.
    let unlink = || f.request("DELETE", "/v1/me/identities/github", Some(&cookie));
    assert_status(unlink().send().await.unwrap(), 403).await;
    email_step_up(&f, &cookie).await;
    assert_eq!(unlink().send().await.unwrap().status(), 204);
    assert!(github_identity(&f).await.is_none());
    let again = f.signin("github@example.com").await;
    assert_eq!(my_id(&f, &again).await, user);
    // A deleted account leaves no GitHub id, so GitHub starts a new one.
    sqlx::query("DELETE FROM users WHERE id=$1")
        .bind(user)
        .execute(&f.pool)
        .await
        .unwrap();
    let (path, _) = github_trip(&f, "/v1/auth/github/start", None, None).await;
    assert_eq!(path, "/signin/link#age=github");
    f.close().await;
}

#[tokio::test]
async fn github_connects_from_settings_to_the_same_session_only() {
    let f = Fixture::new().await;
    let cookie = f.signin("member@example.test").await;
    let user = my_id(&f, &cookie).await;
    let start = "/v1/me/identities/github/start?return_to=/settings";
    let early = f.request("GET", start, Some(&cookie)).send().await.unwrap();
    assert_status(early, 403).await;
    email_step_up(&f, &cookie).await;
    let other = f.signin("other@example.test").await;
    for wrong in [None, Some(other.as_str())] {
        let (path, session) = github_trip(&f, start, Some(&cookie), wrong).await;
        assert_eq!(path, "/signin/link#github=expired");
        assert!(session.is_none());
    }
    assert!(github_identity(&f).await.is_none());
    // The session stays, and no code is needed: the member proved both sides.
    let (path, session) = github_trip(&f, start, Some(&cookie), Some(&cookie)).await;
    assert_eq!(path, "/settings");
    assert!(session.is_none());
    assert_eq!(
        github_identity(&f).await,
        Some((user, "first-login".into()))
    );
    // The same GitHub account cannot join a second account.
    email_step_up(&f, &other).await;
    let (path, _) = github_trip(&f, start, Some(&other), Some(&other)).await;
    assert_eq!(path, "/signin/link#github=taken");
    assert_eq!(github_identity(&f).await.unwrap().0, user);
    f.close().await;
}

#[tokio::test]
async fn github_sign_in_is_optional_and_email_works_alone() {
    let on = Fixture::new().await;
    let methods = assert_status(
        on.request("GET", "/v1/auth/methods", None)
            .send()
            .await
            .unwrap(),
        200,
    )
    .await;
    assert_eq!(methods, json!({"github": true}));
    on.close().await;

    let f = Fixture::with_config(vec![
        ("GITHUB_CLIENT_ID".into(), String::new()),
        ("GITHUB_CLIENT_SECRET".into(), String::new()),
    ])
    .await;
    assert!(!f.state.config.github_enabled());
    let methods = assert_status(
        f.request("GET", "/v1/auth/methods", None)
            .send()
            .await
            .unwrap(),
        200,
    )
    .await;
    assert_eq!(methods, json!({"github": false}));
    let cookie = f.signin("email-only@example.test").await;
    let user = assert_status(
        f.request("GET", "/v1/me", Some(&cookie))
            .send()
            .await
            .unwrap(),
        200,
    )
    .await;
    assert_eq!(user["email"], "email-only@example.test");
    // Every GitHub route says "not configured" first, also for input that is
    // otherwise invalid.
    for (path, session) in [
        ("/v1/auth/github/start", None),
        (
            "/v1/auth/github/start?return_to=//bad&age_confirmed=maybe",
            None,
        ),
        ("/v1/auth/github/callback", None),
        ("/v1/auth/github/callback?code=fixture&state=fixture", None),
        ("/v1/me/identities/github/start", Some(cookie.as_str())),
        ("/v1/me/identities/github/start", None),
    ] {
        let response = f.request("GET", path, session).send().await.unwrap();
        assert!(response.headers().get("set-cookie").is_none(), "{path}");
        let problem = assert_status(response, 503).await;
        assert_eq!(problem["code"], "service.not_configured", "{path}");
    }
    let flows: i64 = sqlx::query_scalar("SELECT count(*) FROM auth_flows WHERE kind='github'")
        .fetch_one(&f.pool)
        .await
        .unwrap();
    assert_eq!(flows, 0);
    // Unlink does not call GitHub, so it stays available.
    let unlink = f
        .request("DELETE", "/v1/me/identities/github", Some(&cookie))
        .send()
        .await
        .unwrap();
    assert_ne!(unlink.status(), 503);
    f.close().await;
}

#[tokio::test]
async fn recovery_wait_is_scoped_and_cannot_finish_early_or_twice() {
    let f = Fixture::new().await;
    let (cookie, _, _) = b2_security::totp_account(&f, "recover@example.com").await;
    f.clock.advance(16 * 60);
    assert_status(
        f.request("POST", "/v1/auth/recovery/start", None)
            .json(&json!({"email":"recover@example.com","locale":"en","turnstile":"fixture-proof"}))
            .send()
            .await
            .unwrap(),
        202,
    )
    .await;
    let code = f
        .mail
        .lock()
        .await
        .last()
        .unwrap()
        .lines()
        .find_map(|line| line.strip_prefix("Subject: Your Cogore code: "))
        .unwrap()
        .trim()
        .to_owned();
    let wait = assert_status(
        f.request("POST", "/v1/auth/recovery/verify", None)
            .json(&json!({"email":"recover@example.com","code":code}))
            .send()
            .await
            .unwrap(),
        202,
    )
    .await;
    let token = wait["recoveryToken"].as_str().unwrap();
    let status = assert_status(
        f.request("POST", "/v1/auth/recovery/status", None)
            .json(&json!({"recoveryToken":token}))
            .send()
            .await
            .unwrap(),
        200,
    )
    .await;
    assert_eq!(status["state"], "waiting");
    assert_status(
        f.request("GET", "/v1/me", Some(&format!("cg_session={token}")))
            .send()
            .await
            .unwrap(),
        401,
    )
    .await;
    let body = json!({"recoveryToken":token,"code":code});
    assert_status(
        f.request("POST", "/v1/auth/recovery/finish", None)
            .json(&body)
            .send()
            .await
            .unwrap(),
        400,
    )
    .await;
    f.clock.advance(72 * 3600 - 1);
    assert_status(
        f.request("POST", "/v1/auth/recovery/finish", None)
            .json(&body)
            .send()
            .await
            .unwrap(),
        400,
    )
    .await;
    f.clock.advance(1);
    let status = assert_status(
        f.request("POST", "/v1/auth/recovery/status", None)
            .json(&json!({"recoveryToken":token}))
            .send()
            .await
            .unwrap(),
        200,
    )
    .await;
    assert_eq!(status["state"], "ready");
    // The code which started recovery cannot finish it, even after the wait.
    assert_status(
        f.request("POST", "/v1/auth/recovery/finish", None)
            .json(&body)
            .send()
            .await
            .unwrap(),
        400,
    )
    .await;
    assert_status(
        f.request("POST", "/v1/auth/recovery/finish/start", None)
            .json(&json!({"recoveryToken":token,"turnstile":"fixture-proof","locale":"en"}))
            .send()
            .await
            .unwrap(),
        202,
    )
    .await;
    let fresh = f
        .mail
        .lock()
        .await
        .last()
        .unwrap()
        .lines()
        .find_map(|line| line.strip_prefix("Subject: Your Cogore code: "))
        .unwrap()
        .trim()
        .to_owned();
    let after = assert_status(
        f.request("POST", "/v1/auth/recovery/status", None)
            .json(&json!({"recoveryToken":token}))
            .send()
            .await
            .unwrap(),
        200,
    )
    .await;
    assert_eq!(after["eligibleAt"], wait["eligibleAt"]);
    let body = json!({"recoveryToken":token,"code":fresh});
    let response = f
        .request("POST", "/v1/auth/recovery/finish", None)
        .json(&body)
        .send()
        .await
        .unwrap();
    let recovered = response_cookie(&response);
    let completed = assert_status(response, 200).await;
    assert_eq!(completed["user"]["mfaEnabled"], false);
    let remaining:i64=sqlx::query_scalar("SELECT (SELECT count(*) FROM totp_secrets)+(SELECT count(*) FROM recovery_codes)+(SELECT count(*) FROM passkeys)").fetch_one(&f.pool).await.unwrap();
    assert_eq!(remaining, 0);
    assert_status(
        f.request("GET", "/v1/me", Some(&cookie))
            .send()
            .await
            .unwrap(),
        401,
    )
    .await;
    assert_status(
        f.request("GET", "/v1/me", Some(&recovered))
            .send()
            .await
            .unwrap(),
        200,
    )
    .await;
    assert_status(
        f.request("POST", "/v1/auth/recovery/finish", None)
            .json(&body)
            .send()
            .await
            .unwrap(),
        400,
    )
    .await;
    f.close().await;
}

fn run_request() -> Value {
    let path = std::env::var("TEST_CONTENT_MANIFEST").unwrap_or_else(|_| {
        format!(
            "{}/../../apps/web/public/packs/manifest.json",
            env!("CARGO_MANIFEST_DIR")
        )
    });
    let pack = cogore_api::content::load(std::path::Path::new(&path))
        .expect("Build the Signal01 content pack before API tests");
    let built = pack.levels.get("signal-01").unwrap();
    let board: cogore_content::BoardSnapshot = serde_json::from_str(include_str!(
        "../../../packages/content/levels/signal/signal-01.ref.json"
    ))
    .unwrap();
    let simulator = cogore_sim::Simulator::new(
        pack.catalog.clone(),
        pack.protocols.clone(),
        pack.network.clone(),
        pack.prices[&built.spec.price_table].clone(),
    );
    let input = cogore_sim::SimInput {
        level: built.spec.clone(),
        board: board.clone(),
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
    assert!(report.pass);
    json!({"levelRef":"signal-01","board":board,"seed":built.spec.seed.to_string(),"mode":"ranked","clientReport":report,"durationMs":12000,"hintTier":0,"checkpoints":[]})
}

#[tokio::test]
async fn server_verifies_runs_and_keeps_guest_claims_and_false_reports_out_of_ranks() {
    let f = Fixture::new().await;
    let a = f.signin("run-a@example.com").await;
    let b = f.signin("run-b@example.com").await;
    let valid = run_request();
    assert_status(
        f.request("GET", "/v1/levels/signal-01/top", Some(&b))
            .send()
            .await
            .unwrap(),
        403,
    )
    .await;
    let mut false_report = valid.clone();
    false_report["clientReport"]["p99Ms"] = json!(0.00001);
    assert_status(
        f.request("POST", "/v1/runs", Some(&a))
            .json(&false_report)
            .send()
            .await
            .unwrap(),
        409,
    )
    .await;
    let false_count: i64 = sqlx::query_scalar("SELECT count(*) FROM runs WHERE NOT verified")
        .fetch_one(&f.pool)
        .await
        .unwrap();
    assert_eq!(false_count, 1);
    let ranked: i64 = sqlx::query_scalar("SELECT count(*) FROM verified_level_bests")
        .fetch_one(&f.pool)
        .await
        .unwrap();
    assert_eq!(ranked, 0);
    let mut changed_par = valid.clone();
    changed_par["par"] = json!({"costUsdMonth":999999});
    assert_status(
        f.request("POST", "/v1/runs", Some(&a))
            .json(&changed_par)
            .send()
            .await
            .unwrap(),
        400,
    )
    .await;
    let mut changed_seed = valid.clone();
    changed_seed["seed"] = json!("42");
    assert_status(
        f.request("POST", "/v1/runs", Some(&a))
            .json(&changed_seed)
            .send()
            .await
            .unwrap(),
        400,
    )
    .await;
    let first = assert_status(
        f.request("POST", "/v1/runs", Some(&a))
            .json(&valid)
            .send()
            .await
            .unwrap(),
        201,
    )
    .await;
    assert_eq!(first["verified"], true);
    assert_eq!(first["report"], valid["clientReport"]);
    let user = assert_status(
        f.request("GET", "/v1/me", Some(&a)).send().await.unwrap(),
        200,
    )
    .await;
    let xp = user["xp"].as_u64().unwrap();
    assert!(xp >= 50);
    assert_status(
        f.request("POST", "/v1/runs", Some(&a))
            .json(&valid)
            .send()
            .await
            .unwrap(),
        201,
    )
    .await;
    let user = assert_status(
        f.request("GET", "/v1/me", Some(&a)).send().await.unwrap(),
        200,
    )
    .await;
    assert_eq!(user["xp"], xp);
    assert_status(
        f.request("POST", "/v1/runs", Some(&b))
            .json(&valid)
            .send()
            .await
            .unwrap(),
        201,
    )
    .await;
    let top = assert_status(
        f.request("GET", "/v1/levels/signal-01/top", Some(&b))
            .send()
            .await
            .unwrap(),
        200,
    )
    .await;
    assert_eq!(top["items"][0]["identicalPlayers"], 2);
    let response = f
        .request("GET", "/v1/levels/signal-01/histograms", None)
        .send()
        .await
        .unwrap();
    assert_eq!(response.headers()["cache-control"], "public, max-age=600");
    let hist = assert_status(response, 200).await;
    assert_eq!(
        hist["cost"]
            .as_array()
            .unwrap()
            .iter()
            .map(|bucket| bucket["count"].as_u64().unwrap())
            .sum::<u64>(),
        2
    );
    let progress = assert_status(
        f.request("GET", "/v1/me/progress", Some(&a))
            .send()
            .await
            .unwrap(),
        200,
    )
    .await;
    assert_eq!(progress["entries"][0]["attempts"], 2);
    let mut guest = valid.clone();
    guest["mode"] = json!("practice");
    let response = assert_status(
        f.request("POST", "/v1/runs", None)
            .json(&guest)
            .send()
            .await
            .unwrap(),
        201,
    )
    .await;
    assert_eq!(response["percentiles"]["estimated"], true);
    let ranked: i64 = sqlx::query_scalar("SELECT count(*) FROM verified_level_bests")
        .fetch_one(&f.pool)
        .await
        .unwrap();
    assert_eq!(ranked, 2);
    f.close().await;
}

async fn email_step_up(f: &Fixture, cookie: &str) {
    assert_status(
        f.request("POST", "/v1/me/step-up/email/start", Some(cookie))
            .json(&json!({"turnstile":"fixture-proof"}))
            .send()
            .await
            .unwrap(),
        202,
    )
    .await;
    let code = f
        .mail
        .lock()
        .await
        .last()
        .unwrap()
        .lines()
        .find_map(|line| line.strip_prefix("Subject: Your Cogore code: "))
        .unwrap()
        .trim()
        .to_owned();
    assert_status(
        f.request("POST", "/v1/me/step-up", Some(cookie))
            .json(&json!({"method":"email","code":code}))
            .send()
            .await
            .unwrap(),
        200,
    )
    .await;
}

#[tokio::test]
async fn email_change_rotates_sessions_and_deletion_wait_can_be_cancelled() {
    use cogore_common::clock::Clock;
    let f = Fixture::new().await;
    let cookie = f.signin("old@example.com").await;
    assert_status(
        f.request("POST", "/v1/me/email/change/start", Some(&cookie))
            .json(&json!({"email":"new@example.com"}))
            .send()
            .await
            .unwrap(),
        403,
    )
    .await;
    email_step_up(&f, &cookie).await;
    assert_status(
        f.request("POST", "/v1/me/email/change/start", Some(&cookie))
            .json(&json!({"email":"new@example.com"}))
            .send()
            .await
            .unwrap(),
        202,
    )
    .await;
    let code = f
        .mail
        .lock()
        .await
        .last()
        .unwrap()
        .lines()
        .find_map(|line| line.strip_prefix("Subject: Your Cogore code: "))
        .unwrap()
        .trim()
        .to_owned();
    let response = f
        .request("POST", "/v1/me/email/change/verify", Some(&cookie))
        .json(&json!({"email":"new@example.com","code":code}))
        .send()
        .await
        .unwrap();
    let changed = response_cookie(&response);
    assert_status(response, 200).await;
    assert_status(
        f.request("GET", "/v1/me", Some(&cookie))
            .send()
            .await
            .unwrap(),
        401,
    )
    .await;
    let user = assert_status(
        f.request("GET", "/v1/me", Some(&changed))
            .send()
            .await
            .unwrap(),
        200,
    )
    .await;
    assert_eq!(user["email"], "new@example.com");
    let user_id = Uuid::parse_str(user["id"].as_str().unwrap()).unwrap();
    email_step_up(&f, &changed).await;
    assert_status(
        f.request("DELETE", "/v1/me", Some(&changed))
            .send()
            .await
            .unwrap(),
        200,
    )
    .await;
    let requested = f.clock.unix_seconds();
    assert!(
        !cogore_db::delete_account_if_due(&f.pool, user_id, requested, f.clock.now())
            .await
            .unwrap()
    );
    let banner = assert_status(
        f.request("GET", "/v1/me", Some(&changed))
            .send()
            .await
            .unwrap(),
        200,
    )
    .await;
    assert!(banner["deletionScheduledAt"].is_string());
    let new_signin = f.signin("new@example.com").await;
    f.clock.advance(7 * 86400);
    assert!(
        !cogore_db::delete_account_if_due(&f.pool, user_id, requested, f.clock.now())
            .await
            .unwrap()
    );
    let user = assert_status(
        f.request("GET", "/v1/me", Some(&new_signin))
            .send()
            .await
            .unwrap(),
        200,
    )
    .await;
    assert!(user["deletionScheduledAt"].is_null());
    f.close().await;
}

#[tokio::test]
async fn first_daily_pass_ranks_once_and_later_passes_are_practice() {
    use cogore_common::clock::Clock;
    let f = Fixture::new().await;
    let cookie = f.signin("daily@example.com").await;
    let path = std::env::var("TEST_CONTENT_MANIFEST").unwrap_or_else(|_| {
        format!(
            "{}/../../apps/web/public/packs/manifest.json",
            env!("CARGO_MANIFEST_DIR")
        )
    });
    let pack = cogore_api::content::load(std::path::Path::new(&path)).unwrap();
    let built = &pack.levels["signal-01"];
    sqlx::query("INSERT INTO daily_levels(n,date,status,level_spec,gen_meta,source) VALUES(1,$1,'published',$2,$3,'manual')")
        .bind(f.clock.now().date()).bind(serde_json::to_value(&built.spec).unwrap()).bind(json!({"par":built.par,"packUrls":{"core":"http://localhost:59000/cogore-public/daily-test.json"}})).execute(&f.pool).await.unwrap();
    let mut body = run_request();
    body["levelRef"] = json!("daily:1");
    body["mode"] = json!("daily");
    let request = || {
        f.request("POST", "/v1/runs", Some(&cookie))
            .json(&body)
            .send()
    };
    let (a, b) = tokio::join!(request(), request());
    let a = assert_status(a.unwrap(), 201).await;
    let b = assert_status(b.unwrap(), 201).await;
    assert!(a["rank"] == 1 && b["rank"].is_null() || b["rank"] == 1 && a["rank"].is_null());
    let count: i64 = sqlx::query_scalar("SELECT count(*) FROM daily_results")
        .fetch_one(&f.pool)
        .await
        .unwrap();
    assert_eq!(count, 1);
    let mode: Vec<String> = sqlx::query_scalar("SELECT mode FROM runs ORDER BY mode")
        .fetch_all(&f.pool)
        .await
        .unwrap();
    assert_eq!(mode, ["daily", "practice"]);
    let user = assert_status(
        f.request("GET", "/v1/me", Some(&cookie))
            .send()
            .await
            .unwrap(),
        200,
    )
    .await;
    assert_eq!(user["xp"], 100);
    let response = f
        .request("GET", "/v1/me/daily/1", Some(&cookie))
        .send()
        .await
        .unwrap();
    assert_eq!(response.headers()["cache-control"], "private, no-store");
    let own = assert_status(response, 200).await;
    assert_eq!(own["dailyNumber"], 1);
    let (ranked, practice) = if a["rank"] == 1 { (&a, &b) } else { (&b, &a) };
    assert_eq!(own["ranked"]["id"], ranked["id"]);
    assert_eq!(own["bestPractice"]["id"], practice["id"]);
    assert!(own["ranked"].get("report").is_none());
    assert!(own["ranked"].get("board").is_none());
    assert_status(
        f.request("GET", "/v1/me/daily/1", None)
            .send()
            .await
            .unwrap(),
        401,
    )
    .await;
    let other = f.signin("daily-empty@example.test").await;
    let empty = assert_status(
        f.request("GET", "/v1/me/daily/1", Some(&other))
            .send()
            .await
            .unwrap(),
        200,
    )
    .await;
    assert!(empty["ranked"].is_null());
    assert!(empty["bestPractice"].is_null());
    f.close().await;
}

#[cfg(feature = "storage-integration-tests")]
#[tokio::test]
async fn account_export_is_private_signed_scoped_and_sanitized() {
    let f = Fixture::new().await;
    assert_status(
        f.request("GET", "/v1/me/export", None)
            .send()
            .await
            .unwrap(),
        401,
    )
    .await;
    let own = f.signin("export-owner@example.com").await;
    let other = f.signin("export-other@example.com").await;
    let own_user = assert_status(
        f.request("GET", "/v1/me", Some(&own)).send().await.unwrap(),
        200,
    )
    .await;
    let own_id = Uuid::parse_str(own_user["id"].as_str().unwrap()).unwrap();
    sqlx::query("INSERT INTO moderation_flags(id,reporter_id,subject_kind,subject_id,reason,details,created_at) VALUES($1,$2,'profile','other','A report.',$3,$4)").bind(Uuid::now_v7()).bind(own_id).bind(json!({"privateReview":"private-review-must-not-export"})).bind(f.clock.now()).execute(&f.pool).await.unwrap();
    assert_status(
        f.request("PATCH", "/v1/me", Some(&own))
            .json(&json!({"displayName":"Owner review name"}))
            .send()
            .await
            .unwrap(),
        409,
    )
    .await;
    // Export needs a fresh sign-in proof.
    let denied = assert_status(
        f.request("GET", "/v1/me/export", Some(&own))
            .send()
            .await
            .unwrap(),
        403,
    )
    .await;
    assert_eq!(denied["code"], "auth.step_up");
    email_step_up(&f, &own).await;
    email_step_up(&f, &other).await;
    let export = assert_status(
        f.request("GET", "/v1/me/export", Some(&own))
            .send()
            .await
            .unwrap(),
        200,
    )
    .await;
    let url = export["url"].as_str().unwrap();
    assert!(url.contains("X-Amz-Expires=86400"));
    let response = f.client.get(url).send().await.unwrap();
    assert_eq!(response.headers()["content-type"], "application/json");
    assert!(
        response.headers()["content-disposition"]
            .to_str()
            .unwrap()
            .starts_with("attachment;")
    );
    let body = assert_status(response, 200).await;
    assert_eq!(body["profile"][0]["id"], own_user["id"]);
    assert_eq!(body["profile"].as_array().unwrap().len(), 1);
    let text = body.to_string();
    assert!(!text.contains("export-other@example.com"));
    assert!(!text.contains("private-review-must-not-export"));
    assert_eq!(
        body["profileTextRequests"][0]["proposed"]["displayName"],
        "Owner review name"
    );
    assert!(body["reports"][0].get("details").is_none());

    for secret in [
        "token_hash",
        "code_hmac",
        "secret_enc",
        "code_hash",
        "review_token_hash",
        "passkey_json",
        "provider_access_token",
    ] {
        assert!(!text.contains(secret), "secret field {secret} leaked");
    }
    assert!(body["identities"].is_array());
    assert!(body["progress"].is_array());
    assert!(body["rooms"].is_array());
    assert!(body["messages"].is_array());
    let unsigned = url.split('?').next().unwrap();
    assert_eq!(f.client.get(unsigned).send().await.unwrap().status(), 403);
    let other_export = assert_status(
        f.request("GET", "/v1/me/export", Some(&other))
            .send()
            .await
            .unwrap(),
        200,
    )
    .await;
    assert_ne!(export["url"], other_export["url"]);
    let rows: i64 = sqlx::query_scalar("SELECT count(*) FROM jobs WHERE kind='storage.delete'")
        .fetch_one(&f.pool)
        .await
        .unwrap();
    assert_eq!(rows, 2);
    for _ in 0..2 {
        assert_status(
            f.request("GET", "/v1/me/export", Some(&own))
                .send()
                .await
                .unwrap(),
            200,
        )
        .await;
    }
    assert_status(
        f.request("GET", "/v1/me/export", Some(&own))
            .send()
            .await
            .unwrap(),
        429,
    )
    .await;
    // Remove only this fixture's real objects from the local test bucket.
    let config = Config::from_values([
        ("APP_ENV".into(), "dev".into()),
        (
            "R2_ENDPOINT".into(),
            std::env::var("TEST_S3_ENDPOINT").unwrap(),
        ),
        (
            "R2_ACCESS_KEY_ID".into(),
            std::env::var("TEST_S3_ACCESS_KEY_ID").unwrap(),
        ),
        (
            "R2_SECRET_ACCESS_KEY".into(),
            std::env::var("TEST_S3_SECRET_ACCESS_KEY").unwrap(),
        ),
    ])
    .unwrap();
    let storage = cogore_api::storage::private(&config).unwrap().unwrap();
    let keys: Vec<String> = sqlx::query_scalar("SELECT object_key FROM account_exports")
        .fetch_all(&f.pool)
        .await
        .unwrap();
    for key in keys {
        object_store::ObjectStoreExt::delete(&storage, &object_store::path::Path::from(key))
            .await
            .unwrap();
    }
    f.close().await;
}

#[tokio::test]
async fn run_keys_deduplicate_retries_and_concurrent_submissions_per_user() {
    let f = Fixture::new().await;
    let cookie = f.signin("idempotent@example.com").await;
    let other = f.signin("idempotent-other@example.com").await;
    let body = run_request();
    let key = Uuid::now_v7().to_string();
    let submit = || {
        f.request("POST", "/v1/runs", Some(&cookie))
            .header("Idempotency-Key", &key)
            .json(&body)
            .send()
    };
    let (a, b) = tokio::join!(submit(), submit());
    let a = assert_status(a.unwrap(), 201).await;
    let b = assert_status(b.unwrap(), 201).await;
    assert_eq!(a, b);
    let replay = assert_status(submit().await.unwrap(), 201).await;
    assert_eq!(a, replay);
    let count: i64 = sqlx::query_scalar("SELECT count(*) FROM runs")
        .fetch_one(&f.pool)
        .await
        .unwrap();
    assert_eq!(count, 1);
    let attempts: i32 = sqlx::query_scalar("SELECT attempts FROM progress")
        .fetch_one(&f.pool)
        .await
        .unwrap();
    assert_eq!(attempts, 1);
    let mut changed = body.clone();
    changed["durationMs"] = json!(12_345);
    let conflict = assert_status(
        f.request("POST", "/v1/runs", Some(&cookie))
            .header("Idempotency-Key", &key)
            .json(&changed)
            .send()
            .await
            .unwrap(),
        409,
    )
    .await;
    assert_eq!(conflict["code"], "request.idempotency_conflict");
    let different_user = assert_status(
        f.request("POST", "/v1/runs", Some(&other))
            .header("Idempotency-Key", &key)
            .json(&body)
            .send()
            .await
            .unwrap(),
        201,
    )
    .await;
    assert_ne!(a["id"], different_user["id"]);
    let mut false_claim = body.clone();
    false_claim["clientReport"]["p99Ms"] = json!(0);
    let invalid_key = Uuid::now_v7().to_string();
    let bad = || {
        f.request("POST", "/v1/runs", Some(&cookie))
            .header("Idempotency-Key", &invalid_key)
            .json(&false_claim)
            .send()
    };
    let first = assert_status(bad().await.unwrap(), 409).await;
    let again = assert_status(bad().await.unwrap(), 409).await;
    assert_eq!(first, again);
    let count: i64 = sqlx::query_scalar("SELECT count(*) FROM runs")
        .fetch_one(&f.pool)
        .await
        .unwrap();
    assert_eq!(count, 3);
    assert_status(
        f.request("POST", "/v1/runs", None)
            .header("Idempotency-Key", Uuid::now_v7().to_string())
            .json(&body)
            .send()
            .await
            .unwrap(),
        401,
    )
    .await;
    let response = f
        .client
        .request(reqwest::Method::OPTIONS, format!("{}/v1/runs", f.base))
        .header("Origin", "http://localhost:4321")
        .header("Access-Control-Request-Method", "POST")
        .header(
            "Access-Control-Request-Headers",
            "content-type,x-cogore-csrf,idempotency-key",
        )
        .send()
        .await
        .unwrap();
    assert!(
        response.headers()["access-control-allow-headers"]
            .to_str()
            .unwrap()
            .contains("idempotency-key")
    );
    f.close().await;
}

#[cfg(feature = "storage-integration-tests")]
#[tokio::test]
async fn large_run_boards_use_private_compressed_storage_and_export_full_data() {
    let f = Fixture::new().await;
    let cookie = f.signin("large-board@example.com").await;
    let mut body = run_request();
    // Valid empty region zones exercise large storage without invalid entity IDs.
    for index in 0..80 {
        body["board"]["zones"].as_array_mut().unwrap().push(json!({
            "id":format!("region-{index}"),"type":"zone.region","x":index*10,"y":0,
            "w":100,"h":100,"parent":null,"props":{},"locked":false
        }));
    }
    let path = std::env::var("TEST_CONTENT_MANIFEST").unwrap_or_else(|_| {
        format!(
            "{}/../../apps/web/public/packs/manifest.json",
            env!("CARGO_MANIFEST_DIR")
        )
    });
    let pack = cogore_api::content::load(std::path::Path::new(&path)).unwrap();
    let built = &pack.levels["signal-01"];
    let simulator = cogore_sim::Simulator::new(
        pack.catalog.clone(),
        pack.protocols.clone(),
        pack.network.clone(),
        pack.prices[&built.spec.price_table].clone(),
    );
    let input = cogore_sim::SimInput {
        level: built.spec.clone(),
        board: serde_json::from_value(body["board"].clone()).unwrap(),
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
    assert!(report.pass);
    body["clientReport"] = serde_json::to_value(report).unwrap();
    assert!(serde_json::to_vec(&body["board"]).unwrap().len() > 8192);
    let response = assert_status(
        f.request("POST", "/v1/runs", Some(&cookie))
            .json(&body)
            .send()
            .await
            .unwrap(),
        201,
    )
    .await;
    let run = Uuid::parse_str(response["id"].as_str().unwrap()).unwrap();
    let row = sqlx::query("SELECT board,board_key FROM runs WHERE id=$1")
        .bind(run)
        .fetch_one(&f.pool)
        .await
        .unwrap();
    assert!(row.get::<Option<Value>, _>("board").is_none());
    let key: String = row.get("board_key");
    assert!(key.starts_with("runs/"));
    assert!(key.ends_with(".json.zst"));
    let top = assert_status(
        f.request("GET", "/v1/levels/signal-01/top", Some(&cookie))
            .send()
            .await
            .unwrap(),
        200,
    )
    .await;
    let stored: cogore_content::BoardSnapshot =
        serde_json::from_value(top["items"][0]["board"].clone()).unwrap();
    let expected: cogore_content::BoardSnapshot =
        serde_json::from_value(body["board"].clone()).unwrap();
    assert_eq!(stored, expected);
    email_step_up(&f, &cookie).await;
    let export = assert_status(
        f.request("GET", "/v1/me/export", Some(&cookie))
            .send()
            .await
            .unwrap(),
        200,
    )
    .await;
    let exported = assert_status(
        f.client
            .get(export["url"].as_str().unwrap())
            .send()
            .await
            .unwrap(),
        200,
    )
    .await;
    let personal: cogore_content::BoardSnapshot =
        serde_json::from_value(exported["runs"][0]["board"].clone()).unwrap();
    assert_eq!(personal, expected);
    assert!(exported["runs"][0].get("board_key").is_none());
    let guarded:bool=sqlx::query_scalar("SELECT EXISTS(SELECT 1 FROM jobs WHERE kind='storage.delete_unclaimed' AND payload->>'key'=$1)").bind(&key).fetch_one(&f.pool).await.unwrap();
    assert!(guarded);
    let config = Config::from_values([
        ("APP_ENV".into(), "dev".into()),
        (
            "R2_ENDPOINT".into(),
            std::env::var("TEST_S3_ENDPOINT").unwrap(),
        ),
        (
            "R2_ACCESS_KEY_ID".into(),
            std::env::var("TEST_S3_ACCESS_KEY_ID").unwrap(),
        ),
        (
            "R2_SECRET_ACCESS_KEY".into(),
            std::env::var("TEST_S3_SECRET_ACCESS_KEY").unwrap(),
        ),
    ])
    .unwrap();
    let store = cogore_api::storage::private(&config).unwrap().unwrap();
    let mut keys: Vec<String> = sqlx::query_scalar("SELECT object_key FROM account_exports")
        .fetch_all(&f.pool)
        .await
        .unwrap();
    keys.push(key);
    for key in keys {
        object_store::ObjectStoreExt::delete(&store, &object_store::path::Path::from(key))
            .await
            .unwrap();
    }
    f.close().await;
}

#[tokio::test]
async fn progression_uses_verified_passes_decays_mastery_and_keeps_profiles_private() {
    let f = Fixture::new().await;
    let cookie = f.signin("learner@example.com").await;
    let user = assert_status(
        f.request("GET", "/v1/me", Some(&cookie))
            .send()
            .await
            .unwrap(),
        200,
    )
    .await;
    let profile = format!("/v1/profiles/{}", user["handle"].as_str().unwrap());
    assert_status(f.request("GET", &profile, None).send().await.unwrap(), 404).await;
    assert_status(
        f.request("GET", "/v1/me/progression", None)
            .send()
            .await
            .unwrap(),
        401,
    )
    .await;
    let initial = assert_status(
        f.request("GET", "/v1/me/progression", Some(&cookie))
            .send()
            .await
            .unwrap(),
        200,
    )
    .await;
    assert_eq!(initial["xp"], 0);
    assert_eq!(initial["worldsPassed"], 0);
    assert_eq!(initial["rev"], "A");
    assert_status(
        f.request("POST", "/v1/runs", Some(&cookie))
            .json(&run_request())
            .send()
            .await
            .unwrap(),
        201,
    )
    .await;
    let learned = assert_status(
        f.request("GET", "/v1/me/progression", Some(&cookie))
            .send()
            .await
            .unwrap(),
        200,
    )
    .await;
    assert_eq!(learned["worldsPassed"], 1);
    assert_eq!(learned["stats"]["levelsPassed"], 1);
    assert!(learned["xp"].as_u64().unwrap() > 0);
    let known: Vec<String> = learned["concepts"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|entry| entry["mastery"] == 1.0)
        .map(|entry| entry["conceptId"].as_str().unwrap().to_owned())
        .collect();
    assert!(!known.is_empty());
    assert_eq!(learned["reviewQueue"], json!([]));
    assert_eq!(learned["marks"], json!([]));
    assert_status(
        f.request("PATCH", "/v1/me", Some(&cookie))
            .json(&json!({"publicProfile":true}))
            .send()
            .await
            .unwrap(),
        200,
    )
    .await;
    let public = assert_status(f.request("GET", &profile, None).send().await.unwrap(), 200).await;
    assert_eq!(public["progression"]["stats"]["levelsPassed"], 1);
    assert_eq!(public["recentRuns"].as_array().unwrap().len(), 1);
    assert!(public.get("email").is_none());
    assert!(public.get("sessions").is_none());
    // RET-04: stability starts at 3 days; the concept is due after more than 3 days.
    f.clock.advance(3 * 86400 + 3600);
    let refreshed = f.signin("learner@example.com").await;
    let decayed = assert_status(
        f.request("GET", "/v1/me/progression", Some(&refreshed))
            .send()
            .await
            .unwrap(),
        200,
    )
    .await;
    for concept in &known {
        let value = decayed["concepts"]
            .as_array()
            .unwrap()
            .iter()
            .find(|entry| entry["conceptId"] == *concept)
            .unwrap();
        let mastery = value["mastery"].as_f64().unwrap();
        assert!(mastery < 0.5 && mastery > 0.45, "{mastery}");
    }
    assert!(!decayed["reviewQueue"].as_array().unwrap().is_empty());
    assert_status(
        f.request("POST", "/v1/runs", Some(&refreshed))
            .json(&run_request())
            .send()
            .await
            .unwrap(),
        201,
    )
    .await;
    let reviewed = assert_status(
        f.request("GET", "/v1/me/progression", Some(&refreshed))
            .send()
            .await
            .unwrap(),
        200,
    )
    .await;
    assert_eq!(reviewed["xp"], learned["xp"]);
    assert_eq!(reviewed["reviewQueue"], json!([]));
    assert_status(
        f.request("PATCH", "/v1/me", Some(&refreshed))
            .json(&json!({"publicProfile":false}))
            .send()
            .await
            .unwrap(),
        200,
    )
    .await;
    assert_status(f.request("GET", &profile, None).send().await.unwrap(), 404).await;
    f.close().await;
}

/// A finalized two-way friendship, as the friend accept route writes it.
async fn befriend(f: &Fixture, first: Uuid, second: Uuid) {
    let mut tx = f.pool.begin().await.unwrap();
    sqlx::query("SELECT id FROM users WHERE id=ANY($1) ORDER BY id FOR NO KEY UPDATE")
        .bind(vec![first, second])
        .execute(&mut *tx)
        .await
        .unwrap();
    cogore_db::notice_history::accept_friendship(&mut tx, first, second, f.clock.now())
        .await
        .unwrap();
    cogore_db::notice_history::finalize(&mut tx, f.clock.now())
        .await
        .unwrap();
    tx.commit().await.unwrap();
}

#[tokio::test]
async fn leaderboards_filter_visibility_friends_periods_and_use_verified_scores() {
    let f = Fixture::new().await;
    let a = f.signin("rank-a@example.com").await;
    let b = f.signin("rank-b@example.com").await;
    let c = f.signin("rank-c@example.com").await;
    let mut users = Vec::new();
    for cookie in [&a, &b, &c] {
        let user = assert_status(
            f.request("GET", "/v1/me", Some(cookie))
                .send()
                .await
                .unwrap(),
            200,
        )
        .await;
        users.push(Uuid::parse_str(user["id"].as_str().unwrap()).unwrap());
        assert_status(
            f.request("POST", "/v1/runs", Some(cookie))
                .json(&run_request())
                .send()
                .await
                .unwrap(),
            201,
        )
        .await;
    }
    let all = assert_status(
        f.request("GET", "/v1/leaderboards/level:signal-01:cost", None)
            .send()
            .await
            .unwrap(),
        200,
    )
    .await;
    assert_eq!(all["items"].as_array().unwrap().len(), 3);
    assert_eq!(all["items"][0]["rank"], 1);
    assert!(
        all["items"]
            .as_array()
            .unwrap()
            .iter()
            .all(|row| row["identicalDesigns"] == 3 && row["highlightEligible"] == true)
    );
    // Keep old records for private history, but do not mix their scores or
    // identical-design counts into the current pack's ranks.
    let current_version = f.state.content.as_ref().unwrap().content_version.clone();
    // Run writes need the notice history in the same transaction.
    let mut tx = f.pool.begin().await.unwrap();
    for (user, version) in [(users[1], Some("older-same-seed")), (users[2], None)] {
        sqlx::query("UPDATE runs SET content_version=$2 WHERE user_id=$1")
            .bind(user)
            .bind(version)
            .execute(&mut *tx)
            .await
            .unwrap();
    }
    cogore_db::notice_history::finalize(&mut tx, f.clock.now())
        .await
        .unwrap();
    tx.commit().await.unwrap();
    let current = assert_status(
        f.request("GET", "/v1/leaderboards/level:signal-01:cost", None)
            .send()
            .await
            .unwrap(),
        200,
    )
    .await;
    assert_eq!(current["items"].as_array().unwrap().len(), 1);
    assert_eq!(current["items"][0]["userId"], users[0].to_string());
    assert_eq!(current["items"][0]["identicalDesigns"], 1);
    assert_eq!(
        sqlx::query_scalar::<_, i64>("SELECT count(*) FROM runs")
            .fetch_one(&f.pool)
            .await
            .unwrap(),
        3
    );
    let mut tx = f.pool.begin().await.unwrap();
    sqlx::query("UPDATE runs SET content_version=$1")
        .bind(current_version)
        .execute(&mut *tx)
        .await
        .unwrap();
    cogore_db::notice_history::finalize(&mut tx, f.clock.now())
        .await
        .unwrap();
    tx.commit().await.unwrap();
    assert_status(
        f.request(
            "GET",
            "/v1/leaderboards/level:signal-01:cost?friends=1",
            None,
        )
        .send()
        .await
        .unwrap(),
        401,
    )
    .await;
    befriend(&f, users[0], users[1]).await;
    let friends = assert_status(
        f.request(
            "GET",
            "/v1/leaderboards/level:signal-01:p99?friends=1",
            Some(&a),
        )
        .send()
        .await
        .unwrap(),
        200,
    )
    .await;
    assert_eq!(friends["items"].as_array().unwrap().len(), 2);
    assert!(
        !friends["items"]
            .as_array()
            .unwrap()
            .iter()
            .any(|row| row["userId"] == users[2].to_string())
    );
    assert_status(
        f.request("PATCH", "/v1/me", Some(&b))
            .json(&json!({"showOnLeaderboards":false}))
            .send()
            .await
            .unwrap(),
        200,
    )
    .await;
    let visible = assert_status(
        f.request("GET", "/v1/leaderboards/level:signal-01:parts", None)
            .send()
            .await
            .unwrap(),
        200,
    )
    .await;
    assert_eq!(visible["items"].as_array().unwrap().len(), 2);
    assert!(
        !visible["items"]
            .as_array()
            .unwrap()
            .iter()
            .any(|row| row["userId"] == users[1].to_string())
    );
    let page = assert_status(
        f.request(
            "GET",
            "/v1/leaderboards/level:signal-01:cost?cursor=1",
            None,
        )
        .send()
        .await
        .unwrap(),
        200,
    )
    .await;
    assert_eq!(page["items"].as_array().unwrap().len(), 1);
    // The same board gives the same cost: ties share rank 1 (RET-08), also on page 2.
    assert_eq!(page["items"][0]["rank"], 1);
    assert_status(
        f.request("GET", "/v1/leaderboards/level:signal-01:invalid", None)
            .send()
            .await
            .unwrap(),
        400,
    )
    .await;
    assert_status(
        f.request(
            "GET",
            "/v1/leaderboards/level:signal-01:cost?period=invalid",
            None,
        )
        .send()
        .await
        .unwrap(),
        400,
    )
    .await;
    f.clock.advance(2 * 86400);
    let today = assert_status(
        f.request(
            "GET",
            "/v1/leaderboards/level:signal-01:cost?period=day",
            None,
        )
        .send()
        .await
        .unwrap(),
        200,
    )
    .await;
    assert_eq!(today["items"], json!([]));
    let duel = assert_status(
        f.request("GET", "/v1/leaderboards/duel", None)
            .send()
            .await
            .unwrap(),
        200,
    )
    .await;
    assert_eq!(duel["items"], json!([]));
    f.close().await;
}

#[tokio::test]
async fn daily_reads_require_published_packs_and_mark_new_accounts_for_highlights() {
    use cogore_common::clock::Clock;
    let f = Fixture::new().await;
    let cookie = f.signin("daily-reader@example.com").await;
    assert_status(
        f.request("GET", "/v1/daily/today", None)
            .send()
            .await
            .unwrap(),
        404,
    )
    .await;
    let path = std::env::var("TEST_CONTENT_MANIFEST").unwrap_or_else(|_| {
        format!(
            "{}/../../apps/web/public/packs/manifest.json",
            env!("CARGO_MANIFEST_DIR")
        )
    });
    let pack = cogore_api::content::load(std::path::Path::new(&path)).unwrap();
    let built = &pack.levels["signal-01"];
    let meta = json!({"par":built.par,"packUrls":{"core":"/packs/manifest.json"}});
    sqlx::query("INSERT INTO daily_levels(n,date,status,level_spec,gen_meta,source) VALUES(1,$1,'draft',$2,$3,'manual')").bind(f.clock.now().date()).bind(serde_json::to_value(&built.spec).unwrap()).bind(&meta).execute(&f.pool).await.unwrap();
    assert_status(
        f.request("GET", "/v1/daily/1", None).send().await.unwrap(),
        404,
    )
    .await;
    sqlx::query("UPDATE daily_levels SET status='published' WHERE n=1")
        .execute(&f.pool)
        .await
        .unwrap();
    let daily = assert_status(
        f.request("GET", "/v1/daily/today", None)
            .send()
            .await
            .unwrap(),
        200,
    )
    .await;
    assert_eq!(daily["n"], 1);
    assert_eq!(daily["levelRef"], "daily:1");
    assert_eq!(daily["packUrls"]["core"], "/packs/manifest.json");
    let mut body = run_request();
    body["mode"] = json!("daily");
    body["levelRef"] = json!("daily:1");
    assert_status(
        f.request("POST", "/v1/runs", Some(&cookie))
            .json(&body)
            .send()
            .await
            .unwrap(),
        201,
    )
    .await;
    let ranks = assert_status(
        f.request("GET", "/v1/leaderboards/daily:1", None)
            .send()
            .await
            .unwrap(),
        200,
    )
    .await;
    assert_eq!(ranks["items"].as_array().unwrap().len(), 1);
    assert_eq!(ranks["items"][0]["highlightEligible"], false);
    f.clock.advance(86400);
    sqlx::query("INSERT INTO daily_levels(n,date,status,level_spec,gen_meta,source) VALUES(2,$1,'published',$2,$3,'manual')").bind(f.clock.now().date()).bind(serde_json::to_value(&built.spec).unwrap()).bind(&meta).execute(&f.pool).await.unwrap();
    body["levelRef"] = json!("daily:2");
    assert_status(
        f.request("POST", "/v1/runs", Some(&cookie))
            .json(&body)
            .send()
            .await
            .unwrap(),
        201,
    )
    .await;
    let ranks = assert_status(
        f.request("GET", "/v1/leaderboards/daily:2", None)
            .send()
            .await
            .unwrap(),
        200,
    )
    .await;
    assert_eq!(ranks["items"][0]["highlightEligible"], true);
    let archive = assert_status(
        f.request("GET", "/v1/daily/1", None).send().await.unwrap(),
        200,
    )
    .await;
    assert_eq!(archive["n"], 1);
    sqlx::query("UPDATE daily_levels SET gen_meta='{}' WHERE n=2")
        .execute(&f.pool)
        .await
        .unwrap();
    assert_status(
        f.request("GET", "/v1/daily/today", None)
            .send()
            .await
            .unwrap(),
        503,
    )
    .await;
    f.close().await;
}

#[cfg(feature = "storage-integration-tests")]
mod sync_http {
    use super::*;
    use futures_util::{SinkExt, StreamExt};
    use tokio_tungstenite::{
        MaybeTlsStream, WebSocketStream,
        tungstenite::{Message as WsMessage, client::IntoClientRequest},
    };
    use yrs::{
        Doc, Map, ReadTxn, StateVector, Transact, Update,
        encoding::read::Cursor,
        sync::{Message, SyncMessage, protocol::MessageReader},
        updates::{
            decoder::{Decode, DecoderV1},
            encoder::Encode,
        },
    };
    pub(super) type Socket = WebSocketStream<MaybeTlsStream<tokio::net::TcpStream>>;
    pub(super) async fn token(f: &Fixture, cookie: &str, id: &str) -> Value {
        assert_status(
            f.request("POST", &format!("/v1/boards/{id}/token"), Some(cookie))
                .send()
                .await
                .unwrap(),
            200,
        )
        .await
    }
    pub(super) async fn connect(token: &Value) -> (Socket, Doc) {
        let mut request = token["url"]
            .as_str()
            .unwrap()
            .to_owned()
            .into_client_request()
            .unwrap();
        request
            .headers_mut()
            .insert("origin", "http://localhost:4321".parse().unwrap());
        request.headers_mut().insert(
            "sec-websocket-protocol",
            format!("cogore.v1, {}", token["token"].as_str().unwrap())
                .parse()
                .unwrap(),
        );
        let (mut ws, response) = tokio_tungstenite::connect_async(request).await.unwrap();
        assert_eq!(response.headers()["sec-websocket-protocol"], "cogore.v1");
        let doc = Doc::new();
        for root in ["meta", "nodes", "links"] {
            doc.get_or_insert_map(root);
        }
        ws.send(WsMessage::Binary(
            Message::Sync(SyncMessage::SyncStep1(StateVector::default()))
                .encode_v1()
                .into(),
        ))
        .await
        .unwrap();
        until(&mut ws, &doc, |doc| {
            doc.get_or_insert_map("meta")
                .get(&doc.transact(), "title")
                .is_some()
        })
        .await;
        (ws, doc)
    }
    pub(super) async fn read(ws: &mut Socket, doc: &Doc) -> bool {
        let message = tokio::time::timeout(std::time::Duration::from_secs(5), ws.next())
            .await
            .unwrap()
            .unwrap()
            .unwrap();
        let WsMessage::Binary(bytes) = message else {
            return false;
        };
        if bytes.first() == Some(&4) {
            return true;
        }
        let mut decoder = DecoderV1::new(Cursor::new(&bytes));
        let messages: Vec<_> = MessageReader::new(&mut decoder)
            .collect::<Result<_, _>>()
            .unwrap();
        for message in messages {
            match message {
                Message::Sync(SyncMessage::SyncStep1(vector)) => {
                    let update = doc.transact().encode_state_as_update_v1(&vector);
                    ws.send(WsMessage::Binary(
                        Message::Sync(SyncMessage::SyncStep2(update))
                            .encode_v1()
                            .into(),
                    ))
                    .await
                    .unwrap();
                }
                Message::Sync(SyncMessage::SyncStep2(bytes) | SyncMessage::Update(bytes)) => {
                    doc.transact_mut()
                        .apply_update(Update::decode_v1(&bytes).unwrap())
                        .unwrap();
                }
                _ => {}
            }
        }
        true
    }
    async fn until(ws: &mut Socket, doc: &Doc, condition: impl Fn(&Doc) -> bool) {
        for _ in 0..30 {
            if condition(doc) {
                return;
            }
            assert!(read(ws, doc).await)
        }
        panic!("Document did not reach the expected state")
    }
    fn title(doc: &Doc) -> String {
        doc.get_or_insert_map("meta")
            .get(&doc.transact(), "title")
            .unwrap()
            .to_string(&doc.transact())
    }
    pub(super) async fn edit(ws: &mut Socket, doc: &Doc, key: &str, value: &str) {
        let vector = doc.transact().state_vector();
        doc.get_or_insert_map("meta")
            .insert(&mut doc.transact_mut(), key, value);
        let update = doc.transact().encode_state_as_update_v1(&vector);
        ws.send(WsMessage::Binary(
            Message::Sync(SyncMessage::Update(update))
                .encode_v1()
                .into(),
        ))
        .await
        .unwrap();
    }

    #[tokio::test]
    async fn cloud_boards_sync_reject_bad_writes_and_recover_durable_updates() {
        let f = Fixture::new().await;
        let owner = f.signin("sync-owner@example.test").await;
        let other = f.signin("sync-other@example.test").await;
        let created=assert_status(f.request("POST","/v1/boards",Some(&owner)).json(&json!({"title":"Cloud board","kind":"sandbox","snapshot":{"parts":[],"zones":[],"connections":[]}})).send().await.unwrap(),201).await;
        let id = created["id"].as_str().unwrap();
        assert_eq!(id.len(), 12);
        assert_status(
            f.request("POST", &format!("/v1/boards/{id}/token"), Some(&other))
                .send()
                .await
                .unwrap(),
            403,
        )
        .await;
        assert_status(
            f.request("DELETE", &format!("/v1/boards/{id}"), Some(&other))
                .send()
                .await
                .unwrap(),
            404,
        )
        .await;
        let listed = assert_status(
            f.request("GET", "/v1/boards", Some(&owner))
                .send()
                .await
                .unwrap(),
            200,
        )
        .await;
        assert_eq!(listed["items"][0]["id"], id);
        let tok = token(&f, &owner, id).await;
        let (mut a, da) = connect(&tok).await;
        let (mut b, db) = connect(&tok).await;
        let original_key: String = sqlx::query_scalar("SELECT r2_key FROM boards WHERE id=$1")
            .bind(id)
            .fetch_one(&f.pool)
            .await
            .unwrap();
        f.clock.advance(1);
        edit(&mut a, &da, "title", "Saved by A").await;
        until(&mut b, &db, |doc| title(doc) == "Saved by A").await;
        // A peer can list the title as soon as it receives the accepted edit.
        // The full object snapshot has not run yet.
        let listed = assert_status(
            f.request("GET", "/v1/boards", Some(&owner))
                .send()
                .await
                .unwrap(),
            200,
        )
        .await;
        assert_eq!(listed["items"][0]["title"], "Saved by A");
        assert_ne!(listed["items"][0]["updatedAt"], created["updatedAt"]);
        let current_key: String = sqlx::query_scalar("SELECT r2_key FROM boards WHERE id=$1")
            .bind(id)
            .fetch_one(&f.pool)
            .await
            .unwrap();
        assert_eq!(current_key, original_key);
        // A sender echo is the durable receipt. Read through initial awareness and handshake data.
        for _ in 0..4 {
            if read(&mut a, &da).await {
                let conn = f.state.redis.clone().unwrap();
                let length: i64 = redis::cmd("XLEN")
                    .arg(format!("{}:ydoc:log:{id}", f.database))
                    .query_async(&mut conn.clone())
                    .await
                    .unwrap();
                if length > 0 {
                    break;
                }
            }
        }
        f.state.sync.as_ref().unwrap().crash_for_test().await;
        let (mut fresh, recovered) = connect(&tok).await;
        assert_eq!(title(&recovered), "Saved by A");
        edit(&mut fresh, &recovered, "title", &"x".repeat(201)).await;
        loop {
            let msg = tokio::time::timeout(std::time::Duration::from_secs(5), fresh.next())
                .await
                .unwrap()
                .unwrap()
                .unwrap();
            if let WsMessage::Close(frame) = msg {
                assert_eq!(
                    frame.unwrap().code,
                    tokio_tungstenite::tungstenite::protocol::frame::coding::CloseCode::Policy
                );
                break;
            }
        }
        let (mut valid, doc) = connect(&tok).await;
        assert_eq!(title(&doc), "Saved by A");
        // Expired signed tokens and revoked sessions cannot keep a socket open.
        f.clock.advance(600);
        loop {
            if let Some(Ok(WsMessage::Close(_))) =
                tokio::time::timeout(std::time::Duration::from_secs(5), valid.next())
                    .await
                    .unwrap()
            {
                break;
            }
        }
        let mut request = format!(
            "{}?token={}",
            tok["url"].as_str().unwrap(),
            tok["token"].as_str().unwrap()
        )
        .into_client_request()
        .unwrap();
        request
            .headers_mut()
            .insert("origin", "http://localhost:4321".parse().unwrap());
        assert!(tokio_tungstenite::connect_async(request).await.is_err());
        assert_status(
            f.request("DELETE", &format!("/v1/boards/{id}"), Some(&owner))
                .send()
                .await
                .unwrap(),
            204,
        )
        .await;
        assert_status(
            f.request("POST", &format!("/v1/boards/{id}/token"), Some(&owner))
                .send()
                .await
                .unwrap(),
            403,
        )
        .await;
        f.close().await;
    }
    #[tokio::test]
    async fn cloud_title_sql_failure_has_no_echo_and_recovers_from_the_durable_log() {
        let f = Fixture::new().await;
        let owner = f.signin("title-storage@example.test").await;
        let created = assert_status(
            f.request("POST", "/v1/boards", Some(&owner))
                .json(&json!({"title":"Before failure","kind":"sandbox","snapshot":{}}))
                .send()
                .await
                .unwrap(),
            201,
        )
        .await;
        let id = created["id"].as_str().unwrap();
        let tok = token(&f, &owner, id).await;
        let (mut ws, doc) = connect(&tok).await;
        sqlx::raw_sql("CREATE FUNCTION reject_title_for_test() RETURNS trigger LANGUAGE plpgsql AS $$ BEGIN IF NEW.title IS DISTINCT FROM OLD.title THEN RAISE EXCEPTION 'fixture title write failure'; END IF; RETURN NEW; END $$; CREATE TRIGGER reject_title_for_test BEFORE UPDATE ON boards FOR EACH ROW EXECUTE FUNCTION reject_title_for_test();").execute(&f.pool).await.unwrap();
        edit(&mut ws, &doc, "title", "Recovered title").await;
        let received = Doc::new();
        for root in ["meta", "nodes", "links"] {
            received.get_or_insert_map(root);
        }
        loop {
            let message = tokio::time::timeout(std::time::Duration::from_secs(5), ws.next())
                .await
                .unwrap()
                .unwrap()
                .unwrap();
            match message {
                WsMessage::Close(frame) => {
                    assert_eq!(u16::from(frame.unwrap().code), 1011);
                    break;
                }
                WsMessage::Binary(bytes) => {
                    let mut decoder = DecoderV1::new(Cursor::new(&bytes));
                    for message in MessageReader::new(&mut decoder) {
                        if let Message::Sync(SyncMessage::Update(update)) = message.unwrap() {
                            received
                                .transact_mut()
                                .apply_update(Update::decode_v1(&update).unwrap())
                                .unwrap();
                        }
                    }
                }
                _ => {}
            }
        }
        assert!(
            received
                .get_or_insert_map("meta")
                .get(&received.transact(), "title")
                .is_none(),
            "Failed SQL must not send a durable update echo"
        );
        let saved: String = sqlx::query_scalar("SELECT title FROM boards WHERE id=$1")
            .bind(id)
            .fetch_one(&f.pool)
            .await
            .unwrap();
        assert_eq!(saved, "Before failure");
        f.state.sync.as_ref().unwrap().crash_for_test().await;
        sqlx::raw_sql(
            "DROP TRIGGER reject_title_for_test ON boards; DROP FUNCTION reject_title_for_test();",
        )
        .execute(&f.pool)
        .await
        .unwrap();
        let (_fresh, recovered) = connect(&tok).await;
        assert_eq!(title(&recovered), "Recovered title");
        let listed = assert_status(
            f.request("GET", "/v1/boards", Some(&owner))
                .send()
                .await
                .unwrap(),
            200,
        )
        .await;
        assert_eq!(listed["items"][0]["title"], "Recovered title");
        f.close().await;
    }

    #[tokio::test]
    async fn cloud_sync_viewers_flood_limits_and_snapshot_compaction_are_real() {
        let f = Fixture::new().await;
        let owner = f.signin("sync-room-owner@example.test").await;
        let viewer = f.signin("sync-room-viewer@example.test").await;
        let me = assert_status(
            f.request("GET", "/v1/me", Some(&viewer))
                .send()
                .await
                .unwrap(),
            200,
        )
        .await;
        let created=assert_status(f.request("POST","/v1/boards",Some(&owner)).json(&json!({"title":"Room board","kind":"sandbox","snapshot":{"parts":[],"zones":[],"connections":[]}})).send().await.unwrap(),201).await;
        let id = created["id"].as_str().unwrap();
        sqlx::query("INSERT INTO rooms(id,owner_id,board_id,title,invite_code,created_at,max_members) VALUES('RoomSync0001',$1,$2,'Test','test-invite',$3,2)").bind(created["ownerId"].as_str().unwrap().parse::<Uuid>().unwrap()).bind(id).bind(f.clock.now()).execute(&f.pool).await.unwrap();
        let viewer_id = me["id"].as_str().unwrap().parse::<Uuid>().unwrap();
        sqlx::query(
            "INSERT INTO room_members(room_id,user_id,role) VALUES('RoomSync0001',$1,'viewer')",
        )
        .bind(viewer_id)
        .execute(&f.pool)
        .await
        .unwrap();
        let viewer_token = token(&f, &viewer, id).await;
        assert_eq!(viewer_token["role"], "viewer");
        let (mut viewing, view_doc) = connect(&viewer_token).await;
        edit(&mut viewing, &view_doc, "title", "Forbidden viewer write").await;
        let owner_token = token(&f, &owner, id).await;
        let (mut editing, edit_doc) = connect(&owner_token).await;
        assert_eq!(title(&edit_doc), "Room board");
        let mut full_request = owner_token["url"]
            .as_str()
            .unwrap()
            .into_client_request()
            .unwrap();
        full_request
            .headers_mut()
            .insert("origin", "http://localhost:4321".parse().unwrap());
        full_request.headers_mut().insert(
            "sec-websocket-protocol",
            format!("cogore.v1, {}", owner_token["token"].as_str().unwrap())
                .parse()
                .unwrap(),
        );
        match tokio_tungstenite::connect_async(full_request).await {
            Err(tokio_tungstenite::tungstenite::Error::Http(response)) => {
                assert_eq!(response.status().as_u16(), 429)
            }
            _ => panic!("The room peer limit must reject the third connection"),
        }

        let before: String = sqlx::query_scalar("SELECT r2_key FROM boards WHERE id=$1")
            .bind(id)
            .fetch_one(&f.pool)
            .await
            .unwrap();
        for index in 0..201 {
            let title = format!("Saved {index}");
            edit(&mut editing, &edit_doc, "title", &title).await;
            // Read the server echo before the next update. Keep below the real flood limit.
            loop {
                let message =
                    tokio::time::timeout(std::time::Duration::from_secs(5), editing.next())
                        .await
                        .unwrap()
                        .unwrap()
                        .unwrap();
                if let WsMessage::Binary(bytes) = message {
                    let mut decoder = DecoderV1::new(Cursor::new(&bytes));
                    let messages: Vec<_> = MessageReader::new(&mut decoder)
                        .collect::<Result<_, _>>()
                        .unwrap();
                    if messages
                        .iter()
                        .any(|m| matches!(m, Message::Sync(SyncMessage::Update(_))))
                    {
                        break;
                    }
                }
            }
            tokio::time::sleep(std::time::Duration::from_millis(30)).await;
        }
        let after: String = sqlx::query_scalar("SELECT r2_key FROM boards WHERE id=$1")
            .bind(id)
            .fetch_one(&f.pool)
            .await
            .unwrap();
        assert_ne!(before, after);
        let saved_title: String = sqlx::query_scalar("SELECT title FROM boards WHERE id=$1")
            .bind(id)
            .fetch_one(&f.pool)
            .await
            .unwrap();
        assert!(
            saved_title.starts_with("Saved "),
            "The board list must use the saved document title"
        );
        let mut redis = f.state.redis.clone().unwrap();
        let length: i64 = redis::cmd("XLEN")
            .arg(format!("{}:ydoc:log:{id}", f.database))
            .query_async(&mut redis)
            .await
            .unwrap();
        assert!(length < 20, "snapshot must trim the durable stream");
        f.state.sync.as_ref().unwrap().crash_for_test().await;
        let (mut restored, restored_doc) = connect(&owner_token).await;
        assert_eq!(title(&restored_doc), "Saved 200");
        let frame = Message::Sync(SyncMessage::Update(vec![0, 0])).encode_v1();
        for _ in 0..60 {
            if restored
                .send(WsMessage::Binary(frame.clone().into()))
                .await
                .is_err()
            {
                break;
            }
        }
        let mut closed = false;
        for _ in 0..80 {
            if let Some(Ok(WsMessage::Close(frame))) =
                tokio::time::timeout(std::time::Duration::from_secs(5), restored.next())
                    .await
                    .unwrap()
            {
                assert_eq!(
                    frame.unwrap().code,
                    tokio_tungstenite::tungstenite::protocol::frame::coding::CloseCode::Policy
                );
                closed = true;
                break;
            }
        }
        assert!(closed);
        let (mut oversized, _) = connect(&owner_token).await;
        oversized
            .send(WsMessage::Binary(vec![0; 256 * 1024 + 17].into()))
            .await
            .unwrap();
        let mut oversized_closed = false;
        for _ in 0..10 {
            if let Some(Ok(WsMessage::Close(frame))) =
                tokio::time::timeout(std::time::Duration::from_secs(5), oversized.next())
                    .await
                    .unwrap()
            {
                assert_eq!(
                    frame.unwrap().code,
                    tokio_tungstenite::tungstenite::protocol::frame::coding::CloseCode::Policy
                );
                oversized_closed = true;
                break;
            }
        }
        assert!(
            oversized_closed,
            "An oversize update must close with the policy code"
        );
        sqlx::query(
            "UPDATE room_members SET role='editor' WHERE room_id='RoomSync0001' AND user_id=$1",
        )
        .bind(viewer_id)
        .execute(&f.pool)
        .await
        .unwrap();
        let editor_token = token(&f, &viewer, id).await;
        let (mut downgraded, _) = connect(&editor_token).await;
        sqlx::query(
            "UPDATE room_members SET role='viewer' WHERE room_id='RoomSync0001' AND user_id=$1",
        )
        .bind(viewer_id)
        .execute(&f.pool)
        .await
        .unwrap();
        let mut revoked = false;
        for _ in 0..10 {
            if let Some(Ok(WsMessage::Close(_))) =
                tokio::time::timeout(std::time::Duration::from_secs(5), downgraded.next())
                    .await
                    .unwrap()
            {
                revoked = true;
                break;
            }
        }
        assert!(revoked, "A role downgrade must close the editor connection");
        sqlx::query("DELETE FROM room_members WHERE room_id='RoomSync0001' AND user_id=$1")
            .bind(viewer_id)
            .execute(&f.pool)
            .await
            .unwrap();
        assert_status(
            f.request("POST", &format!("/v1/boards/{id}/token"), Some(&viewer))
                .send()
                .await
                .unwrap(),
            403,
        )
        .await;
        f.close().await;
    }
    #[tokio::test]
    async fn guest_yjs_claim_preserves_notes_and_export_and_reserves_its_id() {
        use base64::{Engine, engine::general_purpose::URL_SAFE_NO_PAD};
        let f = Fixture::new().await;
        let owner = f.signin("guest-claim@example.test").await;
        let guest = cogore_sync::document::from_board(
            &cogore_content::BoardSnapshot::default(),
            "Guest notes",
            None,
            "2026-10-03T00:00:00Z",
        )
        .unwrap();
        let nodes = guest.get_or_insert_map("nodes");
        {
            let mut txn = guest.transact_mut();
            let note = nodes.insert(&mut txn, "Note00000001", yrs::MapPrelim::default());
            for (key, value) in [("kind", "note"), ("type", "note.text"), ("z", "00000001")] {
                note.insert(&mut txn, key, value);
            }
            note.insert(&mut txn, "x", 12);
            note.insert(&mut txn, "y", 24);
            note.insert(&mut txn, "v", 1);
            note.insert(&mut txn, "locked", false);
            note.insert(&mut txn, "parent", yrs::Any::Null);
            note.insert(&mut txn, "props", yrs::MapPrelim::default());
            note.insert(
                &mut txn,
                "label",
                yrs::TextPrelim::new("Private note: \u{65e5}\u{672c}"),
            );
            note.insert(&mut txn, "futureFlag", true);
        }
        let update = cogore_sync::document::encode(&guest);
        let body = json!({"title":"Guest notes","kind":"sandbox","snapshot":{},"syncUpdateV2":URL_SAFE_NO_PAD.encode(update)});
        let board = assert_status(
            f.request("POST", "/v1/boards/GuestClaim01/claim", Some(&owner))
                .json(&body)
                .send()
                .await
                .unwrap(),
            201,
        )
        .await;
        let doc_id = board["id"].as_str().unwrap();
        let token = token(&f, &owner, doc_id).await;
        let (_socket, received) = connect(&token).await;
        assert_eq!(
            received.transact().state_vector(),
            guest.transact().state_vector()
        );
        email_step_up(&f, &owner).await;
        let export = assert_status(
            f.request("GET", "/v1/me/export", Some(&owner))
                .send()
                .await
                .unwrap(),
            200,
        )
        .await;
        let data: Value = f
            .client
            .get(export["url"].as_str().unwrap())
            .send()
            .await
            .unwrap()
            .json()
            .await
            .unwrap();
        assert_eq!(
            data["boards"][0]["document"]["nodes"]["Note00000001"]["label"],
            "Private note: \u{65e5}\u{672c}"
        );
        assert_eq!(
            data["boards"][0]["document"]["nodes"]["Note00000001"]["futureFlag"],
            true
        );
        assert!(data["boards"][0].get("r2_key").is_none());
        assert_status(
            f.request("DELETE", "/v1/boards/GuestClaim01", Some(&owner))
                .send()
                .await
                .unwrap(),
            204,
        )
        .await;
        assert_status(
            f.request("POST", "/v1/boards/GuestClaim01/claim", Some(&owner))
                .json(&body)
                .send()
                .await
                .unwrap(),
            400,
        )
        .await;
        let mut redis = f.state.redis.clone().unwrap();
        let count: i64 = redis::cmd("EXISTS")
            .arg(format!("{}:ydoc:log:GuestClaim01", f.database))
            .query_async(&mut redis)
            .await
            .unwrap();
        assert_eq!(count, 0);
        f.close().await;
    }
}

#[path = "support/coach_admin.rs"]
mod coach_admin;
#[path = "support/code_practice.rs"]
mod code_practice;
#[path = "support/report_triage.rs"]
mod report_triage;
#[path = "support/study_sync.rs"]
mod study_sync;
#[path = "support/visits.rs"]
mod visits;

#[cfg(feature = "storage-integration-tests")]
#[path = "support/rooms_http.rs"]
mod rooms_http;

#[cfg(feature = "storage-integration-tests")]
#[path = "support/duels_http.rs"]
mod duels_http;

#[cfg(feature = "storage-integration-tests")]
#[path = "support/flush_http.rs"]
mod flush_http;

#[cfg(feature = "storage-integration-tests")]
#[path = "support/affinity_http.rs"]
mod affinity_http;

#[path = "support/b2_contracts.rs"]
mod b2_contracts;

#[path = "support/b2_security.rs"]
mod b2_security;

#[cfg(feature = "storage-integration-tests")]
#[path = "support/shares_http.rs"]
mod shares_http;

#[path = "support/daily_reads.rs"]
mod daily_reads;

#[path = "support/daily_rewards.rs"]
mod daily_rewards;

#[path = "support/profile_http.rs"]
mod profile_http;

#[path = "auth_http/friends.rs"]
mod friends;

#[path = "auth_http/board_reads.rs"]
mod board_reads;

#[path = "auth_http/marks.rs"]
mod marks;
#[path = "auth_http/notice_inbox.rs"]
mod notice_inbox;
#[path = "auth_http/notices.rs"]
mod notices;
#[path = "auth_http/unsubscribe.rs"]
mod unsubscribe;

#[cfg(feature = "storage-integration-tests")]
#[path = "support/path_shares.rs"]
mod path_shares;
