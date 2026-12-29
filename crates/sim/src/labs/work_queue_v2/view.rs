use super::{machine::WorkQueueMachineV2, output::*, state::*};
use cogore_content::work_queue_v2::WorkQueueError;
use std::{collections::BTreeSet, io::Write};

impl WorkQueueMachineV2 {
    pub(super) fn row_view(&self, job: Job, row: &Row) -> WorkQueueRowViewV2 {
        let (state, receipt) = match row.state {
            RowState::Ready => (WorkQueueRowStateV2::Ready, None),
            RowState::Leased(r) => (WorkQueueRowStateV2::Leased, Some(r)),
            RowState::RetryWait(c) => (WorkQueueRowStateV2::RetryWait, Some(c.receipt)),
            RowState::Exhausted(c) => (
                WorkQueueRowStateV2::ExhaustedPendingRetention,
                Some(c.receipt),
            ),
            RowState::Completed(r) => (WorkQueueRowStateV2::Completed, Some(r)),
            RowState::DeadLetter(c) => (WorkQueueRowStateV2::DeadLetter, Some(c.receipt)),
        };
        WorkQueueRowViewV2 {
            job_id: self.design.source().jobs[job].as_str().into(),
            state: if row.pending.is_some() {
                WorkQueueRowStateV2::Provisional
            } else {
                state
            },
            attempts: row.attempts,
            generation: row.generation,
            receipt: receipt.map(|value| self.receipt(value)),
        }
    }
    fn node_view(&self, actor: Actor) -> WorkQueueNodeViewV2 {
        let mut view = WorkQueueNodeViewV2 {
            actor_id: self.graph().nodes[actor].id.as_str().into(),
            role: self.graph().nodes[actor].settings.role(),
            ready_jobs: Vec::new(),
            capacity_jobs: Vec::new(),
            rows: Vec::new(),
            direct_receipts: Vec::new(),
            retained: Vec::new(),
            timers: Vec::new(),
            paused_until_ms: None,
        };
        match &self.nodes[actor] {
            NodeState::Producer => {}
            NodeState::Worker { paused_until } => view.paused_until_ms = Some(*paused_until),
            NodeState::Inbox(inbox) => {
                view.ready_jobs = inbox
                    .ready
                    .iter()
                    .map(|candidate| self.design.source().jobs[candidate.job].as_str().into())
                    .collect();
                view.capacity_jobs = inbox
                    .tokens
                    .iter()
                    .enumerate()
                    .filter(|(_, value)| **value)
                    .map(|(job, _)| self.design.source().jobs[job].as_str().into())
                    .collect();
                view.direct_receipts = inbox
                    .direct
                    .values()
                    .map(|receipt| self.receipt(*receipt))
                    .collect();
            }
            NodeState::Dispatcher { rows } | NodeState::Store { rows, .. } => {
                view.rows = rows
                    .iter()
                    .enumerate()
                    .filter(|(_, row)| {
                        row.generation > 0 || row.state != RowState::Ready || row.pending.is_some()
                    })
                    .map(|(job, row)| self.row_view(job, row))
                    .collect();
                if let NodeState::Store { retained, .. } = &self.nodes[actor] {
                    view.retained = retained
                        .iter()
                        .flatten()
                        .map(|closure| self.receipt(closure.receipt))
                        .collect();
                }
            }
            NodeState::Timer { slots } => {
                view.timers = slots
                    .iter()
                    .flatten()
                    .map(|slot| WorkQueueTimerViewV2 {
                        receipt: self.receipt(slot.closure.receipt),
                        due_ms: slot.due,
                        emitted: slot.emitted,
                    })
                    .collect();
            }
        }
        view
    }
    fn unsettled(&self) -> bool {
        self.events.values().any(|event| match event {
            Event::Expiry(receipt) => match &self.nodes[receipt.authority] {
                NodeState::Inbox(inbox) => inbox.direct.values().any(|value| value == receipt),
                NodeState::Dispatcher { rows } | NodeState::Store { rows, .. } => {
                    rows[receipt.job].state == RowState::Leased(*receipt)
                }
                _ => false,
            },
            _ => true,
        }) || self.nodes.iter().any(|node| match node {
            NodeState::Inbox(inbox) => !inbox.direct.is_empty(),
            NodeState::Dispatcher { rows } | NodeState::Store { rows, .. } => {
                rows.iter().any(|row| {
                    row.pending.is_some()
                        || matches!(
                            row.state,
                            RowState::Leased(_) | RowState::RetryWait(_) | RowState::Exhausted(_)
                        )
                })
            }
            NodeState::Timer { slots } => slots.iter().flatten().any(|slot| !slot.emitted),
            _ => false,
        })
    }
    pub fn view(&self) -> WorkQueueResultV2 {
        let names = |flags: &[bool]| -> Vec<String> {
            flags
                .iter()
                .enumerate()
                .filter(|(_, value)| **value)
                .map(|(job, _)| self.design.source().jobs[job].as_str().to_owned())
                .collect()
        };
        let completed = names(&self.completed);
        let dead_letters = names(&self.retained);
        let actual_complete: BTreeSet<_> = completed.iter().map(String::as_str).collect();
        let actual_retained: BTreeSet<_> = dead_letters.iter().map(String::as_str).collect();
        let expected_complete: BTreeSet<_> = self
            .design
            .source()
            .expected
            .completed
            .iter()
            .map(|id| id.as_str())
            .collect();
        let expected_retained: BTreeSet<_> = self
            .design
            .source()
            .expected
            .dead_letters
            .iter()
            .map(|id| id.as_str())
            .collect();
        let ended = matches!(
            self.stop,
            WorkQueueStopV2::Exhausted | WorkQueueStopV2::Horizon
        );
        let unsettled = self.unsettled();
        let mut witnesses = self.witnesses.clone();
        if ended
            && !unsettled
            && self
                .inbox()
                .tokens
                .iter()
                .enumerate()
                .any(|(job, value)| *value && (self.completed[job] || self.retained[job]))
        {
            witnesses.insert(WorkQueueWitnessV2::CapacityLeak);
        }
        let passed = ended
            && !unsettled
            && witnesses.is_empty()
            && self.inbox().occupancy() == 0
            && actual_complete == expected_complete
            && actual_retained == expected_retained;
        WorkQueueResultV2 {
            model: WorkQueueModelVersionV2::V2,
            time_ms: self.key.time,
            cursor: self.cursor(),
            stop: self.stop,
            passed,
            processing_attempts: self.attempts,
            completed,
            dead_letters,
            witnesses: witnesses.into_iter().collect(),
            nodes: (0..self.nodes.len())
                .map(|actor| self.node_view(actor))
                .collect(),
            trace: self.trace.clone(),
        }
    }
}

struct BoundedBytes(Vec<u8>);
impl Write for BoundedBytes {
    fn write(&mut self, bytes: &[u8]) -> std::io::Result<usize> {
        const LIMIT: usize = 32 * 1024 * 1024;
        if bytes.len() > LIMIT - self.0.len() {
            return Err(std::io::Error::other("Queue V2 output exceeds 32 MiB."));
        }
        self.0.extend_from_slice(bytes);
        Ok(bytes.len())
    }
    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}
impl WorkQueueResultV2 {
    pub fn encode_json(&self) -> Result<String, WorkQueueError> {
        let mut writer = BoundedBytes(Vec::new());
        let error = |e: serde_json::Error| WorkQueueError {
            path: "workQueueV2.output".into(),
            message: e.to_string(),
        };
        serde_json::to_writer(&mut writer, self).map_err(error)?;
        String::from_utf8(writer.0).map_err(|e| WorkQueueError {
            path: "workQueueV2.output".into(),
            message: e.to_string(),
        })
    }
}
