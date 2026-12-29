//! Bounded time-series retention. Time is seconds; rates are points/s.
//! Each stored raw point or aggregate has its payload plus 16 metadata bytes.
//! Equal-rate spans merge exactly. At 64 distinct spans, the oldest pair is
//! combined. This conserves complete-span counts but smooths a rate change at
//! a later retention boundary. `boundary_error_bytes` is a conservative bound
//! for cuts at a fixed conversion cursor. It does not bound all admission/work
//! feedback. It is not a claim that a full-board memory gate passed.

use std::collections::VecDeque;

#[cfg(feature = "replay-state")]
#[path = "replay_state/retention.rs"]
mod replay_state;

use crate::{SimError, board_check::number};
use cogore_content::{Part, TrafficClass};

pub const POINT_METADATA_BYTES: f64 = 16.0;
const SPANS: usize = 64;

#[derive(Clone, Copy, Debug, Default)]
pub struct RetentionClassEffects {
    pub input_points: f64,
    pub retained_source_points: f64,
    pub raw_points: f64,
    pub aggregate_points: f64,
    pub stored_bytes: f64,
    pub background_reads: f64,
    pub background_writes: f64,
    pub pending_points: f64,
    pub boundary_error_bytes: f64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RetentionViolation {
    pub class: usize,
    pub early: bool,
    pub coarse: bool,
}

#[derive(Clone, Copy, Debug)]
struct Span {
    start: f64,
    end: f64,
    points: f64,
    aggregates: f64,
    // Original mass stays intact even after a smoothed span is trimmed.
    error_points: f64,
    error_aggregates: f64,
    trimmed: bool,
}
impl Span {
    fn portion(&self, start: f64, end: f64) -> f64 {
        ((self.end.min(end) - self.start.max(start)).max(0.0) / (self.end - self.start))
            .clamp(0.0, 1.0)
    }
}

#[derive(Clone, Debug)]
struct ClassState {
    total_s: f64,
    raw_s: f64,
    aggregate_s: f64,
    streams: f64,
    bytes_per_point: f64,
    downsample: bool,
    history: VecDeque<Span>,
    input_points: f64,
    converted_until: f64,
    read_cpu_s: f64,
    write_cpu_s: f64,
}

#[derive(Clone, Debug)]
pub struct RetentionState {
    classes: Vec<Option<ClassState>>,
    effects: Vec<RetentionClassEffects>,
    violations: Vec<RetentionViolation>,
    last_end: f64,
    conversion_cpu_s: f64,
    conversion_disk_bytes: f64,
}
impl RetentionState {
    pub fn new(part: &Part, traffic: &[TrafficClass]) -> Result<Self, SimError> {
        let after = number(&part.props, "downsampleAfterS", 0.0);
        let interval = number(&part.props, "downsampleIntervalS", 60.0);
        if !after.is_finite() || after < 0.0 || !interval.is_finite() || interval <= 0.0 {
            return Err(SimError::Invalid(
                "Invalid time-series aggregation controls".into(),
            ));
        }
        let mut classes = Vec::with_capacity(traffic.len());
        let mut violations = vec![];
        for (index, class) in traffic.iter().enumerate() {
            let Some(rule) = &class.retention else {
                classes.push(None);
                continue;
            };
            if ![rule.total_seconds, rule.raw_seconds, rule.aggregate_seconds]
                .iter()
                .all(|v| v.is_finite() && *v > 0.0)
                || rule.raw_seconds > rule.total_seconds
                || rule.aggregate_seconds > rule.raw_seconds
            {
                return Err(SimError::Invalid(
                    "Invalid fixed retention requirement".into(),
                ));
            }
            let downsample = after > 0.0 && after < rule.total_seconds;
            let early = downsample && after < rule.raw_seconds;
            let coarse = downsample && interval > rule.aggregate_seconds;
            if early || coarse {
                violations.push(RetentionViolation {
                    class: index,
                    early,
                    coarse,
                });
            }
            classes.push(Some(ClassState {
                total_s: rule.total_seconds,
                raw_s: if downsample {
                    after
                } else {
                    rule.total_seconds
                },
                aggregate_s: interval,
                streams: class.keys.as_ref().map_or(1.0, |keys| keys.count as f64),
                bytes_per_point: class.req_bytes as f64 + POINT_METADATA_BYTES,
                downsample,
                history: VecDeque::with_capacity(SPANS),
                input_points: 0.0,
                converted_until: 0.0,
                read_cpu_s: 1.0 / number(&part.props, "readsPerVcpu", 30000.0).max(1.0),
                write_cpu_s: 1.0 / number(&part.props, "writesPerVcpu", 10000.0).max(1.0),
            }));
        }
        Ok(Self {
            classes,
            effects: vec![RetentionClassEffects::default(); traffic.len()],
            violations,
            last_end: 0.0,
            conversion_cpu_s: 0.0,
            conversion_disk_bytes: 0.0,
        })
    }

