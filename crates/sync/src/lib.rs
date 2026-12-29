//! Durable, validated Yjs documents. The API owns WebSocket transport.
pub mod affinity;
pub mod document;
pub mod duel;
pub mod flush;
pub mod presence;
pub mod room;
pub mod room_notifications;
pub mod service;
pub mod token;
pub mod validate;

pub const MAX_UPDATE_BYTES: usize = 256 * 1024;
pub const MAX_DOCUMENT_BYTES: usize = 2 * 1024 * 1024;

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("The document owner changed. Reconnect to continue.")]
    Ownership,
    #[error("The update needs earlier document data.")]
    Causal,
    #[error("The document connection limit was reached.")]
    Busy,
    #[error("The document data is invalid.")]
    Invalid,
    #[error("The document limit was reached.")]
    Limit,
    #[error("The document is not available.")]
    Missing,
    #[error("The document token is invalid.")]
    Permission,
    #[error("Document storage is not available.")]
    Storage,
}
