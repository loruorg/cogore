//! Local V2 HTTP fixtures. Each test owns its database and Redis namespace.

use cogore_api::{
    AppState,
    models::{RunMode, RunRequest},
};
use cogore_auth::{RequestMeta, SignIn};
use cogore_common::{
    clock::{Clock, ManualClock},
    config::Config,
};
use cogore_content::{BoardSnapshot, CorePack};
use cogore_sim::{SimInput, SimOptions, Simulator};
use reqwest::{Client, Response};
use serde_json::Value;
use sqlx::Row;
use std::{net::SocketAddr, sync::Arc};
use uuid::Uuid;

pub struct Actor {
    pub user: Uuid,
    pub cookie: String,
}
pub struct Fixture {
    pub state: AppState,
    pub pool: sqlx::PgPool,
    admin: sqlx::PgPool,
    database: String,
    pub base: String,
    pub client: Client,
    clock: Arc<ManualClock>,
    server: tokio::task::JoinHandle<()>,
}
fn local(value: &str, scheme: &str) {
    let url = reqwest::Url::parse(value).unwrap();
    assert_eq!(url.scheme(), scheme);
    assert!(
        matches!(url.host_str(), Some("127.0.0.1" | "localhost" | "[::1]")),
        "Only local services are allowed"
    );
}
pub async fn serve(state: AppState) -> (String, tokio::task::JoinHandle<()>) {
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let base = format!("http://{}", listener.local_addr().unwrap());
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
    (base, server)
}
impl Fixture {
    pub async fn new() -> Self {
        let database_url = std::env::var("TEST_DATABASE_URL")
            .expect("TEST_DATABASE_URL must name the local test service");
        let redis_url = std::env::var("TEST_REDIS_URL")
            .expect("TEST_REDIS_URL must name the local test service");
        local(&database_url, "postgres");
        local(&redis_url, "redis");
        let manifest = fixture_manifest();
        for name in [
            "ref", "alt", "s1.naive", "s2.naive", "s3.naive", "s4.naive", "s5.naive", "s6.naive",
        ] {
            let _ = board(name);
        }
        let admin = cogore_db::connect(&database_url)
            .await
            .expect("Local Postgres is required");
        let database = format!("cogore_queue_v2_{}", Uuid::now_v7().simple());
        eprintln!("Isolated V2 API database: {database}");
        sqlx::query(sqlx::AssertSqlSafe(format!("CREATE DATABASE {database}")))
            .execute(&admin)
            .await
            .unwrap();
        let prefix = database_url.rsplit_once('/').unwrap().0;
        let config = Config::from_values([
            ("APP_ENV".into(), "dev".into()),
            ("DATABASE_URL".into(), format!("{prefix}/{database}")),
            ("REDIS_URL".into(), redis_url),
            ("REDIS_NAMESPACE".into(), database.clone()),
            ("PUBLIC_API_URL".into(), "http://localhost:8081".into()),
            ("PUBLIC_SITE_URL".into(), "http://localhost:4321".into()),
            ("CONTENT_PACK_PATH".into(), manifest),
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
        ])
        .unwrap();
        let clock = Arc::new(ManualClock::new(1_791_000_000));
        let state = AppState::connect(config, clock.clone()).await.unwrap();
        for stage in state.content.as_ref().unwrap().challenges["work-queue"]
            .stages
            .values()
        {
            assert!(matches!(
                stage.spec.lab,
                Some(cogore_content::LabSpec::WorkQueueV2 { .. })
            ));
        }
        assert_eq!(
            state.content.as_ref().unwrap().sim_version,
            cogore_sim::SIM_VERSION
        );
        assert_eq!(
            state.content.as_ref().unwrap().challenges["work-queue"]
                .spec
                .stages
                .len(),
            6
        );
        let pool = state.pool.clone().unwrap();
        cogore_worker::Worker::new(pool.clone(), clock.clone(), &state.config)
            .unwrap()
            .set_leaderboard_source_version()
            .await
            .unwrap();
        let (base, server) = serve(state.clone()).await;
        Self {
            state,
            pool,
            admin,
            database,
            base,
            client: Client::new(),
            clock,
            server,
        }
    }
    pub fn pack(&self) -> &CorePack {
        self.state.content.as_ref().unwrap()
    }
    pub async fn actor(&self) -> Actor {
        let user = Uuid::now_v7();
        let handle = format!("q{}", &user.simple().to_string()[12..]);
        sqlx::query("INSERT INTO users(id,handle,created_at) VALUES($1,$2,$3)")
            .bind(user)
            .bind(handle)
            .bind(self.clock.now())
            .execute(&self.pool)
            .await
            .unwrap();
        let signin = self
            .state
            .auth
            .as_ref()
            .unwrap()
            .create_session(
                user,
                true,
                &RequestMeta {
                    ip: "127.0.0.1".into(),
                    device_label: "Challenge test".into(),
                    country: None,
                },
            )
            .await
            .unwrap();
        let SignIn::Session { token, .. } = signin else {
            panic!("Full session required")
        };
        Actor {
            user,
            cookie: format!("cg_session={token}"),
        }
    }
    pub fn request(
        &self,
        method: &str,
        path: &str,
        actor: Option<&Actor>,
    ) -> reqwest::RequestBuilder {
        let mut request = self
            .client
            .request(method.parse().unwrap(), format!("{}{path}", self.base))
            .header("Origin", "http://localhost:4321")
            .header("X-Cogore-CSRF", "1");
        if let Some(actor) = actor {
            request = request.header("Cookie", &actor.cookie);
        }
        request
    }
    pub fn submit(
        &self,
        actor: &Actor,
        attempt: Uuid,
        key: &str,
        body: &RunRequest,
    ) -> reqwest::RequestBuilder {
        self.request("POST", "/v1/runs", Some(actor))
            .header("Challenge-Attempt", attempt.to_string())
            .header("Content-Version", &self.pack().content_version)
            .header("Idempotency-Key", key)
            .json(body)
    }
    pub async fn progress(&self, actor: &Actor, attempt: Uuid) -> Value {
        status(
            self.request(
                "GET",
                &format!("/v1/me/challenges/work-queue?attemptId={attempt}"),
                Some(actor),
            )
            .send()
            .await
            .unwrap(),
            200,
        )
        .await
    }
    pub fn input(&self, stage: &str, board: BoardSnapshot, hint: u8) -> RunRequest {
        input(self.pack(), stage, board, hint)
    }
    pub async fn stages(&self, actor: &Actor, attempt: Uuid, board: &BoardSnapshot) -> Vec<Value> {
        let mut results = vec![];
        for stage in &self.pack().challenges["work-queue"].spec.stages {
            let body = self.input(&stage.id, board.clone(), 0);
            assert!(
                body.client_report.pass,
                "The checked reference must pass {}",
                stage.id
            );
            results.push(
                status(
                    self.submit(actor, attempt, &format!("stage-{}", stage.id), &body)
                        .send()
                        .await
                        .unwrap(),
                    201,
                )
                .await,
            );
        }
        results
    }
    pub async fn no_campaign_effects(&self, user: Uuid) {
        let row=sqlx::query("SELECT u.xp,u.rev,(SELECT count(*) FROM progress WHERE user_id=u.id) AS progress,(SELECT count(*) FROM verified_level_bests WHERE user_id=u.id) AS bests,(SELECT count(*) FROM daily_streaks WHERE user_id=u.id) AS streaks,(SELECT count(*) FROM notice_record_sources WHERE user_id=u.id) AS notices,(SELECT count(*) FROM user_marks WHERE user_id=u.id) AS marks FROM users u WHERE id=$1")
            .bind(user).fetch_one(&self.pool).await.unwrap();
        for field in ["xp", "progress", "bests", "streaks", "notices", "marks"] {
            assert_eq!(row.get::<i64, _>(field), 0, "Challenge cannot earn {field}");
        }
        assert_eq!(row.get::<String, _>("rev"), "A");
        let played:i64=sqlx::query_scalar("SELECT count(*) FROM notice_run_history WHERE user_id=$1 AND (projection).played_at IS NOT NULL")
            .bind(user).fetch_one(&self.pool).await.unwrap();
        assert_eq!(played, 0);
    }
    pub async fn assert_saved(
        &self,
        actor: &Actor,
        attempt: Uuid,
        body: &RunRequest,
        response: &Value,
    ) {
        assert_eq!(response["verified"], true);
        assert_eq!(
            response["report"],
            serde_json::to_value(&body.client_report).unwrap()
        );
        let canonical = cogore_content::board::canonical_json(
            &body.board,
            &cogore_sim::resources::Resources::for_pack(
                self.pack(),
                &self.pack().challenges["work-queue"].stages["s1"].spec,
            )
            .unwrap()
            .catalog,
        )
        .unwrap();
        assert_eq!(
            response["boardHash"],
            blake3::hash(canonical.as_bytes()).to_hex().to_string()
        );
        let reply = self
            .request(
                "GET",
                &format!("/v1/runs/{}/ghost", response["id"].as_str().unwrap()),
                Some(actor),
            )
            .send()
            .await
            .unwrap();
        assert_eq!(reply.headers()["cache-control"], "private, no-store");
        let replay: cogore_api::models::ChallengeReplay =
            serde_json::from_value(status(reply, 200).await).unwrap();
        assert_eq!(replay.attempt_id, attempt.to_string());
        assert_eq!(replay.level_ref, body.level_ref);
        assert_eq!(replay.content_version, self.pack().content_version);
        assert_eq!(replay.sim_version, self.pack().sim_version);
        assert_eq!(replay.seed, body.seed.to_string());
        assert!(replay.current && replay.verified);
        assert_eq!(replay.report, body.client_report);
        let stage = body.level_ref.rsplit(':').next().unwrap();
        let (simulator, input) = native_input(self.pack(), stage, replay.board, replay.hint_tier);
        let mut queue = simulator.checked_work_queue(&input).unwrap();
        queue.finish().unwrap();
        assert_eq!(replay.input_hash, queue.input_hash());
        let view = serde_json::to_value(queue.view().unwrap()).unwrap();
        assert_eq!(view["result"]["modelVersion"], "work-queue/2");
        assert_eq!(replay.report, simulator.run(&input).unwrap().report);
        let stored =
            sqlx::query("SELECT challenge_input_hash,report,client_report FROM runs WHERE id=$1")
                .bind(Uuid::parse_str(response["id"].as_str().unwrap()).unwrap())
                .fetch_one(&self.pool)
                .await
                .unwrap();
        assert_eq!(
            stored.get::<Vec<u8>, _>("challenge_input_hash"),
            blake3::Hash::from_hex(&replay.input_hash)
                .unwrap()
                .as_bytes()
        );
        assert_eq!(stored.get::<Value, _>("report"), response["report"]);
        assert_eq!(stored.get::<Value, _>("client_report"), response["report"]);
    }
    pub async fn count(&self, table: &str) -> i64 {
        assert!(matches!(
            table,
            "runs" | "challenge_attempts" | "challenge_stage_results" | "challenge_final_results"
        ));
        sqlx::query_scalar(sqlx::AssertSqlSafe(format!("SELECT count(*) FROM {table}")))
            .fetch_one(&self.pool)
            .await
            .unwrap()
    }
    pub async fn close(self) {
        self.server.abort();
        let _ = self.server.await;
        if let Some(sync) = &self.state.sync {
            sync.crash_for_test().await;
        }
        let mut redis = self.state.redis.clone().unwrap();
        let mut cursor = 0u64;
        loop {
            let (next, keys): (u64, Vec<String>) = redis::cmd("SCAN")
                .arg(cursor)
                .arg("MATCH")
                .arg(format!("{}:*", self.database))
                .arg("COUNT")
                .arg(1000)
                .query_async(&mut redis)
                .await
                .unwrap();
            if !keys.is_empty() {
                let _: u64 = redis::cmd("DEL")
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
        let remains: bool =
            sqlx::query_scalar("SELECT EXISTS(SELECT 1 FROM pg_database WHERE datname=$1)")
                .bind(&self.database)
                .fetch_one(&self.admin)
                .await
                .unwrap();
        assert!(!remains, "Owned database cleanup must finish");
        self.admin.close().await;
    }
}
fn fixture_manifest() -> String {
    let path = std::env::var("TEST_QUEUE_V2_MANIFEST")
        .expect("TEST_QUEUE_V2_MANIFEST must name the checked local V2 pack");
    let expected = std::env::var("TEST_QUEUE_V2_MANIFEST_SHA256")
        .expect("TEST_QUEUE_V2_MANIFEST_SHA256 must pin the selected manifest");
    assert_eq!(
        cogore_content::pack::sha256(&std::fs::read(&path).unwrap()),
        expected
    );
    path
}
pub fn board(name: &str) -> BoardSnapshot {
    assert!(matches!(
        name,
        "ref" | "alt" | "s1.naive" | "s2.naive" | "s3.naive" | "s4.naive" | "s5.naive" | "s6.naive"
    ));
    let manifest = std::path::PathBuf::from(fixture_manifest());
    let root = std::env::var_os("TEST_QUEUE_V2_CONTENT_DIRECTORY")
        .map(std::path::PathBuf::from)
        .unwrap_or_else(|| {
            manifest
                .parent()
                .unwrap()
                .parent()
                .unwrap()
                .join("packages/content")
        });
    let root = root.canonicalize().unwrap();
    assert!(root.is_dir());
    let path = root
        .join(format!("challenges/work-queue.{name}.json"))
        .canonicalize()
        .unwrap();
    assert!(path.starts_with(&root));
    serde_json::from_slice(&std::fs::read(path).unwrap()).unwrap()
}
pub fn native_input(
    pack: &CorePack,
    stage: &str,
    board: BoardSnapshot,
    hint: u8,
) -> (Simulator, SimInput) {
    let challenge = &pack.challenges["work-queue"];
    let key = if stage == "burn-in" {
        &challenge.spec.stages.last().unwrap().id
    } else {
        stage
    };
    let mut built = challenge.stages[key].clone();
    if stage == "burn-in" {
        built.spec.seed = challenge.spec.burn_in.seed;
        built
            .spec
            .events
            .extend(challenge.spec.burn_in.events.clone());
    }
    let resources = cogore_sim::resources::Resources::for_pack(pack, &built.spec).unwrap();
    let simulator = Simulator::new(
        resources.catalog.clone(),
        resources.protocols.clone(),
        resources.network.clone(),
        resources.prices.clone(),
    );
    let input = SimInput {
        level: built.spec.clone(),
        board,
        seed: built.spec.seed,
        options: SimOptions {
            hint_tier: hint,
            timeline: false,
            visual: false,
            ..Default::default()
        },
        answer: None,
        checkpoints: vec![],
        lab: None,
        par: Some(built.par),
    };
    (simulator, input)
}
pub fn input(pack: &CorePack, stage: &str, board: BoardSnapshot, hint: u8) -> RunRequest {
    let (simulator, input) = native_input(pack, stage, board, hint);
    let report = simulator.run(&input).unwrap().report;
    RunRequest {
        path_selection: None,
        level_ref: format!("challenge:work-queue:{stage}"),
        board: input.board,
        seed: input.seed,
        mode: RunMode::Challenge,
        client_report: report,
        duration_ms: 1000,
        edit_log: None,
        hint_tier: hint,
        answer: None,
        edits: None,
        checkpoints: vec![],
        lab: None,
    }
}
pub async fn status(response: Response, expected: u16) -> Value {
    let actual = response.status().as_u16();
    let text = response.text().await.unwrap();
    assert_eq!(actual, expected, "HTTP response: {text}");
    serde_json::from_str(&text).unwrap()
}
