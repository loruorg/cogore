//! Exact source/sink positions and delayed change records for replay-state.
use super::{ChangeBatch, ChangeQueue, DerivedState, MAX_COUNT, QUEUE_BATCHES, Queued, Sink};
use crate::replay_codec::{CodecError, Reader, Result, Writer};
use crate::replay_fields::{self, State, Value};
// Fixed fields come from the matching compiled board. Exhaustive patterns
// make a later model field a compile error until its replay role is chosen.
macro_rules! checked_state {
    ($name:ty { state: [$($field:ident),* $(,)?], fixed: [$($fixed:ident),* $(,)?] },
     |$this:ident, $input:ident| $check:block) => {
        impl State for $name {
            fn save(&self, out: &mut Writer<'_>) -> Result<()> {
                let Self { $($field,)* $($fixed: _,)* } = self;
                $(State::save($field, out)?;)*
                Ok(())
            }
            fn validate(&self, input: &mut Reader<'_>) -> Result<()> {
                let $this = self;
                let $input = input;
                $check
            }
            fn apply(&mut self, input: &mut Reader<'_>) -> Result<()> {
                let Self { $($field,)* $($fixed: _,)* } = self;
                $(State::apply($field, input)?;)*
                Ok(())
            }
        }
    };
}
fn finite(input: &mut Reader<'_>) -> Result<f64> {
    let value = input.f64()?;
    if !value.is_finite() {
        return Err(CodecError::InvalidValue);
    }
    Ok(value)
}
fn nonnegative(input: &mut Reader<'_>) -> Result<f64> {
    let value = finite(input)?;
    if value < 0.0 {
        return Err(CodecError::InvalidValue);
    }
    Ok(value)
}
fn optional_time(input: &mut Reader<'_>) -> Result<()> {
    if input.boolean()? {
        nonnegative(input)?;
    }
    Ok(())
}

impl Value for ChangeBatch {
    fn write(self, out: &mut Writer<'_>) -> Result<()> {
        let Self {
            from_sequence,
            to_sequence,
            writes,
            deletes,
            source_at,
            source_end_at,
            time_error_bound_s,
        } = self;
        for value in [
            from_sequence,
            to_sequence,
            writes,
            deletes,
            source_at,
            source_end_at,
            time_error_bound_s,
        ] {
            out.f64(value)?;
        }
        Ok(())
    }
    fn read(input: &mut Reader<'_>) -> Result<Self> {
        let value = Self {
            from_sequence: input.f64()?,
            to_sequence: input.f64()?,
            writes: input.f64()?,
            deletes: input.f64()?,
            source_at: input.f64()?,
            source_end_at: input.f64()?,
            time_error_bound_s: input.f64()?,
        };
        if !value.valid() {
            return Err(CodecError::InvalidValue);
        }
        Ok(value)
    }
}
impl State for ChangeBatch {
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
impl Value for Queued {
    fn write(self, out: &mut Writer<'_>) -> Result<()> {
        let Self {
            batch,
            ready_at,
            first_ready_at,
            inherited_time_error_s,
        } = self;
        batch.write(out)?;
        out.f64(ready_at)?;
        out.f64(first_ready_at)?;
        out.f64(inherited_time_error_s)
    }
    fn read(input: &mut Reader<'_>) -> Result<Self> {
        let value = Self {
            batch: ChangeBatch::read(input)?,
            ready_at: nonnegative(input)?,
            first_ready_at: nonnegative(input)?,
            inherited_time_error_s: nonnegative(input)?,
        };
        if value.ready_at < value.batch.source_end_at || value.ready_at < value.first_ready_at {
            return Err(CodecError::InvalidValue);
        }
        Ok(value)
    }
}
checked_state!(
    Sink {
        state: [sequence, writes, deletes, pending_since, gap_at],
        fixed: []
    },
    |_this, input| {
        let sequence = nonnegative(input)?;
        let writes = nonnegative(input)?;
        let deletes = nonnegative(input)?;
        if sequence > MAX_COUNT || (sequence - writes - deletes).abs() > 1e-7 * sequence.max(1.0) {
            return Err(CodecError::InvalidValue);
        }
        optional_time(input)?;
        optional_time(input)
    }
);
checked_state!(
    DerivedState {
        state: [sequence, writes, deletes, last_time, sinks],
        fixed: [keys]
    },
    |this, input| {
        let sequence = nonnegative(input)?;
        let writes = nonnegative(input)?;
        let deletes = nonnegative(input)?;
        if sequence > MAX_COUNT
            || deletes > this.keys
            || (sequence - writes - deletes).abs() > 1e-7 * sequence.max(1.0)
        {
            return Err(CodecError::InvalidValue);
        }
        nonnegative(input)?;
        let sink_start = input.clone();
        this.sinks.validate(input)?;
        let mut values = sink_start;
        values.length(this.sinks.len())?;
        for sink in &this.sinks {
            let mut head = values.clone();
            if nonnegative(&mut head)? > sequence + 1e-7 {
                return Err(CodecError::InvalidValue);
            }
            sink.validate(&mut values)?;
        }
        Ok(())
    }
);
impl State for ChangeQueue {
    fn save(&self, out: &mut Writer<'_>) -> Result<()> {
        let Self { batches, pending } = self;
        replay_fields::write_deque(batches, QUEUE_BATCHES, out)?;
        pending.save(out)
    }
    fn validate(&self, input: &mut Reader<'_>) -> Result<()> {
        if self.batches.capacity() < QUEUE_BATCHES {
            return Err(CodecError::Capacity);
        }
        replay_fields::validate_values::<Queued>(input, QUEUE_BATCHES)?;
        nonnegative(input)?;
        Ok(())
    }
    fn apply(&mut self, input: &mut Reader<'_>) -> Result<()> {
        replay_fields::restore_deque(&mut self.batches, QUEUE_BATCHES, input)?;
        self.pending.apply(input)
    }
}
