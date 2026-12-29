//! Closed output records for the Path projection. These records cannot resume a run.
use crate::physical_timing::RatioPs as ExactRatioPs;
use cogore_content::{
    Ps,
    path::{Count64, PathError, PathId, PhysicsHash},
};
use schemars::{JsonSchema, Schema, SchemaGenerator, json_schema};
use serde::{Serialize, Serializer};
use std::borrow::Cow;
use ts_rs::TS;

/// An exact decimal-string count. Construction is private to RatioPs.
#[derive(Clone, Copy, Debug, PartialEq, Eq, TS)]
#[ts(type = "string")]
pub struct Count128(u128);
impl Serialize for Count128 {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.serialize_str(&self.0.to_string())
    }
}
impl JsonSchema for Count128 {
    fn schema_name() -> Cow<'static, str> {
        "Count128".into()
    }
    fn json_schema(_: &mut SchemaGenerator) -> Schema {
        count128_schema(true)
    }
}

fn count128_schema(allow_zero: bool) -> Schema {
    let maximum = u128::MAX.to_string();
    let mut branches = vec!["[1-9][0-9]{0,37}".to_owned()];
    if allow_zero {
        branches.push("0".to_owned());
    }
    for (index, digit) in maximum.bytes().enumerate() {
        let minimum = if index == 0 { b'1' } else { b'0' };
        if digit > minimum {
            branches.push(format!(
                "{}[{}-{}][0-9]{{{}}}",
                &maximum[..index],
                char::from(minimum),
                char::from(digit - 1),
                maximum.len() - index - 1
            ));
        }
    }
    branches.push(maximum);
    let pattern = format!("^(?:{})$(?![\\s\\S])", branches.join("|"));
    json_schema!({"type":"string", "format":"uint128-decimal", "minLength":1,
        "maxLength":39, "pattern":pattern})
}
fn positive_count128_schema(_: &mut SchemaGenerator) -> Schema {
    count128_schema(false)
}

/// Reduced exact picoseconds. Its ceiling always fits a u64 Ps.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, JsonSchema, TS)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct RatioPs {
    numerator: Count128,
    #[schemars(schema_with = "positive_count128_schema")]
    denominator: Count128,
}
impl TryFrom<ExactRatioPs> for RatioPs {
    type Error = PathError;
    fn try_from(value: ExactRatioPs) -> Result<Self, Self::Error> {
        value
            .ceil()
            .map_err(|error| PathError::at("ratio", error.to_string()))?;
        Ok(Self {
            numerator: Count128(value.numerator()),
            denominator: Count128(value.denominator()),
        })
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, JsonSchema, TS)]
#[serde(rename_all = "camelCase")]
pub enum PathModel {
    FrameEvents,
    AlphaBeta,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, JsonSchema, TS)]
#[serde(rename_all = "camelCase")]
pub enum PathStatus {
    Ready,
    Running,
    AllTerminal,
    Horizon,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, JsonSchema, TS)]
#[serde(rename_all = "camelCase")]
pub enum PathStopReason {
    AllTerminal,
    Horizon,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, JsonSchema, TS)]
#[serde(rename_all = "camelCase")]
pub enum MessageOutcome {
    Completed,
    Dropped,
    Pending,
    NotReleased,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, JsonSchema, TS)]
#[serde(rename_all = "camelCase")]
pub enum FrameOutcome {
    NotReleased,
    Active,
    Delivered,
    Dropped,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, JsonSchema, TS)]
#[serde(rename_all = "camelCase")]
pub enum FrameLeg {
    OneWay,
    Request,
    Response,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, JsonSchema, TS)]
#[serde(rename_all = "camelCase")]
pub enum DropCause {
    QueueBytes,
    QueueFrames,
    Both,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, JsonSchema, TS)]
#[serde(rename_all = "camelCase")]
pub enum ServiceVisitState {
    Scheduled,
    Waiting,
    Service,
    Propagation,
    ServiceAndPropagation,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, JsonSchema, TS)]
#[serde(rename_all = "camelCase")]
pub enum DelayVisitState {
    Scheduled,
    Delay,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, JsonSchema, TS)]
