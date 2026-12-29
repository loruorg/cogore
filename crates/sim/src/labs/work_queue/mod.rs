//! Checked named-job host. The browser receives views, never executable snapshots.
mod board;
mod output;
mod script;
// The safe queue is also the independently tested reference for the teaching script.
#[allow(dead_code)]
mod state;
mod workload;

pub use output::*;

use crate::{
    LabAnomaly, LabAnomalyKind, LabKind, LabResult, LabStep, LabValue, SimError, SimInput,
    resources::Resources,
};
use cogore_content::{LabSpec, work_queue::WorkQueueSpec};
use schemars::JsonSchema;
use serde::Serialize;
use std::{collections::BTreeMap, io::Write, sync::Arc};
use ts_rs::TS;

const MAX_OUTPUT_BYTES: usize = 32 * 1024 * 1024;

#[derive(Clone, Debug, PartialEq, Eq, Serialize, JsonSchema, TS)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct WorkQueueView {
    #[schemars(length(min = 64, max = 64), regex(pattern = "^[0-9a-f]{64}$"))]
    pub input_hash: String,
    pub result: WorkQueueResult,
}

struct BoundedBytes(Vec<u8>);
impl Write for BoundedBytes {
    fn write(&mut self, bytes: &[u8]) -> std::io::Result<usize> {
        if bytes.len() > MAX_OUTPUT_BYTES - self.0.len() {
            return Err(std::io::Error::other("Queue output exceeds 32 MiB."));
        }
        self.0.extend_from_slice(bytes);
        Ok(bytes.len())
    }
    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}
impl WorkQueueView {
    /// Apply the wire bound while encoding, before an oversized buffer is created.
    pub fn encode_json(&self) -> Result<String, SimError> {
        let mut bytes = BoundedBytes(Vec::new());
        serde_json::to_writer(&mut bytes, self).map_err(invalid)?;
        String::from_utf8(bytes.0).map_err(invalid)
    }
}
fn invalid(error: impl std::fmt::Display) -> SimError {
    SimError::Invalid(error.to_string())
}
fn model_error(error: script::Error) -> SimError {
    invalid(format!("Queue model rejected the operation: {error:?}."))
}

struct HashWriter(blake3::Hasher);
impl Write for HashWriter {
    fn write(&mut self, bytes: &[u8]) -> std::io::Result<usize> {
        self.0.update(bytes);
        Ok(bytes.len())
    }
    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}

