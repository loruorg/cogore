//! Closed source and selected settings for the named-job teaching model.
//! These types do not mount the model or accept an untrusted challenge script.
use crate::path::{codec::decode_lab_integer_json, wire};
use schemars::{JsonSchema, Schema, SchemaGenerator, json_schema};
use serde::{Deserialize, Deserializer, Serialize, de};
use std::{borrow::Cow, collections::BTreeSet};
use ts_rs::TS;

pub const MAX_WORK_QUEUE_OPERATIONS: usize = 4096;

#[derive(Clone, Debug, PartialEq, Eq, thiserror::Error)]
#[error("{path}: {message}")]
pub struct WorkQueueError {
    pub path: String,
    pub message: String,
}
fn error(path: impl Into<String>, message: impl Into<String>) -> WorkQueueError {
    WorkQueueError {
        path: path.into(),
        message: message.into(),
    }
}
type Result<T> = std::result::Result<T, WorkQueueError>;

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, TS)]
#[serde(transparent)]
#[ts(type = "string")]
pub struct WorkQueueId(String);
impl WorkQueueId {
    pub fn new(value: impl Into<String>) -> Result<Self> {
        let value = value.into();
        let bytes = value.as_bytes();
        if !(1..=64).contains(&bytes.len())
            || !bytes[0].is_ascii_alphanumeric()
            || !bytes
                .iter()
                .all(|b| b.is_ascii_alphanumeric() || b"._-".contains(b))
        {
            return Err(error(
                "id",
                "Use 1 to 64 ASCII letters, digits, dots, underscores or hyphens. Start with a letter or digit.",
            ));
        }
        Ok(Self(value))
    }
    pub fn as_str(&self) -> &str {
        &self.0
    }
}
impl<'de> Deserialize<'de> for WorkQueueId {
    fn deserialize<D: Deserializer<'de>>(d: D) -> std::result::Result<Self, D::Error> {
        Self::new(String::deserialize(d)?).map_err(de::Error::custom)
    }
}
impl wire::UniqueKey for WorkQueueId {
    fn unique_key(&self) -> &str {
        self.as_str()
    }
}
impl JsonSchema for WorkQueueId {
    fn schema_name() -> Cow<'static, str> {
        "WorkQueueId".into()
    }
    fn json_schema(_: &mut SchemaGenerator) -> Schema {
        json_schema!({"type":"string","minLength":1,"maxLength":64,
            "pattern":"^[A-Za-z0-9][A-Za-z0-9._-]{0,63}$(?![\\s\\S])"})
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema, TS)]
#[serde(rename_all = "camelCase")]
pub enum WorkQueueKind {
    WorkQueue,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema, TS)]
#[serde(rename_all = "camelCase")]
pub enum ReservationMode {
    CompareAndSet,
    ReadThenWrite,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema, TS)]
#[serde(rename_all = "camelCase")]
pub enum CompletionMode {
    Receipt,
    JobId,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema, TS)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct WorkQueueSettings {
    #[serde(deserialize_with = "wire::uint::<_, 1, 256>")]
    #[schemars(range(min = 1, max = 256), extend("x-rejectNegativeZero" = true))]
    pub capacity_jobs: u64,
    #[serde(deserialize_with = "wire::uint::<_, 1, 60000>")]
    #[schemars(range(min = 1, max = 60000), extend("x-rejectNegativeZero" = true))]
    pub visibility_timeout_ms: u64,
    #[serde(deserialize_with = "wire::uint::<_, 1, 16>")]
    #[schemars(range(min = 1, max = 16), extend("x-rejectNegativeZero" = true))]
    pub max_attempts: u64,
    #[serde(deserialize_with = "wire::uint::<_, 0, 60000>")]
    #[schemars(range(min = 0, max = 60000), extend("x-rejectNegativeZero" = true))]
    pub retry_delay_ms: u64,
    #[serde(deserialize_with = "wire::uint::<_, 1, 8>")]
    #[schemars(range(min = 1, max = 8), extend("x-rejectNegativeZero" = true))]
    pub active_workers: u64,
    pub dead_letters: bool,
    pub reservation_mode: ReservationMode,
    pub completion_mode: CompletionMode,
}
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema, TS)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct WorkQueueSelection {
    pub settings: WorkQueueSettings,
}
impl WorkQueueSelection {
    pub fn parse_json(input: &[u8]) -> Result<Self> {
        decode(input)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema, TS)]
