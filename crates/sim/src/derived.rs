//! Ordered source and derived-store progress for one fixed data identity.
//!
//! Counts are fluid operations. Time is in seconds. The adapter commits only
//! acknowledged source work and applies only work that completed transfer and
//! sink CPU. The fixed key population uses uniform random writes: the expected
//! wrong live-key fraction is `1 - exp(-missing writes / live keys)`. Delete
//! counts represent distinct removed keys. Writes do not restore deleted keys.
//!
//! Each control queue holds at most 64 batches. A forced merge preserves both
//! operation counts and delays work until the later ready time. Partial reads
//! from a merged batch preserve its exact write/delete proportions. The batch
//! reports its source-time range and the added ready-time error bound. This is
//! a bounded fluid approximation, not an exact per-key operation trace.

use crate::SimError;
use std::collections::VecDeque;

#[cfg(feature = "replay-state")]
#[path = "replay_state/derived.rs"]
mod replay_state;

const EPS: f64 = 1e-7;
const MAX_COUNT: f64 = 9_007_199_254_740_991.0;
const QUEUE_BATCHES: usize = 64;

#[derive(Clone, Copy, Debug, Default)]
pub struct ChangeBatch {
    pub from_sequence: f64,
    pub to_sequence: f64,
    pub writes: f64,
    pub deletes: f64,
    /// Oldest source commit in this batch, including after a partial take.
    pub source_at: f64,
    /// Latest source commit. Equal to source_at for an unmerged batch.
    pub source_end_at: f64,
    /// Maximum added delivery delay from bounded queue merges, in seconds.
    pub time_error_bound_s: f64,
}
impl ChangeBatch {
    pub fn count(&self) -> f64 {
        self.writes + self.deletes
    }
    fn valid(&self) -> bool {
        [
            self.from_sequence,
            self.to_sequence,
            self.writes,
            self.deletes,
            self.source_at,
            self.source_end_at,
            self.time_error_bound_s,
        ]
        .iter()
        .all(|v| v.is_finite() && *v >= 0.0)
            && self.to_sequence <= MAX_COUNT
            && self.to_sequence >= self.from_sequence
            && self.source_end_at >= self.source_at
            && (self.to_sequence - self.from_sequence - self.count()).abs()
                <= EPS * self.count().max(1.0)
    }
    fn prefix(&self, count: f64) -> Self {
        let fraction = (count / self.count()).clamp(0.0, 1.0);
        Self {
            to_sequence: self.from_sequence + count,
            writes: self.writes * fraction,
            deletes: self.deletes * fraction,
            ..*self
        }
    }
    fn same_kind(&self, other: &Self) -> bool {
        (self.deletes == 0.0 && other.deletes == 0.0) || (self.writes == 0.0 && other.writes == 0.0)
    }
}

