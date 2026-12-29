//! Delayed delivery cohorts. A cohort contains request mass, not one object per request.
#[cfg(feature = "replay-state")]
#[path = "replay_state/delivery.rs"]
mod replay_state;
use crate::rng::Stream;

#[derive(Clone, Copy, Debug)]
pub(crate) struct RetryPolicy {
    pub retries: usize,
    pub base_ms: f64,
    pub maximum_ms: f64,
    pub kind: cogore_content::BackoffKind,
    pub jitter: f64,
    pub dt: f64,
}

#[derive(Clone, Debug)]
pub(crate) struct RetryWheel {
    slots: Vec<f64>,
    ages: Vec<f64>,
    cursor: usize,
    horizon: usize,
    pub active: Vec<f64>,
    active_ages: Vec<f64>,
    policy: RetryPolicy,
    rng: Stream,
    pub completed: f64,
    pub exhausted: f64,
    pub attempts: f64,
    /// Actual scheduled cohorts for the optional display observer.
    pub observed: Vec<RetryObservation>,
    pub due_retries: f64,
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct RetryObservation {
    pub after_ticks: usize,
    pub count: f64,
}

impl RetryWheel {
    pub fn new(policy: RetryPolicy, seed: u64, id: &str) -> Result<Self, &'static str> {
        if policy.retries > 100
            || policy.dt <= 0.0
            || policy.base_ms < 0.0
            || policy.maximum_ms < 0.0
        {
            return Err("Retry policy is outside the supported bounds.");
        }
        let horizon = if policy.retries == 0 {
            2
        } else {
            (libm::ceil(
                policy.maximum_ms * (1.0 + policy.jitter.clamp(0.0, 1.0)) / (policy.dt * 1000.0),
            ) as usize)
                .saturating_add(2)
        };
        let cells = horizon
            .checked_mul(policy.retries + 1)
            .ok_or("Retry state is too large.")?;
        if cells > 1_000_000 {
            return Err("Retry state needs more than sixteen MB for one traffic class.");
        }
        Ok(Self {
            slots: vec![0.0; cells],
            ages: vec![0.0; cells],
            cursor: 0,
            horizon,
            active: vec![0.0; policy.retries + 1],
            active_ages: vec![0.0; policy.retries + 1],
            policy,
            rng: Stream::new(seed, id, "delivery-retry"),
            completed: 0.0,
            exhausted: 0.0,
            attempts: 0.0,
            observed: vec![],
            due_retries: 0.0,
        })
    }

    pub fn enable_observer(&mut self) {
        let cohorts = if self.policy.jitter > 0.0 { 16 } else { 1 };
        self.observed = Vec::with_capacity(self.policy.retries * cohorts);
    }

    /// Read due retries before the fluid layer computes this tick's service.
    pub fn begin(&mut self) -> f64 {
        let width = self.active.len();
        let start = self.cursor * width;
        self.active
            .copy_from_slice(&self.slots[start..start + width]);
        self.active_ages
            .copy_from_slice(&self.ages[start..start + width]);
        self.slots[start..start + width].fill(0.0);
        self.ages[start..start + width].fill(0.0);
        let retries = self.active.iter().sum::<f64>();
        self.due_retries = retries;
        self.attempts += retries;
        retries
    }

    pub fn originals(&mut self, requests: f64) {
        self.active[0] += requests.max(0.0);
    }

    /// A failed cohort returns after its own backoff. Exhausted requests remain explicit.
    pub fn age(&self, attempt: usize) -> f64 {
        self.active_ages[attempt] / self.active[attempt].max(0.000_001)
    }

