//! A retained fluid log with separate consumer-group positions.
//!
//! Counts are events, capacity is events/s, times are seconds, and storage is
//! decimal bytes. `append` admits work at a tick start. `tick` spreads that work
//! over the same [now, now + dt] interval. Initial entries belong to class zero.
//! Physical CPU, disk, and network admission stays with the caller.
//!
//! Each class shares at most 64 history spans across all groups. Constant rates
//! merge exactly. A mixed merge preserves counts and exposes a time bound.
//! Expiry uses the latest possible source time, so compression of the history
//! cannot delete an event early. Long mixed histories can retain excess bytes;
//! this is an open accuracy gate, not a claim of exact per-event simulation.
use crate::{
    SimError,
    board_check::{flag, number},
};
use cogore_content::{Part, TrafficClass};
use std::collections::VecDeque;

#[cfg(feature = "replay-state")]
#[path = "replay_state/log.rs"]
mod replay_state;

const SPANS: usize = 64;
const EPS: f64 = 1e-9;

#[derive(Clone, Copy, Debug, Default)]
pub struct LogClassEffects {
    /// Completed delivery delta, summed across consumer groups.
    pub completed: f64,
    pub pending: f64,
    pub oldest_age_s: f64,
    /// Expected ordering violations in this tick, summed across groups.
    pub out_of_order: f64,
    /// Unconsumed events removed by retention, plus unavailable replay history.
    pub lost: f64,
    pub stored_bytes: f64,
}
#[derive(Clone, Copy, Debug)]
struct Span {
    from: f64,
    to: f64,
    start: f64,
    end: f64,
    error: f64,
}
impl Span {
    fn count(self) -> f64 {
        self.to - self.from
    }
    fn at(self, position: f64) -> f64 {
        self.start
            + (self.end - self.start) * ((position - self.from) / self.count()).clamp(0.0, 1.0)
    }
    fn position(self, at: f64) -> f64 {
        if self.end <= self.start {
            return if at >= self.end { self.to } else { self.from };
        }
        self.from + self.count() * ((at - self.start) / (self.end - self.start)).clamp(0.0, 1.0)
    }
    fn same_rate(self, next: Self) -> bool {
        if self.error > 0.0 || next.error > 0.0 || (self.end - next.start).abs() > EPS {
            return false;
        }
        let left = self.end - self.start;
        let right = next.end - next.start;
        if left <= 0.0 || right <= 0.0 {
            return false;
        }
        let a = self.count() / left;
        let b = next.count() / right;
        (a - b).abs() <= EPS * a.abs().max(b.abs()).max(1.0)
    }
}
#[derive(Debug)]
struct History {
    spans: VecDeque<Span>,
    position: f64,
    retained_from: f64,
    incoming: f64,
    incoming_at: Option<f64>,
    bytes_per_event: f64,
    key_collision: f64,
    duration_s: f64,
}
impl Clone for History {
    fn clone(&self) -> Self {
        let Self {
            spans,
            position,
            retained_from,
            incoming,
            incoming_at,
            bytes_per_event,
            key_collision,
            duration_s,
        } = self;
        let mut copied = VecDeque::with_capacity(SPANS);
        copied.extend(spans.iter().copied());
        Self {
            spans: copied,
            position: *position,
            retained_from: *retained_from,
            incoming: *incoming,
            incoming_at: *incoming_at,
            bytes_per_event: *bytes_per_event,
            key_collision: *key_collision,
            duration_s: *duration_s,
        }
    }
}
impl History {
    fn push(&mut self, span: Span) {
        if span.count() <= 0.0 {
            return;
        }
        if let Some(last) = self.spans.back_mut()
            && last.same_rate(span)
        {
            last.to = span.to;
            last.end = span.end;
            return;
        }
        if self.spans.len() == SPANS {
            // Merge the shortest adjacent time range to keep local error small.
            let index = (0..SPANS - 1)
                .min_by(|a, b| {
                    let width = |i: usize| self.spans[i + 1].end - self.spans[i].start;
                    width(*a).total_cmp(&width(*b))
                })
                .unwrap();
            let first = self.spans[index];
            let second = self.spans.remove(index + 1).unwrap();
            self.spans[index] = Span {
                from: first.from,
                to: second.to,
                start: first.start,
                end: second.end,
                error: first.error.max(second.error) + (second.end - first.start),
            };
        }
        self.spans.push_back(span);
    }
    fn expire(&mut self, cutoff: f64) {
        while let Some(mut span) = self.spans.front().copied() {
            let safe_cut = cutoff - span.error;
            if safe_cut < span.start {
                break;
            }
            let end = span.position(safe_cut);
            if end >= span.to - EPS {
                self.retained_from = span.to;
                self.spans.pop_front();
            } else {
                span.start = span.at(end);
                span.from = end;
                self.retained_from = end;
                *self.spans.front_mut().unwrap() = span;
                break;
            }
        }
    }
    fn oldest_at(&self, position: f64) -> f64 {
        self.spans
            .iter()
            .find(|span| position < span.to - EPS)
            .map_or(0.0, |span| (span.at(position) - span.error).max(0.0))
    }
}

