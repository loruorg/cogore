//! Email delivery settings (docs/deploy.md, section "Email").
//!
//! `cloudflare` sends each message to the Cogore email Worker
//! (`infra/cloudflare/email`), which sends it with Cloudflare Email Service. `smtp` is
//! for local development with Mailpit. Outside development the default is `cloudflare`,
//! and its settings fail closed.

use super::{ConfigError, Environment, Secret};
use base64::{Engine, engine::general_purpose::URL_SAFE_NO_PAD};

pub const PROVIDERS: [&str; 2] = ["cloudflare", "smtp"];

/// The path of the send route on the email Worker.
pub const WORKER_SEND_PATH: &str = "/v1/send";

pub(super) fn provider(
    value: Option<String>,
    environment: Environment,
) -> Result<String, ConfigError> {
    let provider = value.unwrap_or_else(|| {
        if environment == Environment::Dev {
            "smtp".into()
        } else {
            "cloudflare".into()
        }
    });
    if !PROVIDERS.contains(&provider.as_str()) {
        return Err(ConfigError(
            "EMAIL_PROVIDER must be cloudflare or smtp".into(),
        ));
    }
    Ok(provider)
}

/// True for a loopback host. Only development may call the Worker over plain HTTP there.
pub fn local_host(url: &url::Url) -> bool {
    matches!(url.host_str(), Some("localhost" | "127.0.0.1" | "[::1]"))
}

/// Checks the email Worker origin. It is an origin only: the sender adds the path.
pub fn worker_url(value: &str, environment: Environment) -> Result<url::Url, ConfigError> {
    let bad = || {
        ConfigError(
            "EMAIL_WORKER_URL must be an HTTPS origin without credentials, path, query or fragment"
                .into(),
        )
    };
    if value.len() > 2048 || value.contains(['\r', '\n']) {
        return Err(bad());
    }
    let url = url::Url::parse(value).map_err(|_| bad())?;
    let scheme = url.scheme() == "https"
        || environment == Environment::Dev && url.scheme() == "http" && local_host(&url);
    if !scheme
        || url.host_str().is_none()
        || !url.username().is_empty()
        || url.password().is_some()
        || url.path() != "/"
        || url.query().is_some()
        || url.fragment().is_some()
    {
        return Err(bad());
    }
    Ok(url)
}

/// The shared HMAC secret. The Worker needs at least 43 base64url characters. Outside
/// development it must also be at least 32 random bytes and not a sample value.
fn worker_secret(secret: &Secret, environment: Environment) -> Result<(), ConfigError> {
    let value = secret.expose();
    let alphabet = value
        .bytes()
        .all(|byte| byte.is_ascii_alphanumeric() || byte == b'-' || byte == b'_');
    if !(43..=512).contains(&value.len()) || !alphabet {
        return Err(ConfigError(
            "EMAIL_WORKER_SECRET must be 43 to 512 base64url characters".into(),
        ));
    }
    if environment == Environment::Dev {
        return Ok(());
    }
    let strong = URL_SAFE_NO_PAD
        .decode(value)
        .is_ok_and(|bytes| bytes.len() >= 32 && bytes.iter().any(|byte| *byte != bytes[0]))
        && !value.to_ascii_lowercase().contains("development");
    if !strong {
        return Err(ConfigError(
            "EMAIL_WORKER_SECRET must be at least 32 random bytes in base64url".into(),
        ));
    }
    Ok(())
}

pub(super) fn validate(
    environment: Environment,
    provider: &str,
    url: Option<&str>,
    secret: Option<&Secret>,
) -> Result<(), ConfigError> {
    if provider != "cloudflare" {
        return Ok(());
    }
    worker_url(
        url.ok_or_else(|| {
            ConfigError("EMAIL_WORKER_URL is required with EMAIL_PROVIDER=cloudflare".into())
        })?,
        environment,
    )?;
    worker_secret(
        secret.ok_or_else(|| {
            ConfigError("EMAIL_WORKER_SECRET is required with EMAIL_PROVIDER=cloudflare".into())
        })?,
        environment,
    )
}

#[cfg(test)]
mod tests {
    use super::super::Config;
    use super::*;
    use std::collections::BTreeMap;

    const SECRET: &str = "w8Kx2Qn5Vb7Zr1Tc4Yh6Jm9Pd3Sf0Lg-Ea_Ub2Nq8Ro";

