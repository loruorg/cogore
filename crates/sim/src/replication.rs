//! Replication state with a bounded log of fluid write batches.
//!
//! Rates use operations/second; event and tick times use seconds. Lag uses
//! seconds, and write delay uses milliseconds. Correctness fields are counts
//! for the current tick. Acknowledged writes are separate from admitted writes.
//! Single-leader replication orders by sequence progress, not wall time.
//! During a partition, aggregate writers are split by group size. A group must
//! meet its write quorum. Fencing prevents the second group from acknowledging.

use std::collections::VecDeque;

use cogore_content::{Part, TrafficClass};

#[cfg(feature = "replay-state")]
#[path = "replay_state/replication.rs"]
mod replay_state;

use crate::{
    SimError,
    board_check::{flag, number, text},
    cache::validate_tick,
};

const MAX_BATCHES: usize = 512;

#[derive(Clone, Copy, Debug)]
struct Batch {
    start: f64,
    end: f64,
    rate: f64,
}
impl Batch {
    fn amount(self) -> f64 {
        if self.end == self.start {
            self.rate
        } else {
            ((self.end - self.start) * self.rate).max(0.0)
        }
    }
}

/// A bounded delay line. Equal adjacent rates merge exactly. At the bound,
/// adjacent old batches merge by conserved count and mean rate. This can smooth
/// a timing edge, but it never drops pending work or adds work.
#[derive(Clone, Debug)]
pub(crate) struct DelayLine {
    batches: VecDeque<Batch>,
    amount: f64,
    limit: usize,
}
impl Default for DelayLine {
    fn default() -> Self {
        Self::new()
    }
}
impl DelayLine {
    pub(crate) fn new() -> Self {
        Self::with_capacity(MAX_BATCHES)
    }
    pub(crate) fn with_capacity(limit: usize) -> Self {
        let limit = limit.max(2);
        Self {
            batches: VecDeque::with_capacity(limit),
            amount: 0.0,
            limit,
        }
    }
    pub(crate) fn push(&mut self, start: f64, end: f64, rate: f64) {
        if rate <= 0.0 || end <= start {
            return;
        }
        self.amount += (end - start) * rate;
        if let Some(last) = self.batches.back_mut()
            && (last.end - start).abs() < 1e-9
            && (last.rate - rate).abs() <= 1e-12 * rate.max(1.0)
        {
            last.end = end;
            return;
        }
        if self.batches.len() == self.limit {
            let a = self.batches.pop_front().unwrap();
            let b = self.batches.pop_front().unwrap();
            self.batches.push_front(Batch {
                start: a.start,
                end: b.end,
                rate: (a.amount() + b.amount()) / (b.end - a.start),
            });
        }
        self.batches.push_back(Batch { start, end, rate });
    }
    pub(crate) fn release(&mut self, through: f64) -> f64 {
        let mut released = 0.0;
        while let Some(batch) = self.batches.front_mut() {
            if through <= batch.start {
                break;
            }
            let end = through.min(batch.end);
            released += (end - batch.start) * batch.rate;
            batch.start = end;
            if batch.start >= batch.end {
                self.batches.pop_front();
            } else {
                break;
            }
        }
        self.amount = (self.amount - released).max(0.0);
        released
    }
    pub(crate) fn pending(&self) -> f64 {
        self.amount
    }
    pub(crate) fn scale(&mut self, factor: f64) {
        if factor == 0.0 {
            self.clear();
        } else {
            self.amount *= factor;
            for batch in &mut self.batches {
                batch.rate *= factor;
            }
        }
    }
    pub(crate) fn clear(&mut self) -> f64 {
        self.batches.clear();
        std::mem::take(&mut self.amount)
    }
}

