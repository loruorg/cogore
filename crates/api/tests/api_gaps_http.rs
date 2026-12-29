//! API gaps for the return and collab features: RET-02, RET-04, RET-08, RET-09,
//! RET-15, JEV-12 and the COL-01 duel seed. Live HTTP, Postgres and Redis.
use std::{net::SocketAddr, sync::Arc};

use axum::{Json, Router, extract::State, routing::post};
use cogore_common::{
    clock::{Clock, ManualClock},
    config::Config,
};
use reqwest::{Client, Response};
use serde_json::{Value, json};
use sqlx::Row;
use tokio::{sync::Mutex, task::JoinHandle};
use uuid::Uuid;

const DAY: i64 = 86_400;

struct Fixture {
    state: cogore_api::AppState,
    client: Client,
    base: String,
    pool: sqlx::PgPool,
    admin: sqlx::PgPool,
    database: String,
    clock: Arc<ManualClock>,
    tasks: Vec<JoinHandle<()>>,
}

fn manifest() -> String {
    std::env::var("TEST_CONTENT_MANIFEST").unwrap_or_else(|_| {
        format!(
            "{}/../../apps/web/public/packs/manifest.json",
            env!("CARGO_MANIFEST_DIR")
        )
    })
}

impl Fixture {
    async fn new(extra: Vec<(String, String)>) -> Self {
        let database_url = std::env::var("TEST_DATABASE_URL").unwrap_or_else(|_| {
            "postgres://cogore:local-development-only@127.0.0.1:55432/cogore".into()
        });
        let redis_url =
            std::env::var("TEST_REDIS_URL").unwrap_or_else(|_| "redis://127.0.0.1:56379".into());
        let admin = cogore_db::connect(&database_url)
            .await
            .expect("Postgres is required for API integration tests");
        let database = format!("cogore_test_{}", Uuid::now_v7().simple());
        eprintln!("Isolated api gaps database: {database}");
        sqlx::query(sqlx::AssertSqlSafe(format!("CREATE DATABASE {database}")))
            .execute(&admin)
            .await
            .unwrap();
        let (prefix, _) = database_url.rsplit_once('/').unwrap();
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
                (
                    "DOC_TOKEN_KEY".into(),
                    "local-test-document-signing-key-32bytes".into(),
                ),
            ]
            .into_iter()
            .chain(extra),
        )
        .unwrap();
        if std::path::Path::new(&manifest()).exists() {
            config.content_pack_path = Some(manifest());
        }
        let clock = Arc::new(ManualClock::new(1_791_000_000));
        let state = cogore_api::AppState::connect(config, clock.clone())
            .await
            .unwrap();
        let pool = state.pool.clone().unwrap();
        let saved = state.clone();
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
            state: saved,
            client: Client::new(),
            base,
            pool,
            admin,
            database,
            clock,
            tasks: vec![server],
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

    /// A ranked-visible account with a session cookie.
    async fn player(&self, handle: &str) -> (Uuid, String) {
        let user = Uuid::now_v7();
        sqlx::query(
            "INSERT INTO users(id,handle,created_at,show_on_leaderboards) VALUES($1,$2,$3,true)",
        )
        .bind(user)
        .bind(handle)
        .bind(self.clock.now() - time::Duration::days(30))
        .execute(&self.pool)
        .await
        .unwrap();
        let auth = self.state.auth.as_ref().unwrap();
        let meta = cogore_auth::RequestMeta {
            ip: "127.0.0.1".into(),
            device_label: "test".into(),
            country: None,
        };
        let cogore_auth::SignIn::Session { token, .. } =
            auth.create_session(user, false, &meta).await.unwrap()
        else {
            panic!("session expected")
        };
        (user, format!("cg_session={token}"))
    }

    /// Keep sessions inside their 30-day idle limit after the clock moves.
    async fn touch(&self) {
        sqlx::query("UPDATE sessions SET last_seen_at=$1,idle_expires_at=$1+interval '30 days'")
            .bind(self.clock.now())
            .execute(&self.pool)
            .await
            .unwrap();
    }

    async fn get(&self, path: &str, cookie: Option<&str>) -> Value {
        status(self.request("GET", path, cookie).send().await.unwrap(), 200).await
    }

    async fn post(&self, path: &str, cookie: &str, body: &Value, expected: u16) -> Value {
        status(
            self.request("POST", path, Some(cookie))
                .json(body)
                .send()
                .await
                .unwrap(),
            expected,
        )
        .await
    }

    async fn close(self) {
        for task in self.tasks {
            task.abort();
            let _ = task.await;
        }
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

async fn status(response: Response, expected: u16) -> Value {
    let actual = response.status().as_u16();
    let text = response.text().await.unwrap();
    assert_eq!(actual, expected, "HTTP body: {text}");
    if text.is_empty() {
        Value::Null
    } else {
        serde_json::from_str(&text).unwrap()
    }
}

/// A verified pass of the signal-01 reference board.
fn signal_run() -> Value {
    let pack = cogore_api::content::load(std::path::Path::new(&manifest()))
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

async fn publish_daily(f: &Fixture, n: i32, date: time::Date) {
    let pack = cogore_api::content::load(std::path::Path::new(&manifest())).unwrap();
    let built = &pack.levels["signal-01"];
    sqlx::query("INSERT INTO daily_levels(n,date,status,level_spec,gen_meta,source) VALUES($1,$2,'published',$3,$4,'manual')")
        .bind(n).bind(date).bind(serde_json::to_value(&built.spec).unwrap())
        .bind(json!({"par":built.par,"packUrls":{"core":"http://localhost:59000/cogore-public/daily-test.json"}}))
        .execute(&f.pool).await.unwrap();
}

fn daily_run(n: i32) -> Value {
    let mut body = signal_run();
    body["levelRef"] = json!(format!("daily:{n}"));
    body["mode"] = json!("daily");
    body
}

#[tokio::test]
async fn equal_scores_share_ranks_and_rows_carry_totals_and_run_numbers() {
    let f = Fixture::new(vec![]).await;
    let today = f.clock.now().date();
    publish_daily(&f, 1, today).await;
    let (_, ana) = f.player("rank-ana").await;
    let (_, ben) = f.player("rank-ben").await;
    let (_, cy) = f.player("rank-cy").await;
    // RET-08: two equal Daily scores share rank 1 in the run response.
    let first = f.post("/v1/runs", &ana, &daily_run(1), 201).await;
    let second = f.post("/v1/runs", &ben, &daily_run(1), 201).await;
    assert_eq!(first["rank"], 1);
    assert_eq!(second["rank"], 1);
    assert!(first.get("practiceReason").is_none());
    // A second pass of the same day is practice and says why.
    let again = f.post("/v1/runs", &ana, &daily_run(1), 201).await;
    assert!(again["rank"].is_null());
    assert_eq!(again["practiceReason"], "already_ranked");
    // RET-09: the board gives the total and the run numbers of each row.
    let board = f.get("/v1/leaderboards/daily:1", Some(&cy)).await;
    assert_eq!(board["total"], 2);
    let items = board["items"].as_array().unwrap();
    assert_eq!(items.len(), 2);
    for row in items {
        assert_eq!(row["rank"], 1, "equal scores share a rank: {row}");
        assert_eq!(row["costUsdMonth"], first["report"]["costUsdMonth"]);
        assert_eq!(row["p99Ms"], first["report"]["p99Ms"]);
        assert_eq!(row["parts"], first["report"]["parts"]);
        assert_eq!(row["solveMs"], 12000);
    }
    assert!(board["me"].is_null());
    // The caller's own row comes back with the shared rank.
    let mine = f.get("/v1/leaderboards/daily:1", Some(&ben)).await;
    assert_eq!(mine["me"]["rank"], 1);
    assert_eq!(mine["me"]["handle"], "rank-ben");
    // A page past the end still has the total.
    let empty = f.get("/v1/leaderboards/daily:1?cursor=50", None).await;
    assert_eq!(empty["total"], 2);
    assert_eq!(empty["items"], json!([]));
    // Level scopes rank equal costs together too.
    f.post("/v1/runs", &ana, &signal_run(), 201).await;
    f.post("/v1/runs", &ben, &signal_run(), 201).await;
    let level = f.get("/v1/leaderboards/level:signal-01:cost", None).await;
    assert_eq!(level["total"], 2);
    let rows = level["items"].as_array().unwrap();
    assert!(rows.iter().all(|row| row["rank"] == 1), "{level}");
    assert!(rows.iter().all(|row| row["costUsdMonth"].is_number()));
    // Duel ratings have no run numbers.
    let duel = f.get("/v1/leaderboards/duel", None).await;
    assert_eq!(duel["total"], 0);
    f.close().await;
}

#[tokio::test]
async fn a_daily_pass_after_midnight_is_saved_as_practice_and_says_so() {
    let f = Fixture::new(vec![]).await;
    let day = f.clock.now().date();
    publish_daily(&f, 1, day).await;
    let (_, late) = f.player("late-one").await;
    // The pass waited in the outbox until after 00:00 UTC.
    let midnight = day.next_day().unwrap().midnight().assume_utc();
    f.clock
        .advance(midnight.unix_timestamp() - f.clock.unix_seconds() + 60);
    f.touch().await;
    let response = f.post("/v1/runs", &late, &daily_run(1), 201).await;
    assert_eq!(response["practiceReason"], "day_ended");
    assert!(response["rank"].is_null());
    let mode: String = sqlx::query_scalar("SELECT mode FROM runs")
        .fetch_one(&f.pool)
        .await
        .unwrap();
    assert_eq!(mode, "practice");
    let ranked: i64 = sqlx::query_scalar("SELECT count(*) FROM daily_results")
        .fetch_one(&f.pool)
        .await
        .unwrap();
    assert_eq!(ranked, 0);
    f.close().await;
}

#[tokio::test]
async fn streak_says_when_a_freeze_covered_the_gap_and_where_a_streak_ended() {
    let f = Fixture::new(vec![]).await;
    let today = f.clock.now().date();
    publish_daily(&f, 1, today).await;
    let (bridged, bridged_cookie) = f.player("streak-bridged").await;
    let (open, open_cookie) = f.player("streak-open").await;
    let (ended, ended_cookie) = f.player("streak-ended").await;
    let (_, fresh_cookie) = f.player("streak-fresh").await;
    let seed = |user: Uuid, current: i32, best: i32, days_ago: i64, freezes: i16| {
        sqlx::query("INSERT INTO daily_streaks(user_id,current_streak,best_streak,last_pass_date,freezes) VALUES($1,$2,$3,$4,$5)")
            .bind(user).bind(current).bind(best).bind(today - time::Duration::days(days_ago)).bind(freezes)
            .execute(&f.pool)
    };
    seed(bridged, 6, 6, 2, 1).await.unwrap();
    seed(open, 4, 9, 2, 1).await.unwrap();
    seed(ended, 23, 41, 10, 0).await.unwrap();
    // Today's pass follows one missed day. The one freeze covers it.
    f.post("/v1/runs", &bridged_cookie, &daily_run(1), 201)
        .await;
    let streak = &f.get("/v1/me/progression", Some(&bridged_cookie)).await["streak"];
    assert_eq!(streak["current"], 7);
    assert_eq!(streak["freezeUsed"], true);
    assert!(streak["endedAt"].is_null());
    // The 7th day earns a new freeze.
    assert_eq!(streak["freezes"], 1);
    // An open gap that a freeze covers now.
    let streak = &f.get("/v1/me/progression", Some(&open_cookie)).await["streak"];
    assert_eq!(streak["current"], 4);
    assert_eq!(streak["freezeUsed"], true);
    assert!(streak["endedAt"].is_null());
    // A break: "Streak ended at 23. Best 41."
    let streak = &f.get("/v1/me/progression", Some(&ended_cookie)).await["streak"];
    assert_eq!(streak["current"], 0);
    assert_eq!(streak["endedAt"], 23);
    assert_eq!(streak["longest"], 41);
    assert_eq!(streak["freezeUsed"], false);
    let streak = &f.get("/v1/me/progression", Some(&fresh_cookie)).await["streak"];
    assert!(streak["endedAt"].is_null());
    assert_eq!(streak["freezeUsed"], false);
    // Two days later the bridged gap is old news and the freeze covers nothing.
    f.clock.advance(DAY);
    f.touch().await;
    let streak = &f.get("/v1/me/progression", Some(&bridged_cookie)).await["streak"];
    assert_eq!(streak["current"], 7);
    assert_eq!(streak["freezeUsed"], true, "yesterday's pass bridged a gap");
    let stored: i16 =
        sqlx::query_scalar("SELECT last_gap_freezes FROM daily_streaks WHERE user_id=$1")
            .bind(bridged)
            .fetch_one(&f.pool)
            .await
            .unwrap();
    assert_eq!(stored, 1);
    f.close().await;
}

#[tokio::test]
async fn concept_review_intervals_grow_3_7_5_18_75_days() {
    let f = Fixture::new(vec![]).await;
    let (user, cookie) = f.player("concept-learner").await;
    let stability = || async {
        sqlx::query("SELECT concept_id,stability_days,reviews FROM concept_memory WHERE user_id=$1 ORDER BY concept_id")
            .bind(user).fetch_all(&f.pool).await.unwrap()
            .iter().map(|row| (row.get::<String,_>("concept_id"), row.get::<f64,_>("stability_days"), row.get::<i32,_>("reviews")))
            .collect::<Vec<_>>()
    };
    f.post("/v1/runs", &cookie, &signal_run(), 201).await;
    let first = stability().await;
    assert!(!first.is_empty());
    assert!(
        first.iter().all(|(_, s, r)| *s == 3.0 && *r == 0),
        "{first:?}"
    );
    let concept = first[0].0.clone();
    let progression = f.get("/v1/me/progression", Some(&cookie)).await;
    assert_eq!(progression["reviewQueue"], json!([]));
    // Exactly 3 days: mastery 0.5 and not due yet.
    f.clock.advance(3 * DAY);
    f.touch().await;
    let progression = f.get("/v1/me/progression", Some(&cookie)).await;
    let entry = progression["concepts"]
        .as_array()
        .unwrap()
        .iter()
        .find(|entry| entry["conceptId"] == concept.as_str())
        .unwrap()
        .clone();
    assert_eq!(entry["mastery"], 0.5);
    assert_eq!(progression["reviewQueue"], json!([]));
    // A pass before it is due keeps S.
    f.post("/v1/runs", &cookie, &signal_run(), 201).await;
    assert!(stability().await.iter().all(|(_, s, _)| *s == 3.0));
    // Due after more than S: a review pass sets S = 7.5, then 18.75.
    f.clock.advance(3 * DAY + 60);
    f.touch().await;
    let progression = f.get("/v1/me/progression", Some(&cookie)).await;
    assert!(
        progression["reviewQueue"]
            .as_array()
            .unwrap()
            .iter()
            .any(|item| item["conceptId"] == concept.as_str())
    );
    f.post("/v1/runs", &cookie, &signal_run(), 201).await;
    assert!(
        stability()
            .await
            .iter()
            .all(|(_, s, r)| *s == 7.5 && *r == 1)
    );
    f.clock.advance(7 * DAY);
    f.touch().await;
    f.post("/v1/runs", &cookie, &signal_run(), 201).await;
    assert!(
        stability().await.iter().all(|(_, s, _)| *s == 7.5),
        "7 days is not more than 7.5"
    );
    f.clock.advance(8 * DAY);
    f.touch().await;
    f.post("/v1/runs", &cookie, &signal_run(), 201).await;
    assert!(
        stability()
            .await
            .iter()
            .all(|(_, s, r)| *s == 18.75 && *r == 2)
    );
    // A failed review halves S (the rule is in cogore-common; this checks the stored floor).
    sqlx::query("UPDATE concept_memory SET stability_days=2 WHERE user_id=$1")
        .bind(user)
        .execute(&f.pool)
        .await
        .expect_err("S is never under 3 days");
    f.close().await;
}

struct Provider {
    calls: Mutex<Vec<Value>>,
    focus: Mutex<Value>,
}
async fn chat(State(state): State<Arc<Provider>>, Json(body): Json<Value>) -> Json<Value> {
    state.calls.lock().await.push(body.clone());
    let output = json!({"hint":"Watch the busy part during the spike.","focusPartType":*state.focus.lock().await,"concept":null});
    Json(
        json!({"choices":[{"finish_reason":"stop","message":{"content":output.to_string()}}],"usage":{"prompt_tokens":100,"completion_tokens":20,"cost":0.00001}}),
    )
}
async fn jev(State(state): State<Arc<Provider>>, Json(body): Json<Value>) -> Json<Value> {
    state.calls.lock().await.push(body.clone());
    if let Some(missing) = body["questions"].get("missing") {
        // Pick the last level concept, so the answer differs from the offline default.
        let labels: Vec<String> = missing["criteria"]
            .as_object()
            .unwrap()
            .keys()
            .filter(|key| *key != "other")
            .cloned()
            .collect();
        let selected = labels.last().unwrap().clone();
        let probabilities: serde_json::Map<String, Value> = missing["criteria"]
            .as_object()
            .unwrap()
            .keys()
            .map(|key| (key.clone(), json!(if *key == selected { 1.0 } else { 0.0 })))
            .collect();
        return Json(
            json!({"answers":{"missing":{"type":"choice","choice":selected,"probabilities":probabilities,"confidence":0.9}},"usage":{"input_tokens":100,"output_tokens":10,"cost":0.000001}}),
        );
    }
    Json(
        json!({"answers":{"leak":{"type":"noul","noul":0.1},"relevant":{"type":"noul","noul":1.0},"actionable":{"type":"noul","noul":1.0},"tone":{"type":"noul","noul":1.0}},"usage":{"input_tokens":100,"output_tokens":10,"cost":0.000001}}),
    )
}

#[tokio::test]
async fn coach_hint_names_a_level_concept_and_a_part_type_on_the_board() {
    let provider = Arc::new(Provider {
        calls: Mutex::new(vec![]),
        focus: Mutex::new(json!("svc.api.node")),
    });
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let url = format!("http://{}", listener.local_addr().unwrap());
    let app = Router::new()
        .route("/v1/chat/completions", post(chat))
        .route("/v1/systemone", post(jev))
        .with_state(provider.clone());
    let server = tokio::spawn(async move { axum::serve(listener, app).await.unwrap() });
    let mut f = Fixture::new(vec![
        ("OPENROUTER_API_KEY".into(), "fixture-only-key".into()),
        ("OPENROUTER_BASE_URL".into(), format!("{url}/v1")),
        ("JEV_BASE_URL".into(), format!("{url}/v1/systemone")),
        ("LLM_MODEL_HINT".into(), "fixture/coach".into()),
    ])
    .await;
    f.tasks.push(server);
    let (_, cookie) = f.player("coach-player").await;
    let concepts = f.state.content.as_ref().unwrap().levels["signal-01"]
        .spec
        .concepts
        .clone();
    let request = json!({"levelRef":"signal-01","parts":[{"partType":"svc.api.node","count":1},{"partType":"client.web","count":1}],"postmortem":[{"metric":"p99","partType":"svc.api.node","value":300,"threshold":200}],"tiersSeen":[1]});
    let hint = f.post("/v1/hints", &cookie, &request, 200).await;
    assert_eq!(hint["source"], "coach");
    assert_eq!(hint["focusPartType"], "svc.api.node");
    assert!(hint["focusPartId"].is_null());
    // The concept is the one Jev picked from the level's concepts.
    assert_eq!(hint["concept"], json!(concepts.last().unwrap()));
    let calls = provider.calls.lock().await.clone();
    let chosen = calls
        .iter()
        .find(|call| call["questions"].get("missing").is_some())
        .expect("failed_run_concept goes first");
    assert!(chosen["state"]["level_concepts"].is_array());
    let chat = calls
        .iter()
        .find(|call| call.get("messages").is_some() || call.get("input").is_some())
        .expect("one chat request");
    assert!(!chat.to_string().contains("coach-player"));
    // The model names no part: the first failed part on the board stands in.
    *provider.focus.lock().await = Value::Null;
    let hint = f.post("/v1/hints", &cookie, &request, 200).await;
    assert_eq!(hint["source"], "coach");
    assert_eq!(hint["focusPartType"], "svc.api.node");
    // A part type that is not on the board fails the output schema: offline hint.
    *provider.focus.lock().await = json!("db.postgres");
    let hint = f.post("/v1/hints", &cookie, &request, 200).await;
    assert_eq!(hint["source"], "offline");
    assert!(hint["focusPartType"].is_null());
    f.close().await;
}

#[tokio::test]
async fn a_duel_carries_its_practice_seed() {
    let f = Fixture::new(vec![]).await;
    let (user, cookie) = f.player("duel-seed").await;
    let duel = Uuid::now_v7();
    sqlx::query("INSERT INTO duels(id,level_ref,seed,status,is_ghost,mode,practice_seed,started_at,ends_at) VALUES($1,'signal-01','987654321','building',false,'live','4242',$2,$3)")
        .bind(duel).bind(f.clock.now()).bind(f.clock.now() + time::Duration::minutes(4))
        .execute(&f.pool).await.unwrap();
    sqlx::query("INSERT INTO duel_players(duel_id,user_id,rating_before) VALUES($1,$2,1500)")
        .bind(duel)
        .bind(user)
        .execute(&f.pool)
        .await
        .unwrap();
    let body = f.get(&format!("/v1/duels/{duel}"), Some(&cookie)).await;
    assert_eq!(body["practiceSeed"], "4242");
    assert!(
        !body.to_string().contains("987654321"),
        "the burn-in seed stays hidden"
    );
    f.close().await;
}

async fn befriend(f: &Fixture, from: &str, to_handle: &str, to: &str) {
    sqlx::query("UPDATE users SET public_profile=true WHERE handle=$1")
        .bind(to_handle)
        .execute(&f.pool)
        .await
        .unwrap();
    let request = f
        .post(
            "/v1/me/friend-requests",
            from,
            &json!({"handle":to_handle}),
            201,
        )
        .await;
    let id = request["id"].as_str().unwrap();
    f.post(
        &format!("/v1/me/friend-requests/{id}/accept"),
        to,
        &json!({}),
        200,
    )
    .await;
}

async fn put(f: &Fixture, path: &str, cookie: &str, body: &Value, expected: u16) -> Value {
    status(
        f.request("PUT", path, Some(cookie))
            .json(body)
            .send()
            .await
            .unwrap(),
        expected,
    )
    .await
}

#[tokio::test]
async fn weekly_goal_is_off_3_or_5_and_counts_active_days_this_week() {
    let f = Fixture::new(vec![]).await;
    let (_, cookie) = f.player("goal-player").await;
    let goal = f.get("/v1/me/weekly-goal", Some(&cookie)).await;
    assert!(goal["days"].is_null());
    assert_eq!(goal["activeDays"], 0);
    assert_eq!(goal["met"], false);
    let monday = goal["weekStart"].as_str().unwrap().to_owned();
    for bad in [json!({"days":4}), json!({"days":0}), json!({"days":7})] {
        put(&f, "/v1/me/weekly-goal", &cookie, &bad, 400).await;
    }
    assert_status_401(&f, "/v1/me/weekly-goal").await;
    let goal = put(&f, "/v1/me/weekly-goal", &cookie, &json!({"days":3}), 200).await;
    assert_eq!(goal["days"], 3);
    // Two passes on one day make one active day.
    f.post("/v1/runs", &cookie, &signal_run(), 201).await;
    f.post("/v1/runs", &cookie, &signal_run(), 201).await;
    let goal = f.get("/v1/me/weekly-goal", Some(&cookie)).await;
    assert_eq!(goal["activeDays"], 1);
    assert_eq!(goal["active"].as_array().unwrap().len(), 1);
    // Move to the next Monday: the week resets with no penalty.
    let next = time::Date::parse(
        &monday,
        &time::format_description::parse_borrowed::<2>("[year]-[month]-[day]").unwrap(),
    )
    .unwrap()
        + time::Duration::days(7);
    f.clock
        .advance(next.midnight().assume_utc().unix_timestamp() - f.clock.unix_seconds() + 3600);
    f.touch().await;
    let goal = f.get("/v1/me/weekly-goal", Some(&cookie)).await;
    assert_eq!(goal["weekStart"], next.to_string());
    assert_eq!(goal["activeDays"], 0);
    assert_eq!(goal["days"], 3);
    for day in 0..3 {
        if day > 0 {
            f.clock.advance(DAY);
            f.touch().await;
        }
        f.post("/v1/runs", &cookie, &signal_run(), 201).await;
    }
    let goal = f.get("/v1/me/weekly-goal", Some(&cookie)).await;
    assert_eq!(goal["activeDays"], 3);
    assert_eq!(goal["met"], true);
    let goal = put(&f, "/v1/me/weekly-goal", &cookie, &json!({"days":5}), 200).await;
    assert_eq!(goal["met"], false);
    let goal = put(
        &f,
        "/v1/me/weekly-goal",
        &cookie,
        &json!({"days":null}),
        200,
    )
    .await;
    assert!(goal["days"].is_null());
    f.close().await;
}

async fn assert_status_401(f: &Fixture, path: &str) {
    status(f.request("GET", path, None).send().await.unwrap(), 401).await;
}

#[tokio::test]
async fn rivals_are_up_to_3_friends_and_show_only_on_shared_levels() {
    let f = Fixture::new(vec![]).await;
    let (_, me) = f.player("rival-me").await;
    let mut friends = Vec::new();
    for name in ["rival-ana", "rival-bo", "rival-cy", "rival-di"] {
        let (user, cookie) = f.player(name).await;
        befriend(&f, &me, name, &cookie).await;
        friends.push((user, cookie, name));
    }
    let (stranger, _) = f.player("rival-stranger").await;
    let ids: Vec<String> = friends
        .iter()
        .map(|(user, _, _)| user.to_string())
        .collect();
    put(&f, "/v1/me/rivals", &me, &json!({"userIds":ids}), 400).await;
    put(
        &f,
        "/v1/me/rivals",
        &me,
        &json!({"userIds":[ids[0], stranger.to_string()]}),
        400,
    )
    .await;
    put(
        &f,
        "/v1/me/rivals",
        &me,
        &json!({"userIds":[ids[0], ids[0]]}),
        400,
    )
    .await;
    let set = put(
        &f,
        "/v1/me/rivals",
        &me,
        &json!({"userIds":[ids[0], ids[1], ids[2]]}),
        200,
    )
    .await;
    assert_eq!(set["items"].as_array().unwrap().len(), 3);
    assert_eq!(set["items"][0]["handle"], "rival-ana");
    // Shared levels only: no rows before the caller passes the level.
    f.post("/v1/runs", &friends[0].1, &signal_run(), 201).await;
    let before = f.get("/v1/levels/signal-01/rivals", Some(&me)).await;
    assert!(before["me"].is_null());
    assert_eq!(before["items"], json!([]));
    f.post("/v1/runs", &me, &signal_run(), 201).await;
    let shared = f.get("/v1/levels/signal-01/rivals", Some(&me)).await;
    assert_eq!(shared["me"]["handle"], "rival-me");
    let items = shared["items"].as_array().unwrap();
    assert_eq!(items.len(), 1, "rivals who did not pass are absent");
    assert_eq!(items[0]["handle"], "rival-ana");
    assert!(items[0]["costUsdMonth"].is_number());
    assert!(items[0]["runId"].is_string());
    // A friend who is not a rival never shows.
    f.post("/v1/runs", &friends[3].1, &signal_run(), 201).await;
    let shared = f.get("/v1/levels/signal-01/rivals", Some(&me)).await;
    assert_eq!(shared["items"].as_array().unwrap().len(), 1);
    // An ended friendship hides the rival at once.
    status(
        f.request("DELETE", &format!("/v1/me/friends/{}", ids[0]), Some(&me))
            .send()
            .await
            .unwrap(),
        204,
    )
    .await;
    let after = f.get("/v1/levels/signal-01/rivals", Some(&me)).await;
    assert_eq!(after["items"], json!([]));
    let list = f.get("/v1/me/rivals", Some(&me)).await;
    assert_eq!(list["items"].as_array().unwrap().len(), 2);
    let cleared = put(&f, "/v1/me/rivals", &me, &json!({"userIds":[]}), 200).await;
    assert_eq!(cleared["items"], json!([]));
    f.close().await;
}

#[tokio::test]
async fn the_profile_shows_one_final_season_line() {
    let dist = std::env::temp_dir().join(format!("api-gaps-dist-{}", Uuid::now_v7().simple()));
    std::fs::create_dir_all(&dist).unwrap();
    std::fs::write(
        dist.join("u.html"),
        "<html><head><title>COGORE_PROFILE_TITLE</title><meta name=\"description\" content=\"COGORE_PROFILE_DESCRIPTION\"></head><body><!--COGORE_PROFILE_BODY--><script>COGORE_PROFILE_DATA</script></body></html>",
    )
    .unwrap();
    let f = Fixture::new(vec![("WEB_DIST_PATH".into(), dist.display().to_string())]).await;
    let (user, cookie) = f.player("season-face").await;
    sqlx::query("UPDATE users SET public_profile=true WHERE id=$1")
        .bind(user)
        .execute(&f.pool)
        .await
        .unwrap();
    let progression = f.get("/v1/me/progression", Some(&cookie)).await;
    assert!(progression["season"].is_null());
    let insert = |season: i32, rank: i32, last: bool| {
        sqlx::query("INSERT INTO season_standings(season,user_id,score,days,rank,players,final,updated_at) VALUES($1,$2,12.5,20,$3,400,$4,$5)")
            .bind(season).bind(user).bind(rank).bind(last).bind(f.clock.now())
            .execute(&f.pool)
    };
    insert(1, 3, true).await.unwrap();
    insert(2, 40, false).await.unwrap();
    // The owner sees the open season; a public profile shows the final standing only.
    let own = f.get("/v1/me/progression", Some(&cookie)).await;
    assert_eq!(own["season"]["season"], 2);
    assert_eq!(own["season"]["topPercent"], 10);
    assert_eq!(own["season"]["finalStanding"], false);
    let public = f.get("/v1/profiles/season-face", None).await;
    assert_eq!(public["progression"]["season"]["season"], 1);
    assert_eq!(public["progression"]["season"]["topPercent"], 1);
    assert_eq!(public["progression"]["season"]["startsOn"], "2026-10-05");
    let html = f
        .request("GET", "/u/season-face", None)
        .send()
        .await
        .unwrap();
    assert_eq!(html.status(), 200);
    let html = html.text().await.unwrap();
    assert_eq!(
        html.matches("class=\"profile-season\"").count(),
        1,
        "one season line"
    );
    assert!(html.contains("Season 1 · top 1%"), "{html}");
    f.close().await;
    std::fs::remove_dir_all(dist).unwrap();
}
