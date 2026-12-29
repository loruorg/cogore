//! Exact grouped-replica state. Enabled only by replay-state.
use super::{
    Batch, ClassState, DelayLine, MAX_BATCHES, ReplicationClassEffects, ReplicationState, TimeLog,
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

impl Value for Batch {
    fn write(self, out: &mut Writer<'_>) -> Result<()> {
        let Self { start, end, rate } = self;
        out.f64(start)?;
        out.f64(end)?;
        out.f64(rate)
    }
    fn read(input: &mut Reader<'_>) -> Result<Self> {
        let start = nonnegative(input)?;
        let end = nonnegative(input)?;
        let rate = nonnegative(input)?;
        if end < start {
            return Err(CodecError::InvalidValue);
        }
        Ok(Self { start, end, rate })
    }
}
fn batches(input: &mut Reader<'_>, limit: usize, capacity: usize) -> Result<()> {
    let count = input.length(limit)?;
    if count > capacity {
        return Err(CodecError::Capacity);
    }
    let mut previous_end: f64 = 0.0;
    for _ in 0..count {
        let batch = Batch::read(input)?;
        let tolerance = 8.0 * f64::EPSILON * previous_end.abs().max(batch.start.abs()).max(1.0);
        if batch.start + tolerance < previous_end {
            return Err(CodecError::InvalidValue);
        }
        previous_end = batch.end;
    }
    Ok(())
}
impl State for DelayLine {
    fn save(&self, out: &mut Writer<'_>) -> Result<()> {
        let Self {
            batches,
            amount,
            limit,
        } = self;
        replay_fields::write_deque(batches, *limit, out)?;
        amount.save(out)
    }
    fn validate(&self, input: &mut Reader<'_>) -> Result<()> {
        if self.batches.capacity() < self.limit {
            return Err(CodecError::Capacity);
        }
        batches(input, self.limit, self.batches.capacity())?;
        nonnegative(input)?;
        Ok(())
    }
    fn apply(&mut self, input: &mut Reader<'_>) -> Result<()> {
        replay_fields::restore_deque(&mut self.batches, self.limit, input)?;
        self.amount.apply(input)
    }
}
impl State for TimeLog {
    fn save(&self, out: &mut Writer<'_>) -> Result<()> {
        let Self { batches, base, end } = self;
        replay_fields::write_deque(batches, MAX_BATCHES, out)?;
        base.save(out)?;
        end.save(out)
    }
    fn validate(&self, input: &mut Reader<'_>) -> Result<()> {
        if self.batches.capacity() < MAX_BATCHES {
            return Err(CodecError::Capacity);
        }
        batches(input, MAX_BATCHES, self.batches.capacity())?;
        let base = nonnegative(input)?;
        let end = nonnegative(input)?;
        if base > end + 1e-9 {
            return Err(CodecError::InvalidValue);
        }
        Ok(())
    }
    fn apply(&mut self, input: &mut Reader<'_>) -> Result<()> {
        replay_fields::restore_deque(&mut self.batches, MAX_BATCHES, input)?;
        self.base.apply(input)?;
        self.end.apply(input)
    }
}
checked_state!(
    ClassState {
        state: [
            log,
            applied,
            committed,
            read_version,
            branch_writes,
            branch_clock,
            primary_clock,
            fork_base,
            lost
        ],
        fixed: [collision, request_bytes, response_bytes]
    },
    |this, input| {
        this.log.validate(input)?;
        if input.length(this.applied.len())? != this.applied.len() {
            return Err(CodecError::InvalidValue);
        }
        for _ in &this.applied {
            nonnegative(input)?;
        }
        nonnegative(input)?;
        nonnegative(input)?;
        nonnegative(input)?;
        for _ in 0..2 {
            let clock = input.f64()?;
            if !clock.is_finite() && clock != f64::NEG_INFINITY {
                return Err(CodecError::InvalidValue);
            }
        }
        nonnegative(input)?;
        nonnegative(input)?;
        Ok(())
    }
);
checked_state!(
    ReplicationClassEffects {
        state: [
            accepted_writes,
            committed_writes,
            rejected_writes,
            read_available,
            read_attempts,
            read_replies,
            read_request_bytes,
            read_response_bytes,
            live_replicas,
            lag_s,
            write_delay_ms,
            lost_writes,
            stale_reads,
            read_your_writes_violations,
            split_brain_writes
        ],
        fixed: []
    },
    |_this, input| {
        for _ in 0..3 {
            nonnegative(input)?;
        }
        input.boolean()?;
        for _ in 0..4 {
            nonnegative(input)?;
        }
        if input.u32()? > 100 {
            return Err(CodecError::InvalidValue);
        }
        for _ in 0..6 {
            nonnegative(input)?;
        }
        Ok(())
    }
);
impl State for ReplicationState {
    fn save(&self, out: &mut Writer<'_>) -> Result<()> {
        let Self {
            classes,
            effects,
            versions,
            due_work,
            live,
            offsets,
            primary,
            sides,
            last_end,
            replicas,
            mode: _,
            read_quorum: _,
            write_quorum: _,
            lag: _,
            apply_delays: _,
            apply_rate: _,
            fencing: _,
            read_your_writes: _,
            monotonic_reads: _,
            durable: _,
            merge_conflicts: _,
        } = self;
        classes.save(out)?;
        effects.save(out)?;
        replay_fields::write_values(versions, *replicas, out)?;
        due_work.save(out)?;
        live.save(out)?;
        offsets.save(out)?;
        out.boolean(primary.is_some())?;
        if let Some(index) = primary {
            replay_fields::write_index(*index, *replicas, out)?;
        }
        sides.save(out)?;
        last_end.save(out)
    }
    fn validate(&self, input: &mut Reader<'_>) -> Result<()> {
        if self.versions.capacity() < self.replicas {
            return Err(CodecError::Capacity);
        }
        self.classes.validate(input)?;
        self.effects.validate(input)?;
        let count = input.length(self.replicas)?;
        if count > self.versions.capacity() {
            return Err(CodecError::Capacity);
        }
        for _ in 0..count {
            nonnegative(input)?;
        }
        if input.length(self.due_work.len())? != self.due_work.len() {
            return Err(CodecError::InvalidValue);
        }
        for _ in &self.due_work {
            nonnegative(input)?;
        }
        self.live.validate(input)?;
        if input.length(self.offsets.len())? != self.offsets.len() {
            return Err(CodecError::InvalidValue);
        }
        for _ in &self.offsets {
            finite(input)?;
        }
        if input.boolean()? {
            replay_fields::read_index(input, self.replicas)?;
        }
        self.sides.validate(input)?;
        nonnegative(input)?;
        Ok(())
    }
    fn apply(&mut self, input: &mut Reader<'_>) -> Result<()> {
        self.classes.apply(input)?;
        self.effects.apply(input)?;
        replay_fields::restore_values(&mut self.versions, self.replicas, input)?;
        self.due_work.apply(input)?;
        self.live.apply(input)?;
        self.offsets.apply(input)?;
        self.primary = if input.boolean()? {
            Some(replay_fields::read_index(input, self.replicas)?)
        } else {
            None
        };
        self.sides.apply(input)?;
        self.last_end.apply(input)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::replay_codec::{Identity, StateBuffer, StateView};

    fn identity() -> Identity {
        Identity {
            run: [19; 32],
            board_state: 0,
            tick: 700,
        }
    }
    fn save(value: &impl State) -> StateBuffer {
        let mut buffer = StateBuffer::new(1 << 17).unwrap();
        buffer.encode(identity(), |out| value.save(out)).unwrap();
        buffer
    }
    fn restore(target: &mut impl State, buffer: &StateBuffer) -> Result<()> {
        replay_fields::restore(
            target,
            StateView::open(buffer.bytes(), &[19; 32], 1 << 17)?.reader(),
        )
    }

    #[test]
    fn delay_line_preserves_ring_order_and_stored_amount_bits_at_capacity() {
        let mut source = DelayLine::with_capacity(64);
        for index in 0..700 {
            let start = index as f64 * 0.01;
            source.push(start, start + 0.01, 1.0 + (index % 13) as f64 / 7.0);
            if index > 300 && index % 3 == 0 {
                source.release(start - 1.0);
            }
        }
        assert_eq!(source.batches.len(), 64);
        // The accumulator is intentionally not the fold of the current spans.
        // A one-ULP residual models normal operation ordering; never recompute it.
        let sum: f64 = source.batches.iter().copied().map(Batch::amount).sum();
        source.amount = f64::from_bits(sum.to_bits() + 1);
        let mut target = DelayLine::with_capacity(64);
        let stored = save(&source);
        restore(&mut target, &stored).unwrap();
        assert_eq!(target.amount.to_bits(), source.amount.to_bits());
        assert_eq!(save(&target).bytes(), stored.bytes());
        assert_eq!(target.batches.capacity(), 64);
        for index in 700..1200 {
            let start = index as f64 * 0.01;
            let rate = 0.1 + (index % 17) as f64 / 11.0;
            for line in [&mut source, &mut target] {
                line.push(start, start + 0.01, rate);
            }
            assert_eq!(
                source.release(start - 0.6).to_bits(),
                target.release(start - 0.6).to_bits()
            );
            assert_eq!(source.pending().to_bits(), target.pending().to_bits());
            assert_eq!(save(&source).bytes(), save(&target).bytes());
        }
    }

    #[test]
    fn time_log_preserves_point_events_pruned_prefix_and_future_queries() {
        let mut source = TimeLog::new();
        for index in 0..800 {
            let start = index as f64 * 0.01;
            source.push(start, start + 0.01, 0.1 + (index % 19) as f64 / 13.0);
        }
        source.prune(0.3);
        source.append(Batch {
            start: 8.0,
            end: 8.0,
            rate: 0.123,
        });
        assert_eq!(source.batches.len(), MAX_BATCHES);
        let mut target = TimeLog::new();
        restore(&mut target, &save(&source)).unwrap();
        assert_eq!(target.batches.capacity(), MAX_BATCHES);
        for index in 800..1000 {
            let start = index as f64 * 0.01;
            let rate = 0.3 + (index % 7) as f64 / 11.0;
            source.push(start, start + 0.01, rate);
            target.push(start, start + 0.01, rate);
            for at in [start - 4.0, start - 0.17, start] {
                assert_eq!(source.through(at).to_bits(), target.through(at).to_bits());
            }
            assert_eq!(
                source.time_of(source.end - 0.1).map(f64::to_bits),
                target.time_of(target.end - 0.1).map(f64::to_bits)
            );
            let through = source.end - 2.0;
            source.prune(through);
            target.prune(through);
            assert_eq!(save(&source).bytes(), save(&target).bytes());
        }
    }

    #[test]
    fn short_clone_capacity_and_invalid_late_amount_fail_before_any_restore() {
        let mut source = DelayLine::with_capacity(64);
        source.push(0.0, 0.1, 0.3);
        let stored = save(&source);
        let mut short = source.clone();
        short.batches.shrink_to_fit();
        assert!(short.batches.capacity() < 64);
        assert_eq!(restore(&mut short, &stored), Err(CodecError::Capacity));
        let mut target = DelayLine::with_capacity(64);
        target.push(1.0, 2.0, 3.0);
        let before = save(&target);
        for (start, end, rate, amount) in [
            (0.0, 0.1, 1.0, f64::NAN),
            (0.2, 0.1, 1.0, 1.0),
            (0.0, 0.1, -1.0, 1.0),
        ] {
            let mut invalid = StateBuffer::new(1024).unwrap();
            invalid
                .encode(identity(), |out| {
                    out.u32(1)?;
                    out.f64(start)?;
                    out.f64(end)?;
                    out.f64(rate)?;
                    out.f64(amount)
                })
                .unwrap();
            assert_eq!(
                restore(&mut target, &invalid),
                Err(CodecError::InvalidValue)
            );
            assert_eq!(save(&target).bytes(), before.bytes());
        }
    }
}
