use super::{machine::WorkQueueMachineV2, output::*, state::*};
use cogore_content::work_queue_v2::{WorkQueueActorRoleV2, WorkQueuePortV2};

impl WorkQueueMachineV2 {
    pub(super) fn callback(
        &mut self,
        actor: Actor,
        route: Route,
        call: Call,
        worker: Actor,
        kind: Callback,
    ) {
        let Some(receipt) = self.calls[call].receipt else {
            self.outcome = WorkQueueOutcomeV2::NoReservation;
            return;
        };
        match self.graph().nodes[actor].settings.role() {
            WorkQueueActorRoleV2::Store => {
                self.ordinary_write(actor, receipt, worker);
                self.reply(
                    route,
                    Message::Completed {
                        receipt,
                        accepted: true,
                    },
                );
                return;
            }
            WorkQueueActorRoleV2::Inbox => {
                self.ordinary_ack(receipt, worker);
                self.reply(
                    route,
                    Message::Completed {
                        receipt,
                        accepted: true,
                    },
                );
                return;
            }
            WorkQueueActorRoleV2::Dispatcher => {}
            _ => unreachable!("checked callback route"),
        }
        if receipt.issuer != actor || receipt.worker != worker {
            self.outcome = WorkQueueOutcomeV2::InvalidReceipt;
            return;
        }
        if let Some(closed) = self.calls[call].closed {
            self.outcome = match (kind, closed) {
                (Callback::Complete, ClosedOutcome::Completed) => {
                    WorkQueueOutcomeV2::AlreadyCompleted
                }
                (Callback::Fail, ClosedOutcome::Failed) => WorkQueueOutcomeV2::AlreadyClosed,
                _ => WorkQueueOutcomeV2::InvalidReceipt,
            };
            return;
        }
        if self.key.time >= receipt.deadline {
            self.outcome = WorkQueueOutcomeV2::InvalidReceipt;
            return;
        }
        if receipt.authority == actor {
            match kind {
                Callback::Complete => {
                    let accepted = self.complete_checked(actor, receipt, worker);
                    self.reply(route, Message::Completed { receipt, accepted });
                }
                Callback::Fail => {
                    let (accepted, exhausted) =
                        self.close_checked(actor, receipt, CloseReason::Failed);
                    if accepted {
                        self.closed_reply(
                            actor,
                            Closure {
                                receipt,
                                reason: CloseReason::Failed,
                            },
                            exhausted,
                        );
                    }
                }
            }
        } else {
            self.send(
                actor,
                WorkQueuePortV2::Records,
                match kind {
                    Callback::Complete => Message::Complete { receipt, worker },
                    Callback::Fail => Message::Close {
                        receipt,
                        reason: CloseReason::Failed,
                    },
                },
            );
        }
    }
    pub(super) fn complete_checked(
        &mut self,
        actor: Actor,
        receipt: Receipt,
        worker: Actor,
    ) -> bool {
        if worker != receipt.worker || actor != receipt.authority {
            self.outcome = WorkQueueOutcomeV2::InvalidReceipt;
            return false;
        }
        let now = self.key.time;
        let store = self.graph().nodes[actor].settings.role() == WorkQueueActorRoleV2::Store;
        let Some(row) = self.row_mut(actor, receipt.job) else {
            self.outcome = WorkQueueOutcomeV2::InvalidReceipt;
            return false;
        };
        if row.state == RowState::Completed(receipt) {
            self.outcome = WorkQueueOutcomeV2::AlreadyCompleted;
            return false;
        }
        if row.pending.is_some()
            || row.state != RowState::Leased(receipt)
            || now >= receipt.deadline
        {
            self.outcome = WorkQueueOutcomeV2::InvalidReceipt;
            return false;
        }
        row.state = if store {
            RowState::Completed(receipt)
        } else {
            RowState::Ready
        };
        self.completed[receipt.job] = true;
        if !store && let Some(call) = self.call_for_receipt(receipt) {
            self.calls[call].closed = Some(ClosedOutcome::Completed);
        }
        self.send(
            actor,
            if store {
                WorkQueuePortV2::Released
            } else {
                WorkQueuePortV2::Fetch
            },
            Message::Release { job: receipt.job },
        );
        // Preserve an actual missing release in the trace and witness set.
        if self.outcome != WorkQueueOutcomeV2::Unrouted {
            self.outcome = WorkQueueOutcomeV2::Completed;
        }
        true
    }
    pub(super) fn completed_reply(&mut self, actor: Actor, receipt: Receipt, accepted: bool) {
        if self.graph().nodes[actor].settings.role() != WorkQueueActorRoleV2::Dispatcher {
            return;
        }
        if accepted && let Some(call) = self.call_for_receipt(receipt) {
            self.calls[call].closed = Some(ClosedOutcome::Completed);
        }
        // The response follows the worker's complete edge, never its reserve edge.
        if let Some(route) = self
            .graph()
            .outputs
            .get(&(receipt.worker, WorkQueuePortV2::Complete))
            .copied()
            && self.graph().routes[route].target == actor
        {
            self.reply(route, Message::Completed { receipt, accepted });
        }
    }
    fn ordinary_write(&mut self, actor: Actor, receipt: Receipt, worker: Actor) {
        let before = self
            .row(actor, receipt.job)
            .cloned()
            .expect("checked Store role");
        let same = before.pending.is_none() && before.state == RowState::Completed(receipt);
        let live = self.live(receipt) && receipt.worker == worker;
        let matches_destination = match before.state {
            RowState::Ready => true,
            RowState::Leased(current) => current == receipt,
            _ => false,
        };
        if !same && (!live || !matches_destination || before.pending.is_some()) {
            self.record_witness(WorkQueueWitnessV2::StaleWrite);
        }
        let row = self
            .row_mut(actor, receipt.job)
            .expect("checked Store role");
        // An ordinary write executes even when its receipt no longer owns the row.
        row.pending = None;
        row.state = RowState::Completed(receipt);
        self.completed[receipt.job] = true;
        self.send(
            actor,
            WorkQueuePortV2::Released,
            Message::Release { job: receipt.job },
        );
        if self.outcome != WorkQueueOutcomeV2::Unrouted {
            self.outcome = if same {
                WorkQueueOutcomeV2::Duplicate
            } else {
                WorkQueueOutcomeV2::Completed
            };
        }
    }
    fn ordinary_ack(&mut self, receipt: Receipt, worker: Actor) {
        if !self.live(receipt) || worker != receipt.worker {
            self.record_witness(WorkQueueWitnessV2::StaleWrite);
        }
        let job = receipt.job;
        self.inbox_mut().direct.retain(|_, live| live.job != job);
        self.completed[job] = true;
        self.release(job);
        if receipt.authority == self.graph().inbox
            && let Some(call) = self.call_for_receipt(receipt)
        {
            self.calls[call].closed = Some(ClosedOutcome::Completed);
        }
        self.outcome = WorkQueueOutcomeV2::Completed;
    }
    pub(super) fn release(&mut self, job: Job) {
        let inbox = self.inbox_mut();
        let occupied = inbox.tokens[job];
        inbox.tokens[job] = false;
        inbox.ready.retain(|candidate| candidate.job != job);
        self.outcome = if occupied {
            WorkQueueOutcomeV2::Applied
        } else {
            WorkQueueOutcomeV2::Duplicate
        };
    }
    pub(super) fn expire(&mut self, receipt: Receipt) {
        if receipt.issuer == self.graph().inbox {
            if let Some(call) = self.call_for_receipt(receipt) {
                if self.inbox_mut().direct.remove(&call) == Some(receipt) {
                    self.calls[call].closed = Some(ClosedOutcome::Expired);
                    self.outcome = WorkQueueOutcomeV2::Expired;
                } else {
                    self.outcome = WorkQueueOutcomeV2::AlreadyClosed;
                }
            }
        } else if receipt.authority == receipt.issuer {
            let (accepted, exhausted) =
                self.close_checked(receipt.issuer, receipt, CloseReason::Expired);
            if accepted {
                self.closed_reply(
                    receipt.issuer,
                    Closure {
                        receipt,
                        reason: CloseReason::Expired,
                    },
                    exhausted,
                );
            }
        } else {
            // This is an intent. Only the later Store delivery mutates its row.
            self.send(
                receipt.issuer,
                WorkQueuePortV2::Records,
                Message::Close {
                    receipt,
                    reason: CloseReason::Expired,
                },
            );
        }
    }
    pub(super) fn close_checked(
        &mut self,
        actor: Actor,
        receipt: Receipt,
        reason: CloseReason,
    ) -> (bool, bool) {
        let now = self.key.time;
        let maximum = self.queue_settings().max_attempts as u16;
        let Some(row) = self.row_mut(actor, receipt.job) else {
            self.outcome = WorkQueueOutcomeV2::InvalidReceipt;
            return (false, false);
        };
        let closure = Closure { receipt, reason };
        let repeated = matches!(
            row.state,
            RowState::RetryWait(previous)
                | RowState::Exhausted(previous)
                | RowState::DeadLetter(previous) if previous == closure
        );
        // Two callbacks can reach the Store before its first reply fills the
        // Dispatcher's receipt cache. The stored closure is the authority.
        if receipt.authority == actor && repeated {
            let exhausted = row.attempts >= maximum;
            self.outcome = WorkQueueOutcomeV2::AlreadyClosed;
            return (false, exhausted);
        }
        if receipt.authority != actor
            || row.pending.is_some()
            || row.state != RowState::Leased(receipt)
        {
            self.outcome = if reason == CloseReason::Expired {
                WorkQueueOutcomeV2::AlreadyClosed
            } else {
                WorkQueueOutcomeV2::InvalidReceipt
            };
            return (false, false);
        }
        if (reason == CloseReason::Expired && now < receipt.deadline)
            || (reason == CloseReason::Failed && now >= receipt.deadline)
        {
            self.outcome = WorkQueueOutcomeV2::InvalidReceipt;
            return (false, false);
        }
        let exhausted = row.attempts >= maximum;
        row.state = if exhausted {
            RowState::Exhausted(closure)
        } else {
            RowState::RetryWait(closure)
        };
        self.outcome = if exhausted {
            WorkQueueOutcomeV2::Exhausted
        } else if reason == CloseReason::Expired {
            WorkQueueOutcomeV2::Expired
        } else {
            WorkQueueOutcomeV2::Failed
        };
        (true, exhausted)
    }
    pub(super) fn closed_reply(&mut self, actor: Actor, closure: Closure, exhausted: bool) {
        if let Some(call) = self.call_for_receipt(closure.receipt) {
            self.calls[call].closed = Some(if closure.reason == CloseReason::Expired {
                ClosedOutcome::Expired
            } else {
                ClosedOutcome::Failed
            });
        }
        self.send(
            actor,
            if exhausted {
                WorkQueuePortV2::Exhausted
            } else if closure.reason == CloseReason::Expired {
                WorkQueuePortV2::Expired
            } else {
                WorkQueuePortV2::Retry
            },
            if exhausted {
                Message::Append(closure)
            } else {
                Message::Schedule(closure)
            },
        );
        if closure.reason == CloseReason::Failed
            && let Some(route) = self
                .graph()
                .outputs
                .get(&(closure.receipt.worker, WorkQueuePortV2::Fail))
                .copied()
            && self.graph().routes[route].target == actor
        {
            self.reply(
                route,
                Message::Closed {
                    closure,
                    accepted: true,
                    exhausted,
                },
            );
        }
    }
}