#[serde(rename_all = "camelCase")]
pub enum AlphaTaskStatus {
    Blocked,
    Ready,
    Running,
    Completed,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, JsonSchema, TS)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct PathTimingTerms {
    pub propagation_ps: Ps,

    pub serialization_ps: Ps,

    pub switching_ps: Ps,

    pub stack_ps: Ps,

    pub queue_ps: Ps,

    pub device_ps: Ps,

    pub compute_ps: Ps,

    pub setup_ps: Ps,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, JsonSchema, TS)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct PathLogicalTotals {
    pub scheduled_messages: Count64,

    pub not_released_messages: Count64,

    pub released_messages: Count64,

    pub completed_messages: Count64,

    pub failed_messages: Count64,

    pub pending_messages: Count64,

    pub logical_payload_bytes: Count64,

    pub logical_complete_frame_bytes: Count64,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, JsonSchema, TS)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct PathResourceTotals {
    pub resource_id: PathId,

    pub offered_frames: Count64,

    pub admitted_frames: Count64,

    pub dropped_frames: Count64,

    pub queued_frames: Count64,

    pub in_service_frames: Count64,

    pub service_completed_frames: Count64,

    pub offered_reservation_bytes: Count64,

    pub dropped_reservation_bytes: Count64,

    pub queued_reservation_bytes: Count64,

    pub in_service_reservation_bytes: Count64,

    pub service_completed_reservation_bytes: Count64,

    pub tails_sent_frames: Count64,

    pub tails_received_frames: Count64,

    pub in_propagation_frames: Count64,

    pub tails_sent_bytes: Count64,

    pub tails_received_bytes: Count64,

    pub in_propagation_bytes: Count64,

    pub wire_occupancy_bits_completed: Count64,

    pub wire_occupancy_bits_in_service: Count64,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, JsonSchema, TS)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct BulkResourceTotals {
    pub resource_id: PathId,

    pub planned_transfers: Count64,

    pub started_transfers: Count64,

    pub completed_transfers: Count64,

    pub planned_bytes: Count64,

    pub started_bytes: Count64,

    pub completed_bytes: Count64,

    pub planned_service_ps: RatioPs,

    pub completed_service_ps: RatioPs,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, JsonSchema, TS)]
#[serde(
    tag = "kind",
    rename_all = "camelCase",
    rename_all_fields = "camelCase",
    deny_unknown_fields
)]
pub enum ResourceIdentity {
    FrameEvents {
        #[schemars(length(max = 256))]
        rows: Vec<PathResourceTotals>,
    },

    AlphaBeta {
        #[schemars(length(max = 256))]
        rows: Vec<BulkResourceTotals>,
    },
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, JsonSchema, TS)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct MessageCause {
    pub resource_id: PathId,

    pub code: DropCause,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, JsonSchema, TS)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct MessageIdentity {
    pub path_set_id: PathId,

    #[schemars(range(min = 0, max = 1023), extend("x-rejectNegativeZero" = true))]
    pub message_index: u32,

    pub release_ps: Ps,

    pub outcome: MessageOutcome,

    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    #[schemars(with = "Ps")]
    pub terminal_ps: Option<Ps>,

    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    #[schemars(with = "Ps")]
    pub latency_ps: Option<Ps>,

    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    #[schemars(with = "MessageCause")]
    pub cause: Option<MessageCause>,

    pub critical_path: PathTimingTerms,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, JsonSchema, TS)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct VisitKey {
    #[schemars(range(min = 0, max = 1023), extend("x-rejectNegativeZero" = true))]
    pub message_index: u32,

    #[schemars(range(min = 0, max = 8191), extend("x-rejectNegativeZero" = true))]
    pub frame_index: u32,

    #[schemars(range(min = 0, max = 127), extend("x-rejectNegativeZero" = true))]
    pub action_index: u32,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, JsonSchema, TS)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct FrameIdentity {
    #[schemars(range(min = 0, max = 1023), extend("x-rejectNegativeZero" = true))]
    pub message_index: u32,

    #[schemars(range(min = 0, max = 8191), extend("x-rejectNegativeZero" = true))]
    pub frame_index: u32,

    pub leg: FrameLeg,

    pub outcome: FrameOutcome,

    #[schemars(range(min = 0, max = 128), extend("x-rejectNegativeZero" = true))]
    pub next_action_index: u32,

    pub critical_path: PathTimingTerms,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, JsonSchema, TS)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct QueueIdentity {
    pub resource_id: PathId,

    #[schemars(length(max = 8192))]
    pub waiting: Vec<VisitKey>,

    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    #[schemars(with = "VisitKey")]
    pub in_service: Option<VisitKey>,

    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    #[schemars(with = "Ps")]
    pub port_free_ps: Option<Ps>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, JsonSchema, TS)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ServiceVisitIdentity {
    pub key: VisitKey,

    pub resource_id: PathId,

    pub reservation_bytes: Count64,

    pub occupancy_bits: Count64,

    pub eligibility_ps: Ps,

    pub upstream_header_at: RatioPs,

    pub upstream_tail_at: RatioPs,

    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    #[schemars(with = "Ps")]
    pub tx_start_ps: Option<Ps>,

    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    #[schemars(with = "RatioPs")]
    pub tx_tail_at: Option<RatioPs>,

    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    #[schemars(with = "RatioPs")]
    pub port_free_at: Option<RatioPs>,

    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    #[schemars(with = "RatioPs")]
    pub receive_tail_at: Option<RatioPs>,

    pub critical_path: PathTimingTerms,

    pub state: ServiceVisitState,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, JsonSchema, TS)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct DelayVisitIdentity {
    pub key: VisitKey,

    pub segment_id: PathId,

    pub eligibility_ps: Ps,

    pub upstream_header_at: RatioPs,

    pub upstream_tail_at: RatioPs,

    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    #[schemars(with = "RatioPs")]
    pub header_at: Option<RatioPs>,

    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    #[schemars(with = "RatioPs")]
    pub tail_at: Option<RatioPs>,

    pub critical_path: PathTimingTerms,

    pub state: DelayVisitState,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, JsonSchema, TS)]