#[derive(Clone, Debug)]
pub struct LogState {
    histories: Vec<History>,
    cursors: Vec<f64>,
    group_completed: Vec<f64>,
    loss_pending: Vec<f64>,
    effects: Vec<LogClassEffects>,
    groups: usize,
    partitions: f64,
    keyed: bool,
    retention_s: f64,
    retention_valid: bool,
    now: f64,
}
impl LogState {
    pub fn new(part: &Part, classes: &[TrafficClass], _seed: u64) -> Result<Self, SimError> {
        let groups = number(&part.props, "consumerGroups", 1.0);
        let partitions = number(&part.props, "partitions", 1.0);
        let retention_s = number(&part.props, "retentionHours", 168.0) * 3600.0;
        let compression = number(&part.props, "compressionRatio", 0.5);
        let initial = number(&part.props, "initialEntries", 0.0);
        if classes.is_empty()
            || !groups.is_finite()
            || groups.fract() != 0.0
            || !(1.0..=1000.0).contains(&groups)
            || !partitions.is_finite()
            || partitions.fract() != 0.0
            || !(1.0..=100000.0).contains(&partitions)
            || !retention_s.is_finite()
            || retention_s < 0.0
            || !compression.is_finite()
            || !(0.01..=1.0).contains(&compression)
            || !initial.is_finite()
            || initial.fract() != 0.0
            || !(0.0..=9_007_199_254_740_991.0).contains(&initial)
            || classes.iter().any(|class| {
                class.keys.as_ref().is_some_and(|keys| {
                    keys.count == 0 || !keys.zipf.is_finite() || !(0.0..=4.0).contains(&keys.zipf)
                }) || class.jobs.as_ref().is_some_and(|jobs| {
                    !jobs.duration_seconds.is_finite() || jobs.duration_seconds < 0.0
                }) || class.retention.as_ref().is_some_and(|need| {
                    !need.total_seconds.is_finite()
                        || !need.raw_seconds.is_finite()
                        || need.total_seconds <= 0.0
                        || need.raw_seconds <= 0.0
                })
            })
        {
            return Err(SimError::Invalid("invalid log state input".into()));
        }
        let groups = groups as usize;
        let slots = groups
            .checked_mul(classes.len())
            .filter(|n| *n <= 1_000_000)
            .ok_or_else(|| SimError::Invalid("log group state is too large".into()))?;
        let mut histories: Vec<_> = classes
            .iter()
            .map(|class| History {
                spans: VecDeque::with_capacity(SPANS),
                position: 0.0,
                retained_from: 0.0,
                incoming: 0.0,
                incoming_at: None,
                bytes_per_event: class.req_bytes as f64 * compression,
                key_collision: class
                    .keys
                    .as_ref()
                    .map_or(1.0, |keys| collision(keys.count, keys.zipf)),
                duration_s: class
                    .jobs
                    .as_ref()
                    .map_or(0.0, |jobs| jobs.duration_seconds),
            })
            .collect();
        histories[0].position = initial;
        histories[0].push(Span {
            from: 0.0,
            to: initial,
            start: 0.0,
            end: 0.0,
            error: 0.0,
        });
        Ok(Self {
            histories,
            cursors: vec![0.0; slots],
            group_completed: vec![0.0; slots],
            loss_pending: vec![0.0; classes.len()],
            effects: vec![LogClassEffects::default(); classes.len()],
            groups,
            partitions,
            keyed: flag(&part.props, "partitionByKey", true),
            retention_s,
            retention_valid: classes.iter().all(|class| {
                class.retention.as_ref().is_none_or(|need| {
                    retention_s + EPS >= need.total_seconds.max(need.raw_seconds)
                })
            }),
            now: 0.0,
        })
    }
    pub fn append(&mut self, class: usize, now: f64, count: f64) -> Result<(), SimError> {
        let history = self
            .histories
            .get_mut(class)
            .ok_or_else(|| SimError::Invalid("unknown log class".into()))?;
        if !now.is_finite()
            || now < self.now - EPS
            || !count.is_finite()
            || count < 0.0
            || !(history.position + history.incoming + count).is_finite()
            || history.incoming_at.is_some_and(|at| (at - now).abs() > EPS)
        {
            return Err(SimError::Invalid("invalid log append".into()));
        }
        if count > 0.0 {
            history.incoming += count;
            history.incoming_at = Some(now);
        }
        Ok(())
    }
    pub fn tick(
        &mut self,
        now: f64,
        dt: f64,
        capacity_per_group_class: &[f64],
        consumer_replicas: f64,
        available: bool,
    ) -> Result<&[LogClassEffects], SimError> {
        if !now.is_finite()
            || now < self.now - EPS
            || !dt.is_finite()
            || dt <= 0.0
            || !(now + dt).is_finite()
            || !consumer_replicas.is_finite()
            || consumer_replicas < 0.0
            || capacity_per_group_class.len() != self.cursors.len()
            || capacity_per_group_class
                .iter()
                .any(|v| !v.is_finite() || *v < 0.0)
            || self
                .histories
                .iter()
                .any(|history| history.incoming_at.is_some_and(|at| (at - now).abs() > EPS))
        {
            return Err(SimError::Invalid("invalid log tick".into()));
        }
        let end = now + dt;
        let owners = consumer_replicas.min(self.partitions);
        let scale = if consumer_replicas > 0.0 {
            owners / consumer_replicas
        } else {
            0.0
        };
        let classes = self.histories.len();
        for (class, history) in self.histories.iter_mut().enumerate() {
            let from = history.position;
            history.position += history.incoming;
            history.push(Span {
                from,
                to: history.position,
                start: now,
                end,
                error: 0.0,
            });
            history.incoming = 0.0;
            history.incoming_at = None;
            history.expire(end - self.retention_s);
            let mut effect = LogClassEffects {
                lost: self.loss_pending[class],
                stored_bytes: (history.position - history.retained_from) * history.bytes_per_event,
                ..Default::default()
            };
            self.loss_pending[class] = 0.0;
            for group in 0..self.groups {
                let index = group * classes + class;
                let cursor = &mut self.cursors[index];
                if *cursor < history.retained_from {
                    effect.lost += history.retained_from - *cursor;
                    *cursor = history.retained_from;
                }
                let capacity = if available {
                    capacity_per_group_class[index] * scale
                } else {
                    0.0
                };
                let count = (history.position - *cursor).max(0.0).min(capacity * dt);
                *cursor += count;
                self.group_completed[index] = count;
                effect.completed += count;
                if !self.keyed && owners > 1.0 && count > 0.0 {
                    let duration = history.duration_s.max(owners / capacity.max(EPS));
                    let overlap = 1.0 - libm::exp(-(count / dt) * history.key_collision * duration);
                    // Independent owners can finish in either order. A single
                    // owner and keyed placement preserve source order.
                    effect.out_of_order += count * overlap * (1.0 - 1.0 / owners) * 0.5;
                }
                let pending = (history.position - *cursor).max(0.0);
                effect.pending += pending;
                if pending > EPS {
                    effect.oldest_age_s = effect.oldest_age_s.max(end - history.oldest_at(*cursor));
                }
            }
            self.effects[class] = effect;
        }
        self.now = end;
        Ok(&self.effects)
    }
    pub fn effects(&self) -> &[LogClassEffects] {
        &self.effects
    }
    pub fn groups(&self) -> usize {
        self.groups
    }
    pub fn group_position(&self, group: usize, class: usize) -> Option<f64> {
        if group >= self.groups || class >= self.histories.len() {
            return None;
        }
        self.cursors
            .get(group * self.histories.len() + class)
            .copied()
    }
    /// Delivered events in the latest tick. Expired lost work is excluded.
    pub fn group_completed(&self, group: usize, class: usize) -> Option<f64> {
        if group >= self.groups || class >= self.histories.len() {
            return None;
        }
        self.group_completed
            .get(group * self.histories.len() + class)
            .copied()
    }
    pub fn source_position(&self, class: usize) -> Option<f64> {
        self.histories.get(class).map(|h| h.position + h.incoming)
    }
    pub fn retention_valid(&self) -> bool {
        self.retention_valid
    }
    pub fn stored_bytes(&self) -> f64 {
        self.histories
            .iter()
            .map(|h| (h.position + h.incoming - h.retained_from) * h.bytes_per_event)
            .sum()
    }
    pub fn max_time_error_s(&self) -> f64 {
        self.histories
            .iter()
            .flat_map(|h| &h.spans)
            .map(|s| s.error)
            .fold(0.0, f64::max)
    }
    /// Upper bound for retained bytes whose source time can straddle expiry.
    pub fn retention_error_bytes(&self) -> f64 {
        let cutoff = self.now - self.retention_s;
        self.histories
            .iter()
            .map(|h| {
                h.spans
                    .iter()
                    .filter(|s| {
                        s.error > 0.0 && cutoff >= s.start - s.error && cutoff <= s.end + s.error
                    })
                    .map(|s| s.count() * h.bytes_per_event)
                    .sum::<f64>()
            })
            .sum()
    }
    pub fn request_replay(
        &mut self,
        group: usize,
        class: usize,
        from_position: f64,
    ) -> Result<bool, SimError> {
        if group >= self.groups
            || class >= self.histories.len()
            || !from_position.is_finite()
            || from_position < 0.0
        {
            return Err(SimError::Invalid("invalid log replay position".into()));
        }
        let history = &self.histories[class];
        if from_position > history.position + EPS {
            return Err(SimError::Invalid(
                "log replay starts after its source".into(),
            ));
        }
        let available = from_position >= history.retained_from - EPS;
        if !available {
            self.loss_pending[class] += history.retained_from - from_position;
        }
        self.cursors[group * self.histories.len() + class] =
            from_position.max(history.retained_from);
        Ok(available)
    }
}