    pub fn valid(&self) -> bool {
        self.violations.is_empty()
    }
    pub fn violations(&self) -> &[RetentionViolation] {
        &self.violations
    }
    pub fn effects(&self) -> &[RetentionClassEffects] {
        &self.effects
    }

    /// Assign the physical CPU-seconds and disk bytes left for this tick.
    /// Both reads of old raw points and writes of aggregates consume the budget.
    /// Unused capacity is not carried to a later tick.
    pub fn set_conversion_budget(
        &mut self,
        cpu_seconds: f64,
        disk_bytes: f64,
    ) -> Result<(), SimError> {
        if !cpu_seconds.is_finite()
            || cpu_seconds < 0.0
            || !disk_bytes.is_finite()
            || disk_bytes < 0.0
        {
            return Err(SimError::Invalid("Invalid aggregation work budget".into()));
        }
        self.conversion_cpu_s = cpu_seconds;
        self.conversion_disk_bytes = disk_bytes;
        Ok(())
    }

    /// Return live stored bytes after physically admitted writes. Every class
    /// keeps a separate fixed data rule. No heap allocation occurs in this tick.
    pub fn tick(&mut self, now: f64, dt: f64, write_rates: &[f64]) -> Result<f64, SimError> {
        if write_rates.len() != self.classes.len()
            || !now.is_finite()
            || now < 0.0
            || now + 1e-7 < self.last_end
            || !dt.is_finite()
            || dt <= 0.0
            || !(now + dt).is_finite()
            || write_rates.iter().enumerate().any(|(index, rate)| {
                !rate.is_finite()
                    || *rate < 0.0
                    || !(rate * dt).is_finite()
                    || self
                        .classes
                        .get(index)
                        .and_then(Option::as_ref)
                        .is_some_and(|state| !(state.input_points + rate * dt).is_finite())
            })
        {
            return Err(SimError::Invalid(
                "Invalid retention tick or write rates".into(),
            ));
        }
        let end = now + dt;
        self.last_end = end;
        for (index, state) in self.classes.iter_mut().enumerate() {
            let Some(state) = state else { continue };
            state.append(now, dt, write_rates[index]);
            let cutoff = end - state.total_s;
            while state.history.front().is_some_and(|span| span.end <= cutoff) {
                state.history.pop_front();
            }
            if let Some(first) = state.history.front_mut().filter(|span| span.start < cutoff) {
                let keep = first.portion(cutoff, end);
                first.points *= keep;
                first.aggregates *= keep;
                first.start = cutoff;
                first.trimmed |= first.error_points > 0.0;
            }
            state.converted_until = state.converted_until.max(cutoff);
        }
        let active = self
            .classes
            .iter()
            .flatten()
            .filter(|state| state.pending(end) > 0.0)
            .count();
        let cpu_share = if active > 0 {
            self.conversion_cpu_s / active as f64
        } else {
            0.0
        };
        let disk_share = if active > 0 {
            self.conversion_disk_bytes / active as f64
        } else {
            0.0
        };
        self.conversion_cpu_s = 0.0;
        self.conversion_disk_bytes = 0.0;
        let mut bytes = 0.0;
        for (index, state) in self.classes.iter_mut().enumerate() {
            let Some(state) = state else { continue };
            let (reads, writes) = state.convert(end, cpu_share, disk_share);
            let mut effect = RetentionClassEffects {
                input_points: state.input_points,
                background_reads: reads,
                background_writes: writes,
                pending_points: state.pending(end),
                ..Default::default()
            };
            for span in &state.history {
                let converted = if state.downsample {
                    span.portion(span.start, state.converted_until)
                } else {
                    0.0
                };
                effect.retained_source_points += span.points;
                effect.raw_points += span.points * (1.0 - converted);
                effect.aggregate_points += span.aggregates * converted;
                if span.error_points > 0.0 && (span.trimmed || (converted > 0.0 && converted < 1.0))
                {
                    effect.boundary_error_bytes +=
                        (span.error_points + span.error_aggregates) * state.bytes_per_point;
                }
            }
            effect.stored_bytes =
                (effect.raw_points + effect.aggregate_points) * state.bytes_per_point;
            bytes += effect.stored_bytes;
            self.effects[index] = effect;
        }
        Ok(bytes)
    }
}

impl ClassState {
    fn append(&mut self, now: f64, dt: f64, rate: f64) {
        let end = now + dt;
        let count = rate * dt;
        let aggregates = count.min(self.streams * dt / self.aggregate_s);
        self.input_points += count;
        if count <= 0.0 {
            return;
        }
        let next = Span {
            start: now,
            end,
            points: count,
            aggregates,
            error_points: 0.0,
            error_aggregates: 0.0,
            trimmed: false,
        };
        let same_rate = self.history.back().is_some_and(|old| {
            let duration = old.end - old.start;
            old.error_points == 0.0
                && (old.end - now).abs() <= 1e-9
                && (old.points / duration - rate).abs() <= 1e-12 * rate.max(1.0)
                && (old.aggregates / duration - aggregates / dt).abs()
                    <= 1e-12 * (aggregates / dt).max(1.0)
        });
        if same_rate {
            let old = self.history.back_mut().unwrap();
            old.end = end;
            old.points += count;
            old.aggregates += aggregates;
            return;
        }
        if self.history.len() == SPANS {
            // A mixed span cannot cross already completed conversion work.
            // Otherwise a rate merge could change stored bytes without work.
            let i = (0..SPANS - 1)
                .find(|&i| {
                    self.history[i + 1].end <= self.converted_until
                        || self.history[i].start >= self.converted_until
                })
                .expect("64 ordered spans have a pair on one side of the cursor");
            let old = self.history.remove(i).unwrap();
            let second = &mut self.history[i];
            second.start = old.start;
            second.error_points =
                old.error_points.max(old.points) + second.error_points.max(second.points);
            second.error_aggregates = old.error_aggregates.max(old.aggregates)
                + second.error_aggregates.max(second.aggregates);
            second.points += old.points;
            second.aggregates += old.aggregates;
            second.trimmed |= old.trimmed;
        }
        self.history.push_back(next);
    }

