//! Private operation scheduler and actual unsafe teaching transitions.
use super::state::{JobId, Receipt, WorkerId};
use cogore_content::work_queue::{
    CompletionMode, ReservationMode, WorkQueueAction, WorkQueueSelection, WorkQueueSettings,
    WorkQueueSpec,
};
use std::{
    cmp::Reverse,
    collections::{BTreeMap, BinaryHeap},
    sync::Arc,
};

const EVENT_LIMIT: usize = 8192;
const TRACE_LIMIT: usize = 16384;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Error {
    Source,
    EventLimit,
    StepLimit,
    Replay,
    Arithmetic,
}
type Result<T> = std::result::Result<T, Error>;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Witnesses(pub u8);
impl Witnesses {
    pub const OVERLAP: u8 = 1;
    pub const STALE_WRITE: u8 = 2;
    pub const TERMINAL_REOPENED: u8 = 4;
    pub const ATTEMPT_ORDER: u8 = 8;
    pub const CAPACITY: u8 = 16;
    pub const LOST_JOB: u8 = 32;
    pub const WRONG_WORKER: u8 = 64;
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Status {
    Ready,
    Running,
    Exhausted,
    Horizon,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Rejection {
    QueueFull,
    Inactive,
    Paused,
    NoReceipt,
    InvalidReceipt,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Outcome {
    Enqueued,
    Duplicate,
    ReserveStarted,
    Reserved(Receipt),
    Empty,
    Completed,
    AlreadyCompleted,
    Retry,
    DeadLetter,
    Lost,
    Expired,
    RetryReady,
    Paused,
    Rejected(Rejection),
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum JobState {
    NotEnqueued,
    Ready { order: u32 },
    Leased { receipt: Receipt, deadline_ms: u64 },
    RetryWait { ready_at_ms: u64 },
    Completed { receipt: Receipt, at_ms: u64 },
    DeadLetter { receipt: Receipt, at_ms: u64 },
    Lost { receipt: Receipt, at_ms: u64 },
}
impl JobState {
    fn unfinished(self) -> bool {
        matches!(
            self,
            Self::Ready { .. } | Self::Leased { .. } | Self::RetryWait { .. }
        )
    }
    fn terminal(self) -> bool {
        matches!(
            self,
            Self::Completed { .. } | Self::DeadLetter { .. } | Self::Lost { .. }
        )
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Job {
    pub attempts: u8,
    pub accepted_order: Option<u16>,
    pub state: JobState,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Read {
    pub job: JobId,
    pub attempt: u8,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CallState {
    NotStarted,
    Pending {
        read: Option<Read>,
    },
    Rejected(Rejection),
    Empty,
    Issued {
        receipt: Receipt,
        at_ms: u64,
        deadline_ms: u64,
        closed: bool,
    },
}
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Counters {
    pub enqueued: u32,
    pub reservations: u32,
    pub completed: u32,
    pub failures: u32,
    pub expirations: u32,
    pub retries_ready: u32,
    pub dead_letters: u32,
    pub lost: u32,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum EventKind {
    Expiry(u16),
    Retry(u16),
    Authored(u16),
    Commit(u16),
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Event {
    pub at_ms: u64,
    pub phase: u8,
    pub serial: u16,
    pub kind: EventKind,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Trace {
    pub cursor: u32,
    pub event: Event,
    pub outcome: Outcome,
    pub witnesses: Witnesses,
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Snapshot {
    pub binding: [u8; 32],
    pub cursor: u32,
    pub now_ms: u64,
    pub status: Status,
    pub jobs: Vec<Job>,
    pub calls: Vec<CallState>,
    pub paused_until: Vec<u64>,
    pub next_ready_order: u32,
    pub next_accepted_order: u16,
    pub counters: Counters,
    pub pending_events: Vec<Event>,
    pub trace: Vec<Trace>,
    pub pass: bool,
}
#[derive(Clone, Copy, Debug)]
enum Action {
    Enqueue(u16),
    Reserve {
        worker: u8,
        call: u16,
        commit_at: u64,
    },
    Complete {
        worker: u8,
        call: u16,
    },
    Fail {
        worker: u8,
        call: u16,
    },
    Pause {
        worker: u8,
        until: u64,
    },
}

pub struct Script {
    source: Arc<WorkQueueSpec>,
    selection: WorkQueueSelection,
    settings: WorkQueueSettings,
    binding: [u8; 32],
    actions: Vec<Action>,
    call_workers: Vec<u8>,
    jobs: Vec<Job>,
    calls: Vec<CallState>,
    paused_until: Vec<u64>,
    events: BinaryHeap<Reverse<Event>>,
    trace: Vec<Trace>,
    next_ready_order: u32,
    next_accepted_order: u16,
    counters: Counters,
    now_ms: u64,
    cursor: u32,
    status: Status,
    event_bound: usize,
}
impl Script {
    pub fn new(source: Arc<WorkQueueSpec>, selection: WorkQueueSelection) -> Result<Self> {
        let settings = source.select(&selection).map_err(|_| Error::Source)?;
        let reserves = source
            .operations
            .iter()
            .filter(|op| matches!(op.action, WorkQueueAction::Reserve { .. }))
            .count();
        // An unsafe job-ID failure can schedule another retry without a new lease.
        let failures = source
            .operations
            .iter()
            .filter(|op| matches!(op.action, WorkQueueAction::Fail { .. }))
            .count();
        let event_bound = source
            .operations
            .len()
            .checked_add(reserves.checked_mul(3).ok_or(Error::Arithmetic)?)
            .and_then(|n| n.checked_add(failures))
            .ok_or(Error::Arithmetic)?;
        if event_bound > EVENT_LIMIT || event_bound > TRACE_LIMIT {
            return Err(Error::EventLimit);
        }
        // A processed commit is within the fixed horizon. Preserve later deadlines.
        source
            .horizon_ms
            .checked_add(settings.visibility_timeout_ms)
            .and_then(|time| time.checked_add(settings.retry_delay_ms))
            .ok_or(Error::Arithmetic)?;
        let bytes = serde_json::to_vec(&(&*source, &settings)).map_err(|_| Error::Source)?;
        let mut hash = blake3::Hasher::new();
        hash.update(b"cogore/work-queue/private-script/v1\0");
        hash.update(&bytes);
        let binding = *hash.finalize().as_bytes();
        let jobs_by_id: BTreeMap<_, _> = source
            .jobs
            .iter()
            .enumerate()
            .map(|(i, id)| (id.as_str(), i as u16))
            .collect();
        let workers: BTreeMap<_, _> = source
            .bindings
            .worker_ids
            .iter()
            .enumerate()
            .map(|(i, id)| (id.as_str(), i as u8))
            .collect();
        let mut calls_by_id = BTreeMap::new();
        let mut call_workers = Vec::with_capacity(reserves);
        let mut actions = Vec::with_capacity(source.operations.len());
        let mut events = BinaryHeap::with_capacity(event_bound);
        for (at, op) in source.operations.iter().enumerate() {
            let action = match &op.action {
                WorkQueueAction::Enqueue { job_id } => Action::Enqueue(jobs_by_id[job_id.as_str()]),
                WorkQueueAction::Reserve {
                    worker_id,
                    reservation_id,
                    commit_delay_ms,
                } => {
                    let call = call_workers.len() as u16;
                    let worker = workers[worker_id.as_str()];
                    calls_by_id.insert(reservation_id.as_str(), call);
                    call_workers.push(worker);
                    Action::Reserve {
                        worker,
                        call,
                        commit_at: op
                            .at_ms
                            .checked_add(*commit_delay_ms)
                            .ok_or(Error::Arithmetic)?,
                    }
                }
                WorkQueueAction::Complete {
                    worker_id,
                    reservation_id,
                } => Action::Complete {
                    worker: workers[worker_id.as_str()],
                    call: calls_by_id[reservation_id.as_str()],
                },
                WorkQueueAction::Fail {
                    worker_id,
                    reservation_id,
                } => Action::Fail {
                    worker: workers[worker_id.as_str()],
                    call: calls_by_id[reservation_id.as_str()],
                },
                WorkQueueAction::PauseWorker {
                    worker_id,
                    duration_ms,
                } => Action::Pause {
                    worker: workers[worker_id.as_str()],
                    until: op
                        .at_ms
                        .checked_add(*duration_ms)
                        .ok_or(Error::Arithmetic)?,
                },
            };
            actions.push(action);
            events.push(Reverse(Event {
                at_ms: op.at_ms,
                phase: 2,
                serial: at as u16,
                kind: EventKind::Authored(at as u16),
            }));
        }
        Ok(Self {
            jobs: vec![
                Job {
                    attempts: 0,
                    accepted_order: None,
                    state: JobState::NotEnqueued
                };
                source.jobs.len()
            ],
            calls: vec![CallState::NotStarted; reserves],
            paused_until: vec![0; workers.len()],
            source,
            selection,
            settings,
            binding,
            actions,
            call_workers,
            events,
            trace: Vec::with_capacity(event_bound),
            next_ready_order: 0,
            next_accepted_order: 0,
            counters: Counters::default(),
            now_ms: 0,
            cursor: 0,
            status: Status::Ready,
            event_bound,
        })
    }
    fn blocked(&self, worker: u8) -> Option<Rejection> {
        if u64::from(worker) >= self.settings.active_workers {
            Some(Rejection::Inactive)
        } else if self.now_ms < self.paused_until[usize::from(worker)] {
            Some(Rejection::Paused)
        } else {
            None
        }
    }
    fn ready_job(&self) -> Option<usize> {
        self.jobs
            .iter()
            .enumerate()
            .filter_map(|(at, job)| {
                if let JobState::Ready { order } = job.state {
                    Some((order, at))
                } else {
                    None
                }
            })
            .min()
            .map(|(_, at)| at)
    }
    fn ready(&mut self, at: usize) {
        self.jobs[at].state = JobState::Ready {
            order: self.next_ready_order,
        };
        self.next_ready_order = self
            .next_ready_order
            .checked_add(1)
            .expect("The event bound limits ready transitions.");
    }
    fn unfinished(&self) -> usize {
        self.jobs
            .iter()
            .filter(|job| job.state.unfinished())
            .count()
    }
    fn close_calls(&mut self, job: JobId) {
        for call in &mut self.calls {
            if let CallState::Issued {
                receipt, closed, ..
            } = call
                && receipt.job == job
            {
                *closed = true;
            }
        }
    }
    fn failure(&mut self, at: usize, receipt: Receipt, witnesses: &mut Witnesses) -> Outcome {
        self.close_calls(receipt.job);
        if u64::from(self.jobs[at].attempts) >= self.settings.max_attempts {
            if self.settings.dead_letters {
                self.jobs[at].state = JobState::DeadLetter {
                    receipt,
                    at_ms: self.now_ms,
                };
                self.counters.dead_letters += 1;
                Outcome::DeadLetter
            } else {
                self.jobs[at].state = JobState::Lost {
                    receipt,
                    at_ms: self.now_ms,
                };
                self.counters.lost += 1;
                witnesses.0 |= Witnesses::LOST_JOB;
                Outcome::Lost
            }
        } else {
            self.jobs[at].state = JobState::RetryWait {
                ready_at_ms: self
                    .now_ms
                    .checked_add(self.settings.retry_delay_ms)
                    .expect("Constructor checked every future deadline."),
            };
            Outcome::Retry
        }
    }
    fn next(&self) -> Option<Event> {
        let due = self
            .jobs
            .iter()
            .enumerate()
            .filter_map(|(at, job)| {
                let (time, phase, kind) = match job.state {
                    JobState::Leased { deadline_ms, .. } => {
                        (deadline_ms, 0, EventKind::Expiry(at as u16))
                    }
                    JobState::RetryWait { ready_at_ms } => {
                        (ready_at_ms, 1, EventKind::Retry(at as u16))
                    }
                    _ => return None,
                };
                Some(Event {
                    at_ms: time,
                    phase,
                    serial: job
                        .accepted_order
                        .expect("Only accepted jobs have deadlines."),
                    kind,
                })
            })
            .min();
        match (self.events.peek().map(|e| e.0), due) {
            (Some(a), Some(b)) => Some(a.min(b)),
            (a, b) => a.or(b),
        }
    }
    fn commit_reserve(&mut self, call: usize, witnesses: &mut Witnesses) -> Outcome {
        let worker = self.call_workers[call];
        if let Some(reason) = self.blocked(worker) {
            self.calls[call] = CallState::Rejected(reason);
            return Outcome::Rejected(reason);
        }
        let CallState::Pending { read } = self.calls[call] else {
            unreachable!("One commit follows each started call.")
        };
        let candidate = if self.settings.reservation_mode == ReservationMode::CompareAndSet {
            self.ready_job().map(|at| Read {
                job: JobId(at as u16),
                attempt: self.jobs[at].attempts + 1,
            })
        } else {
            read
        };
        let Some(read) = candidate else {
            self.calls[call] = CallState::Empty;
            return Outcome::Empty;
        };
        let at = usize::from(read.job.0);
        if self.calls.iter().any(|call| {
            matches!(call, CallState::Issued { receipt, deadline_ms, closed: false, .. }
            if receipt.job == read.job && *deadline_ms > self.now_ms)
        }) {
            witnesses.0 |= Witnesses::OVERLAP;
        }
        if self.jobs[at].state.terminal() {
            witnesses.0 |= Witnesses::TERMINAL_REOPENED;
        }
        if read.attempt != self.jobs[at].attempts + 1 {
            witnesses.0 |= Witnesses::ATTEMPT_ORDER;
        }
        let deadline_ms = self
            .now_ms
            .checked_add(self.settings.visibility_timeout_ms)
            .expect("Constructor checked every future deadline.");
        let receipt = Receipt {
            job: read.job,
            worker: WorkerId(worker),
            attempt: read.attempt,
        };
        self.jobs[at].attempts = read.attempt;
        self.jobs[at].state = JobState::Leased {
            receipt,
            deadline_ms,
        };
        self.calls[call] = CallState::Issued {
            receipt,
            at_ms: self.now_ms,
            deadline_ms,
            closed: false,
        };
        self.counters.reservations += 1;
        if self.unfinished() as u64 > self.settings.capacity_jobs {
            witnesses.0 |= Witnesses::CAPACITY;
        }
        Outcome::Reserved(receipt)
    }
    fn callback(
        &mut self,
        worker: u8,
        call: usize,
        complete: bool,
        witnesses: &mut Witnesses,
    ) -> Outcome {
        if let Some(reason) = self.blocked(worker) {
            return Outcome::Rejected(reason);
        }
        let CallState::Issued { receipt, .. } = self.calls[call] else {
            return Outcome::Rejected(Rejection::NoReceipt);
        };
        let at = usize::from(receipt.job.0);
        let supplied = Receipt {
            worker: WorkerId(worker),
            ..receipt
        };
        let current = self.jobs[at].state;
        let valid = matches!(current, JobState::Leased { receipt: live, deadline_ms } if live == supplied && self.now_ms < deadline_ms);
        if let JobState::Completed {
            receipt: accepted, ..
        } = current
        {
            return if complete
                && (accepted == supplied || self.settings.completion_mode == CompletionMode::JobId)
            {
                Outcome::AlreadyCompleted
            } else {
                Outcome::Rejected(Rejection::InvalidReceipt)
            };
        }
        if current.terminal() {
            return Outcome::Rejected(Rejection::InvalidReceipt);
        }
        if !valid && self.settings.completion_mode == CompletionMode::Receipt {
            return Outcome::Rejected(Rejection::InvalidReceipt);
        }
        if !valid {
            witnesses.0 |= Witnesses::STALE_WRITE;
        }
        if supplied.worker != receipt.worker {
            witnesses.0 |= Witnesses::WRONG_WORKER;
        }
        if complete {
            self.close_calls(receipt.job);
            self.jobs[at].state = JobState::Completed {
                receipt: supplied,
                at_ms: self.now_ms,
            };
            self.counters.completed += 1;
            Outcome::Completed
        } else {
            self.counters.failures += 1;
            self.failure(at, supplied, witnesses)
        }
    }
    fn process(&mut self, event: Event) -> Trace {
        self.now_ms = event.at_ms;
        let mut witnesses = Witnesses::default();
        let outcome = match event.kind {
            EventKind::Expiry(job) => {
                let at = usize::from(job);
                let JobState::Leased { receipt, .. } = self.jobs[at].state else {
                    unreachable!()
                };
                self.counters.expirations += 1;
                let terminal = self.failure(at, receipt, &mut witnesses);
                if terminal == Outcome::Retry {
                    Outcome::Expired
                } else {
                    terminal
                }
            }
            EventKind::Retry(job) => {
                self.ready(usize::from(job));
                self.counters.retries_ready += 1;
                Outcome::RetryReady
            }
            EventKind::Commit(call) => {
                self.events.pop();
                self.commit_reserve(usize::from(call), &mut witnesses)
            }
            EventKind::Authored(at) => {
                self.events.pop();
                match self.actions[usize::from(at)] {
                    Action::Enqueue(job) => {
                        let at = usize::from(job);
                        if self.jobs[at].state != JobState::NotEnqueued {
                            Outcome::Duplicate
                        } else if self.unfinished() as u64 >= self.settings.capacity_jobs {
                            Outcome::Rejected(Rejection::QueueFull)
                        } else {
                            self.jobs[at].accepted_order = Some(self.next_accepted_order);
                            self.next_accepted_order += 1;
                            self.ready(at);
                            self.counters.enqueued += 1;
                            Outcome::Enqueued
                        }
                    }
                    Action::Reserve {
                        worker,
                        call,
                        commit_at,
                    } => {
                        if let Some(reason) = self.blocked(worker) {
                            self.calls[usize::from(call)] = CallState::Rejected(reason);
                            Outcome::Rejected(reason)
                        } else {
                            let read = self.ready_job().map(|at| Read {
                                job: JobId(at as u16),
                                attempt: self.jobs[at].attempts + 1,
                            });
                            self.calls[usize::from(call)] = CallState::Pending { read };
                            self.events.push(Reverse(Event {
                                at_ms: commit_at,
                                phase: 3,
                                serial: at,
                                kind: EventKind::Commit(call),
                            }));
                            Outcome::ReserveStarted
                        }
                    }
                    Action::Complete { worker, call } => {
                        self.callback(worker, usize::from(call), true, &mut witnesses)
                    }
                    Action::Fail { worker, call } => {
                        self.callback(worker, usize::from(call), false, &mut witnesses)
                    }
                    Action::Pause { worker, until } => {
                        if u64::from(worker) >= self.settings.active_workers {
                            Outcome::Rejected(Rejection::Inactive)
                        } else {
                            self.paused_until[usize::from(worker)] =
                                self.paused_until[usize::from(worker)].max(until);
                            Outcome::Paused
                        }
                    }
                }
            }
        };
        self.cursor += 1;
        self.status = Status::Running;
        Trace {
            cursor: self.cursor,
            event,
            outcome,
            witnesses,
        }
    }
    pub fn step(&mut self, max_events: u16) -> Result<u16> {
        if !(1..=256).contains(&max_events) {
            return Err(Error::StepLimit);
        }
        if matches!(self.status, Status::Exhausted | Status::Horizon) {
            return Ok(0);
        }
        let mut processed = 0;
        while processed < max_events {
            let Some(event) = self.next() else {
                break;
            };
            if event.at_ms > self.source.horizon_ms {
                break;
            }
            if self.cursor as usize >= self.event_bound || self.trace.len() >= TRACE_LIMIT {
                return Err(Error::EventLimit);
            }
            let trace = self.process(event);
            self.trace.push(trace);
            processed += 1;
        }
        match self.next() {
            None => self.status = Status::Exhausted,
            Some(event) if event.at_ms > self.source.horizon_ms => {
                self.now_ms = self.source.horizon_ms;
                self.status = Status::Horizon;
            }
            _ => (),
        }
        Ok(processed)
    }
    pub fn time_ms(&self) -> u64 {
        self.now_ms
    }
    pub fn trace(&self) -> &[Trace] {
        &self.trace
    }
    pub fn snapshot(&self) -> Snapshot {
        let mut pending_events: Vec<_> = self.events.iter().map(|event| event.0).collect();
        for (at, job) in self.jobs.iter().enumerate() {
            let event = match job.state {
                JobState::Leased { deadline_ms, .. } => {
                    Some((deadline_ms, 0, EventKind::Expiry(at as u16)))
                }
                JobState::RetryWait { ready_at_ms } => {
                    Some((ready_at_ms, 1, EventKind::Retry(at as u16)))
                }
                _ => None,
            };
            if let Some((at_ms, phase, kind)) = event {
                pending_events.push(Event {
                    at_ms,
                    phase,
                    serial: job.accepted_order.unwrap(),
                    kind,
                });
            }
        }
        pending_events.sort();
        let completed: Vec<_> = self
            .jobs
            .iter()
            .enumerate()
            .filter(|(_, job)| matches!(job.state, JobState::Completed { .. }))
            .map(|(at, _)| &self.source.jobs[at])
            .collect();
        let dead: Vec<_> = self
            .jobs
            .iter()
            .enumerate()
            .filter(|(_, job)| matches!(job.state, JobState::DeadLetter { .. }))
            .map(|(at, _)| &self.source.jobs[at])
            .collect();
        let pass = self.status == Status::Exhausted
            && self.unfinished() == 0
            && self.trace.iter().all(|row| row.witnesses.0 == 0)
            && completed.len() == self.source.expected.completed.len()
            && completed
                .iter()
                .all(|id| self.source.expected.completed.contains(id))
            && dead.len() == self.source.expected.dead_letters.len()
            && dead
                .iter()
                .all(|id| self.source.expected.dead_letters.contains(id));
        Snapshot {
            binding: self.binding,
            cursor: self.cursor,
            now_ms: self.now_ms,
            status: self.status,
            jobs: self.jobs.clone(),
            calls: self.calls.clone(),
            paused_until: self.paused_until.clone(),
            next_ready_order: self.next_ready_order,
            next_accepted_order: self.next_accepted_order,
            counters: self.counters,
            pending_events,
            trace: self.trace.clone(),
            pass,
        }
    }
    fn replay_to(&mut self, cursor: u32) -> Result<()> {
        if cursor as usize > self.event_bound {
            return Err(Error::Replay);
        }
        while self.cursor < cursor {
            if self.step(1)? == 0 {
                return Err(Error::Replay);
            }
        }
        Ok(())
    }
    // Only law tests accept private snapshots. The host never imports them.
    #[allow(dead_code)]
    pub fn restore(
        source: Arc<WorkQueueSpec>,
        selection: WorkQueueSelection,
        saved: &Snapshot,
    ) -> Result<Self> {
        let mut script = Self::new(source, selection)?;
        if script.binding != saved.binding {
            return Err(Error::Replay);
        }
        script.replay_to(saved.cursor)?;
        if script.snapshot() != *saved {
            return Err(Error::Replay);
        }
        Ok(script)
    }
    pub fn scrub(&self, cursor: u32) -> Result<Snapshot> {
        if cursor > self.cursor {
            return Err(Error::Replay);
        }
        let mut script = Self::new(Arc::clone(&self.source), self.selection.clone())?;
        script.replay_to(cursor)?;
        Ok(script.snapshot())
    }
}
