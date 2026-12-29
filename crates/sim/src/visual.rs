//! Visual observations and binary display packets. These values never enter the run hash.
#[path = "visual/packet.rs"]
pub mod packet;

use super::{Engine, quantize};
use crate::{PulseDirection, PulseKind, PulseOutcome, PulseSpawn, StreamDensity};
use cogore_content::{BehaviourKind, Protocol, TrafficClass};

fn kind(class: &TrafficClass, protocol: Protocol, read: bool) -> PulseKind {
    if class.output_tokens > 0 {
        return PulseKind::Token;
    }
    match protocol {
        Protocol::Websocket | Protocol::Sse | Protocol::Webrtc | Protocol::Udp => PulseKind::Stream,
        Protocol::Amqp | Protocol::Kafka | Protocol::Mqtt | Protocol::Gossip => PulseKind::Event,
        _ if read => PulseKind::Read,
        _ => PulseKind::Write,
    }
}

impl Engine {
    /// Offered link attempts/s for the last completed tick, including zero rates.
    /// The caller can reserve `density_capacity()` once and reuse this vector.
    pub fn write_densities(&self, target: &mut Vec<StreamDensity>) {
        target.clear();
        let now = self.frame.tick as f64 * self.input.level.time.tick_seconds;
        let allowance = self
            .input
            .options
            .visual_budget
            .per_connection_per_second
            .min(24) as f64;
        for (index, link) in self.links.iter().enumerate() {
            let outcome = if link.model.cut {
                PulseOutcome::Dropped
            } else if self.parts[link.model.to].unavailable_until() > now {
                PulseOutcome::Error
            } else {
                PulseOutcome::Ok
            };
            for (class, traffic) in self.input.level.traffic.classes.iter().enumerate() {
                let total = link.rates[class].max(0.0);
                let read = link.read_rates[class].clamp(0.0, total);
                let read_kind = kind(traffic, link.model.protocol.id, true);
                let write_kind = kind(traffic, link.model.protocol.id, false);
                let rates = if read_kind == write_kind {
                    [(read_kind, total), (write_kind, 0.0)]
                } else {
                    [(read_kind, read), (write_kind, total - read)]
                };
                let count = if read_kind == write_kind { 1 } else { 2 };
                for (kind, rate) in rates.into_iter().take(count) {
                    target.push(StreamDensity {
                        tick: self.frame.tick,
                        connection: self.link_layout[index] as u16,
                        class: class as u16,
                        density: quantize((rate / allowance.max(1.0)).min(1.0)),
                        outcome,
                        kind,
                        dir: PulseDirection::Request,
                        rate,
                        flags: 0,
                    });
                }
            }
        }
    }

    /// Maximum live density count for any one board in this run.
    pub fn density_capacity(&self) -> usize {
        self.input
            .checkpoints
            .iter()
            .map(|c| c.board.connections.len())
            .fold(self.input.board.connections.len(), usize::max)
            * self.input.level.traffic.classes.len()
            * 2
    }

