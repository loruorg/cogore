pub mod crypto;
pub mod email;
pub mod email_cloudflare;
pub mod notice_delivery;
pub mod notices;
pub mod security;
pub mod service;
pub mod unsubscribe;

pub use service::{AuthService, AuthSession, EmailPurpose, RequestMeta, SignIn};

#[derive(Debug, thiserror::Error)]
pub enum AuthError {
    #[error("The code or token is invalid or expired.")]
    Invalid,
    #[error("Sign in to continue.")]
    Required,
    #[error("A fresh sign-in proof is required.")]
    StepUp,
    #[error("The request limit was reached.")]
    RateLimited,
    #[error("The bot check failed.")]
    BotCheck,
    #[error("The email address is invalid.")]
    EmailInvalid,
    #[error("The account service is not configured.")]
    NotConfigured,
    #[error("The account service is not available.")]
    Unavailable,
    #[error("The account service cannot complete this request.")]
    Internal,
    /// A new account needs the confirmation "I am 16 or older".
    #[error("Confirm that you are 16 or older to make an account.")]
    AgeRequired,
}

impl From<sqlx::Error> for AuthError {
    fn from(_: sqlx::Error) -> Self {
        Self::Unavailable
    }
}

impl From<redis::RedisError> for AuthError {
    fn from(_: redis::RedisError) -> Self {
        Self::Unavailable
    }
}

/// Keeps the time of the answer "I am 16 or older" for a new account. No birth
/// date. The row goes with the account.
pub(crate) async fn record_age(
    tx: &mut sqlx::PgConnection,
    user: uuid::Uuid,
    at: time::OffsetDateTime,
) -> Result<(), sqlx::Error> {
    sqlx::query("INSERT INTO age_confirmations(user_id,confirmed_at) VALUES($1,$2)")
        .bind(user)
        .bind(at)
        .execute(tx)
        .await?;
    Ok(())
}

pub mod account;
pub mod github;
pub mod recovery;

pub mod passkey;
