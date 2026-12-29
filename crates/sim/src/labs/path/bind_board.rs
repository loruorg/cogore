//! Private fixed-topology preparation. A checked binding is not a Path runtime.
use super::{
    controls,
    geometry::{self, CompiledGeometrySet},
    part_map::*,
};
use cogore_content::{
    AutoOrNumber, BoardSnapshot, Connection, Direction, Medium, Part, PropertySpec, PropertyValue,
    canonicalize, path::*,
};
use std::collections::{BTreeMap, BTreeSet};

#[derive(Clone, Debug)]
pub(super) struct TrustedPathLevel {
    authored: PathSpec,
    policy: FixedBoardPolicy,
    map: ValidatedPathPartMap,
    policy_sha256: String,
}

#[derive(Clone, Debug)]
struct WireBinding {
    connection_id: String,
    segment_id: PathId,
    geometry_id: PathId,
    medium: Medium,
    explicit_length_um: Option<u64>,
}

#[derive(Clone, Debug)]
pub(super) struct PreparedPathDesign {
    source: PathSpec,
    resolved: PathSpec,
    board: BoardSnapshot,
    wires: Vec<WireBinding>,
    map_version: PhysicsVersion,
    map_sha256: String,
    policy_sha256: String,
}
impl PreparedPathDesign {
    pub fn source(&self) -> &PathSpec {
        &self.source
    }
    pub fn resolved(&self) -> &PathSpec {
        &self.resolved
    }
    /// Only the scenario run edit uses this before full validation.
    pub fn resolved_mut(&mut self) -> &mut PathSpec {
        &mut self.resolved
    }
    pub fn board(&self) -> &BoardSnapshot {
        &self.board
    }
    pub fn binding_identity(&self) -> (&PhysicsVersion, &str, &str) {
        (&self.map_version, &self.map_sha256, &self.policy_sha256)
    }
}

#[derive(Clone, Debug)]
pub(super) struct CheckedPathDesign {
    prepared: PreparedPathDesign,
}
impl CheckedPathDesign {
    pub fn prepared(&self) -> &PreparedPathDesign {
        &self.prepared
    }
}

fn bad(path: &str) -> PathError {
    PathError::at(path, "The required binding reference does not exist.")
}

fn segment_id(segment: &PathSegment) -> &PathId {
    match segment {
        PathSegment::Wire { id, .. }
        | PathSegment::Bus { id, .. }
        | PathSegment::Delay { id, .. } => id,
    }
}
fn resource_fields(resource: &PathResource) -> (&PathId, &PathId, &PathId) {
    match resource {
        PathResource::EthernetEgress {
            id,
            owner_node,
            port,
            ..
        }
        | PathResource::RawEgress {
            id,
            owner_node,
            port,
            ..
        }
        | PathResource::PcieEgress {
            id,
            owner_node,
            port,
            ..
        } => (id, owner_node, port),
    }
}
fn control_id(control: &PathControl) -> &PathId {
    match control {
        PathControl::Distance { id, .. }
        | PathControl::RouteFactor { id, .. }
        | PathControl::Profile { id, .. }
        | PathControl::Route { id, .. }
        | PathControl::Microbatches { id, .. } => id,
    }
}
fn node_part<'a>(
    spec: &'a PathSpec,
    node_id: &PathId,
    path: &str,
) -> Result<&'a PathId, PathError> {
    spec.nodes
        .iter()
        .find(|node| node.id == *node_id)
        .and_then(|node| node.board_part_id.as_ref())
        .ok_or_else(|| bad(path))
}
fn part<'a>(board: &'a BoardSnapshot, id: &str, path: &str) -> Result<&'a Part, PathError> {
    board
        .parts
        .iter()
        .find(|part| part.id == id)
        .ok_or_else(|| bad(path))
}
fn transfer_geometry<'a>(
    spec: &'a PathSpec,
    segment: &PathId,
    path: &str,
) -> Result<&'a PathId, PathError> {
    match spec
        .segments
        .iter()
        .find(|entry| segment_id(entry) == segment)
    {
        Some(PathSegment::Wire { geometry_id, .. }) => Ok(geometry_id),
        _ => Err(bad(path)),
    }
}

fn board_bounds(board: &BoardSnapshot) -> Result<(), PathError> {
    check(
        board.schema == 1
            && board.parts.len() <= 256
            && board.connections.len() <= 1024
            && board.zones.len() <= 256,
        "board",
        "The fixed Path board exceeds its schema or entity bounds.",
    )
}

fn strict_board_altitude(
    board: &BoardSnapshot,
    map: &ValidatedPathPartMap,
    defaulted: bool,
) -> Result<(), PathError> {
    for (at, part) in board.parts.iter().enumerate() {
        let mapping = map.mapping(&part.part_type)?;
        if let AltitudeSource::Property { key } = &mapping.altitude {
            let path = format!("board.parts[{at}].props.{}", key.as_str());
            if let Some(value) = part.props.get(key.as_str()) {
                strict_altitude(value.number().ok_or_else(|| bad(&path))?, &path)?;
            } else {
                check(!defaulted, &path, "The defaulted altitude is missing.")?;
            }
        }
    }
    Ok(())
}

