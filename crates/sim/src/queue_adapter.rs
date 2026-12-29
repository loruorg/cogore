//! A queue acknowledgment ends the producer path. The accepted job remains
//! here until a physical consumer attempt completes or reaches a dead letter.
//! Each attempt uses the same CPU, disk and network path as ordinary traffic.
use super::*;

// Scratch lasts for one broker call. Queue effects do not change the rates,
// models, or links used by these folds during that call's class loop.
pub(super) struct WorkCache {
    cpu: Vec<f64>,
    bytes: Vec<f64>,
    bandwidth: Vec<f64>,
    #[cfg(test)]
    pub(super) enabled: bool,
}
impl WorkCache {
    pub(super) fn new(parts: usize, links: usize, enabled: bool) -> Self {
        Self {
            cpu: vec![0.0; if enabled { parts } else { 0 }],
            bytes: vec![0.0; if enabled { links } else { 0 }],
            bandwidth: vec![0.0; if enabled { links } else { 0 }],
            #[cfg(test)]
            enabled: true,
        }
    }
    fn enabled(&self) -> bool {
        #[cfg(test)]
        if !self.enabled {
            return false;
        }
        !self.cpu.is_empty()
    }
}

impl Engine {
    pub(super) fn advance_queue(
        &mut self,
        index: usize,
        now: f64,
        dt: f64,
    ) -> Result<(), SimError> {
        if self.parts[index].queues.is_empty() {
            return Ok(());
        }
        let props = &self.input.board.parts[index].props;
        let prefetch = number(props, "prefetch", 20.0) * number(props, "consumers", 1.0);
        let buffer = number(props, "bufferSize", 10_000.0);
        let backpressure = board_check::flag(props, "backpressure", false);
        let priority = board_check::flag(props, "priority", false);
        let fair = board_check::flag(props, "fairScheduling", false);
        let broker_up = self.parts[index].unavailable_until() <= now;
        for class in 0..self.classes.len() {
            if self
                .named_delivery
                .as_ref()
                .is_some_and(|adapter| adapter.handles(index, class))
            {
                continue;
            }
            if !broker_up {
                self.correctness.lost_writes += self.parts[index].queues[class].fail();
            }
            let proposed =
                self.parts[index].served[class] * dt * (1.0 - self.parts[index].drop[class]);
            let pending: f64 = self.parts[index]
                .queues
                .iter()
                .map(crate::queue_state::Queue::pending)
                .sum();
            let count = proposed.min((buffer - pending).max(0.0));
            // Foreground arrivals span this tick. Admission at its end does
            // not let the first job use time before it reached the broker.
            self.parts[index].queues[class].admit(now + dt, count)?;
            if proposed > 0.0 {
                if !backpressure {
                    // Without prompt backpressure, a full broker holds the
                    // rejected publisher request until its request timeout.
                    self.parts[index].queue_blocked[class] =
                        (1.0 - self.parts[index].drop[class]) * (1.0 - count / proposed);
                }
                self.parts[index].drop[class] =
                    1.0 - (1.0 - self.parts[index].drop[class]) * count / proposed;
            }
        }
        let highest = self.parts[index]
            .queues
            .iter()
            .enumerate()
            .filter(|(_, queue)| queue.pending() > 1e-9)
            .map(|(class, _)| self.input.level.traffic.classes[class].priority)
            .max()
            .unwrap_or(0);
        for class in 0..self.classes.len() {
            let pending = self.parts[index].queues[class].pending();
            let class_priority = self.input.level.traffic.classes[class].priority;
            self.parts[index].queue_service_weight[class] = if pending <= 1e-9 {
                0.0
            } else {
                match (priority, fair) {
                    (true, true) => f64::from(class_priority) + 1.0,
                    (true, false) => f64::from(class_priority == highest),
                    (false, true) => 1.0,
                    (false, false) => pending,
                }
            };
        }
        let total_weight: f64 = self.parts[index].queue_service_weight.iter().sum();
        let cache_work = self.queue_work.enabled();
        let mut first_class = true;
        for class in 0..self.classes.len() {
            let weight = self.parts[index].queue_service_weight[class] / total_weight.max(1e-9);
            if self
                .named_delivery
                .as_ref()
                .is_some_and(|adapter| adapter.handles(index, class))
            {
                continue;
            }
            self.queue_weights.fill(0.0);
            self.queue_path_time.fill(0.0);
            self.queue_weights[index] = 1.0;
            let broker = &self.parts[index];
            let admission_cpu: f64 = broker
                .rates
                .iter()
                .zip(&broker.model.cpu_ms)
                .map(|(rate, cpu)| rate * cpu)
                .sum();
            let broker_cpu =
                (broker.model.vcpu * broker.cpu_factor * 1000.0 - admission_cpu).max(0.0);
            let mut capacity = broker_cpu / broker.model.write_cpu_ms[class].max(1e-9);
            let broker_iops = broker.model.iops[class];
            if broker_iops > 0.0 {
                capacity = capacity.min(broker.model.disk_iops / broker_iops);
            }
            let mut success = 1.0;
            let mut latency: f64 = 0.0;
            let mut terminal = false;
            let mut path_up = broker_up;
            let mut workers = f64::MAX;
            for position in 0..self.order.len() {
                let source = self.order[position];
                let copies = self.queue_weights[source];
                if copies <= 0.0 {
                    continue;
                }
                let part = &self.parts[source];
                if source != index {
                    let cpu_per = part.model.write_cpu_ms[class].max(1e-9);
                    let other_cpu: f64 = if cache_work && !first_class {
                        self.queue_work.cpu[source]
                    } else {
                        let value = part
                            .rates
                            .iter()
                            .enumerate()
                            .map(|(c, rate)| rate * part.model.cpu_ms[c])
                            .sum();
                        if cache_work {
                            self.queue_work.cpu[source] = value;
                        }
                        value
                    };
                    let cpu = (part.model.vcpu * part.cpu_factor * 1000.0 - other_cpu).max(0.0);
                    let service_ms = part.model.median_ms[class] * part.slow;
                    let memory = (part.model.ram_mb / part.model.base_ram_mb.max(1e-9)).min(1.0);
                    let work_capacity = cpu / (cpu_per * part.slow).max(1e-9) * memory;
                    capacity = capacity.min(work_capacity / copies);
                    workers = workers.min(part.model.pool / copies);
                    let iops = part.model.iops[class];
                    if iops > 0.0 {
                        capacity = capacity.min(part.model.disk_iops / (iops * copies));
                    }
                    let disk = part.model.disk_write_mb[class];
                    if disk > 0.0 {
                        capacity = capacity.min(part.model.disk_mb_s / (disk * copies));
                    }
                    if self.input.board.parts[source].part_type.starts_with("ext.") {
                        capacity = capacity.min(
                            number(&self.input.board.parts[source].props, "rpm", 60000.0)
                                / 60.0
                                / copies,
                        );
                    }
                    path_up &= part.unavailable_until() <= now;
                    success *= if part.unavailable_until() > now {
                        0.0
                    } else {
                        1.0 - part.settings.error_rate
                    };
                    self.queue_path_time[source] += service_ms / 1000.0;
                    latency = latency.max(self.queue_path_time[source]);
                    if !part.queues.is_empty() {
                        terminal = true;
                        continue;
                    }
                }
                if self.outgoing[source].is_empty() {
                    terminal |= source != index;
                    continue;
                }
                let split = self.outgoing[source].len() as f64;
                for edge in &self.outgoing[source] {
                    let link = &self.links[*edge];
                    let demand = copies / split;
                    self.queue_weights[link.model.to] += demand;
                    let bytes = link.model.bytes[class].max(1.0);
                    let (bandwidth, other) = if cache_work && !first_class {
                        (
                            self.queue_work.bandwidth[*edge],
                            self.queue_work.bytes[*edge],
                        )
                    } else {
                        let bandwidth = link
                            .model
                            .usable_bandwidth()
                            .min(part.settings.nic_mbps)
                            .min(self.parts[link.model.to].settings.nic_mbps);
                        let other: f64 = link
                            .rates
                            .iter()
                            .zip(&link.model.bytes)
                            .map(|(rate, bytes)| rate * bytes)
                            .sum();
                        if cache_work {
                            self.queue_work.bandwidth[*edge] = bandwidth;
                            self.queue_work.bytes[*edge] = other;
                        }
                        (bandwidth, other)
                    };
                    capacity =
                        capacity.min((bandwidth * 1e6 / 8.0 - other).max(0.0) / bytes / demand);
                    capacity =
                        capacity.min(link.model.pool_capacity(capacity.min(1e12), bytes) / demand);
                    let seconds = link.model.class_latency_ms[class] / 1000.0
                        * (1.0 + link.model.handshake_rtt * link.model.new_connection_ratio)
                        + bytes * 8.0 / (bandwidth * 1e6).max(1.0);
                    self.queue_path_time[link.model.to] = self.queue_path_time[link.model.to]
                        .max(self.queue_path_time[source] + seconds);
                    path_up &= !link.model.cut;
                    success *= if link.model.cut {
                        0.0
                    } else if link.model.protocol.transport != cogore_content::Transport::Udp {
                        1.0
                    } else {
                        1.0 - link.model.loss
                    };
                }
            }
            first_class = false;
            if !terminal || !broker_up {
                capacity = 0.0;
            }
            capacity *= weight;
            self.parts[index].queues[class].set_worker_limit(workers * weight);
            let effects = self.parts[index].queues[class].tick(
                now,
                dt,
                capacity.min(1e12),
                prefetch.min(workers) * weight,
                latency,
                success.clamp(0.0, 1.0),
                0.0,
                path_up,
            )?;
            self.parts[index].queue_dispatch[class] = effects.attempts / dt;
            self.parts[index].dead_letters += effects.dead_letters;
            self.correctness.lost_writes += effects.lost;
            self.correctness.duplicates += effects.duplicates;
            self.classes[class].retries += effects.retries;
            self.parts[index].utilization += effects.attempts / dt
                * self.parts[index].model.write_cpu_ms[class]
                / (self.parts[index].model.vcpu * self.parts[index].cpu_factor * 1000.0).max(1e-9);
            self.parts[index].usage.requests += effects.attempts - effects.one_off_attempts;
            self.parts[index].usage.one_off_requests += effects.one_off_attempts;
            let age = self.parts[index].queues[class].oldest_age(now + dt);
            self.parts[index].queue_lag_peak[class] =
                self.parts[index].queue_lag_peak[class].max(age);
            if self.first_cause.is_none() && (effects.lost > 0.0 || effects.duplicates > 0.0) {
                self.first_cause = Some(RootCause {
                    tick: self.tick,
                    part: self.part_layout[index],
                    connection: None,
                    metric: if effects.lost > 0.0 {
                        "lostWrites"
                    } else {
                        "duplicates"
                    },
                    value: effects.lost.max(effects.duplicates),
                    threshold: 0.0,
                    queue: self.parts[index].queues[class].pending(),
                });
            }
        }
        let pending: f64 = self.parts[index]
            .queues
            .iter()
            .map(crate::queue_state::Queue::pending)
            .sum();
        let occupied_bytes: f64 = self.parts[index]
            .queues
            .iter()
            .enumerate()
            .map(|(class, queue)| {
                queue.in_flight() * self.input.level.traffic.classes[class].req_bytes as f64
            })
            .sum();
        self.parts[index].ram += (pending * 64.0 + occupied_bytes) / 1e6;
        let stored_bytes: f64 = self.parts[index]
            .queues
            .iter()
            .enumerate()
            .map(|(class, queue)| {
                queue.pending() * (self.input.level.traffic.classes[class].req_bytes as f64 + 64.0)
            })
            .sum();
        self.parts[index].disk_gb += stored_bytes / 1e9;
        let gauge = &mut self.frame.parts[self.part_layout[index]];
        gauge.queue = pending.min(u16::MAX as f64) as u16;
        gauge.cpu = (self.parts[index].utilization * 255.0).min(255.0) as u8;
        Ok(())
    }
}

#[cfg(all(test, feature = "replay-state"))]
#[path = "queue_adapter_tests.rs"]
mod tests;
