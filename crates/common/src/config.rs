mod b2;
pub mod email;
mod notices;
mod release;
pub use b2::{BudgetSlices, KeyRotation};
pub use notices::{NoticeKey, NoticeKeys, notice_key_id};
pub use release::{SiteRelease, build_revision, check_release_lock};
use std::collections::BTreeMap;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Environment {
    Dev,
    Staging,
    Prod,
}

/// Secret values do not implement Debug or Serialize.
#[derive(Clone)]
pub struct Secret(String);

impl Secret {
    pub fn expose(&self) -> &str {
        &self.0
    }
}

#[derive(Clone)]
pub struct Config {
    pub environment: Environment,
    pub trusted_proxy_cidrs: Vec<ipnet::IpNet>,
    pub key_rotation: BTreeMap<String, KeyRotation>,
    pub unsubscribe_keys: Option<NoticeKeys>,
    pub bind: String,
    /// Private address for `/metrics`. Empty means no metrics listener.
    pub metrics_bind: Option<String>,
    pub sync_internal_url: Option<String>,
    pub sync_internal_peers: Vec<String>,
    pub public_site_url: String,
    pub public_api_url: String,
    pub database_url: Option<Secret>,
    pub redis_url: Option<Secret>,
    pub r2_endpoint: Option<String>,
    pub r2_access_key_id: Option<Secret>,
    pub r2_secret_access_key: Option<Secret>,
    pub r2_public_bucket: String,
    pub r2_private_bucket: String,
    pub session_pepper: Option<Secret>,
    pub email_code_pepper: Option<Secret>,
    pub totp_enc_key: Option<Secret>,
    pub doc_token_key: Option<Secret>,
    pub discord_bot_token: Option<Secret>,
    pub discord_client_secret: Option<Secret>,
    pub telegram_bot_token: Option<Secret>,
    pub telegram_webhook_secret: Option<Secret>,
    /// Signs the product events of the API for Micaforge. Without it the API sends none.
    pub micaforge_ingest_key: Option<Secret>,
    pub github_client_id: Option<String>,
    pub github_client_secret: Option<Secret>,
    pub webauthn_rp_id: String,
    pub webauthn_rp_origin: String,
    /// `cloudflare` (the email Worker) or `smtp` (local development).
    pub email_provider: String,
    /// HTTPS origin of the email Worker (`infra/cloudflare/email`).
    pub email_worker_url: Option<String>,
    /// HMAC key shared with the email Worker.
    pub email_worker_secret: Option<Secret>,
    pub email_from: String,
    pub smtp_host: String,
    pub smtp_port: u16,
    pub smtp_username: Option<Secret>,
    pub smtp_password: Option<Secret>,
    pub smtp_tls: bool,
    pub turnstile_verify_url: String,
    pub github_authorize_url: String,
    pub github_token_url: String,
    pub github_api_url: String,
    pub redis_namespace: String,
    pub content_pack_path: Option<String>,
    pub web_dist_path: Option<String>,
    pub daily_source_path: Option<String>,
    pub turnstile_secret: Option<Secret>,
    pub openrouter_api_key: Option<Secret>,
    pub openrouter_base_url: String,
    pub jev_api_key: Option<Secret>,
    pub llm_allow_http_hosts: Vec<String>,
    pub llm_budget_slices: BudgetSlices,
    pub jev_base_url: String,
    pub jev_model: String,
    pub llm_model_generate: Option<String>,
    pub llm_model_translate: Option<String>,
    pub llm_model_hint: Option<String>,
    pub llm_fallback_models_generate: Vec<String>,
    pub llm_fallback_models_translate: Vec<String>,
    pub llm_fallback_models_hint: Vec<String>,
    pub llm_daily_budget_usd: f64,
    pub llm_input_price_ceiling: f64,
    pub llm_output_price_ceiling: f64,
    pub jev_input_price_ceiling: f64,
    pub public_cdn_url: String,
    pub glossary_path: Option<String>,
    pub admin_emails: Vec<Secret>,
}

#[derive(Debug, thiserror::Error)]
#[error("Invalid configuration: {0}")]
pub struct ConfigError(pub String);

impl Config {
    pub fn from_env() -> Result<Self, ConfigError> {
        Self::from_values(std::env::vars())
    }

