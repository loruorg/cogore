//! Exact queue records. Physical arena handles are local storage details.
//! Root validation accounts for every pool user before prepare returns any
//! live flight or large range buffer. Apply uses the same reserved graph pool.
use super::{
    BATCHES, Batch, Effects, Flight, LOCAL_RANGES, MAX_FLIGHTS, Policy, Queue, RANGES, Ranges,
};
use crate::replay_codec::{CodecError, Reader, Result, Writer};
use crate::replay_fields::{self, State, Value};
use std::sync::Arc;

#[cfg(test)]
#[path = "queue_tests.rs"]
mod tests;

fn nonnegative(input: &mut Reader<'_>) -> Result<f64> {
    let value = input.f64()?;
    if !value.is_finite() || value < 0.0 {
        return Err(CodecError::InvalidValue);
    }
    Ok(value)
}
fn ratio(input: &mut Reader<'_>) -> Result<f64> {
    let value = nonnegative(input)?;
    if value > 1.0 {
        return Err(CodecError::InvalidValue);
    }
    Ok(value)
}
macro_rules! value_state {
    ($name:ty) => {
        impl State for $name {
            fn save(&self, out: &mut Writer<'_>) -> Result<()> {
                self.write(out)
            }
            fn validate(&self, input: &mut Reader<'_>) -> Result<()> {
                Self::read(input).map(|_| ())
            }
            fn apply(&mut self, input: &mut Reader<'_>) -> Result<()> {
                *self = Self::read(input)?;
                Ok(())
            }
        }
    };
}
impl Value for Policy {
    fn write(self, out: &mut Writer<'_>) -> Result<()> {
        let Self {
            capacity,
            durable,
            delayed,
            max_deliveries,
            visibility_s,
            heartbeats,
            backoff_s,
            max_backoff_s,
            jitter,
            dead_letters,
            idempotency,
        } = self;
        out.f64(capacity)?;
        out.boolean(durable)?;
        out.boolean(delayed)?;
        out.u32(max_deliveries)?;
        out.f64(visibility_s)?;
        out.boolean(heartbeats)?;
        out.f64(backoff_s)?;
        out.f64(max_backoff_s)?;
        out.f64(jitter)?;
        out.boolean(dead_letters)?;
        out.boolean(idempotency)
    }
    fn read(input: &mut Reader<'_>) -> Result<Self> {
        let value = Self {
            capacity: nonnegative(input)?,
            durable: input.boolean()?,
            delayed: input.boolean()?,
            max_deliveries: input.u32()?,
            visibility_s: nonnegative(input)?,
            heartbeats: input.boolean()?,
            backoff_s: nonnegative(input)?,
            max_backoff_s: nonnegative(input)?,
            jitter: ratio(input)?,
            dead_letters: input.boolean()?,
            idempotency: input.boolean()?,
        };
        if !(1..=100).contains(&value.max_deliveries) || value.visibility_s == 0.0 {
            return Err(CodecError::InvalidValue);
        }
        Ok(value)
    }
}
value_state!(Policy);
impl Value for Batch {
    fn write(self, out: &mut Writer<'_>) -> Result<()> {
        let Self {
            lo,
            hi,
            born,
            due,
            ready,
            attempt,
            poison,
        } = self;
        out.f64(lo)?;
        out.f64(hi)?;
        out.f64(born)?;
        out.f64(due)?;
        out.f64(ready)?;
        out.u32(attempt)?;
        out.boolean(poison)
    }
    fn read(input: &mut Reader<'_>) -> Result<Self> {
        let value = Self {
            lo: nonnegative(input)?,
            hi: nonnegative(input)?,
            born: nonnegative(input)?,
            due: nonnegative(input)?,
            ready: nonnegative(input)?,
            attempt: input.u32()?,
            poison: input.boolean()?,
        };
        // A policy change can reduce max_deliveries after a flight was issued.
        if value.hi < value.lo || !(1..=100).contains(&value.attempt) {
            return Err(CodecError::InvalidValue);
        }
        Ok(value)
    }
}
impl Value for Flight {
    fn write(self, out: &mut Writer<'_>) -> Result<()> {
        let Self {
            batch,
            finish,
            visible_until,
            redelivered,
            success,
            ack_loss,
        } = self;
        batch.write(out)?;
        out.f64(finish)?;
        out.f64(visible_until)?;
        out.boolean(redelivered)?;
        out.f64(success)?;
        out.f64(ack_loss)
    }
    fn read(input: &mut Reader<'_>) -> Result<Self> {
        Ok(Self {
            batch: Batch::read(input)?,
            finish: nonnegative(input)?,
            visible_until: nonnegative(input)?,
            redelivered: input.boolean()?,
            success: ratio(input)?,
            ack_loss: ratio(input)?,
        })
    }
}
impl Value for Effects {
    fn write(self, out: &mut Writer<'_>) -> Result<()> {
        let Self {
            attempts,
            retries,
            one_off_attempts,
            completed,
            duplicates,
            lost,
            dead_letters,
            early,
        } = self;
        for value in [
            attempts,
            retries,
            one_off_attempts,
            completed,
            duplicates,
            lost,
            dead_letters,
            early,
        ] {
            out.f64(value)?;
        }
        Ok(())
    }
    fn read(input: &mut Reader<'_>) -> Result<Self> {
        Ok(Self {
            attempts: nonnegative(input)?,
            retries: nonnegative(input)?,
            one_off_attempts: nonnegative(input)?,
            completed: nonnegative(input)?,
            duplicates: nonnegative(input)?,
            lost: nonnegative(input)?,
            dead_letters: nonnegative(input)?,
            early: nonnegative(input)?,
        })
    }
}
value_state!(Effects);

