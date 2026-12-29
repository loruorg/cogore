//! Exact cache state. Enabled only by the internal replay-state feature.
use super::{CacheClassEffects, CacheState, ClassState, Cohort};
use crate::replay_codec::{CodecError, Reader, Result, Writer};
use crate::replay_fields::State;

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
        finite(input)?;
    }
    Ok(())
}

checked_state!(
    Cohort {
        state: [mass, fresh, inserted, expires, stale_since],
        fixed: []
    },
    |_this, input| {
        let mass = nonnegative(input)?;
        let fresh = nonnegative(input)?;
        if fresh > mass + 1e-12 {
            return Err(CodecError::InvalidValue);
        }
        finite(input)?;
        finite(input)?;
        optional_time(input)
    }
);
checked_state!(
    CacheClassEffects {
        state: [
            hit_ratio,
            filtered_reads,
            forward_reads,
            forward_writes,
            background_reads,
            waiting_reads,
            wait_ms,
            stale_reads,
            stale_age_ms,
            pending_writes,
            lost_writes
        ],
        fixed: []
    },
    |_this, input| {
        for _ in 0..11 {
            nonnegative(input)?;
        }
        Ok(())
    }
);
checked_state!(
    ClassState {
        state: [
            capacity_hit,
            cohorts,
            hot_share,
            hot_cached,
            hot_fresh,
            hot_stale_since,
            hot_inserted,
            hot_expires,
            hot_fill,
            dirty,
            fills,
            lost
        ],
        fixed: [keys, alpha, entry_bytes, missing_ratio]
    },
    |this, input| {
        let capacity_hit = nonnegative(input)?;
        if capacity_hit > 1.0 {
            return Err(CodecError::InvalidValue);
        }
        this.cohorts.validate(input)?;
        let hot_share = nonnegative(input)?;
        if hot_share > 1.0 {
            return Err(CodecError::InvalidValue);
        }
        input.boolean()?;
        input.boolean()?;
        optional_time(input)?;
        finite(input)?;
        finite(input)?;
        optional_time(input)?;
        this.dirty.validate(input)?;
        this.fills.validate(input)?;
        nonnegative(input)?;
        Ok(())
    }
);
checked_state!(
    CacheState {
        state: [
            classes,
            effects,
            allocation,
            frequency_order,
            available,
            origin_available,
            fill_seconds,
            clock_offset,
            last_end
        ],
        fixed: [
            capacity_bytes,
            least_frequent,
            negative_caching,
            bloom_false_positive,
            filter_memory_mb,
            fill_locations,
            ttl,
            stale_window,
            coalescing,
            early_refresh,
            invalidate_on_write,
            write_policy
        ]
    },
    |this, input| {
        this.classes.validate(input)?;
        this.effects.validate(input)?;
        if input.length(this.allocation.len())? != this.allocation.len() {
            return Err(CodecError::InvalidValue);
        }
        for _ in &this.allocation {
            nonnegative(input)?;
        }
        let count = input.length(this.frequency_order.len())?;
        if count != this.frequency_order.len() {
            return Err(CodecError::InvalidValue);
        }
        let first = input.clone();
        for index in 0..count {
            let value = input.u32()? as usize;
            if value >= count {
                return Err(CodecError::InvalidValue);
            }
            let mut earlier = first.clone();
            for _ in 0..index {
                if earlier.u32()? as usize == value {
                    return Err(CodecError::InvalidValue);
                }
            }
        }
        input.boolean()?;
        input.boolean()?;
        let fill = nonnegative(input)?;
        if fill > 86400.0 {
            return Err(CodecError::InvalidValue);
        }
        finite(input)?;
        nonnegative(input)?;
        Ok(())
    }
);
