//! Bounded message cohorts. Each range names real accepted jobs. A physical
//! redelivery keeps its range, so repeated work and repeated effects differ.
//! The adapter supplies a physical dispatch budget and end-to-end outcome.
use crate::{SimError, rng::Stream};

#[path = "queue_flight_cache.rs"]
mod flight_cache;
#[path = "queue_flight_index.rs"]
mod flight_index;
#[cfg(feature = "replay-state")]
#[path = "replay_state/queue.rs"]
mod replay_state;
use std::sync::{Arc, Mutex};
const BATCHES: usize = 64;
const RANGES: usize = 1024;
const LOCAL_RANGES: usize = 64;
const MAX_FLIGHTS: usize = 65_536;
const NO_SLOT: u32 = u32::MAX;
const EPS: f64 = 1e-8;
type RangeBuffer = Vec<(f64, f64)>;

#[derive(Debug)]
struct SharedBuffers {
    ranges: Vec<RangeBuffer>,
}

/// One graph owns this bounded flight arena. Queue lists share free slots,
/// but each live flight has one owner and retains its exact insertion order.
#[derive(Debug)]
struct FlightArena {
    slots: Box<[FlightSlot]>,
    free: u32,
    used: usize,
    peak: usize,
}
#[derive(Clone, Copy, Debug, Default, PartialEq)]
struct FlightSlot {
    flight: Flight,
    next: u32,
    previous: u32,
    index: flight_index::Node,
}
impl flight_index::Slot for FlightSlot {
    fn node(&self) -> &flight_index::Node {
        &self.index
    }
    fn node_mut(&mut self) -> &mut flight_index::Node {
        &mut self.index
    }
    fn keys(&self) -> flight_index::Keys {
        flight_index::Keys {
            finish: self.flight.finish,
            lease: (!self.flight.redelivered
                && self.flight.visible_until < self.flight.finish - EPS)
                .then_some(self.flight.visible_until),
        }
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct FlightUsage {
    pub capacity: usize,
    pub used: usize,
    pub peak: usize,
    /// Heap bytes for the exact slot array and its shared mutex/Arc header.
    /// Queue headers, range storage, and platform lock allocations are not
    /// included. Full-host allocation tests count those separately.
    pub allocated_bytes: usize,
}

/// Large exact range buffers and exact flight slots are shared across an
/// engine. Neither reserve grows in a tick. Separate locks let completion
/// release a flight before it writes a terminal range.
#[derive(Clone, Debug)]
pub(crate) struct RangePool {
    ranges: Arc<Mutex<SharedBuffers>>,
    flights: Arc<Mutex<FlightArena>>,
    range_buffers: usize,
}
impl RangePool {
    pub(crate) fn new(queues: usize) -> Self {
        let slots = if queues == 0 {
            0
        } else {
            queues.saturating_mul(40).clamp(4096, MAX_FLIGHTS)
        };
        Self::with_flight_capacity(queues, slots).expect("bounded graph flight capacity")
    }
    pub(crate) fn with_flight_capacity(queues: usize, slots: usize) -> Result<Self, SimError> {
        if slots > MAX_FLIGHTS {
            return Err(SimError::Invalid(
                "Queue flight capacity exceeds its bound".into(),
            ));
        }
        let count = queues.saturating_mul(2).clamp(8, 128);
        Ok(Self::with_capacities(count, slots))
    }
    fn with_capacities(range_buffers: usize, slots: usize) -> Self {
        let pool = Self {
            ranges: Arc::new(Mutex::new(SharedBuffers {
                ranges: (0..range_buffers)
                    .map(|_| Vec::with_capacity(RANGES))
                    .collect(),
            })),
            flights: Arc::new(Mutex::new(FlightArena {
                slots: (0..slots)
                    .map(|index| FlightSlot {
                        flight: Flight::default(),
                        next: if index + 1 < slots {
                            index as u32 + 1
                        } else {
                            NO_SLOT
                        },
                        previous: NO_SLOT,
                        index: flight_index::Node::default(),
                    })
                    .collect(),
                free: if slots == 0 { NO_SLOT } else { 0 },
                used: 0,
                peak: 0,
            })),
            range_buffers,
        };
        // Some native targets allocate lock storage on the first lock. Pay
        // that cost at construction, before a tick can spill a range.
        drop(pool.ranges.lock().expect("range pool lock"));
        drop(pool.flights.lock().expect("flight arena lock"));
        pool
    }
    fn empty_copy(&self) -> Self {
        Self::with_capacities(self.range_buffers, self.flight_usage().capacity)
    }
    pub(crate) fn flight_usage(&self) -> FlightUsage {
        let arena = self.flights.lock().expect("flight arena lock");
        FlightUsage {
            capacity: arena.slots.len(),
            used: arena.used,
            peak: arena.peak,
            allocated_bytes: arena.slots.len() * std::mem::size_of::<FlightSlot>()
                + std::mem::size_of::<Mutex<FlightArena>>()
                + 2 * std::mem::size_of::<usize>(),
        }
    }
    fn take(&self) -> Result<Vec<(f64, f64)>, SimError> {
        self.ranges
            .lock()
            .expect("range pool lock")
            .ranges
            .pop()
            .ok_or_else(|| SimError::Unsupported("Queue exact-range memory reserve is full".into()))
    }
    fn give(&self, mut buffer: Vec<(f64, f64)>) {
        buffer.clear();
        let mut pool = self.ranges.lock().expect("range pool lock");
        if pool.ranges.len() < pool.ranges.capacity() {
            pool.ranges.push(buffer);
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct Policy {
    pub capacity: f64,
    pub durable: bool,
    pub delayed: bool,
    pub max_deliveries: u32,
    pub visibility_s: f64,
    pub heartbeats: bool,
    pub backoff_s: f64,
    pub max_backoff_s: f64,
    pub jitter: f64,
    pub dead_letters: bool,
    pub idempotency: bool,
}
#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct Workload {
    pub duration_s: f64,
    pub delay_s: f64,
    pub poison_ratio: f64,
}
#[derive(Clone, Copy, Debug, Default, PartialEq)]
struct Batch {
    lo: f64,
    hi: f64,
    born: f64,
    due: f64,
    ready: f64,
    attempt: u32,
    poison: bool,
}
impl Batch {
    fn count(self) -> f64 {
        (self.hi - self.lo).max(0.0)
    }
}
#[derive(Clone, Copy, Debug, Default, PartialEq)]
struct Flight {
    batch: Batch,
    finish: f64,
    visible_until: f64,
    redelivered: bool,
    success: f64,
    ack_loss: f64,
}

/// Scratch for the same insertion-order folds used by queue dispatch.
/// This value lives only within one tick; it is not part of replay state.
struct FlightNumbers {
    leased: f64,
    active: f64,
    next: f64,
}
impl FlightNumbers {
    fn include_next(&mut self, flight: &Flight, at: f64, heartbeats: bool) {
        let time = if !flight.redelivered && !heartbeats {
            flight.finish.min(flight.visible_until)
        } else {
            flight.finish
        };
        if time > at + EPS {
            self.next = self.next.min(time);
        }
    }
}

/// Exact in-flight ranges use graph slots, without a local per-queue limit.
/// No time, job range, success fraction, or lease is merged or rounded.
#[derive(Debug)]
struct FlightBuffer {
    head: u32,
    tail: u32,
    count: usize,
    pool: RangePool,
    root: u32,
    cache: flight_cache::FlightCache,
    #[cfg(test)]
    index_enabled: bool,
}
impl FlightBuffer {
    fn new(pool: RangePool) -> Self {
        Self {
            head: NO_SLOT,
            tail: NO_SLOT,
            count: 0,
            pool,
            root: NO_SLOT,
            cache: flight_cache::FlightCache::default(),
            #[cfg(test)]
            index_enabled: true,
        }
    }
    fn push_exact(&mut self, flight: Flight) -> Result<(), SimError> {
        let mut arena = self.pool.flights.lock().expect("flight arena lock");
        let handle = arena.free;
        if handle == NO_SLOT {
            return Err(SimError::Unsupported(
                "Queue flight memory reserve is full".into(),
            ));
        }
        arena.free = arena.slots[handle as usize].next;
        arena.slots[handle as usize] = FlightSlot {
            flight,
            next: NO_SLOT,
            previous: self.tail,
            index: flight_index::Node::default(),
        };
        flight_index::append(&mut arena.slots, &mut self.root, handle, self.tail);
        if self.tail == NO_SLOT {
            self.head = handle;
        } else {
            arena.slots[self.tail as usize].next = handle;
        }
        self.tail = handle;
        self.count += 1;
        arena.used += 1;
        arena.peak = arena.peak.max(arena.used);
        self.cache.append(
            flight.batch.count(),
            flight.redelivered,
            flight.finish,
            flight.visible_until,
        );
        Ok(())
    }
    /// Copy each record under a short lock. The caller can then change range
    /// state, or this queue's list, without holding either shared pool lock.
    fn get(&self, handle: u32) -> (Flight, u32) {
        let arena = self.pool.flights.lock().expect("flight arena lock");
        let slot = arena.slots[handle as usize];
        (slot.flight, slot.next)
    }
    /// Search only. The lock ends before the caller removes a record or
    /// changes a range. Keep the old comparison, including its NaN behavior.
    fn next_finished(&self, mut handle: u32, now: f64) -> Option<(u32, Flight, u32)> {
        let arena = self.pool.flights.lock().expect("flight arena lock");
        #[cfg(test)]
        let index_enabled = self.index_enabled;
        #[cfg(not(test))]
        let index_enabled = true;
        if index_enabled && (now + EPS).is_finite() {
            let found = flight_index::find(
                &arena.slots,
                handle,
                now + EPS,
                flight_index::Search::Finish,
            )?;
            let slot = &arena.slots[found as usize];
            return Some((found, slot.flight, slot.next));
        }
        while handle != NO_SLOT {
            let slot = &arena.slots[handle as usize];
            if slot.flight.finish > now + EPS {
                handle = slot.next;
            } else {
                return Some((handle, slot.flight, slot.next));
            }
        }
        None
    }
    fn next_expired_lease(
        &self,
        mut handle: u32,
        now: f64,
        heartbeats: bool,
    ) -> Option<(u32, Flight, u32)> {
        if heartbeats {
            return None;
        }
        let arena = self.pool.flights.lock().expect("flight arena lock");
        #[cfg(test)]
        let index_enabled = self.index_enabled;
        #[cfg(not(test))]
        let index_enabled = true;
        if index_enabled && (now + EPS).is_finite() {
            let found =
                flight_index::find(&arena.slots, handle, now + EPS, flight_index::Search::Lease)?;
            let slot = &arena.slots[found as usize];
            return Some((found, slot.flight, slot.next));
        }
        while handle != NO_SLOT {
            let slot = &arena.slots[handle as usize];
            let flight = &slot.flight;
            if !flight.redelivered
                && flight.visible_until <= now + EPS
                && flight.visible_until < flight.finish - EPS
            {
                return Some((handle, *flight, slot.next));
            }
            handle = slot.next;
        }
        None
    }
    /// Hold the arena once for numeric reads only. No callback can mutate a
    /// queue or lock this arena again. Each sum keeps the original f64 Sum
    /// seed and linked-list order, including empty and signed-zero results.
    fn numbers(&mut self, at: f64, end: f64, heartbeats: bool) -> FlightNumbers {
        if let Some(values) = self.cache.lookup(at, end, heartbeats) {
            return FlightNumbers {
                leased: values.leased,
                active: values.active,
                next: values.next,
            };
        }
        let threshold = at + EPS;
        if !at.is_finite() || at < 0.0 || !end.is_finite() || end < 0.0 || !threshold.is_finite() {
            // Keep the old end seed and non-finite query behavior exactly.
            return self.numbers_uncached(at, end, heartbeats);
        }
        let mut result = FlightNumbers {
            leased: -0.0,
            active: -0.0,
            next: f64::INFINITY,
        };
        let mut counts_valid = true;
        {
            let arena = self.pool.flights.lock().expect("flight arena lock");
            let mut handle = self.head;
            while handle != NO_SLOT {
                let slot = &arena.slots[handle as usize];
                let flight = &slot.flight;
                let count = flight.batch.count();
                counts_valid &= count.is_finite() && count >= 0.0;
                if !flight.redelivered {
                    result.leased += count;
                }
                result.active += count;
                let time = if !flight.redelivered && !heartbeats {
                    flight.finish.min(flight.visible_until)
                } else {
                    flight.finish
                };
                if time > threshold {
                    result.next = result.next.min(time);
                }
                handle = slot.next;
            }
        }
        self.cache.install_rebuilt(
            at,
            heartbeats,
            flight_cache::FlightValues {
                leased: result.leased,
                active: result.active,
                next: result.next,
            },
            counts_valid,
        );
        // The cached candidate is independent of end. Every accepted leaf
        // time is positive for these supported bounds, so this final min
        // preserves the original finite end seed, including signed zero.
        result.next = end.min(result.next);
        result
    }
    fn numbers_uncached(&self, at: f64, end: f64, heartbeats: bool) -> FlightNumbers {
        let mut result = FlightNumbers {
            leased: -0.0,
            active: -0.0,
            next: end,
        };
        let arena = self.pool.flights.lock().expect("flight arena lock");
        let mut handle = self.head;
        while handle != NO_SLOT {
            let slot = &arena.slots[handle as usize];
            let count = slot.flight.batch.count();
            if !slot.flight.redelivered {
                result.leased += count;
            }
            result.active += count;
            result.include_next(&slot.flight, at, heartbeats);
            handle = slot.next;
        }
        result
    }
    fn mark_redelivered(&mut self, handle: u32) {
        let mut arena = self.pool.flights.lock().expect("flight arena lock");
        arena.slots[handle as usize].flight.redelivered = true;
        flight_index::changed(&mut arena.slots, handle);
        self.cache.invalidate_redelivery();
    }
    fn remove(&mut self, handle: u32) -> Flight {
        let mut arena = self.pool.flights.lock().expect("flight arena lock");
        let slot = arena.slots[handle as usize];
        flight_index::remove(&mut arena.slots, &mut self.root, handle);
        if slot.previous == NO_SLOT {
            self.head = slot.next;
        } else {
            arena.slots[slot.previous as usize].next = slot.next;
        }
        if slot.next == NO_SLOT {
            self.tail = slot.previous;
        } else {
            arena.slots[slot.next as usize].previous = slot.previous;
        }
        arena.slots[handle as usize].next = arena.free;
        arena.slots[handle as usize].previous = NO_SLOT;
        arena.free = handle;
        arena.used -= 1;
        self.count -= 1;
        self.cache.invalidate_remove();
        slot.flight
    }
    fn clear(&mut self) {
        let mut arena = self.pool.flights.lock().expect("flight arena lock");
        let mut handle = self.head;
        while handle != NO_SLOT {
            let next = arena.slots[handle as usize].next;
            arena.slots[handle as usize].next = arena.free;
            arena.slots[handle as usize].previous = NO_SLOT;
            arena.free = handle;
            handle = next;
        }
        arena.used -= self.count;
        self.head = NO_SLOT;
        self.tail = NO_SLOT;
        self.count = 0;
        self.root = NO_SLOT;
        self.cache.reset();
    }
    fn is_empty(&self) -> bool {
        self.count == 0
    }
    fn iter(&self) -> FlightIter<'_> {
        FlightIter {
            buffer: self,
            next: self.head,
        }
    }
    fn clone_into(&self, pool: &RangePool) -> Result<Self, SimError> {
        let mut result = Self::new(pool.clone());
        for flight in self.iter() {
            result.push_exact(flight)?;
        }
        Ok(result)
    }
}
struct FlightIter<'a> {
    buffer: &'a FlightBuffer,
    next: u32,
}
impl Iterator for FlightIter<'_> {
    type Item = Flight;
    fn next(&mut self) -> Option<Self::Item> {
        if self.next == NO_SLOT {
            return None;
        }
        let (flight, next) = self.buffer.get(self.next);
        self.next = next;
        Some(flight)
    }
}
impl Drop for FlightBuffer {
    fn drop(&mut self) {
        self.clear();
    }
}
#[derive(Debug)]
struct Ranges {
    floor: f64,
    items: Vec<(f64, f64)>,
    small: Option<Vec<(f64, f64)>>,
    pool: RangePool,
}
impl Clone for Ranges {
    fn clone(&self) -> Self {
        let mut result = Self::new(self.pool.clone());
        result.floor = self.floor;
        if self.items.len() > LOCAL_RANGES {
            let mut large = result
                .pool
                .take()
                .unwrap_or_else(|_| Vec::with_capacity(RANGES));
            std::mem::swap(&mut result.items, &mut large);
            result.small = Some(large);
        }
        result.items.extend_from_slice(&self.items);
        result
    }
}
impl Drop for Ranges {
    fn drop(&mut self) {
        if let Some(small) = self.small.take() {
            self.pool.give(std::mem::replace(&mut self.items, small));
        }
    }
}
impl Ranges {
    fn new(pool: RangePool) -> Self {
        Self {
            floor: 0.0,
            items: Vec::with_capacity(LOCAL_RANGES),
            small: None,
            pool,
        }
    }
    fn clone_into(&self, pool: &RangePool) -> Result<Self, SimError> {
        let mut result = Self::new(pool.clone());
        result.floor = self.floor;
        if self.items.len() > LOCAL_RANGES {
            let large = pool.take()?;
            result.small = Some(std::mem::replace(&mut result.items, large));
        }
        result.items.extend_from_slice(&self.items);
        Ok(result)
    }
    fn covered(&self, lo: f64, hi: f64) -> f64 {
        crate::queue_ranges::covered(&self.items, self.floor, lo, hi)
    }
    fn first_uncovered(&self, mut lo: f64, hi: f64) -> Option<(f64, f64)> {
        lo = lo.max(self.floor);
        for (start, end) in &self.items {
            if *end <= lo {
                continue;
            }
            if *start > lo {
                return (hi > lo + EPS).then_some((lo, hi.min(*start)));
            }
            lo = lo.max(*end);
        }
        (hi > lo + EPS).then_some((lo, hi))
    }
    fn insert(&mut self, lo: f64, hi: f64) -> Result<f64, SimError> {
        if hi <= lo + EPS {
            return Ok(0.0);
        }
        let new = (hi - lo - self.covered(lo, hi)).max(0.0);
        let mut start = lo.max(self.floor);
        let mut end = hi;
        let first = self
            .items
            .partition_point(|(_, previous_end)| *previous_end < start - EPS);
        while self
            .items
            .get(first)
            .is_some_and(|(next_start, _)| *next_start <= end + EPS)
        {
            let (a, b) = self.items.remove(first);
            start = start.min(a);
            end = end.max(b);
        }
        if end > self.floor + EPS {
            if self.items.len() == RANGES {
                return Err(SimError::Unsupported(
                    "Too many independent unfinished message ranges".into(),
                ));
            }
            if self.items.len() == self.items.capacity() {
                let mut large = self.pool.take()?;
                large.extend_from_slice(&self.items);
                std::mem::swap(&mut self.items, &mut large);
                self.small = Some(large);
            }
            self.items.insert(first, (start, end));
        }
        Ok(new)
    }
    fn retire(&mut self, floor: f64) {
        self.floor = self.floor.max(floor);
        self.items.retain(|(_, end)| *end > self.floor);
        if let Some((start, _)) = self.items.first_mut() {
            *start = start.max(self.floor);
        }
        if self.items.len() <= LOCAL_RANGES
            && let Some(mut small) = self.small.take()
        {
            small.clear();
            small.extend_from_slice(&self.items);
            self.pool.give(std::mem::replace(&mut self.items, small));
        }
    }
}

#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct Effects {
    pub attempts: f64,
    pub retries: f64,
    pub one_off_attempts: f64,
    pub completed: f64,
    pub duplicates: f64,
    pub lost: f64,
    pub dead_letters: f64,
    pub early: f64,
}
#[derive(Debug)]
pub(crate) struct Queue {
    policy: Policy,
    workload: Workload,
    ready: Vec<Batch>,
    flights: FlightBuffer,
    exhausted: Vec<Batch>,
    terminal: Ranges,
    applied: Ranges,
    rng: Stream,
    next_id: f64,
    initial_cutoff: f64,
    last_time: f64,
    worker_limit: f64,
    pub admitted: f64,
    pub completed: f64,
    pub lost: f64,
    pub dead_letters: f64,
    pub duplicates: f64,
    pub early: f64,
    pub attempts: f64,
    pub completion_at: f64,
    pub max_merge_delay_s: f64,
}
impl Clone for Queue {
    /// This path is for a standalone copy. A graph copy must give every queue
    /// the same new pool through clone_into, so it does not reserve an arena
    /// for each copied queue.
    fn clone(&self) -> Self {
        self.clone_into(&self.range_pool().empty_copy())
            .expect("an independent queue copy fits its source capacity")
    }
}
impl Queue {
    pub(crate) fn clone_into(&self, pool: &RangePool) -> Result<Self, SimError> {
        let copy_batches = |batches: &[Batch]| {
            let mut result = Vec::with_capacity(BATCHES);
            result.extend_from_slice(batches);
            result
        };
        Ok(Self {
            policy: self.policy,
            workload: self.workload,
            ready: copy_batches(&self.ready),
            flights: self.flights.clone_into(pool)?,
            exhausted: copy_batches(&self.exhausted),
            terminal: self.terminal.clone_into(pool)?,
            applied: self.applied.clone_into(pool)?,
            rng: self.rng.clone(),
            next_id: self.next_id,
            initial_cutoff: self.initial_cutoff,
            last_time: self.last_time,
            worker_limit: self.worker_limit,
            admitted: self.admitted,
            completed: self.completed,
            lost: self.lost,
            dead_letters: self.dead_letters,
            duplicates: self.duplicates,
            early: self.early,
            attempts: self.attempts,
            completion_at: self.completion_at,
            max_merge_delay_s: self.max_merge_delay_s,
        })
    }
    pub(crate) fn policy(&self) -> Policy {
        self.policy
    }
    pub(crate) fn workload(&self) -> Workload {
        self.workload
    }
    pub(crate) fn range_pool(&self) -> RangePool {
        self.terminal.pool.clone()
    }
    pub(crate) fn set_policy(&mut self, policy: Policy) {
        self.policy = policy;
    }
    pub(crate) fn new_shared(
        policy: Policy,
        workload: Workload,
        seed: u64,
        id: &str,
        pool: RangePool,
    ) -> Result<Self, SimError> {
        if ![
            policy.capacity,
            policy.visibility_s,
            policy.backoff_s,
            policy.max_backoff_s,
            policy.jitter,
            workload.duration_s,
            workload.delay_s,
            workload.poison_ratio,
        ]
        .iter()
        .all(|value| value.is_finite() && *value >= 0.0)
            || !(1..=100).contains(&policy.max_deliveries)
            || policy.visibility_s == 0.0
            || policy.jitter > 1.0
            || workload.poison_ratio > 1.0
        {
            return Err(SimError::Invalid("Invalid queue workload or policy".into()));
        }
        Ok(Self {
            policy,
            workload,
            ready: Vec::with_capacity(BATCHES),
            flights: FlightBuffer::new(pool.clone()),
            exhausted: Vec::with_capacity(BATCHES),
            terminal: Ranges::new(pool.clone()),
            applied: Ranges::new(pool),
            rng: Stream::new(seed, id, "queue-redelivery"),
            next_id: 0.0,
            initial_cutoff: 0.0,
            last_time: 0.0,
            worker_limit: f64::MAX,
            admitted: 0.0,
            completed: 0.0,
            lost: 0.0,
            dead_letters: 0.0,
            duplicates: 0.0,
            early: 0.0,
            attempts: 0.0,
            completion_at: 0.0,
            max_merge_delay_s: 0.0,
        })
    }
    fn push_ready(&mut self, batch: Batch) -> Result<(), SimError> {
        if batch.count() <= EPS {
            return Ok(());
        }
        if let Some(previous) = self.ready.iter_mut().find(|previous| {
            previous.hi == batch.lo
                && previous.attempt == batch.attempt
                && previous.poison == batch.poison
                && previous.ready == batch.ready
                && previous.due == batch.due
        }) {
            previous.hi = batch.hi;
            previous.born = previous.born.min(batch.born);
            return Ok(());
        }
        if self.ready.len() == BATCHES {
            let compatible = |a: Batch, b: Batch| {
                if a.attempt != b.attempt || a.poison != b.poison {
                    return false;
                }
                let (lo, hi) = if a.lo <= b.lo {
                    (a.hi, b.lo)
                } else {
                    (b.hi, a.lo)
                };
                hi <= lo + EPS || self.terminal.covered(lo, hi) + EPS >= hi - lo
            };
            let pair = crate::queue_merge::choose(
                self.ready.len(),
                |index| self.ready[index].ready,
                |a, b| compatible(self.ready[a], self.ready[b]),
            );
            if let Some((a, b, delay)) = pair {
                let next = self.ready.remove(b);
                let previous = &mut self.ready[a];
                previous.lo = previous.lo.min(next.lo);
                previous.hi = previous.hi.max(next.hi);
                previous.born = previous.born.min(next.born);
                previous.ready = previous.ready.max(next.ready);
                previous.due = previous.due.max(next.due);
                self.max_merge_delay_s += delay;
            } else {
                return Err(SimError::Unsupported(
                    "Queue has too many independent delayed ranges".into(),
                ));
            }
        }
        self.ready.push(batch);
        Ok(())
    }
    pub fn admit(&mut self, now: f64, count: f64) -> Result<f64, SimError> {
        if !now.is_finite() || now + EPS < self.last_time || !count.is_finite() || count < 0.0 {
            return Err(SimError::Invalid("Invalid queue admission".into()));
        }
        let accepted = count.min((self.policy.capacity - self.pending()).max(0.0));
        let poison = accepted * self.workload.poison_ratio;
        let due = now + self.workload.delay_s;
        let ready = if self.policy.delayed { due } else { now };
        for (amount, poison) in [(poison, true), (accepted - poison, false)] {
            let batch = Batch {
                lo: self.next_id,
                hi: self.next_id + amount,
                born: now,
                due,
                ready,
                attempt: 1,
                poison,
            };
            self.next_id += amount;
            self.push_ready(batch)?;
        }
        self.admitted += accepted;
        Ok(count - accepted)
    }
    pub fn mark_initial(&mut self) {
        self.initial_cutoff = self.next_id;
    }
    pub fn pending(&self) -> f64 {
        (self.admitted - self.completed - self.lost - self.dead_letters).max(0.0)
    }
    pub fn oldest_age(&self, now: f64) -> f64 {
        self.ready
            .iter()
            .map(|batch| batch.born)
            .chain(self.flights.iter().map(|flight| flight.batch.born))
            .chain(self.exhausted.iter().map(|batch| batch.born))
            .map(|born| (now - born).max(0.0))
            .fold(0.0, f64::max)
    }
    pub fn copy_policy(&mut self, other: &Self) {
        self.policy = other.policy;
    }
    pub fn set_worker_limit(&mut self, limit: f64) {
        self.worker_limit = limit.max(0.0);
    }
    pub fn in_flight(&self) -> f64 {
        self.flights.iter().map(|flight| flight.batch.count()).sum()
    }
    /// Exact physical cohort count for bounded-storage diagnostics.
    pub fn flight_count(&self) -> usize {
        self.flights.count
    }
    pub fn complete(&self) -> bool {
        self.pending() <= EPS && self.flights.is_empty()
    }
    pub fn completion_time(&self, now: f64) -> f64 {
        if self.complete() {
            self.completion_at
        } else {
            now
        }
    }
    pub fn fail(&mut self) -> f64 {
        if self.policy.durable {
            return 0.0;
        }
        let lost = self.pending();
        self.lost += lost;
        self.ready.clear();
        self.flights.clear();
        self.exhausted.clear();
        self.terminal.retire(self.next_id);
        self.applied.retire(self.next_id);
        lost
    }
    fn retry(&mut self, mut batch: Batch, now: f64, visibility: bool) -> Result<(), SimError> {
        if batch.attempt >= self.policy.max_deliveries {
            if self.exhausted.len() == BATCHES {
                return Err(SimError::Unsupported(
                    "Too many exhausted message cohorts".into(),
                ));
            }
            self.exhausted.push(batch);
            return Ok(());
        }
        let backoff = (self.policy.backoff_s * libm::pow(2.0, (batch.attempt - 1) as f64))
            .min(self.policy.max_backoff_s);
        batch.attempt += 1;
        batch.ready = now
            + if visibility {
                0.0
            } else {
                backoff * (1.0 + self.policy.jitter * (2.0 * self.rng.uniform() - 1.0))
            };
        self.push_ready(batch)
    }
    fn release(&mut self, now: f64, available: bool, result: &mut Effects) -> Result<(), SimError> {
        // Finish first at a shared time, so a valid final acknowledgment prevents
        // a redelivery whose visibility lease ends at that same instant.
        let mut handle = self.flights.head;
        while let Some((finished, flight, next)) = self.flights.next_finished(handle, now) {
            self.flights.remove(finished);
            handle = next;
            let success = if available && !flight.batch.poison {
                flight.success
            } else {
                0.0
            };
            let effect_end = flight.batch.lo + flight.batch.count() * success;
            let unique_effects = self.applied.insert(flight.batch.lo, effect_end)?;
            let repeated = (effect_end - flight.batch.lo - unique_effects).max(0.0);
            if !self.policy.idempotency {
                self.duplicates += repeated;
                result.duplicates += repeated;
            }
            let acknowledged =
                flight.batch.lo + flight.batch.count() * success * (1.0 - flight.ack_loss);
            let completed = self.terminal.insert(flight.batch.lo, acknowledged)?;
            self.completed += completed;
            result.completed += completed;
            if completed > EPS {
                self.completion_at = self.completion_at.max(flight.finish);
            }
            if acknowledged < flight.batch.hi - EPS && !flight.redelivered {
                self.retry(
                    Batch {
                        lo: acknowledged,
                        ..flight.batch
                    },
                    now,
                    false,
                )?;
            }
        }
        let mut handle = self.flights.head;
        while let Some((expired, flight, next)) =
            self.flights
                .next_expired_lease(handle, now, self.policy.heartbeats)
        {
            self.flights.mark_redelivered(expired);
            self.retry(flight.batch, now, true)?;
            handle = next;
        }
        let mut index = 0;
        while index < self.exhausted.len() {
            let batch = self.exhausted[index];
            let overlap = |other: &Batch| other.lo < batch.hi && other.hi > batch.lo;
            if self.flights.iter().any(|flight| overlap(&flight.batch))
                || self.ready.iter().any(overlap)
            {
                index += 1;
                continue;
            }
            self.exhausted.remove(index);
            let count = self.terminal.insert(batch.lo, batch.hi)?;
            if self.policy.dead_letters {
                self.dead_letters += count;
                result.dead_letters += count;
            } else {
                self.lost += count;
                result.lost += count;
            }
            if count > EPS {
                self.completion_at = self.completion_at.max(now);
            }
        }
        Ok(())
    }
    /// Dispatch only the count paid for by the adapter's physical work budget.
    /// The returned attempts include every copy, even when idempotency blocks
    /// a repeated effect. Prefetch controls simultaneous leased deliveries.
    #[allow(clippy::too_many_arguments)]
    pub fn tick(
        &mut self,
        now: f64,
        dt: f64,
        capacity_per_s: f64,
        prefetch: f64,
        path_latency_s: f64,
        success: f64,
        ack_loss: f64,
        available: bool,
    ) -> Result<Effects, SimError> {
        self.tick_mode(
            now,
            dt,
            capacity_per_s,
            prefetch,
            path_latency_s,
            success,
            ack_loss,
            available,
            true,
            true,
        )
    }
    #[allow(clippy::too_many_arguments)]
    fn tick_mode(
        &mut self,
        now: f64,
        dt: f64,
        capacity_per_s: f64,
        prefetch: f64,
        path_latency_s: f64,
        success: f64,
        ack_loss: f64,
        available: bool,
        cache_enabled: bool,
        numeric_scan: bool,
    ) -> Result<Effects, SimError> {
        if ![
            now,
            dt,
            capacity_per_s,
            prefetch,
            path_latency_s,
            success,
            ack_loss,
        ]
        .iter()
        .all(|value| value.is_finite())
            || now < 0.0
            || now + EPS < self.last_time
            || dt <= 0.0
            || capacity_per_s < 0.0
            || prefetch < 0.0
            || path_latency_s < 0.0
            || !(0.0..=1.0).contains(&success)
            || !(0.0..=1.0).contains(&ack_loss)
        {
            return Err(SimError::Invalid("Invalid queue tick budget".into()));
        }
        let end = now + dt;
        let mut at = now;
        let mut budget = capacity_per_s * dt;
        let mut result = Effects::default();
        let mut mass_cache = crate::queue_scan::MassCache::default();
        let mut numbers = FlightNumbers {
            leased: -0.0,
            active: -0.0,
            next: end,
        };
        for step in 0..100_000 {
            if step == 99_999 {
                return Err(SimError::Unsupported(
                    "Queue tick needs too many serial completions".into(),
                ));
            }
            if !cache_enabled || !self.exhausted.is_empty() || mass_cache.get(at).is_none() {
                self.release(at, available, &mut result)?;
                let (leased, active) = if numeric_scan {
                    numbers = self.flights.numbers(at, end, self.policy.heartbeats);
                    (numbers.leased, numbers.active)
                } else {
                    (
                        self.flights
                            .iter()
                            .filter(|flight| !flight.redelivered)
                            .map(|flight| flight.batch.count())
                            .sum(),
                        self.in_flight(),
                    )
                };
                mass_cache.set(at, leased, active);
            }
            self.ready.retain(|batch| {
                batch.hi - batch.lo - self.terminal.covered(batch.lo, batch.hi) > EPS
            });
            let (leased, active) = mass_cache.get(at).unwrap_or_else(|| {
                (
                    self.flights
                        .iter()
                        .filter(|flight| !flight.redelivered)
                        .map(|flight| flight.batch.count())
                        .sum(),
                    self.in_flight(),
                )
            });
            let slots = (prefetch - leased).min(self.worker_limit - active).max(0.0);
            let ready_index = self
                .ready
                .iter()
                .enumerate()
                .filter(|(_, batch)| batch.ready <= at + EPS)
                .min_by(|(_, a), (_, b)| {
                    a.born
                        .total_cmp(&b.born)
                        .then_with(|| a.lo.total_cmp(&b.lo))
                })
                .map(|(index, _)| index);
            if at < end - EPS
                && budget > EPS
                && slots > EPS
                && let Some(index) = ready_index
            {
                let original = self.ready[index];
                if let Some((lo, hi)) = self.terminal.first_uncovered(original.lo, original.hi) {
                    let count = (hi - lo).min(slots).min(budget);
                    let batch = Batch {
                        lo,
                        hi: lo + count,
                        ..original
                    };
                    let duration = (self.workload.duration_s + path_latency_s)
                        .max(count / capacity_per_s.max(EPS))
                        .max(1e-6);
                    let flight = Flight {
                        batch,
                        finish: at + duration,
                        visible_until: at + self.policy.visibility_s,
                        redelivered: false,
                        success,
                        ack_loss,
                    };
                    self.flights.push_exact(flight)?;
                    mass_cache.append(flight.batch.count());
                    if numeric_scan {
                        numbers.include_next(&flight, at, self.policy.heartbeats);
                    }
                    if flight.finish <= at + EPS
                        || (!self.policy.heartbeats
                            && flight.visible_until <= at + EPS
                            && flight.visible_until < flight.finish - EPS)
                    {
                        mass_cache.invalidate();
                    }
                    self.ready[index].lo = batch.hi;
                    self.attempts += count;
                    result.attempts += count;
                    result.one_off_attempts +=
                        (batch.hi.min(self.initial_cutoff) - batch.lo).max(0.0);
                    if batch.attempt > 1 {
                        result.retries += count;
                    }
                    budget -= count;
                    if at < batch.due - EPS {
                        self.early += count;
                        result.early += count;
                    }
                    continue;
                }
            }
            if at >= end - EPS {
                break;
            }
            let next_flight = if numeric_scan {
                numbers.next
            } else {
                self.flights
                    .iter()
                    .map(|flight| {
                        if !flight.redelivered && !self.policy.heartbeats {
                            flight.finish.min(flight.visible_until)
                        } else {
                            flight.finish
                        }
                    })
                    .filter(|time| *time > at + EPS)
                    .fold(end, f64::min)
            };
            let next_ready = self
                .ready
                .iter()
                .map(|batch| batch.ready)
                .filter(|time| *time > at + EPS)
                .fold(end, f64::min);
            let next = next_flight.min(next_ready).min(end);
            if next <= at + EPS {
                break;
            }
            at = next;
        }
        self.last_time = end;
        let oldest = self
            .ready
            .iter()
            .map(|batch| batch.lo)
            .chain(self.flights.iter().map(|flight| flight.batch.lo))
            .chain(self.exhausted.iter().map(|batch| batch.lo))
            .fold(self.next_id, f64::min);
        self.terminal.retire(oldest);
        self.applied.retire(oldest);
        Ok(result)
    }
}