fn save_ranges(value: &Ranges, out: &mut Writer<'_>) -> Result<()> {
    let Ranges {
        floor,
        items,
        small,
        pool: _,
    } = value;
    out.f64(*floor)?;
    out.boolean(small.is_some())?;
    replay_fields::write_values(items, RANGES, out)
}
fn validate_ranges(value: &Ranges, input: &mut Reader<'_>) -> Result<(usize, f64)> {
    let small_capacity = value
        .small
        .as_ref()
        .map_or(value.items.capacity(), Vec::capacity);
    if small_capacity < LOCAL_RANGES || (value.small.is_some() && value.items.capacity() < RANGES) {
        return Err(CodecError::Capacity);
    }
    let floor = nonnegative(input)?;
    let large = input.boolean()?;
    let count = input.length(if large { RANGES } else { LOCAL_RANGES })?;
    let mut end = floor;
    for _ in 0..count {
        let start = nonnegative(input)?;
        let next = nonnegative(input)?;
        if start < end || next <= start {
            return Err(CodecError::InvalidValue);
        }
        end = next;
    }
    Ok((usize::from(large), end))
}
fn prepare_ranges(value: &mut Ranges) {
    value.items.clear();
    if let Some(small) = value.small.take() {
        value.pool.give(std::mem::replace(&mut value.items, small));
        value.items.clear();
    }
}
fn apply_ranges(value: &mut Ranges, input: &mut Reader<'_>) -> Result<()> {
    value.floor = input.f64()?;
    if input.boolean()? {
        let large = value.pool.take().map_err(|_| CodecError::Capacity)?;
        value.small = Some(std::mem::replace(&mut value.items, large));
    }
    replay_fields::restore_values(&mut value.items, RANGES, input)
}
fn validate_batches(input: &mut Reader<'_>) -> Result<f64> {
    let count = input.length(BATCHES)?;
    let mut end: f64 = 0.0;
    for _ in 0..count {
        end = end.max(Batch::read(input)?.hi);
    }
    Ok(end)
}

