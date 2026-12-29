//! Local Daily browser fixture. Clock and job controls use stdin, never HTTP.
use axum::{Form, Json, Router, routing::post};
use cogore_common::{
    clock::{Clock, ManualClock},
    config::Config,
};
use cogore_content::{BoardSnapshot, LevelText, Locale};
use cogore_worker::{
    Worker,
    daily::{self, Candidate, Source},
};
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

#[path = "../tests/support/daily_fixture.rs"]
mod daily_fixture;

type Error = Box<dyn std::error::Error + Send + Sync>;
#[derive(Deserialize)]
#[serde(tag = "type", rename_all = "camelCase", deny_unknown_fields)]
enum Command {
    Inspect,
    Http {
        enabled: bool,
    },
    Advance {
        seconds: i64,
    },
    Schedule,
    Tick,
    RemoveProof {
        n: i32,
        locale: Locale,
    },
    PriorDailyState {
        user_id: Uuid,
        streak: i32,
        balance: i64,
    },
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
    let jobs: Vec<Value> = sqlx::query_scalar("SELECT jsonb_build_object('status',status,'payload',payload,'error',last_error) FROM jobs ORDER BY id")
        .fetch_all(pool).await?;
    let days: Vec<Value> = sqlx::query_scalar("SELECT jsonb_build_object('n',n,'date',date,'status',status,'source',source) FROM daily_levels ORDER BY n").fetch_all(pool).await?;
    let runs: Vec<Value> = sqlx::query_scalar("SELECT jsonb_build_object('id',id,'userId',user_id,'levelRef',level_ref,'mode',mode,'verified',verified,'pass',report->'pass') FROM runs ORDER BY created_at,id").fetch_all(pool).await?;
    let ranked: i64 = sqlx::query_scalar("SELECT count(*) FROM daily_results")
        .fetch_one(pool)
        .await?;
    Ok(
        json!({"users":users,"jobs":jobs,"days":days,"runs":runs,"ranked":ranked,"letters":smtp.letters.lock().await.clone()}),
    )
}
type HttpServer = (
    tokio::sync::oneshot::Sender<()>,
    tokio::task::JoinHandle<std::io::Result<()>>,
);
fn start_http(listener: tokio::net::TcpListener, app: Router) -> HttpServer {
    let (stop, stopped) = tokio::sync::oneshot::channel();
    let task = tokio::spawn(async move {
        axum::serve(
            listener,
            app.into_make_service_with_connect_info::<SocketAddr>(),
        )
        .with_graceful_shutdown(async {
            let _ = stopped.await;
        })
        .await
    });
    (stop, task)
}
async fn stop_http(server: &mut Option<HttpServer>) -> Result<(), Error> {
    if let Some((stop, mut task)) = server.take() {
        let _ = stop.send(());
        match tokio::time::timeout(std::time::Duration::from_secs(5), &mut task).await {
            Ok(result) => {
                result??;
            }
            Err(error) => {
                task.abort();
                let _ = task.await;
                return Err(error.into());
            }
        }
    }
    Ok(())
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
    let root = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .canonicalize()?;
    let config = Config::from_values([
        ("APP_ENV".into(), "dev".into()),
        ("DATABASE_URL".into(), database_url.into()),
        ("REDIS_URL".into(), redis_url.into()),
        ("REDIS_NAMESPACE".into(), database.into()),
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
        ("CONTENT_PACK_PATH".into(), manifest.clone()),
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
            std::env::var("WEB_DIST_PATH")
                .unwrap_or_else(|_| root.join("apps/web/dist").display().to_string()),
        ),
        (
            "GLOSSARY_PATH".into(),
            root.join("packages/i18n/glossary.json")
                .display()
                .to_string(),
        ),
    ])?;
    let now = time::OffsetDateTime::parse(
        "2026-10-02T12:00:00Z",
        &time::format_description::well_known::Rfc3339,
    )?;
    let clock = Arc::new(ManualClock::new(now.unix_timestamp()));
    let state = tokio::time::timeout(
        std::time::Duration::from_secs(20),
        cogore_api::AppState::connect(config.clone(), clock.clone()),
    )
    .await??;
    let pool = state.pool.clone().ok_or("DB is required")?;
    let worker = Worker::new(pool.clone(), clock.clone(), &config)?;
    worker.set_daily_source_for_test(fixture_source(std::path::Path::new(&manifest), &root)?)?;
    publish(&worker).await?;
    // Archive pagination uses copies of a real validated and rendered fixture, never a fake pass.
    sqlx::query("INSERT INTO daily_levels(n,date,status,level_spec,texts,gen_meta,source) SELECT n-g,date-g,'published',level_spec,texts,gen_meta,source FROM daily_levels CROSS JOIN generate_series(1,34) g WHERE date=$1")
        .bind(now.date()).execute(&pool).await?;
    clock.advance(129_580); // 2026-10-03T23:59:40Z
    publish(&worker).await?;
    let app = cogore_api::app_with_state(state)?;
    let mut server = Some(start_http(listener, app.clone()));
    let (send, mut receive) = tokio::sync::mpsc::channel(1);
    std::thread::spawn(move || {
        for line in std::io::stdin().lock().lines() {
            if send.blocking_send(line).is_err() {
                break;
            }
        }
    });
    emit(json!({"ready":true,"database":database,"now":clock.unix_seconds()}))?;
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
                Command::PriorDailyState { user_id, streak, balance } => {
                    if !(0..=29).contains(&streak) || !(0..=1_000_000).contains(&balance) {
                        return Err("Prior Daily state is out of bounds".into());
                    }
                    let mut tx = pool.begin().await?;
                    let user: Option<Uuid> = sqlx::query_scalar("SELECT id FROM users WHERE id=$1 AND email LIKE 'daily-%@example.test' FOR UPDATE")
                        .bind(user_id).fetch_optional(&mut *tx).await?;
                    if user.is_none() { return Err("Expected one Daily fixture account".into()); }
                    let has_runs: bool = sqlx::query_scalar("SELECT EXISTS(SELECT 1 FROM runs WHERE user_id=$1)")
                        .bind(user_id).fetch_one(&mut *tx).await?;
                    if has_runs { return Err("Prior state must precede every submitted run".into()); }
                    sqlx::query("UPDATE users SET xp=$2 WHERE id=$1").bind(user_id).bind(balance).execute(&mut *tx).await?;
                    if streak > 0 {
                        sqlx::query("INSERT INTO daily_streaks(user_id,current_streak,best_streak,last_pass_date,freezes) VALUES($1,$2,$2,$3,0)")
                            .bind(user_id).bind(streak).bind(clock.now().date()-time::Duration::days(1)).execute(&mut *tx).await?;
                    }
                    tx.commit().await?;
                    json!({"priorStateSet":true,"userId":user_id,"streak":streak,"balance":balance})
                }
                Command::Http { enabled } => {
                    if enabled && server.is_none() {
                        let listener = tokio::net::TcpListener::bind(("127.0.0.1", port)).await?;
                        server = Some(start_http(listener, app.clone()));
                    } else if !enabled {
                        stop_http(&mut server).await?;
                    }
                    json!({"httpEnabled":server.is_some()})
                }
                Command::Advance { seconds } => {
                    if !(0..=172800).contains(&seconds) {
                        return Err("Clock advance is out of bounds".into());
                    }
                    clock.advance(seconds);
                    json!({"now":clock.unix_seconds()})
                }
                Command::Schedule => {
                    schedule(&worker).await?;
                    json!({"scheduled":true})
                }
                Command::Tick => json!({"worked":worker.run_once().await?}),
                Command::RemoveProof { n, locale } => {
                    if locale == Locale::En { return Err("English has no translation proof".into()); }
                    let locale = serde_json::to_value(locale)?;
                    let changed = sqlx::query("UPDATE daily_levels SET gen_meta=jsonb_set(gen_meta,'{translationProofs}',(gen_meta->'translationProofs')-$2::text) WHERE n=$1")
                        .bind(n).bind(locale.as_str().ok_or("Locale must be a string")?).execute(&pool).await?;
                    if changed.rows_affected() != 1 { return Err("Expected one daily".into()); }
                    json!({"proofRemoved":true})
                }
            };
            emit(value)?;
        }
        Ok(())
    }
    .await;
    let stopped = stop_http(&mut server).await;
    provider.abort();
    let _ = provider.await;
    drop(smtp);
    drop(worker);
    pool.close().await;
    stopped?;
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
    let database = format!("cogore_daily_e2e_{}", Uuid::now_v7().simple());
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

