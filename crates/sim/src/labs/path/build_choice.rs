//! Opt-in Build decisions on a fixed Path board (round C1).
//! The policy key `build` lists the parts and links that a player can remove,
//! the links that a player can add between given parts, the route order of a
//! slot, setting knobs and setting prices. A policy with no `build` key keeps
//! the exact fixed-topology rules. The reduction below makes an ordinary fixed
//! source, policy and board, so all later compiler checks stay the same.
use super::part_map::{ConnectionBinding, ControlMirror, FixedBoardPolicy, LengthPolicy};
use cogore_content::{
    BoardSnapshot, Connection, PropertyValue, Ps,
    path::{
        CheckpointMode, PathControl, PathError, PathId, PathSegment, PathSpec, PathWorkload,
        ProfileTarget, RouteBinding,
    },
};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

fn error(path: &str, message: &str) -> PathError {
    PathError::at(format!("build.{path}"), message)
}
fn check(ok: bool, path: &str, message: &str) -> Result<(), PathError> {
    if ok {
        Ok(())
    } else {
        Err(error(path, message))
    }
}

/// The path of the error that a board with an unconnected slot gets.
pub(super) const UNROUTED: &str = "build.unrouted";

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(super) struct CandidateConnection {
    pub connection: Connection,
    pub segment_id: PathId,
    pub length: LengthPolicy,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(super) struct SlotRoutes {
    pub slot: PathId,
    pub route_ids: Vec<PathId>,
}

/// What one knob value means to the run. Absent fields keep the source value.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(super) struct KnobSetting {
    /// Preferred routes. A present preferred route comes first for its slot.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub routes: Vec<RouteBinding>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub workload: Option<PathWorkload>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub detect_ps: Option<Ps>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub layout: Option<PathId>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub checkpoint_interval_steps: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub checkpoint_mode: Option<CheckpointMode>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub write_bytes_per_second: Option<u64>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(super) struct Knob {
    /// A given part or zone. Zone properties are free text, so a zone knob
    /// needs no catalog change.
    pub owner: PathId,
    pub prop: String,
    pub values: BTreeMap<String, KnobSetting>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(super) struct SettingPrice {
    pub part_type: String,
    #[serde(default = "configuration")]
    pub prop: String,
    pub value: String,
    pub usd_per_month: f64,
}
fn configuration() -> String {
    "configuration".into()
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(super) struct BuildChoices {
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub optional_parts: Vec<PathId>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub optional_connections: Vec<PathId>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub candidate_connections: Vec<CandidateConnection>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub routes: Vec<SlotRoutes>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub knobs: Vec<Knob>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub prices: Vec<SettingPrice>,
}

/// The merged knob values of one board.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(super) struct Settings {
    pub routes: Vec<RouteBinding>,
    pub workload: Option<PathWorkload>,
    pub detect_ps: Option<Ps>,
    pub layout: Option<PathId>,
    pub checkpoint_interval_steps: Option<u64>,
    pub checkpoint_mode: Option<CheckpointMode>,
    pub write_bytes_per_second: Option<u64>,
}

/// One reduced design: an ordinary fixed source, policy and board.
pub(super) struct Reduced {
    pub source: PathSpec,
    pub policy: FixedBoardPolicy,
    pub board: BoardSnapshot,
    pub settings: Settings,
    /// Backup routes by slot (present candidates after the bound one).
    pub backups: BTreeMap<PathId, Vec<PathId>>,
}

/// A text key for a board property value. Integers have no decimal point.
pub(super) fn value_key(value: &PropertyValue) -> String {
    match value {
        PropertyValue::Text(text) => text.clone(),
        PropertyValue::Number(n) if n.fract() == 0.0 && n.abs() < 9.0e15 => {
            format!("{}", *n as i64)
        }
        PropertyValue::Number(n) => format!("{n}"),
        PropertyValue::Bool(b) => b.to_string(),
        PropertyValue::TextList(rows) => rows.join(","),
    }
}

fn owner_props<'a>(
    board: &'a BoardSnapshot,
    owner: &PathId,
) -> Option<&'a cogore_content::Properties> {
    board
        .parts
        .iter()
        .find(|part| part.id == owner.as_str())
        .map(|part| &part.props)
        .or_else(|| {
            board
                .zones
                .iter()
                .find(|zone| zone.id == owner.as_str())
                .map(|zone| &zone.props)
        })
}

