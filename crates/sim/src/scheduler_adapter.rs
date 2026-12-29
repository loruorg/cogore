//! Scheduler leases own one fixed job stream. Physical claims use actual
//! effect paths; a partition can leave an old claim in flight. Counts are
//! tasks, times are seconds, CPU work is milliseconds, and disk work is MB.
#[cfg(feature = "replay-state")]
#[path = "replay_state/scheduler_adapter.rs"]
mod replay_state;
use super::*;
use crate::scheduler::{Claim, NodeSettings, SchedulerState};

#[derive(Clone, Copy)]
struct Flight {
    claim: Claim,
    finish: f64,
    success: f64,
}
struct Flow {
    class: usize,
    state: SchedulerState,
    flights: Vec<Option<Flight>>,
    reachable: Vec<bool>,
    initial: f64,
    duration: f64,
    delay: f64,
}
pub(super) struct Adapter {
    ids: Vec<String>,
    members: Vec<Option<usize>>,
    paths: Vec<Vec<usize>>,
    settings: Vec<NodeSettings>,
    idempotency: bool,
    partition_until: Vec<f64>,
    flows: Vec<Flow>,
    occupied: Vec<f64>,
    iops_left: Vec<f64>,
    early: f64,
}
impl Adapter {
    pub(super) fn new(
        input: &SimInput,
        parts: &[PartStateData],
        links: &[LinkStateData],
        outgoing: &[Vec<usize>],
        order: &[usize],
    ) -> Result<Option<Self>, SimError> {
        let required = if input.options.sandbox {
            &input.board
        } else {
            &input.level.given
        };
        let mut ids: Vec<_> = required
            .parts
            .iter()
            .filter(|part| part.part_type == "batch.cron")
            .map(|part| part.id.clone())
            .collect();
        ids.sort();
        if ids.is_empty()
            || !input
                .level
                .traffic
                .classes
                .iter()
                .any(|class| class.jobs.is_some())
        {
            return Ok(None);
        }
        let members: Vec<_> = ids
            .iter()
            .map(|id| {
                input
                    .board
                    .parts
                    .iter()
                    .position(|part| &part.id == id && part.part_type == "batch.cron")
            })
            .collect();
        let settings: Vec<_> = members
            .iter()
            .map(|index| NodeSettings {
                lease_s: index.map_or(1.0, |i| number(&input.board.parts[i].props, "leaseS", 10.0)),
                fencing: index.is_some_and(|i| {
                    board_check::flag(&input.board.parts[i].props, "fencing", false)
                }),
            })
            .collect();
        let mut paths = Vec::with_capacity(ids.len());
        let mut sink = None;
        let mut common_sink = true;
        let mut idempotency = true;
        for member in &members {
            let mut path = Vec::new();
            if let Some(mut node) = *member {
                let mut visited = vec![false; parts.len()];
                while !outgoing[node].is_empty() {
                    if outgoing[node].len() != 1 || visited[node] {
                        return Err(SimError::Unsupported(
                            "A scheduler needs one ordered path to its effect".into(),
                        ));
                    }
                    visited[node] = true;
                    let edge = outgoing[node][0];
                    path.push(edge);
                    node = links[edge].model.to;
                }
                if path.is_empty() {
                    common_sink = false;
                }
                if let Some(previous) = sink {
                    common_sink &= previous == node;
                } else {
                    sink = Some(node);
                }
                idempotency &=
                    board_check::flag(&input.board.parts[node].props, "idempotency", false);
            } else {
                common_sink = false;
            }
            paths.push(path);
        }
        let mut flows = Vec::new();
        for (class, traffic) in input.level.traffic.classes.iter().enumerate() {
            let Some(jobs) = &traffic.jobs else {
                continue;
            };
            let mut reached = vec![false; parts.len()];
            if let Some(source) = input
                .board
                .parts
                .iter()
                .position(|part| part.id == traffic.from)
            {
                reached[source] = true;
            }
            for source in order {
                if reached[*source] {
                    for edge in &outgoing[*source] {
                        reached[links[*edge].model.to] = true;
                    }
                }
            }
            let reachable = members
                .iter()
                .map(|index| common_sink && index.is_some_and(|index| reached[index]))
                .collect();
            let mut state = SchedulerState::with_nodes(&settings, idempotency)?;
            state.admit(jobs.initial_count as f64, jobs.delay_seconds)?;
            flows.push(Flow {
                class,
                state,
                flights: vec![None; ids.len()],
                reachable,
                initial: jobs.initial_count as f64,
                duration: jobs.duration_seconds,
                delay: jobs.delay_seconds,
            });
        }
        Ok(Some(Self {
            partition_until: vec![0.0; ids.len()],
            occupied: vec![0.0; parts.len()],
            iops_left: vec![0.0; parts.len()],
            ids,
            members,
            paths,
            settings,
            idempotency,
            flows,
            early: 0.0,
        }))
    }
    pub(super) fn controls(&self, part: usize, class: usize) -> bool {
        self.members.contains(&Some(part)) && self.flows.iter().any(|flow| flow.class == class)
    }
    pub(super) fn valid_paths(&self) -> bool {
        self.members.iter().all(Option::is_some)
            && self.paths.iter().all(|path| !path.is_empty())
            && self
                .flows
                .iter()
                .all(|flow| flow.reachable.iter().all(|value| *value))
    }
    pub(super) fn member_ids(&self) -> &[String] {
        &self.ids
    }
    pub(super) fn admitted(&self, class: usize) -> f64 {
        if !self.valid_paths() {
            return 0.0;
        }
        self.flows
            .iter()
            .filter(|flow| flow.class == class)
            .map(|flow| flow.state.admitted())
            .sum()
    }
    pub(super) fn complete(&self) -> bool {
        self.valid_paths() && self.flows.iter().all(|flow| flow.state.pending() <= 1e-8)
    }
    pub(super) fn pending(&self) -> f64 {
        self.flows.iter().map(|flow| flow.state.pending()).sum()
    }
    pub(super) fn early(&self) -> f64 {
        self.early
    }
    pub(super) fn completion(&self, class: Option<&str>, input: &SimInput, now: f64) -> f64 {
        self.flows
            .iter()
            .filter(|flow| {
                class.is_none_or(|id| id == "*" || id == input.level.traffic.classes[flow.class].id)
            })
            .map(|flow| {
                if flow.state.pending() > 1e-8 {
                    now
                } else {
                    flow.state.completion_time()
                }
            })
            .fold(0.0, f64::max)
    }
    /// A named scheduler is isolated from the other named member's lease group.
    /// Its already dispatched effect can still finish on its data path.
    pub(super) fn partition(&mut self, a: &str, b: &str, until: f64) {
        if self.ids.iter().any(|id| id == b)
            && let Some(index) = self.ids.iter().position(|id| id == a)
        {
            self.partition_until[index] = self.partition_until[index].max(until);
        }
    }
    pub(super) fn preserve(&mut self, old: Self) -> Result<f64, SimError> {
        if self.ids != old.ids {
            return Ok(old.pending());
        }
        self.partition_until = old.partition_until;
        self.early = old.early;
        let mut lost = 0.0;
        for previous in old.flows {
            if let Some(next) = self
                .flows
                .iter_mut()
                .find(|flow| flow.class == previous.class)
            {
                next.state = previous.state;
                next.state.configure(&self.settings, self.idempotency)?;
                next.flights = previous.flights;
            } else {
                lost += previous.state.pending();
            }
        }
        Ok(lost)
    }
}

