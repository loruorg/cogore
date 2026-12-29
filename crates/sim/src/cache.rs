//! Bounded cache state for the fluid engine.
//!
//! Rates are operations/second. Time inputs are seconds. Correctness fields are
//! operation counts for the current tick; wait and age fields are milliseconds.
//! Warm start uses the existing steady-state estimate. Expiry then uses bounded
//! age cohorts. A hot key has its own expiry and in-flight fill, so coalescing
//! changes origin work without turning waiting reads into immediate cache hits.

use cogore_content::{Part, TrafficClass};

#[cfg(feature = "replay-state")]
#[path = "replay_state/cache.rs"]
mod replay_state;

use crate::{
    SimError,
    board_check::{flag, number, text},
    replication::DelayLine,
};

const COHORTS: usize = 128;
const PHASES: f64 = 64.0;
const PENDING_BATCHES: usize = 64;

#[derive(Clone, Debug, Default, PartialEq)]
pub struct CacheClassEffects {
    pub hit_ratio: f64,
    pub filtered_reads: f64,
    pub forward_reads: f64,
    pub forward_writes: f64,
    pub background_reads: f64,
    pub waiting_reads: f64,
    pub wait_ms: f64,
    pub stale_reads: f64,
    pub stale_age_ms: f64,
    pub pending_writes: f64,
    pub lost_writes: f64,
}

#[derive(Clone, Copy, Debug, Default)]
struct Cohort {
    mass: f64,
    fresh: f64,
    inserted: f64,
    expires: f64,
    stale_since: Option<f64>,
}

#[derive(Clone, Debug)]
struct ClassState {
    keys: f64,
    alpha: f64,
    entry_bytes: f64,
    missing_ratio: f64,
    capacity_hit: f64,
    cohorts: [Cohort; COHORTS],
    hot_share: f64,
    hot_cached: bool,
    hot_fresh: bool,
    hot_stale_since: Option<f64>,
    hot_inserted: f64,
    hot_expires: f64,
    hot_fill: Option<f64>,
    dirty: DelayLine,
    fills: DelayLine,
    lost: f64,
}