fn same_ends(a: &Connection, b: &Connection) -> bool {
    a.from.node == b.from.node
        && a.from.port == b.from.port
        && a.to.node == b.to.node
        && a.to.port == b.to.port
}

fn segment_connection(segment: &PathSegment) -> Option<&PathId> {
    match segment {
        PathSegment::Wire {
            board_connection_id,
            ..
        }
        | PathSegment::Bus {
            board_connection_id,
            ..
        } => board_connection_id.as_ref(),
        PathSegment::Delay { .. } => None,
    }
}
fn segment_id(segment: &PathSegment) -> &PathId {
    match segment {
        PathSegment::Wire { id, .. }
        | PathSegment::Bus { id, .. }
        | PathSegment::Delay { id, .. } => id,
    }
}
fn segment_ends(segment: &PathSegment) -> (&PathId, &PathId) {
    match segment {
        PathSegment::Wire { from, to, .. }
        | PathSegment::Bus { from, to, .. }
        | PathSegment::Delay { from, to, .. } => (from, to),
    }
}
fn segment_resource(segment: &PathSegment) -> Option<&PathId> {
    match segment {
        PathSegment::Wire { resource_id, .. } | PathSegment::Bus { resource_id, .. } => {
            Some(resource_id)
        }
        PathSegment::Delay { .. } => None,
    }
}
fn resource_id(resource: &cogore_content::path::PathResource) -> &PathId {
    use cogore_content::path::PathResource;
    match resource {
        PathResource::EthernetEgress { id, .. }
        | PathResource::RawEgress { id, .. }
        | PathResource::PcieEgress { id, .. } => id,
    }
}

/// Round D1: the slots that a training board needs (its workload and the
/// collectives of its layout). None: not a training source; every slot counts.
fn training_slots(spec: &PathSpec, settings: &Settings) -> Option<BTreeSet<String>> {
    let training = spec.scenario.as_ref()?.training.as_ref()?;
    let layout = match &settings.layout {
        Some(id) => training.layouts.iter().find(|layout| &layout.id == id)?,
        None => training.layouts.first()?,
    };
    let workload = settings.workload.as_ref().unwrap_or(&spec.workload);
    let slots = cogore_content::path::workload_slots(workload);
    Some(
        slots
            .into_iter()
            .map(PathId::as_str)
            .chain(layout.slots())
            .map(str::to_owned)
            .collect(),
    )
}