    pub fn from_values(
        values: impl IntoIterator<Item = (String, String)>,
    ) -> Result<Self, ConfigError> {
        let values: BTreeMap<_, _> = values.into_iter().collect();
        let get = |key: &str| values.get(key).filter(|value| !value.is_empty()).cloned();
        let value = |key: &str, fallback: &str| get(key).unwrap_or_else(|| fallback.to_owned());
        let secret = |key: &str| get(key).map(Secret);
        let list = |key: &str| -> Vec<String> {
            get(key)
                .unwrap_or_default()
                .split(',')
                .map(str::trim)
                .filter(|entry| !entry.is_empty())
                .map(str::to_owned)
                .collect()
        };
        let environment = match get("APP_ENV")
            .ok_or_else(|| ConfigError("APP_ENV is required".into()))?
            .as_str()
        {
            "dev" => Environment::Dev,
            "staging" => Environment::Staging,
            "prod" => Environment::Prod,
            _ => return Err(ConfigError("APP_ENV must be dev, staging, or prod".into())),
        };
        let llm_daily_budget_usd = value("LLM_DAILY_BUDGET_USD", "5")
            .parse::<f64>()
            .map_err(|_| ConfigError("LLM_DAILY_BUDGET_USD must be a number".into()))?;
        if !llm_daily_budget_usd.is_finite() || llm_daily_budget_usd < 0.0 {
            return Err(ConfigError(
                "LLM_DAILY_BUDGET_USD must be finite and nonnegative".into(),
            ));
        }
        let email_provider = email::provider(get("EMAIL_PROVIDER"), environment)?;
        let price = |key: &str, default: &str| -> Result<f64, ConfigError> {
            let price = value(key, default)
                .parse::<f64>()
                .map_err(|_| ConfigError(format!("{key} must be a number")))?;
            if !price.is_finite() || !(0.0..=1000.0).contains(&price) {
                return Err(ConfigError(format!("{key} must be between 0 and 1000")));
            }
            Ok(price)
        };
        email::validate(
            environment,
            &email_provider,
            get("EMAIL_WORKER_URL").as_deref(),
            secret("EMAIL_WORKER_SECRET").as_ref(),
        )?;
        let smtp_tls = match value(
            "SMTP_TLS",
            if environment == Environment::Dev {
                "false"
            } else {
                "true"
            },
        )
        .as_str()
        {
            "true" => true,
            "false" => false,
            _ => return Err(ConfigError("SMTP_TLS must be true or false".into())),
        };
        if environment != Environment::Dev && !smtp_tls {
            return Err(ConfigError(
                "SMTP_TLS is required outside development".into(),
            ));
        }
        let sync_internal_url = get("SYNC_INTERNAL_URL");
        let sync_internal_peers = list("SYNC_INTERNAL_PEERS");
        for url in sync_internal_url.iter().chain(sync_internal_peers.iter()) {
            let authority = url.strip_prefix("ws://").ok_or_else(|| {
                ConfigError("Sync internal URLs must use ws:// on the private network".into())
            })?;
            if authority.is_empty()
                || !authority
                    .bytes()
                    .all(|c| c.is_ascii_alphanumeric() || b".-:[]".contains(&c))
                || !authority.contains(':')
            {
                return Err(ConfigError(
                    "Sync internal URLs must have only a host and port".into(),
                ));
            }
        }
        if sync_internal_url
            .as_ref()
            .is_some_and(|url| !sync_internal_peers.contains(url))
            || sync_internal_url.is_none() && !sync_internal_peers.is_empty()
        {
            return Err(ConfigError("SYNC_INTERNAL_PEERS must include SYNC_INTERNAL_URL; set both for multiple replicas".into()));
        }
        if get("LLM_FALLBACK_MODELS").is_some() {
            return Err(ConfigError(
                "Replace LLM_FALLBACK_MODELS with the GENERATE, TRANSLATE, and HINT fields".into(),
            ));
        }
        let config = Self {
            trusted_proxy_cidrs: list("TRUSTED_PROXY_CIDRS")
                .iter()
                .map(|value| {
                    value.parse().map_err(|_| {
                        ConfigError("TRUSTED_PROXY_CIDRS contains an invalid network".into())
                    })
                })
                .collect::<Result<_, _>>()?,
            key_rotation: b2::rotations(&values)?,
            unsubscribe_keys: notices::parse(
                get("UNSUBSCRIBE_CURRENT_KEY_ID"),
                get("UNSUBSCRIBE_KEYRING"),
            )?,
            jev_api_key: secret("JEV_API_KEY"),
            llm_allow_http_hosts: b2::http_hosts(list("LLM_ALLOW_HTTP_HOSTS"))?,
            llm_budget_slices: b2::slices(
                &value("LLM_BUDGET_SLICES", "daily=2.00,jev=0.25"),
                llm_daily_budget_usd,
            )?,
            environment,
            bind: value("API_BIND", "0.0.0.0:8080"),
            metrics_bind: get("METRICS_BIND")
                .map(|bind| {
                    bind.parse::<std::net::SocketAddr>()
                        .map(|_| bind)
                        .map_err(|_| {
                            ConfigError("METRICS_BIND must be an IP address and port".into())
                        })
                })
                .transpose()?,
            sync_internal_url,
            sync_internal_peers,
            public_site_url: value("PUBLIC_SITE_URL", "http://localhost:4321"),
            public_api_url: value("PUBLIC_API_URL", "http://localhost:8080"),
            database_url: secret("DATABASE_URL"),
            redis_url: secret("REDIS_URL"),
            r2_endpoint: get("R2_ENDPOINT"),
            r2_access_key_id: secret("R2_ACCESS_KEY_ID"),
            r2_secret_access_key: secret("R2_SECRET_ACCESS_KEY"),
            r2_public_bucket: value("R2_PUBLIC_BUCKET", "cogore-public"),
            r2_private_bucket: value("R2_PRIVATE_BUCKET", "cogore-private"),
            session_pepper: secret("SESSION_PEPPER"),
            email_code_pepper: secret("EMAIL_CODE_PEPPER"),
            totp_enc_key: secret("TOTP_ENC_KEY"),
            doc_token_key: secret("DOC_TOKEN_KEY"),
            discord_bot_token: secret("DISCORD_BOT_TOKEN"),
            discord_client_secret: secret("DISCORD_CLIENT_SECRET"),
            telegram_bot_token: secret("TELEGRAM_BOT_TOKEN"),
            telegram_webhook_secret: secret("TELEGRAM_WEBHOOK_SECRET"),
            micaforge_ingest_key: secret("MICAFORGE_INGEST_KEY"),
            github_client_id: get("GITHUB_CLIENT_ID"),
            github_client_secret: secret("GITHUB_CLIENT_SECRET"),
            webauthn_rp_id: value("WEBAUTHN_RP_ID", "localhost"),
            webauthn_rp_origin: value("WEBAUTHN_RP_ORIGIN", "http://localhost:4321"),
            email_provider,
            email_worker_url: get("EMAIL_WORKER_URL"),
            email_worker_secret: secret("EMAIL_WORKER_SECRET"),
            email_from: value("EMAIL_FROM", "Cogore <play@mail.cogore.com>"),
            smtp_host: value("SMTP_HOST", "127.0.0.1"),
            smtp_port: value("SMTP_PORT", "1025")
                .parse()
                .map_err(|_| ConfigError("SMTP_PORT must be a valid port".into()))?,
            smtp_username: secret("SMTP_USERNAME"),
            smtp_password: secret("SMTP_PASSWORD"),
            smtp_tls,
            turnstile_verify_url: value(
                "TURNSTILE_VERIFY_URL",
                "https://challenges.cloudflare.com/turnstile/v0/siteverify",
            ),
            github_authorize_url: value(
                "GITHUB_AUTHORIZE_URL",
                "https://github.com/login/oauth/authorize",
            ),
            github_token_url: value(
                "GITHUB_TOKEN_URL",
                "https://github.com/login/oauth/access_token",
            ),
            github_api_url: value("GITHUB_API_URL", "https://api.github.com"),
            redis_namespace: value("REDIS_NAMESPACE", "cogore"),
            content_pack_path: get("CONTENT_PACK_PATH"),
            web_dist_path: get("WEB_DIST_PATH"),
            daily_source_path: get("DAILY_SOURCE_PATH"),
            turnstile_secret: secret("TURNSTILE_SECRET"),
            openrouter_api_key: secret("OPENROUTER_API_KEY"),
            openrouter_base_url: value("OPENROUTER_BASE_URL", "https://openrouter.ai/api/v1"),
            jev_base_url: value("JEV_BASE_URL", "https://openrouter.ai/api/alpha/decisions"),
            jev_model: value("JEV_MODEL", "typesafe/jev-1.13"),
            llm_model_generate: get("LLM_MODEL_GENERATE"),
            llm_model_translate: get("LLM_MODEL_TRANSLATE"),
            llm_model_hint: get("LLM_MODEL_HINT"),
            llm_fallback_models_generate: b2::models(list("LLM_FALLBACK_MODELS_GENERATE"))?,
            llm_fallback_models_translate: b2::models(list("LLM_FALLBACK_MODELS_TRANSLATE"))?,
            llm_fallback_models_hint: b2::models(list("LLM_FALLBACK_MODELS_HINT"))?,
            llm_daily_budget_usd,
            llm_input_price_ceiling: price("LLM_INPUT_PRICE_CEILING", "2")?,
            llm_output_price_ceiling: price("LLM_OUTPUT_PRICE_CEILING", "10")?,
            jev_input_price_ceiling: price("JEV_INPUT_PRICE_CEILING", "0.042")?,
            public_cdn_url: value("PUBLIC_CDN_URL", "https://cdn.cogore.com"),
            glossary_path: get("GLOSSARY_PATH"),
            admin_emails: list("ADMIN_EMAILS").into_iter().map(Secret).collect(),
        };
        b2::validate(&config)?;
        Ok(config)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn configuration_rejects_nonfinite_budget() {
        assert!(Config::from_values([("LLM_DAILY_BUDGET_USD".into(), "NaN".into())]).is_err());
    }

    #[test]
    fn configuration_rejects_unknown_environment() {
        assert!(Config::from_values([("APP_ENV".into(), "production".into())]).is_err());
    }
}