fn canonical_board(
    board: &BoardSnapshot,
    map: &ValidatedPathPartMap,
) -> Result<BoardSnapshot, PathError> {
    board_bounds(board)?;
    check(
        board.catalog_version == map.parts().version,
        "board.catalogVersion",
        "The board catalog version does not match.",
    )?;
    strict_board_altitude(board, map, false)?;
    let result = canonicalize(board, map.parts())
        .map_err(|e| PathError::at(format!("board.{}", e.path), e.message))?;
    strict_board_altitude(&result, map, true)?;
    Ok(result)
}

fn unique<'a, T: Ord + 'a>(
    items: impl Iterator<Item = &'a T>,
    path: &str,
) -> Result<(), PathError> {
    let mut seen = BTreeSet::new();
    for item in items {
        check(seen.insert(item), path, "The policy ID is repeated.")?;
    }
    Ok(())
}

fn target_case_matches(
    level: &TrustedPathLevel,
    target: &ProfileTarget,
    part_id: &PathId,
    config: &PartConfiguration,
    profile: &ProfileId,
) -> bool {
    match target {
        ProfileTarget::Gpu { .. } => config.gpu_profile_id.as_ref() == Some(profile),
        ProfileTarget::Resource { resource_id } => {
            let Some(resource) = level
                .authored
                .resources
                .iter()
                .find(|entry| resource_fields(entry).0 == resource_id)
            else {
                return false;
            };
            let mut expected = EgressBinding::from_resource(resource);
            match &mut expected {
                EgressBinding::Ethernet { profile_id, .. }
                | EgressBinding::Raw { profile_id, .. }
                | EgressBinding::Pcie { profile_id, .. } => *profile_id = profile.clone(),
            }
            config.ports.iter().any(|port| {
                &port.port_id == resource_fields(resource).2
                    && port.egress.as_ref() == Some(&expected)
            })
        }
        ProfileTarget::Delay { segment_ids } => {
            let mut found = false;
            for owner in level.policy.delay_owners.iter().filter(|owner| {
                &owner.part_id == part_id && segment_ids.contains(&owner.segment_id)
            }) {
                found = true;
                let Some(PathSegment::Delay { delay, .. }) = level
                    .authored
                    .segments
                    .iter()
                    .find(|segment| segment_id(segment) == &owner.segment_id)
                else {
                    return false;
                };
                let mut expected = delay.clone();
                match &mut expected {
                    DelayAction::Stack { profile_id, .. }
                    | DelayAction::NicReceive { profile_id }
                    | DelayAction::Device { profile_id } => *profile_id = profile.clone(),
                }
                if !config
                    .delays
                    .iter()
                    .any(|slot| slot.slot_id == owner.slot_id && slot.action == expected)
                {
                    return false;
                }
            }
            found
        }
    }
}

fn effective_profile<'a>(
    spec: &'a PathSpec,
    target: &ProfileTarget,
    path: &str,
) -> Result<&'a ProfileId, PathError> {
    match target {
        ProfileTarget::Gpu { node_id } => match spec
            .nodes
            .iter()
            .find(|node| &node.id == node_id)
            .map(|node| &node.device)
        {
            Some(NodeDevice::Gpu { profile_id }) => Ok(profile_id),
            _ => Err(bad(path)),
        },
        ProfileTarget::Resource { resource_id } => match spec
            .resources
            .iter()
            .find(|resource| resource_fields(resource).0 == resource_id)
        {
            Some(
                PathResource::EthernetEgress { profile_id, .. }
                | PathResource::RawEgress { profile_id, .. }
                | PathResource::PcieEgress { profile_id, .. },
            ) => Ok(profile_id),
            _ => Err(bad(path)),
        },
        ProfileTarget::Delay { segment_ids } => match segment_ids.first().and_then(|id| {
            spec.segments
                .iter()
                .find(|segment| segment_id(segment) == id)
        }) {
            Some(PathSegment::Delay {
                delay:
                    DelayAction::Stack { profile_id, .. }
                    | DelayAction::NicReceive { profile_id }
                    | DelayAction::Device { profile_id },
                ..
            }) => Ok(profile_id),
            _ => Err(bad(path)),
        },
    }
}

