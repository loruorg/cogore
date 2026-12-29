//! Closed V2 wire projection. It is display data, never restored machine state.
use super::{
    machine::WorkQueueMachineV2,
    output::*,
    state::{CloseReason, Closure, NodeState},
};
use crate::SimError;
use cogore_content::work_queue_v2::{WorkQueueActorRoleV2, WorkQueueId, WorkQueueReceiptV2};
use schemars::JsonSchema;
use serde::Serialize;
use std::io::Write;
use ts_rs::TS;

const MAX_BYTES: usize = 32 * 1024 * 1024;
fn invalid(message: impl std::fmt::Display) -> SimError {
    SimError::Invalid(message.to_string())
}
fn id(value: &str) -> Result<WorkQueueId, SimError> {
    WorkQueueId::new(value).map_err(invalid)
}
fn ids(values: &[String], maximum: usize) -> Result<Vec<WorkQueueId>, SimError> {
    if values.len() > maximum {
        return Err(invalid("Queue output array exceeds its bound."));
    }
    values.iter().map(|value| id(value)).collect()
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, JsonSchema, TS)]
#[serde(rename_all = "camelCase")]
pub enum WorkQueueCommandV2 {
    SourceSubmit,
    SourceReserve,
    SourceCallback,
    SourcePause,
    Commit,
    ExpiryIntent,
    TimerDue,
    Submit,
    Reserve,
    Fetch,
    Candidate,
    Prepare,
    Prepared,
    Take,
    Taken,
    Finalize,
    Finalized,
    Cancel,
    Cancelled,
    Reserved,
    CallbackComplete,
    CallbackFail,
    Close,
    Complete,
    Completed,
    Closed,
    Schedule,
    Ready,
    Release,
    Released,
    Append,
    Appended,
    Retain,
    Retained,
}
impl WorkQueueCommandV2 {
    fn parse(value: &str) -> Result<Self, SimError> {
        Ok(match value {
            "sourceSubmit" => Self::SourceSubmit,
            "sourceReserve" => Self::SourceReserve,
            "sourceCallback" => Self::SourceCallback,
            "sourcePause" => Self::SourcePause,
            "commit" => Self::Commit,
            "expiryIntent" => Self::ExpiryIntent,
            "timerDue" => Self::TimerDue,
            "submit" => Self::Submit,
            "reserve" => Self::Reserve,
            "fetch" => Self::Fetch,
            "candidate" => Self::Candidate,
            "prepare" => Self::Prepare,
            "prepared" => Self::Prepared,
            "take" => Self::Take,
            "taken" => Self::Taken,
            "finalize" => Self::Finalize,
            "finalized" => Self::Finalized,
            "cancel" => Self::Cancel,
            "cancelled" => Self::Cancelled,
            "reserved" => Self::Reserved,
            "callbackComplete" => Self::CallbackComplete,
            "callbackFail" => Self::CallbackFail,
            "close" => Self::Close,
            "complete" => Self::Complete,
            "completed" => Self::Completed,
            "closed" => Self::Closed,
            "schedule" => Self::Schedule,
            "ready" => Self::Ready,
            "release" => Self::Release,
            "released" => Self::Released,
            "append" => Self::Append,
            "appended" => Self::Appended,
            "retain" => Self::Retain,
            "retained" => Self::Retained,
            _ => {
                return Err(invalid(
                    "Queue command is outside the closed wire contract.",
                ));
            }
        })
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, JsonSchema, TS)]
#[serde(rename_all = "camelCase")]
pub enum WorkQueueCloseReasonV2 {
    Failed,
    Expired,
}
#[derive(Clone, Debug, PartialEq, Eq, Serialize, JsonSchema, TS)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct WorkQueueClosureViewV2 {
    pub receipt: WorkQueueReceiptV2,
    pub reason: WorkQueueCloseReasonV2,
}
#[derive(Clone, Debug, PartialEq, Eq, Serialize, JsonSchema, TS)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct WorkQueueWireRowV2 {
    pub job_id: WorkQueueId,
    pub state: WorkQueueRowStateV2,
    #[schemars(range(min = 0, max = 16))]
    pub attempts: u16,
    #[schemars(range(min = 0, max = 4096))]
    pub generation: u32,
    pub receipt: Option<WorkQueueReceiptV2>,
}
impl TryFrom<WorkQueueRowViewV2> for WorkQueueWireRowV2 {
    type Error = SimError;
    fn try_from(row: WorkQueueRowViewV2) -> Result<Self, SimError> {
        if row.attempts > 16 || row.generation > 4096 {
            return Err(invalid("Queue row exceeds its bound."));
        }
        Ok(Self {
            job_id: id(&row.job_id)?,
            state: row.state,
            attempts: row.attempts,
            generation: row.generation,
            receipt: row.receipt,
        })
    }
}
#[derive(Clone, Debug, PartialEq, Eq, Serialize, JsonSchema, TS)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct WorkQueueWireEventV2 {
    #[schemars(range(min = 0, max = 600000))]
    pub time_ms: u32,
    #[schemars(range(min = 0, max = 32))]
    pub causal_round: u8,
    #[schemars(range(min = 0, max = 3))]
    pub phase: u8,
    #[schemars(range(min = 0, max = 8191))]
    pub sequence: u64,
    pub actor_id: WorkQueueId,
    pub edge_id: Option<WorkQueueId>,
    pub reply: bool,
    pub command: WorkQueueCommandV2,
    pub job_id: Option<WorkQueueId>,
    pub reservation_id: Option<WorkQueueId>,
    pub before: Option<WorkQueueWireRowV2>,
    pub after: Option<WorkQueueWireRowV2>,
    pub outcome: WorkQueueOutcomeV2,
    #[schemars(length(max = 6), extend("uniqueItems" = true))]
    pub witnesses: Vec<WorkQueueWitnessV2>,
}
#[derive(Clone, Debug, PartialEq, Eq, Serialize, JsonSchema, TS)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct WorkQueueWireTimerV2 {
    pub closure: WorkQueueClosureViewV2,
    #[schemars(range(min = 0, max = 660000))]
    pub due_ms: u32,
    pub emitted: bool,
}
#[derive(Clone, Debug, PartialEq, Eq, Serialize, JsonSchema, TS)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct WorkQueueWireNodeV2 {
    pub actor_id: WorkQueueId,
    pub role: WorkQueueActorRoleV2,
    #[schemars(length(max = 256))]
    pub ready_jobs: Vec<WorkQueueId>,
    #[schemars(length(max = 256))]
    pub capacity_jobs: Vec<WorkQueueId>,
    #[schemars(length(max = 256))]
    pub rows: Vec<WorkQueueWireRowV2>,
    #[schemars(length(max = 4096))]
    pub direct_receipts: Vec<WorkQueueReceiptV2>,
    #[schemars(length(max = 256))]
    pub retained: Vec<WorkQueueClosureViewV2>,
    #[schemars(length(max = 256))]
    pub timers: Vec<WorkQueueWireTimerV2>,
    #[schemars(range(min = 0, max = 660000))]
    pub paused_until_ms: Option<u32>,
}
#[derive(Clone, Debug, PartialEq, Eq, Serialize, JsonSchema, TS)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct WorkQueueWireResultV2 {
    pub model_version: WorkQueueModelVersionV2,
    #[schemars(range(min = 0, max = 600000))]
    pub time_ms: u32,
    #[schemars(range(min = 0, max = 8192))]
    pub cursor: u32,
    pub stop: WorkQueueStopV2,
    pub passed: bool,
    #[schemars(range(min = 0, max = 8192))]
    pub processing_attempts: u32,
    #[schemars(length(max = 256))]
    pub completed: Vec<WorkQueueId>,
    #[schemars(length(max = 256))]
    pub dead_letters: Vec<WorkQueueId>,
    #[schemars(length(max = 6), extend("uniqueItems" = true))]
    pub witnesses: Vec<WorkQueueWitnessV2>,
    #[schemars(length(max = 24))]
    pub nodes: Vec<WorkQueueWireNodeV2>,
    #[schemars(length(max = 8192))]
    pub trace: Vec<WorkQueueWireEventV2>,
}
#[derive(Clone, Debug, PartialEq, Eq, Serialize, JsonSchema, TS)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct WorkQueueViewV2 {
    #[schemars(length(min = 64, max = 64), regex(pattern = "^[0-9a-f]{64}$"))]
    pub input_hash: String,
    pub result: WorkQueueWireResultV2,
}

