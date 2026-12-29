//! Dataset identity and real change-path delivery. Each dataset has one source
//! in this adapter. Links retain ordered batches; sink visibility follows CPU
//! completion and the search refresh delay. Durable WAL/outbox delivery waits
//! through faults. Separate best-effort writes retain a lost sequence gap.
use super::*;
use crate::derived::{ChangeBatch, ChangeQueue, DerivedState};
#[cfg(feature = "replay-state")]
#[path = "replay_state/derived_adapter.rs"]
mod replay_state;

pub(super) struct Dataset {
    id: String,
    source: usize,
    classes: Vec<usize>,
    state: DerivedState,
    sinks: Vec<bool>,
    inbox: Vec<Option<ChangeQueue>>,
    visible: Vec<Option<ChangeQueue>>,
    links: Vec<Option<(ChangeQueue, ChangeQueue)>>,
    durable: bool,
    ancestors: Vec<Vec<bool>>,
}

pub(super) struct Adapter {
    datasets: Vec<Dataset>,
}

impl Adapter {
    pub(super) fn new(
        input: &SimInput,
        parts: &mut [PartStateData],
        links: &[LinkStateData],
        outgoing: &[Vec<usize>],
        controls: &crate::invalidation::Graph,
    ) -> Result<Option<Self>, SimError> {
        let enabled = input
            .level
            .traffic
            .classes
            .iter()
            .any(|class| class.dataset.is_some())
            || input
                .level
                .events
                .iter()
                .any(|event| matches!(event, Event::Delete { .. }))
            || input
                .board
                .connections
                .iter()
                .any(|link| link.to.port == "apply");
        if !enabled {
            return Ok(None);
        }
        let mut groups = std::collections::BTreeMap::<String, Vec<usize>>::new();
        for (index, class) in input.level.traffic.classes.iter().enumerate() {
            groups
                .entry(class.dataset.as_ref().unwrap_or(&class.id).clone())
                .or_default()
                .push(index);
        }
        let mut datasets = Vec::new();
        for (id, classes) in groups {
            let mut seen = vec![false; parts.len()];
            let mut pending = Vec::new();
            for class in &classes {
                if let Some(source) = input
                    .board
                    .parts
                    .iter()
                    .position(|part| part.id == input.level.traffic.classes[*class].from)
                {
                    pending.push(source);
                }
            }
            while let Some(index) = pending.pop() {
                if seen[index] {
                    continue;
                }
                seen[index] = true;
                for edge in &outgoing[index] {
                    pending.push(links[*edge].model.to);
                }
            }
            let sources: Vec<_> = parts
                .iter()
                .enumerate()
                .filter(|(index, part)| {
                    seen[*index]
                        && matches!(part.model.kind, BehaviourKind::SqlDb | BehaviourKind::KvDb)
                })
                .map(|(index, _)| index)
                .collect();
            if sources.is_empty() {
                continue;
            }
            if sources.len() > 1 {
                return Err(SimError::Unsupported(format!(
                    "Dataset {id} has multiple authoritative databases"
                )));
            }
            let source = sources[0];
            let mut sinks: Vec<_> = parts
                .iter()
                .enumerate()
                .map(|(index, part)| {
                    seen[index]
                        && matches!(
                            part.model.kind,
                            BehaviourKind::Cache | BehaviourKind::Cdn | BehaviourKind::Search
                        )
                })
                .collect();
            let mut inbox: Vec<Option<ChangeQueue>> = (0..parts.len()).map(|_| None).collect();
            let mut edge_queues: Vec<Option<(ChangeQueue, ChangeQueue)>> =
                (0..links.len()).map(|_| None).collect();
            let mut control_seen = vec![false; parts.len()];
            control_seen[source] = true;
            for index in &controls.order {
                if !control_seen[*index] {
                    continue;
                }
                for edge in &controls.outgoing[*index] {
                    let target = links[*edge].model.to;
                    control_seen[target] = true;
                    inbox[target].get_or_insert_with(ChangeQueue::new);
                    edge_queues[*edge] = Some((ChangeQueue::new(), ChangeQueue::new()));
                    if matches!(
                        parts[target].model.kind,
                        BehaviourKind::Cache | BehaviourKind::Cdn | BehaviourKind::Search
                    ) {
                        sinks[target] = true;
                    }
                }
            }
            for (sink, active) in sinks.iter().enumerate() {
                if *active {
                    for class in &classes {
                        parts[sink].derived_mapped[*class] = true;
                    }
                }
            }
            let mut ancestors = vec![Vec::new(); parts.len()];
            for (sink, active) in sinks.iter().enumerate() {
                if !*active {
                    continue;
                }
                ancestors[sink] = vec![false; parts.len()];
                ancestors[sink][sink] = true;
                for index in controls.order.iter().rev() {
                    if controls.outgoing[*index]
                        .iter()
                        .any(|edge| ancestors[sink][links[*edge].model.to])
                    {
                        ancestors[sink][*index] = true;
                    }
                }
            }
            let visible = sinks
                .iter()
                .map(|sink| sink.then(ChangeQueue::new))
                .collect();
            let keys = classes
                .iter()
                .filter_map(|index| input.level.traffic.classes[*index].keys.as_ref())
                .map(|keys| keys.count)
                .max()
                .unwrap_or(1000) as f64;
            datasets.push(Dataset {
                id,
                source,
                classes,
                state: DerivedState::new(keys, parts.len())?,
                sinks,
                inbox,
                visible,
                links: edge_queues,
                ancestors,
                durable: board_check::flag(&input.board.parts[source].props, "wal", true)
                    || board_check::flag(&input.board.parts[source].props, "outbox", false),
            });
        }
        Ok((!datasets.is_empty()).then_some(Self { datasets }))
    }
}

