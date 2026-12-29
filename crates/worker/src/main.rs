use cogore_common::{clock::SystemClock, config::Config};
use cogore_worker::Worker;
use std::{
    sync::{
        Arc,
        atomic::{AtomicBool, AtomicU64, Ordering},
    },
    time::{Duration, SystemTime, UNIX_EPOCH},
};

/// Compose gives the container 30 seconds after SIGTERM (`stop_grace_period`).
const DRAIN: Duration = Duration::from_secs(25);
/// The loop must finish one cycle in this time, or the health check fails.
const STUCK_AFTER: Duration = Duration::from_secs(15 * 60);
/// The heartbeat file must be newer than this.
const HEARTBEAT_MAX_AGE: Duration = Duration::from_secs(90);
/// The heartbeat checks the loop, Postgres and Redis this often.
const HEARTBEAT_PERIOD: Duration = Duration::from_secs(10);
/// Each storage check of the heartbeat ends in this time.
const STORAGE_CHECK_TIMEOUT: Duration = Duration::from_secs(3);

fn heartbeat_file() -> std::path::PathBuf {
    std::env::var_os("WORKER_HEARTBEAT_FILE")
        .map(Into::into)
        .unwrap_or_else(|| "/tmp/cogore-worker.alive".into())
}

fn now_seconds() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|time| time.as_secs())
        .unwrap_or_default()
}

/// `cogore-worker health`: the container health check. It needs no configuration.
/// The heartbeat writes the file only while the loop runs and Postgres and Redis answer.
fn health() -> std::process::ExitCode {
    let fresh = std::fs::metadata(heartbeat_file())
        .and_then(|metadata| metadata.modified())
        .ok()
        .and_then(|modified| modified.elapsed().ok())
        .is_some_and(|age| age <= HEARTBEAT_MAX_AGE);
    if fresh {
        std::process::ExitCode::SUCCESS
    } else {
        eprintln!("The worker heartbeat is missing or old.");
        std::process::ExitCode::FAILURE
    }
}

async fn shutdown_signal() {
    let interrupt = async {
        let _ = tokio::signal::ctrl_c().await;
    };
    #[cfg(unix)]
    let terminate = async {
        match tokio::signal::unix::signal(tokio::signal::unix::SignalKind::terminate()) {
            Ok(mut signal) => {
                signal.recv().await;
            }
            Err(error) => {
                tracing::error!(error = %error, "cannot listen for SIGTERM");
                std::future::pending::<()>().await;
            }
        }
    };
    #[cfg(not(unix))]
    let terminate = std::future::pending::<()>();
    tokio::select! {
        () = interrupt => {},
        () = terminate => {},
    }
    tracing::info!("shutdown signal received");
}

/// The migrate service runs before the worker. Wait a short time for it, then fail.
async fn wait_for_schema(pool: &sqlx::PgPool) -> Result<(), sqlx::migrate::MigrateError> {
    let mut attempt = 0;
    loop {
        match cogore_db::ensure_schema(pool).await {
            Ok(()) => return Ok(()),
            Err(error) if attempt < 30 => {
                if attempt == 0 {
                    tracing::warn!(error = %error, "waiting for the schema");
                }
                attempt += 1;
                tokio::time::sleep(Duration::from_secs(2)).await;
            }
            Err(error) => return Err(error),
        }
    }
}

fn main() -> std::process::ExitCode {
    if std::env::args().nth(1).as_deref() == Some("health") {
        return health();
    }
    let runtime = match tokio::runtime::Builder::new_multi_thread()
        .enable_all()
        .build()
    {
        Ok(runtime) => runtime,
        Err(error) => {
            eprintln!("Cannot start the runtime: {error}");
            return std::process::ExitCode::FAILURE;
        }
    };
    match runtime.block_on(run()) {
        Ok(()) => std::process::ExitCode::SUCCESS,
        Err(error) => {
            tracing::error!(error = %error, "worker failed");
            eprintln!("{error}");
            std::process::ExitCode::FAILURE
        }
    }
}

