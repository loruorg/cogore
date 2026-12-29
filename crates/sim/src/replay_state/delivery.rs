use super::{RetryObservation, RetryWheel, SubscriberDelivery};
use crate::replay_codec::{CodecError, Reader, Result, Writer};
use crate::replay_fields::{self, State, Value, state_fields};

impl Value for RetryObservation {
    fn write(self, out: &mut Writer<'_>) -> Result<()> {
        let Self { after_ticks, count } = self;
        out.u32(u32::try_from(after_ticks).map_err(|_| CodecError::InvalidValue)?)?;
        out.f64(count)
    }
    fn read(input: &mut Reader<'_>) -> Result<Self> {
        let after_ticks = input.u32()? as usize;
        let count = input.f64()?;
        if !count.is_finite() || count < 0.0 {
            return Err(CodecError::InvalidValue);
        }
        Ok(Self { after_ticks, count })
    }
}

impl State for RetryWheel {
    fn save(&self, out: &mut Writer<'_>) -> Result<()> {
        let Self {
            slots,
            ages,
            cursor,
            horizon: _,
            active,
            active_ages,
            policy: _,
            rng,
            completed,
            exhausted,
            attempts,
            observed,
            due_retries,
        } = self;
        replay_fields::save_sparse_f64(slots, out)?;
        replay_fields::save_sparse_f64(ages, out)?;
        cursor.save(out)?;
        active.save(out)?;
        active_ages.save(out)?;
        rng.save(out)?;
        completed.save(out)?;
        exhausted.save(out)?;
        attempts.save(out)?;
        replay_fields::write_values(observed, observed.capacity(), out)?;
        due_retries.save(out)
    }
    fn validate(&self, input: &mut Reader<'_>) -> Result<()> {
        replay_fields::validate_sparse_f64_checked(self.slots.len(), input, |input| {
            nonnegative(input).map(|_| ())
        })?;
        replay_fields::validate_sparse_f64_checked(self.ages.len(), input, |input| {
            nonnegative(input).map(|_| ())
        })?;
        replay_fields::read_index(input, self.horizon)?;
        replay_fields::nonnegative_fixed(input, self.active.len())?;
        replay_fields::nonnegative_fixed(input, self.active_ages.len())?;
        self.rng.validate(input)?;
        for _ in 0..3 {
            nonnegative(input)?;
        }
        let count = input.length(self.observed.capacity())?;
        for _ in 0..count {
            let record = RetryObservation::read(input)?;
            if record.after_ticks == 0 || record.after_ticks >= self.horizon {
                return Err(CodecError::InvalidValue);
            }
        }
        nonnegative(input)?;
        Ok(())
    }
    fn apply(&mut self, input: &mut Reader<'_>) -> Result<()> {
        replay_fields::restore_sparse_f64(&mut self.slots, input)?;
        replay_fields::restore_sparse_f64(&mut self.ages, input)?;
        self.cursor.apply(input)?;
        self.active.apply(input)?;
        self.active_ages.apply(input)?;
        self.rng.apply(input)?;
        self.completed.apply(input)?;
        self.exhausted.apply(input)?;
        self.attempts.apply(input)?;
        let capacity = self.observed.capacity();
        replay_fields::restore_values(&mut self.observed, capacity, input)?;
        self.due_retries.apply(input)
    }
}

fn nonnegative(input: &mut Reader<'_>) -> Result<f64> {
    let value = input.f64()?;
    if value.is_finite() && value >= 0.0 {
        Ok(value)
    } else {
        Err(CodecError::InvalidValue)
    }
}

state_fields!(
    SubscriberDelivery {
        state: [
            delivered,
            published,
            missing,
            offline_pending,
            retry_pending
        ],
        fixed: [subscribers, offline, reconnect_at, qos, retained]
    },
    |_this, input| {
        for _ in 0..5 {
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

    fn identity() -> Identity {
        Identity {
            run: [8; 32],
            board_state: 0,
            tick: 50,
        }
    }
    fn save(value: &impl State, output: &mut StateBuffer) {
        output.encode(identity(), |out| value.save(out)).unwrap();
    }
    fn load(value: &mut impl State, bytes: &StateBuffer) {
        let view = StateView::open(bytes.bytes(), &identity().run, bytes.capacity()).unwrap();
        restore(value, view.reader()).unwrap();
    }
    #[test]
    fn retry_wheel_keeps_rng_mass_ages_cursor_and_observed_future() {
        let policy = super::super::RetryPolicy {
            retries: 4,
            base_ms: 50.0,
            maximum_ms: 500.0,
            kind: cogore_content::BackoffKind::Exponential,
            jitter: 0.4,
            dt: 0.01,
        };
        let mut wheel = RetryWheel::new(policy, 173, "caller").unwrap();
        let mut target = RetryWheel::new(policy, 173, "caller").unwrap();
        wheel.enable_observer();
        target.enable_observer();
        let mut left = StateBuffer::new(20_000).unwrap();
        let mut right = StateBuffer::new(20_000).unwrap();
        for tick in 0..250 {
            wheel.begin();
            wheel.originals(17.0 / 3.0);
            wheel.finish_with_latency(0.7, 31.0);
            if tick % 31 == 0 {
                save(&wheel, &mut left);
                load(&mut target, &left);
            } else {
                target.begin();
                target.originals(17.0 / 3.0);
                target.finish_with_latency(0.7, 31.0);
            }
            save(&wheel, &mut left);
            save(&target, &mut right);
            assert_eq!(left.bytes(), right.bytes());
            assert_eq!(wheel.pending().to_bits(), target.pending().to_bits());
        }
    }
    #[test]
    fn retained_offline_and_retry_delivery_restore_before_reconnect() {
        let mut source = SubscriberDelivery::new(200_000.0, 0.05, 10.0, 1, true);
        let mut target = SubscriberDelivery::new(200_000.0, 0.05, 10.0, 1, true);
        source.tick(0.0, 1.0, 0.1, true, 100_000.0);
        let mut left = StateBuffer::new(512).unwrap();
        let mut right = StateBuffer::new(512).unwrap();
        save(&source, &mut left);
        load(&mut target, &left);
        for tick in 1..150 {
            let now = f64::from(tick) / 10.0;
            let connected = !(5.0..7.0).contains(&now);
            assert_eq!(
                source.tick(now, 0.0, 0.1, connected, 20_000.0).to_bits(),
                target.tick(now, 0.0, 0.1, connected, 20_000.0).to_bits()
            );
            save(&source, &mut left);
            save(&target, &mut right);
            assert_eq!(left.bytes(), right.bytes());
        }
    }
}
