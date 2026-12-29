//! Private named-job queue. No public codec, host clock or fluid state is used.
use std::sync::Arc;

pub const MAX_JOBS: usize = 256;
pub const MAX_WORKERS: usize = 8;
pub const MAX_COMMANDS: u32 = 4096;
pub const MAX_TRANSITIONS: u32 = 8192;
pub const MAX_TIME_MS: u64 = 600_000;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct JobId(pub u16);
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct WorkerId(pub u8);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Config {
    pub capacity: u16,
    pub visibility_ms: u64,
    pub max_attempts: u8,
    pub retry_delay_ms: u64,
    pub horizon_ms: u64,
    pub max_commands: u32,
    pub max_transitions: u32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Error {
    Config,
    Binding,
    UnknownJob,
    UnknownWorker,
    QueueFull,
    InvalidReceipt,
    TimeReversal,
    Horizon,
    Overflow,
    CommandLimit,
    TransitionLimit,
    SnapshotDefinition,
    SnapshotState,
}

type Result<T> = std::result::Result<T, Error>;

/// Constructor input is trusted by the later adapter, but still range checked.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Definition {
    config: Config,
    jobs: Vec<String>,
    workers: Vec<String>,
}
impl Definition {
    pub fn new(config: Config, jobs: Vec<String>, workers: Vec<String>) -> Result<Self> {
        if !(1..=MAX_JOBS as u16).contains(&config.capacity)
            || !(1..=60_000).contains(&config.visibility_ms)
            || !(1..=16).contains(&config.max_attempts)
            || config.retry_delay_ms > 60_000
            || config.horizon_ms > MAX_TIME_MS
            || !(1..=MAX_COMMANDS).contains(&config.max_commands)
            || !(1..=MAX_TRANSITIONS).contains(&config.max_transitions)
        {
            return Err(Error::Config);
        }
        // Deadlines may be later than the horizon. They are not truncated.
        config
            .horizon_ms
            .checked_add(config.visibility_ms)
            .and_then(|time| time.checked_add(config.retry_delay_ms))
            .ok_or(Error::Overflow)?;
        fn names(values: &[String], max: usize) -> bool {
            !values.is_empty()
                && values.len() <= max
                && values.iter().enumerate().all(|(at, value)| {
                    let bytes = value.as_bytes();
                    (1..=64).contains(&bytes.len())
                        && bytes[0].is_ascii_alphanumeric()
                        && bytes
                            .iter()
                            .all(|b| b.is_ascii_alphanumeric() || b"._-".contains(b))
                        && !values[..at].contains(value)
                })
        }
        if !names(&jobs, MAX_JOBS) || !names(&workers, MAX_WORKERS) {
            return Err(Error::Binding);
        }
        Ok(Self {
            config,
            jobs,
            workers,
        })
    }
    pub fn config(&self) -> Config {
        self.config
    }
    pub fn jobs(&self) -> &[String] {
        &self.jobs
    }
    pub fn workers(&self) -> &[String] {
        &self.workers
    }
    pub fn job_id(&self, name: &str) -> Option<JobId> {
        self.jobs
            .iter()
            .position(|id| id == name)
            .map(|at| JobId(at as u16))
    }
    pub fn worker_id(&self, name: &str) -> Option<WorkerId> {
        self.workers
            .iter()
            .position(|id| id == name)
            .map(|at| WorkerId(at as u8))
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Receipt {
    pub job: JobId,
    pub worker: WorkerId,
    pub attempt: u8,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Failure {
    Failed,
    Expired,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum JobState {
    NotEnqueued,
    Ready {
        order: u32,
    },
    Leased {
        receipt: Receipt,
        reserved_at_ms: u64,
        deadline_ms: u64,
    },
    RetryWait {
        ready_at_ms: u64,
    },
    Completed {
        receipt: Receipt,
        at_ms: u64,
    },
    DeadLetter {
        receipt: Receipt,
        at_ms: u64,
        cause: Failure,
    },
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Job {
    pub attempts: u8,
    pub accepted_order: Option<u16>,
    pub state: JobState,
}
const EMPTY: Job = Job {
    attempts: 0,
    accepted_order: None,
    state: JobState::NotEnqueued,
};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Counters {
    pub enqueued: u32,
    pub reservations: u32,
    pub completed: u32,
    pub failures: u32,
    pub expirations: u32,
    pub retries_ready: u32,
    pub dead_letters: u32,
}
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Counts {
    pub ready: u16,
    pub leased: u16,
    pub retry_wait: u16,
    pub completed: u16,
    pub dead_letters: u16,
}
impl Counts {
    pub fn unfinished(self) -> u16 {
        self.ready + self.leased + self.retry_wait
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Command {
    AdvanceTo(u64),
    Enqueue(JobId),
    Reserve(WorkerId),
    Complete(Receipt),
    Fail(Receipt),
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Outcome {
    Advanced,
    Unchanged,
    Enqueued,
    AlreadyEnqueued,
    Reserved(Receipt),
    Empty,
    Completed,
    AlreadyCompleted,
    Retry { ready_at_ms: u64 },
    DeadLetter,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Snapshot {
    pub definition: Definition,
    pub now_ms: u64,
    pub jobs: Vec<Job>,
    pub counters: Counters,
    pub transitions: u32,
    pub next_ready_order: u32,
    pub next_accepted_order: u16,
    pub history: Vec<Command>,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct State {
    now_ms: u64,
    jobs: [Job; MAX_JOBS],
    counters: Counters,
    transitions: u32,
    next_ready_order: u32,
    next_accepted_order: u16,
}

pub struct Queue {
    definition: Arc<Definition>,
    state: State,
    history: Vec<Command>,
}
impl Queue {
    pub fn new(definition: Arc<Definition>) -> Self {
        let history = Vec::with_capacity(definition.config.max_commands as usize);
        Self {
            definition,
            state: State {
                now_ms: 0,
                jobs: [EMPTY; MAX_JOBS],
                counters: Counters::default(),
                transitions: 0,
                next_ready_order: 0,
                next_accepted_order: 0,
            },
            history,
        }
    }
    pub fn now_ms(&self) -> u64 {
        self.state.now_ms
    }
    pub fn counters(&self) -> Counters {
        self.state.counters
    }
    pub fn jobs(&self) -> &[Job] {
        &self.state.jobs[..self.definition.jobs.len()]
    }
    pub fn counts(&self) -> Counts {
        counts(self.jobs())
    }
    pub fn history(&self) -> &[Command] {
        &self.history
    }
    pub fn advance_to(&mut self, time_ms: u64) -> Result<Outcome> {
        self.apply(Command::AdvanceTo(time_ms))
    }
    pub fn enqueue(&mut self, job: JobId) -> Result<Outcome> {
        self.apply(Command::Enqueue(job))
    }
    pub fn reserve(&mut self, worker: WorkerId) -> Result<Outcome> {
        self.apply(Command::Reserve(worker))
    }
    pub fn complete(&mut self, receipt: Receipt) -> Result<Outcome> {
        self.apply(Command::Complete(receipt))
    }
    pub fn fail(&mut self, receipt: Receipt) -> Result<Outcome> {
        self.apply(Command::Fail(receipt))
    }

    /// One operation commits only after its complete proposed state is valid.
    pub fn apply(&mut self, command: Command) -> Result<Outcome> {
        let mut next = self.state;
        let outcome = next.apply(&self.definition, command)?;
        if next != self.state {
            if self.history.len() >= self.definition.config.max_commands as usize {
                return Err(Error::CommandLimit);
            }
            next.event(self.definition.config.max_transitions)?;
            self.state = next;
            self.history.push(command);
        }
        Ok(outcome)
    }
    pub fn snapshot(&self) -> Snapshot {
        Snapshot {
            definition: (*self.definition).clone(),
            now_ms: self.state.now_ms,
            jobs: self.jobs().to_vec(),
            counters: self.state.counters,
            transitions: self.state.transitions,
            next_ready_order: self.state.next_ready_order,
            next_accepted_order: self.state.next_accepted_order,
            history: self.history.clone(),
        }
    }
    pub fn restore(definition: Arc<Definition>, snapshot: &Snapshot) -> Result<Self> {
        if *definition != snapshot.definition {
            return Err(Error::SnapshotDefinition);
        }
        if snapshot.history.len() > definition.config.max_commands as usize
            || snapshot.jobs.len() != definition.jobs.len()
        {
            return Err(Error::SnapshotState);
        }
        let mut queue = Self::new(definition);
        for &command in &snapshot.history {
            queue.apply(command).map_err(|_| Error::SnapshotState)?;
        }
        if queue.snapshot() != *snapshot {
            return Err(Error::SnapshotState);
        }
        Ok(queue)
    }
}

fn counts(jobs: &[Job]) -> Counts {
    let mut counts = Counts::default();
    for job in jobs {
        match job.state {
            JobState::NotEnqueued => (),
            JobState::Ready { .. } => counts.ready += 1,
            JobState::Leased { .. } => counts.leased += 1,
            JobState::RetryWait { .. } => counts.retry_wait += 1,
            JobState::Completed { .. } => counts.completed += 1,
            JobState::DeadLetter { .. } => counts.dead_letters += 1,
        }
    }
    counts
}
fn increment(value: &mut u32) -> Result<()> {
    *value = value.checked_add(1).ok_or(Error::Overflow)?;
    Ok(())
}
impl State {
    fn event(&mut self, max: u32) -> Result<()> {
        increment(&mut self.transitions)?;
        if self.transitions > max {
            return Err(Error::TransitionLimit);
        }
        Ok(())
    }
    fn ready(&mut self, at: usize) -> Result<()> {
        let order = self.next_ready_order;
        increment(&mut self.next_ready_order)?;
        self.jobs[at].state = JobState::Ready { order };
        Ok(())
    }
    fn job(&self, definition: &Definition, job: JobId) -> Result<usize> {
        let at = usize::from(job.0);
        if at >= definition.jobs.len() {
            return Err(Error::UnknownJob);
        }
        Ok(at)
    }
    fn worker(&self, definition: &Definition, worker: WorkerId) -> Result<()> {
        if usize::from(worker.0) >= definition.workers.len() {
            return Err(Error::UnknownWorker);
        }
        Ok(())
    }
    fn receipt(&self, definition: &Definition, receipt: Receipt) -> Result<usize> {
        let at = self.job(definition, receipt.job)?;
        self.worker(definition, receipt.worker)?;
        match self.jobs[at].state {
            JobState::Leased {
                receipt: current,
                deadline_ms,
                ..
            } if current == receipt && self.now_ms < deadline_ms => Ok(at),
            _ => Err(Error::InvalidReceipt),
        }
    }
    fn failure(
        &mut self,
        config: Config,
        at: usize,
        receipt: Receipt,
        time: u64,
        cause: Failure,
    ) -> Result<Outcome> {
        if self.jobs[at].attempts >= config.max_attempts {
            self.jobs[at].state = JobState::DeadLetter {
                receipt,
                at_ms: time,
                cause,
            };
            increment(&mut self.counters.dead_letters)?;
            Ok(Outcome::DeadLetter)
        } else {
            let ready_at_ms = time
                .checked_add(config.retry_delay_ms)
                .ok_or(Error::Overflow)?;
            self.jobs[at].state = JobState::RetryWait { ready_at_ms };
            Ok(Outcome::Retry { ready_at_ms })
        }
    }
    fn due(&mut self, definition: &Definition, through: u64) -> Result<()> {
        loop {
            let next = self.jobs[..definition.jobs.len()]
                .iter()
                .enumerate()
                .filter_map(|(at, job)| {
                    let (time, phase) = match job.state {
                        JobState::Leased { deadline_ms, .. } => (deadline_ms, 0_u8),
                        JobState::RetryWait { ready_at_ms } => (ready_at_ms, 1_u8),
                        _ => return None,
                    };
                    (time <= through).then_some((time, phase, job.accepted_order, at))
                })
                .min();
            let Some((time, _, _, at)) = next else {
                return Ok(());
            };
            self.event(definition.config.max_transitions)?;
            match self.jobs[at].state {
                JobState::Leased { receipt, .. } => {
                    increment(&mut self.counters.expirations)?;
                    self.failure(definition.config, at, receipt, time, Failure::Expired)?;
                }
                JobState::RetryWait { .. } => {
                    self.ready(at)?;
                    increment(&mut self.counters.retries_ready)?;
                }
                _ => unreachable!("The selected event has a live deadline."),
            }
        }
    }
    fn apply(&mut self, definition: &Definition, command: Command) -> Result<Outcome> {
        let config = definition.config;
        match command {
            Command::AdvanceTo(time) => {
                if time < self.now_ms {
                    return Err(Error::TimeReversal);
                }
                if time > config.horizon_ms {
                    return Err(Error::Horizon);
                }
                self.due(definition, time)?;
                if time == self.now_ms {
                    return Ok(Outcome::Unchanged);
                }
                self.now_ms = time;
                Ok(Outcome::Advanced)
            }
            Command::Enqueue(job) => {
                let at = self.job(definition, job)?;
                if self.jobs[at].state != JobState::NotEnqueued {
                    return Ok(Outcome::AlreadyEnqueued);
                }
                if counts(&self.jobs[..definition.jobs.len()]).unfinished() >= config.capacity {
                    return Err(Error::QueueFull);
                }
                let order = self.next_accepted_order;
                self.next_accepted_order = order.checked_add(1).ok_or(Error::Overflow)?;
                self.jobs[at].accepted_order = Some(order);
                self.ready(at)?;
                increment(&mut self.counters.enqueued)?;
                Ok(Outcome::Enqueued)
            }
            Command::Reserve(worker) => {
                self.worker(definition, worker)?;
                let at = self.jobs[..definition.jobs.len()]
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
                    .map(|(_, at)| at);
                let Some(at) = at else {
                    return Ok(Outcome::Empty);
                };
                let attempt = self.jobs[at]
                    .attempts
                    .checked_add(1)
                    .ok_or(Error::Overflow)?;
                if attempt > config.max_attempts {
                    return Err(Error::InvalidReceipt);
                }
                let deadline_ms = self
                    .now_ms
                    .checked_add(config.visibility_ms)
                    .ok_or(Error::Overflow)?;
                let receipt = Receipt {
                    job: JobId(at as u16),
                    worker,
                    attempt,
                };
                self.jobs[at].attempts = attempt;
                self.jobs[at].state = JobState::Leased {
                    receipt,
                    reserved_at_ms: self.now_ms,
                    deadline_ms,
                };
                increment(&mut self.counters.reservations)?;
                Ok(Outcome::Reserved(receipt))
            }
            Command::Complete(receipt) => {
                let at = self.job(definition, receipt.job)?;
                self.worker(definition, receipt.worker)?;
                if matches!(self.jobs[at].state, JobState::Completed { receipt: accepted, .. } if accepted == receipt)
                {
                    return Ok(Outcome::AlreadyCompleted);
                }
                let at = self.receipt(definition, receipt)?;
                self.jobs[at].state = JobState::Completed {
                    receipt,
                    at_ms: self.now_ms,
                };
                increment(&mut self.counters.completed)?;
                Ok(Outcome::Completed)
            }
            Command::Fail(receipt) => {
                let at = self.receipt(definition, receipt)?;
                let result = self.failure(config, at, receipt, self.now_ms, Failure::Failed)?;
                increment(&mut self.counters.failures)?;
                // Zero-delay retries become ready before the next command at this time.
                self.due(definition, self.now_ms)?;
                Ok(result)
            }
        }
    }
}