    fn production() -> BTreeMap<String, String> {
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
            ("PUBLIC_CDN_URL".into(), "https://cdn.cogore.com".into()),
            (
                "EMAIL_WORKER_URL".into(),
                "https://mailer.cogore.com".into(),
            ),
            ("EMAIL_WORKER_SECRET".into(), SECRET.into()),
        ]);
        for name in [
            "SESSION_PEPPER",
            "EMAIL_CODE_PEPPER",
            "TOTP_ENC_KEY",
            "DOC_TOKEN_KEY",
        ] {
            values.insert(name.into(), URL_SAFE_NO_PAD.encode([5; 32]));
        }
        values
    }

    fn error(values: BTreeMap<String, String>) -> String {
        Config::from_values(values)
            .err()
            .map(|e| e.0)
            .unwrap_or_default()
    }

    #[test]
    fn production_defaults_to_the_email_worker_and_fails_closed() {
        let config = Config::from_values(production()).unwrap();
        assert_eq!(config.email_provider, "cloudflare");
        assert_eq!(
            config.email_worker_url.as_deref(),
            Some("https://mailer.cogore.com")
        );
        for name in ["EMAIL_WORKER_URL", "EMAIL_WORKER_SECRET"] {
            let mut missing = production();
            missing.remove(name);
            assert!(error(missing).contains(name), "{name}");
        }
        for url in [
            "http://mailer.cogore.com",
            "http://localhost:8787",
            "https://key:secret@mailer.cogore.com",
            "https://mailer.cogore.com/v1/send",
            "https://mailer.cogore.com/?a=1",
            "https://mailer.cogore.com/#x",
            "https://mailer.cogore.com/\r\nx",
            "mailer.cogore.com",
        ] {
            let mut wrong = production();
            wrong.insert("EMAIL_WORKER_URL".into(), url.into());
            assert!(error(wrong).contains("EMAIL_WORKER_URL"), "{url}");
        }
        let short = URL_SAFE_NO_PAD.encode([7; 31]);
        let repeated = URL_SAFE_NO_PAD.encode([7; 32]);
        let sample = format!("development{}", &SECRET[11..]);
        for secret in [
            "short",
            short.as_str(),
            repeated.as_str(),
            sample.as_str(),
            "+w8Kx2Qn5Vb7Zr1Tc4Yh6Jm9Pd3Sf0Lg/Ea=Ub2Nq8R",
        ] {
            let mut weak = production();
            weak.insert("EMAIL_WORKER_SECRET".into(), secret.into());
            assert!(error(weak).contains("EMAIL_WORKER_SECRET"), "{secret}");
        }
    }

    #[test]
    fn only_the_worker_and_smtp_are_providers() {
        for provider in ["resend", "postmark", "ses", "Cloudflare", "sendgrid"] {
            let mut values = production();
            values.insert("EMAIL_PROVIDER".into(), provider.into());
            assert!(error(values).contains("EMAIL_PROVIDER"), "{provider}");
        }
        // SMTP outside development still needs TLS, and then needs no Worker setting.
        let mut smtp = production();
        smtp.insert("EMAIL_PROVIDER".into(), "smtp".into());
        smtp.remove("EMAIL_WORKER_URL");
        smtp.remove("EMAIL_WORKER_SECRET");
        assert!(Config::from_values(smtp.clone()).is_ok());
        smtp.insert("SMTP_TLS".into(), "false".into());
        assert!(Config::from_values(smtp).is_err());
    }

    #[test]
    fn development_keeps_smtp_and_allows_a_local_worker() {
        let dev = |pairs: &[(&str, &str)]| {
            Config::from_values(
                [("APP_ENV", "dev")]
                    .iter()
                    .chain(pairs)
                    .map(|(k, v)| (k.to_string(), v.to_string())),
            )
        };
        assert_eq!(dev(&[]).unwrap().email_provider, "smtp");
        let local = dev(&[
            ("EMAIL_PROVIDER", "cloudflare"),
            ("EMAIL_WORKER_URL", "http://127.0.0.1:8787"),
            ("EMAIL_WORKER_SECRET", &"d".repeat(43)),
        ]);
        assert!(local.is_ok());
        for pairs in [
            &[
                ("EMAIL_PROVIDER", "cloudflare"),
                ("EMAIL_WORKER_URL", "http://127.0.0.1:8787"),
            ][..],
            &[
                ("EMAIL_PROVIDER", "cloudflare"),
                ("EMAIL_WORKER_URL", "http://mailer.example"),
                ("EMAIL_WORKER_SECRET", SECRET),
            ][..],
            &[
                ("EMAIL_PROVIDER", "cloudflare"),
                ("EMAIL_WORKER_URL", "http://localhost:8787"),
                ("EMAIL_WORKER_SECRET", "too-short"),
            ][..],
        ] {
            assert!(dev(pairs).is_err());
        }
    }
}
