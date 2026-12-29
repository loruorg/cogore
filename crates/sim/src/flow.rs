//! Stream event facts (`TrafficClass.stream`) at stream processors
//! (`stream.proc`, `etl.cdc`: the stream_proc behavior).
//!
//! A level with no stream facts makes no state here and changes no result.
//! The module makes no random draw.
//!
//! Laws:
//! - Watermark: a window closes `watermarkS` after its end, so each event of
//!   the class waits `watermarkS` more at the processor. Events that arrive
//!   later than the watermark are dropped (lateEventsDropped), unless the
//!   processor has `lateSideOutput`.
//! - Schema change: from `schemaChangeAt`, a processor without
//!   `schemaCompatible` rejects every event of the class.
//! - Bad batches: in a bad range, `share` of the records are bad. A processor
//!   with `qualityGate` on the path keeps them out (quarantine). Bad records
//!   that complete without a gate count as data mismatches.
//! - Restart: when a processor fails, the events of its last `checkpointS`
//!   run again after recovery (duplicates), unless it has `exactlyOnce`.
use cogore_content::{BehaviourKind, BoardSnapshot, LevelSpec, StreamSpec, TrafficClass};

use crate::{
    SimError,
    board_check::{flag, number},
    resources::Resources,
};

#[derive(Clone, Debug, Default)]
pub(crate) struct Flow {
    enabled: bool,
    classes: usize,
    specs: Vec<Option<StreamSpec>>,
    /// Per part: a stream processor and its settings.
    processor: Vec<bool>,
    watermark_s: Vec<f64>,
    side_output: Vec<bool>,
    compatible: Vec<bool>,
    gate: Vec<bool>,
    exactly_once: Vec<bool>,
    checkpoint_s: Vec<f64>,
    /// Per part and class: share rejected this tick (schema change).
    reject: Vec<f64>,
    was_down: Vec<bool>,
    /// Per part and class: event rate in the last tick before a failure.
    last_rate: Vec<f64>,
    // Scratch of one sample.
    sample_gate: bool,
    now: f64,
}

impl Flow {
    pub fn new(
        level: &LevelSpec,
        board: &BoardSnapshot,
        data: &Resources,
    ) -> Result<Self, SimError> {
        let traffic = &level.traffic.classes;
        for class in traffic {
            check_class(class)?;
        }
        if traffic.iter().all(|class| class.stream.is_none()) {
            return Ok(Self::default());
        }
        if !crate::ext::ON {
            return Err(crate::ext::needed());
        }
        let classes = traffic.len();
        let parts = board.parts.len();
        let processor: Vec<bool> = board
            .parts
            .iter()
            .map(|part| data.catalog.parts[&part.part_type].behaviour == BehaviourKind::StreamProc)
            .collect();
        let prop = |key: &str, fallback: f64| -> Vec<f64> {
            board
                .parts
                .iter()
                .map(|part| number(&part.props, key, fallback))
                .collect()
        };
        let toggle = |key: &str| -> Vec<bool> {
            board
                .parts
                .iter()
                .map(|part| flag(&part.props, key, false))
                .collect()
        };
        Ok(Self {
            enabled: true,
            classes,
            specs: traffic.iter().map(|class| class.stream.clone()).collect(),
            processor,
            watermark_s: prop("watermarkS", 10.0),
            side_output: toggle("lateSideOutput"),
            compatible: toggle("schemaCompatible"),
            gate: toggle("qualityGate"),
            exactly_once: toggle("exactlyOnce"),
            checkpoint_s: prop("checkpointS", 30.0),
            reject: vec![0.0; parts * classes],
            was_down: vec![false; parts],
            last_rate: vec![0.0; parts * classes],
            sample_gate: false,
            now: 0.0,
        })
    }

    pub fn enabled(&self) -> bool {
        crate::ext::ON && self.enabled
    }

    /// Before the parts serve: schema rejects for this tick.
    pub fn before_tick(&mut self, now: f64) {
        if !self.enabled() {
            return;
        }
        self.now = now;
        for part in 0..self.processor.len() {
            for class in 0..self.classes {
                let changed = self.specs[class]
                    .as_ref()
                    .and_then(|stream| stream.schema_change_at)
                    .is_some_and(|at| at <= now + 1e-9);
                self.reject[part * self.classes + class] =
                    if self.processor[part] && changed && !self.compatible[part] {
                        1.0
                    } else {
                        0.0
                    };
            }
        }
    }

    pub fn reject(&self, part: usize, class: usize) -> f64 {
        if self.enabled() {
            self.reject[part * self.classes + class]
        } else {
            0.0
        }
    }

