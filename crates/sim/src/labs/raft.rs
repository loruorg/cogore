//! Raft-like elections and durable logs with delayed messages and majority commits.
use super::{alive, anomaly, connected, empty, step, validate_events};
use crate::{LabAnomalyKind as Anomaly, LabKind, LabResult, LabValue, SimError, rng::Stream};
use cogore_content::{Event, LabSpec, PropertyValue};
use std::{
    cmp::Ordering,
    collections::{BTreeMap, BTreeSet, BinaryHeap},
};

#[derive(Clone, Copy, PartialEq)]
enum Role {
    Follower,
    Candidate,
    Leader,
}
#[derive(Clone, PartialEq)]
struct Entry {
    term: u64,
    request: Option<usize>,
    value: String,
}
struct Node {
    id: String,
    initial_alive: bool,
    alive: bool,
    role: Role,
    term: u64,
    voted_for: Option<usize>,
    votes: BTreeSet<usize>,
    log: Vec<Entry>,
    commit: usize,
    next: Vec<usize>,
    matched: Vec<usize>,
    timer: u64,
    random: Stream,
    heartbeat: u64,
    election_min: u64,
    election_max: u64,
}
#[derive(Clone)]
enum Action {
    Timeout {
        node: usize,
        generation: u64,
    },
    Heartbeat {
        node: usize,
        term: u64,
    },
    Network,
    RequestVote {
        from: usize,
        to: usize,
        term: u64,
        last_term: u64,
        last_index: usize,
    },
    Vote {
        from: usize,
        to: usize,
        term: u64,
        grant: bool,
    },
    Append {
        from: usize,
        to: usize,
        term: u64,
        previous: usize,
        previous_term: u64,
        entries: Vec<Entry>,
        commit: usize,
    },
    Ack {
        from: usize,
        to: usize,
        term: u64,
        success: bool,
        matched: usize,
    },
    Client {
        request: usize,
    },
}
struct Task {
    at: u64,
    sequence: u64,
    action: Action,
}
impl PartialEq for Task {
    fn eq(&self, other: &Self) -> bool {
        self.at == other.at && self.sequence == other.sequence
    }
}
impl Eq for Task {}
impl PartialOrd for Task {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}
impl Ord for Task {
    fn cmp(&self, other: &Self) -> Ordering {
        other
            .at
            .cmp(&self.at)
            .then(other.sequence.cmp(&self.sequence))
    }
}
struct Engine<'a> {
    nodes: Vec<Node>,
    events: &'a [Event],
    links: Option<&'a BTreeSet<String>>,
    waves: &'a [(u64, u64)],
    healthy_wave_micros: u64,
    entries: &'a [String],
    fencing: bool,
    queue: BinaryHeap<Task>,
    sequence: u64,
    now: u64,
    horizon: u64,
    highest_fence: u64,
    committed: BTreeSet<usize>,
    discarded: BTreeSet<usize>,
    split_terms: BTreeSet<u64>,
    missing_since: Option<u64>,
    result: LabResult,
}
fn micros(ms: f64) -> u64 {
    (ms * 1000.0).round().max(1.0) as u64
}
pub fn run(spec: &LabSpec, seed: u64, events: &[Event]) -> Result<LabResult, SimError> {
    run_with_workload(spec, spec, seed, events)
}

pub(super) fn run_with_workload(
    spec: &LabSpec,
    workload: &LabSpec,
    seed: u64,
    events: &[Event],
) -> Result<LabResult, SimError> {
    Ok(run_model(spec, workload, seed, events, None, &[])?.0)
}

