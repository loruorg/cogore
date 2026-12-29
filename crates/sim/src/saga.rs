//! Bounded saga progress. Counts are tasks and times are seconds.
//!
//! The adapter owns routes, capacity, delays, and terminal failure policy. A
//! started action has no effect until `finish` receives its physical result.
//! Each of at most 64 exact cohorts keeps physical effects separate from the
//! acknowledged journal. There is no merge approximation or dropped overflow.
//! A controller failure cancels claims; the adapter must first report effects
//! that already happened (with zero acknowledgments when the reply was lost).
use crate::SimError;

#[cfg(feature = "replay-state")]
#[path = "replay_state/saga.rs"]
mod replay_state;

const COHORTS: usize = 64;
const MAX_COUNT: f64 = 9_007_199_254_740_991.0;

#[derive(Clone, Copy, Debug, Default)]
pub struct Policy {
    pub durable: bool,
    pub compensate: bool,
    pub idempotency: bool,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ActionKind {
    Forward,
    Compensate,
}
#[derive(Clone, Copy, Debug)]
pub struct ReadyAction {
    pub batch: u64,
    pub step: usize,
    pub kind: ActionKind,
    pub count: f64,
    pub born: f64,
}
#[derive(Clone, Copy, Debug)]
pub struct Claim {
    action: ReadyAction,
    token: u64,
}
impl Claim {
    pub fn action(self) -> ReadyAction {
        self.action
    }
}
#[derive(Clone, Copy, Debug, Default)]
pub struct Effects {
    pub forward_effects: f64,
    pub compensation_effects: f64,
    pub duplicates: f64,
    pub completed: f64,
    pub compensated: f64,
    /// Failed tasks that still have one or more uncompensated effects.
    pub uncompensated: f64,
}
impl Effects {
    fn add(&mut self, other: Self) {
        self.forward_effects += other.forward_effects;
        self.compensation_effects += other.compensation_effects;
        self.duplicates += other.duplicates;
        self.completed += other.completed;
        self.compensated += other.compensated;
        self.uncompensated += other.uncompensated;
    }
}
#[derive(Clone, Copy, Debug)]
struct Cohort {
    id: u64,
    count: f64,
    born: f64,
    step: usize,
    kind: ActionKind,
    claim: Option<u64>,
    journal: u16,
    applied: u16,
    undone: u16,
    live: u16,
}
impl Cohort {
    fn action(self) -> ReadyAction {
        ReadyAction {
            batch: self.id,
            step: self.step,
            kind: self.kind,
            count: self.count,
            born: self.born,
        }
    }
}
pub struct SagaState {
    compensation: Vec<bool>,
    policy: Policy,
    cohorts: Vec<Cohort>,
    serial: u64,
    admitted: f64,
    totals: Effects,
    last_time: f64,
    completion_time: f64,
}
impl SagaState {
    /// Change controller settings without discarding its journal or effects.
    pub fn set_policy(&mut self, policy: Policy) {
        self.policy = policy;
    }
    pub fn new(compensation: &[bool], policy: Policy) -> Result<Self, SimError> {
        if !(1..=16).contains(&compensation.len()) {
            return Err(SimError::Invalid("A saga needs 1 to 16 steps".into()));
        }
        Ok(Self {
            compensation: compensation.to_vec(),
            policy,
            cohorts: Vec::with_capacity(COHORTS),
            serial: 0,
            admitted: 0.0,
            totals: Effects::default(),
            last_time: 0.0,
            completion_time: 0.0,
        })
    }
    fn time(&mut self, now: f64) -> Result<f64, SimError> {
        let tolerance = 8.0 * f64::EPSILON * now.abs().max(self.last_time.abs()).max(1.0);
        if !now.is_finite() || now < 0.0 || self.last_time - now > tolerance {
            return Err(SimError::Invalid(
                "Saga time must be finite and monotonic".into(),
            ));
        }
        self.last_time = self.last_time.max(now);
        Ok(self.last_time)
    }
    fn count(count: f64) -> Result<(), SimError> {
        if !count.is_finite() || !(0.0..=MAX_COUNT).contains(&count) {
            return Err(SimError::Invalid("Saga count is out of range".into()));
        }
        Ok(())
    }
    fn id(&mut self) -> u64 {
        self.serial += 1;
        self.serial
    }
    pub fn admit(&mut self, count: f64, now: f64) -> Result<(), SimError> {
        Self::count(count)?;
        let now = self.time(now)?;
        if count == 0.0 {
            return Ok(());
        }
        Self::count(self.admitted + count)?;
        if let Some(previous) = self.cohorts.last_mut()
            && previous.born == now
            && previous.step == 0
            && previous.kind == ActionKind::Forward
            && previous.claim.is_none()
            && previous.applied == 0
        {
            previous.count += count;
            self.admitted += count;
            return Ok(());
        }
        if self.cohorts.len() == COHORTS {
            return Err(SimError::Unsupported(
                "Too many distinct saga cohorts".into(),
            ));
        }
        let id = self.id();
        self.cohorts.push(Cohort {
            id,
            count,
            born: now,
            step: 0,
            kind: ActionKind::Forward,
            claim: None,
            journal: 0,
            applied: 0,
            undone: 0,
            live: 0,
        });
        self.admitted += count;
        Ok(())
    }
    pub fn ready(&self) -> impl Iterator<Item = ReadyAction> + '_ {
        self.cohorts
            .iter()
            .filter(|batch| batch.claim.is_none())
            .map(|batch| batch.action())
    }
    pub fn start(&mut self, batch: u64, maximum: f64, now: f64) -> Result<Option<Claim>, SimError> {
        Self::count(maximum)?;
        self.time(now)?;
        let Some(index) = self
            .cohorts
            .iter()
            .position(|item| item.id == batch && item.claim.is_none())
        else {
            return Ok(None);
        };
        if maximum == 0.0 {
            return Ok(None);
        }
        let mut work = self.cohorts[index];
        if maximum < work.count {
            if self.cohorts.len() == COHORTS {
                return Err(SimError::Unsupported(
                    "Too many distinct saga cohorts".into(),
                ));
            }
            let mut remainder = work;
            remainder.id = self.id();
            remainder.count -= maximum;
            work.count = maximum;
            self.cohorts.insert(index + 1, remainder);
        }
        let token = self.id();
        work.claim = Some(token);
        self.cohorts[index] = work;
        Ok(Some(Claim {
            action: work.action(),
            token,
        }))
    }
    /// `success_fraction` is the fraction with an applied physical action.
    /// `ack_fraction` is the acknowledged fraction of those successful actions.
    /// Unacknowledged work retries unless the adapter declares terminal failure.
    pub fn finish(
        &mut self,
        claim: Claim,
        now: f64,
        success_fraction: f64,
        ack_fraction: f64,
        terminal_failure: bool,
    ) -> Result<Effects, SimError> {
        if [success_fraction, ack_fraction]
            .iter()
            .any(|n| !n.is_finite() || !(0.0..=1.0).contains(n))
        {
            return Err(SimError::Invalid(
                "Saga result fractions must be between zero and one".into(),
            ));
        }
        let now = self.time(now)?;
        let Some(index) = self
            .cohorts
            .iter()
            .position(|batch| batch.id == claim.action.batch && batch.claim == Some(claim.token))
        else {
            // A repeated callback is not another physical delivery.
            return Ok(Effects::default());
        };
        let original = self.cohorts[index];
        let acknowledged = original.count * success_fraction * ack_fraction;
        let unacknowledged = original.count * success_fraction - acknowledged;
        let failed = original.count - acknowledged - unacknowledged;
        let pieces = [
            (acknowledged, true, true),
            (unacknowledged, true, false),
            (failed, false, false),
        ];
        let needed = pieces.iter().filter(|(count, _, _)| *count > 0.0).count();
        if self.cohorts.len() - 1 + needed > COHORTS {
            return Err(SimError::Unsupported(
                "Too many distinct saga result cohorts".into(),
            ));
        }
        self.cohorts.remove(index);
        let mut effects = Effects::default();
        for (count, success, ack) in pieces {
            if count <= 0.0 {
                continue;
            }
            let mut batch = original;
            batch.count = count;
            batch.claim = None;
            batch.id = self.id();
            let bit = 1 << batch.step;
            if success {
                let repeated = match batch.kind {
                    ActionKind::Forward => batch.applied & bit != 0,
                    ActionKind::Compensate => batch.undone & bit != 0,
                };
                if !repeated || !self.policy.idempotency {
                    if repeated {
                        effects.duplicates += count;
                    }
                    match batch.kind {
                        ActionKind::Forward => {
                            effects.forward_effects += count;
                            batch.applied |= bit;
                            batch.live |= bit;
                        }
                        ActionKind::Compensate => {
                            effects.compensation_effects += count;
                            batch.undone |= bit;
                            batch.live &= !bit;
                        }
                    }
                }
            }
            let mut settled = false;
            if ack {
                match batch.kind {
                    ActionKind::Forward => {
                        batch.journal |= bit;
                        batch.step += 1;
                        if batch.step == self.compensation.len() {
                            effects.completed += count;
                            settled = true;
                        }
                    }
                    ActionKind::Compensate => {
                        batch.journal &= !bit;
                        settled = self.abort(&mut batch, &mut effects);
                    }
                }
            } else if terminal_failure {
                if batch.kind == ActionKind::Compensate {
                    // A failed compensation remains a visible failed task.
                    effects.uncompensated += if batch.live != 0 { count } else { 0.0 };
                    effects.compensated += if batch.live == 0 { count } else { 0.0 };
                    settled = true;
                } else {
                    settled = self.abort(&mut batch, &mut effects);
                }
            }
            if settled {
                self.completion_time = self.completion_time.max(now);
            } else {
                self.cohorts.push(batch);
            }
        }
        self.totals.add(effects);
        Ok(effects)
    }
    fn abort(&self, batch: &mut Cohort, effects: &mut Effects) -> bool {
        if self.policy.compensate {
            for step in (0..self.compensation.len()).rev() {
                let bit = 1 << step;
                if batch.journal & bit != 0 {
                    if self.compensation[step] {
                        batch.step = step;
                        batch.kind = ActionKind::Compensate;
                        return false;
                    }
                    batch.journal &= !bit;
                }
            }
        }
        if batch.live == 0 {
            effects.compensated += batch.count;
        } else {
            effects.uncompensated += batch.count;
        }
        true
    }
    pub fn controller_failure(&mut self, now: f64) -> Result<(), SimError> {
        self.time(now)?;
        for batch in &mut self.cohorts {
            batch.claim = None;
            if !self.policy.durable {
                batch.journal = 0;
                batch.step = 0;
                batch.kind = ActionKind::Forward;
            }
        }
        Ok(())
    }
    pub fn pending(&self) -> f64 {
        self.cohorts.iter().map(|batch| batch.count).sum()
    }
    pub fn admitted(&self) -> f64 {
        self.admitted
    }
    pub fn completed(&self) -> f64 {
        self.totals.completed
    }
    pub fn compensated(&self) -> f64 {
        self.totals.compensated
    }
    pub fn uncompensated(&self) -> f64 {
        self.totals.uncompensated
    }
    pub fn duplicates(&self) -> f64 {
        self.totals.duplicates
    }
    pub fn completion_time(&self) -> f64 {
        self.completion_time
    }
    pub fn totals(&self) -> Effects {
        self.totals
    }
}
