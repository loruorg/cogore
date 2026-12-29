//! Bounded backup and restore state. Sizes use decimal MB; rates use MB/s.
//! The public restore limit is supplied in megabits/s and divided by eight.
//! A snapshot records source progress at copy start. A WAL copy publishes only
//! when its captured prefix is complete. An incomplete copy cannot restore data.

use crate::SimError;

#[cfg(feature = "replay-state")]
#[path = "replay_state/backup.rs"]
mod replay_state;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BackupDirection {
    None,
    UploadSnapshot,
    UploadWal,
    Restore,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct BackupTransfer {
    pub direction: BackupDirection,
    pub pending_mb: f64,
}

#[derive(Clone, Copy, Debug)]
struct Transfer {
    direction: BackupDirection,
    remaining_mb: f64,
    total_mb: f64,
    captured_writes_mb: f64,
    captured_at: f64,
}

#[derive(Clone, Debug)]
pub struct BackupState {
    dataset_mb: f64,
    interval_s: f64,
    wal: bool,
    restore_mb_s: f64,
    writes_mb: f64,
    saved_writes_mb: f64,
    saved_at: f64,
    archive_mb: f64,
    has_snapshot: bool,
    next_copy_at: f64,
    active: Option<Transfer>,
    failed_at: Option<f64>,
    complete_at: Option<f64>,
    rpo_s: f64,
    peak_rto_s: f64,
    lost_bytes: f64,
    last_time: f64,
}

impl BackupState {
    pub fn new(
        dataset_mb: f64,
        interval_s: f64,
        wal: bool,
        restore_mbps: f64,
    ) -> Result<Self, SimError> {
        if !dataset_mb.is_finite()
            || !(0.0..=1e10).contains(&dataset_mb)
            || !interval_s.is_finite()
            || !(0.0..=86400.0).contains(&interval_s)
            || interval_s == 0.0
            || !restore_mbps.is_finite()
            || !(0.0..=1e6).contains(&restore_mbps)
            || restore_mbps == 0.0
        {
            return Err(SimError::Invalid(
                "Invalid backup size or transfer limit".into(),
            ));
        }
        Ok(Self {
            dataset_mb,
            interval_s,
            wal,
            restore_mb_s: restore_mbps / 8.0,
            writes_mb: 0.0,
            saved_writes_mb: 0.0,
            saved_at: 0.0,
            archive_mb: 0.0,
            has_snapshot: false,
            next_copy_at: 0.0,
            active: None,
            failed_at: None,
            complete_at: None,
            rpo_s: 0.0,
            peak_rto_s: 0.0,
            lost_bytes: 0.0,
            last_time: 0.0,
        })
    }

    fn time(&mut self, now: f64) -> Result<(), SimError> {
        if !now.is_finite() || now < self.last_time || now < 0.0 {
            return Err(SimError::Invalid(
                "Backup time must be finite and monotonic".into(),
            ));
        }
        self.last_time = now;
        Ok(())
    }

    /// Record bytes committed to the live source. No new writes are accepted
    /// while the source data is absent.
    pub fn record_writes(&mut self, now: f64, bytes: f64) -> Result<(), SimError> {
        self.time(now)?;
        if !bytes.is_finite() || bytes < 0.0 || !((self.writes_mb + bytes / 1e6).is_finite()) {
            return Err(SimError::Invalid(
                "Backup writes must be finite and nonnegative".into(),
            ));
        }
        if !self.recovering() {
            self.writes_mb += bytes / 1e6;
        }
        Ok(())
    }

    /// Start at most one bounded transfer. Repeated calls at the same time do
    /// not create new copies or change the captured source prefix.
    pub fn plan(&mut self, now: f64) -> Result<BackupTransfer, SimError> {
        self.time(now)?;
        if self.active.is_none() && !self.recovering() && now >= self.next_copy_at {
            let direction = if self.wal && self.has_snapshot {
                BackupDirection::UploadWal
            } else {
                BackupDirection::UploadSnapshot
            };
            let size = if direction == BackupDirection::UploadWal {
                (self.writes_mb - self.saved_writes_mb).max(0.0)
            } else {
                self.dataset_mb
            };
            self.active = Some(Transfer {
                direction,
                remaining_mb: size,
                total_mb: size,
                captured_writes_mb: self.writes_mb,
                captured_at: now,
            });
            // Copy starts follow the chosen interval. If a copy takes longer,
            // the next eligible copy starts as soon as this copy is complete.
            self.next_copy_at = now + self.interval_s;
        }
        Ok(self.active.map_or(
            BackupTransfer {
                direction: BackupDirection::None,
                pending_mb: 0.0,
            },
            |copy| BackupTransfer {
                direction: copy.direction,
                pending_mb: copy.remaining_mb,
            },
        ))
    }

