//! Local report browser fixture. Private inspection and job controls use stdin, never HTTP.
use axum::{Form, Json, Router, routing::post};
use cogore_common::{
    clock::{Clock, ManualClock},
    config::Config,
};
use cogore_worker::Worker;
use serde::Deserialize;
use serde_json::{Value, json};
use std::{
    collections::BTreeMap,
    io::{BufRead, Write},
    net::SocketAddr,
    sync::Arc,
};
use uuid::Uuid;

#[allow(dead_code)]
#[path = "../../worker/tests/support/smtp.rs"]
mod smtp;

type Error = Box<dyn std::error::Error + Send + Sync>;
#[derive(Deserialize)]
#[serde(tag = "type", rename_all = "camelCase", deny_unknown_fields)]
enum Command {
    Inspect,
    ProvenRun,
    HistoricalMarks { user_id: Uuid },
    Advance { seconds: i64 },
    Tick,
    Stop,
}
fn emit(value: Value) -> Result<(), Error> {
    writeln!(std::io::stdout().lock(), "{value}")?;
    Ok(())
}
async fn shutdown() {
    #[cfg(unix)]
    {
        let mut terminate =
            tokio::signal::unix::signal(tokio::signal::unix::SignalKind::terminate())
                .expect("The local test host needs signal support");
        tokio::select! { _=terminate.recv()=>{}, _=tokio::signal::ctrl_c()=>{} }
    }
    #[cfg(not(unix))]
    let _ = tokio::signal::ctrl_c().await;
}
fn local_url(value: &str, scheme: &str) -> Result<(), Error> {
    let url = reqwest::Url::parse(value)?;
    if url.scheme() != scheme
        || !matches!(url.host_str(), Some("localhost" | "127.0.0.1" | "[::1]"))
    {
        return Err("This test permits local services only".into());
    }
    Ok(())
}
async fn inspect(pool: &sqlx::PgPool, smtp: &smtp::Smtp) -> Result<Value, Error> {
    let users: Vec<Value> = sqlx::query_scalar("SELECT jsonb_build_object('id',id,'email',email,'verified',email_verified_at IS NOT NULL,'locale',locale,'prefs',prefs) FROM users ORDER BY id")
        .fetch_all(pool).await?;
    let jobs: Vec<Value> = sqlx::query_scalar("SELECT jsonb_build_object('status',status,'payload',payload,'error',last_error) FROM jobs WHERE kind IN ('report.triage','share.og') ORDER BY id")
        .fetch_all(pool).await?;
    let reports: Vec<Value> = sqlx::query_scalar("SELECT jsonb_build_object('id',id,'subjectKind',subject_kind,'subjectId',subject_id,'reason',reason,'status',status,'details',details) FROM moderation_flags WHERE reporter_id IS NOT NULL ORDER BY id")
        .fetch_all(pool).await?;
    let provider_calls: i64 = sqlx::query_scalar("SELECT count(*) FROM llm_calls")
        .fetch_one(pool)
        .await?;
    Ok(
        json!({"users":users,"jobs":jobs,"reports":reports,"providerCalls":provider_calls,"letters":smtp.letters.lock().await.clone()}),
    )
}
// Only stdin can request this body. The browser still submits it to real verification.
fn proven_run(pack: &cogore_content::CorePack) -> Result<Value, Error> {
    let built = pack.levels.get("signal-01").ok_or("Signal01 is required")?;
    let board: cogore_content::BoardSnapshot = serde_json::from_str(include_str!(
        "../../../packages/content/levels/signal/signal-01.ref.json"
    ))?;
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
    let report = simulator.run(&input)?.report;
    if !report.pass {
        return Err("The profile run fixture must pass this exact pack".into());
    }
    Ok(
        json!({"levelRef":"signal-01","board":board,"seed":built.spec.seed.to_string(),"mode":"ranked","clientReport":report,"durationMs":12000,"hintTier":0,"checkpoints":[]}),
    )
}
async fn serve(database: &str, database_url: &str, redis_url: &str) -> Result<(), Error> {
    let site = std::env::var("TEST_SITE_URL").unwrap_or_else(|_| "http://localhost:4346".into());
    let api = std::env::var("TEST_API_URL").unwrap_or_else(|_| "http://localhost:8081".into());
    local_url(&site, "http")?;
    local_url(&api, "http")?;
    let port = reqwest::Url::parse(&api)?
        .port()
        .ok_or("API port required")?;
    let listener = tokio::net::TcpListener::bind(("127.0.0.1", port)).await?;
    let provider_listener = tokio::net::TcpListener::bind("127.0.0.1:0").await?;
    let provider_url = format!("http://{}/verify", provider_listener.local_addr()?);
    async fn verify(Form(form): Form<BTreeMap<String, String>>) -> Json<Value> {
        Json(
            json!({"success": form.get("secret").map(String::as_str)==Some("local-fixture-secret") && form.get("response").map(String::as_str)==Some("local-browser-test-proof")}),
        )
    }
    let provider = tokio::spawn(async move {
        axum::serve(
            provider_listener,
            Router::new().route("/verify", post(verify)),
        )
        .await
    });
    let smtp = smtp::Smtp::new(false).await;
    let manifest =
        std::env::var("TEST_CONTENT_MANIFEST").map_err(|_| "TEST_CONTENT_MANIFEST is required")?;
    let endpoint = std::env::var("TEST_S3_ENDPOINT").map_err(|_| "TEST_S3_ENDPOINT is required")?;
    local_url(&endpoint, "http")?;
    let config = Config::from_values([
        ("APP_ENV".into(), "dev".into()),
        ("DATABASE_URL".into(), database_url.into()),
        ("REDIS_URL".into(), redis_url.into()),
        ("REDIS_NAMESPACE".into(), database.into()),
        ("WEBAUTHN_RP_ORIGIN".into(), site.clone()),
        ("PUBLIC_SITE_URL".into(), site),
        ("PUBLIC_API_URL".into(), api),
        ("SMTP_HOST".into(), "127.0.0.1".into()),
        ("SMTP_PORT".into(), smtp.port.to_string()),
        ("SMTP_TLS".into(), "false".into()),
        ("EMAIL_PROVIDER".into(), "smtp".into()),
        ("SESSION_PEPPER".into(), Uuid::now_v7().simple().to_string()),
        (
            "EMAIL_CODE_PEPPER".into(),
            Uuid::now_v7().simple().to_string(),
        ),
        ("DOC_TOKEN_KEY".into(), Uuid::now_v7().simple().to_string()),
        (
            "TOTP_ENC_KEY".into(),
            "AAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAA".into(),
        ),
        ("TURNSTILE_SECRET".into(), "local-fixture-secret".into()),
        ("TURNSTILE_VERIFY_URL".into(), provider_url),
        ("CONTENT_PACK_PATH".into(), manifest),
        ("R2_ENDPOINT".into(), endpoint.clone()),
        (
            "R2_ACCESS_KEY_ID".into(),
            std::env::var("TEST_S3_ACCESS_KEY_ID")?,
        ),
        (
            "R2_SECRET_ACCESS_KEY".into(),
            std::env::var("TEST_S3_SECRET_ACCESS_KEY")?,
        ),
        (
            "PUBLIC_CDN_URL".into(),
            format!("{}/cogore-public", endpoint.trim_end_matches('/')),
        ),
        (
            "WEB_DIST_PATH".into(),
            std::env::var("WEB_DIST_PATH").unwrap_or_else(|_| {
                std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
                    .join("../../apps/web/dist")
                    .display()
                    .to_string()
            }),
        ),
    ])?;
    let now = time::OffsetDateTime::parse(
        "2026-10-03T08:59:00Z",
        &time::format_description::well_known::Rfc3339,
    )?;
    let clock = Arc::new(ManualClock::new(now.unix_timestamp()));
    let state = tokio::time::timeout(
        std::time::Duration::from_secs(20),
        cogore_api::AppState::connect(config.clone(), clock.clone()),
    )
    .await??;
    let fixture_pack = state.content.clone().ok_or("Content is required")?;
    let pool = state.pool.clone().ok_or("DB is required")?;
    let worker = Worker::new(pool.clone(), clock.clone(), &config)?;
    let server = tokio::spawn(async move {
        axum::serve(
            listener,
            cogore_api::app_with_state(state)
                .unwrap()
                .into_make_service_with_connect_info::<SocketAddr>(),
        )
        .await
    });
    let (send, mut receive) = tokio::sync::mpsc::channel(1);
    std::thread::spawn(move || {
        for line in std::io::stdin().lock().lines() {
            if send.blocking_send(line).is_err() {
                break;
            }
        }
    });
    emit(json!({"ready":true,"database":database}))?;
    let result: Result<(), Error> = async {
        loop {
            let line = tokio::select! { line=receive.recv()=>line, _=shutdown()=>None };
            let Some(line) = line else {
                break;
            };
            let command: Command = serde_json::from_str(&line?)?;
            let value = match command {
                Command::Stop => break,
                Command::Inspect => inspect(&pool, &smtp).await?,
                Command::ProvenRun => proven_run(&fixture_pack)?,
                Command::HistoricalMarks { user_id } => {
                    // UI-only history. Thresholds and source checks have separate
                    // HTTP/worker tests. This command is stdin-only and local.
                    let mut tx = pool.begin().await?;
                    let active: bool = sqlx::query_scalar(
                        "SELECT deleted_at IS NULL FROM users WHERE id=$1 FOR UPDATE",
                    )
                    .bind(user_id)
                    .fetch_one(&mut *tx)
                    .await?;
                    if !active {
                        return Err("The local history needs an active account".into());
                    }
                    let kinds = [
                        cogore_db::marks::Kind::World,
                        cogore_db::marks::Kind::Streak,
                        cogore_db::marks::Kind::Duel,
                        cogore_db::marks::Kind::Daily,
                    ];
                    for (index, kind) in kinds.into_iter().enumerate() {
                        cogore_db::marks::award(
                            &mut tx,
                            user_id,
                            kind,
                            clock.now() - time::Duration::days(4 - index as i64),
                            json!({"rule":1,"source":"local_browser_history_fixture"}),
                        )
                        .await?;
                    }
                    tx.commit().await?;
                    json!({"marksStored":4})
                }
                Command::Advance { seconds } => {
                    if !(0..=86400).contains(&seconds) {
                        return Err("Clock advance is out of bounds".into());
                    }
                    clock.advance(seconds);
                    json!({"now":clock.unix_seconds()})
                }
                Command::Tick => json!({"worked":worker.run_once().await?}),
            };
            emit(value)?;
        }
        Ok(())
    }
    .await;
    server.abort();
    provider.abort();
    let _ = server.await;
    let _ = provider.await;
    drop(smtp);
    drop(worker);
    pool.close().await;
    result
}
#[tokio::main]
async fn main() -> Result<(), Error> {
    let database_url = std::env::var("TEST_DATABASE_URL").unwrap_or_else(|_| {
        "postgres://cogore:local-development-only@127.0.0.1:55432/cogore".into()
    });
    let redis_url =
        std::env::var("TEST_REDIS_URL").unwrap_or_else(|_| "redis://127.0.0.1:56379".into());
    local_url(&database_url, "postgres")?;
    local_url(&redis_url, "redis")?;
    let admin = cogore_db::connect(&database_url).await?;
    let database = format!("cogore_report_e2e_{}", Uuid::now_v7().simple());
    sqlx::query(sqlx::AssertSqlSafe(format!("CREATE DATABASE {database}")))
        .execute(&admin)
        .await?;
    let mut isolated = reqwest::Url::parse(&database_url)?;
    isolated.set_path(&database);
    let result = serve(&database, isolated.as_str(), &redis_url).await;
    // Delete only keys owned by this process. Never use FLUSHDB.
    let cleanup: Result<(), Error> = async {
        let mut redis = redis::Client::open(redis_url)?
            .get_multiplexed_async_connection()
            .await?;
        let mut cursor = 0_u64;
        loop {
            let (next, keys): (u64, Vec<String>) = redis::cmd("SCAN")
                .arg(cursor)
                .arg("MATCH")
                .arg(format!("{database}:*"))
                .arg("COUNT")
                .arg(100)
                .query_async(&mut redis)
                .await?;
            if !keys.is_empty() {
                let _: usize = redis::cmd("DEL").arg(keys).query_async(&mut redis).await?;
            }
            cursor = next;
            if cursor == 0 {
                break;
            }
        }
        loop {
            let (next, keys): (u64, Vec<String>) = redis::cmd("SCAN")
                .arg(cursor)
                .arg("MATCH")
                .arg(format!("{database}:*"))
                .arg("COUNT")
                .arg(100)
                .query_async(&mut redis)
                .await?;
            if !keys.is_empty() {
                return Err("Test namespace was not removed".into());
            }
            cursor = next;
            if cursor == 0 {
                break;
            }
        }
        Ok(())
    }
    .await;
    sqlx::query(sqlx::AssertSqlSafe(format!(
        "DROP DATABASE {database} WITH (FORCE)"
    )))
    .execute(&admin)
    .await?;
    let remains: bool =
        sqlx::query_scalar("SELECT EXISTS(SELECT 1 FROM pg_database WHERE datname=$1)")
            .bind(&database)
            .fetch_one(&admin)
            .await?;
    admin.close().await;
    cleanup?;
    if remains {
        return Err("Test database was not removed".into());
    }
    emit(json!({"stopped":true,"databaseRemoved":true,"namespaceRemoved":true}))?;
    result
}