#[derive(Clone, Debug)]
struct TimeLog {
    batches: VecDeque<Batch>,
    base: f64,
    end: f64,
}
impl TimeLog {
    fn new() -> Self {
        Self {
            batches: VecDeque::with_capacity(MAX_BATCHES),
            base: 0.0,
            end: 0.0,
        }
    }
    fn push(&mut self, start: f64, end: f64, rate: f64) {
        if rate <= 0.0 {
            return;
        }
        self.append(Batch { start, end, rate });
    }
    fn append(&mut self, batch: Batch) {
        let Batch { start, end, rate } = batch;
        self.end += batch.amount();
        if let Some(last) = self.batches.back_mut()
            && end > start
            && last.end > last.start
            && (last.end - start).abs() < 1e-9
            && (last.rate - rate).abs() <= 1e-12 * rate.max(1.0)
        {
            last.end = end;
            return;
        }
        if self.batches.len() == MAX_BATCHES {
            let a = self.batches.pop_front().unwrap();
            let b = self.batches.pop_front().unwrap();
            self.batches.push_front(Batch {
                start: a.start,
                end: b.end,
                rate: if b.end == a.start {
                    a.amount() + b.amount()
                } else {
                    (a.amount() + b.amount()) / (b.end - a.start)
                },
            });
        }
        self.batches.push_back(Batch { start, end, rate });
    }
    fn through(&self, time: f64) -> f64 {
        let mut count = self.base;
        for batch in &self.batches {
            if batch.start == batch.end && time >= batch.start {
                count += batch.amount();
                continue;
            }
            if time <= batch.start {
                break;
            }
            count += (time.min(batch.end) - batch.start) * batch.rate;
            if time < batch.end {
                break;
            }
        }
        count.min(self.end)
    }
    fn time_of(&self, version: f64) -> Option<f64> {
        let mut count = self.base;
        for batch in &self.batches {
            if version <= count + batch.amount() + 1e-9 {
                return Some(if batch.start == batch.end {
                    batch.start
                } else {
                    batch.start + (version - count).max(0.0) / batch.rate
                });
            }
            count += batch.amount();
        }
        None
    }
    fn prune(&mut self, through: f64) {
        while let Some(batch) = self.batches.front_mut() {
            let remove = (through - self.base).max(0.0).min(batch.amount());
            if remove <= 0.0 {
                break;
            }
            self.base += remove;
            if remove + 1e-10 >= batch.amount() {
                self.batches.pop_front();
                continue;
            }
            if batch.start == batch.end {
                batch.rate -= remove;
            } else {
                batch.start += remove / batch.rate;
            }
            break;
        }
    }
    fn truncate(&mut self, version: f64) {
        let target = version.clamp(self.base, self.end);
        while let Some(batch) = self.batches.back_mut() {
            let before = self.end - batch.amount();
            if target >= self.end {
                break;
            }
            if target <= before + 1e-10 {
                self.end = before;
                self.batches.pop_back();
            } else {
                if batch.start == batch.end {
                    batch.rate = target - before;
                } else {
                    batch.end = batch.start + (target - before) / batch.rate;
                }
                self.end = target;
                break;
            }
        }
        self.end = target;
    }
}

/// One admitted logical read selects R replicas. Reachable replicas execute
/// reads; a missing reply cannot complete a quorum. The coordinator's local
/// read uses the original board request. Other copies use the group's NICs.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ReadQuorumWork {
    pub attempts: usize,
    pub replies: usize,
    pub reachable: usize,
}
impl ReadQuorumWork {
    pub fn available(self) -> bool {
        self.replies >= self.attempts
    }
    pub fn internal_wire_bytes(self, request: f64, response: f64) -> f64 {
        self.attempts.saturating_sub(1) as f64 * request
            + self.replies.saturating_sub(1) as f64 * response
    }
    /// Count each live NIC endpoint. A failed destination has no receive work.
    pub fn internal_nic_bytes(self, request: f64, response: f64) -> f64 {
        self.attempts.saturating_sub(1) as f64 * request
            + self.replies.saturating_sub(1) as f64 * (request + 2.0 * response)
    }
    /// Exactly R attempts were sent, so the Rth successful reply is their maximum.
    pub fn completion_ms(self, replies: &[Option<f64>]) -> Option<f64> {
        if replies.len() != self.attempts || !self.available() {
            return None;
        }
        let mut latest: f64 = 0.0;
        for reply in replies {
            let value = (*reply)?;
            if !value.is_finite() || value < 0.0 {
                return None;
            }
            latest = latest.max(value);
        }
        Some(latest)
    }
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct ReplicationClassEffects {
    pub accepted_writes: f64,
    pub committed_writes: f64,
    pub rejected_writes: f64,
    pub read_available: bool,
    /// Physical attempts/replies and payload bytes in this tick, not rates.
    pub read_attempts: f64,
    pub read_replies: f64,
    pub read_request_bytes: f64,
    pub read_response_bytes: f64,
    pub live_replicas: usize,
    pub lag_s: f64,
    pub write_delay_ms: f64,
    pub lost_writes: f64,
    pub stale_reads: f64,
    pub read_your_writes_violations: f64,
    pub split_brain_writes: f64,
}

/// Sequence positions and counts. A vector merge keeps both divergent sets.
#[derive(Clone, Copy, Debug)]
pub struct ReplicationProgress<'a> {
    pub committed: f64,
    pub applied: &'a [f64],
    pub pending_writes: f64,
    pub divergent_writes: f64,
}

