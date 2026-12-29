//! Typed provider clients with local schema checks and durable cost accounting.
pub mod chat;
pub mod code_review;
pub mod configured;
pub mod content_translation;
pub mod jev;
pub mod ledger;
pub mod pii;
pub mod schema;
mod transport;

pub use chat::{CachedChatRequest, ChatClient, ChatRequest};
pub use jev::{Answer, Decisions, JevClient, Question, Questions};
pub use ledger::{CallTag, Ledger, Slice};
pub use transport::Transport;

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("The provider is not configured.")]
    Config,
    #[error("The daily cost limit was reached.")]
    Budget,
    #[error("The cost record could not be saved.")]
    Storage,
    #[error("The request is not valid.")]
    Request,
    #[error("The task schema is not valid.")]
    Schema,
    #[error("The provider request exceeds 512 KiB.")]
    RequestSize,
    #[error("The provider response is not valid.")]
    Response,
    #[error("The provider returned HTTP {0}.")]
    Provider(u16),
    #[error("The provider has too many requests in flight.")]
    InFlightBudget,
    #[error("The provider retry delay requires a job retry.")]
    RetryLater(u64),
    #[error("The provider request failed.")]
    Network,
}
impl Error {
    pub fn is_transient(&self) -> bool {
        matches!(
            self,
            Self::Network
                | Self::InFlightBudget
                | Self::RetryLater(_)
                | Self::Provider(429 | 500..=599)
        )
    }
    pub fn retry_after_seconds(&self) -> u64 {
        if let Self::RetryLater(seconds) = self {
            *seconds
        } else {
            0
        }
    }
}

/// Providers use both naming schemes. Cost is in US dollars.
#[derive(Clone, Debug, serde::Serialize, serde::Deserialize)]
pub struct Usage {
    #[serde(alias = "prompt_tokens")]
    pub input_tokens: u64,
    #[serde(alias = "completion_tokens")]
    pub output_tokens: u64,
    #[serde(default)]
    pub cost: Option<f64>,
}
impl Usage {
    pub fn resolved(mut self, prices: chat::TokenPrices) -> Result<Self, Error> {
        if self.input_tokens > 10_000_000 || self.output_tokens > 1_000_000 {
            return Err(Error::Response);
        }
        if self.cost.is_none() {
            self.cost = Some(
                (self.input_tokens as f64 * prices.input
                    + self.output_tokens as f64 * prices.output)
                    / 1_000_000.,
            )
        }
        self.micro_usd()?;
        Ok(self)
    }
    pub fn micro_usd(&self) -> Result<i64, Error> {
        let cost = self.cost.ok_or(Error::Response)?;
        if !cost.is_finite()
            || !(0.0..=100.0).contains(&cost)
            || self.input_tokens > 10_000_000
            || self.output_tokens > 1_000_000
        {
            return Err(Error::Response);
        }
        Ok((cost * 1_000_000.).ceil() as i64)
    }
}