fn validate_policy(level: &TrustedPathLevel) -> Result<(), PathError> {
    let policy = &level.policy;
    check(
        policy.schema == 1
            && policy.delay_owners.len() <= 256
            && policy.connections.len() <= 1024
            && policy.control_mirrors.len() <= 16,
        "policy",
        "The fixed policy exceeds its bounds.",
    )?;
    board_bounds(&policy.baseline)?;
    let shape = serde_json::to_value(policy).map_err(|e| PathError::at("policy", e.to_string()))?;
    serde_json::from_value::<FixedBoardPolicy>(shape)
        .map_err(|e| PathError::at("policy", e.to_string()))?;
    let canonical = canonical_board(&policy.baseline, &level.map)?;
    check(
        canonical == policy.baseline,
        "policy.baseline",
        "The trusted baseline must already be canonical.",
    )?;
    unique(
        policy.delay_owners.iter().map(|row| &row.segment_id),
        "policy.delayOwners",
    )?;
    unique(
        policy.connections.iter().map(|row| &row.connection_id),
        "policy.connections",
    )?;
    unique(
        policy.connections.iter().map(|row| &row.segment_id),
        "policy.connections",
    )?;
    check(
        policy.connections.len() == policy.baseline.connections.len(),
        "policy.connections",
        "Every board connection needs one policy binding.",
    )?;
    let mut controls = BTreeSet::new();
    let mut property_owners = BTreeSet::new();
    let mut length_owners = BTreeSet::new();
    for (at, mirror) in policy.control_mirrors.iter().enumerate() {
        let path = format!("policy.controlMirrors[{at}]");
        let id = match mirror {
            ControlMirror::Configuration { control_id, .. }
            | ControlMirror::Length { control_id, .. } => control_id,
        };
        check(
            controls.insert(id),
            &path,
            "A control can have only one mirror.",
        )?;
        let control = level
            .authored
            .controls
            .iter()
            .find(|entry| control_id(entry) == id)
            .ok_or_else(|| bad(&path))?;
        match mirror {
            ControlMirror::Configuration { part_ids, .. } => {
                check(
                    !part_ids.is_empty() && part_ids.len() <= 128,
                    &path,
                    "A configuration mirror needs 1 to 128 parts.",
                )?;
                unique(part_ids.iter(), &path)?;
                let PathControl::Profile {
                    target,
                    allowed_profile_ids,
                    ..
                } = control
                else {
                    return Err(PathError::at(
                        &path,
                        "A configuration mirror needs a profile control.",
                    ));
                };
                let expected: BTreeSet<PathId> = match target {
                    ProfileTarget::Gpu { node_id } => {
                        BTreeSet::from([node_part(&level.authored, node_id, &path)?.clone()])
                    }
                    ProfileTarget::Resource { resource_id } => {
                        let resource = level
                            .authored
                            .resources
                            .iter()
                            .find(|entry| resource_fields(entry).0 == resource_id)
                            .ok_or_else(|| bad(&path))?;
                        BTreeSet::from([node_part(
                            &level.authored,
                            resource_fields(resource).1,
                            &path,
                        )?
                        .clone()])
                    }
                    ProfileTarget::Delay { segment_ids } => {
                        let mut parts = BTreeSet::new();
                        for segment in segment_ids {
                            let owner = policy
                                .delay_owners
                                .iter()
                                .find(|row| row.segment_id == *segment)
                                .ok_or_else(|| bad(&path))?;
                            parts.insert(owner.part_id.clone());
                        }
                        parts
                    }
                };
                check(
                    part_ids.iter().cloned().collect::<BTreeSet<_>>() == expected,
                    &path,
                    "The mirror must name every exact profile target owner.",
                )?;
                for id in part_ids {
                    let part = part(&policy.baseline, id.as_str(), &path)?;
                    let mapping = level.map.mapping(&part.part_type)?;
                    let ConfigurationSource::Property { key, cases } = &mapping.configuration
                    else {
                        return Err(PathError::at(
                            &path,
                            "The mirrored part needs a configuration property.",
                        ));
                    };
                    check(
                        matches!(
                            level.map.parts().parts[&part.part_type]
                                .props
                                .get(key.as_str()),
                            Some(PropertySpec::String { editable: true, .. })
                        ),
                        &path,
                        "The configuration property is not editable.",
                    )?;
                    check(
                        property_owners.insert((id, key)),
                        &path,
                        "Two controls cannot edit one configuration property.",
                    )?;
                    for profile in allowed_profile_ids {
                        check(
                            cases
                                .iter()
                                .filter(|case| {
                                    target_case_matches(
                                        level,
                                        target,
                                        id,
                                        &case.configuration,
                                        profile,
                                    )
                                })
                                .count()
                                == 1,
                            &path,
                            "Each permitted profile needs exactly one configuration case per owner.",
                        )?;
                    }
                }
            }
            ControlMirror::Length { connection_ids, .. } => {
                check(
                    !connection_ids.is_empty() && connection_ids.len() <= 256,
                    &path,
                    "A length mirror needs 1 to 256 connections.",
                )?;
                unique(connection_ids.iter(), &path)?;
                check(
                    matches!(
                        control,
                        PathControl::Distance { .. } | PathControl::RouteFactor { .. }
                    ),
                    &path,
                    "A length mirror needs a distance or route-factor control.",
                )?;
                let mut expected = BTreeSet::new();
                for row in &policy.connections {
                    if row.length != LengthPolicy::Explicit {
                        continue;
                    }
                    let geometry_id =
                        match transfer_geometry(&level.authored, &row.segment_id, &path) {
                            Ok(id) => id,
                            Err(_) => continue,
                        };
                    let geometry = level
                        .authored
                        .geometries
                        .iter()
                        .find(|geometry| geometry_id_of(geometry) == geometry_id)
                        .ok_or_else(|| bad(&path))?;
                    let affected = match control {
                        PathControl::RouteFactor { geometry_ids, .. } => {
                            geometry_ids.contains(geometry_id)
                        }
                        PathControl::Distance { distance_id, .. } => match geometry {
                            PathGeometry::Surface {
                                distance_id: used, ..
                            }
                            | PathGeometry::SatelliteChain {
                                distance_id: used, ..
                            } => used == distance_id,
                            _ => false,
                        },
                        _ => false,
                    };
                    if affected {
                        expected.insert(row.connection_id.clone());
                    }
                }
                check(
                    connection_ids.iter().cloned().collect::<BTreeSet<_>>() == expected,
                    &path,
                    "The length mirror must name every affected explicit connection.",
                )?;
                for id in connection_ids {
                    check(
                        length_owners.insert((id, control_id(control))),
                        &path,
                        "The length mirror is repeated.",
                    )?;
                }
            }
        }
    }
    Ok(())
}