#[derive(Clone, Debug)]
struct ClassState {
    log: TimeLog,
    applied: Vec<f64>,
    committed: f64,
    read_version: f64,
    collision: f64,
    request_bytes: f64,
    response_bytes: f64,
    branch_writes: f64,
    branch_clock: f64,
    primary_clock: f64,
    fork_base: f64,
    lost: f64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Mode {
    None,
    Async,
    SemiSync,
    Sync,
}

#[derive(Clone, Debug)]
pub struct ReplicationState {
    classes: Vec<ClassState>,
    effects: Vec<ReplicationClassEffects>,
    versions: Vec<f64>,
    due_work: Vec<f64>,
    replicas: usize,
    live: Vec<bool>,
    offsets: Vec<f64>,
    primary: Option<usize>,
    sides: Vec<bool>,
    mode: Mode,
    read_quorum: usize,
    write_quorum: usize,
    lag: f64,
    apply_delays: Vec<f64>,
    apply_rate: f64,
    fencing: bool,
    read_your_writes: bool,
    monotonic_reads: bool,
    durable: bool,
    merge_conflicts: bool,
    last_end: f64,
}

impl ReplicationState {
    pub fn primary_index(&self) -> Option<usize> {
        self.primary
    }

    pub fn live_replicas(&self) -> usize {
        self.live.iter().filter(|live| **live).count()
    }

    /// Authored transport/application delay by stable replica index. A primary
    /// always applies locally; its indexed value is used only as a follower.
    /// This control is set before the first tick and allocates no new storage.
    pub fn set_apply_delays(&mut self, delays: &[f64]) -> Result<(), SimError> {
        if self.last_end != 0.0
            || delays.len() != self.replicas
            || delays
                .iter()
                .any(|delay| !delay.is_finite() || !(0.0..=3600.0).contains(delay))
        {
            return Err(SimError::Invalid(
                "Replica delays must fit the fixed group before the first tick.".into(),
            ));
        }
        self.apply_delays.copy_from_slice(delays);
        Ok(())
    }

    pub fn read_work(&self) -> ReadQuorumWork {
        let reachable = self
            .primary
            .filter(|index| self.live[*index])
            .map_or(0, |primary| {
                self.live
                    .iter()
                    .zip(&self.sides)
                    .filter(|(live, side)| **live && **side == self.sides[primary])
                    .count()
            });
        ReadQuorumWork {
            attempts: self.read_quorum,
            replies: reachable.min(self.read_quorum),
            reachable,
        }
    }