    fn pending(&self, end: f64) -> f64 {
        if !self.downsample {
            return 0.0;
        }
        self.history
            .iter()
            .map(|span| span.points * span.portion(self.converted_until, end - self.raw_s))
            .sum()
    }

    fn convert(&mut self, end: f64, mut cpu: f64, mut disk: f64) -> (f64, f64) {
        if !self.downsample || cpu <= 0.0 || disk <= 0.0 {
            return (0.0, 0.0);
        }
        let mut reads = 0.0;
        let mut writes = 0.0;
        for span in &self.history {
            let start = span.start.max(self.converted_until);
            let stop = span.end.min(end - self.raw_s);
            if stop <= start {
                continue;
            }
            let portion = span.portion(start, stop);
            let input = span.points * portion;
            let output = span.aggregates * portion;
            let needed_cpu = input * self.read_cpu_s + output * self.write_cpu_s;
            let needed_disk = (input + output) * self.bytes_per_point;
            let fraction = (cpu / needed_cpu.max(f64::MIN_POSITIVE))
                .min(disk / needed_disk.max(f64::MIN_POSITIVE))
                .min(1.0);
            reads += input * fraction;
            writes += output * fraction;
            cpu = (cpu - needed_cpu * fraction).max(0.0);
            disk = (disk - needed_disk * fraction).max(0.0);
            self.converted_until = start + (stop - start) * fraction;
            if fraction < 1.0 {
                break;
            }
        }
        (reads, writes)
    }
}