fn geometry_id_of(geometry: &PathGeometry) -> &PathId {
    match geometry {
        PathGeometry::Length { id, .. }
        | PathGeometry::Surface { id, .. }
        | PathGeometry::Slant { id, .. }
        | PathGeometry::Chord { id, .. }
        | PathGeometry::SatelliteChain { id, .. }
        | PathGeometry::TowerChain { id, .. } => id,
    }
}

impl TrustedPathLevel {
    pub fn new(
        authored: &PathSpec,
        policy: &FixedBoardPolicy,
        map: ValidatedPathPartMap,
    ) -> Result<Self, PathError> {
        board_bounds(&policy.baseline)?;
        check(
            policy.delay_owners.len() <= 256
                && policy.connections.len() <= 1024
                && policy.control_mirrors.len() <= 16,
            "policy",
            "The fixed policy exceeds its bounds.",
        )?;
        authored.validate_shape()?;
        check(
            authored.physics == map.map().physics,
            "physics",
            "The authored spec and map physics differ.",
        )?;
        let result = Self {
            authored: authored.clone(),
            policy: policy.clone(),
            map,
            policy_sha256: digest(b"cogore/path/board-policy/v1\0", policy)?,
        };
        validate_policy(&result)?;
        let prepared =
            prepare_fixed_board(&result, &result.policy.baseline, &PathSelection::default())?;
        let geometry = geometry::compile_geometry(
            prepared.resolved(),
            result.map.physics(),
            &BTreeMap::new(),
        )?;
        check_compiled_bindings(prepared, &geometry)?;
        Ok(result)
    }
    /// The raw request reader uses the trusted map before any float conversion.
    #[allow(dead_code)]
    pub fn altitude_property_key(&self, part_type: &str) -> Result<Option<&str>, PathError> {
        Ok(match &self.map.mapping(part_type)?.altitude {
            AltitudeSource::Property { key } => Some(key.as_str()),
            AltitudeSource::Fixed { .. } => None,
        })
    }
    pub fn physics(&self) -> &cogore_content::PhysicsCatalog {
        self.map.physics()
    }
}

fn compare_board(level: &TrustedPathLevel, board: &BoardSnapshot) -> Result<(), PathError> {
    let baseline = &level.policy.baseline;
    check(
        board.schema == baseline.schema
            && board.catalog_version == baseline.catalog_version
            && board.price_table == baseline.price_table,
        "board",
        "The board metadata differs from the trusted baseline.",
    )?;
    check(
        board.parts.len() == baseline.parts.len()
            && board.connections.len() == baseline.connections.len()
            && board.zones.len() == baseline.zones.len(),
        "board",
        "The fixed topology cannot add or remove entities.",
    )?;
    for (at, (actual, expected)) in board.parts.iter().zip(&baseline.parts).enumerate() {
        let path = format!("board.parts[{at}]");
        let mut actual = actual.clone();
        actual.x = expected.x;
        actual.y = expected.y;
        for mirror in &level.policy.control_mirrors {
            if let ControlMirror::Configuration { part_ids, .. } = mirror
                && part_ids.iter().any(|id| id.as_str() == actual.id)
            {
                let ConfigurationSource::Property { key, .. } =
                    &level.map.mapping(&expected.part_type)?.configuration
                else {
                    return Err(bad(&path));
                };
                if let Some(value) = expected.props.get(key.as_str()) {
                    actual.props.insert(key.as_str().into(), value.clone());
                }
            }
        }
        for (part_id, key) in &level.policy.free_props {
            if part_id.as_str() == actual.id
                && let Some(value) = expected.props.get(key.as_str())
            {
                actual.props.insert(key.clone(), value.clone());
            }
        }
        check(actual == *expected, &path, "A fixed part field changed.")?;
    }
    for (at, (actual, expected)) in board.zones.iter().zip(&baseline.zones).enumerate() {
        let mut actual = actual.clone();
        for (zone_id, key) in &level.policy.free_props {
            if zone_id.as_str() == actual.id
                && let Some(value) = expected.props.get(key.as_str())
            {
                actual.props.insert(key.clone(), value.clone());
            }
        }
        actual.x = expected.x;
        actual.y = expected.y;
        actual.w = expected.w;
        actual.h = expected.h;
        check(
            actual == *expected,
            &format!("board.zones[{at}]"),
            "A fixed zone field changed.",
        )?;
    }
    for (at, (actual, expected)) in board
        .connections
        .iter()
        .zip(&baseline.connections)
        .enumerate()
    {
        let mut actual = actual.clone();
        if level.policy.control_mirrors.iter().any(|mirror| matches!(mirror, ControlMirror::Length { connection_ids, .. } if connection_ids.iter().any(|id| id.as_str() == actual.id))) {
            actual.length_m = expected.length_m;
        }
        check(
            actual == *expected,
            &format!("board.connections[{at}]"),
            "A fixed connection field changed.",
        )?;
    }
    Ok(())
}

