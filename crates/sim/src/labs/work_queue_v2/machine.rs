use super::{graph::*, output::*, state::*};
use cogore_content::work_queue_v2::*;
use std::collections::{BTreeMap, BTreeSet};

#[derive(Clone, Debug)]
pub struct WorkQueueMachineV2 {
    pub(super) design: CheckedWorkQueueDesignV2,
    pub(super) nodes: Vec<NodeState>,
    pub(super) calls: Vec<CallState>,
    pub(super) call_ids: BTreeMap<String, Call>,
    pub(super) jobs: BTreeMap<String, Job>,
    pub(super) events: BTreeMap<EventKey, Event>,
    pub(super) key: EventKey,
    pub(super) sequence: u64,
    pub(super) trace: Vec<WorkQueueRouteEventV2>,
    pub(super) stop: WorkQueueStopV2,
    pub(super) witnesses: BTreeSet<WorkQueueWitnessV2>,
    pub(super) event_witnesses: BTreeSet<WorkQueueWitnessV2>,
    pub(super) completed: Vec<bool>,
    pub(super) retained: Vec<bool>,
    pub(super) attempts: u32,
    pub(super) outcome: WorkQueueOutcomeV2,
}
impl WorkQueueMachineV2 {
    pub fn new(design: CheckedWorkQueueDesignV2) -> Self {
        let count = design.source().jobs.len();
        let nodes = design
            .graph
            .nodes
            .iter()
            .map(|node| match node.settings.role() {
                WorkQueueActorRoleV2::Producer => NodeState::Producer,
                WorkQueueActorRoleV2::Worker => NodeState::Worker { paused_until: 0 },
                WorkQueueActorRoleV2::Inbox => NodeState::Inbox(Inbox::new(count)),
                WorkQueueActorRoleV2::Dispatcher => NodeState::Dispatcher {
                    rows: vec![Row::default(); count],
                },
                WorkQueueActorRoleV2::Store => NodeState::Store {
                    rows: vec![Row::default(); count],
                    retained: vec![None; count],
                },
                WorkQueueActorRoleV2::Timer => NodeState::Timer {
                    slots: vec![None; count],
                },
            })
            .collect();
        let mut calls = Vec::new();
        let mut call_ids = BTreeMap::new();
        for operation in &design.source().operations {
            if let WorkQueueAction::Reserve {
                worker_id,
                reservation_id,
                commit_delay_ms,
            } = &operation.action
            {
                call_ids.insert(reservation_id.as_str().to_owned(), calls.len());
                calls.push(CallState {
                    id: reservation_id.as_str().to_owned(),
                    worker: design.graph.by_id[worker_id.as_str()],
                    delay: *commit_delay_ms as u32,
                    started: false,
                    route: None,
                    issuer: None,
                    authority: None,
                    candidate: None,
                    generation: None,
                    receipt: None,
                    delivered: false,
                    closed: None,
                });
            }
        }
        let jobs = design
            .source()
            .jobs
            .iter()
            .enumerate()
            .map(|(index, id)| (id.as_str().to_owned(), index))
            .collect();
        let mut machine = Self {
            design,
            nodes,
            calls,
            call_ids,
            jobs,
            events: BTreeMap::new(),
            key: EventKey {
                time: 0,
                round: 0,
                phase: 0,
                sequence: 0,
            },
            sequence: 0,
            trace: Vec::new(),
            stop: WorkQueueStopV2::Running,
            witnesses: BTreeSet::new(),
            event_witnesses: BTreeSet::new(),
            completed: vec![false; count],
            retained: vec![false; count],
            attempts: 0,
            outcome: WorkQueueOutcomeV2::Applied,
        };
        for index in 0..machine.design.source().operations.len() {
            let time = machine.design.source().operations[index].at_ms as u32;
            machine.schedule(time, 0, 3, Event::Source(index));
        }
        machine
    }
    pub fn cursor(&self) -> u32 {
        self.trace.len() as u32
    }
    pub fn time_ms(&self) -> u32 {
        self.key.time
    }
    pub fn step(&mut self, count: u16) -> u16 {
        let before = self.cursor();
        for _ in 0..count {
            if !self.next() {
                break;
            }
        }
        (self.cursor() - before) as u16
    }
    pub fn finish(&mut self) {
        while self.next() {}
    }
    pub fn scrub(&self, cursor: u32) -> Option<WorkQueueResultV2> {
        if cursor > self.cursor() {
            return None;
        }
        let mut replay = Self::new(self.design.clone());
        for _ in 0..cursor {
            if !replay.next() {
                return None;
            }
        }
        if cursor == self.cursor() && self.stop != WorkQueueStopV2::Running {
            replay.next();
        }
        Some(replay.view())
    }
    pub(super) fn graph(&self) -> &CompiledWorkQueueGraphV2 {
        &self.design.graph
    }
    pub(super) fn row(&self, actor: Actor, job: Job) -> Option<&Row> {
        match &self.nodes[actor] {
            NodeState::Dispatcher { rows } | NodeState::Store { rows, .. } => Some(&rows[job]),
            _ => None,
        }
    }
    pub(super) fn row_mut(&mut self, actor: Actor, job: Job) -> Option<&mut Row> {
        match &mut self.nodes[actor] {
            NodeState::Dispatcher { rows } | NodeState::Store { rows, .. } => Some(&mut rows[job]),
            _ => None,
        }
    }
    pub(super) fn inbox(&self) -> &Inbox {
        let NodeState::Inbox(inbox) = &self.nodes[self.graph().inbox] else {
            unreachable!("checked Inbox role")
        };
        inbox
    }
    pub(super) fn inbox_mut(&mut self) -> &mut Inbox {
        let inbox = self.graph().inbox;
        let NodeState::Inbox(inbox) = &mut self.nodes[inbox] else {
            unreachable!("checked Inbox role")
        };
        inbox
    }
    pub(super) fn queue_settings(&self) -> &WorkQueueInboxSettingsV2 {
        let WorkQueueNodeSettingsV2::Inbox(settings) =
            &self.graph().nodes[self.graph().inbox].settings
        else {
            unreachable!("checked Inbox settings")
        };
        settings
    }
    pub(super) fn timeout(&self, actor: Actor) -> u32 {
        match &self.graph().nodes[actor].settings {
            WorkQueueNodeSettingsV2::Dispatcher(settings) => settings.visibility_timeout_ms as u32,
            WorkQueueNodeSettingsV2::Inbox(_) => {
                self.design
                    .source()
                    .defaults
                    .dispatcher
                    .visibility_timeout_ms as u32
            }
            _ => unreachable!("receipt issuer role"),
        }
    }
    pub(super) fn paused(&self, worker: Actor) -> bool {
        matches!(self.nodes[worker],NodeState::Worker { paused_until } if self.key.time < paused_until)
    }
    pub(super) fn record_witness(&mut self, witness: WorkQueueWitnessV2) {
        self.witnesses.insert(witness);
        self.event_witnesses.insert(witness);
    }
    pub(super) fn schedule(&mut self, time: u32, round: u8, phase: u8, event: Event) {
        if self.stop != WorkQueueStopV2::Running {
            return;
        }
        if round > MAX_WORK_QUEUE_V2_ROUND {
            self.stop = WorkQueueStopV2::RoundLimit;
            return;
        }
        if self.sequence >= MAX_WORK_QUEUE_V2_EVENTS as u64 {
            self.stop = WorkQueueStopV2::EventLimit;
            return;
        }
        let key = EventKey {
            time,
            round,
            phase,
            sequence: self.sequence,
        };
        self.sequence += 1;
        self.events.insert(key, event);
    }
    pub(super) fn later(&mut self, time: u32, phase: u8, event: Event) {
        let round = if time == self.key.time {
            self.key.round.saturating_add(1)
        } else {
            0
        };
        self.schedule(time, round, phase, event);
    }
    pub(super) fn send(
        &mut self,
        actor: Actor,
        port: WorkQueuePortV2,
        message: Message,
    ) -> Option<Route> {
        let route = self.graph().outputs.get(&(actor, port)).copied();
        if let Some(route) = route {
            self.later(
                self.key.time,
                2,
                Event::Delivery {
                    route,
                    reply: false,
                    message,
                },
            );
        } else {
            self.outcome = WorkQueueOutcomeV2::Unrouted;
            self.record_witness(WorkQueueWitnessV2::Unrouted);
        }
        route
    }
    pub(super) fn reply(&mut self, route: Route, message: Message) {
        self.later(
            self.key.time,
            2,
            Event::Delivery {
                route,
                reply: true,
                message,
            },
        );
    }
    pub(super) fn call_for_receipt(&self, receipt: Receipt) -> Option<Call> {
        self.calls
            .iter()
            .position(|call| call.receipt == Some(receipt))
    }
    pub(super) fn receipt(&self, receipt: Receipt) -> WorkQueueReceiptV2 {
        WorkQueueReceiptV2 {
            job_id: self.design.source().jobs[receipt.job].clone(),
            worker_id: self.graph().nodes[receipt.worker].id.clone(),
            issuer_id: self.graph().nodes[receipt.issuer].id.clone(),
            authority_id: self.graph().nodes[receipt.authority].id.clone(),
            attempt: u64::from(receipt.attempt),
            generation: u64::from(receipt.generation),
            deadline_ms: u64::from(receipt.deadline),
        }
    }
    /// Read-only observer. Actor transitions do not use this cross-node oracle.
    pub(super) fn live(&self, receipt: Receipt) -> bool {
        if self.key.time >= receipt.deadline {
            return false;
        }
        match &self.nodes[receipt.authority] {
            NodeState::Inbox(inbox) => inbox.direct.values().any(|value| *value == receipt),
            NodeState::Dispatcher { rows } | NodeState::Store { rows, .. } => {
                rows[receipt.job].state == RowState::Leased(receipt)
            }
            _ => false,
        }
    }
    pub(super) fn observe_issue(&mut self, receipt: Receipt) {
        if self.completed[receipt.job] || self.retained[receipt.job] {
            self.record_witness(WorkQueueWitnessV2::TerminalReopened);
        }
        if self
            .calls
            .iter()
            .filter_map(|call| call.receipt)
            .any(|old| old != receipt && old.job == receipt.job && self.live(old))
        {
            self.record_witness(WorkQueueWitnessV2::Overlap);
        }
        self.attempts += 1;
        self.later(receipt.deadline, 0, Event::Expiry(receipt));
    }
    fn event_actor_job(
        &self,
        event: &Event,
    ) -> (
        Actor,
        Option<Job>,
        Option<Call>,
        Option<Route>,
        bool,
        String,
    ) {
        match event {
            Event::Source(index) => {
                let operation = &self.design.source().operations[*index];
                match &operation.action {
                    WorkQueueAction::Enqueue { job_id } => (
                        self.graph().producer,
                        Some(self.jobs[job_id.as_str()]),
                        None,
                        None,
                        false,
                        "sourceSubmit".into(),
                    ),
                    WorkQueueAction::Reserve {
                        worker_id,
                        reservation_id,
                        ..
                    } => (
                        self.graph().by_id[worker_id.as_str()],
                        None,
                        Some(self.call_ids[reservation_id.as_str()]),
                        None,
                        false,
                        "sourceReserve".into(),
                    ),
                    WorkQueueAction::Complete {
                        worker_id,
                        reservation_id,
                    }
                    | WorkQueueAction::Fail {
                        worker_id,
                        reservation_id,
                    } => {
                        let call = self.call_ids[reservation_id.as_str()];
                        (
                            self.graph().by_id[worker_id.as_str()],
                            self.calls[call].candidate.map(|c| c.job),
                            Some(call),
                            None,
                            false,
                            "sourceCallback".into(),
                        )
                    }
                    WorkQueueAction::PauseWorker { worker_id, .. } => (
                        self.graph().by_id[worker_id.as_str()],
                        None,
                        None,
                        None,
                        false,
                        "sourcePause".into(),
                    ),
                }
            }
            Event::Commit(call) => (
                self.calls[*call].issuer.unwrap_or(self.calls[*call].worker),
                self.calls[*call].candidate.map(|c| c.job),
                Some(*call),
                None,
                false,
                "commit".into(),
            ),
            Event::Expiry(receipt) => (
                receipt.issuer,
                Some(receipt.job),
                self.call_for_receipt(*receipt),
                None,
                false,
                "expiryIntent".into(),
            ),
            Event::Timer { actor, job, .. } => {
                (*actor, Some(*job), None, None, false, "timerDue".into())
            }
            Event::Delivery {
                route,
                reply,
                message,
            } => {
                let edge = &self.graph().routes[*route];
                let actor = if *reply { edge.source } else { edge.target };
                let call = message.call();
                let job = match message {
                    Message::Submit(job) | Message::Release { job } | Message::Released { job } => {
                        Some(*job)
                    }
                    Message::Candidate { candidate, .. } => candidate.map(|c| c.job),
                    Message::Finalized { receipt, .. } => receipt.map(|r| r.job),
                    Message::Reserved { receipt, .. }
                    | Message::Complete { receipt, .. }
                    | Message::Completed { receipt, .. }
                    | Message::Close { receipt, .. } => Some(receipt.job),
                    Message::Closed { closure, .. }
                    | Message::Schedule(closure)
                    | Message::Ready(closure)
                    | Message::Append(closure)
                    | Message::Appended { closure, .. }
                    | Message::Retain(closure)
                    | Message::Retained { closure, .. } => Some(closure.receipt.job),
                    _ => call.and_then(|c| self.calls[c].candidate.map(|candidate| candidate.job)),
                };
                (
                    actor,
                    job,
                    call,
                    Some(*route),
                    *reply,
                    message.name().into(),
                )
            }
        }
    }
    fn next(&mut self) -> bool {
        if self.stop != WorkQueueStopV2::Running {
            return false;
        }
        let Some((key, event)) = self.events.pop_first() else {
            self.stop = WorkQueueStopV2::Exhausted;
            return false;
        };
        if key.time > self.design.source().horizon_ms as u32 {
            self.events.insert(key, event);
            self.key.time = self.design.source().horizon_ms as u32;
            self.stop = WorkQueueStopV2::Horizon;
            return false;
        }
        self.key = key;
        self.outcome = WorkQueueOutcomeV2::Applied;
        self.event_witnesses.clear();
        let (actor, job, call, route, reply, command) = self.event_actor_job(&event);
        let before = job.and_then(|job| self.row(actor, job).map(|row| self.row_view(job, row)));
        match event {
            Event::Source(index) => self.source_operation(index),
            Event::Commit(call) => self.commit(call),
            Event::Expiry(receipt) => self.expire(receipt),
            Event::Timer { actor, job, slot } => self.timer_due(actor, job, slot),
            Event::Delivery {
                route,
                reply,
                message,
            } => self.deliver(route, reply, message),
        }
        let after = job.and_then(|job| self.row(actor, job).map(|row| self.row_view(job, row)));
        self.trace.push(WorkQueueRouteEventV2 {
            time_ms: key.time,
            causal_round: key.round,
            phase: key.phase,
            sequence: key.sequence,
            actor_id: self.graph().nodes[actor].id.as_str().into(),
            edge_id: route.map(|r| self.graph().routes[r].selected.id.as_str().into()),
            reply,
            command,
            job_id: job.map(|job| self.design.source().jobs[job].as_str().into()),
            reservation_id: call.map(|c| self.calls[c].id.clone()),
            before,
            after,
            outcome: self.outcome,
            witnesses: self.event_witnesses.iter().copied().collect(),
        });
        true
    }
    fn source_operation(&mut self, index: usize) {
        let action = self.design.source().operations[index].action.clone();
        match action {
            WorkQueueAction::Enqueue { job_id } => {
                self.send(
                    self.graph().producer,
                    WorkQueuePortV2::Submit,
                    Message::Submit(self.jobs[job_id.as_str()]),
                );
            }
            WorkQueueAction::Reserve {
                worker_id,
                reservation_id,
                ..
            } => {
                let worker = self.graph().by_id[worker_id.as_str()];
                let call = self.call_ids[reservation_id.as_str()];
                self.calls[call].started = true;
                if self.paused(worker) {
                    self.outcome = WorkQueueOutcomeV2::Paused;
                    return;
                }
                self.calls[call].route =
                    self.send(worker, WorkQueuePortV2::Reserve, Message::Reserve(call));
            }
            WorkQueueAction::Complete {
                worker_id,
                reservation_id,
            }
            | WorkQueueAction::Fail {
                worker_id,
                reservation_id,
            } => {
                let worker = self.graph().by_id[worker_id.as_str()];
                let call = self.call_ids[reservation_id.as_str()];
                if self.paused(worker) {
                    self.outcome = WorkQueueOutcomeV2::Paused;
                    return;
                }
                if !self.calls[call].started || !self.calls[call].delivered {
                    self.outcome = WorkQueueOutcomeV2::NoReservation;
                    return;
                }
                let complete = matches!(
                    self.design.source().operations[index].action,
                    WorkQueueAction::Complete { .. }
                );
                self.send(
                    worker,
                    if complete {
                        WorkQueuePortV2::Complete
                    } else {
                        WorkQueuePortV2::Fail
                    },
                    Message::Callback {
                        call,
                        worker,
                        kind: if complete {
                            Callback::Complete
                        } else {
                            Callback::Fail
                        },
                    },
                );
            }
            WorkQueueAction::PauseWorker {
                worker_id,
                duration_ms,
            } => {
                let worker = self.graph().by_id[worker_id.as_str()];
                if let NodeState::Worker { paused_until } = &mut self.nodes[worker] {
                    *paused_until = (*paused_until).max(self.key.time + duration_ms as u32);
                }
                self.outcome = WorkQueueOutcomeV2::Paused;
            }
        }
    }
    fn deliver(&mut self, route: Route, reply: bool, message: Message) {
        let edge = &self.graph().routes[route];
        let actor = if reply { edge.source } else { edge.target };
        match message {
            Message::Submit(job) => self.submit(job),
            Message::Reserve(call) => self.reserve(actor, call),
            Message::Fetch(call) => {
                let candidate = self.inbox().ready.first().copied();
                self.reply(route, Message::Candidate { call, candidate });
            }
            Message::Candidate { call, candidate } => self.candidate(call, candidate),
            Message::Prepare(call) => {
                let accepted = self.prepare(actor, call);
                self.reply(route, Message::Prepared { call, accepted });
            }
            Message::Prepared { call, accepted } => {
                if accepted {
                    self.take_request(call);
                }
            }
            Message::Take(call) => {
                let accepted = self.take(call);
                self.reply(route, Message::Taken { call, accepted });
            }
            Message::Taken { call, accepted } => self.taken(actor, call, accepted),
            Message::Finalize(call) => {
                let receipt = self.finalize(actor, call);
                self.reply(route, Message::Finalized { call, receipt });
            }
            Message::Finalized { call, receipt } => {
                if let Some(receipt) = receipt {
                    self.deliver_receipt(call, receipt);
                }
            }
            Message::Cancel(call) => {
                self.cancel(actor, call);
                self.reply(route, Message::Cancelled(call));
            }
            Message::Cancelled(_) => self.outcome = WorkQueueOutcomeV2::Cancelled,
            Message::Reserved { call, receipt } => {
                self.calls[call].receipt = Some(receipt);
                self.calls[call].delivered = true;
                self.outcome = WorkQueueOutcomeV2::Reserved;
            }
            Message::Callback { call, worker, kind } => {
                self.callback(actor, route, call, worker, kind)
            }
            Message::Complete { receipt, worker } => {
                let accepted = self.complete_checked(actor, receipt, worker);
                self.reply(route, Message::Completed { receipt, accepted });
            }
            Message::Completed { receipt, accepted } => {
                self.completed_reply(actor, receipt, accepted)
            }
            Message::Close { receipt, reason } => {
                let (accepted, exhausted) = self.close_checked(actor, receipt, reason);
                self.reply(
                    route,
                    Message::Closed {
                        closure: Closure { receipt, reason },
                        accepted,
                        exhausted,
                    },
                );
            }
            Message::Closed {
                closure,
                accepted,
                exhausted,
            } => {
                if accepted
                    && self.graph().nodes[actor].settings.role() == WorkQueueActorRoleV2::Dispatcher
                {
                    self.closed_reply(actor, closure, exhausted);
                }
            }
            Message::Schedule(closure) => self.schedule_retry(actor, closure),
            Message::Ready(closure) => self.return_ready(closure),
            Message::Release { job } => {
                self.release(job);
                self.reply(route, Message::Released { job });
            }
            Message::Released { .. } => {}
            Message::Append(closure) => {
                let accepted = self.append(actor, closure);
                self.reply(route, Message::Appended { closure, accepted });
            }
            Message::Appended { closure, accepted } => {
                if accepted {
                    self.appended(actor, closure);
                }
            }
            Message::Retain(closure) => {
                let accepted = self.retain(actor, closure);
                self.reply(route, Message::Retained { closure, accepted });
            }
            Message::Retained { accepted, .. } => {
                self.outcome = if accepted {
                    WorkQueueOutcomeV2::Retained
                } else {
                    WorkQueueOutcomeV2::InvalidReceipt
                }
            }
        }
    }
}
