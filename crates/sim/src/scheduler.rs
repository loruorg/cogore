//! A lease selects one scheduler for a fixed stream of due jobs. Counts are
//! fluid job counts, times are monotonic seconds, and tokens are increasing
//! integers. The adapter supplies actual capacity before a claim and calls
//! complete only after the physical effect path finishes.
//!
//! Each node can hold one physical batch. A stopped or disconnected node can
//! retain that batch while another leader takes the same unfinished work.
//! Fencing rejects an old token; idempotency suppresses an already applied
//! effect. These are separate checks. At most 500 nodes and 64 due spans are
//! retained. Admission requires nondecreasing due times, which matches one
//! class with a fixed due delay. The state does not approximate due times.
use crate::SimError;
use std::collections::VecDeque;

#[cfg(feature = "replay-state")]
#[path = "replay_state/scheduler.rs"]
mod replay_state;

const MAX_NODES: usize = 500;
const MAX_SPANS: usize = 64;
const MAX_COUNT: f64 = 9_007_199_254_740_991.0;
const EPS: f64 = 1e-8;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Claim {
    node: usize,
    token: u64,
    serial: u64,
    from: f64,
    to: f64,
    due_at: f64,
    fenced: bool,
}
impl Claim {
    pub fn node(self) -> usize {
        self.node
    }
    pub fn token(self) -> u64 {
        self.token
    }
    pub fn from(self) -> f64 {
        self.from
    }
    pub fn to(self) -> f64 {
        self.to
    }
    pub fn due_at(self) -> f64 {
        self.due_at
    }
    pub fn count(self) -> f64 {
        self.to - self.from
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Effects {
    /// New job effects completed by this physical attempt.
    pub completed: f64,
    /// Repeated accepted effects, after the optional idempotency guard.
    pub duplicates: f64,
    /// Physical attempts rejected because their lease token is old.
    pub rejected_stale: f64,
    /// Accepted effects from an old token after another leader took the lease.
    pub stale_effects: f64,
    /// Effects before the fixed due time; normal claims cannot create these.
    pub early: f64,
}
#[derive(Clone, Copy, Debug)]
struct DueSpan {
    to: f64,
    due_at: f64,
}
#[derive(Clone, Copy, Debug)]
struct Node {
    live: bool,
    connected: bool,
    claim: Option<Claim>,
    settings: NodeSettings,
}

#[derive(Clone, Copy, Debug)]
pub struct NodeSettings {
    pub lease_s: f64,
    pub fencing: bool,
}

#[derive(Debug)]
pub struct SchedulerState {
    nodes: Vec<Node>,
    spans: VecDeque<DueSpan>,
    idempotency: bool,
    leader: Option<usize>,
    token: u64,
    lease_until: f64,
    serial: u64,
    admitted: f64,
    completed: f64,
    last_due: f64,
    now: f64,
    completion_at: f64,
}
impl SchedulerState {
    pub fn new(
        node_count: usize,
        lease_s: f64,
        fencing: bool,
        idempotency: bool,
    ) -> Result<Self, SimError> {
        if !(1..=MAX_NODES).contains(&node_count) || !lease_s.is_finite() || lease_s <= 0.0 {
            return Err(SimError::Invalid("Invalid scheduler nodes or lease".into()));
        }
        Self::with_nodes(
            &vec![NodeSettings { lease_s, fencing }; node_count],
            idempotency,
        )
    }
    pub fn with_nodes(settings: &[NodeSettings], idempotency: bool) -> Result<Self, SimError> {
        if !(1..=MAX_NODES).contains(&settings.len())
            || settings
                .iter()
                .any(|node| !node.lease_s.is_finite() || node.lease_s <= 0.0)
        {
            return Err(SimError::Invalid("Invalid scheduler node settings".into()));
        }
        Ok(Self {
            nodes: settings
                .iter()
                .map(|settings| Node {
                    live: true,
                    connected: true,
                    claim: None,
                    settings: *settings,
                })
                .collect(),
            spans: VecDeque::with_capacity(MAX_SPANS),
            idempotency,
            leader: None,
            token: 0,
            lease_until: 0.0,
            serial: 0,
            admitted: 0.0,
            completed: 0.0,
            last_due: 0.0,
            now: 0.0,
            completion_at: 0.0,
        })
    }
    pub fn admit(&mut self, count: f64, due_at: f64) -> Result<(), SimError> {
        if !count.is_finite()
            || count < 0.0
            || !due_at.is_finite()
            || due_at < self.last_due
            || self.admitted + count > MAX_COUNT
        {
            return Err(SimError::Invalid("Invalid scheduler admission".into()));
        }
        if count == 0.0 {
            return Ok(());
        }
        if self.spans.len() == MAX_SPANS
            && self.spans.back().is_none_or(|span| span.due_at != due_at)
        {
            return Err(SimError::Unsupported(
                "Too many distinct pending due times".into(),
            ));
        }
        self.admitted += count;
        self.last_due = due_at;
        if let Some(last) = self.spans.back_mut().filter(|span| span.due_at == due_at) {
            last.to = self.admitted;
        } else {
            self.spans.push_back(DueSpan {
                to: self.admitted,
                due_at,
            });
        }
        Ok(())
    }
    pub fn set_live(&mut self, node: usize, live: bool) -> Result<(), SimError> {
        self.nodes
            .get_mut(node)
            .ok_or_else(|| SimError::Invalid("Unknown scheduler node".into()))?
            .live = live;
        Ok(())
    }
    pub fn set_connected(&mut self, node: usize, connected: bool) -> Result<(), SimError> {
        self.nodes
            .get_mut(node)
            .ok_or_else(|| SimError::Invalid("Unknown scheduler node".into()))?
            .connected = connected;
        Ok(())
    }
    /// Call every physical tick, including ticks with no due work. Only a live
    /// connected leader can renew. A missed lease requires a new token.
    pub fn advance(&mut self, now: f64) -> Result<(), SimError> {
        let tolerance = 8.0 * f64::EPSILON * now.abs().max(self.now.abs()).max(1.0);
        if !now.is_finite()
            || now < 0.0
            || self.now - now > tolerance
            || self
                .nodes
                .iter()
                .any(|node| !(now + node.settings.lease_s).is_finite())
        {
            return Err(SimError::Invalid("Invalid scheduler time".into()));
        }
        let now = self.now.max(now);
        self.now = now;
        if let Some(leader) = self.leader {
            let node = &self.nodes[leader];
            if now < self.lease_until {
                if node.live && node.connected {
                    self.lease_until = now + node.settings.lease_s;
                }
                return Ok(());
            }
        }
        self.leader = self
            .nodes
            .iter()
            .position(|node| node.live && node.connected);
        if let Some(leader) = self.leader {
            self.token = self
                .token
                .checked_add(1)
                .ok_or_else(|| SimError::Invalid("Scheduler token overflow".into()))?;
            self.lease_until = now + self.nodes[leader].settings.lease_s;
        }
        Ok(())
    }
    pub fn claim(
        &mut self,
        node: usize,
        now: f64,
        max_count: f64,
    ) -> Result<Option<Claim>, SimError> {
        if node >= self.nodes.len() || !max_count.is_finite() || max_count < 0.0 {
            return Err(SimError::Invalid("Invalid scheduler claim".into()));
        }
        self.advance(now)?;
        if max_count == 0.0
            || self.leader != Some(node)
            || self.nodes[node].claim.is_some()
            || !self.nodes[node].live
            || !self.nodes[node].connected
        {
            return Ok(None);
        }
        let Some(span) = self.spans.front().filter(|span| span.due_at <= now) else {
            return Ok(None);
        };
        self.serial = self
            .serial
            .checked_add(1)
            .ok_or_else(|| SimError::Invalid("Scheduler claim overflow".into()))?;
        let claim = Claim {
            node,
            token: self.token,
            serial: self.serial,
            from: self.completed,
            to: (self.completed + max_count).min(span.to),
            due_at: span.due_at,
            fenced: self.nodes[node].settings.fencing,
        };
        self.nodes[node].claim = Some(claim);
        Ok(Some(claim))
    }
    /// A failed physical attempt leaves its range pending. It does not renew
    /// or acknowledge a job. A later claim can use the same stable range.
    pub fn abandon(&mut self, claim: Claim) -> Result<(), SimError> {
        let node = self
            .nodes
            .get_mut(claim.node)
            .ok_or_else(|| SimError::Invalid("Unknown scheduler node".into()))?;
        if node.claim == Some(claim) {
            node.claim = None;
        }
        Ok(())
    }
    pub fn complete(&mut self, claim: Claim, now: f64) -> Result<Effects, SimError> {
        if claim.node >= self.nodes.len() {
            return Err(SimError::Invalid("Unknown scheduler node".into()));
        }
        self.advance(now)?;
        let now = self.now;
        // Repeated adapter callbacks do not create a second physical attempt.
        if self.nodes[claim.node].claim != Some(claim) || !self.nodes[claim.node].live {
            return Ok(Effects::default());
        }
        self.nodes[claim.node].claim = None;
        if claim.fenced && claim.token != self.token {
            return Ok(Effects {
                rejected_stale: claim.count(),
                ..Effects::default()
            });
        }
        let repeated = (claim.to.min(self.completed) - claim.from).max(0.0);
        let completed = (claim.to - self.completed).max(0.0);
        let duplicates = if self.idempotency { 0.0 } else { repeated };
        let effects = Effects {
            completed,
            duplicates,
            rejected_stale: 0.0,
            stale_effects: if claim.token != self.token {
                completed + duplicates
            } else {
                0.0
            },
            early: if now < claim.due_at {
                completed + duplicates
            } else {
                0.0
            },
        };
        self.completed = self.completed.max(claim.to);
        if completed > EPS {
            self.completion_at = self.completion_at.max(now);
        }
        while self
            .spans
            .front()
            .is_some_and(|span| span.to <= self.completed)
        {
            self.spans.pop_front();
        }
        Ok(effects)
    }
    pub fn pending(&self) -> f64 {
        (self.admitted - self.completed).max(0.0)
    }
    /// New settings apply to future claims. An issued claim keeps its token rule.
    pub fn configure(
        &mut self,
        settings: &[NodeSettings],
        idempotency: bool,
    ) -> Result<(), SimError> {
        if settings.len() != self.nodes.len()
            || settings
                .iter()
                .any(|node| !node.lease_s.is_finite() || node.lease_s <= 0.0)
        {
            return Err(SimError::Invalid("Invalid scheduler node settings".into()));
        }
        for (node, settings) in self.nodes.iter_mut().zip(settings) {
            node.settings = *settings;
        }
        self.idempotency = idempotency;
        Ok(())
    }
    /// Only the physically successful prefix completes; failed work stays due.
    pub fn complete_some(
        &mut self,
        claim: Claim,
        now: f64,
        count: f64,
    ) -> Result<Effects, SimError> {
        if !count.is_finite()
            || count < 0.0
            || count > claim.count()
            || claim.node >= self.nodes.len()
        {
            return Err(SimError::Invalid(
                "Invalid scheduler completion count".into(),
            ));
        }
        self.advance(now)?;
        if self.nodes[claim.node].claim != Some(claim) {
            return Ok(Effects::default());
        }
        if count == 0.0 {
            self.abandon(claim)?;
            return Ok(Effects::default());
        }
        let partial = Claim {
            to: claim.from + count,
            ..claim
        };
        self.nodes[claim.node].claim = Some(partial);
        self.complete(partial, now)
    }
    pub fn admitted(&self) -> f64 {
        self.admitted
    }
    /// Peak time of a newly completed effect. Check pending() as well; a zero
    /// or old completion time does not mean that all promised work completed.
    pub fn completion_time(&self) -> f64 {
        self.completion_at
    }
    pub fn leader(&self) -> Option<usize> {
        self.leader
    }
    pub fn token(&self) -> u64 {
        self.token
    }
    pub fn lease_until(&self) -> f64 {
        self.lease_until
    }
}