fn positions(
    spec: &mut PathSpec,
    raw: &BoardSnapshot,
    board: &BoardSnapshot,
    map: &ValidatedPathPartMap,
) -> Result<(), PathError> {
    for (at, node) in spec.nodes.iter_mut().enumerate() {
        let Some(id) = &node.board_part_id else {
            continue;
        };
        let path = format!("nodes[{at}].position");
        let part = part(board, id.as_str(), &path)?;
        let mapping = map.mapping(&part.part_type)?;
        match (part.props.get("lat"), part.props.get("lon")) {
            (Some(PropertyValue::Number(lat)), Some(PropertyValue::Number(lon))) => {
                check(
                    node.position.is_none(),
                    &path,
                    "A node cannot have both authored and board positions.",
                )?;
                let latitude = (lat * 1_000_000.0 + 0.5).floor();
                let longitude = (lon * 1_000_000.0 + 0.5).floor();
                check(
                    (-90_000_000.0..=90_000_000.0).contains(&latitude)
                        && (-180_000_000.0..=180_000_000.0).contains(&longitude),
                    &path,
                    "The position is outside its bounds.",
                )?;
                node.position = Some(Position {
                    lat_microdegrees: latitude as i32,
                    lon_microdegrees: if longitude == 180_000_000.0 {
                        -180_000_000
                    } else {
                        longitude as i32
                    },
                    altitude_mm: mapping.altitude(&part.props, &path)?,
                });
            }
            (None, None) => {
                if node.position.is_some()
                    && let AltitudeSource::Property { key } = &mapping.altitude
                {
                    let supplied = raw
                        .parts
                        .iter()
                        .find(|part| part.id == id.as_str())
                        .ok_or_else(|| bad(&path))?;
                    let declared = &map.parts().parts[&part.part_type].props[key.as_str()];
                    let default = declared.default_value();
                    check(
                        supplied
                            .props
                            .get(key.as_str())
                            .is_none_or(|value| value == &default),
                        &path,
                        "An authored position permits only an inactive default board altitude.",
                    )?;
                }
            }
            _ => {
                return Err(PathError::at(
                    &path,
                    "The board needs a complete coordinate pair.",
                ));
            }
        }
    }
    Ok(())
}

fn connection_settings(connection: &Connection, path: &str) -> Result<(), PathError> {
    check(
        connection.dir == Direction::One && !connection.cut,
        path,
        "Path needs one directed, uncut connection.",
    )?;
    check(
        matches!(connection.bandwidth, AutoOrNumber::Auto(_))
            && matches!(connection.latency, AutoOrNumber::Auto(_))
            && connection.loss == 0.0
            && connection.retries == 0
            && !connection.tls,
        path,
        "Path needs automatic rate and time, zero loss and retries, and no TLS.",
    )
}

fn check_abstract_nodes(spec: &PathSpec) -> Result<(), PathError> {
    let mut references = BTreeSet::new();
    for distance in &spec.distances {
        if let PathDistance::GreatCircle {
            from_node, to_node, ..
        } = distance
        {
            references.extend([from_node, to_node]);
        }
    }
    for geometry in &spec.geometries {
        match geometry {
            PathGeometry::Slant { ground_node, .. } => {
                references.insert(ground_node);
            }
            PathGeometry::Chord {
                from_node, to_node, ..
            } => references.extend([from_node, to_node]),
            PathGeometry::TowerChain { nodes, .. } => references.extend(nodes),
            _ => {}
        }
    }
    let mut physical = BTreeSet::new();
    for resource in &spec.resources {
        physical.insert(resource_fields(resource).1);
    }
    for segment in &spec.segments {
        let (from, to) = match segment {
            PathSegment::Wire { from, to, .. }
            | PathSegment::Bus { from, to, .. }
            | PathSegment::Delay { from, to, .. } => (from, to),
        };
        physical.extend([from, to]);
    }
    match &spec.workload {
        PathWorkload::AllReduce { collective, .. } => physical.extend(&collective.participants),
        PathWorkload::AllGather { collective, .. }
        | PathWorkload::ReduceScatter { collective, .. } => {
            physical.extend(&collective.participants)
        }
        PathWorkload::Pipeline { stages, .. } => {
            for stage in stages {
                if let StageCompute::GpuDecode { participants, .. } = &stage.compute {
                    physical.extend(participants);
                }
                if let Some(collective) = &stage.collective {
                    physical.extend(&collective.participants);
                }
            }
        }
        _ => {}
    }
    for (at, node) in spec.nodes.iter().enumerate() {
        if node.board_part_id.is_none() {
            check(
                references.contains(&node.id) && !physical.contains(&node.id),
                &format!("nodes[{at}].boardPartId"),
                "Only a pure geometry reference node can be unbound on a board.",
            )?;
        }
    }
    Ok(())
}

