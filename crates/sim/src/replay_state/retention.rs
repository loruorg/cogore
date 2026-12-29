//! Exact retention history and conversion work for replay-state.
use super::{ClassState, RetentionClassEffects, RetentionState, SPANS, Span};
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

impl Value for Span {
    fn write(self, out: &mut Writer<'_>) -> Result<()> {
        let Self {
            start,
            end,
            points,
            aggregates,
            error_points,
            error_aggregates,
            trimmed,
        } = self;
        for value in [
            start,
            end,
            points,
            aggregates,
            error_points,
            error_aggregates,
        ] {
            out.f64(value)?;
        }
        out.boolean(trimmed)
    }
    fn read(input: &mut Reader<'_>) -> Result<Self> {
        let value = Self {
            start: nonnegative(input)?,
            end: nonnegative(input)?,
            points: nonnegative(input)?,
            aggregates: nonnegative(input)?,
            error_points: nonnegative(input)?,
            error_aggregates: nonnegative(input)?,
            trimmed: input.boolean()?,
        };
        if value.end <= value.start || value.aggregates > value.points + 1e-7 {
            return Err(CodecError::InvalidValue);
        }
        Ok(value)
    }
}
impl State for ClassState {
    fn save(&self, out: &mut Writer<'_>) -> Result<()> {
        let Self {
            history,
            input_points,
            converted_until,
            total_s: _,
            raw_s: _,
            aggregate_s: _,
            streams: _,
            bytes_per_point: _,
            downsample: _,
            read_cpu_s: _,
            write_cpu_s: _,
        } = self;
        replay_fields::write_deque(history, SPANS, out)?;
        input_points.save(out)?;
        converted_until.save(out)
    }
    fn validate(&self, input: &mut Reader<'_>) -> Result<()> {
        if self.history.capacity() < SPANS {
            return Err(CodecError::Capacity);
        }
        let count = input.length(SPANS)?;
        let mut previous: f64 = 0.0;
        for _ in 0..count {
            let next = Span::read(input)?;
            if next.start + 1e-9 < previous {
                return Err(CodecError::InvalidValue);
            }
            previous = next.end;
        }
        nonnegative(input)?;
        nonnegative(input)?;
        Ok(())
    }
    fn apply(&mut self, input: &mut Reader<'_>) -> Result<()> {
        replay_fields::restore_deque(&mut self.history, SPANS, input)?;
        self.input_points.apply(input)?;
        self.converted_until.apply(input)
    }
}
checked_state!(
    RetentionClassEffects {
        state: [
            input_points,
            retained_source_points,
            raw_points,
            aggregate_points,
            stored_bytes,
            background_reads,
            background_writes,
            pending_points,
            boundary_error_bytes
        ],
        fixed: []
    },
    |_this, input| {
        for _ in 0..9 {
            nonnegative(input)?;
        }
        Ok(())
    }
);
impl State for RetentionState {
    fn save(&self, out: &mut Writer<'_>) -> Result<()> {
        let Self {
            classes,
            effects,
            last_end,
            conversion_cpu_s,
            conversion_disk_bytes,
            violations: _,
        } = self;
        out.length(classes.len(), classes.len())?;
        for class in classes {
            out.boolean(class.is_some())?;
            if let Some(class) = class {
                class.save(out)?;
            }
        }
        effects.save(out)?;
        last_end.save(out)?;
        conversion_cpu_s.save(out)?;
        conversion_disk_bytes.save(out)
    }
    fn validate(&self, input: &mut Reader<'_>) -> Result<()> {
        if input.length(self.classes.len())? != self.classes.len() {
            return Err(CodecError::InvalidValue);
        }
        for class in &self.classes {
            if input.boolean()? != class.is_some() {
                return Err(CodecError::InvalidValue);
            }
            if let Some(class) = class {
                class.validate(input)?;
            }
        }
        self.effects.validate(input)?;
        for _ in 0..3 {
            nonnegative(input)?;
        }
        Ok(())
    }
    fn apply(&mut self, input: &mut Reader<'_>) -> Result<()> {
        if input.length(self.classes.len())? != self.classes.len() {
            return Err(CodecError::InvalidValue);
        }
        for class in &mut self.classes {
            if input.boolean()? != class.is_some() {
                return Err(CodecError::InvalidValue);
            }
            if let Some(class) = class {
                class.apply(input)?;
            }
        }
        self.effects.apply(input)?;
        self.last_end.apply(input)?;
        self.conversion_cpu_s.apply(input)?;
        self.conversion_disk_bytes.apply(input)
    }
}
