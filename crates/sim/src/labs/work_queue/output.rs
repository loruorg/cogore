//! Closed presentation records. A host must bind them to its checked design.
//! These records are not accepted as executable state during replay.
use super::{script, state};
use cogore_content::work_queue::{WorkQueueId, WorkQueueSettings, WorkQueueSpec};
use schemars::JsonSchema;
use serde::Serialize;
use ts_rs::TS;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, JsonSchema, TS)]
pub enum WorkQueueModelVersion {
    #[serde(rename = "work-queue/1")]
    V1,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, JsonSchema, TS)]
#[serde(rename_all = "camelCase")]
pub enum WorkQueueRunStatus {
    Ready,
    Running,
    Exhausted,
    Horizon,
}
#[derive(Clone, Debug, PartialEq, Eq, Serialize, JsonSchema, TS)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct WorkQueueReceipt {
    pub job_id: WorkQueueId,
    pub worker_id: WorkQueueId,
    #[schemars(range(min = 1, max = 16), extend("x-rejectNegativeZero" = true))]
    pub attempt: u8,
}
#[derive(Clone, Debug, PartialEq, Eq, Serialize, JsonSchema, TS)]
#[serde(
    tag = "kind",
    rename_all = "camelCase",
    rename_all_fields = "camelCase",
    deny_unknown_fields
)]
pub enum WorkQueueJobState {
    NotEnqueued {},
    Ready {
        #[schemars(range(min = 0, max = 8191), extend("x-rejectNegativeZero" = true))]
        order: u32,
    },
    Leased {
        receipt: WorkQueueReceipt,
        #[schemars(range(min = 0, max = 660000), extend("x-rejectNegativeZero" = true))]
        deadline_ms: u64,
    },
    RetryWait {
        #[schemars(range(min = 0, max = 660000), extend("x-rejectNegativeZero" = true))]
        ready_at_ms: u64,
    },
    Completed {
        receipt: WorkQueueReceipt,
        #[schemars(range(min = 0, max = 600000), extend("x-rejectNegativeZero" = true))]
        at_ms: u64,
    },
    DeadLetter {
        receipt: WorkQueueReceipt,
        #[schemars(range(min = 0, max = 600000), extend("x-rejectNegativeZero" = true))]
        at_ms: u64,
    },
    Lost {
        receipt: WorkQueueReceipt,
        #[schemars(range(min = 0, max = 600000), extend("x-rejectNegativeZero" = true))]
        at_ms: u64,
    },
}
#[derive(Clone, Debug, PartialEq, Eq, Serialize, JsonSchema, TS)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct WorkQueueJobResult {
    pub id: WorkQueueId,
    #[schemars(range(min = 0, max = 16), extend("x-rejectNegativeZero" = true))]
    pub attempts: u8,
    #[schemars(range(min = 0, max = 255), extend("x-rejectNegativeZero" = true))]
    pub accepted_order: Option<u16>,
    pub state: WorkQueueJobState,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, JsonSchema, TS)]