#[serde(deny_unknown_fields)]
pub struct WorkQueueRange {
    #[serde(deserialize_with = "wire::uint::<_, 0, 60000>")]
    #[schemars(range(min = 0, max = 60000), extend("x-rejectNegativeZero" = true))]
    pub min: u64,
    #[serde(deserialize_with = "wire::uint::<_, 0, 60000>")]
    #[schemars(range(min = 0, max = 60000), extend("x-rejectNegativeZero" = true))]
    pub max: u64,
}
impl WorkQueueRange {
    fn check(self, lower: u64, upper: u64) -> bool {
        lower <= self.min && self.min <= self.max && self.max <= upper
    }
    fn contains(self, value: u64) -> bool {
        (self.min..=self.max).contains(&value)
    }
}
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema, TS)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct WorkQueuePolicy {
    pub capacity_jobs: WorkQueueRange,
    pub visibility_timeout_ms: WorkQueueRange,
    pub max_attempts: WorkQueueRange,
    pub retry_delay_ms: WorkQueueRange,
    pub active_workers: WorkQueueRange,
    #[serde(deserialize_with = "wire::list::<_, _, 1, 2>")]
    #[schemars(length(min = 1, max = 2), extend("uniqueItems" = true))]
    pub dead_letters: Vec<bool>,
    #[serde(deserialize_with = "wire::list::<_, _, 1, 2>")]
    #[schemars(length(min = 1, max = 2), extend("uniqueItems" = true))]
    pub reservation_modes: Vec<ReservationMode>,
    #[serde(deserialize_with = "wire::list::<_, _, 1, 2>")]
    #[schemars(length(min = 1, max = 2), extend("uniqueItems" = true))]
    pub completion_modes: Vec<CompletionMode>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema, TS)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct WorkQueueBindings {
    pub producer_id: WorkQueueId,
    pub queue_id: WorkQueueId,
    #[serde(deserialize_with = "wire::unique_list::<_, _, 1, 8>")]
    #[schemars(length(min = 1, max = 8), extend("uniqueItems" = true))]
    pub worker_ids: Vec<WorkQueueId>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema, TS)]