async fn run() -> Result<(), Box<dyn std::error::Error + Send + Sync>> {
    tracing_subscriber::fmt()
        .json()
        .with_env_filter(
            tracing_subscriber::EnvFilter::try_from_default_env().unwrap_or_else(|_| "info".into()),
        )
        .init();
    let config = Config::from_env()?;
    let revision = cogore_common::config::build_revision();
    let release = cogore_common::config::check_release_lock(&config, revision)?;
    tracing::info!(
        version = env!("CARGO_PKG_VERSION"),
        revision,
        content = release
            .as_ref()
            .map(|release| release.content_version.as_str()),
        "release checked"
    );
    let pool = cogore_db::connect(
        config
            .database_url
            .as_ref()
            .ok_or("DATABASE_URL is required")?
            .expose(),
    )
    .await?;
    // The worker never migrates. `cogore-api migrate` runs once before a release starts.
    wait_for_schema(&pool).await?;
    cogore_auth::notices::startup(
        &pool,
        config.unsubscribe_keys.as_ref(),
        time::OffsetDateTime::now_utc(),
    )
    .await?;
    // The heartbeat checks the shared Postgres pool and its own Redis connection.
    let storage = Storage {
        pool: pool.clone(),
        redis: config
            .redis_url
            .as_ref()
            .map(|url| redis::Client::open(url.expose()))
            .transpose()?
            .map(cogore_common::redis_conn::Redis::lazy)
            .transpose()?,
    };
    let worker = Worker::new(pool, Arc::new(SystemClock), &config)?;
    if std::env::args().any(|arg| arg == "--set-leaderboard-source-version") {
        worker.set_leaderboard_source_version().await?;
        return Ok(());
    }
    if std::env::args().any(|arg| arg == "--once") {
        worker.run_once().await?;
        return Ok(());
    }
    let (stop, stopped) = tokio::sync::watch::channel(false);
    let stop = Arc::new(stop);
    let wait = |mut stopped: tokio::sync::watch::Receiver<bool>| async move {
        let _ = stopped.wait_for(|stop| *stop).await;
    };
    {
        let stop = stop.clone();
        tokio::spawn(async move {
            shutdown_signal().await;
            let _ = stop.send(true);
        });
    }
    let tick = Arc::new(AtomicU64::new(now_seconds()));
    // The heartbeat and the last guard: the worker stops with an error when it stays
    // unhealthy for 5 minutes, and the restart policy starts a new process.
    let unhealthy = Arc::new(AtomicBool::new(false));
    let stars_cache = storage.redis.clone();
    let discord = tokio::spawn(cogore_worker::discord::run(
        storage.pool.clone(),
        config.discord_bot_token.clone(),
        config.public_api_url.clone(),
        stopped.clone(),
    ));
    let telegram = tokio::spawn(cogore_worker::telegram::run(
        storage.pool.clone(),
        config.telegram_bot_token.clone(),
        stopped.clone(),
    ));
    let heartbeat = {
        let tick = tick.clone();
        let stop = stop.clone();
        let unhealthy = unhealthy.clone();
        let storage = Arc::new(storage);
        tokio::spawn(async move {
            cogore_common::readiness::watch(
                "worker",
                HEARTBEAT_PERIOD,
                cogore_common::readiness::NOT_READY_LIMIT,
                move || {
                    let tick = tick.clone();
                    let storage = storage.clone();
                    async move { beat(&tick, &storage).await }
                },
            )
            .await;
            unhealthy.store(true, Ordering::SeqCst);
            let _ = stop.send(true);
        })
    };
    let mut next_cleanup = std::time::Instant::now();
    loop {
        if *stopped.borrow() {
            break;
        }
        tick.store(now_seconds(), Ordering::Relaxed);
        if std::time::Instant::now() >= next_cleanup {
            if let Some(cache) = &stars_cache {
                cogore_worker::stars::refresh(cache, &config.redis_namespace).await;
            }
            if let Err(error) = worker.schedule_cleanup().await {
                tracing::error!(error=%error,"Cannot schedule cleanup");
            }
            if let Err(error) = worker.schedule_notice_retention().await {
                tracing::error!(error=%error,"Cannot schedule notice retention");
            }
            if let Err(error) = worker.schedule_daily().await {
                tracing::error!(error=%error,"Cannot schedule daily jobs");
            }
            if let Err(error) = worker.schedule_histograms().await {
                tracing::error!(error=%error,"Cannot schedule histogram jobs");
            }
            if let Err(error) = worker.schedule_leaderboards().await {
                tracing::error!(error=%error,"Cannot schedule leaderboard jobs");
            }
            if let Err(error) = worker.schedule_daily_marks().await {
                tracing::error!(error=%error,"Cannot schedule Daily mark awards");
            }
            if let Err(error) = worker.schedule_seasons().await {
                tracing::error!(error=%error,"Cannot schedule season standings");
            }
            if let Err(error) = worker.schedule_daily_reminders().await {
                tracing::error!(error=%error,"Cannot schedule daily reminders");
            }
            if let Err(error) = worker.schedule_friend_digests().await {
                tracing::error!(error=%error,"Cannot schedule friend digests");
            }
            if let Err(error) = worker.schedule_record_seals().await {
                tracing::error!(error=%error,"Cannot schedule record notices");
            }
            next_cleanup = std::time::Instant::now() + Duration::from_secs(60);
        }
        // A stop signal lets the current job finish, so it does not wait for its lock to expire.
        let job = worker.run_once();
        tokio::pin!(job);
        let result = tokio::select! {
            result = &mut job => result,
            () = wait(stopped.clone()) => {
                tracing::info!("finishing the current job before stop");
                match tokio::time::timeout(DRAIN, &mut job).await {
                    Ok(result) => result,
                    Err(_) => {
                        tracing::warn!("the current job did not finish before stop");
                        break;
                    }
                }
            }
        };
        let pause = match result {
            Ok(true) => None,
            Ok(false) => Some(Duration::from_millis(500)),
            Err(error) => {
                tracing::error!(error=%error,"Worker cycle failed");
                Some(Duration::from_secs(2))
            }
        };
        if let Some(pause) = pause {
            tokio::select! {
                () = tokio::time::sleep(pause) => {},
                () = wait(stopped.clone()) => break,
            }
        }
    }
    heartbeat.abort();
    if discord.await.is_err() {
        return Err("Discord stopped unexpectedly. Check the worker logs.".into());
    }
    if telegram.await.is_err() {
        return Err("Telegram stopped unexpectedly. Check the worker logs.".into());
    }
    let _ = std::fs::remove_file(heartbeat_file());
    if unhealthy.load(Ordering::SeqCst) {
        return Err("The worker stopped: it was not healthy for 5 minutes.".into());
    }
    tracing::info!("worker stopped");
    Ok(())
}