pub(super) fn prepare_fixed_board(
    level: &TrustedPathLevel,
    submitted: &BoardSnapshot,
    selection: &PathSelection,
) -> Result<PreparedPathDesign, PathError> {
    board_bounds(submitted)?;
    check(
        submitted.parts.len() == level.policy.baseline.parts.len()
            && submitted.connections.len() == level.policy.baseline.connections.len()
            && submitted.zones.len() == level.policy.baseline.zones.len(),
        "board",
        "The fixed topology cannot add or remove entities.",
    )?;
    let board = canonical_board(submitted, &level.map)?;
    compare_board(level, &board)?;
    let mut selected = controls::select_controls(&level.authored, selection, level.map.physics())?;
    check_abstract_nodes(&selected)?;
    for (at, mirror) in level.policy.control_mirrors.iter().enumerate() {
        if let ControlMirror::Configuration {
            control_id: id,
            part_ids,
        } = mirror
        {
            let path = format!("policy.controlMirrors[{at}]");
            let Some(PathControl::Profile { target, .. }) = level
                .authored
                .controls
                .iter()
                .find(|control| control_id(control) == id)
            else {
                return Err(bad(&path));
            };
            let profile = effective_profile(&selected, target, &path)?;
            for id in part_ids {
                let part = part(&board, id.as_str(), &path)?;
                let ConfigurationSource::Property { key, cases } =
                    &level.map.mapping(&part.part_type)?.configuration
                else {
                    return Err(bad(&path));
                };
                let expected = cases
                    .iter()
                    .find(|case| {
                        target_case_matches(level, target, id, &case.configuration, profile)
                    })
                    .ok_or_else(|| bad(&path))?;
                check(
                    part.props.get(key.as_str()).and_then(PropertyValue::text)
                        == Some(expected.value.as_str()),
                    &path,
                    "The board configuration does not match the effective selected profile.",
                )?;
            }
        }
    }
    let mut parts = BTreeMap::new();
    for (at, node) in selected.nodes.iter().enumerate() {
        let Some(id) = &node.board_part_id else {
            continue;
        };
        let path = format!("nodes[{at}].boardPartId");
        check(
            parts.insert(id, node).is_none(),
            &path,
            "Two nodes cannot name one board part.",
        )?;
        let part = part(&board, id.as_str(), &path)?;
        let mapping = level.map.mapping(&part.part_type)?;
        let config = mapping.configuration(&part.props, &path)?;
        check(
            DeviceKind::of(&node.device) == mapping.device_kind,
            &path,
            "The exact device kind differs from the mapped part.",
        )?;
        if let NodeDevice::Gpu { profile_id } = &node.device {
            check(
                config.gpu_profile_id.as_ref() == Some(profile_id),
                &path,
                "The GPU profile differs from the selected part configuration.",
            )?;
        }
    }
    check(
        parts.len() == board.parts.len(),
        "board.parts",
        "Every board part needs exactly one Path node.",
    )?;
    let mut owners = BTreeSet::new();
    for (at, resource) in selected.resources.iter().enumerate() {
        let path = format!("resources[{at}]");
        let (_, owner, port_id) = resource_fields(resource);
        let bound_part = node_part(&selected, owner, &path)?;
        check(
            owners.insert((bound_part, port_id)),
            &path,
            "A physical output port can have only one resource.",
        )?;
        let part = part(&board, bound_part.as_str(), &path)?;
        let config = level
            .map
            .mapping(&part.part_type)?
            .configuration(&part.props, &path)?;
        let binding = config
            .ports
            .iter()
            .find(|port| port.port_id == *port_id)
            .and_then(|port| port.egress.as_ref())
            .ok_or_else(|| bad(&path))?;
        check(
            *binding == EgressBinding::from_resource(resource),
            &path,
            "The resource differs from its exact selected port configuration.",
        )?;
    }
    let mut connections = BTreeSet::new();
    let mut delay_ids = BTreeSet::new();
    let mut wires = Vec::new();
    for (at, segment) in selected.segments.iter().enumerate() {
        let path = format!("segments[{at}]");
        let (id, from, to, resource_id, board_connection_id) = match segment {
            PathSegment::Wire {
                id,
                from,
                to,
                resource_id,
                board_connection_id,
                ..
            }
            | PathSegment::Bus {
                id,
                from,
                to,
                resource_id,
                board_connection_id,
            } => (id, from, to, resource_id, board_connection_id),
            PathSegment::Delay {
                id,
                from,
                to,
                delay,
            } => {
                delay_ids.insert(id);
                let owner = level
                    .policy
                    .delay_owners
                    .iter()
                    .find(|row| row.segment_id == *id)
                    .ok_or_else(|| bad(&path))?;
                let owner_node = parts.get(&owner.part_id).ok_or_else(|| bad(&path))?;
                let good_owner = match delay {
                    DelayAction::Stack {
                        direction: StackDirection::Send,
                        ..
                    } => &owner_node.id == from,
                    DelayAction::Stack {
                        direction: StackDirection::Receive,
                        ..
                    }
                    | DelayAction::NicReceive { .. } => &owner_node.id == to,
                    DelayAction::Device { .. } => &owner_node.id == from || &owner_node.id == to,
                };
                check(
                    good_owner,
                    &path,
                    "The delay owner is not its required endpoint.",
                )?;
                let part = part(&board, owner.part_id.as_str(), &path)?;
                let config = level
                    .map
                    .mapping(&part.part_type)?
                    .configuration(&part.props, &path)?;
                let slot = config
                    .delays
                    .iter()
                    .find(|slot| slot.slot_id == owner.slot_id)
                    .ok_or_else(|| bad(&path))?;
                check(
                    slot.action == *delay,
                    &path,
                    "The delay action differs from its selected owner slot.",
                )?;
                continue;
            }
        };
        let connection_id = board_connection_id.as_ref().ok_or_else(|| bad(&path))?;
        check(
            connections.insert(connection_id),
            &path,
            "Two transfers cannot name one board connection.",
        )?;
        let connection = board
            .connections
            .iter()
            .find(|connection| connection.id == connection_id.as_str())
            .ok_or_else(|| bad(&path))?;
        let policy = level
            .policy
            .connections
            .iter()
            .find(|row| row.connection_id == *connection_id && row.segment_id == *id)
            .ok_or_else(|| bad(&path))?;
        connection_settings(connection, &path)?;
        let from_part = node_part(&selected, from, &path)?;
        let to_part = node_part(&selected, to, &path)?;
        check(
            connection.from.node == from_part.as_str() && connection.to.node == to_part.as_str(),
            &path,
            "The directed connection endpoints differ.",
        )?;
        let resource = selected
            .resources
            .iter()
            .find(|resource| resource_fields(resource).0 == resource_id)
            .ok_or_else(|| bad(&path))?;
        let (_, owner_node, port_id) = resource_fields(resource);
        check(
            owner_node == from && port_id.as_str() == connection.from.port,
            &path,
            "The transfer does not use its source output port.",
        )?;
        let target = part(&board, to_part.as_str(), &path)?;
        let target_config = level
            .map
            .mapping(&target.part_type)?
            .configuration(&target.props, &path)?;
        let framing = EgressBinding::from_resource(resource).framing();
        check(
            target_config.ports.iter().any(|port| {
                port.port_id.as_str() == connection.to.port && port.receive == Some(framing)
            }),
            &path,
            "The destination does not receive this framing.",
        )?;
        match segment {
            PathSegment::Bus { .. } => check(
                framing == Framing::Pcie
                    && connection.medium.is_none()
                    && connection.length_m.is_none(),
                &path,
                "A bus needs PCIe with no medium or length override.",
            )?,
            PathSegment::Wire {
                geometry_id,
                medium,
                ..
            } => {
                check(
                    framing != Framing::Pcie && connection.medium == Some(*medium),
                    &path,
                    "The wire framing or exact medium differs.",
                )?;
                let explicit_length_um = match policy.length {
                    LengthPolicy::Geometry => {
                        check(
                            connection.length_m.is_none(),
                            &path,
                            "A geometry-owned length cannot have a board override.",
                        )?;
                        None
                    }
                    LengthPolicy::Explicit => {
                        let length = connection.length_m.ok_or_else(|| bad(&path))?;
                        cogore_content::link_physics::length_m(length)
                            .map_err(|e| PathError::at(&path, e.message))?;
                        let micrometers = (length * 1_000_000.0 + 0.5).floor();
                        check(
                            (0.0..=1_000_000_000_000_000.0).contains(&micrometers),
                            &path,
                            "The explicit length exceeds its bound.",
                        )?;
                        Some(micrometers as u64)
                    }
                };
                wires.push(WireBinding {
                    connection_id: connection.id.clone(),
                    segment_id: id.clone(),
                    geometry_id: geometry_id.clone(),
                    medium: *medium,
                    explicit_length_um,
                });
            }
            PathSegment::Delay { .. } => unreachable!(),
        }
    }
    check(
        connections.len() == board.connections.len(),
        "board.connections",
        "Every board connection needs one transfer.",
    )?;
    check(
        delay_ids.len() == level.policy.delay_owners.len(),
        "policy.delayOwners",
        "Every delay needs one exact owner row.",
    )?;
    positions(&mut selected, submitted, &board, &level.map)?;
    Ok(PreparedPathDesign {
        source: level.authored.clone(),
        resolved: selected,
        board,
        wires,
        map_version: level.map.map().version.clone(),
        map_sha256: level.map.map_sha256().into(),
        policy_sha256: level.policy_sha256.clone(),
    })
}