#[serde(rename_all = "camelCase")]
pub enum WorkQueueRejection {
    QueueFull,
    Inactive,
    Paused,
    NoReceipt,
    InvalidReceipt,
}
#[derive(Clone, Debug, PartialEq, Eq, Serialize, JsonSchema, TS)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct WorkQueueCandidate {
    pub job_id: WorkQueueId,
    #[schemars(range(min = 1, max = 16), extend("x-rejectNegativeZero" = true))]
    pub attempt: u8,
}
#[derive(Clone, Debug, PartialEq, Eq, Serialize, JsonSchema, TS)]
#[serde(
    tag = "kind",
    rename_all = "camelCase",
    rename_all_fields = "camelCase",
    deny_unknown_fields
)]
pub enum WorkQueueCallState {
    NotStarted {},
    Pending {
        candidate: Option<WorkQueueCandidate>,
    },
    Rejected {
        reason: WorkQueueRejection,
    },
    Empty {},
    Issued {
        receipt: WorkQueueReceipt,
        #[schemars(range(min = 0, max = 600000), extend("x-rejectNegativeZero" = true))]
        at_ms: u64,
        #[schemars(range(min = 0, max = 660000), extend("x-rejectNegativeZero" = true))]
        deadline_ms: u64,
        closed: bool,
    },
}
#[derive(Clone, Debug, PartialEq, Eq, Serialize, JsonSchema, TS)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct WorkQueueCallResult {
    pub id: WorkQueueId,
    pub worker_id: WorkQueueId,
    pub state: WorkQueueCallState,
}
#[derive(Clone, Debug, PartialEq, Eq, Serialize, JsonSchema, TS)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct WorkQueueWorkerResult {
    pub id: WorkQueueId,
    pub active: bool,
    #[schemars(range(min = 0, max = 660000), extend("x-rejectNegativeZero" = true))]
    pub paused_until_ms: u64,
}
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, JsonSchema, TS)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct WorkQueueMetrics {
    #[schemars(range(min = 0, max = 256), extend("x-rejectNegativeZero" = true))]
    pub enqueued: u32,
    #[schemars(range(min = 0, max = 8192), extend("x-rejectNegativeZero" = true))]
    pub reservations: u32,
    #[schemars(range(min = 0, max = 8192), extend("x-rejectNegativeZero" = true))]
    pub completed: u32,
    #[schemars(range(min = 0, max = 8192), extend("x-rejectNegativeZero" = true))]
    pub failures: u32,
    #[schemars(range(min = 0, max = 8192), extend("x-rejectNegativeZero" = true))]
    pub expirations: u32,
    #[schemars(range(min = 0, max = 8192), extend("x-rejectNegativeZero" = true))]
    pub retries_ready: u32,
    #[schemars(range(min = 0, max = 8192), extend("x-rejectNegativeZero" = true))]
    pub dead_letters: u32,
    #[schemars(range(min = 0, max = 8192), extend("x-rejectNegativeZero" = true))]
    pub lost: u32,
}
#[derive(Clone, Debug, PartialEq, Eq, Serialize, JsonSchema, TS)]
#[serde(
    tag = "kind",
    rename_all = "camelCase",
    rename_all_fields = "camelCase",
    deny_unknown_fields
)]
pub enum WorkQueueEventAction {
    Authored {
        operation_id: WorkQueueId,
    },
    Commit {
        reservation_id: WorkQueueId,
        worker_id: WorkQueueId,
    },
    Expiry {
        job_id: WorkQueueId,
    },
    Retry {
        job_id: WorkQueueId,
    },
}
#[derive(Clone, Debug, PartialEq, Eq, Serialize, JsonSchema, TS)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct WorkQueueEvent {
    #[schemars(range(min = 0, max = 660000), extend("x-rejectNegativeZero" = true))]
    pub at_ms: u64,
    #[schemars(range(min = 0, max = 3), extend("x-rejectNegativeZero" = true))]
    pub phase: u8,
    #[schemars(range(min = 0, max = 4095), extend("x-rejectNegativeZero" = true))]
    pub serial: u16,
    pub action: WorkQueueEventAction,
}
#[derive(Clone, Debug, PartialEq, Eq, Serialize, JsonSchema, TS)]
#[serde(
    tag = "kind",
    rename_all = "camelCase",
    rename_all_fields = "camelCase",
    deny_unknown_fields
)]
pub enum WorkQueueOutcome {
    Enqueued {},
    Duplicate {},
    ReserveStarted {},
    Reserved { receipt: WorkQueueReceipt },
    Empty {},
    Completed {},
    AlreadyCompleted {},
    Retry {},
    DeadLetter {},
    Lost {},
    Expired {},
    RetryReady {},
    Paused {},
    Rejected { reason: WorkQueueRejection },
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, JsonSchema, TS)]
#[serde(rename_all = "camelCase")]
pub enum WorkQueueViolation {
    Overlap,
    StaleWrite,
    TerminalReopened,
    AttemptOrder,
    Capacity,
    LostJob,
    WrongWorker,
}
#[derive(Clone, Debug, PartialEq, Eq, Serialize, JsonSchema, TS)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct WorkQueueTrace {
    #[schemars(range(min = 1, max = 8192), extend("x-rejectNegativeZero" = true))]
    pub cursor: u32,
    pub event: WorkQueueEvent,
    pub outcome: WorkQueueOutcome,
    #[schemars(length(max = 7), extend("uniqueItems" = true))]
    pub violations: Vec<WorkQueueViolation>,
}
#[derive(Clone, Debug, PartialEq, Eq, Serialize, JsonSchema, TS)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct WorkQueueResult {
    pub model_version: WorkQueueModelVersion,
    pub status: WorkQueueRunStatus,
    pub pass: bool,
    #[schemars(range(min = 0, max = 600000), extend("x-rejectNegativeZero" = true))]
    pub time_ms: u64,
    #[schemars(range(min = 0, max = 8192), extend("x-rejectNegativeZero" = true))]
    pub cursor: u32,
    pub settings: WorkQueueSettings,
    pub metrics: WorkQueueMetrics,
    #[schemars(length(min = 1, max = 256), extend("x-uniqueBy" = "id"))]
    pub jobs: Vec<WorkQueueJobResult>,
    #[schemars(length(max = 2048), extend("x-uniqueBy" = "id"))]
    pub calls: Vec<WorkQueueCallResult>,
    #[schemars(length(min = 1, max = 8), extend("x-uniqueBy" = "id"))]
    pub workers: Vec<WorkQueueWorkerResult>,
    #[schemars(length(max = 8192))]
    pub pending_events: Vec<WorkQueueEvent>,
    #[schemars(length(max = 8192))]
    pub trace: Vec<WorkQueueTrace>,
}

