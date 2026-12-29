use cogore_content::work_queue_v2::{WorkQueueActorRoleV2, WorkQueueReceiptV2};
use schemars::JsonSchema;
use serde::Serialize;
use ts_rs::TS;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, JsonSchema, TS)]
pub enum WorkQueueModelVersionV2 {
    #[serde(rename = "work-queue/2")]
    V2,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, JsonSchema, TS)]
#[serde(rename_all = "camelCase")]
pub enum WorkQueueStopV2 {
    Running,
    Exhausted,
    Horizon,
    EventLimit,
    RoundLimit,
    OutputLimit,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, JsonSchema, TS)]
#[serde(rename_all = "camelCase")]
pub enum WorkQueueWitnessV2 {
    Overlap,
    TerminalReopened,
    StaleWrite,
    Conflict,
    Unrouted,
    CapacityLeak,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, JsonSchema, TS)]
#[serde(rename_all = "camelCase")]
pub enum WorkQueueOutcomeV2 {
    Applied,
    Admitted,
    Duplicate,
    Empty,
    Busy,
    QueueFull,
    Prepared,
    Taken,
    AlreadyRemoved,
    Reserved,
    Cancelled,
    Completed,
    AlreadyCompleted,
    Failed,
    Expired,
    AlreadyClosed,
    InvalidReceipt,
    NoReservation,
    Paused,
    Scheduled,
    Ready,
    Exhausted,
    Retained,
    Conflict,
    Unrouted,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, JsonSchema, TS)]
#[serde(rename_all = "camelCase")]
pub enum WorkQueueRowStateV2 {
    Ready,
    Provisional,
    Leased,
    RetryWait,
    ExhaustedPendingRetention,
    Completed,
    DeadLetter,
}
#[derive(Clone, Debug, PartialEq, Eq, Serialize, JsonSchema, TS)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct WorkQueueRowViewV2 {
    pub job_id: String,
    pub state: WorkQueueRowStateV2,
    pub attempts: u16,
    pub generation: u32,
    pub receipt: Option<WorkQueueReceiptV2>,
}
#[derive(Clone, Debug, PartialEq, Eq, Serialize, JsonSchema, TS)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct WorkQueueRouteEventV2 {
    pub time_ms: u32,
    pub causal_round: u8,
    pub phase: u8,
    pub sequence: u64,
    pub actor_id: String,
    pub edge_id: Option<String>,
    pub reply: bool,
    pub command: String,
    pub job_id: Option<String>,
    pub reservation_id: Option<String>,
    pub before: Option<WorkQueueRowViewV2>,
    pub after: Option<WorkQueueRowViewV2>,
    pub outcome: WorkQueueOutcomeV2,
    pub witnesses: Vec<WorkQueueWitnessV2>,
}
#[derive(Clone, Debug, PartialEq, Eq, Serialize, JsonSchema, TS)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct WorkQueueTimerViewV2 {
    pub receipt: WorkQueueReceiptV2,
    pub due_ms: u32,
    pub emitted: bool,
}
#[derive(Clone, Debug, PartialEq, Eq, Serialize, JsonSchema, TS)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct WorkQueueNodeViewV2 {
    pub actor_id: String,
    pub role: WorkQueueActorRoleV2,
    pub ready_jobs: Vec<String>,
    pub capacity_jobs: Vec<String>,
    pub rows: Vec<WorkQueueRowViewV2>,
    pub direct_receipts: Vec<WorkQueueReceiptV2>,
    pub retained: Vec<WorkQueueReceiptV2>,
    pub timers: Vec<WorkQueueTimerViewV2>,
    pub paused_until_ms: Option<u32>,
}
#[derive(Clone, Debug, PartialEq, Eq, Serialize, JsonSchema, TS)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct WorkQueueResultV2 {
    pub model: WorkQueueModelVersionV2,
    pub time_ms: u32,
    pub cursor: u32,
    pub stop: WorkQueueStopV2,
    pub passed: bool,
    pub processing_attempts: u32,
    pub completed: Vec<String>,
    pub dead_letters: Vec<String>,
    pub witnesses: Vec<WorkQueueWitnessV2>,
    pub nodes: Vec<WorkQueueNodeViewV2>,
    pub trace: Vec<WorkQueueRouteEventV2>,
}