    pub fn finish_with_latency(&mut self, success: f64, failure_latency_ms: f64) -> f64 {
        self.observed.clear();
        let success = success.clamp(0.0, 1.0);
        let mut exhausted = 0.0;
        for attempt in 0..self.active.len() {
            let requests = self.active[attempt];
            self.completed += requests * success;
            let failed = requests * (1.0 - success);
            if attempt == self.policy.retries {
                exhausted += failed;
                continue;
            }
            let backoff = match self.policy.kind {
                cogore_content::BackoffKind::None => 0.0,
                cogore_content::BackoffKind::Fixed => self.policy.base_ms,
                cogore_content::BackoffKind::Linear => self.policy.base_ms * (attempt + 1) as f64,
                cogore_content::BackoffKind::Exponential => {
                    self.policy.base_ms * libm::pow(2.0, attempt as f64)
                }
            }
            .min(self.policy.maximum_ms);
            let cohorts = if self.policy.jitter > 0.0 { 16 } else { 1 };
            for _ in 0..cohorts {
                let delay = backoff
                    * (1.0 + self.policy.jitter.clamp(0.0, 1.0) * (self.rng.uniform() * 2.0 - 1.0));
                let ticks = (libm::ceil(delay / (self.policy.dt * 1000.0)) as usize)
                    .max(1)
                    .min(self.horizon - 1);
                let slot = (self.cursor + ticks) % self.horizon;
                let cell = slot * self.active.len() + attempt + 1;
                let weight = failed / cohorts as f64;
                if weight > 0.0 && self.observed.len() < self.observed.capacity() {
                    self.observed.push(RetryObservation {
                        after_ticks: ticks,
                        count: weight,
                    });
                }
                self.slots[cell] += weight;
                self.ages[cell] += weight
                    * (self.age(attempt)
                        + failure_latency_ms
                        + ticks as f64 * self.policy.dt * 1000.0);
            }
        }
        self.active.fill(0.0);
        self.active_ages.fill(0.0);
        self.cursor = (self.cursor + 1) % self.horizon;
        self.exhausted += exhausted;
        exhausted
    }

    pub fn pending(&self) -> f64 {
        self.slots.iter().sum::<f64>() + self.active.iter().sum::<f64>()
    }
}

#[derive(Clone, Debug)]
pub(crate) struct SubscriberDelivery {
    pub delivered: f64,
    pub published: f64,
    pub missing: f64,
    offline_pending: f64,
    retry_pending: f64,
    subscribers: f64,
    offline: f64,
    reconnect_at: f64,
    qos: u8,
    retained: bool,
}

impl SubscriberDelivery {
    pub fn new(subscribers: f64, offline: f64, reconnect_at: f64, qos: u8, retained: bool) -> Self {
        Self {
            delivered: 0.0,
            published: 0.0,
            missing: 0.0,
            offline_pending: 0.0,
            retry_pending: 0.0,
            subscribers,
            offline: offline.clamp(0.0, 1.0),
            reconnect_at,
            qos,
            retained,
        }
    }

    /// The workload sends state commands. Offline subscribers start their subscription at reconnect.
    pub fn tick(
        &mut self,
        now: f64,
        commands: f64,
        loss: f64,
        connected: bool,
        capacity: f64,
    ) -> f64 {
        self.published += commands;
        let disconnected = if now < self.reconnect_at {
            self.offline
        } else {
            0.0
        };
        let online = commands * self.subscribers * (1.0 - disconnected);
        let offline = commands * self.subscribers * disconnected;
        if self.retained {
            self.offline_pending =
                (self.offline_pending + offline).min(self.subscribers * self.offline);
        } else {
            self.missing += offline;
        }
        let ready = if connected {
            std::mem::take(&mut self.retry_pending)
                + if now >= self.reconnect_at {
                    std::mem::take(&mut self.offline_pending)
                } else {
                    0.0
                }
        } else {
            0.0
        };
        let offered = online + ready;
        let attempts = offered.min(capacity.max(0.0));
        if self.qos > 0 {
            self.retry_pending += offered - attempts;
        } else {
            self.missing += offered - attempts;
        }
        let failed = attempts * if connected { loss.clamp(0.0, 1.0) } else { 1.0 };
        self.delivered += attempts - failed;
        if self.qos > 0 {
            self.retry_pending += failed;
        } else {
            self.missing += failed;
        }
        attempts
    }

    pub fn pending(&self) -> f64 {
        self.offline_pending + self.retry_pending
    }
    pub fn final_missing(&self) -> f64 {
        self.missing + self.pending()
    }
}
