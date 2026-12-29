//! Saga actions use the board paths. A completed action changes the journal;
//! compensation is another request with its own CPU, disk, and transfer work.
#[cfg(feature = "replay-state")]
#[path = "replay_state/saga_adapter.rs"]
mod replay_state;
use super::*;
use crate::saga::{ActionKind, Claim, Policy, SagaState};
#[derive(Clone, Copy)]
struct Flight {
    claim: Claim,
    finish: f64,
    success: f64,
}
struct Flow {
    class: usize,
    coordinator: usize,
    paths: Vec<[Vec<usize>; 2]>,
    state: SagaState,
    flights: Vec<Flight>,
    down: bool,
    policy: Policy,
}
pub(super) struct Adapter {
    flows: Vec<Flow>,
}
impl Adapter {
    pub(super) fn new(
        input: &SimInput,
        parts: &[PartStateData],
        links: &[LinkStateData],
        outgoing: &[Vec<usize>],
        order: &[usize],
    ) -> Result<Option<Self>, SimError> {
        let mut flows = Vec::new();
        for (class, traffic) in input.level.traffic.classes.iter().enumerate() {
            let Some(spec) = &traffic.saga else {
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
            let mut coordinator = None;
            for source in order {
                if !reached[*source] {
                    continue;
                }
                if input.board.parts[*source].part_type == "svc.scheduler" {
                    coordinator = Some(*source);
                    break;
                }
                for edge in &outgoing[*source] {
                    reached[links[*edge].model.to] = true;
                }
            }
            let Some(coordinator) = coordinator else {
                continue;
            };
            let mut previous = vec![None; parts.len()];
            reached.fill(false);
            reached[coordinator] = true;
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
            let mut paths = Vec::with_capacity(spec.steps.len());
            for step in &spec.steps {
                let mut actions = [Vec::new(), Vec::new()];
                for (kind, target) in [Some(&step.forward), step.compensate.as_ref()]
                    .into_iter()
                    .enumerate()
                {
                    let Some(target) = target else {
                        continue;
                    };
                    let Some(mut node) = input
                        .board
                        .parts
                        .iter()
                        .position(|part| &part.id == target)
                        .filter(|node| reached[*node])
                    else {
                        continue;
                    };
                    while node != coordinator {
                        let edge = previous[node].unwrap();
                        actions[kind].push(edge);
                        node = links[edge].model.from;
                    }
                    actions[kind].reverse();
                }
                paths.push(actions);
            }
            let props = &input.board.parts[coordinator].props;
            let idempotency = board_check::flag(props, "idempotency", false)
                || spec
                    .steps
                    .iter()
                    .flat_map(|step| [Some(&step.forward), step.compensate.as_ref()])
                    .flatten()
                    .all(|id| {
                        input
                            .board
                            .parts
                            .iter()
                            .find(|part| &part.id == id)
                            .is_some_and(|part| {
                                board_check::flag(&part.props, "idempotency", false)
                            })
                    });
            let policy = Policy {
                durable: board_check::flag(props, "durable", false),
                compensate: board_check::flag(props, "compensate", false),
                idempotency,
            };
            let mut state = SagaState::new(
                &spec
                    .steps
                    .iter()
                    .map(|step| step.compensate.is_some())
                    .collect::<Vec<_>>(),
                policy,
            )?;
            state.admit(
                traffic
                    .jobs
                    .as_ref()
                    .map_or(0.0, |jobs| jobs.initial_count as f64),
                0.0,
            )?;
            flows.push(Flow {
                class,
                coordinator,
                paths,
                state,
                flights: Vec::with_capacity(64),
                down: false,
                policy,
            });
        }
        Ok((!flows.is_empty()).then_some(Self { flows }))
    }
    pub(super) fn controls(&self, part: usize, class: usize) -> bool {
        self.flows
            .iter()
            .any(|flow| flow.coordinator == part && flow.class == class)
    }
    pub(super) fn admitted(&self, class: usize) -> f64 {
        self.flows
            .iter()
            .filter(|flow| flow.class == class)
            .map(|flow| flow.state.admitted())
            .sum()
    }
    pub(super) fn complete(&self) -> bool {
        self.flows
            .iter()
            .all(|flow| flow.state.pending() <= 1e-8 && flow.state.uncompensated() <= 1e-8)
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
    pub(super) fn valid_paths(&self, input: &SimInput) -> bool {
        self.flows.iter().all(|flow| {
            input.level.traffic.classes[flow.class]
                .saga
                .as_ref()
                .unwrap()
                .steps
                .iter()
                .enumerate()
                .all(|(step, spec)| {
                    !flow.paths[step][0].is_empty()
                        && (spec.compensate.is_none() || !flow.paths[step][1].is_empty())
                })
        })
    }
    pub(super) fn preserve(
        &mut self,
        old: Self,
        old_board: &BoardSnapshot,
        board: &BoardSnapshot,
    ) -> f64 {
        let mut lost = 0.0;
        for previous in old.flows {
            if let Some(next) = self.flows.iter_mut().find(|flow| {
                flow.class == previous.class
                    && board.parts[flow.coordinator].id == old_board.parts[previous.coordinator].id
            }) {
                next.state = previous.state;
                next.state.set_policy(next.policy);
                next.flights = previous.flights;
                next.down = previous.down;
            } else {
                lost += previous.state.pending();
            }
        }
        lost
    }
    pub(super) fn pending(&self) -> f64 {
        self.flows.iter().map(|flow| flow.state.pending()).sum()
    }
}
impl Engine {
    pub(super) fn advance_sagas(&mut self, now: f64, dt: f64) -> Result<(), SimError> {
        let Some(mut adapter) = self.sagas.take() else {
            return Ok(());
        };
        let result = self.advance_sagas_inner(&mut adapter, now, dt);
        self.sagas.put(adapter);
        result
    }
    fn advance_sagas_inner(
        &mut self,
        adapter: &mut Adapter,
        now: f64,
        dt: f64,
    ) -> Result<(), SimError> {
        for flow in &mut adapter.flows {
            let class = flow.class;
            let coordinator = flow.coordinator;
            let down = self.parts[coordinator].unavailable_until() > now;
            flow.flights.sort_by(|a, b| a.finish.total_cmp(&b.finish));
            while flow
                .flights
                .first()
                .is_some_and(|flight| flight.finish <= now + 1e-9)
            {
                let flight = flow.flights.remove(0);
                let effects = flow.state.finish(
                    flight.claim,
                    flight.finish,
                    flight.success,
                    if down { 0.0 } else { 1.0 },
                    !down && flight.success < 1.0,
                )?;
                self.correctness.duplicates += effects.duplicates;
                self.classes[class].data_mismatches += effects.uncompensated;
                if effects.uncompensated > 0.0 && self.first_cause.is_none() {
                    self.first_cause = Some(RootCause {
                        tick: self.tick,
                        part: self.part_layout[coordinator],
                        connection: None,
                        metric: "dataMismatches",
                        value: effects.uncompensated,
                        threshold: 0.0,
                        queue: flow.state.pending(),
                    });
                }
            }
            if down && !flow.down {
                flow.state.controller_failure(now)?;
                flow.flights.clear();
            }
            flow.down = down;
            if down {
                continue;
            }
            let admitted = self.parts[coordinator].served[class]
                * (1.0 - self.parts[coordinator].drop[class])
                * dt;
            flow.state.admit(admitted, now)?;
            for _ in 0..64 {
                if flow.flights.len() == 64 {
                    break;
                }
                let Some(action) = flow.state.ready().next() else {
                    break;
                };
                let kind = usize::from(action.kind == ActionKind::Compensate);
                let path = &flow.paths[action.step][kind];
                if path.is_empty() {
                    break;
                }
                let duration = self.input.level.traffic.classes[class]
                    .jobs
                    .as_ref()
                    .map_or(0.0, |jobs| jobs.duration_seconds);
                let mut delay = duration;
                let mut success = 1.0;
                let mut capacity = f64::MAX;
                let mut slots = f64::MAX;
                for index in std::iter::once(coordinator)
                    .chain(path.iter().map(|edge| self.links[*edge].model.to))
                {
                    let part = &self.parts[index];
                    let cpu = part.model.vcpu
                        * part.cpu_factor
                        * 1000.0
                        * (1.0 - part.utilization).max(0.0);
                    capacity =
                        capacity.min(cpu / part.model.write_cpu_ms[class].max(1e-9) / part.slow);
                    let occupied: f64 = flow
                        .flights
                        .iter()
                        .filter(|flight| {
                            let action = flight.claim.action();
                            let kind = usize::from(action.kind == ActionKind::Compensate);
                            index == coordinator
                                || flow.paths[action.step][kind]
                                    .iter()
                                    .any(|edge| self.links[*edge].model.to == index)
                        })
                        .map(|flight| flight.claim.action().count)
                        .sum();
                    slots = slots.min((part.model.pool - occupied).max(0.0));
                    if part.model.disk_write_mb[class] > 0.0 {
                        capacity = capacity.min(
                            (part.model.disk_mb_s - part.disk_work_mb_s).max(0.0)
                                / part.model.disk_write_mb[class],
                        );
                    }
                    if index != coordinator {
                        success *= if part.unavailable_until() > now {
                            0.0
                        } else {
                            1.0 - part.settings.error_rate
                        };
                    }
                    delay += part.model.median_ms[class] * part.slow / 1000.0;
                }
                for edge in path {
                    let link = &self.links[*edge];
                    let bytes = link.model.bytes[class].max(1.0);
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
                    capacity = capacity
                        .min(bandwidth * 1e6 / 8.0 / bytes)
                        .min(link.model.pool_capacity(capacity, bytes));
                    delay += link.model.class_latency_ms[class] / 1000.0
                        * (1.0 + link.model.handshake_rtt * link.model.new_connection_ratio)
                        + bytes * 8.0 / (bandwidth * 1e6).max(1.0);
                    if link.model.cut {
                        success = 0.0;
                    }
                }
                let maximum = action.count.min(capacity * dt).min(slots);
                if maximum <= 1e-9 {
                    break;
                }
                let Some(claim) = flow.state.start(action.batch, maximum, now)? else {
                    break;
                };
                let count = claim.action().count;
                for index in std::iter::once(coordinator)
                    .chain(path.iter().map(|edge| self.links[*edge].model.to))
                {
                    let part = &mut self.parts[index];
                    part.utilization += count / dt * part.model.write_cpu_ms[class]
                        / (part.model.vcpu * part.cpu_factor * 1000.0).max(1e-9);
                    part.disk_work_mb_s += count / dt * part.model.disk_write_mb[class];
                    part.usage.one_off_requests += count;
                    isolation::record(
                        &mut self.isolation_seen,
                        self.part_layout[index],
                        &self.isolation_classes,
                        class,
                        part.model.kind,
                        count,
                    );
                    self.frame.parts[self.part_layout[index]].cpu = quantize(part.utilization);
                }
                for edge in path {
                    let link = &mut self.links[*edge];
                    let mbps = count / dt * link.model.bytes[class] * 8e-6;
                    link.rates[class] += count / dt;
                    link.utilization += mbps / link.model.physical_bandwidth_mbps.max(1e-9);
                    self.parts[link.model.from].nic_work_mbps += mbps;
                    self.parts[link.model.to].nic_work_mbps += mbps;
                    self.frame.connections[self.link_layout[*edge]].util =
                        quantize(link.utilization);
                }
                flow.flights.push(Flight {
                    claim,
                    finish: now + delay + count / capacity.max(1e-9),
                    success,
                });
            }
            self.frame.parts[self.part_layout[coordinator]].queue =
                flow.state.pending().min(u16::MAX as f64) as u16;
        }
        Ok(())
    }
}
