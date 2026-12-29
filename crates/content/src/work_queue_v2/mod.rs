//! Closed source contracts for the graph-based named-job model.
//!
//! Call `parse_json` on original bytes. `serde_json::from_value` cannot recover
//! duplicate fields or fractional tokens rounded by an earlier generic parser.
//! This module keeps the V1 source and execution contracts unchanged.
mod fault;
mod graph;
mod source;

pub use crate::work_queue::{
    WorkQueueAction, WorkQueueBindings as WorkQueueBindingsV2, WorkQueueError, WorkQueueExpected,
    WorkQueueId, WorkQueueKind, WorkQueueOperation, WorkQueueRange,
};
pub use graph::*;
pub use source::*;

use crate::path::codec::decode_lab_integer_json;
use serde::de::DeserializeOwned;

pub const MAX_WORK_QUEUE_V2_PARTS: usize = 24;
pub const MAX_WORK_QUEUE_V2_LINKS: usize = 64;
pub const MAX_WORK_QUEUE_V2_JOBS: usize = 256;
pub const MAX_WORK_QUEUE_V2_OPERATIONS: usize = 4096;
pub const MAX_WORK_QUEUE_V2_EVENTS: usize = 8192;
pub const MAX_WORK_QUEUE_V2_ROUND: u8 = 32;
pub const MAX_WORK_QUEUE_V2_ROUTE_HOPS: u8 = 8;

pub(crate) type Result<T> = std::result::Result<T, WorkQueueError>;
pub(crate) fn error(path: impl Into<String>, message: impl Into<String>) -> WorkQueueError {
    WorkQueueError {
        path: path.into(),
        message: message.into(),
    }
}
pub(crate) fn decode<T: DeserializeOwned>(raw: &[u8]) -> Result<T> {
    decode_lab_integer_json(raw, MAX_WORK_QUEUE_V2_OPERATIONS)
        .map_err(|e| error("workQueueV2", e.message))
}
