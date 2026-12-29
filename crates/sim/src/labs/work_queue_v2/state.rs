use std::collections::BTreeMap;

pub(super) type Actor = usize;
pub(super) type Job = usize;
pub(super) type Call = usize;
pub(super) type Route = usize;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(super) struct Receipt {
    pub job: Job,
    pub worker: Actor,
    pub issuer: Actor,
    pub authority: Actor,
    pub attempt: u16,
    pub generation: u32,
    pub deadline: u32,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum CloseReason {
    Failed,
    Expired,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Closure {
    pub receipt: Receipt,
    pub reason: CloseReason,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Candidate {
    pub job: Job,
    pub closure: Option<Closure>,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct PendingClaim {
    pub call: Call,
    pub generation: u32,
    pub next_attempt: u16,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum RowState {
    Ready,
    Leased(Receipt),
    RetryWait(Closure),
    Exhausted(Closure),
    Completed(Receipt),
    DeadLetter(Closure),
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Row {
    pub generation: u32,
    pub attempts: u16,
    pub pending: Option<PendingClaim>,
    pub state: RowState,
}
impl Default for Row {
    fn default() -> Self {
        Self {
            generation: 0,
            attempts: 0,
            pending: None,
            state: RowState::Ready,
        }
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct TimerSlot {
    pub closure: Closure,
    pub due: u32,
    pub emitted: bool,
}
#[derive(Clone, Debug)]
pub(super) struct Inbox {
    pub admitted: Vec<bool>,
    pub tokens: Vec<bool>,
    pub ready: Vec<Candidate>,
    pub direct: BTreeMap<Call, Receipt>,
    pub generation: Vec<u32>,
    pub attempts: Vec<u16>,
}
impl Inbox {
    pub fn new(jobs: usize) -> Self {
        Self {
            admitted: vec![false; jobs],
            tokens: vec![false; jobs],
            ready: Vec::new(),
            direct: BTreeMap::new(),
            generation: vec![0; jobs],
            attempts: vec![0; jobs],
        }
    }
    pub fn occupancy(&self) -> usize {
        self.tokens.iter().filter(|v| **v).count()
    }
}
#[derive(Clone, Debug)]
pub(super) enum NodeState {
    Producer,
    Worker {
        paused_until: u32,
    },
    Inbox(Inbox),
    Dispatcher {
        rows: Vec<Row>,
    },
    Store {
        rows: Vec<Row>,
        retained: Vec<Option<Closure>>,
    },
    Timer {
        slots: Vec<Option<TimerSlot>>,
    },
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Callback {
    Complete,
    Fail,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum ClosedOutcome {
    Completed,
    Failed,
    Expired,
}
#[derive(Clone, Debug)]
pub(super) struct CallState {
    pub id: String,
    pub worker: Actor,
    pub delay: u32,
    pub started: bool,
    pub route: Option<Route>,
    pub issuer: Option<Actor>,
    pub authority: Option<Actor>,
    pub candidate: Option<Candidate>,
    pub generation: Option<u32>,
    pub receipt: Option<Receipt>,
    pub delivered: bool,
    pub closed: Option<ClosedOutcome>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(super) struct EventKey {
    pub time: u32,
    pub round: u8,
    pub phase: u8,
    pub sequence: u64,
}
#[derive(Clone, Debug)]
pub(super) enum Event {
    Source(usize),
    Commit(Call),
    Expiry(Receipt),
    Timer {
        actor: Actor,
        job: Job,
        slot: TimerSlot,
    },
    Delivery {
        route: Route,
        reply: bool,
        message: Message,
    },
}
#[derive(Clone, Copy, Debug)]
pub(super) enum Message {
    Submit(Job),
    Reserve(Call),
    Fetch(Call),
    Candidate {
        call: Call,
        candidate: Option<Candidate>,
    },
    Prepare(Call),
    Prepared {
        call: Call,
        accepted: bool,
    },
    Take(Call),
    Taken {
        call: Call,
        accepted: bool,
    },
    Finalize(Call),
    Finalized {
        call: Call,
        receipt: Option<Receipt>,
    },
    Cancel(Call),
    Cancelled(Call),
    Reserved {
        call: Call,
        receipt: Receipt,
    },
    Callback {
        call: Call,
        worker: Actor,
        kind: Callback,
    },
    Close {
        receipt: Receipt,
        reason: CloseReason,
    },
    Complete {
        receipt: Receipt,
        worker: Actor,
    },
    Completed {
        receipt: Receipt,
        accepted: bool,
    },
    Closed {
        closure: Closure,
        accepted: bool,
        exhausted: bool,
    },
    Schedule(Closure),
    Ready(Closure),
    Release {
        job: Job,
    },
    Released {
        job: Job,
    },
    Append(Closure),
    Appended {
        closure: Closure,
        accepted: bool,
    },
    Retain(Closure),
    Retained {
        closure: Closure,
        accepted: bool,
    },
}
impl Message {
    pub fn call(self) -> Option<Call> {
        match self {
            Self::Reserve(c)
            | Self::Fetch(c)
            | Self::Prepare(c)
            | Self::Take(c)
            | Self::Finalize(c)
            | Self::Cancel(c)
            | Self::Cancelled(c) => Some(c),
            Self::Candidate { call, .. }
            | Self::Prepared { call, .. }
            | Self::Taken { call, .. }
            | Self::Finalized { call, .. }
            | Self::Reserved { call, .. }
            | Self::Callback { call, .. } => Some(call),
            _ => None,
        }
    }
    pub fn name(self) -> &'static str {
        match self {
            Self::Submit(_) => "submit",
            Self::Reserve(_) => "reserve",
            Self::Fetch(_) => "fetch",
            Self::Candidate { .. } => "candidate",
            Self::Prepare(_) => "prepare",
            Self::Prepared { .. } => "prepared",
            Self::Take(_) => "take",
            Self::Taken { .. } => "taken",
            Self::Finalize(_) => "finalize",
            Self::Finalized { .. } => "finalized",
            Self::Cancel(_) => "cancel",
            Self::Cancelled(_) => "cancelled",
            Self::Reserved { .. } => "reserved",
            Self::Callback {
                kind: Callback::Complete,
                ..
            } => "callbackComplete",
            Self::Callback {
                kind: Callback::Fail,
                ..
            } => "callbackFail",
            Self::Close { .. } => "close",
            Self::Complete { .. } => "complete",
            Self::Completed { .. } => "completed",
            Self::Closed { .. } => "closed",
            Self::Schedule(_) => "schedule",
            Self::Ready(_) => "ready",
            Self::Release { .. } => "release",
            Self::Released { .. } => "released",
            Self::Append(_) => "append",
            Self::Appended { .. } => "appended",
            Self::Retain(_) => "retain",
            Self::Retained { .. } => "retained",
        }
    }
}