#[cfg(test)]
mod range_pool_tests {
    use super::*;
    fn flight(index: usize) -> Flight {
        Flight {
            batch: Batch {
                lo: index as f64,
                hi: index as f64 + 0.5,
                born: 1.0,
                due: 2.0,
                ready: 3.0,
                attempt: 7,
                poison: false,
            },
            finish: 4.0 + index as f64 / 100.0,
            visible_until: 5.0,
            redelivered: false,
            success: 0.8,
            ack_loss: 0.1,
        }
    }
    #[test]
    fn flights_share_global_capacity_without_merging_time_or_leases() {
        let pool = RangePool::with_flight_capacity(9, 900).unwrap();
        let mut buffers: Vec<_> = (0..9).map(|_| FlightBuffer::new(pool.clone())).collect();
        // One queue can use more than the old 512-flight limit.
        for index in 0..800 {
            buffers[0].push_exact(flight(index)).unwrap();
        }
        for index in 0..100 {
            buffers[8].push_exact(flight(1000 + index)).unwrap();
        }
        assert_eq!(pool.flight_usage().used, 900);
        assert_eq!(pool.flight_usage().peak, 900);
        assert!(buffers[1].push_exact(flight(2000)).is_err());
        assert_eq!(buffers[1].count, 0);
        assert_eq!(
            buffers[0].iter().map(|f| f.batch.count()).sum::<f64>(),
            400.0
        );
        for (index, item) in buffers[0].iter().enumerate() {
            assert_eq!(item, flight(index));
        }
        buffers[0].clear();
        for index in 0..800 {
            buffers[1].push_exact(flight(2000 + index)).unwrap();
        }
        assert_eq!(pool.flight_usage().used, 900);
        for (index, item) in buffers[8].iter().enumerate() {
            assert_eq!(item, flight(1000 + index));
        }
        drop(buffers);
        assert_eq!(pool.flight_usage().used, 0);
        assert_eq!(pool.flight_usage().peak, 900);
    }

