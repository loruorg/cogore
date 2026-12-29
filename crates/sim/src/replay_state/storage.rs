use super::{Batch, Compaction, SearchIndex, WorkLog};
use crate::replay_codec::{CodecError, Reader, Result, Writer};
use crate::replay_fields::{self, State, Value, state_fields};

fn nonnegative(input: &mut Reader<'_>) -> Result<f64> {
    let value = input.f64()?;
    if value.is_finite() && value >= 0.0 {
        Ok(value)
    } else {
        Err(CodecError::InvalidValue)
    }
}
impl Value for Batch {
    fn write(self, out: &mut Writer<'_>) -> Result<()> {
        let Self { start, end, count } = self;
        out.f64(start)?;
        out.f64(end)?;
        out.f64(count)
    }
    fn read(input: &mut Reader<'_>) -> Result<Self> {
        let value = Self {
            start: nonnegative(input)?,
            end: nonnegative(input)?,
            count: nonnegative(input)?,
        };
        if value.end < value.start {
            return Err(CodecError::InvalidValue);
        }
        Ok(value)
    }
}
impl State for WorkLog {
    fn save(&self, out: &mut Writer<'_>) -> Result<()> {
        let Self { batches, count } = self;
        replay_fields::write_deque(batches, 64, out)?;
        count.save(out)
    }
    fn validate(&self, input: &mut Reader<'_>) -> Result<()> {
        if self.batches.capacity() < 64 {
            return Err(CodecError::Capacity);
        }
        let length = input.length(64)?;
        let mut end = 0.0;
        for _ in 0..length {
            let batch = Batch::read(input)?;
            if batch.start + 1e-9 < end {
                return Err(CodecError::InvalidValue);
            }
            end = batch.end;
        }
        nonnegative(input)?;
        Ok(())
    }
    fn apply(&mut self, input: &mut Reader<'_>) -> Result<()> {
        replay_fields::restore_deque(&mut self.batches, 64, input)?;
        self.count.apply(input)
    }
}
state_fields!(
    Compaction {
        state: [debt_mb],
        fixed: [stall_mb, rewrite_factor, compaction_mb_s, disk_mb_s]
    },
    |_this, input| {
        nonnegative(input)?;
        Ok(())
    }
);
state_fields!(
    SearchIndex {
        state: [writes, processed, next_refresh, published],
        fixed: [refresh_s]
    },
    |this, input| {
        this.writes.validate(input)?;
        for _ in 0..3 {
            nonnegative(input)?;
        }
        Ok(())
    }
);

#[cfg(test)]
mod tests {
    use super::*;
    use crate::replay_codec::{Identity, StateBuffer, StateView};
    use crate::replay_fields::restore;
    fn id() -> Identity {
        Identity {
            run: [9; 32],
            board_state: 0,
            tick: 50,
        }
    }
    fn bytes(value: &impl State) -> StateBuffer {
        let mut out = StateBuffer::new(8192).unwrap();
        out.encode(id(), |out| value.save(out)).unwrap();
        out
    }
    fn load(value: &mut impl State, state: &StateBuffer) {
        let view = StateView::open(state.bytes(), &id().run, 8192).unwrap();
        restore(value, view.reader()).unwrap();
    }
    #[test]
    fn full_index_ring_preserves_stored_mass_and_refresh_progress() {
        let mut source = SearchIndex::new(0.3);
        for tick in 0..200 {
            source.tick(f64::from(tick) * 0.1, 0.1, 17.0 / 3.0, 1.0, tick < 30);
        }
        assert_eq!(source.writes.batches.len(), 64);
        // Stored mass is authoritative, even when a sum has a different last bit.
        source.writes.count = f64::from_bits(source.writes.count.to_bits() + 1);
        let mut target = SearchIndex::new(0.3);
        load(&mut target, &bytes(&source));
        for tick in 200..400 {
            let now = f64::from(tick) * 0.1;
            let a = source.tick(now, 0.1, 1.0, 12.0, true);
            let b = target.tick(now, 0.1, 1.0, 12.0, true);
            assert_eq!(a.pending.to_bits(), b.pending.to_bits());
            assert_eq!(a.lag_s.to_bits(), b.lag_s.to_bits());
            assert_eq!(bytes(&source).bytes(), bytes(&target).bytes());
        }
    }
    #[test]
    fn compaction_keeps_debt_across_restore_and_outage() {
        let mut source = Compaction::new(10.0, 500.0, 1024.0, 20.0, 50.0);
        source.advance(0.1, 10.0, source.budget(0.1, true));
        let mut target = Compaction::new(10.0, 500.0, 1024.0, 20.0, 50.0);
        load(&mut target, &bytes(&source));
        for tick in 0..100 {
            let available = !(10..30).contains(&tick);
            let a = source.budget(0.1, available);
            let b = target.budget(0.1, available);
            assert_eq!(a.foreground_mb_s.to_bits(), b.foreground_mb_s.to_bits());
            assert_eq!(a.write_mb_s.to_bits(), b.write_mb_s.to_bits());
            let writes = if available {
                a.write_mb_s.min(10.0)
            } else {
                0.0
            };
            source.advance(0.1, writes, a);
            target.advance(0.1, writes, b);
            assert_eq!(bytes(&source).bytes(), bytes(&target).bytes());
        }
    }
}