async fn schedule(worker: &Worker) -> Result<(), Error> {
    worker.schedule_daily().await?;
    // This host exercises reserve publication. Provider-generation jobs are outside this fixture.
    sqlx::query(
        "DELETE FROM jobs WHERE kind IN ('daily.generate','daily.requeue','daily.fallback')",
    )
    .execute(&worker.pool)
    .await?;
    Ok(())
}
async fn publish(worker: &Worker) -> Result<(), Error> {
    schedule(worker).await?;
    for _ in 0..100 {
        if !worker.run_once().await? {
            return Ok(());
        }
    }
    Err("The bounded fixture job loop did not settle".into())
}
fn fixture_source(manifest: &std::path::Path, root: &std::path::Path) -> Result<Source, Error> {
    let mut source = Source::load(manifest)?;
    let mut built = source
        .core
        .levels
        .get("signal-01")
        .ok_or("Signal01 is required")?
        .clone();
    for reference in [&built.spec.reference, &built.spec.naive] {
        let board: BoardSnapshot = serde_json::from_slice(&std::fs::read(
            root.join("packages/content/levels/signal")
                .join(&reference.board),
        )?)?;
        built.boards.insert(reference.board.clone(), board);
    }
    let terms: BTreeMap<Locale, BTreeMap<String, String>> =
        serde_json::from_slice(&std::fs::read(root.join("packages/i18n/glossary.json"))?)?;
    source.core.daily_reserve.clear();
    source.english.daily_reserve.clear();
    for index in 1..=3 {
        let id = format!("daily-fixture-{index}");
        let mut level = built.spec.clone();
        level.id.clone_from(&id);
        let english: LevelText = serde_json::from_slice(&std::fs::read(
            root.join("packages/content/text/en/daily-reserve/reserve-01.json"),
        )?)?;
        let candidate = Candidate {
            level,
            reference_board: built.boards[&built.spec.reference.board].clone(),
            naive_board: built.boards[&built.spec.naive.board].clone(),
            text: english.clone(),
            reference_checkpoints: vec![],
            naive_checkpoints: vec![],
        };
        let valid = daily::validate(&source, candidate.clone())?;
        let mut texts = BTreeMap::new();
        let mut proofs = BTreeMap::new();
        for locale in Locale::ALL {
            let name = serde_json::to_value(locale)?;
            let text: LevelText = serde_json::from_slice(&std::fs::read(root.join(format!(
                "packages/content/text/{}/daily-reserve/reserve-01.json",
                name.as_str().ok_or("Locale string required")?
            )))?)?;
            if locale != Locale::En {
                proofs.insert(
                    locale,
                    daily_fixture::proof(&id, locale, &english, &text, &terms[&locale]),
                );
            }
            texts.insert(locale, text);
        }
        source.core.daily_reserve.insert(id.clone(), valid.built);
        source.english.daily_reserve.insert(id.clone(), english);
        source.reserve_candidates.insert(id.clone(), candidate);
        source.reserve_texts.insert(id.clone(), texts);
        source.reserve_translation_proofs.insert(id, proofs);
    }
    Ok(source)
}
