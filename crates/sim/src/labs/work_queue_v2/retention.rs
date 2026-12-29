use super::{machine::WorkQueueMachineV2, output::*, state::*};
use cogore_content::work_queue_v2::{
    WorkQueueActorRoleV2, WorkQueueNodeSettingsV2, WorkQueuePortV2,
};

impl WorkQueueMachineV2 {
    pub(super) fn schedule_retry(&mut self, actor: Actor, closure: Closure) {
        let WorkQueueNodeSettingsV2::Timer(settings) = &self.graph().nodes[actor].settings else {
            unreachable!("checked Timer route")
        };
        let due = self.key.time + settings.retry_delay_ms as u32;
        let NodeState::Timer { slots } = &mut self.nodes[actor] else {
            unreachable!("checked Timer role")
        };
        if let Some(previous) = slots[closure.receipt.job] {
            if previous.closure == closure {
                self.outcome = WorkQueueOutcomeV2::Duplicate;
                return;
            }
            let old = previous.closure.receipt;
            let new = closure.receipt;
            if old.authority == new.authority && new.generation < old.generation {
                self.outcome = WorkQueueOutcomeV2::AlreadyClosed;
                return;
            }
            if old.authority != new.authority
                || new.generation == old.generation
                || !previous.emitted
            {
                self.outcome = WorkQueueOutcomeV2::Conflict;
                self.record_witness(WorkQueueWitnessV2::Conflict);
                return;
            }
        }
        let slot = TimerSlot {
            closure,
            due,
            emitted: false,
        };
        slots[closure.receipt.job] = Some(slot);
        self.later(
            due,
            1,
            Event::Timer {
                actor,
                job: closure.receipt.job,
                slot,
            },
        );
        self.outcome = WorkQueueOutcomeV2::Scheduled;
    }
    pub(super) fn timer_due(&mut self, actor: Actor, job: Job, slot: TimerSlot) {
        let NodeState::Timer { slots } = &mut self.nodes[actor] else {
            unreachable!("Timer deadline role")
        };
        if slots[job] != Some(slot) || slot.emitted {
            self.outcome = WorkQueueOutcomeV2::AlreadyClosed;
            return;
        }
        slots[job] = Some(TimerSlot {
            emitted: true,
            ..slot
        });
        self.send(actor, WorkQueuePortV2::Ready, Message::Ready(slot.closure));
    }
    pub(super) fn return_ready(&mut self, closure: Closure) {
        let job = closure.receipt.job;
        let candidate = Candidate {
            job,
            closure: Some(closure),
        };
        if !self.inbox().admitted[job] || !self.inbox().tokens[job] {
            self.outcome = WorkQueueOutcomeV2::Conflict;
            self.record_witness(WorkQueueWitnessV2::Conflict);
            return;
        }
        if let Some(previous) = self
            .inbox()
            .ready
            .iter()
            .find(|candidate| candidate.job == job)
        {
            if *previous == candidate {
                self.outcome = WorkQueueOutcomeV2::Duplicate;
            } else {
                self.outcome = WorkQueueOutcomeV2::Conflict;
                self.record_witness(WorkQueueWitnessV2::Conflict);
            }
            return;
        }
        self.inbox_mut().ready.push(candidate);
        self.outcome = WorkQueueOutcomeV2::Ready;
    }
    pub(super) fn append(&mut self, actor: Actor, closure: Closure) -> bool {
        let NodeState::Store { retained, .. } = &mut self.nodes[actor] else {
            unreachable!("checked append role")
        };
        let slot = &mut retained[closure.receipt.job];
        if let Some(previous) = slot {
            if *previous == closure {
                self.outcome = WorkQueueOutcomeV2::Duplicate;
                return true;
            }
            self.outcome = WorkQueueOutcomeV2::Conflict;
            self.record_witness(WorkQueueWitnessV2::Conflict);
            return false;
        }
        *slot = Some(closure);
        self.outcome = WorkQueueOutcomeV2::Retained;
        true
    }
    pub(super) fn appended(&mut self, actor: Actor, closure: Closure) {
        if closure.receipt.authority == actor {
            self.retain(actor, closure);
        } else {
            self.send(actor, WorkQueuePortV2::Records, Message::Retain(closure));
        }
    }
    pub(super) fn retain(&mut self, actor: Actor, closure: Closure) -> bool {
        let Some(row) = self.row_mut(actor, closure.receipt.job) else {
            self.outcome = WorkQueueOutcomeV2::InvalidReceipt;
            return false;
        };
        if row.state == RowState::DeadLetter(closure) {
            self.outcome = WorkQueueOutcomeV2::Duplicate;
            return true;
        }
        if actor != closure.receipt.authority
            || row.pending.is_some()
            || row.state != RowState::Exhausted(closure)
        {
            self.outcome = WorkQueueOutcomeV2::InvalidReceipt;
            return false;
        }
        row.state = RowState::DeadLetter(closure);
        self.retained[closure.receipt.job] = true;
        let port = if self.graph().nodes[actor].settings.role() == WorkQueueActorRoleV2::Store {
            WorkQueuePortV2::Released
        } else {
            WorkQueuePortV2::Fetch
        };
        self.send(
            actor,
            port,
            Message::Release {
                job: closure.receipt.job,
            },
        );
        if self.outcome != WorkQueueOutcomeV2::Unrouted {
            self.outcome = WorkQueueOutcomeV2::Retained;
        }
        true
    }
}