impl BuildChoices {
    /// Load-time checks against the authored source and the fixed policy.
    pub fn validate(&self, source: &PathSpec, policy: &FixedBoardPolicy) -> Result<(), PathError> {
        let baseline = &policy.baseline;
        let parts: BTreeSet<_> = baseline.parts.iter().map(|part| part.id.as_str()).collect();
        let links: BTreeSet<_> = baseline.connections.iter().map(|c| c.id.as_str()).collect();
        check(
            self.optional_parts.len() <= 256
                && self.optional_connections.len() <= 1024
                && self.candidate_connections.len() <= 1024
                && self.routes.len() <= 512
                && self.knobs.len() <= 16
                && self.prices.len() <= 256,
            "bounds",
            "The build lists exceed their bounds.",
        )?;
        let mut seen = BTreeSet::new();
        for id in &self.optional_parts {
            check(
                parts.contains(id.as_str()) && seen.insert(id.as_str()),
                "optionalParts",
                "An optional part must be a distinct given part.",
            )?;
        }
        seen.clear();
        for id in &self.optional_connections {
            check(
                links.contains(id.as_str()) && seen.insert(id.as_str()),
                "optionalConnections",
                "An optional link must be a distinct given link.",
            )?;
        }
        let mut ids = BTreeSet::new();
        for (at, row) in self.candidate_connections.iter().enumerate() {
            let path = format!("candidateConnections[{at}]");
            let link = &row.connection;
            check(
                cogore_content::is_valid_board_id(&link.id)
                    && !links.contains(link.id.as_str())
                    && ids.insert(link.id.as_str()),
                &path,
                "A candidate link needs a new distinct board ID.",
            )?;
            check(
                parts.contains(link.from.node.as_str()) && parts.contains(link.to.node.as_str()),
                &path,
                "A candidate link must join two given parts.",
            )?;
            check(
                !self.candidate_connections[..at]
                    .iter()
                    .any(|other| same_ends(&other.connection, link))
                    && !baseline
                        .connections
                        .iter()
                        .any(|other| same_ends(other, link)),
                &path,
                "Two links cannot have the same ports.",
            )?;
            check(
                source.segments.iter().any(|segment| {
                    segment_id(segment) == &row.segment_id
                        && segment_connection(segment).map(PathId::as_str) == Some(link.id.as_str())
                }),
                &path,
                "The candidate needs its own transfer segment.",
            )?;
        }
        let bound: BTreeMap<_, _> = source
            .path_sets
            .first()
            .map(|set| {
                set.bindings
                    .iter()
                    .map(|binding| (&binding.slot, &binding.route_id))
                    .collect()
            })
            .unwrap_or_default();
        let routes: BTreeSet<_> = source.routes.iter().map(|route| &route.id).collect();
        seen.clear();
        for (at, row) in self.routes.iter().enumerate() {
            let path = format!("routes[{at}]");
            check(
                source.path_sets.len() == 1
                    && bound.contains_key(&row.slot)
                    && seen.insert(row.slot.as_str()),
                &path,
                "Route choices need one bound slot each in one path set.",
            )?;
            check(
                !row.route_ids.is_empty()
                    && row.route_ids.len() <= 16
                    && row.route_ids.iter().all(|id| routes.contains(id))
                    && row.route_ids.iter().collect::<BTreeSet<_>>().len() == row.route_ids.len(),
                &path,
                "Route choices need 1 to 16 distinct routes.",
            )?;
        }
        let layouts: BTreeSet<&str> = source
            .scenario
            .iter()
            .filter_map(|scenario| scenario.training.as_ref())
            .flat_map(|training| training.layouts.iter().map(|layout| layout.id.as_str()))
            .chain(
                // Round D1: a knob layout can also be a cache-line layout (the
                // grade checks the law itself).
                source
                    .scenario
                    .iter()
                    .filter_map(|scenario| scenario.cache_lines.as_ref())
                    .filter_map(|lines| lines["layouts"].as_array())
                    .flatten()
                    .filter_map(|layout| layout["id"].as_str()),
            )
            .collect();
        let mirrored: BTreeSet<_> = policy
            .control_mirrors
            .iter()
            .filter_map(|mirror| match mirror {
                ControlMirror::Configuration { part_ids, .. } => Some(part_ids),
                ControlMirror::Length { .. } => None,
            })
            .flatten()
            .map(PathId::as_str)
            .collect();
        let mut owners = BTreeSet::new();
        for (at, knob) in self.knobs.iter().enumerate() {
            let path = format!("knobs[{at}]");
            let props = owner_props(baseline, &knob.owner)
                .ok_or_else(|| error(&path, "The knob owner is not a given part or zone."))?;
            check(
                owners.insert((knob.owner.as_str(), knob.prop.as_str()))
                    && !(knob.prop == "configuration" && mirrored.contains(knob.owner.as_str()))
                    && !self.optional_parts.contains(&knob.owner)
                    && (1..=64).contains(&knob.values.len()),
                &path,
                "A knob needs one free property of a kept owner and 1 to 64 values.",
            )?;
            let given = props
                .get(&knob.prop)
                .ok_or_else(|| error(&path, "The given owner has no knob value."))?;
            check(
                knob.values.contains_key(&value_key(given)),
                &path,
                "The given knob value needs a setting.",
            )?;
            for setting in knob.values.values() {
                for row in &setting.routes {
                    check(
                        bound.contains_key(&row.slot) && routes.contains(&row.route_id),
                        &path,
                        "A knob route needs a bound slot and a route.",
                    )?;
                }
                check(
                    setting
                        .layout
                        .as_ref()
                        .is_none_or(|id| layouts.contains(id.as_str()))
                        && setting
                            .checkpoint_interval_steps
                            .is_none_or(|n| (1..=10_000_000).contains(&n))
                        && setting
                            .write_bytes_per_second
                            .is_none_or(|n| (1..=1_000_000_000_000_000).contains(&n))
                        && setting
                            .detect_ps
                            .is_none_or(|ps| ps.get() <= 3_600_000_000_000_000),
                    &path,
                    "A knob setting is outside its bounds.",
                )?;
            }
        }
        for (at, price) in self.prices.iter().enumerate() {
            check(
                price.usd_per_month.is_finite()
                    && (0.0..=10_000_000.0).contains(&price.usd_per_month)
                    && !price.part_type.is_empty()
                    && !price.value.is_empty(),
                &format!("prices[{at}]"),
                "A setting price must be finite and nonnegative.",
            )?;
        }
        Ok(())
    }

