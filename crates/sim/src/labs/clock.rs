//! Causal delivery, physical LWW, version siblings, and hybrid logical clocks.
use super::{alive, anomaly, connected, empty, step, validate_events};
use crate::{LabAnomalyKind as Anomaly, LabKind, LabResult, LabValue, SimError};
use cogore_content::{ClockMode, Event, LabSpec};
use std::collections::{BTreeMap, BTreeSet};

#[derive(Clone)]
struct Version {
    id: usize,
    node: usize,
    key: String,
    value: String,
    physical: f64,
    hlc: (f64, u64),
    vector: Vec<u64>,
}
struct Node {
    id: String,
    skew: f64,
    clock: (f64, u64),
    vector: Vec<u64>,
    seen: BTreeSet<usize>,
    values: BTreeMap<String, Vec<usize>>,
}
struct Engine {
    mode: ClockMode,
    nodes: Vec<Node>,
    versions: Vec<Version>,
    conflicts: BTreeSet<(usize, usize)>,
    result: LabResult,
}
fn before(a: &[u64], b: &[u64]) -> bool {
    a.iter().zip(b).all(|(a, b)| a <= b) && a.iter().zip(b).any(|(a, b)| a < b)
}
fn concurrent(a: &[u64], b: &[u64]) -> bool {
    !before(a, b) && !before(b, a) && a != b
}
fn physical(node: &Node, now: f64, events: &[Event]) -> f64 {
    let skew = events
        .iter()
        .filter_map(|event| match event {
            Event::ClockSkew { at, part, ms } if part == &node.id && *at <= now => Some((*at, *ms)),
            _ => None,
        })
        .max_by(|a, b| a.0.total_cmp(&b.0))
        .map_or(node.skew, |(_, ms)| ms);
    now * 1000.0 + skew
}
fn receive_clock(local: (f64, u64), remote: (f64, u64), wall: f64) -> (f64, u64) {
    let time = local.0.max(remote.0).max(wall);
    let logical = if time == local.0 && time == remote.0 {
        local.1.max(remote.1) + 1
    } else if time == local.0 {
        local.1 + 1
    } else if time == remote.0 {
        remote.1 + 1
    } else {
        0
    };
    (time, logical)
}
pub fn run(spec: &LabSpec, events: &[Event]) -> Result<LabResult, SimError> {
    let LabSpec::Clock {
        mode,
        nodes,
        writes,
    } = spec
    else {
        return Err(SimError::Invalid("Expected a clock lab".into()));
    };
    if nodes.len() > 16 || writes.len() > 1024 || writes.is_empty() {
        return Err(SimError::Invalid(
            "Clock lab needs 1 to 1024 writes and at most 16 nodes".into(),
        ));
    }
    let ids: Vec<_> = nodes.iter().map(|node| node.id.clone()).collect();
    validate_events(&ids, events, true)?;
    let mut engine = Engine {
        mode: *mode,
        nodes: nodes
            .iter()
            .map(|node| Node {
                id: node.id.clone(),
                skew: node.skew_ms,
                clock: (f64::NEG_INFINITY, 0),
                vector: vec![0; nodes.len()],
                seen: BTreeSet::new(),
                values: BTreeMap::new(),
            })
            .collect(),
        versions: vec![],
        conflicts: BTreeSet::new(),
        result: empty(LabKind::Clock),
    };
    let mut times: Vec<f64> = writes
        .iter()
        .map(|write| write.at)
        .chain(events.iter().map(Event::at))
        .collect();
    for event in events {
        match event {
            Event::Partition { at, duration, .. }
            | Event::Fail {
                at,
                duration: Some(duration),
                ..
            }
            | Event::Cut {
                at,
                duration: Some(duration),
                ..
            } => times.push(at + duration),
            _ => {}
        }
    }
    times.sort_by(f64::total_cmp);
    times.dedup();
    for now in times.iter().copied() {
        engine.sync(now, events);
        let mut at: Vec<_> = writes
            .iter()
            .enumerate()
            .filter(|(_, write)| write.at == now)
            .collect();
        at.sort_by(|(ia, a), (ib, b)| a.node.cmp(&b.node).then(ia.cmp(ib)));
        for (_, write) in at {
            let index = ids
                .iter()
                .position(|id| id == &write.node)
                .expect("validated clock actor");
            if !alive(&write.node, true, now, events) {
                engine.result.metrics.lost_writes += 1;
                anomaly(
                    &mut engine.result,
                    Anomaly::LostWrite,
                    vec![write.node.clone()],
                    "lab.clock.nodeUnavailable",
                );
                engine.record(now, index, "writeRejected");
                continue;
            }
            let wall = physical(&engine.nodes[index], now, events);
            let local = engine.nodes[index].clock;
            engine.nodes[index].clock = if wall > local.0 {
                (wall, 0)
            } else {
                (local.0, local.1 + 1)
            };
            engine.nodes[index].vector[index] += 1;
            let version = Version {
                id: engine.versions.len(),
                node: index,
                key: write.key.clone(),
                value: write.value.clone(),
                physical: wall,
                hlc: engine.nodes[index].clock,
                vector: engine.nodes[index].vector.clone(),
            };
            let id = version.id;
            engine.versions.push(version);
            engine.nodes[index].seen.insert(id);
            engine.merge(index, id);
            engine.record(now, index, "write");
        }
    }
    let end = times.last().copied().unwrap_or(0.0) + 0.001;
    engine.sync(end, events);
    let retained: BTreeSet<_> = engine
        .nodes
        .iter()
        .flat_map(|node| node.values.values().flatten().copied())
        .collect();
    for version in &engine.versions {
        if retained.contains(&version.id) {
            continue;
        }
        let lost = retained
            .iter()
            .filter_map(|id| engine.versions.get(*id))
            .filter(|winner| winner.key == version.key)
            .any(|winner| {
                before(&winner.vector, &version.vector)
                    || concurrent(&winner.vector, &version.vector)
            });
        if lost {
            engine.result.metrics.lost_writes += 1;
            anomaly(
                &mut engine.result,
                Anomaly::LostWrite,
                vec![engine.nodes[version.node].id.clone()],
                "lab.clock.lostWrite",
            );
        }
    }
    engine.result.metrics.conflicts = engine.conflicts.len() as u32;
    engine.record(end, 0, "settled");
    engine.result.complete = true;
    engine.result.pass = engine.result.metrics.lost_writes == 0;
    Ok(engine.result)
}
impl Engine {
    fn merge(&mut self, node: usize, id: usize) {
        let incoming = &self.versions[id];
        let key = incoming.key.clone();
        let existing = self.nodes[node]
            .values
            .get(&key)
            .cloned()
            .unwrap_or_default();
        for prior in &existing {
            if concurrent(&self.versions[*prior].vector, &incoming.vector) {
                let pair = ((*prior).min(id), (*prior).max(id));
                if self.conflicts.insert(pair) {
                    anomaly(
                        &mut self.result,
                        Anomaly::ClockConflict,
                        vec![
                            self.nodes[self.versions[*prior].node].id.clone(),
                            self.nodes[incoming.node].id.clone(),
                        ],
                        "lab.clock.concurrentVersions",
                    );
                }
            }
        }
        let values = match self.mode {
            ClockMode::VersionVector => {
                if existing
                    .iter()
                    .any(|prior| before(&incoming.vector, &self.versions[*prior].vector))
                {
                    return;
                }
                let mut values: Vec<_> = existing
                    .into_iter()
                    .filter(|prior| !before(&self.versions[*prior].vector, &incoming.vector))
                    .collect();
                if !values.contains(&id) {
                    values.push(id);
                }
                values.sort_unstable();
                values
            }
            ClockMode::LastWriteWins | ClockMode::HybridLogical => {
                let winner = existing
                    .into_iter()
                    .chain(std::iter::once(id))
                    .max_by(|a, b| {
                        let left = &self.versions[*a];
                        let right = &self.versions[*b];
                        let order = if self.mode == ClockMode::LastWriteWins {
                            left.physical.total_cmp(&right.physical)
                        } else {
                            left.hlc
                                .0
                                .total_cmp(&right.hlc.0)
                                .then(left.hlc.1.cmp(&right.hlc.1))
                        };
                        order
                            .then(self.nodes[left.node].id.cmp(&self.nodes[right.node].id))
                            .then(left.id.cmp(&right.id))
                    })
                    .expect("one version");
                vec![winner]
            }
        };
        self.nodes[node].values.insert(key, values);
    }
    fn sync(&mut self, now: f64, events: &[Event]) {
        loop {
            let mut changed = false;
            for from in 0..self.nodes.len() {
                for to in 0..self.nodes.len() {
                    if from == to
                        || !alive(&self.nodes[from].id, true, now, events)
                        || !alive(&self.nodes[to].id, true, now, events)
                        || !connected(&self.nodes[from].id, &self.nodes[to].id, now, events)
                    {
                        continue;
                    }
                    let new: Vec<_> = self.nodes[from]
                        .seen
                        .difference(&self.nodes[to].seen)
                        .copied()
                        .collect();
                    for id in new {
                        let incoming = &self.versions[id];
                        self.nodes[to].clock = receive_clock(
                            self.nodes[to].clock,
                            incoming.hlc,
                            physical(&self.nodes[to], now, events),
                        );
                        for (index, value) in incoming.vector.iter().enumerate() {
                            self.nodes[to].vector[index] = self.nodes[to].vector[index].max(*value);
                        }
                        self.nodes[to].seen.insert(id);
                        self.merge(to, id);
                        self.record(now, to, "receive");
                        changed = true;
                    }
                }
            }
            if !changed {
                break;
            }
        }
    }
    fn record(&mut self, now: f64, actor: usize, action: &str) {
        let mut state = BTreeMap::new();
        for node in &self.nodes {
            if node.clock.0.is_finite() {
                state.insert(
                    format!("{}:hlcPhysical", node.id),
                    LabValue::Number(node.clock.0),
                );
                state.insert(
                    format!("{}:hlcLogical", node.id),
                    LabValue::Number(node.clock.1 as f64),
                );
            }
            for (index, value) in node.vector.iter().enumerate() {
                state.insert(
                    format!("{}:vector:{}", node.id, self.nodes[index].id),
                    LabValue::Number(*value as f64),
                );
            }
            for (key, ids) in &node.values {
                state.insert(
                    format!("{}:siblings:{key}", node.id),
                    LabValue::Number(ids.len() as f64),
                );
                for (index, id) in ids.iter().enumerate() {
                    state.insert(
                        format!("{}:value:{key}:{index}", node.id),
                        LabValue::Text(self.versions[*id].value.clone()),
                    );
                }
            }
        }
        step(
            &mut self.result,
            now * 1000.0,
            &self.nodes[actor].id,
            action,
            state,
        );
    }
}