/// Board peers use one bidirectional link per pair. The standalone lab keeps its full mesh.
pub(crate) fn run_on_board(
    spec: &LabSpec,
    workload: &LabSpec,
    seed: u64,
    events: &[Event],
    links: &BTreeSet<String>,
    waves: &[(u64, u64)],
) -> Result<(LabResult, Option<f64>), SimError> {
    cogore_content::validate::validate_lab(spec)
        .map_err(|error| SimError::Invalid(error.to_string()))?;
    if events
        .iter()
        .any(|event| !event.at().is_finite() || event.at() < 0.0)
    {
        return Err(SimError::Invalid("Lab event time is invalid".into()));
    }
    run_model(spec, workload, seed, events, Some(links), waves)
}

fn run_model(
    spec: &LabSpec,
    workload: &LabSpec,
    seed: u64,
    events: &[Event],
    links: Option<&BTreeSet<String>>,
    waves: &[(u64, u64)],
) -> Result<(LabResult, Option<f64>), SimError> {
    let LabSpec::Raft {
        heartbeat_ms: workload_heartbeat_ms,
        election_max_ms: workload_election_max_ms,
        ..
    } = workload
    else {
        return Err(SimError::Invalid(
            "Expected an authored Raft workload".into(),
        ));
    };
    let workload_heartbeat = micros(*workload_heartbeat_ms);
    let workload_maximum = micros(*workload_election_max_ms);
    let LabSpec::Raft {
        nodes,
        heartbeat_ms,
        election_min_ms,
        election_max_ms,
        fencing,
        entries,
    } = spec
    else {
        return Err(SimError::Invalid("Expected a Raft lab".into()));
    };
    let ids: Vec<_> = nodes.iter().map(|node| node.id.clone()).collect();
    validate_events(&ids, events, false)?;
    if entries.len() > 1024
        || *election_max_ms > 10_000.0
        || events.iter().any(|event| event.at() > 300.0)
    {
        return Err(SimError::Invalid(
            "Raft lab exceeds its event or time limit".into(),
        ));
    }
    let heartbeat = micros(*heartbeat_ms);
    let minimum = micros(*election_min_ms);
    let maximum = micros(*election_max_ms);
    let last_event = events
        .iter()
        .map(|event| match event {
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
            } => at + duration,
            _ => event.at(),
        })
        .fold(0.0, f64::max);
    if last_event > 300.0 {
        return Err(SimError::Invalid(
            "Raft event duration exceeds five minutes".into(),
        ));
    }
    let last_event = (last_event * 1_000_000.0).round() as u64;
    // Authored timing fixes the work and the observation window. Player timers
    // change only the election and heartbeat actions above.
    let first_write = workload_maximum * 2;
    let spacing = if entries.len() > 1 {
        workload_heartbeat.max(last_event.saturating_sub(first_write) / (entries.len() - 1) as u64)
    } else {
        workload_heartbeat
    };
    let horizon = (last_event.max(first_write + spacing * entries.len() as u64)
        + workload_maximum * 6)
        .max(waves.last().map_or(0, |(_, end)| *end));
    let mut engine = Engine {
        nodes: nodes
            .iter()
            .map(|node| Node {
                id: node.id.clone(),
                initial_alive: node.alive,
                alive: node.alive,
                role: Role::Follower,
                term: 0,
                voted_for: None,
                votes: BTreeSet::new(),
                log: vec![],
                commit: 0,
                next: vec![0; nodes.len()],
                matched: vec![0; nodes.len()],
                timer: 0,
                random: Stream::new(seed, &node.id, "raft-election"),
                heartbeat,
                election_min: minimum,
                election_max: maximum,
            })
            .collect(),
        events,
        links,
        waves,
        healthy_wave_micros: 0,
        entries,
        fencing: *fencing,
        queue: BinaryHeap::new(),
        sequence: 0,
        now: 0,
        horizon,
        highest_fence: 0,
        committed: BTreeSet::new(),
        discarded: BTreeSet::new(),
        split_terms: BTreeSet::new(),
        missing_since: Some(0),
        result: empty(LabKind::Raft),
    };
    for node in 0..engine.nodes.len() {
        engine.reset_timeout(node);
    }
    engine.schedule(0, Action::Network);
    for event in events {
        engine.schedule((event.at() * 1_000_000.0).round() as u64, Action::Network);
        if let Event::Partition { at, duration, .. }
        | Event::Fail {
            at,
            duration: Some(duration),
            ..
        }
        | Event::Cut {
            at,
            duration: Some(duration),
            ..
        } = event
        {
            engine.schedule(
                ((at + duration) * 1_000_000.0).round() as u64,
                Action::Network,
            );
        }
    }
    for request in 0..entries.len() {
        engine.schedule(
            first_write + spacing * request as u64,
            Action::Client { request },
        );
    }
    let mut actions = 0;
    while let Some(task) = engine.queue.pop() {
        if task.at > horizon {
            break;
        }
        actions += 1;
        if actions > 500_000 {
            return Err(SimError::Invalid(
                "Raft lab exceeds the message limit".into(),
            ));
        }
        engine.observe_wave_time(task.at);
        engine.now = task.at;
        engine.execute(task.action)?;
    }
    engine.observe_wave_time(horizon);
    // A previous successful election must not hide a later unresolved outage.
    // With no election at all, the report adapter keeps the observed lower bound.
    if let Some(start) = engine.missing_since
        && engine.result.metrics.election_time_ms.is_some()
    {
        engine.record_unavailability(start);
    }
    engine.result.metrics.committed_entries = engine.committed.len() as u32;
    let lost: Vec<_> = engine
        .discarded
        .difference(&engine.committed)
        .copied()
        .collect();
    engine.result.metrics.lost_entries = lost.len() as u32;
    if !lost.is_empty() {
        anomaly(
            &mut engine.result,
            Anomaly::LostEntry,
            vec!["log".into()],
            "lab.raft.lostEntry",
        );
    }
    engine.result.complete = engine.committed.len() == entries.len();
    engine.result.pass = engine.result.complete
        && engine.result.metrics.lost_entries == 0
        && engine.result.metrics.stale_leader_writes == 0;
    engine.record(None, "settled");
    let wave_micros: u64 = waves.iter().map(|(start, end)| end - start).sum();
    let fraction =
        (wave_micros > 0).then(|| engine.healthy_wave_micros as f64 / wave_micros as f64);
    Ok((engine.result, fraction))
}
impl Engine<'_> {
    fn has_majority_leader(&self) -> bool {
        self.nodes.iter().enumerate().any(|(index, node)| {
            node.alive
                && node.role == Role::Leader
                && (0..self.nodes.len())
                    .filter(|peer| self.can_deliver(index, *peer))
                    .count()
                    >= self.majority()
        })
    }

    fn observe_wave_time(&mut self, until: u64) {
        if self.waves.is_empty() || !self.has_majority_leader() {
            return;
        }
        for &(start, end) in self.waves {
            self.healthy_wave_micros += until.min(end).saturating_sub(self.now.max(start));
        }
    }

    fn record_unavailability(&mut self, start: u64) {
        let elapsed = (self.now - start) as f64 / 1000.0;
        self.result.metrics.election_time_ms = Some(
            self.result
                .metrics
                .election_time_ms
                .unwrap_or(0.0)
                .max(elapsed),
        );
    }

    fn majority(&self) -> usize {
        self.nodes.len() / 2 + 1
    }
    fn schedule(&mut self, at: u64, action: Action) {
        if at <= self.horizon {
            self.sequence += 1;
            self.queue.push(Task {
                at,
                sequence: self.sequence,
                action,
            });
        }
    }
    fn reset_timeout(&mut self, index: usize) {
        let node = &mut self.nodes[index];
        node.timer += 1;
        let delay = node.election_min
            + ((node.election_max - node.election_min) as f64 * node.random.uniform()) as u64;
        let generation = node.timer;
        self.schedule(
            self.now + delay,
            Action::Timeout {
                node: index,
                generation,
            },
        );
    }
    fn can_deliver(&self, from: usize, to: usize) -> bool {
        self.nodes[from].alive
            && self.nodes[to].alive
            && (from == to
                || self.links.is_none_or(|links| {
                    links.contains(&super::connection_id(
                        &self.nodes[from].id,
                        &self.nodes[to].id,
                    ))
                }))
            && connected(
                &self.nodes[from].id,
                &self.nodes[to].id,
                self.now as f64 / 1_000_000.0,
                self.events,
            )
    }
    fn send(&mut self, from: usize, action: Action) {
        let delay = (self.nodes[from].heartbeat / 5).clamp(1000, 10_000);
        self.schedule(self.now + delay, action);
    }
    fn step_down(&mut self, index: usize, term: u64) {
        let was_leader = self.nodes[index].role == Role::Leader;
        if term > self.nodes[index].term {
            self.nodes[index].term = term;
            self.nodes[index].voted_for = None;
        }
        self.nodes[index].role = Role::Follower;
        self.nodes[index].votes.clear();
        if was_leader {
            self.reset_timeout(index);
        }
    }
    fn record(&mut self, actor: Option<usize>, action: &str) {
        let mut state = BTreeMap::new();
        state.insert("fence".into(), LabValue::Number(self.highest_fence as f64));
        state.insert(
            "committedEntries".into(),
            LabValue::Number(self.committed.len() as f64),
        );
        for node in &self.nodes {
            let id = &node.id;
            state.insert(format!("{id}:alive"), LabValue::Flag(node.alive));
            state.insert(
                format!("{id}:role"),
                LabValue::Text(
                    match node.role {
                        Role::Follower => "follower",
                        Role::Candidate => "candidate",
                        Role::Leader => "leader",
                    }
                    .into(),
                ),
            );
            state.insert(format!("{id}:term"), LabValue::Number(node.term as f64));
            state.insert(
                format!("{id}:commitIndex"),
                LabValue::Number(node.commit as f64),
            );
            state.insert(
                format!("{id}:votedFor"),
                node.voted_for.map_or(LabValue::Null, |index| {
                    LabValue::Text(self.nodes[index].id.clone())
                }),
            );
            for (index, entry) in node.log.iter().enumerate() {
                state.insert(
                    format!("{id}:log:{}:term", index + 1),
                    LabValue::Number(entry.term as f64),
                );
                state.insert(
                    format!("{id}:log:{}:value", index + 1),
                    LabValue::Text(entry.value.clone()),
                );
            }
        }
        let actor = actor.map_or("network", |index| self.nodes[index].id.as_str());
        step(
            &mut self.result,
            self.now as f64 / 1000.0,
            actor,
            action,
            state,
        );
    }
    fn append(&mut self, from: usize, to: usize) {
        let node = &self.nodes[from];
        let previous = node.next[to].min(node.log.len());
        let previous_term = if previous == 0 {
            0
        } else {
            node.log[previous - 1].term
        };
        self.send(
            from,
            Action::Append {
                from,
                to,
                term: node.term,
                previous,
                previous_term,
                entries: node.log[previous..].to_vec(),
                commit: node.commit,
            },
        );
    }
    fn become_leader(&mut self, index: usize) {
        let count = self.nodes.len();
        let term = self.nodes[index].term;
        self.nodes[index].role = Role::Leader;
        self.nodes[index].timer += 1;
        let length = self.nodes[index].log.len();
        self.nodes[index].next = vec![length; count];
        self.nodes[index].matched = vec![0; count];
        // A current-term no-op lets a new leader safely commit older entries.
        self.nodes[index].log.push(Entry {
            term,
            request: None,
            value: "noop".into(),
        });
        self.nodes[index].matched[index] = length + 1;
        self.highest_fence = self.highest_fence.max(term);
        if let Some(start) = self.missing_since.take() {
            self.record_unavailability(start);
        }
        self.record(Some(index), "leader");
        self.schedule(self.now, Action::Heartbeat { node: index, term });
    }
    fn commit(&mut self, index: usize) -> Result<(), SimError> {
        let term = self.nodes[index].term;
        let old = self.nodes[index].commit;
        let latest = (old + 1..=self.nodes[index].log.len()).rev().find(|n| {
            self.nodes[index].log[*n - 1].term == term
                && self.nodes[index]
                    .matched
                    .iter()
                    .filter(|matched| **matched >= *n)
                    .count()
                    >= self.majority()
        });
        if let Some(latest) = latest {
            self.nodes[index].commit = latest;
            for entry in &self.nodes[index].log[old..latest] {
                if let Some(request) = entry.request {
                    self.committed.insert(request);
                }
            }
            self.record(Some(index), "commit");
            for peer in 0..self.nodes.len() {
                if peer != index {
                    self.append(index, peer);
                }
            }
        }
        Ok(())
    }
    fn network(&mut self) -> Result<(), SimError> {
        let now = self.now as f64 / 1_000_000.0;
        for index in 0..self.nodes.len() {
            let live = alive(
                &self.nodes[index].id,
                self.nodes[index].initial_alive,
                now,
                self.events,
            );
            if live != self.nodes[index].alive {
                self.nodes[index].alive = live;
                self.nodes[index].role = Role::Follower;
                self.nodes[index].timer += 1;
                if live {
                    self.reset_timeout(index);
                }
            }
            let mut heartbeat = self.nodes[index].heartbeat;
            let mut minimum = self.nodes[index].election_min;
            let mut maximum = self.nodes[index].election_max;
            let mut changes: Vec<_> = self
                .events
                .iter()
                .filter_map(|event| match event {
                    Event::ConfigChange {
                        at, part, props, ..
                    } if *at <= now && part == &self.nodes[index].id => Some((*at, props)),
                    _ => None,
                })
                .collect();
            changes.sort_by(|a, b| a.0.total_cmp(&b.0));
            for (_, props) in changes {
                for (key, value) in props {
                    let PropertyValue::Number(value) = value else {
                        return Err(SimError::Invalid(
                            "Raft timeout settings must be numbers".into(),
                        ));
                    };
                    if !value.is_finite() || *value <= 0.0 || *value > 10_000.0 {
                        return Err(SimError::Invalid(
                            "Raft timeout is outside its range".into(),
                        ));
                    }
                    match key.as_str() {
                        "heartbeatMs" => heartbeat = micros(*value),
                        "electionMinMs" => minimum = micros(*value),
                        "electionMaxMs" => maximum = micros(*value),
                        _ => unreachable!(),
                    }
                }
            }
            if heartbeat >= minimum || minimum >= maximum {
                return Err(SimError::Invalid("Raft timeout range is invalid".into()));
            }
            if (heartbeat, minimum, maximum)
                != (
                    self.nodes[index].heartbeat,
                    self.nodes[index].election_min,
                    self.nodes[index].election_max,
                )
            {
                self.nodes[index].heartbeat = heartbeat;
                self.nodes[index].election_min = minimum;
                self.nodes[index].election_max = maximum;
                self.reset_timeout(index);
            }
        }
        let leader = self.has_majority_leader();
        if leader {
            if let Some(start) = self.missing_since.take() {
                // Healing can restore the existing leader without a new election.
                self.record_unavailability(start);
            }
        } else if self.missing_since.is_none() {
            self.missing_since = Some(self.now);
        }
        self.record(None, "network");
        Ok(())
    }
    fn execute(&mut self, action: Action) -> Result<(), SimError> {
        match action {
            Action::Network => self.network()?,
            Action::Timeout { node, generation } => {
                if !self.nodes[node].alive
                    || self.nodes[node].role == Role::Leader
                    || self.nodes[node].timer != generation
                {
                    return Ok(());
                }
                let old_term = self.nodes[node].term;
                if self.nodes[node].role == Role::Candidate
                    && self
                        .nodes
                        .iter()
                        .filter(|other| {
                            other.alive && other.role == Role::Candidate && other.term == old_term
                        })
                        .count()
                        > 1
                    && self.split_terms.insert(old_term)
                {
                    self.result.metrics.split_votes += 1;
                    anomaly(
                        &mut self.result,
                        Anomaly::SplitVote,
                        self.nodes
                            .iter()
                            .filter(|other| other.term == old_term && other.role == Role::Candidate)
                            .map(|node| node.id.clone())
                            .collect(),
                        "lab.raft.splitVote",
                    );
                }
                self.nodes[node].term += 1;
                let term = self.nodes[node].term;
                self.nodes[node].role = Role::Candidate;
                self.nodes[node].voted_for = Some(node);
                self.nodes[node].votes = BTreeSet::from([node]);
                self.reset_timeout(node);
                self.record(Some(node), "election");
                let last_term = self.nodes[node].log.last().map_or(0, |entry| entry.term);
                let last_index = self.nodes[node].log.len();
                for to in 0..self.nodes.len() {
                    if to != node {
                        self.send(
                            node,
                            Action::RequestVote {
                                from: node,
                                to,
                                term,
                                last_term,
                                last_index,
                            },
                        );
                    }
                }
            }
            Action::RequestVote {
                from,
                to,
                term,
                last_term,
                last_index,
            } => {
                if !self.can_deliver(from, to) {
                    return Ok(());
                }
                if term > self.nodes[to].term {
                    self.step_down(to, term);
                }
                let own = (
                    self.nodes[to].log.last().map_or(0, |entry| entry.term),
                    self.nodes[to].log.len(),
                );
                let grant = term == self.nodes[to].term
                    && self.nodes[to].voted_for.is_none_or(|voted| voted == from)
                    && (last_term, last_index) >= own;
                if grant {
                    self.nodes[to].voted_for = Some(from);
                    self.reset_timeout(to);
                    self.record(Some(to), "vote");
                }
                self.send(
                    to,
                    Action::Vote {
                        from: to,
                        to: from,
                        term: self.nodes[to].term,
                        grant,
                    },
                );
            }
            Action::Vote {
                from,
                to,
                term,
                grant,
            } => {
                if !self.can_deliver(from, to) {
                    return Ok(());
                }
                if term > self.nodes[to].term {
                    self.step_down(to, term);
                    return Ok(());
                }
                if self.nodes[to].role == Role::Candidate && term == self.nodes[to].term && grant {
                    self.nodes[to].votes.insert(from);
                    if self.nodes[to].votes.len() >= self.majority() {
                        self.become_leader(to);
                    }
                }
            }
            Action::Heartbeat { node, term } => {
                if !self.nodes[node].alive
                    || self.nodes[node].role != Role::Leader
                    || self.nodes[node].term != term
                {
                    return Ok(());
                }
                for peer in 0..self.nodes.len() {
                    if peer != node {
                        self.append(node, peer);
                    }
                }
                self.schedule(
                    self.now + self.nodes[node].heartbeat,
                    Action::Heartbeat { node, term },
                );
            }
            Action::Append {
                from,
                to,
                term,
                previous,
                previous_term,
                entries,
                commit,
            } => {
                if !self.can_deliver(from, to) {
                    return Ok(());
                }
                if term < self.nodes[to].term {
                    self.send(
                        to,
                        Action::Ack {
                            from: to,
                            to: from,
                            term: self.nodes[to].term,
                            success: false,
                            matched: self.nodes[to].log.len(),
                        },
                    );
                    return Ok(());
                }
                self.step_down(to, term);
                self.reset_timeout(to);
                let matched = previous + entries.len();
                let agrees = previous <= self.nodes[to].log.len()
                    && (previous == 0 || self.nodes[to].log[previous - 1].term == previous_term);
                if !agrees {
                    self.send(
                        to,
                        Action::Ack {
                            from: to,
                            to: from,
                            term,
                            success: false,
                            matched: self.nodes[to].log.len(),
                        },
                    );
                    return Ok(());
                }
                let mut changed = false;
                for (offset, entry) in entries.into_iter().enumerate() {
                    let at = previous + offset;
                    if self.nodes[to].log.get(at).is_some_and(|old| old != &entry) {
                        if at < self.nodes[to].commit {
                            return Err(SimError::Invalid(
                                "Raft attempted to replace a committed log entry".into(),
                            ));
                        }
                        for old in &self.nodes[to].log[at..] {
                            if let Some(request) = old.request {
                                self.discarded.insert(request);
                            }
                        }
                        self.nodes[to].log.truncate(at);
                        changed = true;
                    }
                    if self.nodes[to].log.len() == at {
                        self.nodes[to].log.push(entry);
                        changed = true;
                    }
                }
                let next_commit = commit.min(self.nodes[to].log.len());
                if next_commit > self.nodes[to].commit {
                    self.nodes[to].commit = next_commit;
                    changed = true;
                }
                if changed {
                    self.record(Some(to), "append");
                }
                self.send(
                    to,
                    Action::Ack {
                        from: to,
                        to: from,
                        term,
                        success: true,
                        matched,
                    },
                );
            }
            Action::Ack {
                from,
                to,
                term,
                success,
                matched,
            } => {
                if !self.can_deliver(from, to) {
                    return Ok(());
                }
                if term > self.nodes[to].term {
                    self.step_down(to, term);
                    return Ok(());
                }
                if self.nodes[to].role != Role::Leader || term != self.nodes[to].term {
                    return Ok(());
                }
                if success {
                    self.nodes[to].matched[from] = self.nodes[to].matched[from].max(matched);
                    self.nodes[to].next[from] = matched;
                    self.commit(to)?;
                } else {
                    self.nodes[to].next[from] =
                        self.nodes[to].next[from].saturating_sub(1).min(matched);
                    self.append(to, from);
                }
            }
            Action::Client { request } => {
                if self.committed.contains(&request) {
                    return Ok(());
                }
                let leaders: Vec<_> = self
                    .nodes
                    .iter()
                    .enumerate()
                    .filter(|(_, node)| node.alive && node.role == Role::Leader)
                    .map(|(index, _)| index)
                    .collect();
                if leaders.is_empty() {
                    self.schedule(
                        self.now + self.nodes[0].heartbeat,
                        Action::Client { request },
                    );
                    return Ok(());
                }
                for node in leaders {
                    if self.nodes[node]
                        .log
                        .iter()
                        .any(|entry| entry.request == Some(request))
                    {
                        continue;
                    }
                    let stale = self.nodes[node].term < self.highest_fence;
                    if stale && self.fencing {
                        self.record(Some(node), "fenceRejected");
                        continue;
                    }
                    if stale {
                        self.result.metrics.stale_leader_writes += 1;
                        anomaly(
                            &mut self.result,
                            Anomaly::StaleLeaderWrite,
                            vec![self.nodes[node].id.clone()],
                            "lab.raft.staleLeaderWrite",
                        );
                    }
                    let term = self.nodes[node].term;
                    self.nodes[node].log.push(Entry {
                        term,
                        request: Some(request),
                        value: self.entries[request].clone(),
                    });
                    self.nodes[node].matched[node] = self.nodes[node].log.len();
                    self.record(Some(node), "clientWrite");
                    for peer in 0..self.nodes.len() {
                        if peer != node {
                            self.append(node, peer);
                        }
                    }
                }
                // A client retries an uncommitted request after one election window.
                self.schedule(
                    self.now + self.nodes[0].election_max,
                    Action::Client { request },
                );
            }
        }
        Ok(())
    }
}
