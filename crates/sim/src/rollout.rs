//! Deploy and config_change events with an optional rollout controller.
//!
//! A change starts at its event time on its target parts. A controller (an
//! available obs.alerts part with stagedConfig) moves it in steps with a
//! bake time; with automaticRollback the controller rolls back a change that
//! fails its gate for `gateS`. A level with no change event makes no state.
use cogore_content::{DeployKind, Event, LevelSpec, Properties, RolloutSpec};

use crate::rng::Stream;

/// Steps of a canary or a staged change with no authored steps.
pub(crate) const DEFAULT_STEPS: [f64; 3] = [0.01, 0.25, 1.0];

#[derive(Clone, Debug, PartialEq)]
#[cfg_attr(feature = "replay-state", derive(serde::Serialize, serde::Deserialize))]
pub(crate) enum ChangeKind {
    Deploy {
        error_rate: f64,
        latency_factor: f64,
    },
    Config {
        props: Properties,
    },
}

#[derive(Clone, Debug)]
#[cfg_attr(feature = "replay-state", derive(serde::Serialize, serde::Deserialize))]
pub(crate) struct Change {
    pub kind: ChangeKind,
    pub start: f64,
    /// Target parts in board order, by ID so a checkpoint can keep them.
    pub targets: Vec<String>,
    pub steps: Vec<f64>,
    pub bake_s: f64,
    pub max_error_rate: f64,
    pub max_latency_factor: Option<f64>,
    pub gate_s: f64,
    /// A controller stages the change and stops it at a failed gate.
    pub staged: bool,
    pub auto_rollback: bool,
    pub step: usize,
    pub next_at: f64,
    pub breach_for: f64,
    /// First time the gate failed for gateS. Negative: never.
    pub bad_at: f64,
    /// Rollback time. Negative: the change is active.
    pub ended_at: f64,
    /// Delivery time of each target just before the change, in ms.
    pub baseline_ms: Vec<f64>,
}

impl Change {
    pub fn active(&self) -> bool {
        self.ended_at < 0.0
    }
    pub fn share(&self) -> f64 {
        if self.active() {
            self.steps[self.step]
        } else {
            0.0
        }
    }
    /// Changed share of each target: the step share for one target, or
    /// whole targets in order for a set of targets.
    pub fn target_share(&self, position: usize) -> f64 {
        let share = self.share();
        let count = self.targets.len();
        if count == 1 {
            return share;
        }
        let changed = (libm::ceil(share * count as f64 - 1e-9) as usize).min(count);
        if share > 0.0 && position < changed.max(1) {
            1.0
        } else {
            0.0
        }
    }
    /// Share of the target set that runs the change.
    pub fn exposure(&self) -> f64 {
        let count = self.targets.len();
        if count == 1 {
            return self.share();
        }
        (0..count)
            .map(|index| self.target_share(index))
            .sum::<f64>()
            / count as f64
    }
}

#[derive(Clone, Debug, Default)]
pub(crate) struct Rollout {
    enabled: bool,
    pub changes: Vec<Change>,
    /// Per part: share on the new build, its extra error rate and latency factor.
    pub share: Vec<f64>,
    pub error: Vec<f64>,
    pub factor: Vec<f64>,
    /// Per part: the merged props of an applied config change.
    pub config: Vec<Option<Properties>>,
    pub streams: Vec<Stream>,
    pub exposure_peak: f64,
}

/// Steps of a new change. A controller stages every change.
pub(crate) fn steps(
    event: &Event,
    staged: bool,
    rollout: Option<&RolloutSpec>,
    count: usize,
) -> Vec<f64> {
    let authored = rollout
        .map(|spec| spec.steps.clone())
        .filter(|steps| !steps.is_empty());
    let staged_steps = || authored.clone().unwrap_or_else(|| DEFAULT_STEPS.to_vec());
    if staged {
        return staged_steps();
    }
    match event {
        Event::Deploy { mode, .. } => match mode {
            DeployKind::Canary => staged_steps(),
            DeployKind::Rolling => authored.unwrap_or_else(|| {
                let count = count.max(1);
                (1..=count).map(|step| step as f64 / count as f64).collect()
            }),
            _ => vec![1.0],
        },
        _ => vec![1.0],
    }
}

pub(crate) fn check_steps(steps: &[f64]) -> bool {
    !steps.is_empty()
        && steps.len() <= 16
        && steps
            .iter()
            .all(|step| step.is_finite() && *step > 0.0 && *step <= 1.0)
        && steps.windows(2).all(|pair| pair[0] <= pair[1])
        && (steps[steps.len() - 1] - 1.0).abs() < 1e-12
}

impl Rollout {
    pub fn new(level: &LevelSpec, part_ids: &[String], seed: u64) -> Result<Self, crate::SimError> {
        let changes = level
            .events
            .iter()
            .chain(
                level
                    .survive
                    .iter()
                    .flat_map(|survive| survive.waves.iter().flat_map(|wave| &wave.events)),
            )
            .any(|event| matches!(event, Event::Deploy { .. } | Event::ConfigChange { .. }));
        if !changes {
            return Ok(Self::default());
        }
        if !crate::ext::ON {
            return Err(crate::ext::needed());
        }
        Ok(Self::sized(part_ids, seed))
    }

    fn sized(part_ids: &[String], seed: u64) -> Self {
        let parts = part_ids.len();
        Self {
            enabled: true,
            changes: vec![],
            share: vec![0.0; parts],
            error: vec![0.0; parts],
            factor: vec![1.0; parts],
            config: vec![None; parts],
            streams: part_ids
                .iter()
                .map(|id| Stream::new(seed, id, "deploy"))
                .collect(),
            exposure_peak: 0.0,
        }
    }