#[derive(Clone, Debug)]
pub struct CacheState {
    classes: Vec<ClassState>,
    effects: Vec<CacheClassEffects>,
    allocation: Vec<f64>,
    frequency_order: Vec<usize>,
    capacity_bytes: f64,
    least_frequent: bool,
    negative_caching: bool,
    bloom_false_positive: Option<f64>,
    filter_memory_mb: f64,
    fill_locations: f64,
    ttl: f64,
    stale_window: f64,
    coalescing: bool,
    early_refresh: bool,
    invalidate_on_write: bool,
    write_policy: WritePolicy,
    available: bool,
    origin_available: bool,
    fill_seconds: f64,
    clock_offset: f64,
    last_end: f64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum WritePolicy {
    Aside,
    Through,
    Back,
}

impl CacheState {
    pub fn new(part: &Part, traffic: &[TrafficClass]) -> Result<Self, SimError> {
        if !(part.part_type.starts_with("cache.") || part.part_type == "edge.cdn") {
            return Err(SimError::Invalid(
                "Cache state needs a cache or CDN part".into(),
            ));
        }
        let ttl = number(&part.props, "ttlS", 60.0);
        let mut classes = Vec::with_capacity(traffic.len());
        for class in traffic {
            let variants = if flag(&part.props, "normalizeKeys", false) {
                class
                    .keys
                    .as_ref()
                    .map_or(1.0, |keys| keys.variants_per_key as f64)
            } else if let (true, Some(labels)) = (part.part_type == "cache.semantic", &class.labels)
            {
                // A labeled class: a lower similarity threshold serves more
                // phrasings from one entry (and returns more wrong answers).
                let raw = class
                    .keys
                    .as_ref()
                    .map_or(1.0, |keys| keys.variants_per_key as f64);
                1.0 + (raw - 1.0) * crate::quality::semantic_merge(&part.props, labels)
            } else {
                1.0
            };
            let keys = (class
                .keys
                .as_ref()
                .map_or(10_000.0, |keys| keys.count as f64)
                / variants)
                .max(1.0);
            let alpha = class.keys.as_ref().map_or(1.0, |keys| keys.zipf).max(0.0);
            let entry_bytes =
                (class.resp_bytes as f64 + number(&part.props, "keyOverheadBytes", 60.0)).max(1.0);
            let entries = (number(&part.props, "sizeGb", 1.0) * 1e9 / entry_bytes).min(keys);
            let capacity_hit = if entries <= 0.0 {
                0.0
            } else {
                (harmonic(entries, alpha) / harmonic(keys, alpha)).clamp(0.0, 1.0)
            };
            let warm = if variants == 1.0 {
                crate::model::cache_hit(part, class)
            } else {
                let reuse = class.rate.base * class.read_ratio * ttl;
                let invalidation = if flag(&part.props, "invalidateOnWrite", false) {
                    class.read_ratio
                } else {
                    1.0
                };
                (capacity_hit * reuse / (keys + reuse).max(1.0) * invalidation)
                    .clamp(0.0, 0.999_999)
            };
            let mut cohorts = [Cohort::default(); COHORTS];
            for (index, cohort) in cohorts.iter_mut().take(PHASES as usize).enumerate() {
                let expires = ttl * (index + 1) as f64 / PHASES;
                *cohort = Cohort {
                    mass: warm / PHASES,
                    fresh: warm / PHASES,
                    inserted: expires - ttl,
                    expires,
                    stale_since: None,
                };
            }
            classes.push(ClassState {
                keys,
                alpha,
                entry_bytes,
                missing_ratio: class.keys.as_ref().map_or(0.0, |keys| keys.missing_ratio),
                capacity_hit,
                cohorts,
                hot_share: 0.0,
                hot_cached: warm > 0.0,
                hot_fresh: true,
                hot_stale_since: None,
                hot_inserted: -ttl / 2.0,
                hot_expires: ttl / 2.0,
                hot_fill: None,
                dirty: DelayLine::with_capacity(PENDING_BATCHES),
                fills: DelayLine::with_capacity(PENDING_BATCHES),
                lost: 0.0,
            });
        }
        let bloom_bits = number(&part.props, "bloomBitsPerItem", 10.0);
        let bloom = flag(&part.props, "bloomFilter", false);
        let filter_memory_mb = if bloom {
            classes
                .iter()
                .map(|class| class.keys * bloom_bits / 8e6)
                .sum()
        } else {
            0.0
        };
        Ok(Self {
            effects: vec![CacheClassEffects::default(); classes.len()],
            allocation: vec![0.0; classes.len()],
            frequency_order: (0..classes.len()).collect(),
            capacity_bytes: number(&part.props, "sizeGb", 1.0) * 1e9,
            least_frequent: text(&part.props, "eviction", "lru") == "lfu",
            negative_caching: flag(&part.props, "negativeCaching", false),
            bloom_false_positive: bloom
                .then(|| libm::exp(-bloom_bits * std::f64::consts::LN_2.powi(2))),
            filter_memory_mb,
            fill_locations: if part.part_type == "edge.cdn"
                && !flag(&part.props, "originShield", false)
            {
                number(&part.props, "edgeLocations", 1.0)
            } else {
                1.0
            },
            classes,
            ttl,
            stale_window: number(&part.props, "staleWhileRevalidateS", 0.0),
            coalescing: flag(&part.props, "coalescing", false)
                || flag(&part.props, "originShield", false),
            early_refresh: flag(&part.props, "earlyRefresh", false),
            invalidate_on_write: flag(&part.props, "invalidateOnWrite", false),
            write_policy: match text(&part.props, "writePolicy", "aside") {
                "through" => WritePolicy::Through,
                "back" => WritePolicy::Back,
                _ => WritePolicy::Aside,
            },
            available: true,
            origin_available: true,
            fill_seconds: 0.001,
            clock_offset: 0.0,
            last_end: 0.0,
        })
    }

