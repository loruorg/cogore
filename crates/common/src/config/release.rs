//! The release lock. One release image holds the programs, the built site and the
//! content packs. `tools/release-build.mjs` writes `release.json` into the site.
//! Outside development the API and worker refuse a mix of versions.

use super::{Config, ConfigError, Environment};
use serde::Deserialize;
use std::path::Path;

/// The Git revision that the release image sets in `COGORE_REVISION`, or `unknown`.
pub fn build_revision() -> &'static str {
    static REVISION: std::sync::LazyLock<String> = std::sync::LazyLock::new(|| {
        normal_revision(std::env::var("COGORE_REVISION").ok().as_deref())
    });
    &REVISION
}

fn normal_revision(value: Option<&str>) -> String {
    value
        .filter(|value| {
            (7..=40).contains(&value.len()) && value.bytes().all(|byte| byte.is_ascii_hexdigit())
        })
        .map(str::to_ascii_lowercase)
        .unwrap_or_else(|| "unknown".into())
}

#[derive(Clone, Debug, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct SiteRelease {
    pub schema: u8,
    pub version: String,
    pub revision: String,
    pub content_version: String,
    pub site_url: String,
    pub api_url: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Manifest {
    content_version: String,
}

fn read<T: for<'de> Deserialize<'de>>(path: &Path, name: &str) -> Result<T, ConfigError> {
    let bytes = std::fs::read(path)
        .map_err(|_| ConfigError(format!("{name} cannot be read: {}", path.display())))?;
    if bytes.len() > 1024 * 1024 {
        return Err(ConfigError(format!("{name} is too large")));
    }
    serde_json::from_slice(&bytes).map_err(|_| ConfigError(format!("{name} is not valid")))
}

/// Checks that the site files, the content packs and this program are one release.
/// Development only logs a mismatch. Staging and production fail closed.
pub fn check_release_lock(
    config: &Config,
    revision: &str,
) -> Result<Option<SiteRelease>, ConfigError> {
    let strict = config.environment != Environment::Dev;
    let result = lock(config, revision);
    match result {
        Err(error) if !strict => {
            eprintln!("Release lock warning: {}", error.0);
            Ok(None)
        }
        other => other,
    }
}

fn lock(config: &Config, revision: &str) -> Result<Option<SiteRelease>, ConfigError> {
    let Some(dist) = config.web_dist_path.as_deref() else {
        if config.environment == Environment::Dev {
            return Ok(None);
        }
        return Err(ConfigError(
            "WEB_DIST_PATH is required outside development".into(),
        ));
    };
    let release: SiteRelease = read(&Path::new(dist).join("release.json"), "release.json")?;
    if release.schema != 1 {
        return Err(ConfigError("release.json has an unknown schema".into()));
    }
    if revision != "unknown" && release.revision != revision {
        return Err(ConfigError(format!(
            "The site files are from revision {}, but this program is from {revision}",
            release.revision
        )));
    }
    let site = |value: &str| value.trim_end_matches('/').to_owned();
    if site(&release.site_url) != site(&config.public_site_url)
        || site(&release.api_url) != site(&config.public_api_url)
    {
        return Err(ConfigError(
            "The site files were built for other site or API URLs".into(),
        ));
    }
    if let Some(path) = config.content_pack_path.as_deref() {
        let manifest: Manifest = read(Path::new(path), "CONTENT_PACK_PATH")?;
        if manifest.content_version != release.content_version {
            return Err(ConfigError(format!(
                "Content {} does not match the site content {}",
                manifest.content_version, release.content_version
            )));
        }
    } else if config.environment != Environment::Dev {
        return Err(ConfigError(
            "CONTENT_PACK_PATH is required outside development".into(),
        ));
    }
    Ok(Some(release))
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Fixture(std::path::PathBuf);
    impl Drop for Fixture {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }

    fn fixture(release: serde_json::Value, content: &str) -> Fixture {
        // Tests run in parallel and the clock can repeat, so a counter keeps each folder apart.
        static NEXT: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
        let root = std::env::temp_dir().join(format!(
            "cogore-release-lock-{}-{}-{}",
            std::process::id(),
            NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        std::fs::create_dir_all(root.join("packs")).unwrap();
        std::fs::write(root.join("release.json"), release.to_string()).unwrap();
        std::fs::write(
            root.join("packs/manifest.json"),
            serde_json::json!({ "schema": 1, "contentVersion": content }).to_string(),
        )
        .unwrap();
        Fixture(root)
    }

    fn config(environment: Environment, root: &Path) -> Config {
        let mut config = Config::from_values([("APP_ENV".into(), "dev".into())]).unwrap();
        config.environment = environment;
        config.public_site_url = "https://cogore.com".into();
        config.public_api_url = "https://api.cogore.com".into();
        config.web_dist_path = Some(root.display().to_string());
        config.content_pack_path = Some(root.join("packs/manifest.json").display().to_string());
        config
    }

    fn release(revision: &str, content: &str) -> serde_json::Value {
        serde_json::json!({
            "schema": 1, "version": "0.1.0", "revision": revision, "contentVersion": content,
            "siteUrl": "https://cogore.com", "apiUrl": "https://api.cogore.com",
            "environment": "prod"
        })
    }

    #[test]
    fn a_matching_release_passes() {
        let site = fixture(
            release("abcdef1", "dev-1111111111111111"),
            "dev-1111111111111111",
        );
        let checked = check_release_lock(&config(Environment::Prod, &site.0), "abcdef1")
            .unwrap()
            .unwrap();
        assert_eq!(checked.content_version, "dev-1111111111111111");
    }

    #[test]
    fn production_rejects_mixed_versions() {
        let site = fixture(
            release("abcdef1", "dev-1111111111111111"),
            "dev-2222222222222222",
        );
        assert!(check_release_lock(&config(Environment::Prod, &site.0), "abcdef1").is_err());
        let site = fixture(
            release("abcdef1", "dev-1111111111111111"),
            "dev-1111111111111111",
        );
        assert!(check_release_lock(&config(Environment::Prod, &site.0), "1234567").is_err());
        let mut other = config(Environment::Staging, &site.0);
        other.public_api_url = "https://staging-api.cogore.com".into();
        assert!(check_release_lock(&other, "abcdef1").is_err());
        let mut missing = config(Environment::Prod, &site.0);
        missing.web_dist_path = None;
        assert!(check_release_lock(&missing, "abcdef1").is_err());
    }

    #[test]
    fn development_only_warns() {
        let site = fixture(
            release("abcdef1", "dev-1111111111111111"),
            "dev-2222222222222222",
        );
        assert!(
            check_release_lock(&config(Environment::Dev, &site.0), "abcdef1")
                .unwrap()
                .is_none()
        );
    }

    #[test]
    fn revisions_are_normalized() {
        assert_eq!(normal_revision(Some("ABCDEF1")), "abcdef1");
        assert_eq!(normal_revision(Some("abc")), "unknown");
        assert_eq!(normal_revision(Some("not-a-sha")), "unknown");
        assert_eq!(normal_revision(None), "unknown");
    }
}