/// The connections that the heartbeat checks.
struct Storage {
    pool: sqlx::PgPool,
    redis: Option<cogore_common::redis_conn::Redis>,
}

impl Storage {
    async fn ready(&self) -> bool {
        let database = tokio::time::timeout(STORAGE_CHECK_TIMEOUT, cogore_db::ready(&self.pool));
        let cache = async {
            match &self.redis {
                Some(redis) => redis.ping(STORAGE_CHECK_TIMEOUT).await,
                None => true,
            }
        };
        let (database, cache) = tokio::join!(database, cache);
        database.unwrap_or(false) && cache
    }
}

/// One heartbeat. The file is fresh only while the loop runs and storage answers, so the
/// container health check fails while Postgres or Redis is away.
async fn beat(tick: &AtomicU64, storage: &Storage) -> bool {
    let age = now_seconds().saturating_sub(tick.load(Ordering::Relaxed));
    let running = age <= STUCK_AFTER.as_secs();
    if !running {
        tracing::error!(age, "worker loop is stuck");
    }
    let healthy = running && storage.ready().await;
    let file = heartbeat_file();
    if healthy {
        if let Err(error) = std::fs::write(&file, now_seconds().to_string()) {
            tracing::warn!(error = %error, "cannot write the heartbeat");
        }
    } else if let Err(error) = std::fs::remove_file(&file)
        && error.kind() != std::io::ErrorKind::NotFound
    {
        tracing::warn!(error = %error, "cannot remove the heartbeat");
    }
    healthy
}