    pub fn set_origin(&mut self, available: bool, fill_seconds: f64) -> Result<(), SimError> {
        if !fill_seconds.is_finite() || !(0.0..=86_400.0).contains(&fill_seconds) {
            return Err(SimError::Invalid(
                "Cache fill delay must be finite seconds in 0..86400".into(),
            ));
        }
        if !available {
            for class in &mut self.classes {
                class.hot_fill = None;
                class.fills.clear();
            }
        }
        self.origin_available = available;
        self.fill_seconds = fill_seconds;
        Ok(())
    }

    pub fn filter_memory_mb(&self) -> f64 {
        self.filter_memory_mb
    }

    fn allocate(&mut self, reads: &[f64], writes: &[f64]) {
        let total: f64 = self
            .classes
            .iter()
            .enumerate()
            .map(|(index, class)| (reads[index] + writes[index]) * class.entry_bytes)
            .sum();
        if total <= 0.0 {
            return;
        }
        if self.least_frequent {
            self.frequency_order.sort_unstable_by(|a, b| {
                let density =
                    |index: usize| (reads[index] + writes[index]) / self.classes[index].keys;
                density(*b).total_cmp(&density(*a)).then(a.cmp(b))
            });
            let mut free = self.capacity_bytes;
            self.allocation.fill(0.0);
            for index in &self.frequency_order {
                if reads[*index] + writes[*index] == 0.0 {
                    continue;
                }
                let class = &self.classes[*index];
                let bytes = (class.keys * class.entry_bytes).min(free);
                self.allocation[*index] = bytes;
                free -= bytes;
            }
        } else {
            for (index, class) in self.classes.iter().enumerate() {
                self.allocation[index] =
                    self.capacity_bytes * (reads[index] + writes[index]) * class.entry_bytes
                        / total;
            }
        }
        for (index, class) in self.classes.iter_mut().enumerate() {
            let entries = (self.allocation[index] / class.entry_bytes).min(class.keys);
            class.capacity_hit = if entries <= 0.0 {
                0.0
            } else {
                (harmonic(entries, class.alpha) / harmonic(class.keys, class.alpha)).clamp(0.0, 1.0)
            };
            let resident: f64 =
                class.cohorts.iter().map(|cohort| cohort.mass).sum::<f64>() + class.fills.pending();
            if resident > class.capacity_hit {
                let scale = class.capacity_hit / resident;
                for cohort in &mut class.cohorts {
                    cohort.mass *= scale;
                    cohort.fresh *= scale;
                }
                class.fills.scale(scale);
            }
        }
    }