struct Names<'a> {
    source: &'a WorkQueueSpec,
    calls: Vec<(&'a WorkQueueId, &'a WorkQueueId)>,
}
impl<'a> Names<'a> {
    fn new(source: &'a WorkQueueSpec) -> Self {
        Self {
            source,
            calls: source
                .operations
                .iter()
                .filter_map(|op| match &op.action {
                    cogore_content::work_queue::WorkQueueAction::Reserve {
                        worker_id,
                        reservation_id,
                        ..
                    } => Some((reservation_id, worker_id)),
                    _ => None,
                })
                .collect(),
        }
    }
    fn receipt(&self, value: state::Receipt) -> WorkQueueReceipt {
        WorkQueueReceipt {
            job_id: self.source.jobs[usize::from(value.job.0)].clone(),
            worker_id: self.source.bindings.worker_ids[usize::from(value.worker.0)].clone(),
            attempt: value.attempt,
        }
    }
    fn event(&self, value: script::Event) -> WorkQueueEvent {
        let action = match value.kind {
            script::EventKind::Authored(index) => WorkQueueEventAction::Authored {
                operation_id: self.source.operations[usize::from(index)].id.clone(),
            },
            script::EventKind::Commit(index) => {
                let (reservation, worker) = self.calls[usize::from(index)];
                WorkQueueEventAction::Commit {
                    reservation_id: reservation.clone(),
                    worker_id: worker.clone(),
                }
            }
            script::EventKind::Expiry(index) => WorkQueueEventAction::Expiry {
                job_id: self.source.jobs[usize::from(index)].clone(),
            },
            script::EventKind::Retry(index) => WorkQueueEventAction::Retry {
                job_id: self.source.jobs[usize::from(index)].clone(),
            },
        };
        WorkQueueEvent {
            at_ms: value.at_ms,
            phase: value.phase,
            serial: value.serial,
            action,
        }
    }
    fn outcome(&self, value: script::Outcome) -> WorkQueueOutcome {
        match value {
            script::Outcome::Enqueued => WorkQueueOutcome::Enqueued {},
            script::Outcome::Duplicate => WorkQueueOutcome::Duplicate {},
            script::Outcome::ReserveStarted => WorkQueueOutcome::ReserveStarted {},
            script::Outcome::Reserved(receipt) => WorkQueueOutcome::Reserved {
                receipt: self.receipt(receipt),
            },
            script::Outcome::Empty => WorkQueueOutcome::Empty {},
            script::Outcome::Completed => WorkQueueOutcome::Completed {},
            script::Outcome::AlreadyCompleted => WorkQueueOutcome::AlreadyCompleted {},
            script::Outcome::Retry => WorkQueueOutcome::Retry {},
            script::Outcome::DeadLetter => WorkQueueOutcome::DeadLetter {},
            script::Outcome::Lost => WorkQueueOutcome::Lost {},
            script::Outcome::Expired => WorkQueueOutcome::Expired {},
            script::Outcome::RetryReady => WorkQueueOutcome::RetryReady {},
            script::Outcome::Paused => WorkQueueOutcome::Paused {},
            script::Outcome::Rejected(reason) => WorkQueueOutcome::Rejected {
                reason: rejection(reason),
            },
        }
    }
}
fn rejection(value: script::Rejection) -> WorkQueueRejection {
    match value {
        script::Rejection::QueueFull => WorkQueueRejection::QueueFull,
        script::Rejection::Inactive => WorkQueueRejection::Inactive,
        script::Rejection::Paused => WorkQueueRejection::Paused,
        script::Rejection::NoReceipt => WorkQueueRejection::NoReceipt,
        script::Rejection::InvalidReceipt => WorkQueueRejection::InvalidReceipt,
    }
}

