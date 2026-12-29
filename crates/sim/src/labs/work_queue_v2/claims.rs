use super::{machine::WorkQueueMachineV2, output::*, state::*};
use cogore_content::work_queue_v2::{WorkQueueActorRoleV2, WorkQueuePortV2};

impl WorkQueueMachineV2 {
    pub(super) fn submit(&mut self, job: Job) {
        if self.inbox().admitted[job] {
            self.outcome = WorkQueueOutcomeV2::Duplicate;
            return;
        }
        if self.inbox().occupancy() >= self.queue_settings().capacity_jobs as usize {
            self.outcome = WorkQueueOutcomeV2::QueueFull;
            return;
        }
        let inbox = self.inbox_mut();
        inbox.admitted[job] = true;
        inbox.tokens[job] = true;
        inbox.ready.push(Candidate { job, closure: None });
        self.outcome = WorkQueueOutcomeV2::Admitted;
    }
    pub(super) fn reserve(&mut self, actor: Actor, call: Call) {
        self.calls[call].issuer = Some(actor);
        match self.graph().nodes[actor].settings.role() {
            WorkQueueActorRoleV2::Inbox => {
                self.calls[call].authority = Some(actor);
                let candidate = self.inbox().ready.first().copied();
                self.candidate(call, candidate);
            }
            WorkQueueActorRoleV2::Dispatcher => {
                let authority = self
                    .graph()
                    .outputs
                    .get(&(actor, WorkQueuePortV2::Records))
                    .map(|route| self.graph().routes[*route].target)
                    .unwrap_or(actor);
                self.calls[call].authority = Some(authority);
                self.send(actor, WorkQueuePortV2::Fetch, Message::Fetch(call));
            }
            _ => unreachable!("checked reserve route"),
        }
    }
    pub(super) fn candidate(&mut self, call: Call, candidate: Option<Candidate>) {
        self.calls[call].candidate = candidate;
        if candidate.is_some() {
            self.later(
                self.key.time + self.calls[call].delay,
                2,
                Event::Commit(call),
            );
        } else {
            self.outcome = WorkQueueOutcomeV2::Empty;
        }
    }
    pub(super) fn commit(&mut self, call: Call) {
        let Some(issuer) = self.calls[call].issuer else {
            self.outcome = WorkQueueOutcomeV2::NoReservation;
            return;
        };
        if self.graph().nodes[issuer].settings.role() == WorkQueueActorRoleV2::Inbox {
            self.direct_claim(call);
            return;
        }
        if self.calls[call].authority == Some(issuer) {
            if self.prepare(issuer, call) {
                self.take_request(call);
            }
        } else {
            self.send(issuer, WorkQueuePortV2::Records, Message::Prepare(call));
        }
    }
    pub(super) fn prepare(&mut self, actor: Actor, call: Call) -> bool {
        let Some(candidate) = self.calls[call].candidate else {
            self.outcome = WorkQueueOutcomeV2::Empty;
            return false;
        };
        let max = self.queue_settings().max_attempts as u16;
        let Some(row) = self.row_mut(actor, candidate.job) else {
            unreachable!("claim authority role")
        };
        if row.pending.is_some() || matches!(row.state, RowState::Leased(_)) {
            self.outcome = WorkQueueOutcomeV2::Busy;
            return false;
        }
        let eligible = match row.state {
            RowState::Ready => candidate.closure.is_none(),
            RowState::RetryWait(closure) => candidate.closure == Some(closure),
            _ => false,
        };
        if !eligible || row.attempts >= max {
            self.outcome = WorkQueueOutcomeV2::Empty;
            return false;
        }
        row.generation += 1;
        let generation = row.generation;
        row.pending = Some(PendingClaim {
            call,
            generation,
            next_attempt: row.attempts + 1,
        });
        self.calls[call].generation = Some(generation);
        self.outcome = WorkQueueOutcomeV2::Prepared;
        true
    }
    pub(super) fn take_request(&mut self, call: Call) {
        if let Some(issuer) = self.calls[call].issuer {
            self.send(issuer, WorkQueuePortV2::Fetch, Message::Take(call));
        }
    }
    pub(super) fn take(&mut self, call: Call) -> bool {
        let Some(candidate) = self.calls[call].candidate else {
            self.outcome = WorkQueueOutcomeV2::Empty;
            return false;
        };
        if !self.inbox().admitted[candidate.job] {
            self.outcome = WorkQueueOutcomeV2::Empty;
            return false;
        }
        if !self.inbox().tokens[candidate.job]
            && self.inbox().occupancy() >= self.queue_settings().capacity_jobs as usize
        {
            self.outcome = WorkQueueOutcomeV2::QueueFull;
            return false;
        }
        let inbox = self.inbox_mut();
        inbox.tokens[candidate.job] = true;
        if let Some(index) = inbox.ready.iter().position(|value| *value == candidate) {
            inbox.ready.remove(index);
            self.outcome = WorkQueueOutcomeV2::Taken;
        } else {
            self.outcome = WorkQueueOutcomeV2::AlreadyRemoved;
        }
        true
    }
    pub(super) fn taken(&mut self, actor: Actor, call: Call, accepted: bool) {
        if self.calls[call].authority == Some(actor) {
            if accepted {
                if let Some(receipt) = self.finalize(actor, call) {
                    self.deliver_receipt(call, receipt);
                }
            } else {
                self.cancel(actor, call);
            }
        } else {
            self.send(
                actor,
                WorkQueuePortV2::Records,
                if accepted {
                    Message::Finalize(call)
                } else {
                    Message::Cancel(call)
                },
            );
        }
    }
    pub(super) fn finalize(&mut self, actor: Actor, call: Call) -> Option<Receipt> {
        let candidate = self.calls[call].candidate?;
        let generation = self.calls[call].generation?;
        let issuer = self.calls[call].issuer?;
        let deadline = self.key.time + self.timeout(issuer);
        let worker = self.calls[call].worker;
        let row = self.row_mut(actor, candidate.job)?;
        let Some(pending) = row.pending else {
            self.outcome = WorkQueueOutcomeV2::InvalidReceipt;
            return None;
        };
        if pending.call != call || pending.generation != generation {
            self.outcome = WorkQueueOutcomeV2::InvalidReceipt;
            return None;
        }
        let receipt = Receipt {
            job: candidate.job,
            worker,
            issuer,
            authority: actor,
            attempt: pending.next_attempt,
            generation,
            deadline,
        };
        row.attempts = pending.next_attempt;
        row.pending = None;
        row.state = RowState::Leased(receipt);
        self.observe_issue(receipt);
        self.calls[call].receipt = Some(receipt);
        self.outcome = WorkQueueOutcomeV2::Reserved;
        Some(receipt)
    }
    pub(super) fn cancel(&mut self, actor: Actor, call: Call) {
        let Some(candidate) = self.calls[call].candidate else {
            return;
        };
        let generation = self.calls[call].generation;
        if let Some(row) = self.row_mut(actor, candidate.job) {
            if row.pending.is_some_and(|pending| {
                pending.call == call && Some(pending.generation) == generation
            }) {
                row.pending = None;
                self.outcome = WorkQueueOutcomeV2::Cancelled;
            } else {
                self.outcome = WorkQueueOutcomeV2::InvalidReceipt;
            }
        }
    }
    pub(super) fn deliver_receipt(&mut self, call: Call, receipt: Receipt) {
        if let Some(route) = self.calls[call].route {
            self.reply(route, Message::Reserved { call, receipt });
        }
    }
    fn direct_claim(&mut self, call: Call) {
        let Some(candidate) = self.calls[call].candidate else {
            self.outcome = WorkQueueOutcomeV2::Empty;
            return;
        };
        let job = candidate.job;
        let inbox_actor = self.graph().inbox;
        self.inbox_mut().generation[job] += 1;
        let generation = self.inbox().generation[job];
        if self.inbox().attempts[job] >= self.queue_settings().max_attempts as u16 {
            self.outcome = WorkQueueOutcomeV2::Empty;
            return;
        }
        if !self.take(call) {
            return;
        }
        self.inbox_mut().attempts[job] += 1;
        let receipt = Receipt {
            job,
            worker: self.calls[call].worker,
            issuer: inbox_actor,
            authority: inbox_actor,
            attempt: self.inbox().attempts[job],
            generation,
            deadline: self.key.time + self.timeout(inbox_actor),
        };
        self.inbox_mut().direct.insert(call, receipt);
        self.observe_issue(receipt);
        self.calls[call].receipt = Some(receipt);
        self.deliver_receipt(call, receipt);
        self.outcome = WorkQueueOutcomeV2::Reserved;
    }
}
