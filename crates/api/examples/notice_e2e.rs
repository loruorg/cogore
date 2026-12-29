//! Local notice browser host. All test controls use stdin, never HTTP.
use axum::{Form, Json, Router, routing::post};
use cogore_common::{
    clock::{Clock, ManualClock},
    config::Config,
};
use cogore_worker::{Job, Worker};
use serde::Deserialize;
use serde_json::{Value, json};
use sqlx::Row;
use std::{
    collections::BTreeMap,
    io::{BufRead, Write},
    net::SocketAddr,
    sync::Arc,
};
use time::{Duration, OffsetDateTime};
use uuid::Uuid;

#[allow(dead_code)]
#[path = "../../worker/tests/support/smtp.rs"]
mod smtp;
type Error = Box<dyn std::error::Error + Send + Sync>;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Request {
    id: u32,
    command: Command,
}
#[derive(Deserialize)]
#[serde(tag = "type", rename_all = "camelCase", deny_unknown_fields)]
enum Command {
    Inspect {
        owners: Vec<Uuid>,
        #[serde(default)]
        after: Option<Uuid>,
    },
    NativeInputs,
    Advance {
        seconds: i64,
    },
    ScheduleRecords,
    PrepareDaily,
    ScheduleDaily,
    ScheduleDigest,
    Step {
        kind: Kind,
    },
    Stop,
}
#[derive(Clone, Copy, Deserialize)]
enum Kind {
    #[serde(rename = "notice.record.source")]
    Source,
    #[serde(rename = "notice.current.refresh")]
    Current,
    #[serde(rename = "notice.record.seal")]
    Seal,
    #[serde(rename = "notice.idle.refresh")]
    Idle,
    #[serde(rename = "email.daily_reminder")]
    DailyReminder,
    #[serde(rename = "email.friend_digest")]
    FriendDigest,
}
impl Kind {
    fn name(self) -> &'static str {
        match self {
            Self::Source => "notice.record.source",
            Self::Current => "notice.current.refresh",
            Self::Seal => "notice.record.seal",
            Self::Idle => "notice.idle.refresh",
            Self::DailyReminder => "email.daily_reminder",
            Self::FriendDigest => "email.friend_digest",
        }
    }
}
fn emit(value: Value) -> Result<(), Error> {
    writeln!(std::io::stdout().lock(), "{value}")?;
    Ok(())
}
fn local_url(value: &str, scheme: &str) -> Result<reqwest::Url, Error> {
    let url = reqwest::Url::parse(value)?;
    if url.scheme() != scheme
        || !matches!(url.host_str(), Some("localhost" | "127.0.0.1" | "[::1]"))
    {
        return Err("This host permits local services only".into());
    }
    Ok(url)
}
struct Shutdown {
    receiver: tokio::sync::watch::Receiver<bool>,
    task: tokio::task::JoinHandle<()>,
}
impl Shutdown {
    fn new() -> Result<Self, Error> {
        let (send, receiver) = tokio::sync::watch::channel(false);
        #[cfg(unix)]
        let task = {
            // Install both signals before allocating any private database.
            let mut terminate =
                tokio::signal::unix::signal(tokio::signal::unix::SignalKind::terminate())?;
            let mut interrupt =
                tokio::signal::unix::signal(tokio::signal::unix::SignalKind::interrupt())?;
            tokio::spawn(async move {
                tokio::select! { _=terminate.recv()=>{}, _=interrupt.recv()=>{} }
                let _ = send.send(true);
            })
        };
        #[cfg(not(unix))]
        let task = tokio::spawn(async move {
            let _ = tokio::signal::ctrl_c().await;
            let _ = send.send(true);
        });
        Ok(Self { receiver, task })
    }
}
impl Drop for Shutdown {
    fn drop(&mut self) {
        self.task.abort();
    }
}

struct Tasks(Vec<tokio::task::JoinHandle<()>>);
impl Drop for Tasks {
    fn drop(&mut self) {
        for task in &self.0 {
            task.abort();
        }
    }
}
impl Tasks {
    async fn close(&mut self) {
        for task in self.0.drain(..) {
            task.abort();
            let _ = task.await;
        }
    }
}

