//! Path scenarios (round C1): rounds of the workload under level events.
//! Each round sees the network as it is at its start. One engine run per
//! distinct route variant gives the message times; this module combines them.
//! A level with no scenario never reaches this module.
use cogore_content::{
    BoardSnapshot, Event, SurviveSpec,
    path::{PathError, PathId, PathSegment, PathSpec, PathWorkload, RouteBinding},
};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

pub(super) const PS_PER_SECOND: f64 = 1.0e12;
/// Rounds times messages per round. A larger plan is an author error.
const MAX_MESSAGE_ROUNDS: u64 = 2_000_000;

fn error(message: impl Into<String>) -> PathError {
    PathError::at("scenario", message)
}

/// Seconds to whole picoseconds. Scenario clocks stay under 10^7 seconds.
pub(super) fn ps(seconds: f64) -> Result<u64, PathError> {
    let value = (seconds * PS_PER_SECOND).round();
    if !value.is_finite() || value < 0.0 || value > 1.0e19 {
        return Err(error("A scenario time is outside its bounds."));
    }
    Ok(value as u64)
}

/// Which training collective a variant runs in place of the source workload.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) enum CollectiveKind {
    Data,
    Tensor,
    /// Round D1: the pipeline source run of a training step (a cache key only).
    #[serde(skip)]
    Pipeline,
}

/// One checked engine run of a scenario: route overrides and an optional
/// training collective. The engine checks that each choice is permitted.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(super) struct RunVariant {
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub routes: Vec<RouteBinding>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub collective: Option<CollectiveKind>,
    /// Round D1: one more ring of the collective (an index into its groups).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub group: Option<u16>,
}
impl RunVariant {
    pub fn is_empty(&self) -> bool {
        self.routes.is_empty() && self.collective.is_none() && self.group.is_none()
    }
    fn key(&self) -> String {
        serde_json::to_string(self).unwrap_or_default()
    }
}

#[derive(Clone, Debug)]
enum FaultKind {
    Link(String),
    Parts(BTreeSet<String>),
    Loss(String, f64),
    Slow(String, f64),
}
#[derive(Clone, Debug)]
struct Fault {
    start: u64,
    end: Option<u64>,
    kind: FaultKind,
}

/// The faults active at one time, by board part and board link IDs.
#[derive(Clone, Debug, Default, PartialEq)]
pub(super) struct FaultState {
    pub links: BTreeSet<String>,
    pub parts: BTreeSet<String>,
    pub loss: BTreeMap<String, f64>,
    pub slow: BTreeMap<String, f64>,
}

/// All level events (and Survive wave events) of one board, in picoseconds.
#[derive(Clone, Debug, Default)]
pub(super) struct Timeline {
    faults: Vec<Fault>,
}

fn zone_parts(board: &BoardSnapshot, zone: &str) -> BTreeSet<String> {
    let mut zones = BTreeSet::from([zone.to_owned()]);
    loop {
        let before = zones.len();
        for row in &board.zones {
            if row
                .parent
                .as_ref()
                .is_some_and(|parent| zones.contains(parent))
            {
                zones.insert(row.id.clone());
            }
        }
        if zones.len() == before {
            break;
        }
    }
    board
        .parts
        .iter()
        .filter(|part| {
            part.parent
                .as_ref()
                .is_some_and(|parent| zones.contains(parent))
        })
        .map(|part| part.id.clone())
        .collect()
}

/// A wave event time is relative to its wave start.
fn in_wave(event: &Event, offset: f64) -> Event {
    let mut event = event.clone();
    match &mut event {
        Event::Cut { at, .. }
        | Event::Heal { at, .. }
        | Event::Fail { at, .. }
        | Event::Recover { at, .. }
        | Event::Loss { at, .. }
        | Event::Slow { at, .. } => *at += offset,
        _ => {}
    }
    event
}