    #[test]
    fn removal_and_slot_reuse_keep_queue_insertion_order() {
        let pool = RangePool::with_flight_capacity(2, 4).unwrap();
        let mut a = FlightBuffer::new(pool.clone());
        let mut b = FlightBuffer::new(pool.clone());
        for i in 0..4 {
            a.push_exact(flight(i)).unwrap();
        }
        let (_, second) = a.get(a.head);
        let (_, third) = a.get(second);
        assert_eq!(a.remove(second), flight(1));
        b.push_exact(flight(10)).unwrap();
        a.mark_redelivered(third);
        assert_eq!(
            a.iter().map(|f| f.batch.lo).collect::<Vec<_>>(),
            [0.0, 2.0, 3.0]
        );
        assert!(a.iter().nth(1).unwrap().redelivered);
        assert!(!b.iter().next().unwrap().redelivered);
        a.remove(a.head);
        a.push_exact(flight(4)).unwrap();
        assert_eq!(
            a.iter().map(|f| f.batch.lo).collect::<Vec<_>>(),
            [2.0, 3.0, 4.0]
        );
        assert_eq!(b.iter().next().unwrap(), flight(10));
    }

    #[test]
    fn copying_flights_is_independent_and_capacity_errors_return_all_slots() {
        let source = RangePool::with_flight_capacity(1, 8).unwrap();
        let target = RangePool::with_flight_capacity(2, 4).unwrap();
        let mut original = FlightBuffer::new(source.clone());
        for i in 0..4 {
            original.push_exact(flight(i)).unwrap();
        }
        let mut copy = original.clone_into(&target).unwrap();
        assert!(original.clone_into(&target).is_err());
        assert_eq!(target.flight_usage().used, 4);
        original.mark_redelivered(original.head);
        assert!(!copy.iter().next().unwrap().redelivered);
        original.clear();
        assert_eq!(source.flight_usage().used, 0);
        assert_eq!(
            copy.iter().collect::<Vec<_>>(),
            (0..4).map(flight).collect::<Vec<_>>()
        );
        copy.remove(copy.head);
        copy.remove(copy.head);
        let mut too_large = FlightBuffer::new(source.clone());
        for i in 0..3 {
            too_large.push_exact(flight(i)).unwrap();
        }
        assert!(too_large.clone_into(&target).is_err());
        assert_eq!(target.flight_usage().used, 2);
        assert_eq!(
            copy.iter().map(|f| f.batch.lo).collect::<Vec<_>>(),
            [2.0, 3.0]
        );
        // Copying to the same shared arena also uses short, non-nested locks.
        copy.clear();
        let same_pool_copy = too_large.clone_into(&source).unwrap();
        assert_eq!(source.flight_usage().used, 6);
        assert_eq!(same_pool_copy.count, 3);
    }

