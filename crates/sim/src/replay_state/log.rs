//! Exact retained-log state for the disabled replay-state feature.
use super::{History, LogClassEffects, LogState, SPANS, Span};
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
fn fixed_numbers(input: &mut Reader<'_>, count: usize) -> Result<()> {
    if input.length(count)? != count {
        return Err(CodecError::InvalidValue);
    }
    for _ in 0..count {
        nonnegative(input)?;
    }
    Ok(())
}

impl Value for Span {
    fn write(self, out: &mut Writer<'_>) -> Result<()> {
        let Self {
            from,
            to,
            start,
            end,
            error,
        } = self;
        for value in [from, to, start, end, error] {
            out.f64(value)?;
        }
        Ok(())
    }
    fn read(input: &mut Reader<'_>) -> Result<Self> {
        let value = Self {
            from: nonnegative(input)?,
            to: nonnegative(input)?,
            start: nonnegative(input)?,
            end: nonnegative(input)?,
            error: nonnegative(input)?,
        };
        if value.to < value.from || value.end < value.start {
            return Err(CodecError::InvalidValue);
        }
        Ok(value)
    }
}
impl State for History {
    fn save(&self, out: &mut Writer<'_>) -> Result<()> {
        let Self {
            spans,
            position,
            retained_from,
            incoming,
            incoming_at,
            bytes_per_event: _,
            key_collision: _,
            duration_s: _,
        } = self;
        replay_fields::write_deque(spans, SPANS, out)?;
        position.save(out)?;
        retained_from.save(out)?;
        incoming.save(out)?;
        incoming_at.save(out)
    }
    fn validate(&self, input: &mut Reader<'_>) -> Result<()> {
        if self.spans.capacity() < SPANS {
            return Err(CodecError::Capacity);
        }
        let count = input.length(SPANS)?;
        let mut previous: Option<Span> = None;
        for _ in 0..count {
            let next = Span::read(input)?;
            if previous.is_some_and(|previous| {
                next.from < previous.to - 1e-9 || next.start < previous.end - 1e-9
            }) {
                return Err(CodecError::InvalidValue);
            }
            previous = Some(next);
        }
        let position = nonnegative(input)?;
        let retained_from = nonnegative(input)?;
        if retained_from > position + 1e-9 || previous.is_some_and(|last| last.to > position + 1e-9)
        {
            return Err(CodecError::InvalidValue);
        }
        nonnegative(input)?;
        optional_time(input)
    }
    fn apply(&mut self, input: &mut Reader<'_>) -> Result<()> {
        replay_fields::restore_deque(&mut self.spans, SPANS, input)?;
        self.position.apply(input)?;
        self.retained_from.apply(input)?;
        self.incoming.apply(input)?;
        self.incoming_at.apply(input)
    }
}
checked_state!(
    LogClassEffects {
        state: [
            completed,
            pending,
            oldest_age_s,
            out_of_order,
            lost,
            stored_bytes
        ],
        fixed: []
    },
    |_this, input| {
        for _ in 0..6 {
            nonnegative(input)?;
        }
        Ok(())
    }
);
checked_state!(
    LogState {
        state: [
            histories,
            cursors,
            group_completed,
            loss_pending,
            effects,
            now
        ],
        fixed: [groups, partitions, keyed, retention_s, retention_valid]
    },
    |this, input| {
        this.histories.validate(input)?;
        fixed_numbers(input, this.cursors.len())?;
        fixed_numbers(input, this.group_completed.len())?;
        fixed_numbers(input, this.loss_pending.len())?;
        this.effects.validate(input)?;
        nonnegative(input)?;
        Ok(())
    }
);