impl Engine {
    pub(super) fn advance_schedulers(&mut self, now: f64, dt: f64) -> Result<(), SimError> {
        let Some(mut adapter) = self.schedulers.take() else {
            return Ok(());
        };
        let result = self.advance_schedulers_inner(&mut adapter, now, dt);
        self.schedulers = Some(adapter);
        result
    }
    fn scheduler_path_up(&self, path: &[usize], now: f64) -> bool {
        path.iter().all(|edge| {
            !self.links[*edge].model.cut
                && self.parts[self.links[*edge].model.to].unavailable_until() <= now
        })
    }
    fn advance_schedulers_inner(
        &mut self,
        adapter: &mut Adapter,
        now: f64,
        dt: f64,
    ) -> Result<(), SimError> {
        adapter.occupied.fill(0.0);
        for (index, left) in adapter.iops_left.iter_mut().enumerate() {
            let part = &self.parts[index];
            *left = (part.model.disk_iops
                - part
                    .rates
                    .iter()
                    .zip(&part.model.iops)
                    .map(|(rate, iops)| rate * iops)
                    .sum::<f64>())
            .max(0.0);
        }
        for flow in &mut adapter.flows {
            for node in 0..adapter.members.len() {
                let live = adapter.members[node]
                    .is_some_and(|index| self.parts[index].unavailable_until() <= now);
                flow.state.set_live(node, live)?;
                flow.state
                    .set_connected(node, adapter.partition_until[node] <= now)?;
                if let Some(flight) = &mut flow.flights[node]
                    && !self.scheduler_path_up(&adapter.paths[node], now)
                {
                    flight.success = 0.0;
                }
            }
            // Complete in physical time order before advancing the lease clock.
            loop {
                let next = flow
                    .flights
                    .iter()
                    .enumerate()
                    .filter_map(|(node, flight)| {
                        flight
                            .filter(|flight| flight.finish <= now + 1e-10)
                            .map(|flight| (node, flight))
                    })
                    .min_by(|a, b| a.1.finish.total_cmp(&b.1.finish));
                let Some((node, flight)) = next else {
                    break;
                };
                flow.flights[node] = None;
                if adapter.members[node]
                    .is_none_or(|index| self.parts[index].unavailable_until() > now)
                {
                    flow.state.abandon(flight.claim)?;
                    continue;
                }
                let effects = flow.state.complete_some(
                    flight.claim,
                    flight.finish,
                    flight.claim.count() * flight.success,
                )?;
                self.correctness.duplicates += effects.duplicates;
                self.correctness.split_brain_writes += effects.stale_effects;
                adapter.early += effects.early;
                if self.first_cause.is_none()
                    && (effects.duplicates > 0.0 || effects.stale_effects > 0.0)
                    && let Some(index) = adapter.members[node]
                {
                    self.first_cause = Some(RootCause {
                        tick: self.tick,
                        part: self.part_layout[index],
                        connection: None,
                        metric: if effects.duplicates > 0.0 {
                            "duplicates"
                        } else {
                            "splitBrainWrites"
                        },
                        value: effects.duplicates.max(effects.stale_effects),
                        threshold: 0.0,
                        queue: flow.state.pending(),
                    });
                }
            }
            flow.state.advance(now)?;
            if adapter.members.iter().all(Option::is_some)
                && flow.reachable.iter().all(|value| *value)
            {
                let admitted = adapter
                    .members
                    .iter()
                    .flatten()
                    .map(|index| {
                        self.parts[*index].served[flow.class]
                            * (1.0 - self.parts[*index].drop[flow.class])
                            * dt
                    })
                    .sum::<f64>();
                flow.state.admit(admitted, now + dt + flow.delay)?;
            }
            for (node, flight) in flow.flights.iter().enumerate() {
                if let Some(flight) = flight {
                    for edge in &adapter.paths[node] {
                        adapter.occupied[self.links[*edge].model.to] += flight.claim.count();
                    }
                }
            }
        }
        for flow in &mut adapter.flows {
            let class = flow.class;
            for node in 0..adapter.members.len() {
                let Some(member) = adapter.members[node] else {
                    continue;
                };
                if !flow.reachable[node]
                    || flow.flights[node].is_some()
                    || adapter.paths[node].is_empty()
                    || !self.scheduler_path_up(&adapter.paths[node], now)
                {
                    continue;
                }
                let path = &adapter.paths[node];
                let mut capacity: f64 = 1e12;
                let mut available: f64 = f64::MAX;
                let mut latency = flow.duration;
                let mut success = 1.0;
                for index in std::iter::once(member)
                    .chain(path.iter().map(|edge| self.links[*edge].model.to))
                {
                    let part = &self.parts[index];
                    let cpu = (part.model.vcpu
                        * part.cpu_factor
                        * 1000.0
                        * (1.0 - part.utilization).max(0.0))
                    .max(0.0);
                    let memory = (part.model.ram_mb / part.model.base_ram_mb.max(1e-9)).min(1.0);
                    capacity = capacity
                        .min(cpu / part.model.write_cpu_ms[class].max(1e-9) / part.slow * memory);
                    if index != member {
                        available =
                            available.min((part.model.pool - adapter.occupied[index]).max(0.0));
                    }
                    if part.model.iops[class] > 0.0 {
                        capacity = capacity.min(adapter.iops_left[index] / part.model.iops[class]);
                    }
                    if part.model.disk_write_mb[class] > 0.0 {
                        capacity = capacity.min(
                            (part.model.disk_mb_s - part.disk_work_mb_s).max(0.0)
                                / part.model.disk_write_mb[class],
                        );
                    }
                    latency += part.model.median_ms[class] * part.slow / 1000.0;
                    success *= 1.0 - part.settings.error_rate;
                }
                for edge in path {
                    let link = &self.links[*edge];
                    let bandwidth = link
                        .model
                        .usable_bandwidth()
                        .min(
                            (self.parts[link.model.from].settings.nic_mbps
                                - self.parts[link.model.from].nic_work_mbps)
                                .max(0.0),
                        )
                        .min(
                            (self.parts[link.model.to].settings.nic_mbps
                                - self.parts[link.model.to].nic_work_mbps)
                                .max(0.0),
                        );
                    let bytes = link.model.bytes[class].max(1.0);
                    let foreground = link
                        .rates
                        .iter()
                        .zip(&link.model.bytes)
                        .map(|(rate, bytes)| rate * bytes)
                        .sum::<f64>();
                    capacity = capacity.min((bandwidth * 1e6 / 8.0 - foreground).max(0.0) / bytes);
                    capacity = capacity.min(link.model.pool_capacity(capacity, bytes));
                    latency += link.model.class_latency_ms[class] / 1000.0
                        * (1.0 + link.model.handshake_rtt * link.model.new_connection_ratio)
                        + bytes * 8.0 / (bandwidth * 1e6).max(1.0);
                    if link.model.protocol.transport == cogore_content::Transport::Udp {
                        success *= 1.0 - link.model.loss;
                    }
                }
                let Some(claim) = flow
                    .state
                    .claim(node, now, (capacity * dt).min(available))?
                else {
                    continue;
                };
                let count = claim.count();
                let one_off = (claim.to().min(flow.initial) - claim.from()).max(0.0);
                for index in std::iter::once(member)
                    .chain(path.iter().map(|edge| self.links[*edge].model.to))
                {
                    let part = &mut self.parts[index];
                    part.utilization += count / dt * part.model.write_cpu_ms[class] * part.slow
                        / (part.model.vcpu * part.cpu_factor * 1000.0).max(1e-9);
                    part.disk_work_mb_s += count / dt * part.model.disk_write_mb[class];
                    adapter.iops_left[index] =
                        (adapter.iops_left[index] - count / dt * part.model.iops[class]).max(0.0);
                    part.usage.requests += count - one_off;
                    part.usage.one_off_requests += one_off;
                    isolation::record(
                        &mut self.isolation_seen,
                        self.part_layout[index],
                        &self.isolation_classes,
                        class,
                        part.model.kind,
                        count,
                    );
                    if index != member {
                        adapter.occupied[index] += count;
                    }
                }
                for edge in path {
                    let link = &mut self.links[*edge];
                    let bandwidth = count / dt * link.model.bytes[class] * 8.0 / 1e6;
                    link.rates[class] += count / dt;
                    link.utilization += bandwidth / link.model.usable_bandwidth().max(1e-9);
                    self.parts[link.model.from].nic_work_mbps += bandwidth;
                    self.parts[link.model.to].nic_work_mbps += bandwidth;
                    self.frame.connections[self.link_layout[*edge]].util =
                        quantize(link.utilization);
                }
                flow.flights[node] = Some(Flight {
                    claim,
                    finish: now + latency + count / capacity.max(1e-9),
                    success: success.clamp(0.0, 1.0),
                });
            }
        }
        for (index, occupied) in adapter.occupied.iter().enumerate() {
            self.parts[index].ram += occupied * self.parts[index].model.ram_per_request_kb / 1000.0;
            let part = &self.parts[index];
            let gauge = &mut self.frame.parts[self.part_layout[index]];
            gauge.cpu = quantize(part.utilization);
            gauge.ram = quantize(part.ram / part.model.ram_mb.max(1e-9));
            gauge.disk = gauge.disk.max(quantize(
                part.disk_work_mb_s / part.model.disk_mb_s.max(1e-9),
            ));
            if part.unavailable_until() <= now
                && matches!(
                    gauge.state,
                    PartState::Ready | PartState::Busy | PartState::Saturated
                )
            {
                gauge.state = if part.utilization >= 1.0 {
                    PartState::Saturated
                } else if part.utilization >= 0.7 {
                    PartState::Busy
                } else {
                    PartState::Ready
                };
            }
        }
        let pending = adapter.pending();
        for member in adapter.members.iter().flatten() {
            self.frame.parts[self.part_layout[*member]].queue = pending.min(u16::MAX as f64) as u16;
        }
        Ok(())
    }
}
