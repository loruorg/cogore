use super::{Autoscaler, Breaker, BreakerState};
use crate::replay_codec::{CodecError, Reader, Result, Writer};
use crate::replay_fields::{State, Value, nonnegative, state_fields};

impl Value for BreakerState {
    fn write(self, out: &mut Writer<'_>) -> Result<()> {
        out.u8(match self {
            Self::Closed => 0,
            Self::Open => 1,
            Self::HalfOpen => 2,
        })
    }
    fn read(input: &mut Reader<'_>) -> Result<Self> {
        match input.u8()? {
            0 => Ok(Self::Closed),
            1 => Ok(Self::Open),
            2 => Ok(Self::HalfOpen),
            _ => Err(CodecError::InvalidValue),
        }
    }
}
impl State for BreakerState {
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
state_fields!(
    Breaker {
        state: [state, errors, samples, until],
        fixed: []
    },
    |this, input| {
        this.state.validate(input)?;
        for _ in 0..3 {
            nonnegative(input)?;
        }
        Ok(())
    }
);
state_fields!(
    Autoscaler {
        state: [replicas, pending, ready_at, cooldown_until, replica_seconds],
        fixed: []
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

    fn id() -> Identity {
        Identity {
            run: [3; 32],
            board_state: 0,
            tick: 50,
        }
    }
    fn bytes(value: &impl State) -> StateBuffer {
        let mut out = StateBuffer::new(512).unwrap();
        out.encode(id(), |out| value.save(out)).unwrap();
        out
    }
    fn load(value: &mut impl State, input: &StateBuffer) {
        let view = StateView::open(input.bytes(), &id().run, 512).unwrap();
        restore(value, view.reader()).unwrap();
    }
    #[test]
    fn pending_boot_and_open_probe_restore_the_exact_future() {
        let policy = super::super::ScalePolicy {
            minimum: 1.0,
            maximum: 8.0,
            target: 0.7,
            boot: 2.0,
            cooldown: 3.0,
        };
        let mut scale = Autoscaler::new(1.0);
        scale.tick(0.0, 0.1, 2.0, policy);
        let saved = bytes(&scale);
        let mut restored = Autoscaler::new(1.0);
        load(&mut restored, &saved);
        for tick in 1..100 {
            let now = f64::from(tick) * 0.1;
            assert_eq!(
                scale.tick(now, 0.1, 0.2, policy).to_bits(),
                restored.tick(now, 0.1, 0.2, policy).to_bits()
            );
            assert_eq!(bytes(&scale).bytes(), bytes(&restored).bytes());
        }
        let policy = super::super::BreakerPolicy {
            threshold: 0.5,
            window: 5.0,
            cooldown: 2.0,
        };
        let mut breaker = Breaker::default();
        breaker.observe(0.0, 0.1, 10.0, 10.0, policy);
        let saved = bytes(&breaker);
        let mut restored = Breaker::default();
        load(&mut restored, &saved);
        for tick in 1..50 {
            let now = f64::from(tick) * 0.1;
            breaker.advance(now);
            restored.advance(now);
            assert_eq!(
                breaker.allowance(100.0).to_bits(),
                restored.allowance(100.0).to_bits()
            );
            let errors = if tick < 30 { 1.0 } else { 0.0 };
            breaker.observe(now, 0.1, errors, 1.0, policy);
            restored.observe(now, 0.1, errors, 1.0, policy);
            assert_eq!(bytes(&breaker).bytes(), bytes(&restored).bytes());
        }
    }
}