impl Timeline {
    pub fn new(
        events: &[Event],
        survive: Option<&SurviveSpec>,
        board: &BoardSnapshot,
    ) -> Result<Self, PathError> {
        let mut all: Vec<Event> = events.to_vec();
        if let Some(survive) = survive {
            for wave in &survive.waves {
                for event in &wave.events {
                    all.push(in_wave(event, wave.at));
                }
            }
        }
        all.sort_by(|a, b| a.at().total_cmp(&b.at()));
        let mut faults = Vec::new();
        for (at, event) in all.iter().enumerate() {
            let start = ps(event.at())?;
            let until = |duration: &Option<f64>, closes: &dyn Fn(&Event) -> bool| {
                if let Some(duration) = duration {
                    return ps(event.at() + duration).map(Some);
                }
                all[at + 1..]
                    .iter()
                    .find(|later| closes(later))
                    .map(|later| ps(later.at()))
                    .transpose()
            };
            match event {
                Event::Cut {
                    connection,
                    duration,
                    ..
                } => faults.push(Fault {
                    start,
                    end: until(duration, &|later| {
                        matches!(later, Event::Heal { connection: c, .. } if c == connection)
                    })?,
                    kind: FaultKind::Link(connection.clone()),
                }),
                Event::Fail {
                    part,
                    zone,
                    duration,
                    ..
                } => {
                    let parts = match (part, zone) {
                        (Some(part), _) => BTreeSet::from([part.clone()]),
                        (None, Some(zone)) => zone_parts(board, zone),
                        (None, None) => BTreeSet::new(),
                    };
                    faults.push(Fault {
                        start,
                        end: until(duration, &|later| {
                            matches!(later, Event::Recover { part: p, zone: z, .. } if p == part && z == zone)
                        })?,
                        kind: FaultKind::Parts(parts),
                    });
                }
                Event::Loss {
                    connection,
                    p,
                    duration,
                    ..
                } => faults.push(Fault {
                    start,
                    end: Some(ps(event.at() + duration)?),
                    kind: FaultKind::Loss(connection.clone(), *p),
                }),
                Event::Slow {
                    part,
                    factor,
                    duration,
                    ..
                } => faults.push(Fault {
                    start,
                    end: Some(ps(event.at() + duration)?),
                    kind: FaultKind::Slow(part.clone(), factor.max(1.0)),
                }),
                Event::Heal { .. } | Event::Recover { .. } => {}
                _ => {
                    return Err(error(
                        "Path scenarios support cut, heal, fail, recover, loss and slow events.",
                    ));
                }
            }
        }
        Ok(Self { faults })
    }

    /// The faults whose shifted interval contains `time`.
    pub fn state(&self, time: u64, shift: u64) -> FaultState {
        let mut state = FaultState::default();
        for fault in &self.faults {
            let start = fault.start.saturating_add(shift);
            let end = fault.end.map(|end| end.saturating_add(shift));
            if time < start || end.is_some_and(|end| time >= end) {
                continue;
            }
            match &fault.kind {
                FaultKind::Link(id) => {
                    state.links.insert(id.clone());
                }
                FaultKind::Parts(ids) => state.parts.extend(ids.iter().cloned()),
                FaultKind::Loss(id, p) => {
                    let old = state.loss.entry(id.clone()).or_insert(0.0);
                    *old = 1.0 - (1.0 - *old) * (1.0 - p);
                }
                FaultKind::Slow(id, factor) => {
                    let old = state.slow.entry(id.clone()).or_insert(1.0);
                    *old = old.max(*factor);
                }
            }
        }
        state
    }

    /// All times when the shifted state can change, sorted.
    pub fn changes(&self, shift: u64) -> Vec<u64> {
        let mut times: Vec<u64> = self
            .faults
            .iter()
            .flat_map(|fault| [Some(fault.start), fault.end])
            .flatten()
            .map(|time| time.saturating_add(shift))
            .collect();
        times.sort_unstable();
        times.dedup();
        times
    }

    /// The first start of a part failure in [from, to) for these parts.
    pub fn next_part_failure(&self, parts: &BTreeSet<String>, from: u64, to: u64) -> Option<u64> {
        self.faults
            .iter()
            .filter(|fault| {
                fault.start >= from
                    && fault.start < to
                    && matches!(&fault.kind, FaultKind::Parts(ids) if ids.iter().any(|id| parts.contains(id)))
            })
            .map(|fault| fault.start)
            .min()
    }

    /// When the given parts are all up again after `time` (None: never).
    pub fn parts_up_after(&self, parts: &BTreeSet<String>, time: u64) -> Option<u64> {
        let mut at = time;
        loop {
            let state = self.state(at, 0);
            if !state.parts.iter().any(|id| parts.contains(id)) {
                return Some(at);
            }
            let next = self
                .faults
                .iter()
                .filter(|fault| matches!(&fault.kind, FaultKind::Parts(ids) if ids.iter().any(|id| parts.contains(id))))
                .filter_map(|fault| fault.end)
                .filter(|end| *end > at)
                .min()?;
            at = next;
        }
    }
}