#[serde(
    tag = "kind",
    rename_all = "camelCase",
    rename_all_fields = "camelCase",
    deny_unknown_fields
)]
pub enum PathVisitIdentity {
    Service(ServiceVisitIdentity),

    Delay(DelayVisitIdentity),
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, JsonSchema, TS)]
#[serde(
    tag = "kind",
    rename_all = "camelCase",
    rename_all_fields = "camelCase",
    deny_unknown_fields
)]
pub enum FrameEventAction {
    Release {
        #[schemars(range(min = 0, max = 1023), extend("x-rejectNegativeZero" = true))]
        message_index: u32,
    },

    ReplyRelease {
        #[schemars(range(min = 0, max = 1023), extend("x-rejectNegativeZero" = true))]
        message_index: u32,
    },

    PortFree {
        resource_id: PathId,

        visit: VisitKey,
    },

    Eligible {
        resource_id: PathId,

        visit: VisitKey,
    },

    HeaderReady {
        resource_id: PathId,

        visit: VisitKey,
    },

    TransmitTail {
        resource_id: PathId,

        visit: VisitKey,
    },

    ReceiveTail {
        resource_id: PathId,

        visit: VisitKey,
    },

    DelayStart {
        segment_id: PathId,

        visit: VisitKey,
    },

    DelayComplete {
        segment_id: PathId,

        visit: VisitKey,
    },
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, JsonSchema, TS)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct FrameEventIdentity {
    pub time_ps: Ps,

    pub serial: Count64,

    pub action: FrameEventAction,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, JsonSchema, TS)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct FramePendingIdentity {
    pub input_hash: PhysicsHash,

    pub path_set_id: PathId,

    pub time_ps: Ps,

    pub next_serial: Count64,

    #[schemars(length(max = 1024))]
    pub messages: Vec<MessageIdentity>,

    #[schemars(length(max = 8192))]
    pub frames: Vec<FrameIdentity>,

    #[schemars(length(max = 256))]
    pub queues: Vec<QueueIdentity>,

    #[schemars(length(max = 256))]
    pub resources: Vec<PathResourceTotals>,

    #[schemars(length(max = 131072))]
    pub visits: Vec<PathVisitIdentity>,

    #[schemars(length(max = 524288))]
    pub events: Vec<FrameEventIdentity>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, JsonSchema, TS)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct AlphaTaskIdentity {
    #[schemars(range(min = 0, max = 131071), extend("x-rejectNegativeZero" = true))]
    pub task_index: u32,

    #[schemars(range(min = 0, max = 1023), extend("x-rejectNegativeZero" = true))]
    pub message_index: u32,

    pub status: AlphaTaskStatus,

    #[schemars(range(min = 0, max = 131072), extend("x-rejectNegativeZero" = true))]
    pub remaining_dependencies: u32,

    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    #[schemars(with = "RatioPs")]
    pub ready_at: Option<RatioPs>,

    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    #[schemars(with = "RatioPs")]
    pub start_at: Option<RatioPs>,

    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    #[schemars(with = "RatioPs")]
    pub finish_at: Option<RatioPs>,

    pub critical_path: PathTimingTerms,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, JsonSchema, TS)]