impl Engine {
    pub(super) fn delete_dataset(
        &mut self,
        part: &str,
        class: &str,
        fraction: f64,
        now: f64,
    ) -> Result<(), SimError> {
        let Some(adapter) = &mut self.derived else {
            return Err(SimError::Invalid(
                "Delete needs an authoritative dataset".into(),
            ));
        };
        let class_index = self
            .input
            .level
            .traffic
            .classes
            .iter()
            .position(|item| item.id == class)
            .ok_or_else(|| SimError::Invalid("Unknown deleted class".into()))?;
        let dataset = adapter
            .datasets
            .iter_mut()
            .find(|dataset| {
                dataset.classes.contains(&class_index)
                    && self.input.board.parts[dataset.source].id == part
            })
            .ok_or_else(|| SimError::Invalid("Delete source does not own this dataset".into()))?;
        let batch = dataset.state.commit_delete(now, fraction)?;
        for edge in &self.invalidations.outgoing[dataset.source] {
            if let Some((send, _)) = &mut dataset.links[*edge] {
                send.push(batch, now)?;
            }
        }
        for (target, sink) in dataset.sinks.iter().enumerate() {
            if *sink && let Some(cache) = &mut self.parts[target].cache {
                for class in &dataset.classes {
                    cache.observe_origin_writes(*class, batch.deletes)?;
                }
            }
        }
        Ok(())
    }

    /// Read-only native diagnostics for state-law tests. Values are source and
    /// visible sink positions; this is not a separate scoring path.
    pub fn derived_positions(&self) -> std::collections::BTreeMap<String, (f64, f64)> {
        let mut result = std::collections::BTreeMap::new();
        if let Some(adapter) = &self.derived {
            for dataset in &adapter.datasets {
                for (sink, active) in dataset.sinks.iter().enumerate() {
                    if *active
                        && let Ok(effect) = dataset.state.effects(
                            sink,
                            self.tick as f64 * self.input.level.time.tick_seconds,
                            None,
                        )
                    {
                        result.insert(
                            format!(
                                "{}:{}:{}",
                                dataset.id,
                                self.input.board.parts[dataset.source].id,
                                self.input.board.parts[sink].id
                            ),
                            (effect.source_sequence, effect.applied_sequence),
                        );
                    }
                }
            }
        }
        result
    }

    pub(super) fn advance_derived(&mut self, now: f64, dt: f64) -> Result<(), SimError> {
        let Some(mut adapter) = self.derived.take() else {
            return Ok(());
        };
        let result = self.advance_derived_inner(&mut adapter, now, dt);
        self.derived = Some(adapter);
        result
    }