/// The physical status of one route under a fault state.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(super) struct RouteStatus {
    pub down: bool,
    pub loss: f64,
}

/// Map board IDs to the segments of one design.
pub(super) struct DesignFaults<'a> {
    spec: &'a PathSpec,
    node_parts: BTreeMap<&'a PathId, &'a PathId>,
}
impl<'a> DesignFaults<'a> {
    pub fn new(spec: &'a PathSpec) -> Self {
        Self {
            spec,
            node_parts: spec
                .nodes
                .iter()
                .filter_map(|node| node.board_part_id.as_ref().map(|part| (&node.id, part)))
                .collect(),
        }
    }
    fn node_down(&self, node: &PathId, state: &FaultState) -> bool {
        self.node_parts
            .get(node)
            .is_some_and(|part| state.parts.contains(part.as_str()))
    }
    pub fn route(&self, route_id: &PathId, state: &FaultState) -> RouteStatus {
        let Some(route) = self.spec.routes.iter().find(|route| &route.id == route_id) else {
            return RouteStatus {
                down: true,
                loss: 1.0,
            };
        };
        let mut status = RouteStatus::default();
        let mut keep = 1.0;
        for id in &route.segments {
            let Some(segment) = self.spec.segments.iter().find(|segment| match segment {
                PathSegment::Wire { id: s, .. }
                | PathSegment::Bus { id: s, .. }
                | PathSegment::Delay { id: s, .. } => s == id,
            }) else {
                continue;
            };
            let (from, to, link) = match segment {
                PathSegment::Wire {
                    from,
                    to,
                    board_connection_id,
                    ..
                }
                | PathSegment::Bus {
                    from,
                    to,
                    board_connection_id,
                    ..
                } => (from, to, board_connection_id.as_ref()),
                PathSegment::Delay { from, to, .. } => (from, to, None),
            };
            if self.node_down(from, state)
                || self.node_down(to, state)
                || link.is_some_and(|id| state.links.contains(id.as_str()))
            {
                status.down = true;
            }
            if let Some(p) = link.and_then(|id| state.loss.get(id.as_str())) {
                keep *= 1.0 - p;
            }
        }
        status.loss = 1.0 - keep;
        status
    }
    /// The slots of the source path set with their bound routes.
    pub fn bindings(&self) -> Vec<(&'a PathId, &'a PathId)> {
        self.spec
            .path_sets
            .first()
            .map(|set| {
                set.bindings
                    .iter()
                    .map(|binding| (&binding.slot, &binding.route_id))
                    .collect()
            })
            .unwrap_or_default()
    }
}

/// Backup routes of each slot: Build route order first, then the scenario list.
pub(super) fn backups(
    spec: &PathSpec,
    build: Option<&BTreeMap<PathId, Vec<PathId>>>,
) -> BTreeMap<PathId, Vec<PathId>> {
    let mut out: BTreeMap<PathId, Vec<PathId>> = build.cloned().unwrap_or_default();
    let routes: BTreeSet<_> = spec.routes.iter().map(|route| &route.id).collect();
    let bound: BTreeMap<_, _> = DesignFaults::new(spec).bindings().into_iter().collect();
    for row in spec
        .scenario
        .iter()
        .flat_map(|scenario| scenario.failover.iter().flatten())
    {
        let list = out.entry(row.slot.clone()).or_default();
        for id in &row.route_ids {
            if routes.contains(id) && bound.get(&row.slot) != Some(&id) && !list.contains(id) {
                list.push(id.clone());
            }
        }
    }
    out.retain(|_, list| !list.is_empty());
    out
}

/// The route of each slot that a detector with the known state picks.
/// Returns the variant routes (only slots that move) and the chosen route of each slot.
pub(super) fn choose_routes(
    design: &DesignFaults<'_>,
    backups: &BTreeMap<PathId, Vec<PathId>>,
    known: &FaultState,
) -> (Vec<RouteBinding>, BTreeMap<PathId, PathId>) {
    let mut moved = Vec::new();
    let mut chosen = BTreeMap::new();
    for (slot, bound) in design.bindings() {
        let candidates: Vec<&PathId> = std::iter::once(bound)
            .chain(backups.get(slot).into_iter().flatten())
            .collect();
        let pick = candidates
            .iter()
            .find(|route| {
                let status = design.route(route, known);
                !status.down && status.loss == 0.0
            })
            .or_else(|| {
                candidates
                    .iter()
                    .find(|route| !design.route(route, known).down)
            })
            .copied()
            .unwrap_or(bound);
        if pick != bound {
            moved.push(RouteBinding {
                slot: slot.clone(),
                route_id: pick.clone(),
            });
        }
        chosen.insert(slot.clone(), pick.clone());
    }
    (moved, chosen)
}

