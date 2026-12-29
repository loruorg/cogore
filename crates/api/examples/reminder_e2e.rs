//! Local browser fixture. Clock and job controls use stdin, never HTTP.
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
    Advance { seconds: i64 },
    Schedule,
    Tick,
    Unverify { email: String },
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
    let jobs: Vec<Value> = sqlx::query_scalar("SELECT jsonb_build_object('status',status,'payload',payload,'error',last_error) FROM jobs WHERE kind='email.daily_reminder' ORDER BY id")
        .fetch_all(pool).await?;
    Ok(json!({"users":users,"jobs":jobs,"letters":smtp.letters.lock().await.clone()}))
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
        ("UNSUBSCRIBE_CURRENT_KEY_ID".into(),"local1".into()),
        ("UNSUBSCRIBE_KEYRING".into(),json!([{"id":"local1","key":cogore_auth::crypto::encode(&[17;32]),"verifyUntil":"2035-01-01T00:00:00Z"}]).to_string()),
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
    let pool = state.pool.clone().ok_or("DB is required")?;
    let worker = Worker::new(pool.clone(), clock.clone(), &config)?;
    let level = state
        .content
        .as_ref()
        .and_then(|pack| pack.levels.get("signal-01"))
        .ok_or("signal-01 fixture is required")?;
    for day in 0..7 {
        sqlx::query("INSERT INTO daily_levels(n,date,status,level_spec,source) VALUES($1,$2,'published',$3,'manual')")
            .bind(day+1).bind(now.date()+time::Duration::days(i64::from(day)))
            .bind(serde_json::to_value(&level.spec)?).execute(&pool).await?;
    }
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
                Command::Advance { seconds } => {
                    if !(0..=86400).contains(&seconds) {
                        return Err("Clock advance is out of bounds".into());
                    }
                    clock.advance(seconds);
                    json!({"now":clock.unix_seconds()})
                }
                Command::Schedule => {
                    worker.schedule_daily_reminders().await?;
                    json!({"scheduled":true})
                }
                Command::Tick => json!({"worked":worker.run_once().await?}),
                Command::Unverify { email } => {
                    let changed =
                        sqlx::query("UPDATE users SET email_verified_at=NULL WHERE email=$1")
                            .bind(email)
                            .execute(&pool)
                            .await?;
                    if changed.rows_affected() != 1 {
                        return Err("Expected one test account".into());
                    }
                    json!({"verified":false})
                }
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
    let database = format!("cogore_reminder_e2e_{}", Uuid::now_v7().simple());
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
