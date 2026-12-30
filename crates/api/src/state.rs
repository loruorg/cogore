use std::sync::Arc;

use cogore_auth::AuthService;
use cogore_common::{
    clock::{Clock, SystemClock},
    config::Config,
};

#[cfg(feature = "integration-tests")]
pub type DailyReadGate =
    Arc<tokio::sync::Mutex<Option<(Arc<tokio::sync::Notify>, Arc<tokio::sync::Semaphore>)>>>;

#[derive(Clone)]
pub struct AppState {
    pub config: Arc<Config>,
    #[cfg(feature = "integration-tests")]
    pub daily_html_read_gate: DailyReadGate,
    pub share_cards: Option<crate::handlers::shares::images::Cards>,
    pub pool: Option<sqlx::PgPool>,
    pub redis: Option<cogore_common::redis_conn::Redis>,
    pub auth: Option<Arc<AuthService>>,
    pub clock: Arc<dyn Clock>,
    pub content: Option<Arc<cogore_content::CorePack>>,
    pub(crate) path_content: crate::content::PathContents,
    pub(crate) challenge_sources: Arc<crate::handlers::challenges::SourceCache>,
    pub private_storage: Option<Arc<object_store::aws::AmazonS3>>,
    pub sync: Option<cogore_sync::service::Service>,
    pub simulations: Arc<tokio::sync::Semaphore>,
    pub llm: Option<cogore_llm::configured::Clients>,
    pub visits: Option<crate::http::visits::Visits>,
    pub texts: Arc<std::collections::BTreeMap<cogore_content::Locale, cogore_content::LocalePack>>,
}

impl AppState {
    pub fn without_storage(config: Config) -> Self {
        Self {
            config: Arc::new(config),
            #[cfg(feature = "integration-tests")]
            daily_html_read_gate: Default::default(),
            share_cards: None,
            pool: None,
            redis: None,
            auth: None,
            clock: Arc::new(SystemClock),
            content: None,
            path_content: Default::default(),
            challenge_sources: Default::default(),
            private_storage: None,
            sync: None,
            simulations: Arc::new(tokio::sync::Semaphore::new(4)),
            llm: None,
            visits: None,
            texts: Arc::new(std::collections::BTreeMap::new()),
        }
    }

    pub async fn connect(
        config: Config,
        clock: Arc<dyn Clock>,
    ) -> Result<Self, Box<dyn std::error::Error + Send + Sync>> {
        let config = Arc::new(config);
        let pool = cogore_db::connect(
            config
                .database_url
                .as_ref()
                .ok_or("DATABASE_URL is required")?
                .expose(),
        )
        .await?;
        cogore_db::migrate(&pool).await?;
        cogore_auth::notices::startup(&pool, config.unsubscribe_keys.as_ref(), clock.now()).await?;
        // One shared connection that connects again by itself after a Redis restart.
        let redis = cogore_common::redis_conn::Redis::open(
            config
                .redis_url
                .as_ref()
                .ok_or("REDIS_URL is required")?
                .expose(),
        )
        .await?;
        // EMAIL_PROVIDER: cloudflare (the email Worker) or smtp (local Mailpit).
        let mailer: Arc<dyn cogore_auth::email::EmailSender> =
            Arc::from(cogore_auth::email::sender(&config)?);
        let auth = Arc::new(AuthService::new(
            pool.clone(),
            redis.clone(),
            clock.clone(),
            config.clone(),
            mailer,
        )?);
        let bundle = config
            .content_pack_path
            .as_deref()
            .map(|path| crate::content::load_bundle(std::path::Path::new(path)))
            .transpose()?;
        let (content, path_content) = match bundle {
            Some((content, path)) => (Some(content), path),
            None => (None, Default::default()),
        };
        let private_storage = crate::storage::private(&config)?.map(Arc::new);
        let texts = config
            .content_pack_path
            .as_deref()
            .map(|path| crate::content::load_texts(std::path::Path::new(path)))
            .transpose()?
            .unwrap_or_default();
        let llm = cogore_llm::configured::Clients::new(
            &config,
            pool.clone(),
            redis.clone(),
            clock.clone(),
        )?;
        let sync = private_storage.clone().map(|store| {
            cogore_sync::service::Service::new(
                pool.clone(),
                redis.clone(),
                store,
                clock.clone(),
                config.redis_namespace.clone(),
                config.sync_internal_url.clone(),
                config.sync_internal_peers.clone(),
            )
        });
        let share_cards = if private_storage.is_some() {
            Some(crate::handlers::shares::images::Cards::new(
                cogore_worker::Worker::new(pool.clone(), clock.clone(), &config)?,
            ))
        } else {
            None
        };
        if let Some(cards) = &share_cards {
            cards.warm(content.as_deref(), &texts);
        }
        let state = Self {
            #[cfg(feature = "integration-tests")]
            daily_html_read_gate: Default::default(),
            share_cards,
            llm,
            visits: crate::http::visits::Visits::new(&config)?,
            texts: Arc::new(texts),
            sync,
            content,
            path_content,
            challenge_sources: Default::default(),
            private_storage,
            simulations: Arc::new(tokio::sync::Semaphore::new(4)),
            config,
            pool: Some(pool),
            redis: Some(redis),
            auth: Some(auth),
            clock,
        };
        if let Some(sync) = &state.sync {
            sync.set_room_handler(Arc::new(crate::handlers::room_control::Control::new(
                state.clone(),
            )))
            .await;
        }
        Ok(state)
    }
}