    fn advance_derived_inner(
        &mut self,
        adapter: &mut Adapter,
        now: f64,
        dt: f64,
    ) -> Result<(), SimError> {
        for part in &mut self.parts {
            part.derived_mismatch.fill(0.0);
        }
        for dataset in &mut adapter.datasets {
            let count = dataset
                .classes
                .iter()
                .map(|class| {
                    self.parts[dataset.source]
                        .replication_effects
                        .get(*class)
                        .map_or(0.0, |effect| effect.committed_writes * dt)
                })
                .sum::<f64>();
            let batch = dataset.state.commit_writes(now, count)?;
            if count > 0.0 {
                for edge in &self.invalidations.outgoing[dataset.source] {
                    if let Some((send, _)) = &mut dataset.links[*edge] {
                        send.push(batch, now)?;
                    }
                }
                for (sink, active) in dataset.sinks.iter().enumerate() {
                    if !*active {
                        continue;
                    }
                    if let Some(cache) = &mut self.parts[sink].cache {
                        for class in &dataset.classes {
                            cache.observe_origin_writes(*class, count)?;
                        }
                    }
                    // Separate application writes are best effort. Their actual
                    // served count can cover only this source batch, never an old gap.
                    if self.parts[sink].model.kind == BehaviourKind::Search {
                        let direct = dataset
                            .classes
                            .iter()
                            .map(|class| self.parts[sink].state_writes[*class] * dt)
                            .sum::<f64>()
                            .min(count);
                        if direct > 0.0 {
                            let partial = ChangeBatch {
                                to_sequence: batch.from_sequence + direct,
                                writes: direct,
                                ..batch
                            };
                            let delay = number(
                                &self.input.board.parts[sink].props,
                                "refreshIntervalS",
                                1.0,
                            );
                            dataset.visible[sink]
                                .as_mut()
                                .unwrap()
                                .push(partial, now + delay)?;
                        }
                    }
                }
            }
            // Previously transferred work arrives before this tick's new work.
            for edge in 0..self.links.len() {
                let Some((send, flight)) = &mut dataset.links[edge] else {
                    continue;
                };
                let target = self.links[edge].model.to;
                if self.parts[target].unavailable_until() > now {
                    if !dataset.durable {
                        send.discard();
                        flight.discard();
                    }
                    continue;
                }
                while let Some(batch) = flight.take(now, f64::MAX) {
                    dataset.inbox[target].as_mut().unwrap().push(batch, now)?;
                }
            }
            for position in 0..self.invalidations.order.len() {
                let source = self.invalidations.order[position];
                if self.parts[source].unavailable_until() <= now {
                    let class = dataset.classes[0];
                    let cost = self.parts[source].model.write_cpu_ms[class].max(0.001);
                    let free_cpu_ms = self.parts[source].model.vcpu
                        * self.parts[source].cpu_factor
                        * (1.0 - self.parts[source].utilization).max(0.0)
                        * 1000.0
                        * dt;
                    let bytes = self.input.level.traffic.classes[class].req_bytes.max(64) as f64;
                    let disk = (self.parts[source].model.disk_mb_s
                        - self.parts[source].disk_work_mb_s)
                        .max(0.0)
                        * 1e6
                        * dt;
                    let mut budget = (free_cpu_ms / cost).min(disk / bytes);
                    if let Some(inbox) = &mut dataset.inbox[source] {
                        while let Some(batch) = inbox.take(now, budget) {
                            budget -= batch.count();
                            self.charge_change_work(source, class, batch.count(), cost, bytes, dt);
                            if dataset.sinks[source] {
                                let delay =
                                    if self.parts[source].model.kind == BehaviourKind::Search {
                                        number(
                                            &self.input.board.parts[source].props,
                                            "refreshIntervalS",
                                            1.0,
                                        )
                                    } else {
                                        0.0
                                    };
                                dataset.visible[source]
                                    .as_mut()
                                    .unwrap()
                                    .push(batch, now + delay)?;
                            } else {
                                for edge in &self.invalidations.outgoing[source] {
                                    if let Some((send, _)) = &mut dataset.links[*edge] {
                                        send.push(batch, now)?;
                                    }
                                }
                            }
                        }
                    }
                } else if !dataset.durable
                    && let Some(inbox) = &mut dataset.inbox[source]
                {
                    inbox.discard();
                }
                for edge in &self.invalidations.outgoing[source] {
                    let Some((send, flight)) = &mut dataset.links[*edge] else {
                        continue;
                    };
                    let target = self.links[*edge].model.to;
                    let available = !self.links[*edge].model.cut
                        && self.parts[source].unavailable_until() <= now
                        && self.parts[target].unavailable_until() <= now;
                    if !available {
                        if !dataset.durable {
                            send.discard();
                        }
                        continue;
                    }
                    let class = dataset.classes[0];
                    let payload = if self.parts[target].cache.is_some() {
                        64.0
                    } else {
                        self.input.level.traffic.classes[class].req_bytes.max(64) as f64
                    };
                    let bytes = payload * self.links[*edge].model.protocol.payload_factor
                        + self.links[*edge].model.protocol.header_bytes as f64;
                    let nic = [source, target]
                        .iter()
                        .map(|index| {
                            (self.parts[*index].settings.nic_mbps
                                - self.parts[*index].nic_work_mbps)
                                .max(0.0)
                        })
                        .fold(f64::MAX, f64::min);
                    let mut budget =
                        self.links[*edge].model.usable_bandwidth().min(nic) * 1e6 / 8.0 / bytes
                            * dt;
                    let delay = self.links[*edge].model.latency_ms / 1000.0
                        + self.parts[source].model.median_ms[class] / 1000.0;
                    let mut moved = 0.0;
                    while let Some(batch) = send.take(now, budget) {
                        moved += batch.count();
                        budget -= batch.count();
                        flight.push(batch, now + delay)?;
                    }
                    for index in [source, target] {
                        self.parts[index].nic_work_mbps += moved * bytes / dt * 8e-6;
                    }
                    let link = &mut self.links[*edge];
                    link.rates[class] += moved / dt;
                    link.model.bytes[class] = bytes;
                    link.utilization +=
                        moved * bytes / dt * 8e-6 / link.model.physical_bandwidth_mbps.max(1e-9);
                    self.frame.connections[self.link_layout[*edge]] = ConnectionGauge {
                        util: quantize(link.utilization),
                        latency_log2: crate::gauge::encode_latency_seconds(delay)?,
                        queue: (send.pending() + flight.pending()).min(u16::MAX as f64) as u16,
                        cut: link.model.cut,
                    };
                }
            }
            for sink in 0..self.parts.len() {
                if !dataset.sinks[sink] {
                    continue;
                }
                if self.parts[sink].unavailable_until() <= now {
                    while let Some(batch) =
                        dataset.visible[sink].as_mut().unwrap().take(now, f64::MAX)
                    {
                        if dataset.state.apply(sink, &batch, batch.to_sequence)?
                            && let Some(cache) = &mut self.parts[sink].cache
                        {
                            for class in &dataset.classes {
                                cache.invalidate_keys(*class, batch.count())?;
                            }
                        }
                    }
                }
                let mut oldest = dataset.visible[sink]
                    .as_ref()
                    .and_then(ChangeQueue::oldest_time);
                for (edge, queues) in dataset.links.iter().enumerate() {
                    let Some((send, flight)) = queues else {
                        continue;
                    };
                    if !dataset.ancestors[sink][self.links[edge].model.to] {
                        continue;
                    }
                    for time in [send.oldest_time(), flight.oldest_time()]
                        .into_iter()
                        .flatten()
                    {
                        oldest = Some(oldest.map_or(time, |value| value.min(time)));
                    }
                }
                for (part, inbox) in dataset.inbox.iter().enumerate() {
                    let Some(inbox) = inbox else {
                        continue;
                    };
                    if !dataset.ancestors[sink][part] {
                        continue;
                    }
                    if let Some(time) = inbox.oldest_time() {
                        oldest = Some(oldest.map_or(time, |value| value.min(time)));
                    }
                }
                let effect = dataset.state.effects(sink, now, oldest)?;
                for class in &dataset.classes {
                    self.parts[sink].derived_mismatch[*class] = effect.wrong_read_fraction;
                    self.parts[sink].derived_freshness[*class] = effect.freshness_s * 1000.0;
                    if self.parts[sink].state_reads[*class] > 0.0
                        && effect.wrong_read_fraction > 1e-9
                    {
                        self.parts[sink].freshness_peak[*class] = self.parts[sink].freshness_peak
                            [*class]
                            .max(effect.freshness_s * 1000.0);
                    }
                }
                if effect.wrong_read_fraction > 0.0
                    && self.first_cause.is_none()
                    && dataset
                        .classes
                        .iter()
                        .any(|class| self.parts[sink].state_reads[*class] > 0.0)
                {
                    let bound = self
                        .input
                        .level
                        .targets
                        .iter()
                        .find(|target| target.metric == Metric::Freshness)
                        .and_then(|target| target.max);
                    if bound.is_some_and(|bound| effect.freshness_s * 1000.0 > bound) {
                        self.first_cause = Some(RootCause {
                            tick: self.tick,
                            part: self.part_layout[sink],
                            connection: None,
                            metric: "freshness",
                            value: effect.freshness_s * 1000.0,
                            threshold: bound.unwrap(),
                            queue: effect.missing_writes + effect.missing_deletes,
                        });
                    }
                }
            }
        }
        Ok(())
    }
    fn charge_change_work(
        &mut self,
        part: usize,
        class: usize,
        count: f64,
        cpu_ms: f64,
        bytes: f64,
        dt: f64,
    ) {
        isolation::record(
            &mut self.isolation_seen,
            self.part_layout[part],
            &self.isolation_classes,
            class,
            self.parts[part].model.kind,
            count,
        );
        self.parts[part].utilization += count * cpu_ms
            / dt
            / (self.parts[part].model.vcpu * self.parts[part].cpu_factor * 1000.0).max(1e-9);
        self.parts[part].disk_work_mb_s += count * bytes / dt / 1e6;
        self.frame.parts[self.part_layout[part]].cpu = quantize(self.parts[part].utilization);
        self.frame.parts[self.part_layout[part]].disk =
            self.frame.parts[self.part_layout[part]].disk.max(quantize(
                self.parts[part].disk_work_mb_s / self.parts[part].model.disk_mb_s.max(1e-9),
            ));
    }
}