    /// The merged knob settings of a board. Each knob value must have a setting.
    pub fn settings(&self, board: &BoardSnapshot) -> Result<Settings, PathError> {
        let mut out = Settings::default();
        for (at, knob) in self.knobs.iter().enumerate() {
            let path = format!("knobs[{at}]");
            let props = owner_props(board, &knob.owner)
                .ok_or_else(|| error(&path, "The knob owner is missing."))?;
            let value = props
                .get(&knob.prop)
                .ok_or_else(|| error(&path, "The knob value is missing."))?;
            let setting = knob
                .values
                .get(&value_key(value))
                .ok_or_else(|| error(&path, "This knob value is not permitted."))?;
            out.routes.extend(setting.routes.iter().cloned());
            if setting.workload.is_some() {
                out.workload = setting.workload.clone();
            }
            out.detect_ps = setting.detect_ps.or(out.detect_ps);
            if setting.layout.is_some() {
                out.layout = setting.layout.clone();
            }
            out.checkpoint_interval_steps = setting
                .checkpoint_interval_steps
                .or(out.checkpoint_interval_steps);
            out.checkpoint_mode = setting.checkpoint_mode.or(out.checkpoint_mode);
            out.write_bytes_per_second = setting
                .write_bytes_per_second
                .or(out.write_bytes_per_second);
        }
        Ok(out)
    }

    /// Price of one board part setting, if a row names it.
    pub fn price(&self, part: &cogore_content::Part) -> Option<f64> {
        self.prices
            .iter()
            .find(|row| {
                row.part_type == part.part_type
                    && part
                        .props
                        .get(&row.prop)
                        .is_some_and(|value| value_key(value) == row.value)
            })
            .map(|row| row.usd_per_month)
    }