// Exact finite sums through 4096 ranks; the remaining decreasing tail uses
// Euler-Maclaurin through its first derivative. This computes expected pair
// collision probability, not an individual-key trace.
fn harmonic(n: f64, power: f64) -> f64 {
    if power == 0.0 {
        return n;
    }
    let m = n.min(4096.0) as u32;
    let mut sum = (1..=m)
        .map(|rank| libm::pow(rank as f64, -power))
        .sum::<f64>();
    let m = m as f64;
    if n > m {
        sum += if (power - 1.0).abs() < 1e-12 {
            libm::log(n / m)
        } else {
            (libm::pow(n, 1.0 - power) - libm::pow(m, 1.0 - power)) / (1.0 - power)
        };
        sum += (libm::pow(n, -power) - libm::pow(m, -power)) / 2.0;
        sum += power / 12.0 * (libm::pow(m, -power - 1.0) - libm::pow(n, -power - 1.0));
    }
    sum
}
fn collision(keys: u64, zipf: f64) -> f64 {
    let n = keys.max(1) as f64;
    (harmonic(n, zipf * 2.0) / libm::pow(harmonic(n, zipf), 2.0)).clamp(1.0 / n, 1.0)
}

#[cfg(test)]
mod clone_storage_tests {
    use super::*;
    #[test]
    fn empty_short_and_wrapped_history_clones_keep_the_full_exact_reserve() {
        for count in [0, 3, SPANS] {
            let mut history = History {
                spans: VecDeque::with_capacity(SPANS),
                position: 65.0,
                retained_from: -0.0,
                incoming: 1.0 / 3.0,
                incoming_at: Some(13.7),
                bytes_per_event: 128.0,
                key_collision: 0.17,
                duration_s: 0.3,
            };
            for index in 0..SPANS {
                history.spans.push_back(Span {
                    from: index as f64,
                    to: index as f64 + 1.0,
                    start: index as f64 / 7.0,
                    end: (index + 1) as f64 / 7.0,
                    error: -0.0,
                });
            }
            for _ in 0..13 {
                let first = history.spans.pop_front().unwrap();
                history.spans.push_back(first);
            }
            history.spans.truncate(count);
            let copy = history.clone();
            assert!(copy.spans.capacity() >= SPANS);
            assert_eq!(copy.spans.len(), history.spans.len());
            for (a, b) in copy.spans.iter().zip(&history.spans) {
                for (a, b) in [a.from, a.to, a.start, a.end, a.error]
                    .iter()
                    .zip([b.from, b.to, b.start, b.end, b.error])
                {
                    assert_eq!(a.to_bits(), b.to_bits());
                }
            }
            for (a, b) in [
                copy.position,
                copy.retained_from,
                copy.incoming,
                copy.incoming_at.unwrap(),
                copy.bytes_per_event,
                copy.key_collision,
                copy.duration_s,
            ]
            .iter()
            .zip([
                history.position,
                history.retained_from,
                history.incoming,
                history.incoming_at.unwrap(),
                history.bytes_per_event,
                history.key_collision,
                history.duration_s,
            ]) {
                assert_eq!(a.to_bits(), b.to_bits());
            }
            history.spans.clear();
            assert_eq!(copy.spans.len(), count);
        }
    }
}