impl State for Queue {
    fn save(&self, out: &mut Writer<'_>) -> Result<()> {
        let Self {
            policy,
            workload: _,
            ready,
            flights,
            exhausted,
            terminal,
            applied,
            rng,
            next_id,
            initial_cutoff,
            last_time,
            worker_limit,
            admitted,
            completed,
            lost,
            dead_letters,
            duplicates,
            early,
            attempts,
            completion_at,
            max_merge_delay_s,
        } = self;
        policy.save(out)?;
        replay_fields::write_values(ready, BATCHES, out)?;
        out.length(flights.count, MAX_FLIGHTS)?;
        for flight in flights.iter() {
            flight.write(out)?;
        }
        replay_fields::write_values(exhausted, BATCHES, out)?;
        save_ranges(terminal, out)?;
        save_ranges(applied, out)?;
        rng.save(out)?;
        for value in [
            next_id,
            initial_cutoff,
            last_time,
            worker_limit,
            admitted,
            completed,
            lost,
            dead_letters,
            duplicates,
            early,
            attempts,
            completion_at,
            max_merge_delay_s,
        ] {
            out.f64(*value)?;
        }
        Ok(())
    }
    fn validate(&self, input: &mut Reader<'_>) -> Result<()> {
        if self.ready.capacity() < BATCHES || self.exhausted.capacity() < BATCHES {
            return Err(CodecError::Capacity);
        }
        let pool = &self.flights.pool;
        for other in [&self.terminal.pool, &self.applied.pool] {
            if !Arc::ptr_eq(&pool.flights, &other.flights)
                || !Arc::ptr_eq(&pool.ranges, &other.ranges)
            {
                return Err(CodecError::InvalidValue);
            }
        }
        self.policy.validate(input)?;
        let mut max_end = validate_batches(input)?;
        let flights = input.length(MAX_FLIGHTS)?;
        for _ in 0..flights {
            max_end = max_end.max(Flight::read(input)?.batch.hi);
        }
        max_end = max_end.max(validate_batches(input)?);
        let (terminal_large, terminal_end) = validate_ranges(&self.terminal, input)?;
        let (applied_large, applied_end) = validate_ranges(&self.applied, input)?;
        max_end = max_end.max(terminal_end).max(applied_end);
        self.rng.validate(input)?;
        let next_id = nonnegative(input)?;
        let initial_cutoff = nonnegative(input)?;
        nonnegative(input)?; // last_time
        nonnegative(input)?; // worker_limit
        for _ in 0..9 {
            nonnegative(input)?;
        }
        if max_end > next_id || initial_cutoff > next_id {
            return Err(CodecError::InvalidValue);
        }
        let usage = pool.flight_usage();
        let borrowed =
            pool.range_buffers - pool.ranges.lock().expect("range pool lock").ranges.len();
        input.reserve_queue(
            Arc::as_ptr(&pool.flights) as usize,
            [usage.capacity, pool.range_buffers],
            [usage.used, borrowed],
            [flights, terminal_large + applied_large],
            [
                self.flights.count,
                usize::from(self.terminal.small.is_some())
                    + usize::from(self.applied.small.is_some()),
            ],
        )
    }
    fn prepare(&mut self) {
        self.flights.clear();
        prepare_ranges(&mut self.terminal);
        prepare_ranges(&mut self.applied);
    }
    fn apply(&mut self, input: &mut Reader<'_>) -> Result<()> {
        self.policy.apply(input)?;
        replay_fields::restore_values(&mut self.ready, BATCHES, input)?;
        let count = input.length(MAX_FLIGHTS)?;
        for _ in 0..count {
            self.flights
                .push_exact(Flight::read(input)?)
                .map_err(|_| CodecError::Capacity)?;
        }
        replay_fields::restore_values(&mut self.exhausted, BATCHES, input)?;
        apply_ranges(&mut self.terminal, input)?;
        apply_ranges(&mut self.applied, input)?;
        self.rng.apply(input)?;
        self.next_id.apply(input)?;
        self.initial_cutoff.apply(input)?;
        self.last_time.apply(input)?;
        self.worker_limit.apply(input)?;
        self.admitted.apply(input)?;
        self.completed.apply(input)?;
        self.lost.apply(input)?;
        self.dead_letters.apply(input)?;
        self.duplicates.apply(input)?;
        self.early.apply(input)?;
        self.attempts.apply(input)?;
        self.completion_at.apply(input)?;
        self.max_merge_delay_s.apply(input)
    }
}