struct BoundedWriter<W> {
    sink: W,
    bytes: usize,
}
impl<W: Write> Write for BoundedWriter<W> {
    fn write(&mut self, bytes: &[u8]) -> std::io::Result<usize> {
        if bytes.len() > MAX_BYTES - self.bytes {
            return Err(std::io::Error::other("Queue V2 output exceeds 32 MiB."));
        }
        let count = self.sink.write(bytes)?;
        self.bytes += count;
        Ok(count)
    }
    fn flush(&mut self) -> std::io::Result<()> {
        self.sink.flush()
    }
}
impl WorkQueueViewV2 {
    /// Check the encoded byte bound even when the caller wants a typed result.
    pub(super) fn check_encoding(&self) -> Result<(), SimError> {
        serde_json::to_writer(
            &mut BoundedWriter {
                sink: std::io::sink(),
                bytes: 0,
            },
            self,
        )
        .map_err(invalid)
    }
    pub fn encode_json(&self) -> Result<String, SimError> {
        let mut writer = BoundedWriter {
            sink: Vec::new(),
            bytes: 0,
        };
        serde_json::to_writer(&mut writer, self).map_err(invalid)?;
        String::from_utf8(writer.sink).map_err(invalid)
    }
}

impl WorkQueueMachineV2 {
    fn wire_closure(&self, closure: Closure) -> WorkQueueClosureViewV2 {
        WorkQueueClosureViewV2 {
            receipt: self.receipt(closure.receipt),
            reason: match closure.reason {
                CloseReason::Failed => WorkQueueCloseReasonV2::Failed,
                CloseReason::Expired => WorkQueueCloseReasonV2::Expired,
            },
        }
    }
    pub(super) fn wire_result(&self) -> Result<WorkQueueWireResultV2, SimError> {
        let result = self.view();
        let maximum = self.design.source().jobs.len();
        if result.trace.len() > 8192
            || result.nodes.len() > 24
            || result.witnesses.len() > 6
            || result.time_ms > 600000
            || result.cursor as usize != result.trace.len()
            || result.processing_attempts > 8192
        {
            return Err(invalid("Queue output exceeds its closed bounds."));
        }
        let mut nodes = Vec::with_capacity(result.nodes.len());
        for (actor, node) in result.nodes.into_iter().enumerate() {
            if [
                node.ready_jobs.len(),
                node.capacity_jobs.len(),
                node.rows.len(),
                node.retained.len(),
                node.timers.len(),
            ]
            .into_iter()
            .any(|length| length > maximum)
                || node.direct_receipts.len() > 4096
                || node.paused_until_ms.is_some_and(|at| at > 660000)
            {
                return Err(invalid("Queue node output exceeds the source job bound."));
            }
            let retained = match &self.nodes[actor] {
                NodeState::Store { retained, .. } => retained
                    .iter()
                    .flatten()
                    .map(|value| self.wire_closure(*value))
                    .collect(),
                _ => vec![],
            };
            let timers = match &self.nodes[actor] {
                NodeState::Timer { slots } => slots
                    .iter()
                    .flatten()
                    .map(|slot| WorkQueueWireTimerV2 {
                        closure: self.wire_closure(slot.closure),
                        due_ms: slot.due,
                        emitted: slot.emitted,
                    })
                    .collect(),
                _ => vec![],
            };
            nodes.push(WorkQueueWireNodeV2 {
                actor_id: id(&node.actor_id)?,
                role: node.role,
                ready_jobs: ids(&node.ready_jobs, maximum)?,
                capacity_jobs: ids(&node.capacity_jobs, maximum)?,
                rows: node
                    .rows
                    .into_iter()
                    .map(TryInto::try_into)
                    .collect::<Result<_, _>>()?,
                direct_receipts: node.direct_receipts,
                retained,
                timers,
                paused_until_ms: node.paused_until_ms,
            });
        }
        let trace = result
            .trace
            .into_iter()
            .map(|row| {
                if row.time_ms > 600000
                    || row.causal_round > 32
                    || row.phase > 3
                    || row.sequence > 8191
                    || row.witnesses.len() > 6
                {
                    return Err(invalid("Queue trace row exceeds its bounds."));
                }
                Ok(WorkQueueWireEventV2 {
                    time_ms: row.time_ms,
                    causal_round: row.causal_round,
                    phase: row.phase,
                    sequence: row.sequence,
                    actor_id: id(&row.actor_id)?,
                    edge_id: row.edge_id.as_deref().map(id).transpose()?,
                    reply: row.reply,
                    command: WorkQueueCommandV2::parse(&row.command)?,
                    job_id: row.job_id.as_deref().map(id).transpose()?,
                    reservation_id: row.reservation_id.as_deref().map(id).transpose()?,
                    before: row.before.map(TryInto::try_into).transpose()?,
                    after: row.after.map(TryInto::try_into).transpose()?,
                    outcome: row.outcome,
                    witnesses: row.witnesses,
                })
            })
            .collect::<Result<_, SimError>>()?;
        Ok(WorkQueueWireResultV2 {
            model_version: WorkQueueModelVersionV2::V2,
            time_ms: result.time_ms,
            cursor: result.cursor,
            stop: result.stop,
            passed: result.passed,
            processing_attempts: result.processing_attempts,
            completed: ids(&result.completed, maximum)?,
            dead_letters: ids(&result.dead_letters, maximum)?,
            witnesses: result.witnesses,
            nodes,
            trace,
        })
    }
    pub(super) fn wire_scrub(&self, cursor: u32) -> Result<WorkQueueWireResultV2, SimError> {
        if cursor > self.cursor() {
            return Err(invalid("Queue cursor is beyond the executed trace."));
        }
        let mut replay = Self::new(self.design.clone());
        for _ in 0..cursor {
            if replay.step(1) != 1 {
                return Err(invalid("Queue cursor cannot be replayed."));
            }
        }
        if cursor == self.cursor() && self.stop != WorkQueueStopV2::Running {
            replay.step(1);
        }
        replay.wire_result()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn byte_limit_rejects_before_allocation_or_publication() {
        let mut writer = BoundedWriter {
            sink: Vec::new(),
            bytes: MAX_BYTES - 2,
        };
        assert_eq!(writer.write(b"ab").unwrap(), 2);
        assert!(writer.write(b"c").is_err());
        assert_eq!(writer.sink, b"ab");
        assert_eq!(writer.bytes, MAX_BYTES);
    }
    #[test]
    fn output_command_names_are_closed() {
        assert!(WorkQueueCommandV2::parse("callbackFail").is_ok());
        assert!(WorkQueueCommandV2::parse("callback_fail").is_err());
        assert!(WorkQueueCommandV2::parse("unknown").is_err());
    }
}
