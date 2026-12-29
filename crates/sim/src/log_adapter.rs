//! Log admission and each consumer group have separate progress. Consumer
//! capacity pays for actual local CPU, pools, disk, and network transfer.
use super::*;
impl Engine {
    pub(super) fn advance_log(&mut self, index: usize, now: f64, dt: f64) -> Result<(), SimError> {
        let Some(state) = self.parts[index].log.as_ref() else {
            return Ok(());
        };
        let groups = state.groups();
        let classes = self.classes.len();
        let edges = self.outgoing[index].len();
        if edges > 1 && edges != groups {
            return Err(SimError::Unsupported(
                "Map each log consumer group to one outgoing consumer path".into(),
            ));
        }
        let available = self.parts[index].unavailable_until() <= now;
        for class in 0..classes {
            let admitted =
                self.parts[index].served[class] * (1.0 - self.parts[index].drop[class]) * dt;
            self.parts[index]
                .log
                .as_mut()
                .unwrap()
                .append(class, now, admitted)?;
        }
        let mut replicas: f64 = 0.0;
        self.parts[index].log_capacity.fill(0.0);
        for group in 0..groups {
            let Some(edge) = self.outgoing[index]
                .get(if edges == 1 { 0 } else { group })
                .copied()
            else {
                continue;
            };
            let target = self.links[edge].model.to;
            if !self.outgoing[target].is_empty() {
                return Err(SimError::Unsupported(
                    "Log group work needs a terminal consumer until multi-hop progress is linked"
                        .into(),
                ));
            }
            let own_replicas = number(&self.input.board.parts[target].props, "replicas", 1.0)
                * self.parts[target].scaler.replicas
                / self.parts[target].base_replicas;
            if replicas != 0.0 && (replicas - own_replicas).abs() > 1e-8 {
                return Err(SimError::Unsupported(
                    "Log groups with different replica counts need separate owner budgets".into(),
                ));
            }
            replicas = own_replicas;
            let group_available =
                !self.links[edge].model.cut && self.parts[target].unavailable_until() <= now;
            let state = self.parts[index].log.as_ref().unwrap();
            let total: f64 = (0..classes)
                .map(|class| {
                    state.source_position(class).unwrap()
                        - state.group_position(group, class).unwrap()
                })
                .sum();
            let shared = if edges == 1 { groups as f64 } else { 1.0 };
            for class in 0..classes {
                let part = &self.parts[target];
                let state = self.parts[index].log.as_ref().unwrap();
                let pending = state.source_position(class).unwrap()
                    - state.group_position(group, class).unwrap();
                let weight = pending / total.max(1e-9);
                let cpu_ms = part.model.write_cpu_ms[class].max(1e-9);
                let other_cpu: f64 = part
                    .rates
                    .iter()
                    .zip(&part.model.cpu_ms)
                    .map(|(rate, cpu)| rate * cpu)
                    .sum();
                let cpu = (part.model.vcpu * part.cpu_factor * 1000.0 - other_cpu).max(0.0);
                let memory = (part.model.ram_mb / part.model.base_ram_mb.max(1e-9)).min(1.0);
                let mut capacity = cpu / cpu_ms / part.slow * memory / shared;
                capacity = capacity
                    .min(part.model.pool * 1000.0 / part.model.median_ms[class].max(1e-6) / shared);
                if part.model.iops[class] > 0.0 {
                    capacity = capacity.min(part.model.disk_iops / part.model.iops[class] / shared);
                }
                let link = &self.links[edge];
                let bandwidth = link
                    .model
                    .usable_bandwidth()
                    .min(self.parts[index].settings.nic_mbps / groups as f64)
                    .min(part.settings.nic_mbps / shared);
                capacity = capacity.min(bandwidth * 1e6 / 8.0 / link.model.bytes[class].max(1.0));
                capacity =
                    capacity.min(link.model.pool_capacity(capacity, link.model.bytes[class]));
                let log = &self.parts[index];
                let read_bytes = log.model.disk_read_mb[class];
                if read_bytes > 0.0 {
                    capacity = capacity.min(
                        (log.model.disk_mb_s - log.disk_work_mb_s).max(0.0)
                            / read_bytes
                            / groups as f64,
                    );
                }
                let admission_cpu: f64 = log
                    .rates
                    .iter()
                    .zip(&log.model.cpu_ms)
                    .map(|(rate, cpu)| rate * cpu)
                    .sum();
                let cpu_remaining =
                    (log.model.vcpu * log.cpu_factor * 1000.0 - admission_cpu).max(0.0);
                capacity = capacity
                    .min(cpu_remaining / log.model.read_cpu_ms[class].max(1e-9) / groups as f64);
                let capacity = if group_available {
                    (capacity * weight).max(0.0)
                } else {
                    0.0
                };
                let success = 1.0 - part.settings.error_rate;
                self.parts[index].log_dispatch[group * classes + class] = capacity;
                self.parts[index].log_capacity[group * classes + class] = capacity * success;
            }
        }
        let part = &mut self.parts[index];
        let effects =
            part.log
                .as_mut()
                .unwrap()
                .tick(now, dt, &part.log_capacity, replicas, available)?;
        for (class, effect) in effects.iter().enumerate() {
            part.queue_dispatch[class] = effect.completed / dt / groups as f64;
            part.queue_lag_peak[class] = part.queue_lag_peak[class].max(effect.oldest_age_s);
            self.correctness.lost_writes += effect.lost;
            self.correctness.out_of_order += effect.out_of_order;
            if self.first_cause.is_none() && effect.out_of_order > 0.0 {
                self.first_cause = Some(RootCause {
                    tick: self.tick,
                    part: self.part_layout[index],
                    connection: None,
                    metric: "outOfOrder",
                    value: effect.out_of_order,
                    threshold: 0.0,
                    queue: effect.pending,
                });
            }
        }
        for group in 0..groups {
            for class in 0..classes {
                let position = group * classes + class;
                let state = part.log.as_ref().unwrap();
                let physical_capacity = part.log_dispatch[position];
                let success = if physical_capacity > 0.0 {
                    part.log_capacity[position] / physical_capacity
                } else {
                    1.0
                };
                let completed = state.group_completed(group, class).unwrap();
                part.log_dispatch[position] = if success > 0.0 {
                    completed / dt / success
                } else {
                    (state.source_position(class).unwrap()
                        - state.group_position(group, class).unwrap())
                    .min(physical_capacity * dt)
                        / dt
                };
                part.disk_work_mb_s += part.log_dispatch[position] * part.model.disk_read_mb[class];
                part.utilization += part.log_dispatch[position] * part.model.read_cpu_ms[class]
                    / (part.model.vcpu * part.cpu_factor * 1000.0).max(1e-9);
            }
        }
        let stored_gb = part.log.as_ref().unwrap().stored_bytes() / 1e9;
        part.retained_gb = stored_gb;
        part.disk_gb = part.settings.disk_used_gb + part.log_gb + stored_gb;
        let pending: f64 = part
            .log
            .as_ref()
            .unwrap()
            .effects()
            .iter()
            .map(|effect| effect.pending)
            .sum();
        self.frame.parts[self.part_layout[index]].queue = pending.min(u16::MAX as f64) as u16;
        self.frame.parts[self.part_layout[index]].cpu = quantize(part.utilization);
        self.frame.parts[self.part_layout[index]].disk =
            self.frame.parts[self.part_layout[index]].disk.max(quantize(
                part.disk_work_mb_s / part.model.disk_mb_s.max(1e-9),
            ));
        Ok(())
    }
}
