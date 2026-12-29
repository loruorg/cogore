//! One accepted record creates one obligation for each fixed destination.
//! A publisher has an independent durable queue for each destination. A work
//! queue divides its accepted records between competing destination routes.
use super::*;
#[cfg(feature = "replay-state")]
#[path = "replay_state/named_delivery.rs"]
mod replay_state;
#[derive(Clone)]
struct Subscription {
    destination: String,
    path: Vec<usize>,
    queue: crate::queue_state::Queue,
}
#[derive(Clone)]
struct Flow {
    class: usize,
    broker: usize,
    broadcast: bool,
    required: f64,
    subscriptions: Vec<Subscription>,
}
#[derive(Clone)]
pub(super) struct Adapter {
    flows: Vec<Flow>,
    dispatch: Vec<f64>,
    classes: usize,
    part_shares: Vec<f64>,
}
impl Adapter {
    pub(super) fn visit_queue_flights(
        &self,
        input: &SimInput,
        visit: &mut impl FnMut(&str, &str, Option<&str>, usize, f64),
    ) {
        for flow in &self.flows {
            for subscription in &flow.subscriptions {
                visit(
                    &input.board.parts[flow.broker].id,
                    &input.level.traffic.classes[flow.class].id,
                    Some(&subscription.destination),
                    subscription.queue.flight_count(),
                    subscription.queue.in_flight(),
                );
            }
        }
    }
    pub(super) fn new(
        input: &SimInput,
        parts: &[PartStateData],
        links: &[LinkStateData],
        outgoing: &[Vec<usize>],
        order: &[usize],
    ) -> Result<Option<Self>, SimError> {
        let mut flows = Vec::new();
        let classes = input.level.traffic.classes.len();
        for (class, traffic) in input.level.traffic.classes.iter().enumerate() {
            if traffic.destinations.is_empty() {
                continue;
            }
            let mut reached = vec![false; parts.len()];
            if let Some(source) = input
                .board
                .parts
                .iter()
                .position(|part| part.id == traffic.from)
            {
                reached[source] = true;
            }
            let mut broker = None;
            for source in order {
                if !reached[*source] {
                    continue;
                }
                if !parts[*source].queues.is_empty() {
                    broker = Some(*source);
                    break;
                }
                for edge in &outgoing[*source] {
                    reached[links[*edge].model.to] = true;
                }
            }
            let Some(broker) = broker else {
                continue;
            };
            let mut subscriptions = Vec::new();
            for destination in &traffic.destinations {
                let target = input
                    .board
                    .parts
                    .iter()
                    .position(|part| &part.id == destination);
                let mut previous = vec![None; parts.len()];
                reached.fill(false);
                reached[broker] = true;
                for source in order {
                    if !reached[*source] {
                        continue;
                    }
                    for edge in &outgoing[*source] {
                        let to = links[*edge].model.to;
                        if !reached[to] {
                            reached[to] = true;
                            previous[to] = Some(*edge);
                        }
                    }
                }
                let mut path = Vec::new();
                if let Some(mut node) = target.filter(|target| reached[*target]) {
                    while node != broker {
                        let edge = previous[node].unwrap();
                        path.push(edge);
                        node = links[edge].model.from;
                    }
                    path.reverse();
                }
                let template = &parts[broker].queues[class];
                let mut policy = template.policy();
                policy.idempotency = target.is_some_and(|target| {
                    board_check::flag(&input.board.parts[target].props, "idempotency", false)
                });
                let queue = crate::queue_state::Queue::new_shared(
                    policy,
                    template.workload(),
                    input.seed,
                    &format!(
                        "{}:{}:{}",
                        input.board.parts[broker].id, traffic.id, destination
                    ),
                    template.range_pool(),
                )?;
                subscriptions.push(Subscription {
                    destination: destination.clone(),
                    path,
                    queue,
                });
            }
            let mut flow = Flow {
                class,
                broker,
                broadcast: input.board.parts[broker].part_type == "pubsub.managed",
                required: 0.0,
                subscriptions,
            };
            let initial = traffic
                .jobs
                .as_ref()
                .map_or(0.0, |jobs| jobs.initial_count as f64);
            Self::admit(&mut flow, 0.0, initial)?;
            for subscription in &mut flow.subscriptions {
                subscription.queue.mark_initial();
            }
            flows.push(flow);
        }
        let mut part_shares = vec![0.0; parts.len()];
        for flow in &flows {
            for subscription in &flow.subscriptions {
                if subscription.path.is_empty() {
                    continue;
                }
                part_shares[flow.broker] += 1.0;
                for edge in &subscription.path {
                    part_shares[links[*edge].model.to] += 1.0;
                }
            }
        }
        Ok((!flows.is_empty()).then(|| Self {
            flows,
            dispatch: vec![0.0; links.len() * classes],
            classes,
            part_shares,
        }))
    }
    fn admit(flow: &mut Flow, now: f64, count: f64) -> Result<(), SimError> {
        flow.required += count;
        let routes = flow
            .subscriptions
            .iter()
            .filter(|subscription| !subscription.path.is_empty())
            .count()
            .max(1) as f64;
        for subscription in &mut flow.subscriptions {
            if !subscription.path.is_empty() {
                let count = if flow.broadcast {
                    count
                } else {
                    count / routes
                };
                let rejected = subscription.queue.admit(now, count)?;
                if rejected > 1e-8 {
                    return Err(SimError::Unsupported(
                        "Named subscriber admission exceeded its physical buffer".into(),
                    ));
                }
            }
        }
        Ok(())
    }
    pub(super) fn handles(&self, broker: usize, class: usize) -> bool {
        self.flows
            .iter()
            .any(|flow| flow.broker == broker && flow.class == class)
    }
    pub(super) fn dispatch(&self, edge: usize, class: usize) -> Option<f64> {
        self.flows
            .iter()
            .any(|flow| {
                flow.class == class
                    && flow
                        .subscriptions
                        .iter()
                        .any(|subscription| subscription.path.contains(&edge))
            })
            .then_some(self.dispatch[edge * self.classes + class])
    }
    pub(super) fn required(&self) -> f64 {
        self.flows.iter().map(|flow| flow.required).sum()
    }
    pub(super) fn admitted(&self, class: usize) -> f64 {
        self.flows
            .iter()
            .filter(|flow| flow.class == class)
            .map(|flow| flow.required)
            .sum()
    }
    pub(super) fn missing(&self) -> f64 {
        self.flows
            .iter()
            .flat_map(|flow| {
                flow.subscriptions
                    .iter()
                    .map(|subscription| (flow.required - subscription.queue.completed).max(0.0))
            })
            .sum()
    }
    pub(super) fn lost(&self) -> f64 {
        self.flows
            .iter()
            .flat_map(|flow| {
                flow.subscriptions
                    .iter()
                    .map(|subscription| (flow.required - subscription.queue.admitted).max(0.0))
            })
            .sum()
    }
    pub(super) fn complete(&self) -> bool {
        self.missing() <= 1e-6
            && self.flows.iter().all(|flow| {
                flow.subscriptions
                    .iter()
                    .all(|subscription| subscription.queue.complete())
            })
    }
    pub(super) fn completion(&self, class: Option<&str>, input: &SimInput, now: f64) -> f64 {
        self.flows
            .iter()
            .filter(|flow| {
                class.is_none_or(|id| id == "*" || input.level.traffic.classes[flow.class].id == id)
            })
            .flat_map(|flow| {
                flow.subscriptions.iter().map(move |subscription| {
                    if subscription.queue.completed + 1e-6 < flow.required {
                        now
                    } else {
                        subscription.queue.completion_time(now)
                    }
                })
            })
            .fold(0.0, f64::max)
    }
    pub(super) fn missing_destinations(&self) -> Vec<String> {
        self.flows
            .iter()
            .flat_map(|flow| {
                flow.subscriptions
                    .iter()
                    .filter(|subscription| subscription.queue.completed + 1e-6 < flow.required)
                    .map(|subscription| subscription.destination.clone())
            })
            .collect()
    }
    pub(super) fn preserve(
        &mut self,
        old: &Self,
        old_board: &BoardSnapshot,
        board: &BoardSnapshot,
    ) -> Result<f64, SimError> {
        let mut lost = 0.0;
        for previous in &old.flows {
            if let Some(next) = self.flows.iter_mut().find(|flow| {
                flow.class == previous.class
                    && board.parts[flow.broker].id == old_board.parts[previous.broker].id
                    && board.parts[flow.broker].part_type
                        == old_board.parts[previous.broker].part_type
            }) {
                next.required = previous.required;
                for subscription in &mut next.subscriptions {
                    if let Some(previous) = previous
                        .subscriptions
                        .iter()
                        .find(|old| old.destination == subscription.destination)
                    {
                        let policy = subscription.queue.policy();
                        let pool = subscription.queue.range_pool();
                        subscription.queue = previous.queue.clone_into(&pool)?;
                        subscription.queue.set_policy(policy);
                    }
                }
            } else {
                lost += previous
                    .subscriptions
                    .iter()
                    .map(|subscription| subscription.queue.pending())
                    .sum::<f64>();
            }
        }
        Ok(lost)
    }
}
impl Engine {
    pub(super) fn advance_named(
        &mut self,
        index: usize,
        now: f64,
        dt: f64,
    ) -> Result<(), SimError> {
        let Some(mut adapter) = self.named_delivery.take() else {
            return Ok(());
        };
        let result = self.advance_named_inner(&mut adapter, index, now, dt);
        self.named_delivery.put(adapter);
        result
    }
    fn advance_named_inner(
        &mut self,
        adapter: &mut Adapter,
        index: usize,
        now: f64,
        dt: f64,
    ) -> Result<(), SimError> {
        let mut broker_pending: f64 = adapter
            .flows
            .iter()
            .filter(|flow| flow.broker == index)
            .flat_map(|flow| flow.subscriptions.iter())
            .map(|subscription| subscription.queue.pending())
            .sum();
        for flow in adapter.flows.iter_mut().filter(|flow| flow.broker == index) {
            let class = flow.class;
            for subscription in &flow.subscriptions {
                for edge in &subscription.path {
                    adapter.dispatch[*edge * adapter.classes + class] = 0.0;
                }
            }
            let props = &self.input.board.parts[index].props;
            let buffer = number(props, "bufferSize", 10000.0);
            let pending: f64 = flow
                .subscriptions
                .iter()
                .map(|subscription| subscription.queue.pending())
                .sum();
            let copies = if flow.broadcast {
                flow.subscriptions.len() as f64
            } else {
                1.0
            };
            let proposed =
                self.parts[index].served[class] * dt * (1.0 - self.parts[index].drop[class]);
            let admitted = proposed.min((buffer - broker_pending).max(0.0) / copies);
            if proposed > 0.0 {
                self.parts[index].drop[class] =
                    1.0 - (1.0 - self.parts[index].drop[class]) * admitted / proposed;
            }
            Adapter::admit(flow, now + dt, admitted)?;
            if self.first_cause.is_none() {
                let missing: f64 = flow
                    .subscriptions
                    .iter()
                    .map(|subscription| (flow.required - subscription.queue.admitted).max(0.0))
                    .sum();
                if missing > 1e-8 {
                    self.first_cause = Some(RootCause {
                        tick: self.tick,
                        part: self.part_layout[index],
                        connection: None,
                        metric: "lostWrites",
                        value: missing,
                        threshold: 0.0,
                        queue: pending,
                    });
                }
            }
            let group_count = adapter.part_shares[index].max(1.0);
            let slots =
                number(props, "consumers", 1.0) * number(props, "prefetch", 20.0) / group_count;
            let broker_up = self.parts[index].unavailable_until() <= now;
            for subscription in &mut flow.subscriptions {
                if subscription.path.is_empty() {
                    continue;
                }
                if !broker_up {
                    self.correctness.lost_writes += subscription.queue.fail();
                }
                let broker = &self.parts[index];
                let admission_cpu: f64 = broker
                    .rates
                    .iter()
                    .zip(&broker.model.cpu_ms)
                    .map(|(rate, cpu)| rate * cpu)
                    .sum();
                let mut capacity = (broker.model.vcpu * broker.cpu_factor * 1000.0 - admission_cpu)
                    .max(0.0)
                    / broker.model.write_cpu_ms[class].max(1e-9)
                    / group_count;
                if broker.model.iops[class] > 0.0 {
                    capacity = capacity
                        .min(broker.model.disk_iops / broker.model.iops[class] / group_count);
                }
                let mut latency = 0.0;
                let mut success = 1.0;
                let mut available = broker_up;
                let mut workers = f64::MAX;
                for edge in &subscription.path {
                    let link = &self.links[*edge];
                    let target = link.model.to;
                    let part = &self.parts[target];
                    let cpu = part.model.vcpu * part.cpu_factor * 1000.0;
                    let memory = (part.model.ram_mb / part.model.base_ram_mb.max(1e-9)).min(1.0);
                    // Shared path nodes divide their physical budget. Distinct
                    // destination nodes each retain their own full capacity.
                    let shared = adapter.part_shares[target].max(1.0);
                    capacity = capacity.min(
                        cpu / part.model.write_cpu_ms[class].max(1e-9) / part.slow * memory
                            / shared,
                    );
                    workers = workers.min(part.model.pool / shared);
                    if part.model.iops[class] > 0.0 {
                        capacity =
                            capacity.min(part.model.disk_iops / part.model.iops[class] / shared);
                    }
                    if part.model.disk_write_mb[class] > 0.0 {
                        capacity = capacity
                            .min(part.model.disk_mb_s / part.model.disk_write_mb[class] / shared);
                    }
                    if self.input.board.parts[target].part_type.starts_with("ext.") {
                        capacity = capacity.min(
                            number(&self.input.board.parts[target].props, "rpm", 60000.0)
                                / 60.0
                                / shared,
                        );
                    }
                    let bytes = link.model.bytes[class].max(1.0);
                    let bandwidth = link
                        .model
                        .usable_bandwidth()
                        .min(
                            self.parts[link.model.from].settings.nic_mbps
                                / adapter.part_shares[link.model.from].max(1.0),
                        )
                        .min(part.settings.nic_mbps / shared);
                    capacity = capacity
                        .min(bandwidth * 1e6 / 8.0 / bytes)
                        .min(link.model.pool_capacity(capacity, bytes));
                    latency += (link.model.class_latency_ms[class]
                        * (1.0 + link.model.handshake_rtt * link.model.new_connection_ratio)
                        + part.model.median_ms[class] * part.slow)
                        / 1000.0
                        + bytes * 8.0 / (bandwidth * 1e6).max(1.0);
                    available &= !link.model.cut && part.unavailable_until() <= now;
                    success *= 1.0 - part.settings.error_rate;
                }
                subscription.queue.set_worker_limit(workers);
                // A durable subscriber waits while its consumer is unavailable.
                let effects = subscription.queue.tick(
                    now,
                    dt,
                    if available { capacity } else { 0.0 },
                    slots.min(workers),
                    latency,
                    success,
                    0.0,
                    available,
                )?;
                let rate = effects.attempts / dt;
                for edge in &subscription.path {
                    adapter.dispatch[*edge * adapter.classes + class] += rate;
                }
                self.parts[index].queue_lag_peak[class] = self.parts[index].queue_lag_peak[class]
                    .max(subscription.queue.oldest_age(now + dt));
                self.parts[index].usage.requests += effects.attempts - effects.one_off_attempts;
                self.parts[index].usage.one_off_requests += effects.one_off_attempts;
                self.parts[index].utilization += rate * self.parts[index].model.write_cpu_ms[class]
                    / (self.parts[index].model.vcpu * self.parts[index].cpu_factor * 1000.0)
                        .max(1e-9);
                self.correctness.lost_writes += effects.lost;
                self.correctness.duplicates += effects.duplicates;
                self.classes[class].retries += effects.retries;
            }
            let remaining: f64 = flow
                .subscriptions
                .iter()
                .map(|subscription| subscription.queue.pending())
                .sum();
            broker_pending += remaining - pending;
            self.parts[index].ram += remaining * 64.0 / 1e6;
            self.parts[index].disk_gb +=
                remaining * (self.input.level.traffic.classes[class].req_bytes as f64 + 64.0) / 1e9;
            self.frame.parts[self.part_layout[index]].queue =
                broker_pending.min(u16::MAX as f64) as u16;
            self.frame.parts[self.part_layout[index]].cpu = quantize(self.parts[index].utilization);
        }
        Ok(())
    }
}