#[derive(Clone, Copy, Debug, Default)]
struct Sink {
    sequence: f64,
    writes: f64,
    deletes: f64,
    pending_since: Option<f64>,
    gap_at: Option<f64>,
}
#[derive(Clone, Copy, Debug, Default)]
pub struct DerivedEffects {
    pub source_sequence: f64,
    pub applied_sequence: f64,
    pub missing_writes: f64,
    pub missing_deletes: f64,
    pub wrong_read_fraction: f64,
    pub freshness_s: f64,
    pub caught_up: bool,
}
#[derive(Clone, Debug)]
pub struct DerivedState {
    keys: f64,
    sequence: f64,
    writes: f64,
    deletes: f64,
    last_time: f64,
    sinks: Vec<Sink>,
}
impl DerivedState {
    pub fn new(keys: f64, sinks: usize) -> Result<Self, SimError> {
        if !keys.is_finite() || !(1.0..=MAX_COUNT).contains(&keys) || sinks > 500 {
            return Err(SimError::Invalid(
                "Invalid derived-store population or sink count".into(),
            ));
        }
        Ok(Self {
            keys,
            sequence: 0.0,
            writes: 0.0,
            deletes: 0.0,
            last_time: 0.0,
            sinks: vec![Sink::default(); sinks],
        })
    }
    fn commit(&mut self, now: f64, writes: f64, deletes: f64) -> Result<ChangeBatch, SimError> {
        let count = writes + deletes;
        if !now.is_finite()
            || now < self.last_time
            || !count.is_finite()
            || writes < 0.0
            || deletes < 0.0
            || self.sequence + count > MAX_COUNT
        {
            return Err(SimError::Invalid(
                "Invalid source commit count or time".into(),
            ));
        }
        let batch = ChangeBatch {
            from_sequence: self.sequence,
            to_sequence: self.sequence + count,
            writes,
            deletes,
            source_at: now,
            source_end_at: now,
            time_error_bound_s: 0.0,
        };
        self.last_time = now;
        self.sequence += count;
        self.writes += writes;
        self.deletes += deletes;
        if count > 0.0 {
            for sink in &mut self.sinks {
                sink.pending_since.get_or_insert(now);
            }
        }
        Ok(batch)
    }
    pub fn commit_writes(&mut self, now: f64, count: f64) -> Result<ChangeBatch, SimError> {
        self.commit(now, count, 0.0)
    }
    /// Remove the specified fraction of the original population, capped at the
    /// remaining live keys. A retry must reuse the returned batch.
    pub fn commit_delete(&mut self, now: f64, fraction: f64) -> Result<ChangeBatch, SimError> {
        if !fraction.is_finite() || !(0.0..=1.0).contains(&fraction) {
            return Err(SimError::Invalid("Invalid deleted key fraction".into()));
        }
        self.commit(
            now,
            0.0,
            (self.keys * fraction).min(self.keys - self.deletes),
        )
    }
    /// Apply a prefix whose transfer and CPU work completed. Duplicates are
    /// harmless. A sequence gap returns false and does not move sink progress.
    pub fn apply(
        &mut self,
        sink: usize,
        batch: &ChangeBatch,
        through_sequence: f64,
    ) -> Result<bool, SimError> {
        if !batch.valid()
            || !through_sequence.is_finite()
            || through_sequence < batch.from_sequence - EPS
            || through_sequence > batch.to_sequence + EPS
            || batch.to_sequence > self.sequence + EPS
        {
            return Err(SimError::Invalid(
                "Invalid derived-store apply range".into(),
            ));
        }
        let sink = self
            .sinks
            .get_mut(sink)
            .ok_or_else(|| SimError::Invalid("Unknown derived-store sink".into()))?;
        if through_sequence <= sink.sequence + EPS {
            return Ok(true);
        }
        if batch.from_sequence > sink.sequence + EPS {
            sink.gap_at = sink.pending_since.or(Some(batch.source_at));
            return Ok(false);
        }
        let count = through_sequence.min(batch.to_sequence) - sink.sequence;
        let fraction = count / batch.count().max(f64::MIN_POSITIVE);
        sink.writes += batch.writes * fraction;
        sink.deletes += batch.deletes * fraction;
        sink.sequence += count;
        if self.sequence - sink.sequence <= EPS {
            sink.pending_since = None;
            sink.gap_at = None;
        }
        Ok(true)
    }
    pub fn source_position(&self) -> f64 {
        self.sequence
    }
    pub fn applied_position(&self, sink: usize) -> Option<f64> {
        self.sinks.get(sink).map(|state| state.sequence)
    }
    pub fn caught_up(&self, sink: usize) -> bool {
        self.sinks
            .get(sink)
            .is_some_and(|sink| self.sequence - sink.sequence <= EPS)
    }
    /// Only call after a full source reload has completed its actual work.
    pub fn repair(&mut self, sink: usize) -> Result<(), SimError> {
        let sink = self
            .sinks
            .get_mut(sink)
            .ok_or_else(|| SimError::Invalid("Unknown derived-store sink".into()))?;
        *sink = Sink {
            sequence: self.sequence,
            writes: self.writes,
            deletes: self.deletes,
            ..Sink::default()
        };
        Ok(())
    }
    /// The adapter supplies the oldest queued source time after completed
    /// batches leave its queues. A lost sequence retains its original gap age.
    pub fn effects(
        &self,
        sink: usize,
        now: f64,
        oldest_pending_at: Option<f64>,
    ) -> Result<DerivedEffects, SimError> {
        if !now.is_finite()
            || now < self.last_time
            || oldest_pending_at.is_some_and(|time| !time.is_finite() || time < 0.0 || time > now)
        {
            return Err(SimError::Invalid(
                "Invalid derived-store observation time".into(),
            ));
        }
        let sink = self
            .sinks
            .get(sink)
            .ok_or_else(|| SimError::Invalid("Unknown derived-store sink".into()))?;
        let writes = (self.writes - sink.writes).max(0.0);
        let deletes = (self.deletes - sink.deletes).max(0.0);
        let live = (self.keys - self.deletes).max(0.0);
        let wrong_live = if live > 0.0 {
            -libm::expm1(-writes / live) * live / self.keys
        } else {
            0.0
        };
        let caught_up = self.sequence - sink.sequence <= EPS;
        let oldest = sink.gap_at.or(oldest_pending_at).or(sink.pending_since);
        Ok(DerivedEffects {
            source_sequence: self.sequence,
            applied_sequence: sink.sequence,
            missing_writes: writes,
            missing_deletes: deletes,
            wrong_read_fraction: (wrong_live + deletes / self.keys).clamp(0.0, 1.0),
            freshness_s: if caught_up {
                0.0
            } else {
                oldest.map_or(0.0, |at| (now - at).max(0.0))
            },
            caught_up,
        })
    }
}