fn native_inputs(pack: &cogore_content::CorePack) -> Result<Value, Error> {
    if pack.sim_version != cogore_sim::SIM_VERSION {
        return Err("Pack and native simulator versions differ".into());
    }
    let built = pack.levels.get("signal-01").ok_or("Signal01 is required")?;
    let simulator = cogore_sim::Simulator::new(
        pack.catalog.clone(),
        pack.protocols.clone(),
        pack.network.clone(),
        pack.prices[&built.spec.price_table].clone(),
    );
    let original: Value = serde_json::from_str(include_str!(
        "../../../packages/content/levels/signal/signal-01.ref.json"
    ))?;
    let mut passed = Vec::new();
    for latency in [0.0, 1.0, 5.0, 10.0, 20.0, 40.0, 80.0] {
        let mut board = original.clone();
        board["connections"]
            .as_array_mut()
            .ok_or("Reference connections are absent")?
            .iter_mut()
            .find(|link| link["id"] == "api-cache")
            .ok_or("Reference latency link is absent")?["latency"] = json!(latency);
        let input = cogore_sim::SimInput {
            level: built.spec.clone(),
            board: serde_json::from_value(board.clone())?,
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
        let output = simulator.run(&input)?;
        if output.report.pass {
            passed.push((output.report.p99_ms,json!({"levelRef":"signal-01","board":board,"seed":built.spec.seed.to_string(),"mode":"practice","clientReport":output.report,"durationMs":12000,"hintTier":0,"checkpoints":[]}),output.hash));
        }
    }
    passed.sort_by(|a, b| a.0.total_cmp(&b.0));
    let fast = passed.first().ok_or("A native passing board is required")?;
    let slow = passed
        .last()
        .ok_or("Two native passing boards are required")?;
    if fast.0 >= slow.0 {
        return Err("The native boards must have a strict p99 crossing".into());
    }
    Ok(
        json!({"slow":slow.1,"fast":fast.1,"slowHash":slow.2,"fastHash":fast.2,"simVersion":pack.sim_version,"contentVersion":pack.content_version}),
    )
}

async fn inspect(
    pool: &sqlx::PgPool,
    smtp: &smtp::Smtp,
    owners: Vec<Uuid>,
    after: Option<Uuid>,
) -> Result<Value, Error> {
    if owners.len() > 3 {
        return Err("At most three test owners can be inspected".into());
    }
    let mut tx = pool.begin().await?;
    cogore_db::notice_history::bounds(&mut tx).await?;
    let mut users = Vec::new();
    for owner in owners {
        let user:Value=sqlx::query_scalar("SELECT jsonb_build_object('id',id,'email',email,'handle',handle,'publicProfile',public_profile,'prefs',prefs) FROM users WHERE id=$1")
            .bind(owner).fetch_optional(&mut *tx).await?.ok_or("The inspected owner is absent")?;
        let state: Option<Value> =
            sqlx::query_scalar("SELECT to_jsonb(s) FROM retention_notice_state s WHERE user_id=$1")
                .bind(owner)
                .fetch_optional(&mut *tx)
                .await?;
        let display:Vec<Value>=sqlx::query_scalar("SELECT to_jsonb(n) FROM retention_notices n WHERE user_id=$1 ORDER BY created_at DESC,id DESC LIMIT 100").bind(owner).fetch_all(&mut *tx).await?;
        let mut purposes = Vec::new();
        for purpose in ["friendRecordNotices", "friendDigest"] {
            let batches:Vec<Value>=sqlx::query_scalar("SELECT to_jsonb(b) FROM notice_record_batches b WHERE user_id=$1 AND purpose=$2 ORDER BY bucket DESC LIMIT 9")
                .bind(owner).bind(purpose).fetch_all(&mut *tx).await?;
            if batches.len() > 8 {
                return Err("The fixture exceeded eight batches per purpose".into());
            }
            let mut entries = Vec::new();
            for batch in batches {
                let bucket = OffsetDateTime::parse(
                    &(batch["bucket"].as_str().ok_or("Invalid bucket")?.to_owned() + "T00:00:00Z"),
                    &time::format_description::well_known::Rfc3339,
                )?
                .date();
                let refs:Vec<Value>=sqlx::query_scalar("SELECT to_jsonb(r) FROM notice_record_refs r WHERE user_id=$1 AND purpose=$2 AND bucket=$3 ORDER BY slot LIMIT 4")
                    .bind(owner).bind(purpose).bind(bucket).fetch_all(&mut *tx).await?;
                if refs.len() > 3 {
                    return Err("The fixture reference bound was exceeded".into());
                }
                entries.push(json!({"batch":batch,"refs":refs}));
            }
            purposes.push(json!({"purpose":purpose,"batches":entries}));
        }
        let checkpoints:Vec<Value>=sqlx::query_scalar("SELECT to_jsonb(c) FROM notice_current_checkpoints c WHERE user_id=$1 ORDER BY level_ref,seed,sim_version,content_version,authority_hash LIMIT 9")
            .bind(owner).fetch_all(&mut *tx).await?;
        if checkpoints.len() > 8 {
            return Err("The fixture checkpoint bound was exceeded".into());
        }
        users.push(json!({"user":user,"state":state,"display":display,"purposes":purposes,"checkpoints":checkpoints}));
    }
    // A raw primary-key page bounds all jobs, before any kind filtering.
    let mut jobs:Vec<Value>=sqlx::query_scalar("SELECT jsonb_build_object('id',id,'kind',kind,'status',status,'payload',payload,'runAt',run_at,'attempts',attempts,'error',last_error) FROM jobs WHERE id>$1 ORDER BY id LIMIT 65")
        .bind(after.unwrap_or(Uuid::nil())).fetch_all(&mut *tx).await?;
    let next = if jobs.len() > 64 {
        jobs.truncate(64);
        jobs.last().map(|row| row["id"].clone())
    } else {
        None
    };
    tx.commit().await?;
    let letters = smtp.letters.lock().await;
    if letters.len() > 10 || letters.iter().any(|letter| letter.len() > 65_536) {
        return Err("The fixture SMTP bound was exceeded".into());
    }
    Ok(json!({"users":users,"jobs":jobs,"nextJobs":next,"letters":*letters}))
}

async fn prepare_daily(
    pool: &sqlx::PgPool,
    clock: &ManualClock,
    spec: &Value,
) -> Result<Value, Error> {
    let mut tx = pool.begin().await?;
    cogore_db::notice_history::bounds(&mut tx).await?;
    let rows =
        sqlx::query("SELECT n,date,status,level_spec,source FROM daily_levels ORDER BY n LIMIT 17")
            .fetch_all(&mut *tx)
            .await?;
    if rows.len() > 16 {
        return Err("The fixture exceeded sixteen Daily levels".into());
    }
    let date = clock.now().date();
    if let Some(row) = rows
        .iter()
        .find(|row| row.get::<time::Date, _>("date") == date)
    {
        if row.get::<String, _>("status") != "published"
            || row.get::<String, _>("source") != "manual"
            || row.get::<Value, _>("level_spec") != *spec
        {
            return Err("The Daily date contains a different fixture".into());
        }
        return Ok(json!({"n":row.get::<i32, _>("n"),"date":date.to_string()}));
    }
    if rows.len() == 16 {
        return Err("The fixture permits sixteen Daily levels".into());
    }
    let number = rows.last().map(|row| row.get::<i32, _>("n")).unwrap_or(0) + 1;
    sqlx::query("INSERT INTO daily_levels(n,date,status,level_spec,source) VALUES($1,$2,'published',$3,'manual')")
        .bind(number).bind(date).bind(spec).execute(&mut *tx).await?;
    tx.commit().await?;
    Ok(json!({"n":number,"date":date.to_string()}))
}

async fn step(
    pool: &sqlx::PgPool,
    clock: &ManualClock,
    worker: &Worker,
    kind: Kind,
) -> Result<Value, Error> {
    let mut tx = pool.begin().await?;
    cogore_db::notice_history::bounds(&mut tx).await?;
    // The existing partial claim index yields at most 65 raw keys. Do not put a
    // kind filter before this bound. A larger fixture fails instead of scanning.
    let rows=sqlx::query("SELECT id,kind,status,payload,attempts,max_attempts FROM jobs WHERE status IN ('pending','running') AND run_at<=$1 ORDER BY run_at,id LIMIT 65")
        .bind(clock.now()).fetch_all(&mut *tx).await?;
    if rows.len() > 64 {
        return Err("The fixture exceeded 64 due raw job keys".into());
    }
    let Some(row) = rows.iter().find(|row| {
        row.get::<String, _>("kind") == kind.name() && row.get::<String, _>("status") == "pending"
    }) else {
        return Ok(json!({"worked":false,"kind":kind.name()}));
    };
    let id: Uuid = row.get("id");
    let lease = Uuid::now_v7();
    let attempt: i32 = row.get::<i32, _>("attempts") + 1;
    let maximum: i32 = row.get("max_attempts");
    if attempt > maximum {
        return Err("The fixture job exhausted its normal retry limit".into());
    }
    let changed=sqlx::query("UPDATE jobs SET status='running',attempts=attempts+1,lease_id=$2,locked_until=$3 WHERE id=$1 AND status='pending' AND run_at<=$4")
        .bind(id).bind(lease).bind(clock.now()+Duration::seconds(60)).bind(clock.now()).execute(&mut *tx).await?;
    if changed.rows_affected() != 1 {
        return Err("The fixture job changed before claim".into());
    }
    let job = Job {
        id,
        kind: kind.name().into(),
        payload: row.get("payload"),
        lease,
        attempt,
        max_attempts: maximum,
    };
    tx.commit().await?;
    let result = worker.dispatch(&job).await;
    let continued = matches!(&result, Err(cogore_worker::JobError::Continue));
    let error = result.as_ref().err().map(ToString::to_string);
    worker.finish(&job, result).await?;
    if let Some(error) = error.filter(|_| !continued) {
        return Err(error.into());
    }
    Ok(
        json!({"worked":true,"continued":continued,"kind":kind.name(),"id":id,"attempt":attempt,"now":clock.unix_seconds()}),
    )
}

struct Host {
    listener: tokio::net::TcpListener,
    site: String,
    api: String,
    manifest: String,
    inputs: Value,
    shutdown: tokio::sync::watch::Receiver<bool>,
}
async fn serve(
    database: &str,
    database_url: &str,
    redis_url: &str,
    host: Host,
) -> Result<(), Error> {
    let Host {
        listener,
        site,
        api,
        manifest,
        inputs,
        mut shutdown,
    } = host;
    let provider_listener = tokio::net::TcpListener::bind("127.0.0.1:0").await?;
    let provider_url = format!("http://{}/verify", provider_listener.local_addr()?);
    async fn verify(Form(form): Form<BTreeMap<String, String>>) -> Json<Value> {
        Json(
            json!({"success":form.get("secret").map(String::as_str)==Some("local-fixture-secret") && form.get("response").map(String::as_str)==Some("local-browser-test-proof")}),
        )
    }
    let mut tasks = Tasks(vec![tokio::spawn(async move {
        let _ = axum::serve(
            provider_listener,
            Router::new().route("/verify", post(verify)),
        )
        .await;
    })]);
    let smtp = smtp::Smtp::new(false).await;
    let keys = cogore_auth::crypto::random_bytes::<32>()?;
    let totp = cogore_auth::crypto::random_bytes::<32>()?;
    let config=Config::from_values([
        ("APP_ENV".into(),"dev".into()),("DATABASE_URL".into(),database_url.into()),("REDIS_URL".into(),redis_url.into()),("REDIS_NAMESPACE".into(),database.into()),
        ("PUBLIC_SITE_URL".into(),site),("PUBLIC_API_URL".into(),api),("SMTP_HOST".into(),"127.0.0.1".into()),("SMTP_PORT".into(),smtp.port.to_string()),("SMTP_TLS".into(),"false".into()),
        ("EMAIL_PROVIDER".into(),"smtp".into()),("SESSION_PEPPER".into(),cogore_auth::crypto::token()?),("EMAIL_CODE_PEPPER".into(),cogore_auth::crypto::token()?),("DOC_TOKEN_KEY".into(),cogore_auth::crypto::token()?),
        ("TOTP_ENC_KEY".into(),cogore_auth::crypto::encode(&totp)),("TURNSTILE_SECRET".into(),"local-fixture-secret".into()),("TURNSTILE_VERIFY_URL".into(),provider_url),("CONTENT_PACK_PATH".into(),manifest),
        ("UNSUBSCRIBE_CURRENT_KEY_ID".into(),"local1".into()),("UNSUBSCRIBE_KEYRING".into(),json!([{"id":"local1","key":cogore_auth::crypto::encode(&keys),"verifyUntil":"2035-01-01T00:00:00Z"}]).to_string()),
    ])?;
    let probe = cogore_db::connect(database_url).await?;
    let database_time: OffsetDateTime = sqlx::query_scalar("SELECT clock_timestamp()")
        .fetch_one(&probe)
        .await?;
    probe.close().await;
    let start = database_time
        .max(OffsetDateTime::now_utc())
        .date()
        .next_day()
        .ok_or("Invalid local clock")?
        .with_hms(0, 0, 0)?
        .assume_utc();
    let clock = Arc::new(ManualClock::new(start.unix_timestamp()));
    let state = tokio::time::timeout(
        std::time::Duration::from_secs(30),
        cogore_api::AppState::connect(config.clone(), clock.clone()),
    )
    .await??;
    let pool = state
        .pool
        .clone()
        .ok_or("The private database is required")?;
    let worker = Worker::new(pool.clone(), clock.clone(), &config)?;
    worker.set_leaderboard_source_version().await?;
    let daily_spec = serde_json::to_value(
        &state
            .content
            .as_ref()
            .and_then(|pack| pack.levels.get("signal-01"))
            .ok_or("The authored Signal01 fixture is required")?
            .spec,
    )?;
    if *shutdown.borrow() {
        return Err("The notice host stopped during startup".into());
    }
    tasks.0.push(tokio::spawn(async move {
        let _ = axum::serve(
            listener,
            cogore_api::app_with_state(state)
                .unwrap()
                .into_make_service_with_connect_info::<SocketAddr>(),
        )
        .await;
    }));
    let (send, mut receive) = tokio::sync::mpsc::channel(1);
    std::thread::spawn(move || {
        let stdin = std::io::stdin();
        let mut reader = stdin.lock();
        loop {
            let mut bytes = Vec::new();
            let mut limited = std::io::Read::take(&mut reader, 65_537);
            let result = limited.read_until(b'\n', &mut bytes);
            if matches!(result, Ok(0)) {
                break;
            }
            let line = result.map_err(|error| error.to_string()).and_then(|_| {
                if bytes.len() > 65_536 {
                    Err("The control line is too long".into())
                } else {
                    String::from_utf8(bytes).map_err(|error| error.to_string())
                }
            });
            if send.blocking_send(line).is_err() {
                break;
            }
        }
    });
    emit(
        json!({"ready":true,"database":database,"now":clock.unix_seconds(),"simVersion":inputs["simVersion"],"contentVersion":inputs["contentVersion"]}),
    )?;
    let result: Result<(), Error> = async {
        let mut last = 0;
        loop {
            if *shutdown.borrow() {
                break;
            }
            let line = tokio::select! {line=receive.recv()=>line,_=shutdown.changed()=>None};
            let Some(line) = line else {
                break;
            };
            let request: Request =
                serde_json::from_str(&line.map_err(|error| -> Error { error.into() })?)?;
            if request.id <= last {
                return Err("Control IDs must strictly increase".into());
            }
            last = request.id;
            let value = match request.command {
                Command::Stop => break,
                Command::Inspect { owners, after } => inspect(&pool, &smtp, owners, after).await?,
                Command::NativeInputs => inputs.clone(),
                Command::Advance { seconds } => {
                    if !(0..=86400).contains(&seconds) {
                        return Err("Clock advance is out of bounds".into());
                    }
                    let old = clock.unix_seconds();
                    clock.advance(seconds);
                    json!({"old":old,"now":clock.unix_seconds()})
                }
                Command::ScheduleRecords => {
                    worker.schedule_record_seals().await?;
                    json!({"scheduled":true})
                }
                Command::PrepareDaily => prepare_daily(&pool, &clock, &daily_spec).await?,
                Command::ScheduleDaily => {
                    worker.schedule_daily_reminders().await?;
                    json!({"scheduled":true})
                }
                Command::ScheduleDigest => {
                    worker.schedule_friend_digests().await?;
                    json!({"scheduled":true})
                }
                Command::Step { kind } => step(&pool, &clock, &worker, kind).await?,
            };
            emit(json!({"id":request.id,"value":value}))?;
        }
        Ok(())
    }
    .await;
    tasks.close().await;
    drop(worker);
    drop(smtp);
    pool.close().await;
    result
}

async fn clean_redis(url: &str, database: &str) -> Result<(), Error> {
    let mut redis = redis::Client::open(url)?
        .get_multiplexed_async_connection()
        .await?;
    for remove in [true, false] {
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
            if keys
                .iter()
                .any(|key| !key.starts_with(&format!("{database}:")))
            {
                return Err("Redis ownership mismatch".into());
            }
            if !keys.is_empty() {
                if !remove {
                    return Err("The private namespace remains".into());
                }
                let _: usize = redis::cmd("UNLINK")
                    .arg(keys)
                    .query_async(&mut redis)
                    .await?;
            }
            cursor = next;
            if cursor == 0 {
                break;
            }
        }
    }
    Ok(())
}
#[tokio::main]
async fn main() -> Result<(), Error> {
    let shutdown = Shutdown::new()?;
    let manifest =
        std::env::var("TEST_CONTENT_MANIFEST").map_err(|_| "TEST_CONTENT_MANIFEST is required")?;
    let pack = cogore_api::content::load(std::path::Path::new(&manifest))?;
    let inputs = native_inputs(&pack)?;
    let site = std::env::var("TEST_SITE_URL").map_err(|_| "TEST_SITE_URL is required")?;
    let api = std::env::var("TEST_API_URL").unwrap_or_else(|_| "http://localhost:8081".into());
    local_url(&site, "http")?;
    let endpoint = local_url(&api, "http")?;
    let listener = tokio::net::TcpListener::bind((
        "127.0.0.1",
        endpoint.port().ok_or("An explicit API port is required")?,
    ))
    .await?;
    let database_url = std::env::var("TEST_DATABASE_URL").unwrap_or_else(|_| {
        "postgres://cogore:local-development-only@127.0.0.1:55432/postgres".into()
    });
    let redis_url =
        std::env::var("TEST_REDIS_URL").unwrap_or_else(|_| "redis://127.0.0.1:56379".into());
    local_url(&database_url, "postgres")?;
    local_url(&redis_url, "redis")?;
    let admin = cogore_db::connect(&database_url).await?;
    let database = format!("cogore_notice_e2e_{}", Uuid::now_v7().simple());
    if *shutdown.receiver.borrow() {
        return Err("The notice host stopped before allocation".into());
    }
    sqlx::query(sqlx::AssertSqlSafe(format!("CREATE DATABASE {database}")))
        .execute(&admin)
        .await?;
    let mut isolated = reqwest::Url::parse(&database_url)?;
    isolated.set_path(&database);
    let result = async {
        emit(json!({"allocated":true,"database":database}))?;
        serve(
            &database,
            isolated.as_str(),
            &redis_url,
            Host {
                listener,
                site,
                api,
                manifest,
                inputs,
                shutdown: shutdown.receiver.clone(),
            },
        )
        .await
    }
    .await;
    let mut errors = Vec::new();
    let namespace_removed = match clean_redis(&redis_url, &database).await {
        Ok(()) => true,
        Err(error) => {
            errors.push(error.to_string());
            false
        }
    };
    let database_removed = match sqlx::query(sqlx::AssertSqlSafe(format!(
        "DROP DATABASE {database} WITH (FORCE)"
    )))
    .execute(&admin)
    .await
    {
        Ok(_) => match sqlx::query_scalar::<_, bool>(
            "SELECT NOT EXISTS(SELECT 1 FROM pg_database WHERE datname=$1)",
        )
        .bind(&database)
        .fetch_one(&admin)
        .await
        {
            Ok(absent) => absent,
            Err(error) => {
                errors.push(error.to_string());
                false
            }
        },
        Err(error) => {
            errors.push(error.to_string());
            false
        }
    };
    admin.close().await;
    emit(
        json!({"stopped":true,"database":database,"databaseRemoved":database_removed,"namespaceRemoved":namespace_removed,"failures":errors}),
    )?;
    if !database_removed || !namespace_removed || !errors.is_empty() {
        return Err("Private notice host cleanup failed".into());
    }
    result
}