    #[test]
    fn shared_lists_match_an_exact_vector_oracle_after_many_reuses() {
        let pool = RangePool::with_flight_capacity(4, 128).unwrap();
        let mut lists: Vec<_> = (0..4).map(|_| FlightBuffer::new(pool.clone())).collect();
        let mut oracle: Vec<Vec<Flight>> = vec![vec![]; 4];
        let mut random = 17_u64;
        let mut peak = 0;
        for step in 0..20_000 {
            random = random.wrapping_mul(6364136223846793005).wrapping_add(1);
            let owner = ((random >> 32) % 4) as usize;
            if random & 7 < 5 || oracle[owner].is_empty() {
                let mut next = flight(step);
                next.batch.poison = step % 3 == 0;
                next.batch.attempt = (step % 7 + 1) as u32;
                next.redelivered = step % 11 == 0;
                next.visible_until = step as f64 * 0.017;
                let result = lists[owner].push_exact(next);
                if oracle.iter().map(Vec::len).sum::<usize>() == 128 {
                    assert!(result.is_err());
                } else {
                    result.unwrap();
                    oracle[owner].push(next);
                }
            } else {
                let index = ((random >> 16) as usize) % oracle[owner].len();
                let mut handle = lists[owner].head;
                for _ in 0..index {
                    handle = lists[owner].get(handle).1;
                }
                assert_eq!(lists[owner].remove(handle), oracle[owner].remove(index));
            }
            let used = oracle.iter().map(Vec::len).sum::<usize>();
            peak = peak.max(used);
            assert_eq!(pool.flight_usage().used, used);
            assert_eq!(pool.flight_usage().peak, peak);
            if step % 13 == 0 {
                for (list, expected) in lists.iter().zip(&oracle) {
                    assert_eq!(list.iter().collect::<Vec<_>>(), *expected);
                }
            }
        }
        assert_eq!(peak, 128);
    }

