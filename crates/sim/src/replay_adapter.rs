//! Replay consumes the remaining disk, NIC, and CPU capacity after foreground
//! work. Snapshot install is a sequential copy at 1 GB per CPU-second. Entry
//! apply uses the fixed worker replayPerVcpu measurement. The saved snapshot
//! must arrive before the initial log suffix and live appends can be applied.
use super::*;

impl Engine {
    pub(super) fn advance_replay(&mut self, now: f64, dt: f64) -> Result<(), SimError> {
        for source in 0..self.parts.len() {
            if self.parts[source].replay.is_none() {
                continue;
            }
            let appends = self.parts[source]
                .served
                .iter()
                .zip(&self.parts[source].rates)
                .zip(&self.parts[source].read_rates)
                .map(|((served, rate), reads)| {
                    served * (1.0 - reads / rate.max(1e-9)).clamp(0.0, 1.0) * dt
                })
                .sum();
            self.parts[source]
                .replay
                .as_mut()
                .unwrap()
                .record_entries(appends)?;
            let Some(edge) = self.parts[source].replay_link else {
                continue;
            };
            let target = self.links[edge].model.to;
            let available = !self.links[edge].model.cut
                && self.parts[source].unavailable_until() <= now
                && self.parts[target].unavailable_until() <= now;
            if !self.links[edge].backup_active {
                self.links[edge].backup_active = true;
                self.links[edge].backup_delay_s = self.links[edge].model.latency_ms
                    * (1.0 + self.links[edge].model.handshake_rtt)
                    / 1000.0;
            }
            let delay = if available {
                self.links[edge].backup_delay_s.min(dt)
            } else {
                0.0
            };
            self.links[edge].backup_delay_s -= delay;
            let span = if available { dt - delay } else { 0.0 };
            let nic = [source, target]
                .iter()
                .map(|index| {
                    (self.parts[*index].settings.nic_mbps - self.parts[*index].nic_work_mbps)
                        .max(0.0)
                })
                .fold(f64::MAX, f64::min);
            let disk = [source, target]
                .iter()
                .map(|index| {
                    (self.parts[*index].model.disk_mb_s - self.parts[*index].disk_work_mb_s)
                        .max(0.0)
                })
                .fold(f64::MAX, f64::min);
            let cpu = [source, target].map(|index| {
                self.parts[index].model.vcpu
                    * self.parts[index].cpu_factor
                    * (1.0 - self.parts[index].utilization).max(0.0)
            });
            let byte_rate = (self.links[edge].model.usable_bandwidth().min(nic) * 1e6 / 8.0)
                .min(disk * 1e6)
                .min(cpu[0] * 1e9);
            let replay_rate = number(
                &self.input.board.parts[target].props,
                "replayPerVcpu",
                5000.0,
            );
            let class = self
                .input
                .level
                .traffic
                .classes
                .iter()
                .position(|class| class.id == self.input.level.traffic.primary_class)
                .unwrap_or(0);
            let payload_bytes = self.input.level.traffic.classes[class].req_bytes.max(1) as f64;
            let entry_bytes = payload_bytes * self.links[edge].model.protocol.payload_factor
                + self.links[edge].model.protocol.header_bytes as f64;
            let state = self.parts[source].replay.as_mut().unwrap();
            let snapshot_rate = byte_rate.min(cpu[1] * 1e9);
            let snapshot = (span * snapshot_rate).min(state.snapshot_bytes_pending());
            let snapshot_span = if snapshot > 0.0 {
                snapshot / snapshot_rate.max(1e-9)
            } else {
                0.0
            };
            state.apply_snapshot(snapshot, now + delay + snapshot_span)?;
            let entry_span = (span - snapshot_span).max(0.0);
            let entries_rate = (byte_rate / entry_bytes).min(cpu[1] * replay_rate);
            let entries = (entry_span * entries_rate).min(state.entries_pending());
            let entry_time = if entries > 0.0 {
                entries / entries_rate.max(1e-9)
            } else {
                0.0
            };
            let applied = state.apply_entries(entries, now + delay + snapshot_span + entry_time)?;
            let bytes = snapshot + applied * entry_bytes;
            let work_bytes = snapshot + applied * payload_bytes;
            let replay_seconds = state.replay_time_s(now + dt);
            let pending = state.entries_pending();
            isolation::record(
                &mut self.isolation_seen,
                self.part_layout[target],
                &self.isolation_classes,
                class,
                self.parts[target].model.kind,
                work_bytes,
            );
            for index in [source, target] {
                self.parts[index].nic_work_mbps += bytes / dt * 8e-6;
                self.parts[index].disk_work_mb_s += work_bytes / dt / 1e6;
                self.frame.parts[self.part_layout[index]].disk =
                    self.frame.parts[self.part_layout[index]].disk.max(quantize(
                        self.parts[index].disk_work_mb_s
                            / self.parts[index].model.disk_mb_s.max(1e-9),
                    ));
            }
            for (index, seconds) in [
                (source, work_bytes / 1e9),
                (target, snapshot / 1e9 + applied / replay_rate),
            ] {
                self.parts[index].utilization += seconds
                    / dt
                    / (self.parts[index].model.vcpu * self.parts[index].cpu_factor).max(1e-9);
                self.frame.parts[self.part_layout[index]].cpu =
                    quantize(self.parts[index].utilization);
            }
            self.frame.parts[self.part_layout[target]].queue = pending.min(u16::MAX as f64) as u16;
            let link = &mut self.links[edge];
            link.rates.fill(0.0);
            link.model.bytes[class] = entry_bytes;
            link.rates[class] = bytes / entry_bytes / dt;
            link.utilization = bytes / dt * 8e-6 / link.model.physical_bandwidth_mbps.max(1e-9);
            self.frame.connections[self.link_layout[edge]] = ConnectionGauge {
                util: quantize(link.utilization),
                latency_log2: crate::gauge::encode_latency_ms(link.model.latency_ms)?,
                queue: pending.min(u16::MAX as f64) as u16,
                cut: link.model.cut,
            };
            if self.first_cause.is_none()
                && let Some(bound) = self
                    .input
                    .level
                    .targets
                    .iter()
                    .find(|target| target.metric == Metric::ReplayTime)
                    .and_then(|target| target.max)
                && replay_seconds > bound
            {
                self.first_cause = Some(RootCause {
                    tick: self.tick,
                    part: self.part_layout[target],
                    connection: Some(self.link_layout[edge]),
                    metric: "replay",
                    value: replay_seconds,
                    threshold: bound,
                    queue: pending,
                });
            }
        }
        Ok(())
    }
}
