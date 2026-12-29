//! Exact saga policy, journal, physical effects and issued claims.
use super::{
    ActionKind, COHORTS, Claim, Cohort, Effects, MAX_COUNT, Policy, ReadyAction, SagaState,
};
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

fn count(input: &mut Reader<'_>) -> Result<f64> {
    let value = nonnegative(input)?;
    if value > MAX_COUNT {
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

impl Value for ActionKind {
    fn write(self, out: &mut Writer<'_>) -> Result<()> {
        out.u8(match self {
            Self::Forward => 0,
            Self::Compensate => 1,
        })
    }
    fn read(input: &mut Reader<'_>) -> Result<Self> {
        match input.u8()? {
            0 => Ok(Self::Forward),
            1 => Ok(Self::Compensate),
            _ => Err(CodecError::InvalidValue),
        }
    }
}
value_state!(ActionKind);
impl Value for Policy {
    fn write(self, out: &mut Writer<'_>) -> Result<()> {
        let Self {
            durable,
            compensate,
            idempotency,
        } = self;
        out.boolean(durable)?;
        out.boolean(compensate)?;
        out.boolean(idempotency)
    }
    fn read(input: &mut Reader<'_>) -> Result<Self> {
        Ok(Self {
            durable: input.boolean()?,
            compensate: input.boolean()?,
            idempotency: input.boolean()?,
        })
    }
}
value_state!(Policy);
impl Value for ReadyAction {
    fn write(self, out: &mut Writer<'_>) -> Result<()> {
        let Self {
            batch,
            step,
            kind,
            count,
            born,
        } = self;
        out.u64(batch)?;
        replay_fields::write_index(step, 16, out)?;
        kind.write(out)?;
        out.f64(count)?;
        out.f64(born)
    }
    fn read(input: &mut Reader<'_>) -> Result<Self> {
        let value = Self {
            batch: input.u64()?,
            step: replay_fields::read_index(input, 16)?,
            kind: ActionKind::read(input)?,
            count: count(input)?,
            born: nonnegative(input)?,
        };
        if value.batch == 0 || value.count == 0.0 {
            return Err(CodecError::InvalidValue);
        }
        Ok(value)
    }
}
value_state!(ReadyAction);
impl Value for Claim {
    fn write(self, out: &mut Writer<'_>) -> Result<()> {
        let Self { action, token } = self;
        action.write(out)?;
        out.u64(token)
    }
    fn read(input: &mut Reader<'_>) -> Result<Self> {
        let value = Self {
            action: ReadyAction::read(input)?,
            token: input.u64()?,
        };
        if value.token == 0 {
            return Err(CodecError::InvalidValue);
        }
        Ok(value)
    }
}
value_state!(Claim);
checked_state!(
    Effects {
        state: [
            forward_effects,
            compensation_effects,
            duplicates,
            completed,
            compensated,
            uncompensated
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
impl Value for Cohort {
    fn write(self, out: &mut Writer<'_>) -> Result<()> {
        let Self {
            id,
            count,
            born,
            step,
            kind,
            claim,
            journal,
            applied,
            undone,
            live,
        } = self;
        out.u64(id)?;
        out.f64(count)?;
        out.f64(born)?;
        replay_fields::write_index(step, 16, out)?;
        kind.write(out)?;
        claim.write(out)?;
        out.u16(journal)?;
        out.u16(applied)?;
        out.u16(undone)?;
        out.u16(live)
    }
    fn read(input: &mut Reader<'_>) -> Result<Self> {
        let value = Self {
            id: input.u64()?,
            count: count(input)?,
            born: nonnegative(input)?,
            step: replay_fields::read_index(input, 16)?,
            kind: ActionKind::read(input)?,
            claim: Option::<u64>::read(input)?,
            journal: input.u16()?,
            applied: input.u16()?,
            undone: input.u16()?,
            live: input.u16()?,
        };
        if value.id == 0 || value.count == 0.0 || value.claim == Some(0) {
            return Err(CodecError::InvalidValue);
        }
        Ok(value)
    }
}
impl State for SagaState {
    fn save(&self, out: &mut Writer<'_>) -> Result<()> {
        let Self {
            compensation: _,
            policy,
            cohorts,
            serial,
            admitted,
            totals,
            last_time,
            completion_time,
        } = self;
        policy.save(out)?;
        replay_fields::write_values(cohorts, COHORTS, out)?;
        serial.save(out)?;
        admitted.save(out)?;
        totals.save(out)?;
        last_time.save(out)?;
        completion_time.save(out)
    }
    fn validate(&self, input: &mut Reader<'_>) -> Result<()> {
        if self.cohorts.capacity() < COHORTS {
            return Err(CodecError::Capacity);
        }
        self.policy.validate(input)?;
        let cohort_count = input.length(COHORTS)?;
        let start = input.clone();
        let mut highest = 0;
        let allowed = if self.compensation.len() == 16 {
            u16::MAX
        } else {
            (1_u16 << self.compensation.len()) - 1
        };
        for index in 0..cohort_count {
            let next = Cohort::read(input)?;
            if next.step >= self.compensation.len()
                || (next.journal | next.applied | next.undone | next.live) & !allowed != 0
            {
                return Err(CodecError::InvalidValue);
            }
            let mut earlier = start.clone();
            for _ in 0..index {
                let previous = Cohort::read(&mut earlier)?;
                if previous.id == next.id
                    || previous.claim == Some(next.id)
                    || next.claim == Some(previous.id)
                    || next.claim.is_some() && next.claim == previous.claim
                {
                    return Err(CodecError::InvalidValue);
                }
            }
            if next.claim == Some(next.id) {
                return Err(CodecError::InvalidValue);
            }
            highest = highest.max(next.id).max(next.claim.unwrap_or(0));
        }
        if input.u64()? < highest {
            return Err(CodecError::InvalidValue);
        }
        count(input)?;
        self.totals.validate(input)?;
        let last = nonnegative(input)?;
        if nonnegative(input)? > last {
            return Err(CodecError::InvalidValue);
        }
        Ok(())
    }
    fn apply(&mut self, input: &mut Reader<'_>) -> Result<()> {
        self.policy.apply(input)?;
        replay_fields::restore_values(&mut self.cohorts, COHORTS, input)?;
        self.serial.apply(input)?;
        self.admitted.apply(input)?;
        self.totals.apply(input)?;
        self.last_time.apply(input)?;
        self.completion_time.apply(input)
    }
}