    pub(super) fn emit_visual(&mut self, now: f64, dt: f64) {
        self.visual_frame.pulses.clear();
        let mut densities = std::mem::take(&mut self.visual_frame.densities);
        self.write_densities(&mut densities);
        self.visual_frame.densities = densities;
        let display_dt = dt.min(0.1);
        let mut remaining = libm::floor(
            self.input.options.visual_budget.global_per_second.min(1200) as f64 * display_dt,
        ) as usize;
        for (index, link) in self.links.iter_mut().enumerate() {
            let rate: f64 = link.rates.iter().sum();
            if rate <= 0.0 {
                continue;
            }
            let allowance = self
                .input
                .options
                .visual_budget
                .per_connection_per_second
                .min(24) as f64;
            link.visual_credit += rate.min(allowance) * display_dt;
            let wanted = libm::floor(link.visual_credit) as usize;
            link.visual_credit -= wanted as f64;
            let count = wanted.min(remaining);
            let start = self.visual_frame.pulses.len();
            let source = &self.parts[link.model.from];
            let target = &self.parts[link.model.to];
            while self.visual_frame.pulses.len() - start < count {
                // Use only the independent display RNG. Draw the real class mix.
                let mut choice = link.visual_rng.uniform() * rate;
                let mut class = link.rates.len() - 1;
                for (candidate, amount) in link.rates.iter().enumerate() {
                    choice -= amount;
                    if choice < 0.0 {
                        class = candidate;
                        break;
                    }
                }
                let read = link.visual_rng.uniform()
                    < (link.read_rates[class] / link.rates[class].max(1e-12)).clamp(0.0, 1.0);
                let kind = kind(
                    &self.input.level.traffic.classes[class],
                    link.model.protocol.id,
                    read,
                );
                let transport =
                    (link.model.class_latency_ms[class] + link.latency_penalty_ms).max(0.000_001);
                let dropped = link.model.cut || link.visual_rng.uniform() < link.drop;
                let failed = target.unavailable_until() > now
                    || link.visual_rng.uniform() < target.drop[class];
                let outcome = if dropped {
                    PulseOutcome::Dropped
                } else if failed {
                    PulseOutcome::Error
                } else {
                    PulseOutcome::Ok
                };
                let hit = read
                    && target.cache.is_some()
                    && link.visual_rng.uniform() < target.cache_effects[class].hit_ratio;
                let retry = self.classes[class]
                    .retry
                    .as_ref()
                    .filter(|_| self.classes[class].source == Some(link.model.from));
                let relaunch = retry.is_some_and(|retry| {
                    link.visual_rng.uniform()
                        < retry.due_retries / self.classes[class].attempts.max(1e-12)
                });
                let scheduled = retry.and_then(|retry| {
                    let mut selected =
                        link.visual_rng.uniform() * self.classes[class].attempts.max(1e-12);
                    for observed in &retry.observed {
                        selected -= observed.count;
                        if selected < 0.0 {
                            return Some(now + observed.after_ticks as f64 * dt);
                        }
                    }
                    None
                });
                // An actual DB-to-DB write path can carry a replica copy. A grouped
                // replica with no board path never invents a trace here.
                let replica = !read
                    && source.replication.is_some()
                    && source.replication_effects[class].live_replicas > 1
                    && crate::board_check::text(
                        &self.input.board.parts[link.model.from].props,
                        "replication",
                        "async",
                    ) != "none"
                    && matches!(
                        target.model.kind,
                        BehaviourKind::SqlDb | BehaviourKind::KvDb
                    );
                let lag = replica.then(|| source.replication_effects[class].lag_s * 1000.0);
                let t0 = if relaunch {
                    now
                } else {
                    now + link.visual_rng.uniform() * dt
                } + lag.unwrap_or(0.0) / 1000.0;
                let flags = u8::from(hit) | (u8::from(replica) << 1) | (u8::from(relaunch) << 2);
                self.visual_frame.pulses.push(PulseSpawn {
                    connection: self.link_layout[index] as u16,
                    tick: self.tick,
                    t0,
                    speed: 1000.0 / transport,
                    class: class as u16,
                    size: 16,
                    outcome,
                    kind,
                    turn: if hit { 255 } else { 0 },
                    dir: PulseDirection::Request,
                    flags,
                    relaunch_at: None,
                    replica_lag_ms: lag,
                });
                if self.visual_frame.pulses.len() - start < count
                    && (outcome == PulseOutcome::Ok || scheduled.is_some())
                {
                    self.visual_frame.pulses.push(PulseSpawn {
                        connection: self.link_layout[index] as u16,
                        tick: self.tick,
                        t0: t0 + transport / 1000.0,
                        speed: 1000.0 / transport,
                        class: class as u16,
                        size: 16,
                        outcome: if scheduled.is_some() {
                            PulseOutcome::Retry
                        } else {
                            PulseOutcome::Ok
                        },
                        kind,
                        turn: if hit || scheduled.is_some() { 255 } else { 0 },
                        dir: PulseDirection::Response,
                        flags: u8::from(hit || scheduled.is_some()),
                        relaunch_at: scheduled,
                        replica_lag_ms: None,
                    });
                }
            }
            remaining -= self.visual_frame.pulses.len() - start;
        }
        if self.retain_visual && self.tick.is_multiple_of(self.visual_stride) {
            self.visual
                .pulses
                .extend_from_slice(&self.visual_frame.pulses);
            self.visual
                .densities
                .extend_from_slice(&self.visual_frame.densities);
        }
    }
}