    #[test]
    fn flight_capacity_and_bytes_are_explicit_and_bounded() {
        assert!(RangePool::with_flight_capacity(1, MAX_FLIGHTS + 1).is_err());
        assert_eq!(RangePool::new(0).flight_usage().capacity, 0);
        assert_eq!(RangePool::new(1).flight_usage().capacity, 4096);
        assert_eq!(RangePool::new(996).flight_usage().capacity, 39_840);
        assert_eq!(RangePool::new(2000).flight_usage().capacity, MAX_FLIGHTS);
        assert_eq!(
            RangePool::new(usize::MAX).flight_usage().capacity,
            MAX_FLIGHTS
        );
        let pool = RangePool::with_flight_capacity(1, 1000).unwrap();
        assert_eq!(
            pool.flight_usage().allocated_bytes,
            1000 * std::mem::size_of::<FlightSlot>()
                + std::mem::size_of::<Mutex<FlightArena>>()
                + 2 * std::mem::size_of::<usize>()
        );
        eprintln!(
            "flight bytes: record={}, slot={}, queue header={}, arena1000={}",
            std::mem::size_of::<Flight>(),
            std::mem::size_of::<FlightSlot>(),
            std::mem::size_of::<FlightBuffer>(),
            pool.flight_usage().allocated_bytes
        );
    }

