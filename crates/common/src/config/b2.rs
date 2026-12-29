use super::{Config, ConfigError, Environment, Secret};
use base64::{Engine, engine::general_purpose::URL_SAFE_NO_PAD};
use std::collections::{BTreeMap, BTreeSet};
#[derive(Clone)]
pub struct KeyRotation {
    pub current_id: u8,
    pub previous_id: Option<u8>,
    pub previous: Option<Secret>,
}
#[derive(Clone, Debug)]
pub struct BudgetSlices {
    pub daily_micro_usd: i64,
    pub jev_micro_usd: i64,
}
pub(super) fn slices(value: &str, cap: f64) -> Result<BudgetSlices, ConfigError> {
    let mut result = BTreeMap::new();
    for part in value.split(',').filter(|s| !s.trim().is_empty()) {
        let (key, value) = part
            .trim()
            .split_once('=')
            .ok_or_else(|| ConfigError("LLM_BUDGET_SLICES needs purpose=amount pairs".into()))?;
        if !["daily", "jev"].contains(&key) || result.contains_key(key) {
            return Err(ConfigError(
                "LLM_BUDGET_SLICES has an unknown or repeated purpose".into(),
            ));
        }
        let number = value
            .parse::<f64>()
            .map_err(|_| ConfigError("LLM_BUDGET_SLICES has an invalid amount".into()))?;
        if !number.is_finite() || !(0.0..=10_000.0).contains(&number) {
            return Err(ConfigError(
                "LLM_BUDGET_SLICES amounts must be finite and nonnegative".into(),
            ));
        }
        result.insert(key, (number * 1_000_000.).round() as i64);
    }
    let daily_micro_usd = *result.get("daily").unwrap_or(&0);
    let jev_micro_usd = *result.get("jev").unwrap_or(&0);
    if daily_micro_usd + jev_micro_usd > (cap * 1_000_000.).floor() as i64 {
        return Err(ConfigError(
            "LLM_BUDGET_SLICES exceeds LLM_DAILY_BUDGET_USD".into(),
        ));
    }
    Ok(BudgetSlices {
        daily_micro_usd,
        jev_micro_usd,
    })
}
pub(super) fn models(values: Vec<String>) -> Result<Vec<String>, ConfigError> {
    let mut seen = BTreeSet::new();
    if values
        .iter()
        .any(|v| v.len() > 200 || v.chars().any(char::is_whitespace) || !seen.insert(v))
    {
        return Err(ConfigError(
            "Fallback model IDs must be distinct and have no whitespace".into(),
        ));
    }
    Ok(values)
}
pub(super) fn http_hosts(values: Vec<String>) -> Result<Vec<String>, ConfigError> {
    let mut hosts = BTreeSet::new();
    for value in values {
        let host = value.to_ascii_lowercase();
        if host.is_empty()
            || !host
                .bytes()
                .all(|c| c.is_ascii_alphanumeric() || b".-".contains(&c))
            || host.starts_with('.')
            || host.ends_with('.')
        {
            return Err(ConfigError(
                "LLM_ALLOW_HTTP_HOSTS requires exact host names".into(),
            ));
        }
        hosts.insert(host);
    }
    Ok(hosts.into_iter().collect())
}
pub(super) fn rotations(
    values: &BTreeMap<String, String>,
) -> Result<BTreeMap<String, KeyRotation>, ConfigError> {
    let mut rings = BTreeMap::new();
    for key in [
        "SESSION_PEPPER",
        "EMAIL_CODE_PEPPER",
        "TOTP_ENC_KEY",
        "DOC_TOKEN_KEY",
    ] {
        let parse = |name: &str| -> Result<Option<u8>, ConfigError> {
            values
                .get(name)
                .filter(|s| !s.is_empty())
                .map(|v| {
                    v.parse()
                        .map_err(|_| ConfigError(format!("{name} must be a one-byte key ID")))
                })
                .transpose()
        };
        let current_id = parse(&format!("{key}_KEY_ID"))?.unwrap_or(1);
        let previous_id = parse(&format!("{key}_PREVIOUS_KEY_ID"))?;
        let previous = values
            .get(&format!("{key}_PREVIOUS"))
            .filter(|v| !v.is_empty())
            .cloned()
            .map(Secret);
        if previous.is_some() != previous_id.is_some() || previous_id == Some(current_id) {
            return Err(ConfigError(format!(
                "{key}_PREVIOUS needs a distinct PREVIOUS_KEY_ID"
            )));
        }
        rings.insert(
            key.into(),
            KeyRotation {
                current_id,
                previous_id,
                previous,
            },
        );
    }
    Ok(rings)
}
fn key(name: &str, value: Option<&Secret>) -> Result<(), ConfigError> {
    let bytes = value
        .and_then(|s| URL_SAFE_NO_PAD.decode(s.expose()).ok())
        .ok_or_else(|| ConfigError(format!("{name} must be 32 random bytes in base64url")))?;
    if bytes.len() != 32
        || bytes.iter().all(|b| *b == 0)
        || value.is_some_and(|v| v.expose().to_ascii_lowercase().contains("development"))
    {
        return Err(ConfigError(format!(
            "{name} must be 32 nonzero random bytes in base64url"
        )));
    }
    Ok(())
}
fn bucket(name: &str, value: &str) -> Result<(), ConfigError> {
    let valid = (3..=63).contains(&value.len())
        && value
            .bytes()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == b'-')
        && !value.starts_with('-')
        && !value.ends_with('-');
    if valid {
        Ok(())
    } else {
        Err(ConfigError(format!("{name} must be a bucket name")))
    }
}
/// Object storage and the CDN fail closed outside development (P1-7).
fn storage(config: &Config) -> Result<(), ConfigError> {
    let endpoint = config
        .r2_endpoint
        .as_deref()
        .ok_or_else(|| ConfigError("R2_ENDPOINT is required outside development".into()))?;
    let endpoint = url::Url::parse(endpoint)
        .map_err(|_| ConfigError("R2_ENDPOINT must be an HTTPS URL".into()))?;
    if endpoint.scheme() != "https"
        || !endpoint.username().is_empty()
        || endpoint.password().is_some()
    {
        return Err(ConfigError(
            "R2_ENDPOINT must be an HTTPS URL without credentials".into(),
        ));
    }
    for (name, present) in [
        ("R2_ACCESS_KEY_ID", config.r2_access_key_id.is_some()),
        (
            "R2_SECRET_ACCESS_KEY",
            config.r2_secret_access_key.is_some(),
        ),
    ] {
        if !present {
            return Err(ConfigError(format!(
                "{name} is required outside development"
            )));
        }
    }
    bucket("R2_PUBLIC_BUCKET", &config.r2_public_bucket)?;
    bucket("R2_PRIVATE_BUCKET", &config.r2_private_bucket)?;
    if config.r2_public_bucket == config.r2_private_bucket {
        return Err(ConfigError(
            "R2_PUBLIC_BUCKET and R2_PRIVATE_BUCKET must differ".into(),
        ));
    }
    let cdn = url::Url::parse(&config.public_cdn_url)
        .map_err(|_| ConfigError("PUBLIC_CDN_URL must be an HTTPS URL".into()))?;
    if cdn.scheme() != "https"
        || cdn.host_str().is_none()
        || !cdn.username().is_empty()
        || cdn.password().is_some()
        || cdn.query().is_some()
        || cdn.fragment().is_some()
    {
        return Err(ConfigError(
            "PUBLIC_CDN_URL must be an HTTPS URL without credentials, query or fragment".into(),
        ));
    }
    Ok(())
}
impl Config {
    /// GitHub sign-in is on only when both OAuth values are set.
    pub fn github_enabled(&self) -> bool {
        self.github_client_id.is_some() && self.github_client_secret.is_some()
    }
}
/// GitHub sign-in is optional. Set both values to turn it on, or neither to
/// turn it off. One value alone is a configuration error in every environment.
fn github(config: &Config) -> Result<(), ConfigError> {
    match (
        config.github_client_id.is_some(),
        config.github_client_secret.is_some(),
    ) {
        (true, false) => Err(ConfigError(
            "GITHUB_CLIENT_SECRET is required when GITHUB_CLIENT_ID is set".into(),
        )),
        (false, true) => Err(ConfigError(
            "GITHUB_CLIENT_ID is required when GITHUB_CLIENT_SECRET is set".into(),
        )),
        _ => Ok(()),
    }
}
pub(super) fn validate(config: &Config) -> Result<(), ConfigError> {
    github(config)?;
    if config.environment == Environment::Dev {
        return Ok(());
    }
    for (name, value) in [
        ("SESSION_PEPPER", config.session_pepper.as_ref()),
        ("EMAIL_CODE_PEPPER", config.email_code_pepper.as_ref()),
        ("TOTP_ENC_KEY", config.totp_enc_key.as_ref()),
        ("DOC_TOKEN_KEY", config.doc_token_key.as_ref()),
    ] {
        key(name, value)?;
        if let Some(previous) = config.key_rotation[name].previous.as_ref() {
            key(&format!("{name}_PREVIOUS"), Some(previous))?
        }
    }
    for (name, value) in [
        ("PUBLIC_SITE_URL", config.public_site_url.as_str()),
        ("PUBLIC_API_URL", &config.public_api_url),
        ("WEBAUTHN_RP_ORIGIN", &config.webauthn_rp_origin),
        ("TURNSTILE_VERIFY_URL", &config.turnstile_verify_url),
        ("GITHUB_AUTHORIZE_URL", &config.github_authorize_url),
        ("GITHUB_TOKEN_URL", &config.github_token_url),
        ("GITHUB_API_URL", &config.github_api_url),
    ] {
        let url = url::Url::parse(value)
            .map_err(|_| ConfigError(format!("{name} must be an HTTPS URL")))?;
        if url.scheme() != "https"
            || url.host_str().is_none()
            || !url.username().is_empty()
            || url.password().is_some()
        {
            return Err(ConfigError(format!(
                "{name} must be an HTTPS URL without credentials"
            )));
        }
    }
    if config
        .r2_endpoint
        .as_ref()
        .is_some_and(|v| url::Url::parse(v).map_or(true, |u| u.scheme() != "https"))
    {
        return Err(ConfigError(
            "R2_ENDPOINT must use HTTPS outside development".into(),
        ));
    }
    let site = url::Url::parse(&config.public_site_url)
        .map_err(|_| ConfigError("PUBLIC_SITE_URL is invalid".into()))?;
    if site.host_str() != Some(config.webauthn_rp_id.as_str())
        || config.public_site_url.trim_end_matches('/')
            != config.webauthn_rp_origin.trim_end_matches('/')
    {
        return Err(ConfigError(
            "WEBAUTHN_RP_ID and WEBAUTHN_RP_ORIGIN must match the site".into(),
        ));
    }
    storage(config)?;
    if config.turnstile_secret.is_none() {
        return Err(ConfigError(
            "TURNSTILE_SECRET is required outside development".into(),
        ));
    }
    Ok(())
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn explicit_environment_and_structured_values_are_required() {
        assert!(Config::from_values([]).is_err());
        assert!(Config::from_values([("APP_ENV".into(), "dev".into())]).is_ok());
        for (name, value) in [
            ("TRUSTED_PROXY_CIDRS", "bad"),
            ("LLM_ALLOW_HTTP_HOSTS", "*.example.test"),
            ("LLM_BUDGET_SLICES", "daily=4,jev=2"),
            ("LLM_BUDGET_SLICES", "daily=1,daily=1"),
            ("LLM_FALLBACK_MODELS", "legacy"),
            ("DOC_TOKEN_KEY_PREVIOUS", "anything"),
        ] {
            assert!(
                Config::from_values([
                    ("APP_ENV".into(), "dev".into()),
                    (name.into(), value.into())
                ])
                .is_err(),
                "{name}"
            )
        }
    }
    #[test]
    fn production_rejects_dev_values_and_accepts_explicit_keys() {
        let mut values = BTreeMap::from([
            ("APP_ENV".into(), "prod".into()),
            ("PUBLIC_SITE_URL".into(), "https://cogore.com".into()),
            ("PUBLIC_API_URL".into(), "https://api.cogore.com".into()),
            ("WEBAUTHN_RP_ID".into(), "cogore.com".into()),
            ("WEBAUTHN_RP_ORIGIN".into(), "https://cogore.com".into()),
            ("TURNSTILE_SECRET".into(), "fixture".into()),
            ("GITHUB_CLIENT_ID".into(), "fixture".into()),
            ("GITHUB_CLIENT_SECRET".into(), "fixture".into()),
            (
                "R2_ENDPOINT".into(),
                "https://account.r2.cloudflarestorage.com".into(),
            ),
            ("R2_ACCESS_KEY_ID".into(), "fixture".into()),
            ("R2_SECRET_ACCESS_KEY".into(), "fixture".into()),
            ("R2_PUBLIC_BUCKET".into(), "cogore-public".into()),
            ("R2_PRIVATE_BUCKET".into(), "cogore-private".into()),
            ("PUBLIC_CDN_URL".into(), "https://cdn.cogore.com".into()),
            (
                "EMAIL_WORKER_URL".into(),
                "https://mailer.cogore.com".into(),
            ),
            (
                "EMAIL_WORKER_SECRET".into(),
                URL_SAFE_NO_PAD.encode(*b"fixture-only-email-worker-key-32"),
            ),
        ]);
        for name in [
            "SESSION_PEPPER",
            "EMAIL_CODE_PEPPER",
            "TOTP_ENC_KEY",
            "DOC_TOKEN_KEY",
        ] {
            values.insert(name.into(), URL_SAFE_NO_PAD.encode([7; 32]));
        }
        assert!(Config::from_values(values.clone()).is_ok());
        values.insert("TOTP_ENC_KEY".into(), URL_SAFE_NO_PAD.encode([0; 32]));
        assert!(Config::from_values(values).is_err());
    }
    #[test]
    fn github_sign_in_needs_both_values_or_neither() {
        let mut production = BTreeMap::from([
            ("APP_ENV".into(), "prod".into()),
            ("PUBLIC_SITE_URL".into(), "https://cogore.com".into()),
            ("PUBLIC_API_URL".into(), "https://api.cogore.com".into()),
            ("WEBAUTHN_RP_ID".into(), "cogore.com".into()),
            ("WEBAUTHN_RP_ORIGIN".into(), "https://cogore.com".into()),
            ("TURNSTILE_SECRET".into(), "fixture".into()),
            (
                "R2_ENDPOINT".into(),
                "https://account.r2.cloudflarestorage.com".into(),
            ),
            ("R2_ACCESS_KEY_ID".into(), "fixture".into()),
            ("R2_SECRET_ACCESS_KEY".into(), "fixture".into()),
            (
                "EMAIL_WORKER_URL".into(),
                "https://mailer.cogore.com".into(),
            ),
            (
                "EMAIL_WORKER_SECRET".into(),
                URL_SAFE_NO_PAD.encode(*b"fixture-only-email-worker-key-32"),
            ),
        ]);
        for name in [
            "SESSION_PEPPER",
            "EMAIL_CODE_PEPPER",
            "TOTP_ENC_KEY",
            "DOC_TOKEN_KEY",
        ] {
            production.insert(name.into(), URL_SAFE_NO_PAD.encode([3; 32]));
        }
        let development = BTreeMap::from([("APP_ENV".to_owned(), "dev".to_owned())]);
        for base in [production, development] {
            let with = |id: &str, secret: &str| {
                let mut values = base.clone();
                values.insert("GITHUB_CLIENT_ID".into(), id.into());
                values.insert("GITHUB_CLIENT_SECRET".into(), secret.into());
                Config::from_values(values)
            };
            let on = with("fixture-client", "fixture-secret").expect("both values");
            assert!(on.github_enabled());
            let off = with("", "").expect("both empty");
            assert!(!off.github_enabled());
            let unset = Config::from_values(base.clone()).expect("both unset");
            assert!(!unset.github_enabled());
            let error = with("fixture-client", "").err().expect("ID only");
            assert!(error.0.contains("GITHUB_CLIENT_SECRET"), "{}", error.0);
            let error = with("", "fixture-secret").err().expect("secret only");
            assert!(error.0.contains("GITHUB_CLIENT_ID"), "{}", error.0);
        }
    }
    #[test]
    fn production_storage_and_cdn_fail_closed() {
        let mut values = BTreeMap::from([
            ("APP_ENV".into(), "staging".into()),
            (
                "PUBLIC_SITE_URL".into(),
                "https://staging.cogore.com".into(),
            ),
            (
                "PUBLIC_API_URL".into(),
                "https://staging-api.cogore.com".into(),
            ),
            ("WEBAUTHN_RP_ID".into(), "staging.cogore.com".into()),
            (
                "WEBAUTHN_RP_ORIGIN".into(),
                "https://staging.cogore.com".into(),
            ),
            ("TURNSTILE_SECRET".into(), "fixture".into()),
            ("GITHUB_CLIENT_ID".into(), "fixture".into()),
            ("GITHUB_CLIENT_SECRET".into(), "fixture".into()),
            (
                "R2_ENDPOINT".into(),
                "https://account.r2.cloudflarestorage.com".into(),
            ),
            ("R2_ACCESS_KEY_ID".into(), "fixture".into()),
            ("R2_SECRET_ACCESS_KEY".into(), "fixture".into()),
            ("R2_PUBLIC_BUCKET".into(), "cogore-public".into()),
            ("R2_PRIVATE_BUCKET".into(), "cogore-private".into()),
            ("PUBLIC_CDN_URL".into(), "https://cdn.cogore.com".into()),
            (
                "EMAIL_WORKER_URL".into(),
                "https://mailer.cogore.com".into(),
            ),
            (
                "EMAIL_WORKER_SECRET".into(),
                URL_SAFE_NO_PAD.encode(*b"fixture-only-email-worker-key-32"),
            ),
        ]);
        for name in [
            "SESSION_PEPPER",
            "EMAIL_CODE_PEPPER",
            "TOTP_ENC_KEY",
            "DOC_TOKEN_KEY",
        ] {
            values.insert(name.into(), URL_SAFE_NO_PAD.encode([9; 32]));
        }
        assert!(Config::from_values(values.clone()).is_ok());
        for name in ["R2_ENDPOINT", "R2_ACCESS_KEY_ID", "R2_SECRET_ACCESS_KEY"] {
            let mut missing = values.clone();
            missing.remove(name);
            let error = Config::from_values(missing).err().expect(name);
            assert!(error.0.contains(name), "{name}: {}", error.0);
        }
        for (name, value) in [
            ("R2_ENDPOINT", "http://account.r2.cloudflarestorage.com"),
            (
                "R2_ENDPOINT",
                "https://key:secret@account.r2.cloudflarestorage.com",
            ),
            ("PUBLIC_CDN_URL", "http://cdn.cogore.com"),
            ("PUBLIC_CDN_URL", "https://cdn.cogore.com/?a=1"),
            ("PUBLIC_CDN_URL", "cdn.cogore.com"),
            ("R2_PUBLIC_BUCKET", "https://cdn.cogore.com"),
            ("R2_PUBLIC_BUCKET", "Cogore_Public"),
            ("R2_PRIVATE_BUCKET", "cogore-public"),
        ] {
            let mut wrong = values.clone();
            wrong.insert(name.into(), value.into());
            assert!(Config::from_values(wrong).is_err(), "{name}={value}");
        }
        values.insert("APP_ENV".into(), "dev".into());
        values.remove("R2_ENDPOINT");
        values.insert("PUBLIC_CDN_URL".into(), "http://localhost:9000".into());
        assert!(Config::from_values(values).is_ok());
    }
}