    pub fn new(part: &Part, traffic: &[TrafficClass]) -> Result<Self, SimError> {
        // The ledger and the record store are database behaviours too.
        if !part.part_type.starts_with("db.")
            && !matches!(part.part_type.as_str(), "fin.ledger" | "queue.records")
        {
            return Err(SimError::Invalid(
                "Replication state needs a database part".into(),
            ));
        }
        let replicas = number(&part.props, "replicas", 1.0) as usize;
        if !(1..=100).contains(&replicas) {
            return Err(SimError::Invalid(
                "Replication needs 1 to 100 replicas".into(),
            ));
        }
        let mode = match text(&part.props, "replication", "async") {
            "none" => Mode::None,
            "sync" => Mode::Sync,
            "semi_sync" => Mode::SemiSync,
            _ => Mode::Async,
        };
        let write_quorum = match mode {
            Mode::Sync => replicas,
            Mode::SemiSync => replicas.min(2),
            Mode::None => 1,
            Mode::Async => number(&part.props, "writeQuorum", 1.0) as usize,
        };
        let read_quorum = number(&part.props, "readQuorum", 1.0) as usize;
        if read_quorum == 0
            || write_quorum == 0
            || read_quorum > replicas
            || write_quorum > replicas
        {
            return Err(SimError::Invalid(
                "Read and write quorum must fit the replica count".into(),
            ));
        }
        let classes = traffic
            .iter()
            .map(|class| {
                let keys = class
                    .keys
                    .as_ref()
                    .map_or(10_000.0, |keys| keys.count as f64)
                    .max(1.0);
                let alpha = class.keys.as_ref().map_or(1.0, |keys| keys.zipf).max(0.0);
                let h = harmonic(keys, alpha);
                ClassState {
                    log: TimeLog::new(),
                    applied: vec![0.0; replicas],
                    committed: 0.0,
                    read_version: 0.0,
                    collision: (harmonic(keys, 2.0 * alpha) / (h * h)).clamp(1.0 / keys, 1.0),
                    request_bytes: class.req_bytes as f64,
                    response_bytes: class.resp_bytes as f64,
                    branch_writes: 0.0,
                    branch_clock: f64::NEG_INFINITY,
                    primary_clock: f64::NEG_INFINITY,
                    fork_base: 0.0,
                    lost: 0.0,
                }
            })
            .collect::<Vec<_>>();
        Ok(Self {
            effects: vec![ReplicationClassEffects::default(); classes.len()],
            versions: Vec::with_capacity(replicas),
            due_work: vec![0.0; replicas],
            classes,
            replicas,
            live: vec![true; replicas],
            offsets: vec![0.0; replicas],
            primary: Some(0),
            sides: vec![true; replicas],
            mode,
            read_quorum,
            write_quorum,
            lag: number(&part.props, "replicaLagS", 0.1),
            apply_delays: vec![number(&part.props, "replicaLagS", 0.1); replicas],
            apply_rate: number(&part.props, "writesPerVcpu", 2500.0)
                * number(&part.props, "vcpu", 1.0),
            fencing: flag(&part.props, "fencing", false),
            read_your_writes: flag(&part.props, "readYourWrites", false),
            monotonic_reads: flag(&part.props, "monotonicReads", false),
            durable: flag(&part.props, "wal", true),
            merge_conflicts: text(&part.props, "clockMode", "lww") == "vector",
            last_end: 0.0,
        })
    }

