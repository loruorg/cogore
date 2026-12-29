//! Local duel reward transport fixture. Private inspection and job controls use stdin, never HTTP.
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
    Reference { level: String },
    Moderator { user_id: Uuid },
    Totp { secret: String },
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
    let rewards: Vec<Value> = sqlx::query_scalar(
        "SELECT to_jsonb(e) FROM duel_reward_events e ORDER BY settled_at,duel_id,user_id",
    )
    .fetch_all(pool)
    .await?;
    let duels: Vec<Value> = sqlx::query_scalar("SELECT jsonb_build_object('id',id,'ratingStatus',rating_status,'review',review_required) FROM duels ORDER BY started_at,id")
        .fetch_all(pool).await?;
    let flags: Vec<Value> = sqlx::query_scalar("SELECT jsonb_build_object('id',id,'duel',subject_id,'status',status) FROM moderation_flags WHERE subject_kind='duel' ORDER BY id")
        .fetch_all(pool).await?;
    let jobs: Vec<Value> = sqlx::query_scalar("SELECT jsonb_build_object('kind',kind,'status',status,'error',last_error) FROM jobs ORDER BY id")
        .fetch_all(pool).await?;
    Ok(
        json!({"users":users,"rewards":rewards,"duels":duels,"flags":flags,"jobs":jobs,"letters":smtp.letters.lock().await.clone()}),
    )
}
fn reference(pack: &cogore_content::CorePack, level: &str) -> Result<Value, Error> {
    if !pack.duel_pool.iter().any(|id| id == level) {
        return Err("The test reference must be in the held duel pool".into());
    }
    let path = match level {
        "signal-01" => include_str!("../../../packages/content/levels/signal/signal-01.ref.json"),
        "signal-10" => include_str!("../../../packages/content/levels/signal/signal-10.ref.json"),
        "wire-21" => include_str!("../../../packages/content/levels/wire/wire-21.ref.json"),
        "wire-04" => include_str!("../../../packages/content/levels/wire/wire-04.ref.json"),
        _ => return Err("Unknown test reference".into()),
    };
    Ok(serde_json::from_str(path)?)
}
async fn remove_objects(pool: &sqlx::PgPool, config: &Config) -> Result<usize, Error> {
    use object_store::ObjectStoreExt;
    let store = cogore_common::storage::private(config)?.ok_or("Local storage is required")?;
    // These keys came only from this isolated database. Never list or empty a bucket.
    let keys: Vec<String> = sqlx::query_scalar("SELECT r2_key FROM boards WHERE r2_key IS NOT NULL UNION SELECT core_key FROM duels WHERE core_key IS NOT NULL UNION SELECT payload->>'key' FROM jobs WHERE kind IN ('storage.delete','storage.delete_unclaimed') AND payload->>'bucket'='private' AND payload->>'key' IS NOT NULL")
        .fetch_all(pool).await?;
    for key in &keys {
        let path = object_store::path::Path::from(key.clone());
        store.delete(&path).await?;
        if !matches!(
            store.head(&path).await,
            Err(object_store::Error::NotFound { .. })
        ) {
            return Err("A local test object was not removed".into());
        }
    }
    Ok(keys.len())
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
    let clock = Arc::new(ManualClock::new(0));
    let state = tokio::time::timeout(
        std::time::Duration::from_secs(20),
        cogore_api::AppState::connect(config.clone(), clock.clone()),
    )
    .await??;
    let fixture_pack = state.content.clone().ok_or("Content is required")?;
    let pool = state.pool.clone().ok_or("DB is required")?;
    let activated: time::OffsetDateTime =
        sqlx::query_scalar("SELECT activated_at FROM duel_reward_policy")
            .fetch_one(&pool)
            .await?;
    // Derive the full test day from the trusted policy clock, never a fixed old date.
    let start = activated
        .date()
        .next_day()
        .ok_or("Date overflow")?
        .midnight()
        .assume_utc()
        + time::Duration::hours(8);
    clock.advance(start.unix_timestamp());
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
    emit(
        json!({"ready":true,"database":database,"activatedAt":activated.unix_timestamp(),"now":clock.unix_seconds()}),
    )?;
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
                Command::Reference { level } => reference(&fixture_pack, &level)?,
                Command::Moderator { user_id } => {
                    // Prior role only. The browser still proves its actual second factor.
                    let n = sqlx::query("UPDATE users SET role='admin' WHERE id=$1 AND email_verified_at IS NOT NULL")
                        .bind(user_id).execute(&pool).await?.rows_affected();
                    if n != 1 { return Err("A verified test account is required".into()); }
                    json!({"role":"admin"})
                }
                Command::Totp { secret } => {
                    let totp = totp_rs::Builder::new().with_secret(totp_rs::Secret::try_from_base32(secret)?).build()?;
                    json!({"code":totp.generate(clock.unix_seconds() as u64).to_string()})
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
    let objects = remove_objects(&pool, &config).await;
    pool.close().await;
    emit(json!({"objectsRemoved":objects?}))?;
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
    let database = format!("cogore_duel_reward_e2e_{}", Uuid::now_v7().simple());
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