    /// An injected change turns the rollout on for this run.
    pub fn enable(&mut self, part_ids: &[String], seed: u64) {
        if !self.enabled() {
            *self = Self::sized(part_ids, seed);
        }
    }

    pub fn enabled(&self) -> bool {
        crate::ext::ON && self.enabled
    }

    /// The extra error rate that a deploy adds at this part.
    pub fn error_at(&self, part: usize) -> f64 {
        if self.enabled() {
            self.share[part] * self.error[part]
        } else {
            0.0
        }
    }

    /// Latency multiplier of one sampled request at this part.
    pub fn latency_draw(&mut self, part: usize) -> f64 {
        if !self.enabled() || self.share[part] <= 0.0 || self.factor[part] == 1.0 {
            return 1.0;
        }
        if self.streams[part].uniform() < self.share[part] {
            self.factor[part]
        } else {
            1.0
        }
    }

    pub fn exposure(&self) -> f64 {
        self.exposure_peak
    }

    /// The longest time from a change start to its rollback, for a change
    /// that failed its gate. A failed change with no rollback counts until `now`.
    pub fn rollback_time(&self, now: f64) -> f64 {
        self.changes
            .iter()
            .filter(|change| change.bad_at >= 0.0)
            .map(|change| {
                if change.ended_at >= 0.0 {
                    change.ended_at - change.start
                } else {
                    now - change.start
                }
            })
            .fold(0.0, f64::max)
    }

    /// The change with the largest exposure or rollback time, for a postmortem.
    pub fn worst(&self, by_rollback: bool, now: f64) -> Option<&Change> {
        self.changes.iter().max_by(|a, b| {
            let value = |change: &Change| {
                if by_rollback {
                    if change.bad_at < 0.0 {
                        -1.0
                    } else if change.ended_at >= 0.0 {
                        change.ended_at - change.start
                    } else {
                        now - change.start
                    }
                } else {
                    change.steps[change.step]
                }
            };
            value(a).total_cmp(&value(b))
        })
    }

    /// Keep changes, peaks and streams across a checkpoint board. The caller
    /// applies the changes again to the new parts.
    pub fn carry_from(&mut self, old: &Self, old_ids: &[String], new_ids: &[String]) {
        if !old.enabled() {
            return;
        }
        self.enable(new_ids, 0);
        self.changes.clone_from(&old.changes);
        self.exposure_peak = old.exposure_peak;
        for (index, id) in new_ids.iter().enumerate() {
            if let Some(previous) = old_ids.iter().position(|old| old == id) {
                self.streams[index].clone_from(&old.streams[previous]);
            }
        }
    }
}

#[cfg(feature = "replay-state")]
mod replay {
    use super::{Change, Rollout};
    use crate::replay_codec::{CodecError, Reader, Result, Writer};
    use crate::replay_fields::State;
    use cogore_content::Properties;

    const MAXIMUM_BLOB: usize = 1 << 20;
    type Blob = (Vec<Change>, Vec<Option<Properties>>);

    fn finite(value: f64) -> Result<f64> {
        if value.is_finite() {
            Ok(value)
        } else {
            Err(CodecError::InvalidValue)
        }
    }
    fn read_blob(input: &mut Reader<'_>, parts: usize) -> Result<Blob> {
        let length = input.length(MAXIMUM_BLOB)?;
        let blob: Blob =
            serde_json::from_slice(input.raw(length)?).map_err(|_| CodecError::InvalidValue)?;
        if blob.1.len() != parts
            || blob.0.iter().any(|change| {
                !super::check_steps(&change.steps) || change.step >= change.steps.len()
            })
        {
            return Err(CodecError::InvalidValue);
        }
        Ok(blob)
    }

    /// A level with no change event writes no bytes. Changes are dynamic, so
    /// they travel as one bounded JSON record; numbers keep exact bits.
    impl State for Rollout {
        fn save(&self, out: &mut Writer<'_>) -> Result<()> {
            if !self.enabled() {
                return Ok(());
            }
            let blob = serde_json::to_vec(&(&self.changes, &self.config))
                .map_err(|_| CodecError::InvalidValue)?;
            out.length(blob.len(), MAXIMUM_BLOB)?;
            out.raw(&blob)?;
            for value in self.share.iter().chain(&self.error).chain(&self.factor) {
                out.f64(*value)?;
            }
            for stream in &self.streams {
                State::save(stream, out)?;
            }
            out.f64(self.exposure_peak)
        }
        fn validate(&self, input: &mut Reader<'_>) -> Result<()> {
            if !self.enabled() {
                return Ok(());
            }
            read_blob(input, self.share.len())?;
            for _ in 0..self.share.len() * 3 {
                finite(input.f64()?)?;
            }
            for stream in &self.streams {
                stream.validate(input)?;
            }
            finite(input.f64()?)?;
            Ok(())
        }
        fn apply(&mut self, input: &mut Reader<'_>) -> Result<()> {
            if !self.enabled() {
                return Ok(());
            }
            (self.changes, self.config) = read_blob(input, self.share.len())?;
            for value in self
                .share
                .iter_mut()
                .chain(&mut self.error)
                .chain(&mut self.factor)
            {
                *value = input.f64()?;
            }
            for stream in &mut self.streams {
                stream.apply(input)?;
            }
            self.exposure_peak = input.f64()?;
            Ok(())
        }
    }
}
