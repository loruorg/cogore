use super::*;
use crate::path::wire;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;
use ts_rs::TS;

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema, TS)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct WorkQueueDefaultsV2 {
    pub inbox: WorkQueueInboxSettingsV2,
    pub dispatcher: WorkQueueDispatcherSettingsV2,
    pub timer: WorkQueueTimerSettingsV2,
}
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema, TS)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct WorkQueueTopologyPolicyV2 {
    #[serde(deserialize_with = "wire::unique_list::<_, _, 3, 6>")]
    #[schemars(length(min = 3, max = 6), extend("uniqueItems" = true))]
    pub allowed_roles: Vec<WorkQueueActorRoleV2>,
    #[serde(deserialize_with = "wire::uint::<_, 3, 24>")]
    #[schemars(range(min = 3, max = 24), extend("x-rejectNegativeZero" = true))]
    pub max_parts: u64,
    #[serde(deserialize_with = "wire::uint::<_, 0, 64>")]
    #[schemars(range(min = 0, max = 64), extend("x-rejectNegativeZero" = true))]
    pub max_links: u64,
    pub capacity_jobs: WorkQueueRange,
    pub max_attempts: WorkQueueRange,
    pub visibility_timeout_ms: WorkQueueRange,
    pub retry_delay_ms: WorkQueueRange,
}
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema, TS)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct WorkQueueSpecV2 {
    pub kind: WorkQueueKind,
    #[serde(deserialize_with = "wire::uint::<_, 2, 2>")]
    #[schemars(range(min = 2, max = 2), extend("x-rejectNegativeZero" = true))]
    pub schema: u64,
    #[serde(deserialize_with = "wire::uint::<_, 0, 600000>")]
    #[schemars(range(min = 0, max = 600000), extend("x-rejectNegativeZero" = true))]
    pub horizon_ms: u64,
    pub bindings: WorkQueueBindingsV2,
    #[serde(deserialize_with = "wire::unique_list::<_, _, 1, 256>")]
    #[schemars(length(min = 1, max = 256), extend("uniqueItems" = true))]
    pub jobs: Vec<WorkQueueId>,
    #[serde(deserialize_with = "wire::unique_list::<_, _, 1, 4096>")]
    #[schemars(length(min = 1, max = 4096), extend("x-uniqueBy" = "id"))]
    pub operations: Vec<WorkQueueOperation>,
    pub expected: WorkQueueExpected,
    pub defaults: WorkQueueDefaultsV2,
    pub policy: WorkQueueTopologyPolicyV2,
}

