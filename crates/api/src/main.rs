use cogore_api::http::{security::HEADER_READ_TIMEOUT, serve};
use cogore_common::{clock::SystemClock, config::Config};
use std::{
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
    time::Duration,
};

/// Compose gives the container 30 seconds after SIGTERM (`stop_grace_period`).
const DRAIN: Duration = Duration::from_secs(25);
/// The readiness guard checks Postgres and Redis this often.
const READY_PERIOD: Duration = Duration::from_secs(10);

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error + Send + Sync>> {
    tracing_subscriber::fmt()
        .json()
        .with_env_filter(
            tracing_subscriber::EnvFilter::try_from_default_env().unwrap_or_else(|_| "info".into()),
        )
        .init();
    let config = Config::from_env()?;
    if let Some(command) = std::env::args().nth(1) {
        if command == "migrate" {
            let pool = cogore_db::connect(
                config
                    .database_url
                    .as_ref()
                    .ok_or("DATABASE_URL is required")?
                    .expose(),
            )
            .await?;
            cogore_db::migrate(&pool).await?;
            tracing::info!(
                version = cogore_api::VERSION,
                revision = cogore_api::revision(),
                "migrations applied"
            );
            return Ok(());
        }
        return Err(format!("Unknown API command: {command}").into());
    }
    let release = cogore_common::config::check_release_lock(&config, cogore_api::revision())?;
    tracing::info!(
        version = cogore_api::VERSION,
        revision = cogore_api::revision(),
        content = release
            .as_ref()
            .map(|release| release.content_version.as_str()),
        "release checked"
    );
    let listener = tokio::net::TcpListener::bind(&config.bind).await?;
    let metrics_bind = config.metrics_bind.clone();
    let state = cogore_api::AppState::connect(config, Arc::new(SystemClock)).await?;
    let (stop, stopped) = tokio::sync::watch::channel(false);
    let stop = Arc::new(stop);
    let wait = |mut stopped: tokio::sync::watch::Receiver<bool>| async move {
        let _ = stopped.wait_for(|stop| *stop).await;
    };
    {
        let stop = stop.clone();
        tokio::spawn(async move {
            serve::shutdown_signal().await;
            let _ = stop.send(true);
        });
    }
    // The last guard: the API stops with an error when Postgres or Redis stay away for
    // 5 minutes, and the restart policy starts a new process.
    let not_ready = Arc::new(AtomicBool::new(false));
    let guard = {
        let state = state.clone();
        let stop = stop.clone();
        let not_ready = not_ready.clone();
        tokio::spawn(async move {
            cogore_common::readiness::watch(
                "api",
                READY_PERIOD,
                cogore_common::readiness::NOT_READY_LIMIT,
                move || {
                    let state = state.clone();
                    async move { cogore_api::storage_ready(&state).await }
                },
            )
            .await;
            not_ready.store(true, Ordering::SeqCst);
            let _ = stop.send(true);
        })
    };
    if let Some(bind) = metrics_bind {
        let metrics = tokio::net::TcpListener::bind(&bind).await?;
        tracing::info!(address = %metrics.local_addr()?, "metrics started");
        let router = cogore_api::http::metrics::router(state.clone());
        let stopped = stopped.clone();
        tokio::spawn(async move {
            if let Err(error) = axum::serve(metrics, router)
                .with_graceful_shutdown(wait(stopped))
                .await
            {
                tracing::error!(error = %error, "metrics server failed");
            }
        });
    }
    tracing::info!(address = %listener.local_addr()?, "API started");
    serve::serve(
        listener,
        cogore_api::app_with_state(state)?,
        wait(stopped),
        HEADER_READ_TIMEOUT,
        DRAIN,
    )
    .await?;
    guard.abort();
    if not_ready.load(Ordering::SeqCst) {
        return Err("The API stopped: Postgres or Redis was not ready for 5 minutes.".into());
    }
    tracing::info!("API stopped");
    Ok(())
}