pub(super) fn check_compiled_bindings(
    prepared: PreparedPathDesign,
    geometry: &CompiledGeometrySet,
) -> Result<CheckedPathDesign, PathError> {
    for wire in &prepared.wires {
        let path = format!("board.connections.{}", wire.connection_id);
        let compiled = geometry
            .geometries
            .get(&wire.geometry_id)
            .ok_or_else(|| bad(&path))?;
        check(
            compiled
                .required_medium
                .is_none_or(|medium| medium == wire.medium),
            &path,
            "The geometry medium differs.",
        )?;
        check(
            geometry.wires.contains_key(&wire.segment_id),
            &path,
            "The compiled wire timing is missing.",
        )?;
        let total = compiled.legs.iter().try_fold(0_u64, |total, leg| {
            total
                .checked_add(leg.get())
                .ok_or_else(|| PathError::at(&path, "Physical leg sum overflow."))
        })?;
        if let Some(expected) = wire.explicit_length_um {
            check(
                total <= 1_000_000_000_000_000 && total == expected,
                &path,
                "The explicit length differs from the exact rounded physical leg sum.",
            )?;
        }
    }
    Ok(CheckedPathDesign { prepared })
}

/// Only the sealed loader calls this for a trusted puzzle consequence board.
/// Each value needs board evidence. The final compiler checks every mirror.
pub(super) fn puzzle_selection(
    level: &TrustedPathLevel,
    board: &BoardSnapshot,
) -> Result<PathSelection, PathError> {
    let board = canonical_board(board, &level.map)?;
    compare_board(level, &board)?;
    let mut values = Vec::new();
    for mirror in &level.policy.control_mirrors {
        match mirror {
            ControlMirror::Configuration {
                control_id: id,
                part_ids,
            } => {
                let Some(PathControl::Profile {
                    target,
                    allowed_profile_ids,
                    ..
                }) = level
                    .authored
                    .controls
                    .iter()
                    .find(|row| control_id(row) == id)
                else {
                    return Err(bad("puzzle.selection"));
                };
                let mut matches = Vec::new();
                for profile in allowed_profile_ids {
                    let mut matched = true;
                    for id in part_ids {
                        let part = part(&board, id.as_str(), "puzzle.selection")?;
                        let config = level
                            .map
                            .mapping(&part.part_type)?
                            .configuration(&part.props, "puzzle.selection")?;
                        matched &= target_case_matches(level, target, id, config, profile);
                    }
                    if matched {
                        matches.push(profile);
                    }
                }
                let [profile] = matches.as_slice() else {
                    return Err(PathError::at(
                        "puzzle.selection",
                        "The board needs one exact profile match.",
                    ));
                };
                if *profile != effective_profile(&level.authored, target, "puzzle.selection")? {
                    values.push(ControlValue::Profile {
                        control_id: id.clone(),
                        profile_id: (*profile).clone(),
                    });
                }
            }
            ControlMirror::Length {
                control_id: id,
                connection_ids,
            } => {
                // Only an explicit distance has a direct board value. Route factors
                // keep the authored default and still pass the full compiler below.
                let Some(PathControl::Distance { .. }) = level
                    .authored
                    .controls
                    .iter()
                    .find(|row| control_id(row) == id)
                else {
                    continue;
                };
                let mut length = None;
                let mut changed = false;
                for id in connection_ids {
                    let row = board
                        .connections
                        .iter()
                        .find(|row| row.id == id.as_str())
                        .ok_or_else(|| bad("puzzle.selection"))?;
                    let base = level
                        .policy
                        .baseline
                        .connections
                        .iter()
                        .find(|base| base.id == row.id)
                        .ok_or_else(|| bad("puzzle.selection"))?;
                    changed |= row.length_m != base.length_m;
                    let meters = row.length_m.ok_or_else(|| bad("puzzle.selection"))?;
                    cogore_content::link_physics::length_m(meters)
                        .map_err(|e| PathError::at("puzzle.selection", e.message))?;
                    let micrometers = (meters * 1_000_000.0 + 0.5).floor();
                    if !(0.0..=1_000_000_000_000_000.0).contains(&micrometers) {
                        return Err(bad("puzzle.selection"));
                    }
                    let value = micrometers as u64;
                    if length.is_some_and(|old| old != value) {
                        return Err(PathError::at(
                            "puzzle.selection",
                            "Mirrored distances differ.",
                        ));
                    }
                    length = Some(value);
                }
                if changed {
                    values.push(ControlValue::Distance {
                        control_id: id.clone(),
                        value_um: length.ok_or_else(|| bad("puzzle.selection"))?,
                    });
                }
            }
        }
    }
    let selection = PathSelection { controls: values };
    prepare_fixed_board(level, &board, &selection)?;
    Ok(selection)
}