    #[test]
    fn exact_ranges_share_a_bounded_reserve_and_return_it_after_retirement() {
        let pool = RangePool::new(1);
        let mut states: Vec<_> = (0..9).map(|_| Ranges::new(pool.clone())).collect();
        for state in states.iter_mut().take(8) {
            for index in 0..100 {
                state
                    .insert(index as f64 * 2.0, index as f64 * 2.0 + 1.0)
                    .unwrap();
            }
            assert_eq!(state.covered(0.0, 200.0), 100.0);
        }
        for index in 0..64 {
            states[8]
                .insert(index as f64 * 2.0, index as f64 * 2.0 + 1.0)
                .unwrap();
        }
        assert!(matches!(
            states[8].insert(128.0, 129.0),
            Err(SimError::Unsupported(_))
        ));
        assert_eq!(states[8].covered(0.0, 200.0), 64.0);
        states[0].retire(200.0);
        states[8].insert(128.0, 129.0).unwrap();
        assert_eq!(states[8].covered(0.0, 200.0), 65.0);
        let mut cloned = states[8].clone();
        cloned.insert(129.0, 130.0).unwrap();
        assert_eq!(states[8].covered(128.0, 130.0), 1.0);
        assert_eq!(cloned.covered(128.0, 130.0), 2.0);
    }
}