    /// Extra wait of an event at a part: the watermark of a processor.
    pub fn extra_ms(&self, part: usize, class: usize) -> f64 {
        if self.enabled() && self.processor[part] && self.specs[class].is_some() {
            self.watermark_s[part] * 1000.0
        } else {
            0.0
        }
    }

    /// After the parts serve: late drops and restart duplicates.
    /// `served(part, class)` gives the served rate; `down(part)` a failure.
    pub fn after_serve(
        &mut self,
        dt: f64,
        served: impl Fn(usize, usize) -> f64,
        down: impl Fn(usize) -> bool,
    ) -> (f64, f64) {
        if !self.enabled() {
            return (0.0, 0.0);
        }
        let mut late = 0.0;
        let mut duplicates = 0.0;
        for part in 0..self.processor.len() {
            if !self.processor[part] {
                continue;
            }
            let failed = down(part);
            for class in 0..self.classes {
                let Some(stream) = &self.specs[class] else {
                    continue;
                };
                let cell = part * self.classes + class;
                let rate = served(part, class);
                if !self.side_output[part] {
                    let share: f64 = stream
                        .late
                        .iter()
                        .filter(|late| late.delay_s > self.watermark_s[part] + 1e-9)
                        .map(|late| late.share)
                        .sum();
                    late += rate * dt * share.min(1.0);
                }
                if failed && !self.was_down[part] && !self.exactly_once[part] {
                    duplicates += self.last_rate[cell] * self.checkpoint_s[part];
                }
                if !failed {
                    self.last_rate[cell] = rate;
                }
            }
            self.was_down[part] = failed;
        }
        (late, duplicates)
    }

    pub fn begin_sample(&mut self) {
        self.sample_gate = false;
    }

    pub fn on_part(&mut self, part: usize) {
        if self.processor[part] && self.gate[part] {
            self.sample_gate = true;
        }
    }

    /// Bad share of one completed sample with no quality gate on its path.
    pub fn bad_share(&self, class: usize) -> f64 {
        if self.sample_gate {
            return 0.0;
        }
        self.specs[class].as_ref().map_or(0.0, |stream| {
            stream
                .bad_batches
                .iter()
                .filter(|batch| {
                    batch.at <= self.now + 1e-9 && self.now < batch.at + batch.duration - 1e-9
                })
                .map(|batch| batch.share)
                .fold(0.0, f64::max)
        })
    }

    pub fn carry_from(&mut self, old: &Self) {
        if !self.enabled() || !old.enabled() {
            return;
        }
        if self.last_rate.len() == old.last_rate.len() {
            self.last_rate.clone_from(&old.last_rate);
            self.was_down.clone_from(&old.was_down);
        }
    }
}

fn check_class(class: &TrafficClass) -> Result<(), SimError> {
    let Some(stream) = &class.stream else {
        return Ok(());
    };
    let positive = |value: f64| value.is_finite() && value >= 0.0;
    let unit = |value: f64| value.is_finite() && (0.0..=1.0).contains(&value);
    let valid = stream
        .late
        .iter()
        .all(|late| positive(late.delay_s) && unit(late.share))
        && stream.schema_change_at.is_none_or(positive)
        && stream
            .bad_batches
            .iter()
            .all(|batch| positive(batch.at) && positive(batch.duration) && unit(batch.share));
    if valid {
        Ok(())
    } else {
        Err(SimError::Invalid(format!(
            "Stream facts on traffic class {} have a value out of range",
            class.id
        )))
    }
}

#[cfg(feature = "replay-state")]
mod replay {
    use super::Flow;
    use crate::replay_codec::{CodecError, Reader, Result, Writer};
    use crate::replay_fields::State;

    /// A level with no stream facts writes no bytes.
    impl State for Flow {
        fn save(&self, out: &mut Writer<'_>) -> Result<()> {
            if !self.enabled() {
                return Ok(());
            }
            for value in self.reject.iter().chain(&self.last_rate) {
                out.f64(*value)?;
            }
            for down in &self.was_down {
                out.boolean(*down)?;
            }
            out.f64(self.now)
        }
        fn validate(&self, input: &mut Reader<'_>) -> Result<()> {
            if !self.enabled() {
                return Ok(());
            }
            for _ in 0..self.reject.len() + self.last_rate.len() {
                if !input.f64()?.is_finite() {
                    return Err(CodecError::InvalidValue);
                }
            }
            for _ in &self.was_down {
                input.boolean()?;
            }
            input.f64().map(|_| ())
        }
        fn apply(&mut self, input: &mut Reader<'_>) -> Result<()> {
            if !self.enabled() {
                return Ok(());
            }
            for value in self.reject.iter_mut().chain(self.last_rate.iter_mut()) {
                *value = input.f64()?;
            }
            for down in &mut self.was_down {
                *down = input.boolean()?;
            }
            self.now = input.f64()?;
            Ok(())
        }
    }
}
