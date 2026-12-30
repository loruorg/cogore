//! Real local HTTP, native simulation, Postgres and Redis challenge tests.
//! Guest browser play is a separate suite. No provider or object-store call is used.
#![cfg(feature = "integration-tests")]

use cogore_api::{
    AppState,
    models::{RunMode, RunRequest},
};
use cogore_auth::{AuthSession, RequestMeta, SignIn};
use cogore_common::{
    clock::{Clock, ManualClock},
    config::Config,
};
use cogore_content::{BoardSnapshot, CorePack};
use cogore_sim::{SimInput, SimOptions, Simulator};
use futures_util::FutureExt;
use reqwest::{Client, Response};
use serde_json::{Value, json};
use sqlx::Row;
use std::{net::SocketAddr, panic::AssertUnwindSafe, sync::Arc};
use uuid::Uuid;

struct Actor {
    user: Uuid,
    cookie: String,
    session: AuthSession,
}
struct Fixture {
    state: AppState,
    pool: sqlx::PgPool,
    admin: sqlx::PgPool,
    database: String,
    base: String,
    client: Client,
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
async fn serve(state: AppState) -> (String, tokio::task::JoinHandle<()>) {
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
    async fn new() -> Self {
        Self::with_pack(|_| {}).await
    }
    async fn with_pack(change: fn(&mut CorePack)) -> Self {
        let manifest = std::env::var("TEST_CHALLENGE_MANIFEST")
            .expect("TEST_CHALLENGE_MANIFEST must name the checked local work-queue pack");
        Self::with_manifest(change, manifest).await
    }
    async fn with_manifest(change: fn(&mut CorePack), manifest: String) -> Self {
        let database_url = std::env::var("TEST_DATABASE_URL").unwrap_or_else(|_| {
            "postgres://cogore:local-development-only@127.0.0.1:55432/cogore".into()
        });
        let redis_url =
            std::env::var("TEST_REDIS_URL").unwrap_or_else(|_| "redis://127.0.0.1:56379".into());
        local(&database_url, "postgres");
        local(&redis_url, "redis");
        let admin = cogore_db::connect(&database_url)
            .await
            .expect("Local Postgres is required");
        let database = format!("cogore_challenge_{}", Uuid::now_v7().simple());
        sqlx::query(sqlx::AssertSqlSafe(format!("CREATE DATABASE {database}")))
            .execute(&admin)
            .await
            .unwrap();
        eprintln!("Isolated challenge API database: {database}");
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
        let mut state = AppState::connect(config, clock.clone()).await.unwrap();
        let mut pack = (**state.content.as_ref().unwrap()).clone();
        change(&mut pack);
        state.content = Some(Arc::new(pack));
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
    fn pack(&self) -> &CorePack {
        self.state.content.as_ref().unwrap()
    }
    async fn actor(&self) -> Actor {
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
        let SignIn::Session { token, session, .. } = signin else {
            panic!("Full session required")
        };
        Actor {
            user,
            cookie: format!("cg_session={token}"),
            session,
        }
    }
    fn request(&self, method: &str, path: &str, actor: Option<&Actor>) -> reqwest::RequestBuilder {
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
    fn submit(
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
    async fn progress(&self, actor: &Actor, attempt: Uuid) -> Value {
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
    fn input(&self, stage: &str, board: BoardSnapshot, hint: u8) -> RunRequest {
        input(self.pack(), stage, board, hint)
    }
    async fn stages(&self, actor: &Actor, attempt: Uuid, board: &BoardSnapshot) -> Vec<Value> {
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
    async fn no_campaign_effects(&self, user: Uuid) {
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
    async fn close(self) {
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
fn reference() -> BoardSnapshot {
    serde_json::from_str(include_str!(
        "../../cli/tests/fixtures/work-queue-v1/challenges/work-queue.ref.json"
    ))
    .unwrap()
}
fn native_input(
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
    let simulator = Simulator::new(
        pack.catalog.clone(),
        pack.protocols.clone(),
        pack.network.clone(),
        pack.prices[&built.spec.price_table].clone(),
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
fn input(pack: &CorePack, stage: &str, board: BoardSnapshot, hint: u8) -> RunRequest {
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
async fn status(response: Response, expected: u16) -> Value {
    let actual = response.status().as_u16();
    let text = response.text().await.unwrap();
    assert_eq!(actual, expected, "HTTP response: {text}");
    serde_json::from_str(&text).unwrap()
}
macro_rules! scenario {
    ($name:ident,$f:ident,$body:block)=>{
        #[tokio::test]
        async fn $name(){
            let fixture=Fixture::new().await;
            let $f=&fixture;
            let result=AssertUnwindSafe(async $body).catch_unwind().await;
            fixture.close().await;
            if let Err(error)=result{std::panic::resume_unwind(error);}
        }
    };
}

scenario!(all_stages_final_replay_and_campaign_exclusion, f, {
    let owner = f.actor().await;
    let other = f.actor().await;
    let attempt = Uuid::now_v7();
    assert!(
        status(
            f.request("GET", "/v1/me/challenges/work-queue", Some(&owner))
                .send()
                .await
                .unwrap(),
            200
        )
        .await
        .is_null()
    );
    let stages = f.stages(&owner, attempt, &reference()).await;
    let progress = f.progress(&owner, attempt).await;
    assert_eq!(progress["nextStage"], 6);
    assert_eq!(progress["current"], true);
    assert_eq!(progress["stages"].as_array().unwrap().len(), 6);
    assert!(progress["finalResult"].is_null());
    let final_body = f.input("burn-in", reference(), 0);
    assert!(final_body.client_report.pass);
    let result = status(
        f.submit(&owner, attempt, "final", &final_body)
            .send()
            .await
            .unwrap(),
        201,
    )
    .await;
    assert!(result["rank"].is_null());
    assert_eq!(result["percentiles"]["estimated"], false);
    assert_eq!(
        f.progress(&owner, attempt).await["finalResult"]["runId"],
        result["id"]
    );
    assert_eq!(
        status(
            f.submit(&owner, attempt, "final", &final_body)
                .send()
                .await
                .unwrap(),
            201
        )
        .await,
        result
    );
    assert_eq!(
        status(
            f.submit(&owner, attempt, "another-final-key", &final_body)
                .send()
                .await
                .unwrap(),
            201
        )
        .await,
        result
    );
    let first = f.input("s1", reference(), 0);
    assert_eq!(
        status(
            f.submit(&owner, attempt, "stage-again", &first)
                .send()
                .await
                .unwrap(),
            201
        )
        .await,
        stages[0]
    );
    let run = result["id"].as_str().unwrap();
    let replay_response = f
        .request("GET", &format!("/v1/runs/{run}/ghost"), Some(&owner))
        .send()
        .await
        .unwrap();
    assert_eq!(
        replay_response.headers()["cache-control"],
        "private, no-store"
    );
    let replay = status(replay_response, 200).await;
    assert_eq!(replay["attemptId"], attempt.to_string());
    assert_eq!(replay["current"], true);
    assert_eq!(replay["boardHash"], result["boardHash"]);
    assert_eq!(replay["report"], result["report"]);
    assert_eq!(replay["seed"], final_body.seed.to_string());
    let typed: cogore_api::models::ChallengeReplay = serde_json::from_value(replay).unwrap();
    let (simulator, input) = native_input(f.pack(), "burn-in", typed.board, typed.hint_tier);
    let mut session = simulator.work_queue(&input).unwrap();
    session.finish().unwrap();
    assert_eq!(typed.input_hash, session.view().input_hash);
    assert_eq!(typed.report, simulator.run(&input).unwrap().report);
    assert_ne!(
        typed.input_hash,
        blake3::Hash::from(simulator.run(&input).unwrap().hash)
            .to_hex()
            .to_string()
    );
    assert_eq!(
        status(
            f.request("GET", &format!("/v1/runs/{run}"), Some(&owner))
                .send()
                .await
                .unwrap(),
            200
        )
        .await,
        result
    );
    for path in [
        format!("/v1/runs/{run}"),
        format!("/v1/runs/{run}/ghost"),
        format!("/v1/me/challenges/work-queue?attemptId={attempt}"),
    ] {
        status(
            f.request("GET", &path, Some(&other)).send().await.unwrap(),
            404,
        )
        .await;
        status(f.request("GET", &path, None).send().await.unwrap(), 401).await;
    }
    f.no_campaign_effects(owner.user).await;
    let claim = json!({"guestId":Uuid::now_v7(),"entries":[{"levelRef":"challenge:work-queue:burn-in","bestReport":final_body.client_report,"stars":final_body.client_report.stars,"bestCost":0,"bestP99":0,"bestParts":1,"attempts":1,"firstPassAt":null,"updatedAt":"2026-10-05T00:00:00Z"}]});
    status(
        f.request("POST", "/v1/me/progress/claim", Some(&owner))
            .json(&claim)
            .send()
            .await
            .unwrap(),
        400,
    )
    .await;
    f.no_campaign_effects(owner.user).await;
});

scenario!(stage_order_failures_and_final_mismatch_do_not_advance, f, {
    let owner = f.actor().await;
    let attempt = Uuid::now_v7();
    let second = f.input("s2", reference(), 0);
    status(
        f.submit(&owner, attempt, "skip", &second)
            .send()
            .await
            .unwrap(),
        409,
    )
    .await;
    let mut wrong = f.input("s1", reference(), 0);
    wrong.client_report.stars ^= 1;
    status(
        f.submit(&owner, attempt, "forged", &wrong)
            .send()
            .await
            .unwrap(),
        409,
    )
    .await;
    assert_eq!(f.progress(&owner, attempt).await["nextStage"], 0);
    let naive: BoardSnapshot = serde_json::from_str(include_str!(
        "../../cli/tests/fixtures/work-queue-v1/challenges/work-queue.s1.naive.json"
    ))
    .unwrap();
    let fail = f.input("s1", naive, 0);
    assert!(!fail.client_report.pass);
    let failed = status(
        f.submit(&owner, attempt, "failed", &fail)
            .send()
            .await
            .unwrap(),
        201,
    )
    .await;
    assert_eq!(failed["verified"], true);
    assert_eq!(failed["report"]["pass"], false);
    assert_eq!(f.progress(&owner, attempt).await["nextStage"], 0);
    f.stages(&owner, attempt, &reference()).await;
    let mut altered = serde_json::to_value(reference()).unwrap();
    let queue = altered["parts"]
        .as_array_mut()
        .unwrap()
        .iter_mut()
        .find(|part| part["type"] == "queue.work")
        .unwrap();
    queue["props"]["retryDelayMs"] = json!(20);
    let altered = f.input("burn-in", serde_json::from_value(altered).unwrap(), 0);
    status(
        f.submit(&owner, attempt, "altered-final-board", &altered)
            .send()
            .await
            .unwrap(),
        409,
    )
    .await;
    assert!(f.progress(&owner, attempt).await["finalResult"].is_null());
    let mut final_body = f.input("burn-in", reference(), 0);
    final_body.client_report.stars ^= 1;
    status(
        f.submit(&owner, attempt, "forged-final", &final_body)
            .send()
            .await
            .unwrap(),
        409,
    )
    .await;
    assert!(f.progress(&owner, attempt).await["finalResult"].is_null());
    let final_body = f.input("burn-in", reference(), 0);
    let result = status(
        f.submit(&owner, attempt, "valid-final", &final_body)
            .send()
            .await
            .unwrap(),
        201,
    )
    .await;
    let mut changed = final_body.clone();
    changed.duration_ms += 1;
    status(
        f.submit(&owner, attempt, "valid-final", &changed)
            .send()
            .await
            .unwrap(),
        409,
    )
    .await;
    status(
        f.submit(&owner, attempt, "changed-final", &changed)
            .send()
            .await
            .unwrap(),
        409,
    )
    .await;
    assert_eq!(
        f.progress(&owner, attempt).await["finalResult"]["runId"],
        result["id"]
    );
    let count: i64 = sqlx::query_scalar("SELECT count(*) FROM challenge_final_results")
        .fetch_one(&f.pool)
        .await
        .unwrap();
    assert_eq!(count, 1);
});

scenario!(trusted_source_headers_auth_and_cors_are_enforced, f, {
    let owner = f.actor().await;
    let attempt = Uuid::now_v7();
    let body = f.input("s1", reference(), 0);
    status(
        f.request("POST", "/v1/runs", None)
            .header("Challenge-Attempt", attempt.to_string())
            .header("Content-Version", &f.pack().content_version)
            .header("Idempotency-Key", "guest")
            .json(&body)
            .send()
            .await
            .unwrap(),
        401,
    )
    .await;
    status(
        f.request("POST", "/v1/runs", Some(&owner))
            .json(&body)
            .send()
            .await
            .unwrap(),
        400,
    )
    .await;
    let mut variants = vec![];
    let mut changed = body.clone();
    changed.mode = RunMode::Practice;
    variants.push(changed);
    let mut changed = body.clone();
    changed.level_ref = "work-queue-s1".into();
    variants.push(changed);
    let mut changed = body.clone();
    changed.seed += 1;
    variants.push(changed);
    let mut changed = body.clone();
    changed.lab = f.pack().challenges["work-queue"].stages["s1"]
        .spec
        .lab
        .clone();
    variants.push(changed);
    let mut changed = body.clone();
    changed.edits = Some(0);
    variants.push(changed);
    let mut changed = body.clone();
    changed.edit_log = Some(vec![]);
    variants.push(changed);
    for (n, changed) in variants.iter().enumerate() {
        status(
            f.submit(&owner, attempt, &format!("override-{n}"), changed)
                .send()
                .await
                .unwrap(),
            400,
        )
        .await;
    }
    status(
        f.request("POST", "/v1/runs", Some(&owner))
            .header("Challenge-Attempt", attempt.to_string())
            .header("Idempotency-Key", "version")
            .header("Content-Version", "old-content")
            .json(&body)
            .send()
            .await
            .unwrap(),
        409,
    )
    .await;
    status(
        f.submit(&owner, attempt, "duplicate", &body)
            .header("Challenge-Attempt", Uuid::now_v7().to_string())
            .send()
            .await
            .unwrap(),
        400,
    )
    .await;
    let preflight = f
        .client
        .request(reqwest::Method::OPTIONS, format!("{}/v1/runs", f.base))
        .header("Origin", "http://localhost:4321")
        .header("Access-Control-Request-Method", "POST")
        .header(
            "Access-Control-Request-Headers",
            "content-type,x-cogore-csrf,idempotency-key,challenge-attempt,content-version",
        )
        .send()
        .await
        .unwrap();
    assert!(preflight.status().is_success());
    let allowed = preflight.headers()["access-control-allow-headers"]
        .to_str()
        .unwrap();
    assert!(allowed.contains("challenge-attempt") && allowed.contains("content-version"));
    let response = f
        .client
        .post(format!("{}/v1/runs", f.base))
        .header("Cookie", &owner.cookie)
        .header("Origin", "http://localhost:4321")
        .json(&body)
        .send()
        .await
        .unwrap();
    assert_eq!(response.status().as_u16(), 403);
    let count: i64 = sqlx::query_scalar("SELECT count(*) FROM challenge_attempts")
        .fetch_one(&f.pool)
        .await
        .unwrap();
    assert_eq!(count, 0);
});

scenario!(
    concurrent_duplicate_and_different_stage_requests_are_atomic,
    f,
    {
        let owner = f.actor().await;
        let attempt = Uuid::now_v7();
        let body = f.input("s1", reference(), 0);
        let (one, two) = tokio::join!(
            f.submit(&owner, attempt, "same", &body).send(),
            f.submit(&owner, attempt, "same", &body).send()
        );
        let first = status(one.unwrap(), 201).await;
        assert_eq!(status(two.unwrap(), 201).await, first);
        let count: i64 = sqlx::query_scalar("SELECT count(*) FROM runs WHERE mode='challenge'")
            .fetch_one(&f.pool)
            .await
            .unwrap();
        assert_eq!(count, 1);
        let second = f.input("s2", reference(), 0);
        let mut changed = second.clone();
        changed.duration_ms += 1;
        let (one, two) = tokio::join!(
            f.submit(&owner, attempt, "one", &second).send(),
            f.submit(&owner, attempt, "two", &changed).send()
        );
        let one = one.unwrap();
        let two = two.unwrap();
        let mut codes = [one.status().as_u16(), two.status().as_u16()];
        codes.sort();
        assert_eq!(codes, [201, 409]);
        assert_eq!(f.progress(&owner, attempt).await["nextStage"], 2);
        let count: i64 = sqlx::query_scalar("SELECT count(*) FROM challenge_stage_results")
            .fetch_one(&f.pool)
            .await
            .unwrap();
        assert_eq!(count, 2);
    }
);

scenario!(
    stored_replay_requires_current_full_account_access_and_deletion_is_safe,
    f,
    {
        let owner = f.actor().await;
        let attempt = Uuid::now_v7();
        let body = f.input("s1", reference(), 0);
        let result = status(
            f.submit(&owner, attempt, "saved", &body)
                .send()
                .await
                .unwrap(),
            201,
        )
        .await;
        sqlx::query("UPDATE users SET banned_until=$2 WHERE id=$1")
            .bind(owner.user)
            .bind(f.clock.now() + time::Duration::days(1))
            .execute(&f.pool)
            .await
            .unwrap();
        status(
            f.submit(&owner, attempt, "saved", &body)
                .send()
                .await
                .unwrap(),
            401,
        )
        .await;
        sqlx::query("UPDATE users SET banned_until=NULL WHERE id=$1")
            .bind(owner.user)
            .execute(&f.pool)
            .await
            .unwrap();
        f.state
            .auth
            .as_ref()
            .unwrap()
            .revoke_session(&owner.session, owner.session.id)
            .await
            .unwrap();
        status(
            f.submit(&owner, attempt, "saved", &body)
                .send()
                .await
                .unwrap(),
            401,
        )
        .await;
        let second = f.actor().await;
        let attempt2 = Uuid::now_v7();
        f.stages(&second, attempt2, &reference()).await;
        let final_body = f.input("burn-in", reference(), 0);
        let final_run = status(
            f.submit(&second, attempt2, "final", &final_body)
                .send()
                .await
                .unwrap(),
            201,
        )
        .await;
        let now = f.clock.now();
        sqlx::query("UPDATE users SET deleted_at=$2 WHERE id=$1")
            .bind(second.user)
            .bind(now)
            .execute(&f.pool)
            .await
            .unwrap();
        status(
            f.submit(&second, attempt2, "final", &final_body)
                .send()
                .await
                .unwrap(),
            401,
        )
        .await;
        assert!(
            cogore_db::delete_account_if_due(
                &f.pool,
                second.user,
                now.unix_timestamp(),
                now + time::Duration::days(7)
            )
            .await
            .unwrap()
        );
        let saved=sqlx::query("SELECT user_id,challenge_attempt_id,challenge_input_hash,challenge_source_hash FROM runs WHERE id=$1").bind(Uuid::parse_str(final_run["id"].as_str().unwrap()).unwrap()).fetch_one(&f.pool).await.unwrap();
        assert!(saved.get::<Option<Uuid>, _>("user_id").is_none());
        assert_eq!(saved.get::<Uuid, _>("challenge_attempt_id"), attempt2);
        assert_eq!(saved.get::<Vec<u8>, _>("challenge_input_hash").len(), 32);
        assert_eq!(saved.get::<Vec<u8>, _>("challenge_source_hash").len(), 32);
        let count: i64 =
            sqlx::query_scalar("SELECT count(*) FROM challenge_attempts WHERE user_id=$1")
                .bind(second.user)
                .fetch_one(&f.pool)
                .await
                .unwrap();
        assert_eq!(count, 0);
        status(
            f.request(
                "GET",
                &format!("/v1/runs/{}/ghost", final_run["id"].as_str().unwrap()),
                Some(&second),
            )
            .send()
            .await
            .unwrap(),
            401,
        )
        .await;
        assert!(result["verified"].as_bool().unwrap());
    }
);

scenario!(
    versions_and_exact_source_hash_separate_current_and_history,
    f,
    {
        let owner = f.actor().await;
        let attempt = Uuid::now_v7();
        let body = f.input("s1", reference(), 0);
        let result = status(
            f.submit(&owner, attempt, "saved", &body)
                .send()
                .await
                .unwrap(),
            201,
        )
        .await;
        sqlx::query("UPDATE feature_flags SET value='\"other-version\"'::jsonb WHERE key='leaderboard.source_version'").execute(&f.pool).await.unwrap();
        let second = f.input("s2", reference(), 0);
        status(
            f.submit(&owner, attempt, "stale", &second)
                .send()
                .await
                .unwrap(),
            409,
        )
        .await;
        assert_eq!(
            status(
                f.submit(&owner, attempt, "saved", &body)
                    .send()
                    .await
                    .unwrap(),
                201
            )
            .await,
            result
        );
        let mut changed = f.state.clone();
        let mut pack = (**changed.content.as_ref().unwrap()).clone();
        pack.challenges
            .get_mut("work-queue")
            .unwrap()
            .spec
            .burn_in
            .seed += 1;
        changed.content = Some(Arc::new(pack));
        let (base, server) = serve(changed).await;
        let history = status(
            f.client
                .get(format!(
                    "{base}/v1/me/challenges/work-queue?attemptId={attempt}"
                ))
                .header("Cookie", &owner.cookie)
                .send()
                .await
                .unwrap(),
            200,
        )
        .await;
        assert_eq!(history["current"], false);
        let replay = status(
            f.client
                .get(format!(
                    "{base}/v1/runs/{}/ghost",
                    result["id"].as_str().unwrap()
                ))
                .header("Cookie", &owner.cookie)
                .send()
                .await
                .unwrap(),
            200,
        )
        .await;
        assert_eq!(replay["current"], false);
        assert_eq!(replay["report"], result["report"]);
        sqlx::query("UPDATE feature_flags SET value=$1 WHERE key='leaderboard.source_version'")
            .bind(json!(f.pack().content_version))
            .execute(&f.pool)
            .await
            .unwrap();
        status(
            f.client
                .post(format!("{base}/v1/runs"))
                .header("Origin", "http://localhost:4321")
                .header("X-Cogore-CSRF", "1")
                .header("Cookie", &owner.cookie)
                .header("Challenge-Attempt", attempt.to_string())
                .header("Content-Version", &f.pack().content_version)
                .header("Idempotency-Key", "same-label-new-source")
                .json(&second)
                .send()
                .await
                .unwrap(),
            409,
        )
        .await;
        server.abort();
        let _ = server.await;
        assert_eq!(f.progress(&owner, attempt).await["nextStage"], 1);
    }
);

// This valid trusted test source adds a final fault. It is not the production pack
// and does not claim that the authored production final can fail after S6 passes.
fn trusted_failure_source(pack: &mut CorePack) {
    let challenge = pack.challenges.get_mut("work-queue").unwrap();
    let stage = challenge.spec.stages.last().unwrap();
    let cogore_content::LabSpec::WorkQueue { source } = stage.level.lab.as_ref().unwrap() else {
        panic!("Queue source")
    };
    let workers = source.bindings.worker_ids.clone();
    for worker in workers {
        challenge.spec.burn_in.events.push(
            serde_json::from_value(json!({"kind":"fail","at":0.0,"part":worker,"duration":0.6}))
                .unwrap(),
        );
    }
}
#[tokio::test]
async fn verified_failed_final_from_trusted_fault_is_terminal() {
    let fixture = Fixture::with_pack(trusted_failure_source).await;
    let f = &fixture;
    let result = AssertUnwindSafe(async {
        let owner = f.actor().await;
        let attempt = Uuid::now_v7();
        f.stages(&owner, attempt, &reference()).await;
        let body = f.input("burn-in", reference(), 0);
        assert!(
            !body.client_report.pass,
            "The trusted final fault must fail natively"
        );
        let first = status(
            f.submit(&owner, attempt, "failed-final", &body)
                .send()
                .await
                .unwrap(),
            201,
        )
        .await;
        assert_eq!(first["verified"], true);
        assert_eq!(first["report"]["pass"], false);
        let progress = f.progress(&owner, attempt).await;
        assert_eq!(progress["finalResult"]["passed"], false);
        assert_eq!(progress["finalResult"]["runId"], first["id"]);
        assert_eq!(
            status(
                f.submit(&owner, attempt, "retry-key", &body)
                    .send()
                    .await
                    .unwrap(),
                201
            )
            .await,
            first
        );
        let mut forged = body.clone();
        forged.client_report.pass = true;
        status(
            f.submit(&owner, attempt, "replace-final", &forged)
                .send()
                .await
                .unwrap(),
            409,
        )
        .await;
        let rows: i64 = sqlx::query_scalar("SELECT count(*) FROM challenge_final_results")
            .fetch_one(&f.pool)
            .await
            .unwrap();
        assert_eq!(rows, 1);
        assert_eq!(
            sqlx::query_scalar::<_, String>(
                "SELECT state FROM challenge_attempts WHERE user_id=$1 AND id=$2"
            )
            .bind(owner.user)
            .bind(attempt)
            .fetch_one(&f.pool)
            .await
            .unwrap(),
            "finished"
        );
        f.no_campaign_effects(owner.user).await;
    })
    .catch_unwind()
    .await;
    fixture.close().await;
    if let Err(error) = result {
        std::panic::resume_unwind(error);
    }
}

scenario!(
    concurrent_final_and_new_attempt_keep_separate_immutable_results,
    f,
    {
        let owner = f.actor().await;
        let attempt = Uuid::now_v7();
        f.stages(&owner, attempt, &reference()).await;
        let body = f.input("burn-in", reference(), 0);
        let (one, two) = tokio::join!(
            f.submit(&owner, attempt, "final-a", &body).send(),
            f.submit(&owner, attempt, "final-b", &body).send()
        );
        let first = status(one.unwrap(), 201).await;
        assert_eq!(status(two.unwrap(), 201).await, first);
        let reset = Uuid::now_v7();
        let first_stage = f.input("s1", reference(), 0);
        status(
            f.submit(&owner, reset, "new-attempt", &first_stage)
                .send()
                .await
                .unwrap(),
            201,
        )
        .await;
        assert_eq!(f.progress(&owner, reset).await["nextStage"], 1);
        assert_eq!(
            f.progress(&owner, attempt).await["finalResult"]["runId"],
            first["id"]
        );
        let latest = status(
            f.request("GET", "/v1/me/challenges/work-queue", Some(&owner))
                .send()
                .await
                .unwrap(),
            200,
        )
        .await;
        assert_eq!(latest["attemptId"], reset.to_string());
        let count: i64 = sqlx::query_scalar("SELECT count(*) FROM challenge_final_results")
            .fetch_one(&f.pool)
            .await
            .unwrap();
        assert_eq!(count, 1);
    }
);

scenario!(
    same_version_resource_change_cannot_extend_or_replay_current_attempt,
    f,
    {
        let owner = f.actor().await;
        let attempt = Uuid::now_v7();
        let body = f.input("s1", reference(), 0);
        let first = status(
            f.submit(&owner, attempt, "saved", &body)
                .send()
                .await
                .unwrap(),
            201,
        )
        .await;
        let mut changed = f.state.clone();
        let mut pack = (**changed.content.as_ref().unwrap()).clone();
        pack.network.same_host_ms += 0.01;
        changed.content = Some(Arc::new(pack));
        let (base, server) = serve(changed).await;
        let progress = status(
            f.client
                .get(format!(
                    "{base}/v1/me/challenges/work-queue?attemptId={attempt}"
                ))
                .header("Cookie", &owner.cookie)
                .send()
                .await
                .unwrap(),
            200,
        )
        .await;
        assert_eq!(progress["current"], false);
        let replay = status(
            f.client
                .get(format!(
                    "{base}/v1/runs/{}/ghost",
                    first["id"].as_str().unwrap()
                ))
                .header("Cookie", &owner.cookie)
                .send()
                .await
                .unwrap(),
            200,
        )
        .await;
        assert_eq!(replay["current"], false);
        let second = f.input("s2", reference(), 0);
        status(
            f.client
                .post(format!("{base}/v1/runs"))
                .header("Origin", "http://localhost:4321")
                .header("X-Cogore-CSRF", "1")
                .header("Cookie", &owner.cookie)
                .header("Challenge-Attempt", attempt.to_string())
                .header("Content-Version", &f.pack().content_version)
                .header("Idempotency-Key", "resource-change")
                .json(&second)
                .send()
                .await
                .unwrap(),
            409,
        )
        .await;
        server.abort();
        let _ = server.await;
        assert_eq!(f.progress(&owner, attempt).await["nextStage"], 1);
    }
);

scenario!(
    revocation_during_owner_lock_wait_blocks_stored_response,
    f,
    {
        let owner = f.actor().await;
        let attempt = Uuid::now_v7();
        let body = f.input("s1", reference(), 0);
        status(
            f.submit(&owner, attempt, "saved", &body)
                .send()
                .await
                .unwrap(),
            201,
        )
        .await;
        let mut blocker = f.pool.begin().await.unwrap();
        sqlx::query("SELECT id FROM users WHERE id=$1 FOR NO KEY UPDATE")
            .bind(owner.user)
            .fetch_one(&mut *blocker)
            .await
            .unwrap();
        let request = f.submit(&owner, attempt, "saved", &body);
        let request = tokio::spawn(async move { request.send().await.unwrap() });
        tokio::time::timeout(std::time::Duration::from_secs(3),async {
        loop {
            let waits:bool=sqlx::query_scalar("SELECT EXISTS(SELECT 1 FROM pg_stat_activity WHERE datname=current_database() AND wait_event_type='Lock' AND query LIKE 'SELECT id FROM users WHERE id=$1 FOR NO KEY UPDATE%')").fetch_one(&f.pool).await.unwrap();
            if waits{break;}
            tokio::time::sleep(std::time::Duration::from_millis(10)).await;
        }
    }).await.expect("Request must wait on the actual owner lock");
        sqlx::query("DELETE FROM sessions WHERE id=$1")
            .bind(owner.session.id)
            .execute(&mut *blocker)
            .await
            .unwrap();
        blocker.commit().await.unwrap();
        status(request.await.unwrap(), 401).await;
        let count: i64 = sqlx::query_scalar("SELECT count(*) FROM runs WHERE user_id=$1")
            .bind(owner.user)
            .fetch_one(&f.pool)
            .await
            .unwrap();
        assert_eq!(count, 1);
    }
);

/// The current API must verify the exact public V1 closure used by history E2E.
struct PublishedV1Fixture {
    directory: std::path::PathBuf,
}
impl PublishedV1Fixture {
    fn new() -> Self {
        let directory =
            std::env::temp_dir().join(format!("cogore_v1_pack_{}", Uuid::now_v7().simple()));
        std::fs::create_dir(&directory).unwrap();
        let fixture = Self { directory };
        eprintln!("Isolated V1 history pack: {}", fixture.directory.display());
        let archive = std::path::Path::new(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../packages/sim/history/work-queue-v1/16d5181674c966b1ff2d99afa2f28bfceee763db3a067320d85b62ee43c2accb/packs/dev-65686d5fddbb2595"
        ));
        let core = std::fs::read(archive.join("core.json")).unwrap();
        assert_eq!(
            cogore_content::sha256(&core),
            "1ab1f6faa57eafe6e9127f0e73d67906d26a022d461f327ee9b922c577d93f5d"
        );
        std::fs::write(fixture.directory.join("core.json"), &core).unwrap();
        let mut locales = serde_json::Map::new();
        for locale in [
            "en", "fr", "de", "es", "pt", "it", "ru", "tr", "zh", "ja", "ko",
        ] {
            let filename = format!("{locale}.json");
            let bytes = std::fs::read(archive.join(&filename)).unwrap();
            std::fs::write(fixture.directory.join(&filename), &bytes).unwrap();
            locales.insert(locale.into(), json!({"path":filename,"sha256":cogore_content::sha256(&bytes),"bytes":bytes.len()}));
        }
        let manifest = json!({
            "schema":1,"contentVersion":"dev-65686d5fddbb2595","simVersion":"1.1.0",
            "core":{"path":"core.json","sha256":cogore_content::sha256(&core),"bytes":core.len()},
            "locales":locales
        });
        std::fs::write(
            fixture.directory.join("manifest.json"),
            serde_json::to_vec(&manifest).unwrap(),
        )
        .unwrap();
        fixture
    }
    fn manifest(&self) -> String {
        self.directory
            .join("manifest.json")
            .to_str()
            .unwrap()
            .to_owned()
    }
}
impl Drop for PublishedV1Fixture {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.directory);
    }
}

#[tokio::test]
async fn current_api_accepts_the_exact_published_v1_history_pack() {
    let archive = PublishedV1Fixture::new();
    let directory = archive.directory.clone();
    let fixture = Fixture::with_manifest(|pack| {
        let bytes = include_bytes!("../../../packages/sim/history/work-queue-v1/16d5181674c966b1ff2d99afa2f28bfceee763db3a067320d85b62ee43c2accb/packs/dev-65686d5fddbb2595/core.json");
        assert_eq!(
            cogore_content::sha256(bytes),
            "1ab1f6faa57eafe6e9127f0e73d67906d26a022d461f327ee9b922c577d93f5d"
        );
        *pack = serde_json::from_slice(bytes).unwrap();
        assert!(pack.work_queue_v2_catalog.is_none());
        assert_eq!(pack.catalog.version, "1");
        assert_eq!(pack.prices.len(), 1);
        cogore_sim::resources::Resources::validate_pack(pack).unwrap();
    }, archive.manifest())
    .await;
    let f = &fixture;
    let result = AssertUnwindSafe(async {
        let owner = f.actor().await;
        let attempt = Uuid::now_v7();
        assert_eq!(f.stages(&owner, attempt, &reference()).await.len(), 6);
        let body = f.input("burn-in", reference(), 0);
        assert!(body.client_report.pass);
        let completed = status(
            f.submit(&owner, attempt, "history-final", &body)
                .send()
                .await
                .unwrap(),
            201,
        )
        .await;
        assert_eq!(completed["verified"], true);
        assert_eq!(completed["report"]["pass"], true);
        let progress = f.progress(&owner, attempt).await;
        assert_eq!(progress["contentVersion"], "dev-65686d5fddbb2595");
        assert_eq!(progress["simVersion"], "1.1.0");
        assert_eq!(progress["current"], true);
        assert_eq!(progress["stages"].as_array().unwrap().len(), 6);
        assert_eq!(progress["finalResult"]["runId"], completed["id"]);
        assert_eq!(
            status(
                f.submit(&owner, attempt, "history-replay", &body)
                    .send()
                    .await
                    .unwrap(),
                201,
            )
            .await,
            completed
        );
        f.no_campaign_effects(owner.user).await;
    })
    .catch_unwind()
    .await;
    fixture.close().await;
    drop(archive);
    assert!(!directory.exists(), "The owned V1 pack must be removed");
    if let Err(error) = result {
        std::panic::resume_unwind(error);
    }
}