#[serde(
    tag = "kind",
    rename_all = "camelCase",
    rename_all_fields = "camelCase",
    deny_unknown_fields
)]
pub enum AlphaEventAction {
    Release {
        #[schemars(range(min = 0, max = 1023), extend("x-rejectNegativeZero" = true))]
        message_index: u32,
    },

    TaskStart {
        #[schemars(range(min = 0, max = 131071), extend("x-rejectNegativeZero" = true))]
        task_index: u32,
    },

    TaskComplete {
        #[schemars(range(min = 0, max = 131071), extend("x-rejectNegativeZero" = true))]
        task_index: u32,
    },
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, JsonSchema, TS)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct AlphaEventIdentity {
    pub time_ps: Ps,

    pub exact_time: RatioPs,

    pub serial: Count64,

    pub action: AlphaEventAction,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, JsonSchema, TS)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct AlphaPendingIdentity {
    pub input_hash: PhysicsHash,

    pub path_set_id: PathId,

    pub time_ps: Ps,

    pub next_serial: Count64,

    #[schemars(length(max = 1024))]
    pub messages: Vec<MessageIdentity>,

    #[schemars(length(max = 256))]
    pub resources: Vec<BulkResourceTotals>,

    #[schemars(length(max = 131072))]
    pub tasks: Vec<AlphaTaskIdentity>,

    #[schemars(length(max = 524288))]
    pub events: Vec<AlphaEventIdentity>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, JsonSchema, TS)]
#[serde(
    tag = "kind",
    rename_all = "camelCase",
    rename_all_fields = "camelCase",
    deny_unknown_fields
)]
pub enum PathPendingIdentity {
    FrameEvents(FramePendingIdentity),

    AlphaBeta(AlphaPendingIdentity),
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, JsonSchema, TS)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct PathObservation {
    pub input_hash: PhysicsHash,

    pub path_set_id: PathId,

    #[schemars(range(min = 0, max = 524288), extend("x-rejectNegativeZero" = true))]
    pub cursor: u32,

    pub time_ps: Ps,

    pub model: PathModel,

    pub status: PathStatus,

    pub complete: bool,

    pub totals: PathLogicalTotals,

    pub resources: ResourceIdentity,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, JsonSchema, TS)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct PathResultIdentity {
    #[schemars(range(min = 1, max = 1), extend("x-rejectNegativeZero" = true))]
    pub schema: u8,

    pub input_hash: PhysicsHash,

    pub path_set_id: PathId,

    pub model: PathModel,

    pub complete: bool,

    pub pass: bool,

    pub stop_reason: PathStopReason,

    pub observed_until_ps: Ps,

    pub totals: PathLogicalTotals,

    #[schemars(length(max = 1024))]
    pub messages: Vec<MessageIdentity>,

    pub resources: ResourceIdentity,

    pub pending_state_hash: PhysicsHash,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, JsonSchema, TS)]
#[serde(
    tag = "kind",
    rename_all = "camelCase",
    rename_all_fields = "camelCase",
    deny_unknown_fields
)]
pub enum PathTraceAction {
    Release {
        #[schemars(range(min = 0, max = 1023), extend("x-rejectNegativeZero" = true))]
        message_index: u32,
    },

    ReplyRelease {
        #[schemars(range(min = 0, max = 1023), extend("x-rejectNegativeZero" = true))]
        message_index: u32,
    },

    Completed {
        #[schemars(range(min = 0, max = 1023), extend("x-rejectNegativeZero" = true))]
        message_index: u32,
    },