#[derive(Clone, Copy, Debug)]
struct Queued {
    batch: ChangeBatch,
    ready_at: f64,
    first_ready_at: f64,
    inherited_time_error_s: f64,
}
#[derive(Clone, Debug)]
pub struct ChangeQueue {
    batches: VecDeque<Queued>,
    pending: f64,
}
impl Default for ChangeQueue {
    fn default() -> Self {
        Self::new()
    }
}
impl ChangeQueue {
    pub fn new() -> Self {
        Self {
            batches: VecDeque::with_capacity(QUEUE_BATCHES),
            pending: 0.0,
        }
    }
    pub fn len(&self) -> usize {
        self.batches.len()
    }
    pub fn is_empty(&self) -> bool {
        self.batches.is_empty()
    }
    pub fn pending(&self) -> f64 {
        self.pending
    }
    pub fn oldest_time(&self) -> Option<f64> {
        self.batches.front().map(|entry| entry.batch.source_at)
    }
    fn joinable(a: &Queued, b: &Queued) -> bool {
        (a.batch.to_sequence - b.batch.from_sequence).abs() <= EPS
    }
    fn merge_at(&mut self, index: usize) {
        let b = self
            .batches
            .remove(index + 1)
            .expect("merge has a second batch");
        let a = &mut self.batches[index];
        a.batch.to_sequence = b.batch.to_sequence;
        a.batch.writes += b.batch.writes;
        a.batch.deletes += b.batch.deletes;
        a.batch.source_at = a.batch.source_at.min(b.batch.source_at);
        a.batch.source_end_at = a.batch.source_end_at.max(b.batch.source_end_at);
        a.first_ready_at = a.first_ready_at.min(b.first_ready_at);
        a.ready_at = a.ready_at.max(b.ready_at);
        a.inherited_time_error_s = a.inherited_time_error_s.max(b.inherited_time_error_s);
        a.batch.time_error_bound_s = a.inherited_time_error_s + a.ready_at - a.first_ready_at;
    }
    pub fn push(&mut self, batch: ChangeBatch, ready_at: f64) -> Result<(), SimError> {
        if !batch.valid() || !ready_at.is_finite() || ready_at < batch.source_end_at {
            return Err(SimError::Invalid("Invalid queued source change".into()));
        }
        if batch.count() == 0.0 {
            return Ok(());
        }
        if self.batches.len() == QUEUE_BATCHES {
            let pair = (0..self.batches.len() - 1)
                .find(|&i| {
                    Self::joinable(&self.batches[i], &self.batches[i + 1])
                        && self.batches[i].batch.same_kind(&self.batches[i + 1].batch)
                })
                .or_else(|| {
                    (0..self.batches.len() - 1)
                        .find(|&i| Self::joinable(&self.batches[i], &self.batches[i + 1]))
                });
            let Some(pair) = pair else {
                return Err(SimError::Invalid(
                    "Change queue is full with noncontiguous source ranges".into(),
                ));
            };
            self.merge_at(pair);
        }
        self.pending += batch.count();
        self.batches.push_back(Queued {
            batch,
            ready_at,
            first_ready_at: ready_at,
            inherited_time_error_s: batch.time_error_bound_s,
        });
        Ok(())
    }
    /// Return work only after its delay and supplied physical work budget. The
    /// remaining part keeps its original source time and operation proportions.
    pub fn take(&mut self, now: f64, max_count: f64) -> Option<ChangeBatch> {
        if !now.is_finite() || !max_count.is_finite() || max_count <= 0.0 {
            return None;
        }
        let first = self.batches.front_mut()?;
        if now < first.ready_at {
            return None;
        }
        let count = max_count.min(first.batch.count());
        let taken = first.batch.prefix(count);
        if count >= first.batch.count() {
            self.batches.pop_front();
        } else {
            first.batch.from_sequence = taken.to_sequence;
            first.batch.writes = (first.batch.writes - taken.writes).max(0.0);
            first.batch.deletes = (first.batch.deletes - taken.deletes).max(0.0);
        }
        self.pending = (self.pending - count).max(0.0);
        Some(taken)
    }
    /// Drop volatile delivery work. Durable adapters keep the queue on outage.
    pub fn discard(&mut self) {
        self.batches.clear();
        self.pending = 0.0;
    }
}