/// The slots that each logical message of a workload uses, by message index.
pub(super) fn message_slots(spec: &PathSpec) -> Vec<Vec<PathId>> {
    match &spec.workload {
        PathWorkload::OneWay { route_slot, .. } => vec![vec![route_slot.clone()]],
        PathWorkload::Rtt {
            request_slot,
            response_slot,
            ..
        } => vec![vec![request_slot.clone(), response_slot.clone()]],
        PathWorkload::Burst { sources } => sources
            .iter()
            .flat_map(|source| (0..source.count).map(|_| vec![source.route_slot.clone()]))
            .collect(),
        PathWorkload::Pipeline { microbatches, .. } => {
            let all: Vec<_> = DesignFaults::new(spec)
                .bindings()
                .into_iter()
                .map(|(slot, _)| slot.clone())
                .collect();
            (0..*microbatches).map(|_| all.clone()).collect()
        }
        _ => vec![
            DesignFaults::new(spec)
                .bindings()
                .into_iter()
                .map(|(slot, _)| slot.clone())
                .collect(),
        ],
    }
}

/// One message of one engine run.
#[derive(Clone, Copy, Debug)]
pub(super) struct MessageRun {
    pub completed: bool,
    pub latency_ps: u64,
}

/// A splitmix64 draw for one (round, message): the same board and seed give the same loss.
fn draw(seed: u64, round: u64, message: u64) -> f64 {
    let mut z = seed
        ^ round.wrapping_mul(0x9E37_79B9_7F4A_7C15)
        ^ message.wrapping_mul(0xBF58_476D_1CE4_E5B9);
    z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    z ^= z >> 31;
    (z >> 11) as f64 / (1_u64 << 53) as f64
}

/// Round D1: message indices of a majority commit in a burst workload.
struct QuorumPlan {
    acks: Vec<usize>,
    needed: usize,
    /// (request, reply) of each client. Empty: one commit at the leader.
    clients: Vec<(usize, usize)>,
}
impl QuorumPlan {
    fn new(spec: &PathSpec, quorum: &cogore_content::path::QuorumSpec) -> Result<Self, PathError> {
        let PathWorkload::Burst { sources } = &spec.workload else {
            return Err(error("A quorum law needs a burst workload."));
        };
        let index = |id: &PathId| {
            let mut at = 0_usize;
            for source in sources {
                if &source.id == id {
                    return Ok(at);
                }
                at += source.count as usize;
            }
            Err(error("A quorum source is missing."))
        };
        let mut clients = Vec::with_capacity(quorum.clients.len());
        for client in &quorum.clients {
            clients.push((index(&client.request)?, index(&client.reply)?));
        }
        Ok(Self {
            acks: quorum.acks.iter().map(index).collect::<Result<_, _>>()?,
            needed: quorum.needed as usize,
            clients,
        })
    }
    /// Commit times of one round: request + the `needed`-th fastest ack +
    /// reply for each client (None: no commit).
    fn commits(&self, arrived: &[Option<u64>]) -> Vec<Option<u64>> {
        let mut acks: Vec<u64> = self
            .acks
            .iter()
            .filter_map(|at| arrived.get(*at).copied().flatten())
            .collect();
        acks.sort_unstable();
        let ack = self
            .needed
            .checked_sub(1)
            .and_then(|at| acks.get(at).copied());
        if self.clients.is_empty() {
            return vec![ack];
        }
        self.clients
            .iter()
            .map(|(request, reply)| {
                let request = arrived.get(*request).copied().flatten()?;
                let reply = arrived.get(*reply).copied().flatten()?;
                request.checked_add(ack?)?.checked_add(reply)
            })
            .collect()
    }
}

/// Totals of periodic rounds.
#[derive(Clone, Debug, Default)]
pub(super) struct RoundTotals {
    pub messages: u64,
    pub on_time: u64,
    pub failed: u64,
    pub rounds: u64,
    pub good_rounds: u64,
    pub latencies: Vec<u64>,
    pub last_end_ps: u64,
}