    Failed {
        #[schemars(range(min = 0, max = 1023), extend("x-rejectNegativeZero" = true))]
        message_index: u32,
    },

    Enqueue {
        resource_id: PathId,

        visit: VisitKey,
    },

    TransmitStart {
        resource_id: PathId,

        visit: VisitKey,
    },

    HeaderReady {
        resource_id: PathId,

        visit: VisitKey,
    },

    TransmitTail {
        resource_id: PathId,

        visit: VisitKey,
    },

    ReceiveTail {
        resource_id: PathId,

        visit: VisitKey,
    },

    PortFree {
        resource_id: PathId,

        visit: VisitKey,
    },

    Dropped {
        resource_id: PathId,

        visit: VisitKey,

        cause: DropCause,
    },

    DelayStart {
        segment_id: PathId,

        visit: VisitKey,
    },

    DelayComplete {
        segment_id: PathId,

        visit: VisitKey,
    },

    ComputeStart {
        #[schemars(range(min = 0, max = 131071), extend("x-rejectNegativeZero" = true))]
        task_index: u32,

        #[schemars(range(min = 0, max = 1023), extend("x-rejectNegativeZero" = true))]
        message_index: u32,
    },

    ComputeComplete {
        #[schemars(range(min = 0, max = 131071), extend("x-rejectNegativeZero" = true))]
        task_index: u32,

        #[schemars(range(min = 0, max = 1023), extend("x-rejectNegativeZero" = true))]
        message_index: u32,
    },

    CollectivePhaseStart {
        #[schemars(range(min = 0, max = 131071), extend("x-rejectNegativeZero" = true))]
        task_index: u32,

        #[schemars(range(min = 0, max = 1023), extend("x-rejectNegativeZero" = true))]
        message_index: u32,
    },

    CollectivePhaseComplete {
        #[schemars(range(min = 0, max = 131071), extend("x-rejectNegativeZero" = true))]
        task_index: u32,

        #[schemars(range(min = 0, max = 1023), extend("x-rejectNegativeZero" = true))]
        message_index: u32,
    },

    BulkTransferStart {
        #[schemars(range(min = 0, max = 131071), extend("x-rejectNegativeZero" = true))]
        task_index: u32,

        #[schemars(range(min = 0, max = 1023), extend("x-rejectNegativeZero" = true))]
        message_index: u32,
    },

    BulkTransferComplete {
        #[schemars(range(min = 0, max = 131071), extend("x-rejectNegativeZero" = true))]
        task_index: u32,

        #[schemars(range(min = 0, max = 1023), extend("x-rejectNegativeZero" = true))]
        message_index: u32,
    },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, JsonSchema, TS)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct PathQueueObservation {
    #[schemars(range(min = 0, max = 16777216), extend("x-rejectNegativeZero" = true))]
    pub reservation_bytes: u32,

    #[schemars(range(min = 0, max = 8192), extend("x-rejectNegativeZero" = true))]
    pub frames: u32,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, JsonSchema, TS)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct PathTraceEvent {
    #[schemars(range(min = 0, max = 131071), extend("x-rejectNegativeZero" = true))]
    pub index: u32,

    #[schemars(range(min = 0, max = 524288), extend("x-rejectNegativeZero" = true))]
    pub cursor: u32,

    pub time_ps: Ps,

    pub action: PathTraceAction,

    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    #[schemars(with = "PathQueueObservation")]
    pub queue: Option<PathQueueObservation>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, JsonSchema, TS)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct PathTimeline {
    #[schemars(range(min = 0, max = 131072), extend("x-rejectNegativeZero" = true))]
    pub observed_records: u32,

    #[schemars(length(max = 131072))]
    pub records: Vec<PathTraceEvent>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, JsonSchema, TS)]
#[serde(rename_all = "camelCase")]
pub enum SingleKind {
    Single,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, JsonSchema, TS)]
#[serde(
    tag = "detail",
    rename_all = "camelCase",
    rename_all_fields = "camelCase",
    deny_unknown_fields
)]
pub enum SinglePathResult {
    Full {
        kind: SingleKind,

        identity: PathResultIdentity,

        result_hash: PhysicsHash,

        timeline: PathTimeline,
    },

    Summary {
        kind: SingleKind,

        identity: PathResultIdentity,

        result_hash: PhysicsHash,
    },
}