impl WorkQueueSpecV2 {
    /// Parse the original JSON bytes before a generic Value can lose evidence.
    pub fn parse_json(raw: &[u8]) -> Result<Self> {
        let source: Self = decode(raw)?;
        source.validate()?;
        Ok(source)
    }
    /// Recheck bounds and source relationships for typed Rust callers as well.
    pub fn validate(&self) -> Result<()> {
        if !(1..=MAX_WORK_QUEUE_V2_JOBS).contains(&self.jobs.len())
            || !(1..=MAX_WORK_QUEUE_V2_OPERATIONS).contains(&self.operations.len())
            || !(1..=8).contains(&self.bindings.worker_ids.len())
            || self.expected.completed.len() > MAX_WORK_QUEUE_V2_JOBS
            || self.expected.dead_letters.len() > MAX_WORK_QUEUE_V2_JOBS
            || !(3..=6).contains(&self.policy.allowed_roles.len())
        {
            return Err(error("source", "A source array exceeds its bound."));
        }
        let encoded = serde_json::to_vec(self).map_err(|e| error("source", e.to_string()))?;
        let _: Self = decode(&encoded)?;
        let mut actors = BTreeSet::new();
        for actor in [&self.bindings.producer_id, &self.bindings.queue_id]
            .into_iter()
            .chain(&self.bindings.worker_ids)
        {
            if !crate::is_valid_board_id(actor.as_str()) || !actors.insert(actor) {
                return Err(error("bindings", "Use distinct valid board actor IDs."));
            }
        }
        let policy = &self.policy;
        if ![
            WorkQueueActorRoleV2::Producer,
            WorkQueueActorRoleV2::Worker,
            WorkQueueActorRoleV2::Inbox,
        ]
        .iter()
        .all(|role| policy.allowed_roles.contains(role))
            || policy.max_parts < actors.len() as u64
        {
            return Err(error(
                "policy",
                "The policy must permit all protected actors.",
            ));
        }
        for (name, range, min, max) in [
            ("capacityJobs", policy.capacity_jobs, 1, 256),
            ("maxAttempts", policy.max_attempts, 1, 16),
            (
                "visibilityTimeoutMs",
                policy.visibility_timeout_ms,
                1,
                60000,
            ),
            ("retryDelayMs", policy.retry_delay_ms, 0, 60000),
        ] {
            if range.min < min || range.max > max || range.min > range.max {
                return Err(error(
                    format!("policy.{name}"),
                    "The range is outside its bound.",
                ));
            }
        }
        // Defaults remain closed even when a role is not available in this stage.
        for settings in [
            WorkQueueNodeSettingsV2::Inbox(self.defaults.inbox.clone()),
            WorkQueueNodeSettingsV2::Dispatcher(self.defaults.dispatcher.clone()),
            WorkQueueNodeSettingsV2::Timer(self.defaults.timer.clone()),
        ] {
            self.check_numeric_settings(&settings)?;
        }

        let jobs: BTreeSet<_> = self.jobs.iter().collect();
        let mut expected = BTreeSet::new();
        for job in self
            .expected
            .completed
            .iter()
            .chain(&self.expected.dead_letters)
        {
            if !jobs.contains(job) || !expected.insert(job) {
                return Err(error(
                    "expected",
                    "Each job needs exactly one expected terminal state.",
                ));
            }
        }
        if expected != jobs {
            return Err(error(
                "expected",
                "Expected terminal sets must cover all source jobs.",
            ));
        }
        let mut calls = BTreeSet::new();
        let mut previous = 0;
        for (index, operation) in self.operations.iter().enumerate() {
            let path = format!("operations[{index}]");
            if operation.at_ms < previous || operation.at_ms > self.horizon_ms {
                return Err(error(
                    path,
                    "Operations must stay in time order within the horizon.",
                ));
            }
            previous = operation.at_ms;
            match &operation.action {
                WorkQueueAction::Enqueue { job_id } => {
                    if !jobs.contains(job_id) {
                        return Err(error(path, "The job is not declared."));
                    }
                }
                WorkQueueAction::Reserve {
                    worker_id,
                    reservation_id,
                    ..
                } => {
                    self.check_worker(worker_id, &path)?;
                    if !calls.insert(reservation_id) {
                        return Err(error(path, "Each reservation call needs a distinct ID."));
                    }
                }
                WorkQueueAction::Complete {
                    worker_id,
                    reservation_id,
                }
                | WorkQueueAction::Fail {
                    worker_id,
                    reservation_id,
                } => {
                    self.check_worker(worker_id, &path)?;
                    if !calls.contains(reservation_id) {
                        return Err(error(
                            path,
                            "A callback must name an earlier reservation call.",
                        ));
                    }
                }
                WorkQueueAction::PauseWorker { worker_id, .. } => {
                    self.check_worker(worker_id, &path)?
                }
            }
        }
        Ok(())
    }
    fn check_worker(&self, worker: &WorkQueueId, path: &str) -> Result<()> {
        if !self.bindings.worker_ids.contains(worker) {
            return Err(error(path, "The worker is not declared."));
        }
        Ok(())
    }
    pub fn check_node_settings(&self, settings: &WorkQueueNodeSettingsV2) -> Result<()> {
        if !self.policy.allowed_roles.contains(&settings.role()) {
            return Err(error(
                "board.parts",
                "This role is outside the source policy.",
            ));
        }
        self.check_numeric_settings(settings)
    }
    fn check_numeric_settings(&self, settings: &WorkQueueNodeSettingsV2) -> Result<()> {
        let fits = |range: WorkQueueRange, value: u64| range.min <= value && value <= range.max;
        let p = &self.policy;
        let valid = match settings {
            WorkQueueNodeSettingsV2::Inbox(s) => {
                fits(p.capacity_jobs, s.capacity_jobs) && fits(p.max_attempts, s.max_attempts)
            }
            WorkQueueNodeSettingsV2::Dispatcher(s) => {
                fits(p.visibility_timeout_ms, s.visibility_timeout_ms)
            }
            WorkQueueNodeSettingsV2::Timer(s) => fits(p.retry_delay_ms, s.retry_delay_ms),
            WorkQueueNodeSettingsV2::Producer
            | WorkQueueNodeSettingsV2::Worker
            | WorkQueueNodeSettingsV2::Store => true,
        };
        if !valid {
            return Err(error(
                "settings",
                "The setting is outside the source policy.",
            ));
        }
        Ok(())
    }
}