    /// Move bytes on a real available path. The engine supplies the shared
    /// disk/network capacity. This method additionally caps restore speed.
    pub fn advance(
        &mut self,
        now: f64,
        dt: f64,
        mb_s: f64,
        available: bool,
    ) -> Result<f64, SimError> {
        self.time(now)?;
        if !dt.is_finite()
            || dt <= 0.0
            || !(now + dt).is_finite()
            || !mb_s.is_finite()
            || mb_s < 0.0
        {
            return Err(SimError::Invalid("Invalid backup tick or path rate".into()));
        }
        let Some(mut copy) = self.active else {
            return Ok(0.0);
        };
        if !available {
            return Ok(0.0);
        }
        let rate = if copy.direction == BackupDirection::Restore {
            mb_s.min(self.restore_mb_s)
        } else {
            mb_s
        };
        if rate <= 0.0 && copy.remaining_mb > 0.0 {
            return Ok(0.0);
        }
        let moved = (rate * dt).min(copy.remaining_mb);
        copy.remaining_mb -= moved;
        if copy.remaining_mb > 1e-9 {
            self.active = Some(copy);
            return Ok(moved);
        }
        let finished_at = now + if moved > 0.0 { moved / rate } else { 0.0 };
        match copy.direction {
            BackupDirection::UploadSnapshot => {
                self.has_snapshot = true;
                self.archive_mb = 0.0;
                self.saved_writes_mb = copy.captured_writes_mb;
                self.saved_at = copy.captured_at;
            }
            BackupDirection::UploadWal => {
                self.archive_mb += copy.total_mb;
                self.saved_writes_mb = copy.captured_writes_mb;
                self.saved_at = copy.captured_at;
            }
            BackupDirection::Restore => {
                self.complete_at = Some(finished_at);
                self.peak_rto_s = self.peak_rto_s.max(self.rto_s(finished_at));
                self.writes_mb = self.saved_writes_mb;
                self.next_copy_at = finished_at + self.interval_s;
            }
            BackupDirection::None => {}
        }
        self.active = None;
        Ok(moved)
    }

    /// Destroy the simulated live data. Returns newly lost source bytes. A
    /// partial upload is discarded; a repeated loss restarts the restore.
    pub fn data_loss(&mut self, now: f64) -> Result<f64, SimError> {
        self.time(now)?;
        let was_recovering = self.recovering();
        let lost_mb = if was_recovering {
            0.0
        } else {
            (self.writes_mb - self.saved_writes_mb).max(0.0)
                + if self.has_snapshot {
                    0.0
                } else {
                    self.dataset_mb
                }
        };
        self.lost_bytes += lost_mb * 1e6;
        if lost_mb > 0.0 {
            self.rpo_s = self.rpo_s.max(now - self.saved_at);
        }
        if !was_recovering {
            self.peak_rto_s = self.peak_rto_s.max(self.rto_s(now));
            self.failed_at = Some(now);
        }
        self.complete_at = None;
        self.active = self.has_snapshot.then_some(Transfer {
            direction: BackupDirection::Restore,
            remaining_mb: self.dataset_mb + self.archive_mb,
            total_mb: self.dataset_mb + self.archive_mb,
            captured_writes_mb: self.saved_writes_mb,
            captured_at: self.saved_at,
        });
        Ok(lost_mb * 1e6)
    }

    pub fn recovering(&self) -> bool {
        self.failed_at.is_some() && self.complete_at.is_none()
    }
    pub fn recovery_complete(&self) -> bool {
        self.complete_at.is_some()
    }
    pub fn has_snapshot(&self) -> bool {
        self.has_snapshot
    }
    pub fn rpo_s(&self) -> f64 {
        self.rpo_s
    }
    pub fn rto_s(&self, now: f64) -> f64 {
        self.failed_at
            .map_or(0.0, |start| {
                (self.complete_at.unwrap_or(now) - start).max(0.0)
            })
            .max(self.peak_rto_s)
    }
    pub fn lost_bytes(&self) -> f64 {
        self.lost_bytes
    }
    pub fn saved_at(&self) -> f64 {
        self.saved_at
    }
}
