//! Privacy contract tests: the column decisions, the age rule, the export and
//! complete account deletion over Postgres, Redis and object storage.
//! Run with the same services and environment as the CI api-integration job:
//! `cargo test -p cogore-api --features storage-integration-tests --test privacy_http`.
#![cfg(feature = "storage-integration-tests")]
use std::{collections::BTreeMap, collections::BTreeSet, net::SocketAddr, sync::Arc};

use axum::{
    Form, Json, Router,
    extract::Query,
    http::{HeaderMap, StatusCode},
    response::{IntoResponse, Redirect, Response as AxumResponse},
    routing::{get, post},
};
use cogore_api::handlers::privacy::{SECTIONS, TABLES};
use cogore_common::{
    clock::{Clock, ManualClock},
    config::Config,
};
use object_store::ObjectStoreExt;
use reqwest::{Client, Response};
use serde_json::{Value, json};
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
    tasks: Vec<JoinHandle<()>>,
}

async fn smtp(mail: Arc<Mutex<Vec<String>>>) -> (u16, JoinHandle<()>) {
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let port = listener.local_addr().unwrap().port();
    let task = tokio::spawn(async move {
        loop {
            let (stream, _) = listener.accept().await.unwrap();
            let received = mail.clone();
            tokio::spawn(async move {
                let (read, mut write) = stream.into_split();
                let mut lines = BufReader::new(read).lines();
                write.write_all(b"220 test.local ESMTP\r\n").await.unwrap();
                let (mut data, mut letter) = (false, String::new());
                while let Some(line) = lines.next_line().await.unwrap() {
                    if data {
                        if line == "." {
                            received.lock().await.push(std::mem::take(&mut letter));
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
    (port, task)
}

/// Turnstile, GitHub and Jev stand-ins. Jev allows every text.
async fn providers() -> (String, JoinHandle<()>) {
    async fn turnstile(Form(values): Form<BTreeMap<String, String>>) -> Json<Value> {
        Json(json!({"success": values.get("response").map(String::as_str)==Some("fixture-proof")}))
    }
    async fn authorize(Query(query): Query<BTreeMap<String, String>>) -> AxumResponse {
        Redirect::to(&format!(
            "{}?code={}&state={}",
            query["redirect_uri"], query["code_challenge"], query["state"]
        ))
        .into_response()
    }
    async fn token(Form(form): Form<BTreeMap<String, String>>) -> AxumResponse {
        let verifier = form.get("code_verifier").cloned().unwrap_or_default();
        let actual = cogore_auth::crypto::encode(&cogore_auth::crypto::digest(verifier.as_bytes()));
        if form.get("code") != Some(&actual) {
            return (
                StatusCode::BAD_REQUEST,
                Json(json!({"error":"invalid_grant"})),
            )
                .into_response();
        }
        Json(json!({"access_token":"fixture-access-token","token_type":"bearer"})).into_response()
    }
    async fn user(headers: HeaderMap) -> AxumResponse {
        if headers.get("authorization").and_then(|v| v.to_str().ok())
            != Some("Bearer fixture-access-token")
        {
            return StatusCode::UNAUTHORIZED.into_response();
        }
        Json(json!({"id":9071,"login":"age-check-login"})).into_response()
    }
    async fn emails() -> Json<Value> {
        Json(json!([{"email":"github-age@example.test","verified":true,"primary":true}]))
    }
    async fn decisions(Json(body): Json<Value>) -> Json<Value> {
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
                } else if question["type"] == "score" {
                    json!({"type":"score","score":3.0,"legend":{},"probabilities":{},"confidence":1.0})
                } else {
                    json!({"type":"noul","noul":0.05})
                };
                (key.clone(), value)
            })
            .collect();
        Json(
            json!({"answers":answers,"usage":{"input_tokens":100,"output_tokens":10,"cost":0.000001}}),
        )
    }
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let url = format!("http://{}", listener.local_addr().unwrap());
    let router = Router::new()
        .route("/verify", post(turnstile))
        .route("/authorize", get(authorize))
        .route("/token", post(token))
        .route("/user", get(user))
        .route("/user/emails", get(emails))
        .route("/v1/systemone", post(decisions));
    let task = tokio::spawn(async move { axum::serve(listener, router).await.unwrap() });
    (url, task)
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
            .expect("Postgres is required for privacy tests");
        let database = format!("cogore_privacy_{}", Uuid::now_v7().simple());
        eprintln!("Isolated privacy database: {database}");
        sqlx::query(sqlx::AssertSqlSafe(format!("CREATE DATABASE {database}")))
            .execute(&admin)
            .await
            .unwrap();
        let prefix = database_url.rsplit_once('/').unwrap().0;
        let mail = Arc::new(Mutex::new(Vec::new()));
        let (smtp_port, smtp_task) = smtp(mail.clone()).await;
        let (provider, provider_task) = providers().await;
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let base = format!("http://{}", listener.local_addr().unwrap());
        let value =
            |name: &str| std::env::var(name).unwrap_or_else(|_| panic!("{name} is required"));
        let mut config = Config::from_values([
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
            ("TURNSTILE_VERIFY_URL".into(), format!("{provider}/verify")),
            ("GITHUB_CLIENT_ID".into(), "fixture-client".into()),
            (
                "GITHUB_CLIENT_SECRET".into(),
                "fixture-client-secret".into(),
            ),
            (
                "GITHUB_AUTHORIZE_URL".into(),
                format!("{provider}/authorize"),
            ),
            ("GITHUB_TOKEN_URL".into(), format!("{provider}/token")),
            ("GITHUB_API_URL".into(), provider.clone()),
            ("OPENROUTER_API_KEY".into(), "fixture-key".into()),
            ("JEV_BASE_URL".into(), format!("{provider}/v1/systemone")),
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
            mail,
            tasks: vec![server, smtp_task, provider_task],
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

    async fn last_letter(&self) -> String {
        self.mail
            .lock()
            .await
            .last()
            .unwrap()
            .replace("=\n", "")
            .replace("=3D", "=")
    }

    async fn last_code(&self) -> String {
        self.last_letter()
            .await
            .lines()
            .find_map(|line| line.strip_prefix("Subject: Your Cogore code: "))
            .expect("a code letter")
            .trim()
            .to_owned()
    }

    async fn start(&self, email: &str) -> String {
        status(
            self.request("POST", "/v1/auth/email/start", None)
                .json(&json!({"email":email,"locale":"en","turnstile":"fixture-proof"}))
                .send()
                .await
                .unwrap(),
            202,
        )
        .await;
        self.last_code().await
    }

    /// A new account with the age answer. Returns the session cookie.
    async fn signin(&self, email: &str) -> String {
        let code = self.start(email).await;
        let response = self
            .request("POST", "/v1/auth/email/verify", None)
            .json(&json!({"email":email,"code":code,"ageConfirmed":true}))
            .send()
            .await
            .unwrap();
        let cookie = cookie(&response);
        status(response, 200).await;
        cookie
    }

    async fn step_up(&self, cookie: &str) {
        status(
            self.request("POST", "/v1/me/step-up/email/start", Some(cookie))
                .json(&json!({"turnstile":"fixture-proof"}))
                .send()
                .await
                .unwrap(),
            202,
        )
        .await;
        let code = self.last_code().await;
        status(
            self.request("POST", "/v1/me/step-up", Some(cookie))
                .json(&json!({"method":"email","code":code}))
                .send()
                .await
                .unwrap(),
            200,
        )
        .await;
    }

    async fn me(&self, cookie: &str) -> Value {
        status(
            self.request("GET", "/v1/me", Some(cookie))
                .send()
                .await
                .unwrap(),
            200,
        )
        .await
    }

    async fn redis(&self) -> redis::aio::MultiplexedConnection {
        redis::Client::open(self.state.config.redis_url.as_ref().unwrap().expose())
            .unwrap()
            .get_multiplexed_async_connection()
            .await
            .unwrap()
    }

    async fn redis_keys(&self) -> Vec<String> {
        let mut redis = self.redis().await;
        let (mut cursor, mut keys) = (0_u64, Vec::new());
        loop {
            let (next, page): (u64, Vec<String>) = redis::cmd("SCAN")
                .arg(cursor)
                .arg("MATCH")
                .arg(format!("{}:*", self.database))
                .arg("COUNT")
                .arg(500)
                .query_async(&mut redis)
                .await
                .unwrap();
            keys.extend(page);
            cursor = next;
            if cursor == 0 {
                break;
            }
        }
        keys
    }

    /// Run every due job, as the worker would, with a bound on the loop.
    async fn drain_jobs(&self) {
        let worker =
            cogore_worker::Worker::new(self.pool.clone(), self.clock.clone(), &self.state.config)
                .unwrap();
        for _ in 0..500 {
            if !worker.run_once().await.unwrap() {
                return;
            }
        }
        panic!("Jobs did not finish");
    }

    async fn close(self) {
        if let Some(sync) = &self.state.sync {
            sync.crash_for_test().await;
        }
        let keys = self.redis_keys().await;
        let mut redis = self.redis().await;
        for task in self.tasks {
            task.abort();
            let _ = task.await;
        }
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

fn cookie(response: &Response) -> String {
    response
        .headers()
        .get_all("set-cookie")
        .iter()
        .map(|value| value.to_str().unwrap())
        .find(|value| value.starts_with("cg_session=") && !value.starts_with("cg_session=;"))
        .expect("session cookie")
        .split(';')
        .next()
        .unwrap()
        .to_owned()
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

#[tokio::test]
async fn every_database_column_has_one_privacy_decision() {
    let f = Fixture::new().await;
    let rows: Vec<(String, String)> = sqlx::query_as("SELECT c.table_name::text,c.column_name::text FROM information_schema.columns c JOIN information_schema.tables t ON t.table_schema=c.table_schema AND t.table_name=c.table_name WHERE c.table_schema='public' AND t.table_type='BASE TABLE' AND c.table_name<>'_sqlx_migrations'")
        .fetch_all(&f.pool)
        .await
        .unwrap();
    let actual: BTreeSet<(String, String)> = rows.into_iter().collect();
    let classified: BTreeSet<(String, String)> = TABLES
        .iter()
        .flat_map(|table| {
            table
                .export
                .iter()
                .chain(table.secret)
                .chain(table.internal)
                .map(|column| (table.name.to_owned(), (*column).to_owned()))
        })
        .collect();
    let missing: Vec<_> = actual.difference(&classified).collect();
    let stale: Vec<_> = classified.difference(&actual).collect();
    assert!(
        missing.is_empty(),
        "Classify these columns in crates/api/src/handlers/privacy.rs and docs/privacy/data-inventory.md: {missing:?}"
    );
    assert!(
        stale.is_empty(),
        "These classified columns do not exist: {stale:?}"
    );
    f.close().await;
}

#[tokio::test]
async fn new_accounts_need_the_age_answer_and_start_private() {
    let f = Fixture::new().await;
    // Email code: the code stays usable until the person answers.
    let code = f.start("age-code@example.test").await;
    let answer = status(
        f.request("POST", "/v1/auth/email/verify", None)
            .json(&json!({"email":"age-code@example.test","code":code}))
            .send()
            .await
            .unwrap(),
        409,
    )
    .await;
    assert_eq!(answer["code"], "auth.age_required");
    let count: i64 = sqlx::query_scalar("SELECT count(*) FROM users")
        .fetch_one(&f.pool)
        .await
        .unwrap();
    assert_eq!(count, 0, "no account before the answer");
    let wrong = if code == "000000" { "000001" } else { "000000" };
    status(
        f.request("POST", "/v1/auth/email/verify", None)
            .json(&json!({"email":"age-code@example.test","code":wrong}))
            .send()
            .await
            .unwrap(),
        400,
    )
    .await;
    let response = f
        .request("POST", "/v1/auth/email/verify", None)
        .json(&json!({"email":"age-code@example.test","code":code,"ageConfirmed":true}))
        .send()
        .await
        .unwrap();
    let session = cookie(&response);
    let body = status(response, 200).await;
    assert_eq!(body["user"]["publicProfile"], false);
    assert_eq!(body["user"]["showOnLeaderboards"], false);
    let confirmed: Option<time::OffsetDateTime> = sqlx::query_scalar(
        "SELECT a.confirmed_at FROM users u LEFT JOIN age_confirmations a ON a.user_id=u.id WHERE u.email='age-code@example.test'",
    )
    .fetch_one(&f.pool)
    .await
    .unwrap();
    assert_eq!(confirmed, Some(f.clock.now()));
    // A returning person signs in with no question.
    let code = f.start("age-code@example.test").await;
    status(
        f.request("POST", "/v1/auth/email/verify", None)
            .json(&json!({"email":"age-code@example.test","code":code}))
            .send()
            .await
            .unwrap(),
        200,
    )
    .await;
    status(
        f.request("GET", "/v1/me", Some(&session))
            .send()
            .await
            .unwrap(),
        200,
    )
    .await;

    // Email link: reading the link does not use it.
    f.start("age-link@example.test").await;
    let letter = f.last_letter().await;
    let token = letter
        .lines()
        .find_map(|line| line.strip_prefix("Sign in: "))
        .and_then(|link| link.split("#t=").nth(1))
        .expect("plain text sign-in link")
        .to_owned();
    let answer = status(
        f.request("POST", "/v1/auth/email/link", None)
            .json(&json!({"t":token}))
            .send()
            .await
            .unwrap(),
        409,
    )
    .await;
    assert_eq!(answer["code"], "auth.age_required");
    let response = f
        .request("POST", "/v1/auth/email/link", None)
        .json(&json!({"t":token,"ageConfirmed":true}))
        .send()
        .await
        .unwrap();
    cookie(&response);
    status(response, 200).await;

    // GitHub first sign-in: no account and no identity without the answer.
    let github = |age: bool| {
        let path = if age {
            "/v1/auth/github/start?return_to=/settings&age_confirmed=true"
        } else {
            "/v1/auth/github/start?return_to=/settings"
        };
        f.request("GET", path, None).send()
    };
    for age in [false, true] {
        let start = github(age).await.unwrap();
        assert_eq!(start.status(), 303);
        let oauth = start
            .headers()
            .get_all("set-cookie")
            .iter()
            .map(|value| value.to_str().unwrap())
            .find(|value| value.starts_with("cg_oauth="))
            .unwrap()
            .split(';')
            .next()
            .unwrap()
            .to_owned();
        let provider = f
            .client
            .get(start.headers()["location"].to_str().unwrap())
            .send()
            .await
            .unwrap();
        let callback = provider.headers()["location"].to_str().unwrap().to_owned();
        let done = f
            .client
            .get(callback)
            .header("Cookie", &oauth)
            .send()
            .await
            .unwrap();
        assert_eq!(done.status(), 303);
        let identities: i64 =
            sqlx::query_scalar("SELECT count(*) FROM identities WHERE provider='github'")
                .fetch_one(&f.pool)
                .await
                .unwrap();
        if age {
            assert_eq!(done.headers()["location"], "http://localhost:4321/settings");
            assert_eq!(identities, 1);
            let confirmed: bool = sqlx::query_scalar(
                "SELECT EXISTS(SELECT 1 FROM age_confirmations a WHERE a.user_id=u.id) AND NOT u.show_on_leaderboards FROM users u WHERE u.email='github-age@example.test'",
            )
            .fetch_one(&f.pool)
            .await
            .unwrap();
            assert!(confirmed);
        } else {
            assert_eq!(
                done.headers()["location"],
                "http://localhost:4321/signin/link#age=github"
            );
            assert!(
                done.headers()
                    .get_all("set-cookie")
                    .iter()
                    .all(|value| { !value.to_str().unwrap().starts_with("cg_session=") })
            );
            assert_eq!(identities, 0);
        }
    }

    // Passkey sign-up always makes an account, so it needs the answer first.
    let answer = status(
        f.request("POST", "/v1/auth/passkey/register/start", None)
            .json(&json!({"locale":"en","turnstile":"fixture-proof"}))
            .send()
            .await
            .unwrap(),
        409,
    )
    .await;
    assert_eq!(answer["code"], "auth.age_required");
    status(
        f.request("POST", "/v1/auth/passkey/register/start", None)
            .json(&json!({"locale":"en","turnstile":"fixture-proof","ageConfirmed":true}))
            .send()
            .await
            .unwrap(),
        200,
    )
    .await;
    f.close().await;
}

#[tokio::test]
async fn global_privacy_control_is_read_and_never_stored() {
    let f = Fixture::new().await;
    let session = f.signin("gpc@example.test").await;
    let before: i64 = sqlx::query_scalar("SELECT count(*) FROM audit_log")
        .fetch_one(&f.pool)
        .await
        .unwrap();
    let with = f
        .request("GET", "/v1/me", Some(&session))
        .header("Sec-GPC", "1")
        .send()
        .await
        .unwrap();
    assert_eq!(with.headers()["cogore-gpc"], "1");
    let without = f
        .request("GET", "/v1/me", Some(&session))
        .send()
        .await
        .unwrap();
    assert!(without.headers().get("cogore-gpc").is_none());
    let prefs: String = sqlx::query_scalar("SELECT prefs::text FROM users")
        .fetch_one(&f.pool)
        .await
        .unwrap();
    assert!(!prefs.to_ascii_lowercase().contains("gpc"));
    let after: i64 = sqlx::query_scalar("SELECT count(*) FROM audit_log")
        .fetch_one(&f.pool)
        .await
        .unwrap();
    assert_eq!(before, after);
    f.close().await;
}

/// A passing ranked run of signal-01 from the reference board.
fn run_request() -> Value {
    let path = std::env::var("TEST_CONTENT_MANIFEST").unwrap_or_else(|_| {
        format!(
            "{}/../../apps/web/public/packs/manifest.json",
            env!("CARGO_MANIFEST_DIR")
        )
    });
    let pack = cogore_api::content::load(std::path::Path::new(&path))
        .expect("Build the signal-01 content pack before privacy tests");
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

/// Find every row in every table whose text holds one of the needles.
async fn rows_with(pool: &sqlx::PgPool, needles: &[String]) -> Vec<String> {
    let tables: Vec<String> = sqlx::query_scalar("SELECT table_name::text FROM information_schema.tables WHERE table_schema='public' AND table_type='BASE TABLE' AND table_name<>'_sqlx_migrations' ORDER BY 1")
        .fetch_all(pool)
        .await
        .unwrap();
    let mut found = Vec::new();
    for table in tables {
        assert!(
            table
                .bytes()
                .all(|byte| byte.is_ascii_lowercase() || byte == b'_')
        );
        let rows: Vec<String> = sqlx::query_scalar(sqlx::AssertSqlSafe(format!(
            "SELECT t::text FROM {table} t WHERE EXISTS(SELECT 1 FROM unnest($1::text[]) n WHERE position(n IN lower(t::text))>0)"
        )))
        .bind(needles)
        .fetch_all(pool)
        .await
        .unwrap();
        found.extend(rows.into_iter().map(|row| format!("{table}: {row}")));
    }
    found
}

#[tokio::test]
async fn account_export_and_deletion_cover_every_store() {
    let f = Fixture::new().await;
    let email = "privacy-owner@example.test";
    let owner = f.signin(email).await;
    let friend = f.signin("privacy-friend@example.test").await;
    let owner_user = f.me(&owner).await;
    let friend_user = f.me(&friend).await;
    let user = Uuid::parse_str(owner_user["id"].as_str().unwrap()).unwrap();
    // Letters only: a handle with 7 or more digits waits for review.
    let tail: String = user.simple().to_string()[24..]
        .chars()
        .map(|c| match c.to_digit(10) {
            Some(digit) => char::from(b'g' + digit as u8),
            None => c,
        })
        .collect();
    let handle = format!("privacy-{tail}");
    // Correction: the handle changes at once; a display name waits for review.
    let changed = status(
        f.request("PATCH", "/v1/me", Some(&owner))
            .json(&json!({"handle":handle,"publicProfile":true,"showOnLeaderboards":true}))
            .send()
            .await
            .unwrap(),
        200,
    )
    .await;
    assert_eq!(changed["handle"], handle);
    status(
        f.request("PATCH", "/v1/me", Some(&owner))
            .json(&json!({"displayName":"Private Owner Name"}))
            .send()
            .await
            .unwrap(),
        409,
    )
    .await;
    status(
        f.request("PATCH", "/v1/me", Some(&friend))
            .json(&json!({"publicProfile":true}))
            .send()
            .await
            .unwrap(),
        200,
    )
    .await;
    // Friends, both ways.
    let request = status(
        f.request("POST", "/v1/me/friend-requests", Some(&owner))
            .json(&json!({"handle":friend_user["handle"]}))
            .send()
            .await
            .unwrap(),
        201,
    )
    .await;
    status(
        f.request(
            "POST",
            &format!(
                "/v1/me/friend-requests/{}/accept",
                request["id"].as_str().unwrap()
            ),
            Some(&friend),
        )
        .send()
        .await
        .unwrap(),
        200,
    )
    .await;
    // A cloud board with a document in object storage, and a share of it.
    let board = status(
        f.request("POST", "/v1/boards", Some(&owner))
            .json(&json!({"title":format!("Board of {handle}"),"kind":"sandbox","snapshot":{"parts":[],"zones":[],"connections":[]}}))
            .send()
            .await
            .unwrap(),
        201,
    )
    .await;
    let board_id = board["id"].as_str().unwrap().to_owned();
    let mut share = f
        .request("POST", "/v1/shares", Some(&owner))
        .json(&json!({"kind":"board","source":{"type":"saved","boardId":board_id},"title":"Owner share","public":true}))
        .send()
        .await
        .unwrap();
    for _ in 0..20 {
        if share.status() != 503 {
            break;
        }
        tokio::time::sleep(std::time::Duration::from_millis(500)).await;
        share = f
            .request("POST", "/v1/shares", Some(&owner))
            .json(&json!({"kind":"board","source":{"type":"saved","boardId":board_id},"title":"Owner share","public":true}))
            .send()
            .await
            .unwrap();
    }
    status(share, 201).await;
    // A room with a chat message.
    let room = status(
        f.request("POST", "/v1/rooms", Some(&owner))
            .json(&json!({"title":"Owner room","levelRef":"signal-01","maxMembers":2}))
            .send()
            .await
            .unwrap(),
        201,
    )
    .await;
    let room_id = room["id"].as_str().unwrap().to_owned();
    status(
        f.request("POST", &format!("/v1/rooms/{room_id}/chat"), Some(&owner))
            .json(&json!({"text":"Hello from the owner"}))
            .send()
            .await
            .unwrap(),
        201,
    )
    .await;
    // A ranked run. After deletion it stays, with no owner, for histogram integrity.
    status(
        f.request("POST", "/v1/runs", Some(&owner))
            .json(&run_request())
            .send()
            .await
            .unwrap(),
        201,
    )
    .await;
    let run_ids: Vec<Uuid> = sqlx::query_scalar("SELECT id FROM runs WHERE user_id=$1")
        .bind(user)
        .fetch_all(&f.pool)
        .await
        .unwrap();
    assert_eq!(run_ids.len(), 1);
    // Feedback and reports in both directions.
    status(
        f.request("POST", "/v1/feedback", Some(&owner))
            .json(&json!({"kind":"idea","text":"A private idea.","context":{"route":"/settings"}}))
            .send()
            .await
            .unwrap(),
        201,
    )
    .await;
    status(
        f.request("POST", "/v1/reports", Some(&owner))
            .json(&json!({"subjectKind":"profile","subjectId":friend_user["id"],"reason":"Check this profile."}))
            .send()
            .await
            .unwrap(),
        201,
    )
    .await;
    status(
        f.request("POST", "/v1/reports", Some(&friend))
            .json(&json!({"subjectKind":"profile","subjectId":owner_user["id"],"reason":"Check this profile."}))
            .send()
            .await
            .unwrap(),
        201,
    )
    .await;
    // A web push subscription has no route yet. Store one as the route would.
    sqlx::query("INSERT INTO push_subscriptions(id,user_id,endpoint,keys,created_at) VALUES($1,$2,'https://push.example.test/owner','{}',$3)")
        .bind(Uuid::now_v7()).bind(user).bind(f.clock.now()).execute(&f.pool).await.unwrap();
    // A code practice session with a filtered upload, as the upload route stores it.
    sqlx::query("INSERT INTO code_sessions(id,user_id,problem_id,level,language,status,upload_token_hash,created_at,expires_at,uploaded_at,bundle,updated_at) VALUES($1,$2,'parcel-locker','senior','Rust','received',$3,$4,$4,$4,$5,$4)")
        .bind(Uuid::now_v7()).bind(user).bind(vec![7_u8; 32]).bind(f.clock.now())
        .bind(json!({"files":[{"path":"src/locker.rs","content":"pub struct Locker;"}],"notes":null,"skipped":0,"redacted":false,"tokens":10}))
        .execute(&f.pool).await.unwrap();
    // Study data: a note and a deleted card.
    let study = status(
        f.request("POST", "/v1/me/study", Some(&owner))
            .json(&json!({"cursor":null,"items":[
                {"kind":"note","key":"n1","value":{"text":"owner-study-note"},"updatedAt":"2026-09-01T10:00:00.000Z","deleted":false},
                {"kind":"card","key":"own:c1","value":null,"updatedAt":"2026-09-01T10:00:00.000Z","deleted":true}
            ]}))
            .send()
            .await
            .unwrap(),
        200,
    )
    .await;
    assert_eq!(study["items"].as_array().unwrap().len(), 2);
    // Redis entries that the worker and matchmaking write for an account.
    let mut redis = f.redis().await;
    let ns = &f.database;
    let member = user.to_string();
    let _: i64 = redis::cmd("ZADD")
        .arg(format!("{ns}:lb:level:signal-01:cost"))
        .arg(10)
        .arg(&member)
        .query_async(&mut redis)
        .await
        .unwrap();
    let _: i64 = redis::cmd("ZADD")
        .arg(format!("{ns}:lb:daily:1"))
        .arg(5)
        .arg(&member)
        .query_async(&mut redis)
        .await
        .unwrap();
    let _: i64 = redis::cmd("ZADD")
        .arg(format!("{ns}:duel:q:live"))
        .arg(1500)
        .arg(&member)
        .query_async(&mut redis)
        .await
        .unwrap();
    let _: i64 = redis::cmd("HSET")
        .arg(format!("{ns}:mfa:fail:{member}"))
        .arg("count")
        .arg(1)
        .query_async(&mut redis)
        .await
        .unwrap();

    // Export: a fresh sign-in proof first.
    let denied = status(
        f.request("GET", "/v1/me/export", Some(&owner))
            .send()
            .await
            .unwrap(),
        403,
    )
    .await;
    assert_eq!(denied["code"], "auth.step_up");
    f.step_up(&owner).await;
    let export = status(
        f.request("GET", "/v1/me/export", Some(&owner))
            .send()
            .await
            .unwrap(),
        200,
    )
    .await;
    let url = export["url"].as_str().unwrap();
    assert!(!url.contains(&member), "the object key holds no account id");
    let body = status(f.client.get(url).send().await.unwrap(), 200).await;
    assert_eq!(body["schemaVersion"], 2);
    for section in SECTIONS {
        assert!(
            body[section.name].is_array(),
            "missing section {}",
            section.name
        );
    }
    assert_eq!(body["profile"][0]["handle"], handle);
    assert_eq!(body["profile"][0]["email"], email);
    assert!(body["ageConfirmation"][0]["confirmed_at"].is_string());
    assert_eq!(
        body["profileTextRequests"][0]["proposed"]["displayName"],
        "Private Owner Name"
    );
    assert!(body["boards"][0]["document"].is_object());
    assert!(
        body["shares"][0]["imageUrl"]
            .as_str()
            .unwrap()
            .starts_with("http")
    );
    assert_eq!(body["messages"][0]["text"], "Hello from the owner");
    assert_eq!(body["friends"].as_array().unwrap().len(), 1);
    assert_eq!(
        body["pushSubscriptions"][0]["endpoint"],
        "https://push.example.test/owner"
    );
    assert_eq!(body["codePractice"][0]["problem_id"], "parcel-locker");
    assert_eq!(
        body["codePractice"][0]["bundle"]["files"][0]["path"],
        "src/locker.rs"
    );
    assert_eq!(body["study"].as_array().unwrap().len(), 2);
    assert_eq!(body["study"][1]["value"]["text"], "owner-study-note");
    assert!(body["study"][0]["value"].is_null());
    assert!(body["study"][0].get("value_hash").is_none());
    let text = body.to_string();
    for secret in [
        "token_hash",
        "code_hmac",
        "secret_enc",
        "passkey_json",
        "invite_code",
        "ip_hash",
    ] {
        assert!(!text.contains(secret), "{secret} is in the export");
    }
    assert!(!text.contains("privacy-friend@example.test"));

    // Objects that belong to the account, before deletion.
    let private_keys: Vec<String> = sqlx::query_scalar("SELECT r2_key FROM boards WHERE owner_id=$1 AND r2_key IS NOT NULL UNION SELECT object_key FROM account_exports WHERE user_id=$1")
        .bind(user).fetch_all(&f.pool).await.unwrap();
    assert!(
        private_keys.len() >= 2,
        "a board document and an export exist"
    );
    let private = f.state.private_storage.as_ref().unwrap();
    for key in &private_keys {
        private
            .head(&object_store::path::Path::from(key.as_str()))
            .await
            .unwrap();
    }

    // Delete: step-up, a seven-day wait, then the worker.
    let deletion = status(
        f.request("DELETE", "/v1/me", Some(&owner))
            .send()
            .await
            .unwrap(),
        200,
    )
    .await;
    assert!(deletion["deleteAt"].is_string());
    f.drain_jobs().await;
    let public_keys: Vec<String> = sqlx::query_scalar("SELECT og_key FROM shares WHERE owner_id=$1 AND og_key IS NOT NULL AND og_key NOT LIKE 'og/level/%'")
        .bind(user).fetch_all(&f.pool).await.unwrap();
    f.clock.advance(7 * 86400 + 60);
    f.drain_jobs().await;
    // The Redis erase runs 5 minutes after the deletion.
    let pending: i64 = sqlx::query_scalar(
        "SELECT count(*) FROM jobs WHERE kind='privacy.erase_cache' AND status='pending'",
    )
    .fetch_one(&f.pool)
    .await
    .unwrap();
    assert_eq!(pending, 1);
    f.clock.advance(5 * 60);
    f.drain_jobs().await;

    let gone: bool = sqlx::query_scalar("SELECT NOT EXISTS(SELECT 1 FROM users WHERE id=$1)")
        .bind(user)
        .fetch_one(&f.pool)
        .await
        .unwrap();
    assert!(gone, "the account row is deleted");
    // Postgres: no row in any table holds the account id, email or handle.
    let needles = vec![
        member.clone(),
        email.to_owned(),
        handle.clone(),
        "owner-study-note".to_owned(),
    ];
    let left = rows_with(&f.pool, &needles).await;
    assert!(left.is_empty(), "personal data is left: {left:#?}");
    // Ranked runs stay without an owner, for histogram integrity.
    let anonymous: i64 =
        sqlx::query_scalar("SELECT count(*) FROM runs WHERE id=ANY($1) AND user_id IS NULL")
            .bind(&run_ids)
            .fetch_one(&f.pool)
            .await
            .unwrap();
    assert_eq!(anonymous, 1);
    // Object storage: the documents, the export and the share image are gone.
    for key in &private_keys {
        assert!(
            matches!(
                private
                    .head(&object_store::path::Path::from(key.as_str()))
                    .await,
                Err(object_store::Error::NotFound { .. })
            ),
            "{key} is left"
        );
    }
    let public = cogore_common::storage::public(&f.state.config)
        .unwrap()
        .unwrap();
    for key in &public_keys {
        assert!(
            matches!(
                public
                    .head(&object_store::path::Path::from(key.as_str()))
                    .await,
                Err(object_store::Error::NotFound { .. })
            ),
            "{key} is left"
        );
    }
    // Redis: no key name or value holds the account id.
    let subject = cogore_auth::crypto::encode(user.as_bytes());
    for key in f.redis_keys().await {
        assert!(
            !key.contains(&member) && !key.contains(&subject),
            "Redis key {key} is left"
        );
        let kind: String = redis::cmd("TYPE")
            .arg(&key)
            .query_async(&mut redis)
            .await
            .unwrap();
        let held = match kind.as_str() {
            "zset" => redis::cmd("ZSCORE")
                .arg(&key)
                .arg(&member)
                .query_async::<Option<f64>>(&mut redis)
                .await
                .unwrap()
                .is_some(),
            "string" => redis::cmd("GET")
                .arg(&key)
                .query_async::<Vec<u8>>(&mut redis)
                .await
                .unwrap()
                .windows(member.len())
                .any(|part| part == member.as_bytes()),
            "hash" => redis::cmd("HGETALL")
                .arg(&key)
                .query_async::<Vec<String>>(&mut redis)
                .await
                .unwrap()
                .iter()
                .any(|value| value.contains(&member)),
            _ => false,
        };
        assert!(!held, "Redis key {key} holds the account id");
    }
    // The other person keeps their account, without the friend link.
    let friend_view = f.me(&friend).await;
    assert_eq!(friend_view["id"], friend_user["id"]);
    let friends: i64 = sqlx::query_scalar("SELECT count(*) FROM friends")
        .fetch_one(&f.pool)
        .await
        .unwrap();
    assert_eq!(friends, 0);
    f.close().await;
}