    pub fn tick(
        &mut self,
        now: f64,
        dt: f64,
        reads: &[f64],
        writes: &[f64],
    ) -> Result<&[ReplicationClassEffects], SimError> {
        validate_tick(now, dt, self.last_end, reads, writes, self.classes.len())?;
        self.last_end = now + dt;
        let read_work = self.read_work();
        let live_count = self.live.iter().filter(|value| **value).count();
        let leader = self.primary.filter(|index| self.live[*index]);
        let primary = leader.unwrap_or(0);
        let on_side = |index: usize| self.sides[index] == self.sides[primary];
        let side_count = self
            .live
            .iter()
            .enumerate()
            .filter(|(index, live)| **live && on_side(*index))
            .count();
        let other_count = live_count - side_count;
        let partitioned = self.sides.iter().any(|side| *side != self.sides[primary]);
        let majority = self.replicas / 2 + 1;
        let main_allowed = leader.is_some()
            && side_count >= self.write_quorum
            && (!self.fencing || !partitioned || side_count >= majority);
        let other_allowed = partitioned && !self.fencing && other_count >= self.write_quorum;
        let main_share = if partitioned {
            (0..self.replicas).filter(|index| on_side(*index)).count() as f64 / self.replicas as f64
        } else {
            1.0
        };
        let other_share = 1.0 - main_share;
        self.due_work.fill(0.0);
        // Allocate follower CPU to queued work, including classes with no new
        // writes. A quiet class must not starve behind a busy class.
        for (index, state) in self.classes.iter().enumerate() {
            let incoming = if main_allowed {
                writes[index] * main_share
            } else {
                0.0
            };
            for (replica, work) in self.due_work.iter_mut().enumerate() {
                if replica != primary && self.live[replica] && on_side(replica) {
                    let delay = self.apply_delays[replica];
                    let due =
                        state.log.through(now + dt - delay) + incoming * (dt - delay).max(0.0);
                    *work += (due - state.applied[replica]).max(0.0);
                }
            }
        }
        for (index, state) in self.classes.iter_mut().enumerate() {
            let out = &mut self.effects[index];
            *out = ReplicationClassEffects::default();
            out.live_replicas = live_count;
            out.read_attempts = reads[index] * dt * read_work.attempts as f64;
            out.read_replies = reads[index] * dt * read_work.replies as f64;
            out.read_request_bytes = out.read_attempts * state.request_bytes;
            out.read_response_bytes = out.read_replies * state.response_bytes;
            out.lost_writes = std::mem::take(&mut state.lost);
            let main_rate = if main_allowed {
                writes[index] * main_share
            } else {
                0.0
            };
            let branch_rate = if other_allowed {
                writes[index] * other_share
            } else {
                0.0
            };
            out.accepted_writes = main_rate + branch_rate;
            out.rejected_writes = (writes[index] - out.accepted_writes).max(0.0);
            let old_committed = state.committed;
            state.log.push(now, now + dt, main_rate);
            if leader.is_some() {
                state.applied[primary] = state.log.end;
            }
            if main_rate > 0.0 {
                state.primary_clock = now + dt + self.offsets[primary];
            }
            if branch_rate > 0.0 {
                state.branch_writes += branch_rate * dt;
                let other = (0..self.replicas)
                    .find(|replica| !on_side(*replica))
                    .unwrap_or(primary);
                state.branch_clock = now + dt + self.offsets[other];
                if main_rate > 0.0 {
                    out.split_brain_writes = branch_rate * dt;
                }
            }
            if self.mode != Mode::None {
                for replica in 0..self.replicas {
                    if replica != primary && self.live[replica] && on_side(replica) {
                        let due = state.log.through(now + dt - self.apply_delays[replica]);
                        let pending = (due - state.applied[replica]).max(0.0);
                        let share = if self.due_work[replica] > 0.0 {
                            pending / self.due_work[replica]
                        } else {
                            0.0
                        };
                        state.applied[replica] = (state.applied[replica]
                            + self.apply_rate * share * dt)
                            .min(due)
                            .max(state.applied[replica]);
                    }
                }
            }
            self.versions.clear();
            self.versions.extend(
                (0..self.replicas)
                    .filter(|replica| self.live[*replica] && on_side(*replica))
                    .map(|replica| state.applied[replica]),
            );
            self.versions.sort_unstable_by(f64::total_cmp);
            let commit = self
                .versions
                .len()
                .checked_sub(self.write_quorum)
                .map_or(0.0, |index| self.versions[index]);
            if main_allowed {
                state.committed = state.committed.max(commit.min(state.log.end));
            }
            out.committed_writes = (state.committed - old_committed).max(0.0) / dt + branch_rate;
            out.write_delay_ms = if self.write_quorum > 1 {
                self.lag * 1000.0
            } else {
                0.0
            };
            out.read_available = read_work.available();
            let mut read_version = state.committed;
            if out.read_available && !self.read_your_writes {
                // The slowest R replicas give a conservative read quorum.
                read_version = self.versions[self.read_quorum - 1].min(state.committed);
            }
            if self.monotonic_reads && read_version + 1e-9 < state.read_version {
                out.read_available = false;
            }
            if out.read_available {
                state.read_version = state.read_version.max(read_version);
                let missing = (state.committed - read_version).max(0.0);
                let stale = -libm::expm1(-missing * state.collision);
                out.stale_reads = reads[index] * stale * dt;
                if !self.read_your_writes {
                    out.read_your_writes_violations = out.stale_reads;
                }
            }
            let least = state.applied.iter().copied().fold(state.log.end, f64::min);
            if least + 1e-9 < state.log.end {
                out.lag_s = state
                    .log
                    .time_of(least)
                    .map_or(self.lag, |time| (now + dt - time).max(0.0));
            }
            state.log.prune(least.min(state.committed));
        }
        // The same CPU must apply every class. A write waits for transport or
        // for all pending work ahead of its proportional CPU share.
        self.due_work.fill(0.0);
        for state in &self.classes {
            for (replica, pending) in self.due_work.iter_mut().enumerate() {
                if self.live[replica] && on_side(replica) {
                    *pending += (state.log.end - state.applied[replica]).max(0.0);
                }
            }
        }
        for (index, state) in self.classes.iter().enumerate() {
            if self.write_quorum <= 1 {
                continue;
            }
            self.versions.clear();
            for replica in 0..self.replicas {
                if self.live[replica] && on_side(replica) {
                    self.versions.push(if replica == primary {
                        0.0
                    } else if state.applied[replica] + 1e-9 >= state.log.end {
                        self.apply_delays[replica]
                    } else {
                        self.apply_delays[replica]
                            .max(self.due_work[replica] / self.apply_rate.max(1e-9))
                    });
                }
            }
            self.versions.sort_unstable_by(f64::total_cmp);
            if let Some(delay) = self.versions.get(self.write_quorum - 1) {
                self.effects[index].write_delay_ms = delay * 1000.0;
            }
        }
        Ok(&self.effects)
    }

