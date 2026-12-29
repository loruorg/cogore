//! Initial event-log recovery. Entry counts use the fluid model; snapshot and
//! network work use bytes. The initial source prefix is fixed. Live appends are
//! separate and cannot replace missing initial entries. The adapter supplies
//! only bytes and entries that finished real transfer and CPU work.

use crate::SimError;

#[cfg(feature = "replay-state")]
#[path = "replay_state/replay.rs"]
mod replay_state;

#[derive(Clone, Debug)]
pub struct ReplayState {
    initial_entries: f64,
    snapshot_prefix: f64,
    snapshot_bytes: f64,
    snapshot_received: f64,
    initial_applied: f64,
    live_entries: f64,
    live_applied: f64,
    goal_live_entries: f64,
    started_at: f64,
    complete_at: Option<f64>,
    peak_replay_s: f64,
    last_time: f64,
}

impl ReplayState {
    pub fn new(
        initial_entries: f64,
        snapshot_every_entries: f64,
        snapshot_bytes: f64,
    ) -> Result<Self, SimError> {
        let safe = |n: f64| {
            n.is_finite() && (0.0..=9_007_199_254_740_991.0).contains(&n) && n.fract() == 0.0
        };
        if !safe(initial_entries)
            || !safe(snapshot_every_entries)
            || !snapshot_bytes.is_finite()
            || !(0.0..=1e12).contains(&snapshot_bytes)
            || snapshot_bytes.fract() != 0.0
        {
            return Err(SimError::Invalid(
                "Invalid fixed replay history or snapshot size".into(),
            ));
        }
        let prefix = if snapshot_every_entries > 0.0 {
            let every = snapshot_every_entries as u64;
            ((initial_entries as u64 / every) * every) as f64
        } else {
            0.0
        };
        if prefix > 0.0 && snapshot_bytes == 0.0 {
            return Err(SimError::Invalid(
                "A nonempty snapshot needs its fixed byte size".into(),
            ));
        }
        Ok(Self {
            initial_entries,
            snapshot_prefix: prefix,
            snapshot_bytes: if prefix > 0.0 { snapshot_bytes } else { 0.0 },
            snapshot_received: 0.0,
            initial_applied: 0.0,
            live_entries: 0.0,
            live_applied: 0.0,
            goal_live_entries: 0.0,
            started_at: 0.0,
            complete_at: (initial_entries == 0.0).then_some(0.0),
            peak_replay_s: 0.0,
            last_time: 0.0,
        })
    }
    fn time(&mut self, now: f64) -> Result<f64, SimError> {
        // Equivalent decimal tick calculations can differ by a few ULPs.
        // Preserve the later time; do not round real physical work to a tick.
        let tolerance = 8.0 * f64::EPSILON * now.abs().max(self.last_time.abs()).max(1.0);
        if !now.is_finite() || self.last_time - now > tolerance || now < 0.0 {
            return Err(SimError::Invalid(
                "Replay time must be finite and monotonic".into(),
            ));
        }
        self.last_time = self.last_time.max(now);
        Ok(self.last_time)
    }
    fn observe_completion(&mut self, now: f64) {
        if self.complete_at.is_none()
            && self.snapshot_bytes_pending() <= 1e-9
            && self.initial_entries_pending() <= 1e-9
            && self.live_applied + 1e-9 >= self.goal_live_entries
        {
            self.complete_at = Some(now);
            self.peak_replay_s = self.peak_replay_s.max(now - self.started_at);
        }
    }
    pub fn record_entries(&mut self, count: f64) -> Result<(), SimError> {
        if !count.is_finite() || count < 0.0 || !(self.live_entries + count).is_finite() {
            return Err(SimError::Invalid(
                "Replay appends must be finite and nonnegative".into(),
            ));
        }
        self.live_entries += count;
        Ok(())
    }
    pub fn snapshot_bytes_pending(&self) -> f64 {
        (self.snapshot_bytes - self.snapshot_received).max(0.0)
    }
    pub fn initial_entries_pending(&self) -> f64 {
        (self.initial_entries - self.snapshot_prefix - self.initial_applied).max(0.0)
    }
    pub fn live_entries_pending(&self) -> f64 {
        (self.live_entries - self.live_applied).max(0.0)
    }
    pub fn entries_pending(&self) -> f64 {
        self.initial_entries_pending() + self.live_entries_pending()
    }
    pub fn snapshot_prefix(&self) -> f64 {
        self.snapshot_prefix
    }
    pub fn complete(&self) -> bool {
        self.complete_at.is_some()
    }
    pub fn applied_position(&self) -> f64 {
        if self.snapshot_bytes_pending() > 1e-9 {
            0.0
        } else {
            self.snapshot_prefix + self.initial_applied + self.live_applied
        }
    }
    pub fn source_position(&self) -> f64 {
        self.initial_entries + self.live_entries
    }
    pub fn replay_time_s(&self, now: f64) -> f64 {
        self.peak_replay_s
            .max((self.complete_at.unwrap_or(now) - self.started_at).max(0.0))
    }

    /// Return newly accepted snapshot bytes. An entry cannot be applied before
    /// all snapshot bytes arrive. The final byte can complete a snapshot-only recovery.
    pub fn apply_snapshot(&mut self, bytes: f64, now: f64) -> Result<f64, SimError> {
        let now = self.time(now)?;
        if !bytes.is_finite() || bytes < 0.0 {
            return Err(SimError::Invalid("Invalid replay snapshot transfer".into()));
        }
        let applied = bytes.min(self.snapshot_bytes_pending());
        self.snapshot_received += applied;
        self.observe_completion(now);
        Ok(applied)
    }
    /// Return the number of entries actually applied, in source order. Initial
    /// suffix work comes before live appends; an oversized completion cannot
    /// apply beyond the source position.
    pub fn apply_entries(&mut self, count: f64, now: f64) -> Result<f64, SimError> {
        let now = self.time(now)?;
        if !count.is_finite() || count < 0.0 {
            return Err(SimError::Invalid("Invalid replay entry work".into()));
        }
        if self.snapshot_bytes_pending() > 1e-9 {
            return Ok(0.0);
        }
        let initial = count.min(self.initial_entries_pending());
        self.initial_applied += initial;
        let live = (count - initial).min(self.live_entries_pending());
        self.live_applied += live;
        self.observe_completion(now);
        Ok(initial + live)
    }
    /// A consumer restart loses its in-memory recovery progress. The complete
    /// saved snapshot and all source log entries remain. A later recovery also
    /// needs the live entries that were committed before this restart.
    pub fn restart(&mut self, now: f64) -> Result<(), SimError> {
        let now = self.time(now)?;
        self.peak_replay_s = self.peak_replay_s.max(self.replay_time_s(now));
        if self.complete_at.is_some() {
            self.started_at = now;
        }
        self.complete_at = None;
        self.snapshot_received = 0.0;
        self.initial_applied = 0.0;
        self.live_applied = 0.0;
        self.goal_live_entries = self.live_entries;
        self.observe_completion(now);
        Ok(())
    }
}
