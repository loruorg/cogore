//! Time-based control loops. A scale request cannot add capacity before boot completes.
#[cfg(feature = "replay-state")]
#[path = "replay_state/control.rs"]
mod replay_state;
#[derive(Clone, Copy, Debug)]
pub(crate) struct BreakerPolicy {
    pub threshold: f64,
    pub window: f64,
    pub cooldown: f64,
}
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum BreakerState {
    #[default]
    Closed,
    Open,
    HalfOpen,
}
#[derive(Clone, Debug, Default)]
pub(crate) struct Breaker {
    pub state: BreakerState,
    errors: f64,
    samples: f64,
    until: f64,
}
impl Breaker {
    pub fn advance(&mut self, now: f64) {
        if self.state == BreakerState::Open && now >= self.until {
            self.state = BreakerState::HalfOpen;
            self.errors = 0.0;
            self.samples = 0.0;
        }
    }
    pub fn allowance(&self, requests: f64) -> f64 {
        match self.state {
            BreakerState::Closed => 1.0,
            BreakerState::Open => 0.0,
            BreakerState::HalfOpen => (1.0 / requests.max(1.0)).min(1.0),
        }
    }
    pub fn observe(&mut self, now: f64, dt: f64, errors: f64, samples: f64, policy: BreakerPolicy) {
        let decay = libm::exp(-dt / policy.window.max(dt));
        self.errors = self.errors * decay + errors;
        self.samples = self.samples * decay + samples;
        match self.state {
            BreakerState::HalfOpen if samples > 0.0 => {
                if errors == 0.0 {
                    self.state = BreakerState::Closed;
                    self.errors = 0.0;
                    self.samples = 0.0;
                } else {
                    self.state = BreakerState::Open;
                    self.until = now + policy.cooldown;
                }
            }
            BreakerState::Closed
                if self.samples >= 5.0 && self.errors / self.samples > policy.threshold =>
            {
                self.state = BreakerState::Open;
                self.until = now + policy.cooldown;
            }
            _ => {}
        }
    }
}
#[derive(Clone, Copy, Debug)]
pub(crate) struct ScalePolicy {
    pub minimum: f64,
    pub maximum: f64,
    pub target: f64,
    pub boot: f64,
    pub cooldown: f64,
}
#[derive(Clone, Debug)]
pub(crate) struct Autoscaler {
    pub replicas: f64,
    pending: f64,
    ready_at: f64,
    cooldown_until: f64,
    pub replica_seconds: f64,
}
impl Autoscaler {
    pub fn new(replicas: f64) -> Self {
        Self {
            replicas,
            pending: replicas,
            ready_at: f64::MAX,
            cooldown_until: 0.0,
            replica_seconds: 0.0,
        }
    }
    pub fn tick(&mut self, now: f64, dt: f64, utilization: f64, policy: ScalePolicy) -> f64 {
        let before = self.replicas;
        if now >= self.ready_at {
            self.replicas = self.pending.min(policy.maximum).max(1.0);
            self.ready_at = f64::MAX;
            self.cooldown_until = now + policy.cooldown;
        }
        if now >= self.cooldown_until && self.ready_at == f64::MAX {
            let desired = libm::ceil(self.replicas * utilization / policy.target.max(0.01))
                .clamp(policy.minimum.min(policy.maximum), policy.maximum);
            if desired > self.replicas {
                self.pending = desired;
                self.ready_at = now + policy.boot;
            } else if desired < self.replicas && utilization < policy.target * 0.5 {
                self.replicas = desired;
                self.pending = desired;
                self.cooldown_until = now + policy.cooldown;
            }
        }
        self.replica_seconds += self.replicas.max(self.pending) * dt;
        self.replicas / before.max(1.0)
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn scale_out_waits_for_boot_and_obeys_the_limit() {
        let mut scale = Autoscaler::new(1.0);
        let policy = ScalePolicy {
            minimum: 1.0,
            maximum: 3.0,
            target: 0.7,
            boot: 30.0,
            cooldown: 60.0,
        };
        scale.tick(0.0, 0.1, 4.0, policy);
        scale.tick(29.9, 0.1, 4.0, policy);
        assert_eq!(scale.replicas, 1.0);
        scale.tick(30.0, 0.1, 4.0, policy);
        assert_eq!(scale.replicas, 3.0);
        assert!(scale.replica_seconds > 0.6);
    }
    #[test]
    fn breaker_opens_then_requires_a_good_probe() {
        let mut breaker = Breaker::default();
        let policy = BreakerPolicy {
            threshold: 0.5,
            window: 10.0,
            cooldown: 2.0,
        };
        breaker.observe(0.0, 0.1, 10.0, 10.0, policy);
        assert_eq!(breaker.allowance(100.0), 0.0);
        breaker.advance(2.0);
        assert_eq!(breaker.state, BreakerState::HalfOpen);
        assert_eq!(breaker.allowance(100.0), 0.01);
        breaker.observe(2.0, 0.1, 0.0, 1.0, policy);
        assert_eq!(breaker.state, BreakerState::Closed);
    }
}