    pub fn tick(
        &mut self,
        now: f64,
        dt: f64,
        reads: &[f64],
        writes: &[f64],
    ) -> Result<&[CacheClassEffects], SimError> {
        validate_tick(now, dt, self.last_end, reads, writes, self.classes.len())?;
        self.last_end = now + dt;
        self.allocate(reads, writes);
        let local = now + self.clock_offset;
        for (index, state) in self.classes.iter_mut().enumerate() {
            let effect = &mut self.effects[index];
            *effect = CacheClassEffects::default();
            effect.lost_writes = std::mem::take(&mut state.lost);
            if !self.available {
                effect.forward_reads = reads[index];
                effect.forward_writes = writes[index];
                continue;
            }
            let writes_per_key = writes[index] / state.keys;
            let unchanged = libm::exp(-writes_per_key * dt);
            if self.invalidate_on_write {
                state.fills.scale(unchanged);
            }
            if self.origin_available {
                let filled = state.fills.release(now - self.fill_seconds);
                if filled > 0.0 {
                    add_cohort(state, filled, local, self.ttl);
                }
            }
            for cohort in &mut state.cohorts {
                if cohort.expires <= local
                    && (self.origin_available || cohort.expires + self.stale_window <= local)
                {
                    *cohort = Cohort::default();
                } else if self.invalidate_on_write {
                    cohort.mass *= unchanged;
                    cohort.fresh *= unchanged;
                } else if self.write_policy == WritePolicy::Aside {
                    if unchanged < 1.0 && cohort.mass > 0.0 {
                        cohort.stale_since.get_or_insert(now);
                    }
                    cohort.fresh *= unchanged;
                } else {
                    cohort.fresh += (cohort.mass - cohort.fresh) * (1.0 - unchanged);
                    if cohort.fresh + 1e-12 >= cohort.mass {
                        cohort.stale_since = None;
                    }
                }
            }
            let mass: f64 = state.cohorts.iter().map(|cohort| cohort.mass).sum();
            let fresh: f64 = state.cohorts.iter().map(|cohort| cohort.fresh).sum();
            let missing = reads[index] * state.missing_ratio;
            effect.filtered_reads = self
                .bloom_false_positive
                .map_or(0.0, |rate| missing * (1.0 - rate));
            let bypass_missing = if self.negative_caching {
                0.0
            } else {
                missing - effect.filtered_reads
            };
            effect.forward_reads = bypass_missing;
            let eligible = reads[index] - effect.filtered_reads - bypass_missing;
            let bulk_reads = eligible * (1.0 - state.hot_share);
            let hot_reads = eligible * state.hot_share;
            let bulk_hit = bulk_reads * mass.clamp(0.0, 1.0);
            let bulk_misses = bulk_reads - bulk_hit;
            let positive_share = if eligible > 0.0 {
                (reads[index] - missing) / eligible
            } else {
                0.0
            };
            effect.stale_reads = bulk_reads * positive_share * (mass - fresh).max(0.0) * dt;
            for cohort in &state.cohorts {
                if cohort.mass > 0.0
                    && (cohort.fresh < cohort.mass || cohort.expires <= local)
                    && bulk_reads > 0.0
                {
                    effect.stale_age_ms = effect.stale_age_ms.max(if cohort.expires <= local {
                        (local - cohort.inserted).max(0.0) * 1000.0
                    } else {
                        cohort
                            .stale_since
                            .map_or(0.0, |time| (now - time).max(0.0) * 1000.0)
                    });
                }
            }
            let bulk_forward = if self.coalescing && self.fill_seconds > 0.0 {
                state.keys / self.fill_seconds
                    * -libm::expm1(-bulk_misses * self.fill_seconds / state.keys)
            } else {
                bulk_misses
            };
            effect.forward_reads += bulk_forward;
            effect.waiting_reads += (bulk_misses - bulk_forward).max(0.0);
            if self.origin_available && self.ttl > 0.0 {
                let available = (state.capacity_hit - mass - state.fills.pending()).max(0.0);
                let fill = available * -libm::expm1(-bulk_reads / state.keys * dt);
                let write_fill = if self.write_policy == WritePolicy::Aside {
                    0.0
                } else {
                    (available - fill).max(0.0) * (1.0 - unchanged)
                };
                state.fills.push(now, now + dt, (fill + write_fill) / dt);
            }
            if self.origin_available && state.hot_fill.is_some_and(|due| due <= now + 1e-9) {
                state.hot_cached = true;
                state.hot_fresh = true;
                state.hot_stale_since = None;
                state.hot_inserted = local;
                state.hot_expires = local + self.ttl;
                state.hot_fill = None;
            }
            if writes[index] > 0.0 && state.hot_share > 0.0 {
                if self.invalidate_on_write {
                    state.hot_cached = false;
                    state.hot_fill = None;
                }
                state.hot_fresh = self.write_policy != WritePolicy::Aside;
                if state.hot_fresh {
                    state.hot_stale_since = None;
                } else {
                    state.hot_stale_since.get_or_insert(now);
                }
            }
            let hot_valid = self.ttl > 0.0 && state.hot_cached && state.hot_expires > local;
            let stale_valid = state.hot_cached
                && !hot_valid
                && !self.origin_available
                && state.hot_expires + self.stale_window > local;
            let hot_hit = if hot_valid || stale_valid {
                hot_reads
            } else {
                0.0
            };
            if hot_hit > 0.0 && (!state.hot_fresh || stale_valid) {
                if !state.hot_fresh {
                    effect.stale_reads += hot_hit * positive_share * dt;
                }
                effect.stale_age_ms = effect.stale_age_ms.max(if stale_valid {
                    (local - state.hot_inserted).max(0.0) * 1000.0
                } else {
                    state
                        .hot_stale_since
                        .map_or(0.0, |time| (now - time).max(0.0) * 1000.0)
                });
            }
            let refresh = self.early_refresh
                && hot_valid
                && state.hot_expires - local <= self.fill_seconds.max(dt) * 2.0;
            if hot_reads > 0.0 && (!hot_valid && !stale_valid || refresh) {
                let new_fill = state.hot_fill.is_none() && self.origin_available && self.ttl > 0.0;
                if new_fill {
                    state.hot_fill = Some(now + self.fill_seconds.max(1e-9));
                }
                if refresh {
                    if new_fill {
                        effect.background_reads += self.fill_locations / dt;
                    }
                } else {
                    let forwarded = if self.coalescing && state.hot_fill.is_some() {
                        if new_fill {
                            hot_reads.min(self.fill_locations / dt)
                        } else {
                            0.0
                        }
                    } else {
                        hot_reads
                    };
                    effect.forward_reads += forwarded;
                    effect.waiting_reads += (hot_reads - forwarded).max(0.0);
                    if let Some(due) = state.hot_fill {
                        effect.wait_ms = effect.wait_ms.max((due - now).max(0.0) * 1000.0);
                    }
                }
            }
            effect.hit_ratio = if reads[index] > 0.0 {
                ((bulk_hit + hot_hit) / reads[index]).clamp(0.0, 1.0)
            } else {
                0.0
            };
            if effect.waiting_reads > 0.0 {
                effect.wait_ms = effect.wait_ms.max(self.fill_seconds * 500.0);
            }
            match self.write_policy {
                WritePolicy::Back => {
                    state.dirty.push(now, now + dt, writes[index]);
                    if self.origin_available {
                        effect.forward_writes =
                            state.dirty.release(now + dt - self.fill_seconds) / dt;
                    }
                }
                _ => effect.forward_writes = writes[index],
            }
            effect.pending_writes = state.dirty.pending();
        }
        Ok(&self.effects)
    }