#[cfg(all(test, feature = "replay-state"))]
mod scan_cache_tests {
    use super::*;
    use crate::replay_codec::{Identity, StateBuffer};
    use crate::replay_fields::State;
    fn state(queue: &Queue, out: &mut StateBuffer) {
        out.encode(
            Identity {
                run: [1; 32],
                board_state: 0,
                tick: 0,
            },
            |writer| queue.save(writer),
        )
        .unwrap();
    }
    #[test]
    fn rounded_completion_at_a_large_finite_time_still_releases_immediately() {
        let policy = Policy {
            capacity: 10.0,
            durable: true,
            delayed: false,
            max_deliveries: 1,
            visibility_s: 30.0,
            heartbeats: true,
            backoff_s: 1.0,
            max_backoff_s: 1.0,
            jitter: 0.0,
            dead_letters: true,
            idempotency: true,
        };
        let at = 1e12;
        assert_eq!(at + 1e-6, at);
        let mut reference = Queue::new_shared(
            policy,
            Workload::default(),
            1,
            "large-time",
            RangePool::new(1),
        )
        .unwrap();
        reference.admit(at, 1.0).unwrap();
        let mut cached = reference.clone();
        reference
            .tick_mode(at, 0.01, 1e8, 10.0, 0.0, 1.0, 0.0, true, false, false)
            .unwrap();
        cached
            .tick_mode(at, 0.01, 1e8, 10.0, 0.0, 1.0, 0.0, true, true, true)
            .unwrap();
        assert_eq!(reference.completed, 1.0);
        let mut left = StateBuffer::new(200_000).unwrap();
        let mut right = StateBuffer::new(200_000).unwrap();
        state(&reference, &mut left);
        state(&cached, &mut right);
        assert_eq!(left.bytes(), right.bytes());
    }
    #[test]
    fn cached_dispatch_matches_reference_at_ties_retries_faults_and_capacity() {
        for seed in 0..12 {
            for visibility in [1e-10, 0.01, 0.1, 1.0] {
                let policy = Policy {
                    capacity: 10000.0,
                    durable: true,
                    delayed: seed % 2 == 0,
                    max_deliveries: 3,
                    visibility_s: visibility,
                    heartbeats: seed % 3 == 0,
                    backoff_s: 0.025,
                    max_backoff_s: 1.0,
                    jitter: 0.3,
                    dead_letters: true,
                    idempotency: seed % 2 == 1,
                };
                let workload = Workload {
                    duration_s: if seed % 2 == 0 { 0.01 } else { 0.1 },
                    delay_s: 0.1,
                    poison_ratio: 0.0,
                };
                let mut reference = Queue::new_shared(
                    policy,
                    workload,
                    seed,
                    "scan",
                    RangePool::with_flight_capacity(1, 1024).unwrap(),
                )
                .unwrap();
                let mut cached = reference.clone();
                let mut left = StateBuffer::new(200000).unwrap();
                let mut right = StateBuffer::new(200000).unwrap();
                for tick in 0..100 {
                    let now = f64::from(tick) * 0.01;
                    if tick % 5 == 0 {
                        reference.admit(now, 1.0 / 3.0).unwrap();
                        cached.admit(now, 1.0 / 3.0).unwrap();
                    }
                    let success = if (30..40).contains(&tick) { 0.0 } else { 0.9 };
                    let available = !(60..65).contains(&tick);
                    let a = reference.tick_mode(
                        now, 0.01, 100.0, 64.0, 0.001, success, 0.05, available, false, false,
                    );
                    let b = cached.tick_mode(
                        now, 0.01, 100.0, 64.0, 0.001, success, 0.05, available, true, true,
                    );
                    assert_eq!(
                        a.as_ref()
                            .map(|e| format!("{e:?}"))
                            .map_err(ToString::to_string),
                        b.as_ref()
                            .map(|e| format!("{e:?}"))
                            .map_err(ToString::to_string),
                        "seed{seed} visibility{visibility} tick{tick}"
                    );
                    state(&reference, &mut left);
                    state(&cached, &mut right);
                    assert_eq!(
                        left.bytes(),
                        right.bytes(),
                        "seed{seed} visibility{visibility} tick{tick}"
                    );
                    if a.is_err() {
                        break;
                    }
                }
            }
        }
    }
    #[test]
    fn full_reserve_and_equal_deadlines_keep_the_same_physical_records() {
        let policy = Policy {
            capacity: 10000.0,
            durable: true,
            delayed: false,
            max_deliveries: 3,
            visibility_s: 0.01,
            heartbeats: false,
            backoff_s: 0.01,
            max_backoff_s: 1.0,
            jitter: 0.0,
            dead_letters: true,
            idempotency: false,
        };
        let mut reference = Queue::new_shared(
            policy,
            Workload::default(),
            7,
            "full",
            RangePool::with_flight_capacity(1, 1024).unwrap(),
        )
        .unwrap();
        reference.admit(0.0, 1024.0).unwrap();
        reference.ready.clear();
        for index in 0..1024 {
            let finish = if index % 2 == 0 {
                0.01
            } else {
                0.01 + EPS * 0.5
            };
            reference
                .flights
                .push_exact(Flight {
                    batch: Batch {
                        lo: f64::from(index),
                        hi: f64::from(index) + 1.0,
                        born: 0.0,
                        due: 0.0,
                        ready: 0.0,
                        attempt: 1,
                        poison: false,
                    },
                    finish,
                    visible_until: 0.01,
                    redelivered: false,
                    success: 0.75,
                    ack_loss: 0.0,
                })
                .unwrap();
        }
        let mut cached = reference.clone();
        let mut left = StateBuffer::new(200000).unwrap();
        let mut right = StateBuffer::new(200000).unwrap();
        for tick in 0..20 {
            let now = f64::from(tick) * 0.01;
            let a = reference.tick_mode(
                now, 0.01, 100000.0, 2048.0, 0.001, 1.0, 0.0, true, false, false,
            );
            let b = cached.tick_mode(
                now, 0.01, 100000.0, 2048.0, 0.001, 1.0, 0.0, true, true, true,
            );
            assert_eq!(
                a.as_ref()
                    .map(|e| format!("{e:?}"))
                    .map_err(ToString::to_string),
                b.as_ref()
                    .map(|e| format!("{e:?}"))
                    .map_err(ToString::to_string)
            );
            state(&reference, &mut left);
            state(&cached, &mut right);
            assert_eq!(left.bytes(), right.bytes());
            if a.is_err() {
                break;
            }
        }
    }
}

#[cfg(test)]
#[path = "queue_numeric_tests.rs"]
mod numeric_tests;

#[cfg(test)]
#[path = "queue_release_tests.rs"]
mod release_tests;