/// Only the owning checked session may combine source, settings and snapshot.
/// Host identity and run epochs belong to that session, not this presentation.
pub(super) fn view(
    source: &WorkQueueSpec,
    settings: &WorkQueueSettings,
    snapshot: script::Snapshot,
) -> WorkQueueResult {
    let names = Names::new(source);
    let jobs = snapshot
        .jobs
        .into_iter()
        .enumerate()
        .map(|(index, job)| {
            let state = match job.state {
                script::JobState::NotEnqueued => WorkQueueJobState::NotEnqueued {},
                script::JobState::Ready { order } => WorkQueueJobState::Ready { order },
                script::JobState::Leased {
                    receipt,
                    deadline_ms,
                } => WorkQueueJobState::Leased {
                    receipt: names.receipt(receipt),
                    deadline_ms,
                },
                script::JobState::RetryWait { ready_at_ms } => {
                    WorkQueueJobState::RetryWait { ready_at_ms }
                }
                script::JobState::Completed { receipt, at_ms } => WorkQueueJobState::Completed {
                    receipt: names.receipt(receipt),
                    at_ms,
                },
                script::JobState::DeadLetter { receipt, at_ms } => WorkQueueJobState::DeadLetter {
                    receipt: names.receipt(receipt),
                    at_ms,
                },
                script::JobState::Lost { receipt, at_ms } => WorkQueueJobState::Lost {
                    receipt: names.receipt(receipt),
                    at_ms,
                },
            };
            WorkQueueJobResult {
                id: source.jobs[index].clone(),
                attempts: job.attempts,
                accepted_order: job.accepted_order,
                state,
            }
        })
        .collect();
    let calls = snapshot
        .calls
        .into_iter()
        .enumerate()
        .map(|(index, call)| {
            let (id, worker_id) = names.calls[index];
            let state = match call {
                script::CallState::NotStarted => WorkQueueCallState::NotStarted {},
                script::CallState::Pending { read } => WorkQueueCallState::Pending {
                    candidate: read.map(|read| WorkQueueCandidate {
                        job_id: source.jobs[usize::from(read.job.0)].clone(),
                        attempt: read.attempt,
                    }),
                },
                script::CallState::Rejected(reason) => WorkQueueCallState::Rejected {
                    reason: rejection(reason),
                },
                script::CallState::Empty => WorkQueueCallState::Empty {},
                script::CallState::Issued {
                    receipt,
                    at_ms,
                    deadline_ms,
                    closed,
                } => WorkQueueCallState::Issued {
                    receipt: names.receipt(receipt),
                    at_ms,
                    deadline_ms,
                    closed,
                },
            };
            WorkQueueCallResult {
                id: id.clone(),
                worker_id: worker_id.clone(),
                state,
            }
        })
        .collect();
    let workers = snapshot
        .paused_until
        .into_iter()
        .enumerate()
        .map(|(at, paused_until_ms)| WorkQueueWorkerResult {
            id: source.bindings.worker_ids[at].clone(),
            active: (at as u64) < settings.active_workers,
            paused_until_ms,
        })
        .collect();
    let c = snapshot.counters;
    WorkQueueResult {
        model_version: WorkQueueModelVersion::V1,
        status: match snapshot.status {
            script::Status::Ready => WorkQueueRunStatus::Ready,
            script::Status::Running => WorkQueueRunStatus::Running,
            script::Status::Exhausted => WorkQueueRunStatus::Exhausted,
            script::Status::Horizon => WorkQueueRunStatus::Horizon,
        },
        pass: snapshot.pass,
        time_ms: snapshot.now_ms,
        cursor: snapshot.cursor,
        settings: settings.clone(),
        metrics: WorkQueueMetrics {
            enqueued: c.enqueued,
            reservations: c.reservations,
            completed: c.completed,
            failures: c.failures,
            expirations: c.expirations,
            retries_ready: c.retries_ready,
            dead_letters: c.dead_letters,
            lost: c.lost,
        },
        jobs,
        calls,
        workers,
        pending_events: snapshot
            .pending_events
            .into_iter()
            .map(|event| names.event(event))
            .collect(),
        trace: snapshot
            .trace
            .into_iter()
            .map(|row| WorkQueueTrace {
                cursor: row.cursor,
                event: names.event(row.event),
                outcome: names.outcome(row.outcome),
                violations: [
                    (script::Witnesses::OVERLAP, WorkQueueViolation::Overlap),
                    (
                        script::Witnesses::STALE_WRITE,
                        WorkQueueViolation::StaleWrite,
                    ),
                    (
                        script::Witnesses::TERMINAL_REOPENED,
                        WorkQueueViolation::TerminalReopened,
                    ),
                    (
                        script::Witnesses::ATTEMPT_ORDER,
                        WorkQueueViolation::AttemptOrder,
                    ),
                    (script::Witnesses::CAPACITY, WorkQueueViolation::Capacity),
                    (script::Witnesses::LOST_JOB, WorkQueueViolation::LostJob),
                    (
                        script::Witnesses::WRONG_WORKER,
                        WorkQueueViolation::WrongWorker,
                    ),
                ]
                .into_iter()
                .filter(|(bit, _)| row.witnesses.0 & bit != 0)
                .map(|(_, kind)| kind)
                .collect(),
            })
            .collect(),
    }
}