#[serde(
    tag = "kind",
    rename_all = "camelCase",
    rename_all_fields = "camelCase",
    deny_unknown_fields
)]
pub enum WorkQueueAction {
    Enqueue {
        job_id: WorkQueueId,
    },
    Reserve {
        worker_id: WorkQueueId,
        reservation_id: WorkQueueId,
        #[serde(deserialize_with = "wire::uint::<_, 0, 60000>")]
        #[schemars(range(min = 0, max = 60000), extend("x-rejectNegativeZero" = true))]
        commit_delay_ms: u64,
    },
    Complete {
        worker_id: WorkQueueId,
        reservation_id: WorkQueueId,
    },
    Fail {
        worker_id: WorkQueueId,
        reservation_id: WorkQueueId,
    },
    PauseWorker {
        worker_id: WorkQueueId,
        #[serde(deserialize_with = "wire::uint::<_, 1, 60000>")]
        #[schemars(range(min = 1, max = 60000), extend("x-rejectNegativeZero" = true))]
        duration_ms: u64,
    },
}
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema, TS)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct WorkQueueOperation {
    pub id: WorkQueueId,
    #[serde(deserialize_with = "wire::uint::<_, 0, 600000>")]
    #[schemars(range(min = 0, max = 600000), extend("x-rejectNegativeZero" = true))]
    pub at_ms: u64,
    pub action: WorkQueueAction,
}
impl wire::UniqueKey for WorkQueueOperation {
    fn unique_key(&self) -> &str {
        self.id.as_str()
    }
}
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema, TS)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct WorkQueueExpected {
    #[serde(deserialize_with = "wire::unique_list::<_, _, 0, 256>")]
    #[schemars(length(min = 0, max = 256), extend("uniqueItems" = true))]
    pub completed: Vec<WorkQueueId>,
    #[serde(deserialize_with = "wire::unique_list::<_, _, 0, 256>")]
    #[schemars(length(min = 0, max = 256), extend("uniqueItems" = true))]
    pub dead_letters: Vec<WorkQueueId>,
}
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema, TS)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct WorkQueueSpec {
    pub kind: WorkQueueKind,
    #[serde(deserialize_with = "wire::uint::<_, 1, 1>")]
    #[schemars(range(min = 1, max = 1), extend("x-rejectNegativeZero" = true))]
    pub schema: u64,
    #[serde(deserialize_with = "wire::uint::<_, 0, 600000>")]
    #[schemars(range(min = 0, max = 600000), extend("x-rejectNegativeZero" = true))]
    pub horizon_ms: u64,
    pub bindings: WorkQueueBindings,
    #[serde(deserialize_with = "wire::unique_list::<_, _, 1, 256>")]
    #[schemars(length(min = 1, max = 256), extend("uniqueItems" = true))]
    pub jobs: Vec<WorkQueueId>,
    #[serde(deserialize_with = "wire::unique_list::<_, _, 1, 4096>")]
    #[schemars(length(min = 1, max = 4096), extend("x-uniqueBy" = "id"))]
    pub operations: Vec<WorkQueueOperation>,
    pub expected: WorkQueueExpected,
    pub defaults: WorkQueueSettings,
    pub policy: WorkQueuePolicy,
}

fn decode<T: serde::de::DeserializeOwned>(input: &[u8]) -> Result<T> {
    decode_lab_integer_json(input, MAX_WORK_QUEUE_OPERATIONS)
        .map_err(|e| error("workQueue", e.message))
}

impl WorkQueueSpec {
    pub fn parse_json(input: &[u8]) -> Result<Self> {
        let spec: Self = decode(input)?;
        spec.validate()?;
        Ok(spec)
    }