/// Inputs for the periodic rounds of one board between `from` and `to`.
pub(super) struct Periodic<'a> {
    pub spec: &'a PathSpec,
    pub backups: &'a BTreeMap<PathId, Vec<PathId>>,
    pub timeline: &'a Timeline,
    pub detect_ps: u64,
    pub period_ps: u64,
    pub deadline_ps: Option<u64>,
    pub seed: u64,
    pub from: u64,
    pub to: u64,
}

pub(super) fn periodic(
    input: &Periodic<'_>,
    totals: &mut RoundTotals,
    execute: &mut dyn FnMut(&RunVariant) -> Result<Vec<MessageRun>, PathError>,
) -> Result<(), PathError> {
    let design = DesignFaults::new(input.spec);
    let slots = message_slots(input.spec);
    let first = input.from.div_ceil(input.period_ps);
    let last = if input.to == 0 {
        0
    } else {
        (input.to - 1) / input.period_ps + 1
    };
    let count = last.saturating_sub(first);
    if count.saturating_mul(slots.len() as u64) > MAX_MESSAGE_ROUNDS {
        return Err(error(
            "The scenario has more than 2,000,000 message rounds. Use a longer period.",
        ));
    }
    let mut cache: BTreeMap<String, Vec<MessageRun>> = BTreeMap::new();
    let quorum = match input.spec.scenario.as_ref() {
        Some(scenario) => scenario
            .quorum_law()?
            .map(|law| QuorumPlan::new(input.spec, &law))
            .transpose()?,
        None => None,
    };
    for round in first..last {
        let start = round * input.period_ps;
        let actual = input.timeline.state(start, 0);
        let known = input.timeline.state(start, input.detect_ps);
        let (moved, chosen) = choose_routes(&design, input.backups, &known);
        let variant = RunVariant {
            routes: moved,
            collective: None,
            group: None,
        };
        let key = variant.key();
        if !cache.contains_key(&key) {
            let runs = execute(&variant)?;
            if runs.len() != slots.len() {
                return Err(error("The run has a different message count."));
            }
            cache.insert(key.clone(), runs);
        }
        let runs = &cache[&key];
        let mut good = true;
        if let Some(plan) = &quorum {
            // Round D1: one commit per round from the burst messages.
            let mut arrived: Vec<Option<u64>> = Vec::with_capacity(runs.len());
            for (index, (run, slots)) in runs.iter().zip(&slots).enumerate() {
                let mut lost = !run.completed;
                let mut keep = 1.0;
                for slot in slots {
                    let status = design.route(&chosen[slot], &actual);
                    lost |= status.down;
                    keep *= 1.0 - status.loss;
                }
                if !lost && keep < 1.0 && draw(input.seed, round, index as u64) >= keep {
                    lost = true;
                }
                arrived.push((!lost).then_some(run.latency_ps));
            }
            for commit in plan.commits(&arrived) {
                totals.messages += 1;
                match commit {
                    None => {
                        totals.failed += 1;
                        good = false;
                    }
                    Some(latency) => {
                        totals.latencies.push(latency);
                        totals.last_end_ps = totals.last_end_ps.max(start.saturating_add(latency));
                        if input.deadline_ps.is_none_or(|deadline| latency <= deadline) {
                            totals.on_time += 1;
                        } else {
                            good = false;
                        }
                    }
                }
            }
            totals.rounds += 1;
            totals.good_rounds += u64::from(good);
            continue;
        }
        for (index, (run, slots)) in runs.iter().zip(&slots).enumerate() {
            let mut lost = !run.completed;
            let mut keep = 1.0;
            for slot in slots {
                let status = design.route(&chosen[slot], &actual);
                lost |= status.down;
                keep *= 1.0 - status.loss;
            }
            if !lost && keep < 1.0 && draw(input.seed, round, index as u64) >= keep {
                lost = true;
            }
            totals.messages += 1;
            if lost {
                totals.failed += 1;
                good = false;
                continue;
            }
            totals.latencies.push(run.latency_ps);
            totals.last_end_ps = totals.last_end_ps.max(start.saturating_add(run.latency_ps));
            if input
                .deadline_ps
                .is_none_or(|deadline| run.latency_ps <= deadline)
            {
                totals.on_time += 1;
            } else {
                good = false;
            }
        }
        totals.rounds += 1;
        totals.good_rounds += u64::from(good);
    }
    Ok(())
}

/// The p-th percentile (nearest rank) of sorted values.
pub(super) fn quantile(sorted: &[u64], percent: usize) -> u64 {
    if sorted.is_empty() {
        return 0;
    }
    sorted[(sorted.len() * percent).div_ceil(100).max(1) - 1]
}