/// A session binds one checked board, protected workload and exact run identity.
/// Replacing the design requires a new session. Scrub does not change live state.
pub struct WorkQueueSession {
    design: board::CheckedWorkQueueDesign,
    source: Arc<WorkQueueSpec>,
    script: script::Script,
    input_hash: String,
}
impl WorkQueueSession {
    pub(crate) fn open(input: &SimInput, data: &Resources) -> Result<Self, SimError> {
        crate::physical_version::check(input)?;
        if input.level.sim_version != crate::SIM_VERSION
            || input.level.price_table != data.prices.version
            || input.board.price_table != data.prices.version
        {
            return Err(invalid(
                "Queue simulation and price versions must match the loaded resources.",
            ));
        }
        cogore_content::validate_level(&input.level, &data.catalog).map_err(invalid)?;
        if input.options.sandbox || input.answer.is_some() || !input.checkpoints.is_empty() {
            return Err(invalid(
                "Queue runs do not accept sandbox, puzzle answers or board checkpoints.",
            ));
        }
        let LabSpec::WorkQueue { source } = crate::lab_report::selected(input)? else {
            return Err(invalid("This level has no work queue model."));
        };
        let design = board::compile_board(source, &input.board, &data.catalog).map_err(invalid)?;
        let derived = Arc::new(
            workload::derive(design.source(), input.seed, &input.level.events).map_err(invalid)?,
        );
        let script = script::Script::new(Arc::clone(&derived), design.selection().clone())
            .map_err(model_error)?;
        let mut canonical = input.clone();
        canonical.board = design.board().clone();
        canonical.options.normalize_display_for_hash();
        // A redundant copy of the protected source is not a separate design choice.
        canonical.lab = None;
        let mut digest = HashWriter(blake3::Hasher::new());
        digest.0.update(b"cogore/work-queue/checked-input/v1\0");
        crate::canonical_hash::canonical(
            &mut digest,
            &(
                crate::SIM_VERSION,
                WorkQueueModelVersion::V1,
                &canonical,
                design.selection(),
                &data.catalog,
                &data.prices,
            ),
        )
        .map_err(invalid)?;
        Ok(Self {
            design,
            source: derived,
            script,
            input_hash: digest.0.finalize().to_hex().to_string(),
        })
    }
    pub fn time_ms(&self) -> u64 {
        self.script.time_ms()
    }
    pub fn cursor(&self) -> u32 {
        self.script.trace().len() as u32
    }
    pub fn input_hash(&self) -> &str {
        &self.input_hash
    }
    pub fn step(&mut self, count: u16) -> Result<u16, SimError> {
        self.script.step(count).map_err(model_error)
    }
    pub fn finish(&mut self) -> Result<(), SimError> {
        while self.step(256)? != 0 {}
        Ok(())
    }
    pub fn view(&self) -> WorkQueueView {
        self.present(self.script.snapshot())
    }
    pub fn scrub(&self, cursor: u32) -> Result<WorkQueueView, SimError> {
        Ok(self.present(self.script.scrub(cursor).map_err(model_error)?))
    }
    fn present(&self, snapshot: script::Snapshot) -> WorkQueueView {
        WorkQueueView {
            input_hash: self.input_hash.clone(),
            result: output::view(&self.source, &self.design.selection().settings, snapshot),
        }
    }
    pub(crate) fn report_result(&self) -> LabResult {
        let view = self.view().result;
        let mut result = super::empty(LabKind::WorkQueue);
        result.complete = matches!(
            view.status,
            WorkQueueRunStatus::Exhausted | WorkQueueRunStatus::Horizon
        );
        result.pass = view.pass;
        result.metrics.lost_writes = view.metrics.lost;
        result.steps = view
            .trace
            .iter()
            .map(|row| {
                let mut state = BTreeMap::new();
                let actor = match &row.event.action {
                    WorkQueueEventAction::Authored { operation_id } => {
                        state.insert(
                            "operationId".into(),
                            LabValue::Text(operation_id.as_str().into()),
                        );
                        let operation = self
                            .source
                            .operations
                            .iter()
                            .find(|op| op.id == *operation_id)
                            .expect("bound operation");
                        match &operation.action {
                            cogore_content::work_queue::WorkQueueAction::Enqueue { job_id } => {
                                state
                                    .insert("jobId".into(), LabValue::Text(job_id.as_str().into()));
                                self.source.bindings.producer_id.as_str()
                            }
                            cogore_content::work_queue::WorkQueueAction::Reserve {
                                worker_id,
                                reservation_id,
                                ..
                            }
                            | cogore_content::work_queue::WorkQueueAction::Complete {
                                worker_id,
                                reservation_id,
                            }
                            | cogore_content::work_queue::WorkQueueAction::Fail {
                                worker_id,
                                reservation_id,
                            } => {
                                state.insert(
                                    "reservationId".into(),
                                    LabValue::Text(reservation_id.as_str().into()),
                                );
                                worker_id.as_str()
                            }
                            cogore_content::work_queue::WorkQueueAction::PauseWorker {
                                worker_id,
                                ..
                            } => worker_id.as_str(),
                        }
                    }
                    WorkQueueEventAction::Commit {
                        reservation_id,
                        worker_id,
                    } => {
                        state.insert(
                            "reservationId".into(),
                            LabValue::Text(reservation_id.as_str().into()),
                        );
                        worker_id.as_str()
                    }
                    WorkQueueEventAction::Expiry { job_id }
                    | WorkQueueEventAction::Retry { job_id } => {
                        state.insert("jobId".into(), LabValue::Text(job_id.as_str().into()));
                        self.source.bindings.queue_id.as_str()
                    }
                };
                if let WorkQueueOutcome::Reserved { receipt } = &row.outcome {
                    state.insert(
                        "jobId".into(),
                        LabValue::Text(receipt.job_id.as_str().into()),
                    );
                    state.insert(
                        "workerId".into(),
                        LabValue::Text(receipt.worker_id.as_str().into()),
                    );
                    state.insert(
                        "attempt".into(),
                        LabValue::Number(f64::from(receipt.attempt)),
                    );
                }
                let action = outcome_key(&row.outcome);
                LabStep {
                    step: row.cursor - 1,
                    time_ms: row.event.at_ms as f64,
                    actor: actor.into(),
                    action: action.into(),
                    text_key: format!("lab.workQueue.{action}"),
                    state,
                }
            })
            .collect();
        for row in &view.trace {
            for violation in &row.violations {
                let step = &result.steps[(row.cursor - 1) as usize];
                let mut actors = vec![step.actor.clone()];
                if let Some(LabValue::Text(job)) = step.state.get("jobId") {
                    actors.push(job.clone());
                }
                result.anomalies.push(LabAnomaly {
                    kind: LabAnomalyKind::InvariantViolation,
                    step: row.cursor - 1,
                    actors,
                    text_key: format!("lab.workQueue.{}", violation_key(*violation)),
                });
            }
        }
        // Expected terminal sets and unfinished jobs are hard checks even without a bad write.
        if !view.pass && result.anomalies.is_empty() {
            let jobs = view
                .jobs
                .iter()
                .filter(|job| {
                    let completed = self.source.expected.completed.contains(&job.id);
                    let dead = self.source.expected.dead_letters.contains(&job.id);
                    (completed && !matches!(job.state, WorkQueueJobState::Completed { .. }))
                        || (dead && !matches!(job.state, WorkQueueJobState::DeadLetter { .. }))
                        || (!completed
                            && !dead
                            && !matches!(job.state, WorkQueueJobState::NotEnqueued { .. }))
                })
                .map(|job| job.id.as_str().to_owned())
                .collect();
            result.anomalies.push(LabAnomaly {
                kind: LabAnomalyKind::InvariantViolation,
                step: view.cursor.saturating_sub(1),
                actors: jobs,
                text_key: "lab.workQueue.expectedOutcome".into(),
            });
        }
        result
    }
}
fn outcome_key(value: &WorkQueueOutcome) -> &'static str {
    match value {
        WorkQueueOutcome::Enqueued {} => "enqueued",
        WorkQueueOutcome::Duplicate {} => "duplicate",
        WorkQueueOutcome::ReserveStarted {} => "reserveStarted",
        WorkQueueOutcome::Reserved { .. } => "reserved",
        WorkQueueOutcome::Empty {} => "empty",
        WorkQueueOutcome::Completed {} => "completed",
        WorkQueueOutcome::AlreadyCompleted {} => "alreadyCompleted",
        WorkQueueOutcome::Retry {} => "retry",
        WorkQueueOutcome::DeadLetter {} => "deadLetter",
        WorkQueueOutcome::Lost {} => "lost",
        WorkQueueOutcome::Expired {} => "expired",
        WorkQueueOutcome::RetryReady {} => "retryReady",
        WorkQueueOutcome::Paused {} => "paused",
        WorkQueueOutcome::Rejected { .. } => "rejected",
    }
}
fn violation_key(value: WorkQueueViolation) -> &'static str {
    match value {
        WorkQueueViolation::Overlap => "overlap",
        WorkQueueViolation::StaleWrite => "staleWrite",
        WorkQueueViolation::TerminalReopened => "terminalReopened",
        WorkQueueViolation::AttemptOrder => "attemptOrder",
        WorkQueueViolation::Capacity => "capacity",
        WorkQueueViolation::LostJob => "lostJob",
        WorkQueueViolation::WrongWorker => "wrongWorker",
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn output_writer_rejects_before_it_crosses_the_bound() {
        let mut out = BoundedBytes(vec![0; MAX_OUTPUT_BYTES - 2]);
        assert_eq!(out.write(b"ab").unwrap(), 2);
        assert!(out.write(b"c").is_err());
        assert_eq!(out.0.len(), MAX_OUTPUT_BYTES);
    }
}
