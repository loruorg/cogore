use crate::config::{Config, Environment};
use object_store::aws::{AmazonS3, AmazonS3Builder};

pub fn private(config: &Config) -> Result<Option<AmazonS3>, object_store::Error> {
    bucket(config, &config.r2_private_bucket)
}
pub fn public(config: &Config) -> Result<Option<AmazonS3>, object_store::Error> {
    bucket(config, &config.r2_public_bucket)
}
fn bucket(config: &Config, name: &str) -> Result<Option<AmazonS3>, object_store::Error> {
    let (Some(endpoint), Some(access), Some(secret)) = (
        &config.r2_endpoint,
        &config.r2_access_key_id,
        &config.r2_secret_access_key,
    ) else {
        return Ok(None);
    };
    AmazonS3Builder::new()
        .with_endpoint(endpoint)
        .with_region("auto")
        .with_bucket_name(name)
        .with_access_key_id(access.expose())
        .with_secret_access_key(secret.expose())
        .with_allow_http(config.environment == Environment::Dev)
        .build()
        .map(Some)
}