    pub fn partition(&mut self, leader_side_count: usize) -> Result<(), SimError> {
        if !(1..=self.replicas).contains(&leader_side_count) {
            return Err(SimError::Invalid(
                "Partition side must fit replica count".into(),
            ));
        }
        let primary = self.primary.unwrap_or(0);
        for (index, side) in self.sides.iter_mut().enumerate() {
            *side = (index + self.replicas - primary) % self.replicas < leader_side_count;
        }
        for class in &mut self.classes {
            class.fork_base = class.committed;
        }
        Ok(())
    }
    pub fn heal(&mut self) {
        for state in &mut self.classes {
            if state.branch_writes > 0.0 {
                // A vector conflict is retained for application resolution.
                // LWW discards one divergent branch, including acknowledged work.
                if self.merge_conflicts || state.branch_clock > state.primary_clock {
                    if !self.merge_conflicts {
                        state.lost += (state.committed - state.fork_base).max(0.0);
                        state.log.truncate(state.fork_base);
                        for applied in &mut state.applied {
                            *applied = applied.min(state.log.end);
                        }
                    }
                    // Reconciliation is a point event. Do not make an
                    // overlapping future time interval in the write log.
                    state.log.append(Batch {
                        start: self.last_end,
                        end: self.last_end,
                        rate: state.branch_writes,
                    });
                    if let Some(primary) = self.primary {
                        state.applied[primary] = state.log.end;
                    }
                    state.committed = state.log.end;
                } else {
                    state.lost += state.branch_writes;
                }
                state.branch_writes = 0.0;
            }
        }
        self.sides.fill(true);
    }
    pub fn progress(&self, class: usize) -> Result<ReplicationProgress<'_>, SimError> {
        let state = self
            .classes
            .get(class)
            .ok_or_else(|| SimError::Invalid("Unknown replication class".into()))?;
        let least = state.applied.iter().copied().fold(state.log.end, f64::min);
        Ok(ReplicationProgress {
            committed: state.committed,
            applied: &state.applied,
            pending_writes: (state.log.end - least).max(0.0),
            divergent_writes: state.branch_writes,
        })
    }
    pub fn fail_primary(&mut self, now: f64) -> Result<(), SimError> {
        if !now.is_finite() || now + 1e-7 < self.last_end {
            return Err(SimError::Invalid("Invalid primary failure time".into()));
        }
        let Some(old) = self.primary else {
            return Ok(());
        };
        self.live[old] = false;
        let next = (0..self.replicas)
            .filter(|index| self.live[*index])
            .max_by(|a, b| {
                let a_sum: f64 = self.classes.iter().map(|class| class.applied[*a]).sum();
                let b_sum: f64 = self.classes.iter().map(|class| class.applied[*b]).sum();
                a_sum.total_cmp(&b_sum).then_with(|| b.cmp(a))
            });
        for state in &mut self.classes {
            if let Some(next) = next {
                let promoted = state.applied[next];
                state.lost += (state.committed - promoted).max(0.0);
                state.log.truncate(promoted);
                state.committed = state.committed.min(promoted);
                for applied in &mut state.applied {
                    *applied = applied.min(promoted);
                }
            } else if !self.durable {
                state.lost += state.committed;
                state.log.batches.clear();
                state.log.base = 0.0;
                state.log.end = 0.0;
                state.committed = 0.0;
                state.applied.fill(0.0);
            }
        }
        self.primary = next;
        Ok(())
    }
    pub fn recover_replica(&mut self, index: usize) -> Result<(), SimError> {
        let live = self
            .live
            .get_mut(index)
            .ok_or_else(|| SimError::Invalid("Unknown replica".into()))?;
        *live = true;
        if self.primary.is_none() {
            self.primary = Some(index);
        }
        Ok(())
    }
    pub fn clock_skew(&mut self, replica: usize, milliseconds: f64) -> Result<(), SimError> {
        if !milliseconds.is_finite() || milliseconds.abs() > 86_400_000.0 {
            return Err(SimError::Invalid("Invalid replica clock offset".into()));
        }
        *self
            .offsets
            .get_mut(replica)
            .ok_or_else(|| SimError::Invalid("Unknown replica".into()))? = milliseconds / 1000.0;
        Ok(())
    }
}

fn harmonic(n: f64, alpha: f64) -> f64 {
    if (alpha - 1.0).abs() < 1e-9 {
        1.0 + libm::log(n.max(1.0))
    } else {
        1.0 + (libm::pow(n.max(1.0), 1.0 - alpha) - 1.0) / (1.0 - alpha)
    }
}