    pub fn invalidate(&mut self, class: usize, fraction: f64) -> Result<(), SimError> {
        if !fraction.is_finite() || !(0.0..=1.0).contains(&fraction) {
            return Err(SimError::Invalid(
                "Invalid cache invalidation fraction".into(),
            ));
        }
        let state = self
            .classes
            .get_mut(class)
            .ok_or_else(|| SimError::Invalid("Unknown cache class".into()))?;
        for cohort in &mut state.cohorts {
            cohort.mass *= 1.0 - fraction;
            cohort.fresh *= 1.0 - fraction;
        }
        // An old in-flight read cannot restore an invalidated generation.
        state.fills.scale(1.0 - fraction);
        if fraction > 0.0 {
            state.hot_cached = false;
            state.hot_fill = None;
        }
        Ok(())
    }
    /// Observe source writes that did not pass through this cache.
    pub fn observe_origin_writes(&mut self, class: usize, count: f64) -> Result<(), SimError> {
        if !count.is_finite() || count < 0.0 {
            return Err(SimError::Invalid(
                "Source write count must be finite and nonnegative".into(),
            ));
        }
        let state = self
            .classes
            .get_mut(class)
            .ok_or_else(|| SimError::Invalid("Unknown cache class".into()))?;
        let unchanged = libm::exp(-count / state.keys);
        for cohort in &mut state.cohorts {
            cohort.fresh *= unchanged;
            if count > 0.0 && cohort.mass > 0.0 {
                cohort.stale_since.get_or_insert(self.last_end);
            }
        }
        if count > 0.0 {
            state.hot_fresh = false;
            state.hot_stale_since.get_or_insert(self.last_end);
        }
        Ok(())
    }
    /// Remove changed keys when the corresponding control message arrives.
    pub fn invalidate_keys(&mut self, class: usize, count: f64) -> Result<(), SimError> {
        if !count.is_finite() || count < 0.0 {
            return Err(SimError::Invalid(
                "Invalidation count must be finite and nonnegative".into(),
            ));
        }
        let state = self
            .classes
            .get_mut(class)
            .ok_or_else(|| SimError::Invalid("Unknown cache class".into()))?;
        let fraction = -libm::expm1(-count / state.keys);
        for cohort in &mut state.cohorts {
            let remove = cohort.mass * fraction;
            let stale = (cohort.mass - cohort.fresh).max(0.0);
            cohort.mass -= remove;
            cohort.fresh = (cohort.fresh - (remove - stale).max(0.0))
                .min(cohort.mass)
                .max(0.0);
            if cohort.fresh + 1e-12 >= cohort.mass {
                cohort.stale_since = None;
            }
        }
        state.fills.scale(1.0 - fraction);
        if count > 0.0 {
            state.hot_cached = false;
            state.hot_fill = None;
        }
        Ok(())
    }
    pub fn hot_key(&mut self, class: usize, share: f64) -> Result<(), SimError> {
        if !share.is_finite() || !(0.0..=1.0).contains(&share) {
            return Err(SimError::Invalid("Invalid hot-key share".into()));
        }
        self.classes
            .get_mut(class)
            .ok_or_else(|| SimError::Invalid("Unknown cache class".into()))?
            .hot_share = share;
        Ok(())
    }
    pub fn expire(&mut self, class: usize) -> Result<(), SimError> {
        self.invalidate(class, 1.0)
    }
    pub fn fail(&mut self) {
        self.available = false;
        for state in &mut self.classes {
            state.lost += state.dirty.clear();
            state.cohorts.fill(Cohort::default());
            state.fills.clear();
            state.hot_cached = false;
            state.hot_fill = None;
        }
    }
    pub fn recover(&mut self) {
        self.available = true;
    }
    pub fn clock_skew(&mut self, milliseconds: f64) -> Result<(), SimError> {
        if !milliseconds.is_finite() || milliseconds.abs() > 86_400_000.0 {
            return Err(SimError::Invalid("Invalid cache clock offset".into()));
        }
        self.clock_offset = milliseconds / 1000.0;
        Ok(())
    }
}

fn add_cohort(state: &mut ClassState, added: f64, local: f64, ttl: f64) {
    if ttl <= 0.0 {
        return;
    }
    let width = (ttl / PHASES).max(1e-9);
    let expires = libm::ceil((local + ttl) / width) * width;
    let slot = state
        .cohorts
        .iter()
        .position(|cohort| cohort.mass == 0.0 || (cohort.expires - expires).abs() < 1e-9)
        .unwrap_or_else(|| {
            state
                .cohorts
                .iter()
                .enumerate()
                .min_by(|a, b| a.1.expires.total_cmp(&b.1.expires))
                .unwrap()
                .0
        });
    let cohort = &mut state.cohorts[slot];
    if (cohort.expires - expires).abs() >= 1e-9 {
        *cohort = Cohort::default();
    }
    cohort.mass += added;
    cohort.fresh += added;
    cohort.inserted = local;
    cohort.expires = expires;
}

fn harmonic(n: f64, alpha: f64) -> f64 {
    if (alpha - 1.0).abs() < 1e-9 {
        1.0 + libm::log(n.max(1.0))
    } else {
        1.0 + (libm::pow(n.max(1.0), 1.0 - alpha) - 1.0) / (1.0 - alpha)
    }
}

pub(crate) fn validate_tick(
    now: f64,
    dt: f64,
    last_end: f64,
    reads: &[f64],
    writes: &[f64],
    count: usize,
) -> Result<(), SimError> {
    if !now.is_finite()
        || !dt.is_finite()
        || now < 0.0
        || dt <= 0.0
        || dt > 86400.0
        || now + 1e-7 < last_end
        || reads.len() != count
        || writes.len() != count
        || reads
            .iter()
            .chain(writes)
            .any(|value| !value.is_finite() || *value < 0.0)
    {
        return Err(SimError::Invalid("State tick needs monotonic time, positive duration, and finite nonnegative rates for each class".into()));
    }
    Ok(())
}