    /// Make a fixed source, policy and board from a player board.
    pub fn reduce(
        &self,
        source: &PathSpec,
        policy: &FixedBoardPolicy,
        submitted: &BoardSnapshot,
    ) -> Result<Reduced, PathError> {
        let baseline = &policy.baseline;
        // Parts: only given parts, and only optional ones can be missing.
        let present: BTreeSet<&str> = submitted
            .parts
            .iter()
            .map(|part| part.id.as_str())
            .collect();
        for part in &submitted.parts {
            check(
                baseline.parts.iter().any(|given| given.id == part.id),
                "parts",
                "A Build choice board can keep only given parts.",
            )?;
        }
        for part in &baseline.parts {
            check(
                present.contains(part.id.as_str())
                    || self.optional_parts.iter().any(|id| id.as_str() == part.id),
                "parts",
                "A required given part is missing.",
            )?;
        }
        // Links: given links by ID, candidate links by ID or by their ports.
        let mut board = submitted.clone();
        let mut kept = BTreeSet::new();
        for link in &mut board.connections {
            if baseline.connections.iter().any(|given| given.id == link.id) {
                check(
                    kept.insert(link.id.clone()),
                    "connections",
                    "A link repeats.",
                )?;
                continue;
            }
            let candidate = self
                .candidate_connections
                .iter()
                .find(|row| row.connection.id == link.id || same_ends(&row.connection, link))
                .ok_or_else(|| error("connections", "This link is not a permitted connection."))?;
            // The candidate fixes every field. A length-mirror control can
            // still change a drawn length; the fixed-board check rejects any
            // other length.
            let length = link.length_m;
            *link = candidate.connection.clone();
            if length.is_some() {
                link.length_m = length;
            }
            check(
                kept.insert(link.id.clone()),
                "connections",
                "Two links use the same permitted connection.",
            )?;
        }
        for link in &board.connections {
            check(
                present.contains(link.from.node.as_str())
                    && present.contains(link.to.node.as_str()),
                "connections",
                "A link needs both of its parts.",
            )?;
        }
        for link in &baseline.connections {
            check(
                kept.contains(&link.id)
                    || self
                        .optional_connections
                        .iter()
                        .any(|id| id.as_str() == link.id)
                    || !present.contains(link.from.node.as_str())
                    || !present.contains(link.to.node.as_str()),
                "connections",
                "A required given link is missing.",
            )?;
        }
        let settings = self.settings(&board)?;
        // Policy: the kept baseline plus the added candidates.
        let mut reduced_baseline = baseline.clone();
        reduced_baseline
            .parts
            .retain(|part| present.contains(part.id.as_str()));
        reduced_baseline
            .connections
            .retain(|link| kept.contains(&link.id));
        let mut bindings: Vec<ConnectionBinding> = policy
            .connections
            .iter()
            .filter(|row| kept.contains(row.connection_id.as_str()))
            .cloned()
            .collect();
        for row in &self.candidate_connections {
            if kept.contains(&row.connection.id) {
                reduced_baseline.connections.push(row.connection.clone());
                bindings.push(ConnectionBinding {
                    connection_id: PathId::new(row.connection.id.clone())
                        .map_err(|e| error("candidateConnections", e))?,
                    segment_id: row.segment_id.clone(),
                    length: row.length,
                });
            }
        }
        reduced_baseline.connections.sort_by(|a, b| a.id.cmp(&b.id));
        // Source: drop nodes, segments, resources and routes that lost a part or link.
        let mut spec = source.clone();
        let dropped_nodes: BTreeSet<PathId> = spec
            .nodes
            .iter()
            .filter(|node| {
                node.board_part_id
                    .as_ref()
                    .is_some_and(|id| !present.contains(id.as_str()))
            })
            .map(|node| node.id.clone())
            .collect();
        spec.nodes.retain(|node| !dropped_nodes.contains(&node.id));
        let delay_owner_gone = |segment: &PathId| {
            policy
                .delay_owners
                .iter()
                .any(|row| &row.segment_id == segment && !present.contains(row.part_id.as_str()))
        };
        spec.segments.retain(|segment| {
            let (from, to) = segment_ends(segment);
            !dropped_nodes.contains(from)
                && !dropped_nodes.contains(to)
                && segment_connection(segment).is_none_or(|id| kept.contains(id.as_str()))
                && !delay_owner_gone(segment_id(segment))
        });
        let segments: BTreeSet<PathId> = spec
            .segments
            .iter()
            .map(|s| segment_id(s).clone())
            .collect();
        let used: BTreeSet<PathId> = spec
            .segments
            .iter()
            .filter_map(segment_resource)
            .cloned()
            .collect();
        spec.resources
            .retain(|resource| used.contains(resource_id(resource)));
        spec.routes
            .retain(|route| route.segments.iter().all(|id| segments.contains(id)));
        let routes: BTreeSet<PathId> = spec.routes.iter().map(|route| route.id.clone()).collect();
        // Round D1: a training source binds the slots of every layout. A slot
        // that only another layout uses can lose its route; it leaves the run.
        let needed = training_slots(&spec, &settings);
        let mut backups = BTreeMap::new();
        let mut unneeded = BTreeSet::new();
        for set in &mut spec.path_sets {
            for binding in &mut set.bindings {
                let mut order: Vec<PathId> = Vec::new();
                for row in settings
                    .routes
                    .iter()
                    .filter(|row| row.slot == binding.slot)
                {
                    order.push(row.route_id.clone());
                }
                if let Some(row) = self.routes.iter().find(|row| row.slot == binding.slot) {
                    order.extend(row.route_ids.iter().cloned());
                } else {
                    order.push(binding.route_id.clone());
                }
                let mut available = Vec::new();
                for id in order {
                    if routes.contains(&id) && !available.contains(&id) {
                        available.push(id);
                    }
                }
                let Some(first) = available.first() else {
                    if needed
                        .as_ref()
                        .is_none_or(|slots| slots.contains(binding.slot.as_str()))
                    {
                        return Err(PathError::at(UNROUTED, binding.slot.as_str()));
                    }
                    unneeded.insert(binding.slot.clone());
                    continue;
                };
                binding.route_id = first.clone();
                backups.insert(binding.slot.clone(), available[1..].to_vec());
            }
            set.bindings
                .retain(|binding| !unneeded.contains(&binding.slot));
        }
        if let Some(workload) = &settings.workload {
            spec.workload = workload.clone();
        }
        // Controls whose target left the design are no longer choices.
        let resources: BTreeSet<PathId> = spec
            .resources
            .iter()
            .map(|r| resource_id(r).clone())
            .collect();
        let nodes: BTreeSet<PathId> = spec.nodes.iter().map(|n| n.id.clone()).collect();
        let bound: BTreeMap<PathId, PathId> = spec
            .path_sets
            .iter()
            .flat_map(|set| set.bindings.iter())
            .map(|b| (b.slot.clone(), b.route_id.clone()))
            .collect();
        let mut removed_controls = BTreeSet::new();
        spec.controls.retain(|control| {
            let keep = match control {
                PathControl::Profile { target, .. } => match target {
                    ProfileTarget::Resource { resource_id } => resources.contains(resource_id),
                    ProfileTarget::Gpu { node_id } => nodes.contains(node_id),
                    ProfileTarget::Delay { segment_ids } => {
                        segment_ids.iter().all(|id| segments.contains(id))
                    }
                },
                PathControl::Route {
                    slot,
                    allowed_route_ids,
                    ..
                } => {
                    bound
                        .get(slot)
                        .is_some_and(|route| allowed_route_ids.contains(route))
                        && allowed_route_ids.iter().all(|id| routes.contains(id))
                }
                _ => true,
            };
            if !keep {
                removed_controls.insert(match control {
                    PathControl::Distance { id, .. }
                    | PathControl::RouteFactor { id, .. }
                    | PathControl::Profile { id, .. }
                    | PathControl::Route { id, .. }
                    | PathControl::Microbatches { id, .. } => id.clone(),
                });
            }
            keep
        });
        if let Some(scenario) = &mut spec.scenario
            && let Some(rows) = &mut scenario.failover
        {
            for row in rows.iter_mut() {
                row.route_ids
                    .retain(|id| routes.contains(id) && bound.get(&row.slot) != Some(id));
            }
            rows.retain(|row| !row.route_ids.is_empty() && bound.contains_key(&row.slot));
            if rows.is_empty() {
                scenario.failover = None;
            }
        }
        let mut reduced = policy.clone();
        reduced.baseline = reduced_baseline;
        reduced.connections = bindings;
        reduced
            .delay_owners
            .retain(|row| segments.contains(&row.segment_id));
        reduced.control_mirrors = policy
            .control_mirrors
            .iter()
            .filter_map(|mirror| match mirror {
                ControlMirror::Configuration {
                    control_id,
                    part_ids,
                } => {
                    let part_ids: Vec<_> = part_ids
                        .iter()
                        .filter(|id| present.contains(id.as_str()))
                        .cloned()
                        .collect();
                    (!removed_controls.contains(control_id) && !part_ids.is_empty()).then(|| {
                        ControlMirror::Configuration {
                            control_id: control_id.clone(),
                            part_ids,
                        }
                    })
                }
                ControlMirror::Length {
                    control_id,
                    connection_ids,
                } => {
                    let connection_ids: Vec<_> = connection_ids
                        .iter()
                        .filter(|id| kept.contains(id.as_str()))
                        .cloned()
                        .collect();
                    (!removed_controls.contains(control_id) && !connection_ids.is_empty()).then(
                        || ControlMirror::Length {
                            control_id: control_id.clone(),
                            connection_ids,
                        },
                    )
                }
            })
            .collect();
        reduced.free_props = self
            .knobs
            .iter()
            .map(|knob| (knob.owner.clone(), knob.prop.clone()))
            .collect();
        // Policy length rules of explicit candidate links need a length value.
        for row in &reduced.connections {
            if row.length == LengthPolicy::Explicit {
                check(
                    reduced.baseline.connections.iter().any(|link| {
                        link.id == row.connection_id.as_str() && link.length_m.is_some()
                    }),
                    "candidateConnections",
                    "An explicit length needs a link length.",
                )?;
            }
        }
        Ok(Reduced {
            source: spec,
            policy: reduced,
            board,
            settings,
            backups,
        })
    }
}