    /// Call this for programmatically constructed source as well as raw input.
    pub fn validate(&self) -> Result<()> {
        // Reject large typed collections before allocating their encoded copy.
        if !(1..=256).contains(&self.jobs.len())
            || !(1..=8).contains(&self.bindings.worker_ids.len())
            || !(1..=MAX_WORK_QUEUE_OPERATIONS).contains(&self.operations.len())
            || self.expected.completed.len() > 256
            || self.expected.dead_letters.len() > 256
            || !(1..=2).contains(&self.policy.dead_letters.len())
            || !(1..=2).contains(&self.policy.reservation_modes.len())
            || !(1..=2).contains(&self.policy.completion_modes.len())
        {
            return Err(error("workQueue", "A source array is outside its bounds."));
        }
        // Recheck scalar, array and unique-key bounds for Rust callers.
        let encoded = serde_json::to_vec(self).map_err(|e| error("workQueue", e.to_string()))?;
        let _: Self = decode(&encoded)?;
        let b = &self.bindings;
        let actors: Vec<_> = [&b.producer_id, &b.queue_id]
            .into_iter()
            .chain(&b.worker_ids)
            .collect();
        let mut actor_ids = BTreeSet::new();
        if actors
            .iter()
            .any(|id| !crate::is_valid_board_id(id.as_str()) || !actor_ids.insert(id.as_str()))
        {
            return Err(error(
                "bindings",
                "Each actor needs a distinct valid board part ID.",
            ));
        }
        let p = &self.policy;
        if !p.capacity_jobs.check(1, 256)
            || !p.visibility_timeout_ms.check(1, 60_000)
            || !p.max_attempts.check(1, 16)
            || !p.retry_delay_ms.check(0, 60_000)
            || !p.active_workers.check(1, b.worker_ids.len() as u64)
            || duplicates(&p.dead_letters)
            || duplicates(&p.reservation_modes)
            || duplicates(&p.completion_modes)
        {
            return Err(error(
                "policy",
                "The allowed settings are empty, repeated or outside their bounds.",
            ));
        }
        self.check_settings(&self.defaults)?;
        let jobs: BTreeSet<_> = self.jobs.iter().collect();
        let mut expected = BTreeSet::new();
        for id in self
            .expected
            .completed
            .iter()
            .chain(&self.expected.dead_letters)
        {
            if !jobs.contains(id) || !expected.insert(id) {
                return Err(error(
                    "expected",
                    "Expected jobs must be declared once in only one terminal state.",
                ));
            }
        }
        let mut calls = BTreeSet::new();
        let mut previous_time = 0;
        for (index, operation) in self.operations.iter().enumerate() {
            let path = format!("operations[{index}]");
            if operation.at_ms < previous_time || operation.at_ms > self.horizon_ms {
                return Err(error(
                    path,
                    "Operations must stay in time order within the fixed horizon.",
                ));
            }
            previous_time = operation.at_ms;
            match &operation.action {
                WorkQueueAction::Enqueue { job_id } => {
                    if !jobs.contains(job_id) {
                        return Err(error(path, "The job is not declared."));
                    }
                }
                WorkQueueAction::Reserve {
                    worker_id,
                    reservation_id,
                    commit_delay_ms,
                } => {
                    check_worker(b, worker_id, &path)?;
                    if !calls.insert(reservation_id) {
                        return Err(error(path, "The reservation ID is repeated."));
                    }
                    operation
                        .at_ms
                        .checked_add(*commit_delay_ms)
                        .ok_or_else(|| error(&path, "The commit time exceeds its bound."))?;
                }
                WorkQueueAction::Complete {
                    worker_id,
                    reservation_id,
                }
                | WorkQueueAction::Fail {
                    worker_id,
                    reservation_id,
                } => {
                    check_worker(b, worker_id, &path)?;
                    if !calls.contains(reservation_id) {
                        return Err(error(
                            path,
                            "The callback must name an earlier reservation call.",
                        ));
                    }
                }
                WorkQueueAction::PauseWorker {
                    worker_id,
                    duration_ms,
                } => {
                    check_worker(b, worker_id, &path)?;
                    operation
                        .at_ms
                        .checked_add(*duration_ms)
                        .ok_or_else(|| error(&path, "The pause time exceeds its bound."))?;
                }
            }
        }
        Ok(())
    }

    /// Selection cannot replace protected work, bindings, expected jobs or time.
    pub fn select(&self, selection: &WorkQueueSelection) -> Result<WorkQueueSettings> {
        self.validate()?;
        let encoded =
            serde_json::to_vec(selection).map_err(|e| error("selection", e.to_string()))?;
        let checked = WorkQueueSelection::parse_json(&encoded)?;
        self.check_settings(&checked.settings)?;
        Ok(checked.settings)
    }
    fn check_settings(&self, s: &WorkQueueSettings) -> Result<()> {
        let p = &self.policy;
        if !p.capacity_jobs.contains(s.capacity_jobs)
            || !p.visibility_timeout_ms.contains(s.visibility_timeout_ms)
            || !p.max_attempts.contains(s.max_attempts)
            || !p.retry_delay_ms.contains(s.retry_delay_ms)
            || !p.active_workers.contains(s.active_workers)
            || !p.dead_letters.contains(&s.dead_letters)
            || !p.reservation_modes.contains(&s.reservation_mode)
            || !p.completion_modes.contains(&s.completion_mode)
        {
            return Err(error(
                "settings",
                "A selected setting is outside the authored policy.",
            ));
        }
        Ok(())
    }
}
fn duplicates<T: PartialEq>(values: &[T]) -> bool {
    values
        .iter()
        .enumerate()
        .any(|(at, value)| values[..at].contains(value))
}
fn check_worker(bindings: &WorkQueueBindings, id: &WorkQueueId, path: &str) -> Result<()> {
    if !bindings.worker_ids.contains(id) {
        return Err(error(path, "The worker is not declared."));
    }
    Ok(())
}
