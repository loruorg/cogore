//! Partial graph checks. Success does not enable a Path run.
use super::{
    DelayAction, NodeDevice, PathDistance, PathError, PathGeometry, PathId, PathNode, PathResource,
    PathSegment, PathSpec, QueueLimit, physics_catalog_hash,
};
use crate::{EthernetForward, HardwareProfile, Medium, PhysicsCatalog};
use std::collections::{BTreeMap, BTreeSet};

fn check(condition: bool, path: &str, message: &str) -> Result<(), PathError> {
    if condition {
        Ok(())
    } else {
        Err(PathError::at(path, message))
    }
}

fn index<'a, T>(
    items: &'a [T],
    path: &str,
    id: impl Fn(&'a T) -> &'a PathId,
) -> Result<BTreeMap<&'a str, &'a T>, PathError> {
    let mut result = BTreeMap::new();
    for (at, item) in items.iter().enumerate() {
        check(
            result.insert(id(item).as_str(), item).is_none(),
            &format!("{path}[{at}].id"),
            "The ID is repeated in this namespace.",
        )?;
    }
    Ok(result)
}

fn reference<'a, T>(
    items: &BTreeMap<&str, &'a T>,
    id: &PathId,
    path: &str,
) -> Result<&'a T, PathError> {
    items
        .get(id.as_str())
        .copied()
        .ok_or_else(|| PathError::at(path, "The reference does not exist."))
}

fn resource_fields(resource: &PathResource) -> (&PathId, &PathId, &PathId, &str, &QueueLimit) {
    match resource {
        PathResource::EthernetEgress {
            id,
            owner_node,
            port,
            profile_id,
            queue,
            ..
        }
        | PathResource::RawEgress {
            id,
            owner_node,
            port,
            profile_id,
            queue,
        }
        | PathResource::PcieEgress {
            id,
            owner_node,
            port,
            profile_id,
            queue,
            ..
        } => (id, owner_node, port, profile_id.as_str(), queue),
    }
}

fn segment_fields(segment: &PathSegment) -> (&PathId, &PathId, &PathId, Option<&PathId>) {
    match segment {
        PathSegment::Wire {
            id,
            from,
            to,
            resource_id,
            ..
        }
        | PathSegment::Bus {
            id,
            from,
            to,
            resource_id,
            ..
        } => (id, from, to, Some(resource_id)),
        PathSegment::Delay { id, from, to, .. } => (id, from, to, None),
    }
}

fn distance_id(distance: &PathDistance) -> &PathId {
    match distance {
        PathDistance::Literal { id, .. } | PathDistance::GreatCircle { id, .. } => id,
    }
}

fn geometry_id(geometry: &PathGeometry) -> &PathId {
    match geometry {
        PathGeometry::Length { id, .. }
        | PathGeometry::Surface { id, .. }
        | PathGeometry::Slant { id, .. }
        | PathGeometry::Chord { id, .. }
        | PathGeometry::SatelliteChain { id, .. }
        | PathGeometry::TowerChain { id, .. } => id,
    }
}

fn profile<'a>(
    profiles: &BTreeMap<&str, &'a HardwareProfile>,
    id: &str,
    path: &str,
) -> Result<&'a HardwareProfile, PathError> {
    profiles
        .get(id)
        .copied()
        .ok_or_else(|| PathError::at(path, "The hardware profile does not exist."))
}

fn position_source(node: &PathNode, path: &str) -> Result<(), PathError> {
    check(
        node.position.is_some() || node.board_part_id.is_some(),
        path,
        "Geometry needs an authored position or a board binding.",
    )
}

pub(super) fn validate_graph(spec: &PathSpec, catalog: &PhysicsCatalog) -> Result<(), PathError> {
    // Rust callers can bypass field deserializers. Recheck them before indexing.
    spec.validate_shape()?;
    let catalog_hash = physics_catalog_hash(catalog)?;
    check(
        spec.physics.version.as_str() == catalog.version,
        "physics.version",
        "The physics version does not match.",
    )?;
    check(
        spec.physics.sha256.as_str() == catalog_hash,
        "physics.sha256",
        "The physics hash does not match.",
    )?;

    let nodes = index(&spec.nodes, "nodes", |node| &node.id)?;
    let distances = index(&spec.distances, "distances", distance_id)?;
    let geometries = index(&spec.geometries, "geometries", geometry_id)?;
    let resources = index(&spec.resources, "resources", |value| {
        resource_fields(value).0
    })?;
    let segments = index(&spec.segments, "segments", |value| segment_fields(value).0)?;
    let routes = index(&spec.routes, "routes", |route| &route.id)?;
    index(&spec.path_sets, "pathSets", |set| &set.id)?;
    let profiles: BTreeMap<_, _> = catalog
        .profiles
        .iter()
        .map(|value| (value.id(), value))
        .collect();

    for (at, node) in spec.nodes.iter().enumerate() {
        if let NodeDevice::Gpu { profile_id } = &node.device {
            let path = format!("nodes[{at}].device.profileId");
            check(
                matches!(
                    profile(&profiles, profile_id.as_str(), &path)?,
                    HardwareProfile::Gpu { .. }
                ),
                &path,
                "A GPU node needs a GPU profile.",
            )?;
        }
    }

    let mut ports = BTreeSet::new();
    let mut waiting_frames = 0_u64;
    for (at, resource) in spec.resources.iter().enumerate() {
        let (_, owner, port, profile_id, queue) = resource_fields(resource);
        let node = reference(&nodes, owner, &format!("resources[{at}].ownerNode"))?;
        check(
            ports.insert((owner.as_str(), port.as_str())),
            &format!("resources[{at}].port"),
            "A physical output port can have only one resource.",
        )?;
        let path = format!("resources[{at}].profileId");
        let selected = profile(&profiles, profile_id, &path)?;
        check(
            matches!(
                (resource, selected),
                (
                    PathResource::EthernetEgress { .. },
                    HardwareProfile::EthernetPort { .. }
                ) | (
                    PathResource::RawEgress { .. },
                    HardwareProfile::RawPort { .. }
                ) | (
                    PathResource::PcieEgress { .. },
                    HardwareProfile::Pcie { .. }
                )
            ),
            &path,
            "The profile kind must match the resource kind.",
        )?;
        if let (
            PathResource::RawEgress { .. },
            NodeDevice::Gpu { profile_id },
            HardwareProfile::RawPort { rate_bps, .. },
        ) = (resource, &node.device, selected)
        {
            let HardwareProfile::Gpu {
                peer_bytes_per_second,
                ..
            } = profile(&profiles, profile_id.as_str(), &path)?
            else {
                return Err(PathError::at(path, "A GPU node needs a GPU profile."));
            };
            check(
                u128::from(*rate_bps) == u128::from(*peer_bytes_per_second) * 8,
                &path,
                "A GPU peer resource must use the one-direction peer rate.",
            )?;
        }
        waiting_frames = waiting_frames
            .checked_add(queue.max_frames)
            .ok_or_else(|| PathError::at("resources", "The waiting-frame total overflowed."))?;
        check(
            waiting_frames <= 8192,
            "resources",
            "All queues together permit at most 8192 waiting frames.",
        )?;
    }

    for (at, distance) in spec.distances.iter().enumerate() {
        if let PathDistance::GreatCircle {
            from_node, to_node, ..
        } = distance
        {
            for (id, field) in [(from_node, "fromNode"), (to_node, "toNode")] {
                let path = format!("distances[{at}].{field}");
                position_source(reference(&nodes, id, &path)?, &path)?;
            }
        }
    }
    for (at, geometry) in spec.geometries.iter().enumerate() {
        match geometry {
            PathGeometry::Length { .. } => {}
            PathGeometry::Surface { distance_id, .. }
            | PathGeometry::SatelliteChain { distance_id, .. } => {
                reference(
                    &distances,
                    distance_id,
                    &format!("geometries[{at}].distanceId"),
                )?;
            }
            PathGeometry::Slant { ground_node, .. } => {
                let node = reference(&nodes, ground_node, &format!("geometries[{at}].groundNode"))?;
                position_source(node, &format!("geometries[{at}].groundNode"))?;
                if let Some(position) = &node.position {
                    check(
                        position.altitude_mm == 0,
                        &format!("geometries[{at}].groundNode"),
                        "The slant ground position must have zero altitude.",
                    )?;
                }
            }
            PathGeometry::Chord {
                from_node, to_node, ..
            } => {
                for (id, field) in [(from_node, "fromNode"), (to_node, "toNode")] {
                    let path = format!("geometries[{at}].{field}");
                    position_source(reference(&nodes, id, &path)?, &path)?;
                }
            }
            PathGeometry::TowerChain { nodes: towers, .. } => {
                let mut seen = BTreeSet::new();
                for (index, id) in towers.iter().enumerate() {
                    let path = format!("geometries[{at}].nodes[{index}]");
                    check(
                        seen.insert(id),
                        &path,
                        "A tower chain cannot repeat a node.",
                    )?;
                    let node = reference(&nodes, id, &path)?;
                    check(
                        matches!(node.device, NodeDevice::Tower {}),
                        &path,
                        "A tower chain needs tower nodes.",
                    )?;
                    position_source(node, &path)?;
                }
            }
        }
    }

    let mut used_resources = BTreeSet::new();
    for (at, segment) in spec.segments.iter().enumerate() {
        let (_, from, to, resource_id) = segment_fields(segment);
        reference(&nodes, from, &format!("segments[{at}].from"))?;
        reference(&nodes, to, &format!("segments[{at}].to"))?;
        if let Some(id) = resource_id {
            let path = format!("segments[{at}].resourceId");
            check(
                from != to,
                &format!("segments[{at}].to"),
                "A transfer needs different endpoint nodes.",
            )?;
            let resource = reference(&resources, id, &path)?;
            check(
                used_resources.insert(id.as_str()),
                &path,
                "Only one transfer segment can own this resource.",
            )?;
            check(
                resource_fields(resource).1 == from,
                &format!("segments[{at}].from"),
                "The transfer must start at its resource owner.",
            )?;
            check(
                matches!(
                    (segment, resource),
                    (
                        PathSegment::Wire { .. },
                        PathResource::EthernetEgress { .. } | PathResource::RawEgress { .. }
                    ) | (PathSegment::Bus { .. }, PathResource::PcieEgress { .. })
                ),
                &path,
                "The resource kind does not match the transfer kind.",
            )?;
        }
        match segment {
            PathSegment::Wire {
                geometry_id,
                medium,
                ..
            } => {
                let geometry = reference(
                    &geometries,
                    geometry_id,
                    &format!("segments[{at}].geometryId"),
                )?;
                let permitted = match geometry {
                    PathGeometry::SatelliteChain { .. } => *medium == Medium::Vacuum,
                    PathGeometry::TowerChain { .. } => *medium == Medium::Air,
                    _ => true,
                };
                check(
                    permitted,
                    &format!("segments[{at}].medium"),
                    "The medium does not match this chain geometry.",
                )?;
            }
            PathSegment::Bus { .. } => {}
            PathSegment::Delay { delay, .. } => {
                let profile_id = match delay {
                    DelayAction::Stack { profile_id, .. }
                    | DelayAction::NicReceive { profile_id }
                    | DelayAction::Device { profile_id } => profile_id,
                };
                let path = format!("segments[{at}].delay.profileId");
                let selected = profile(&profiles, profile_id.as_str(), &path)?;
                check(
                    matches!(
                        (delay, selected),
                        (DelayAction::Stack { .. }, HardwareProfile::Stack { .. })
                            | (
                                DelayAction::NicReceive { .. },
                                HardwareProfile::NicReceive { .. }
                            )
                            | (
                                DelayAction::Device { .. },
                                HardwareProfile::DeviceDelay { .. }
                            )
                    ),
                    &path,
                    "The profile kind must match the delay kind.",
                )?;
            }
        }
    }
    for (at, resource) in spec.resources.iter().enumerate() {
        check(
            used_resources.contains(resource_fields(resource).0.as_str()),
            &format!("resources[{at}].id"),
            "Each resource needs exactly one transfer segment.",
        )?;
    }

    for (at, route) in spec.routes.iter().enumerate() {
        let mut seen_segments = BTreeSet::new();
        let mut seen_resources = BTreeSet::new();
        let mut end = None;
        for (index, id) in route.segments.iter().enumerate() {
            let path = format!("routes[{at}].segments[{index}]");
            check(
                seen_segments.insert(id),
                &path,
                "A route cannot repeat a segment.",
            )?;
            let segment = reference(&segments, id, &path)?;
            let (_, from, to, resource_id) = segment_fields(segment);
            check(
                end.is_none_or(|end| end == from),
                &path,
                "The route is not contiguous.",
            )?;
            end = Some(to);
            if let Some(id) = resource_id {
                let first_transfer = seen_resources.is_empty();
                check(
                    seen_resources.insert(id),
                    &path,
                    "A route cannot repeat a physical resource.",
                )?;
                let resource = reference(&resources, id, &path)?;
                let selected = profile(&profiles, resource_fields(resource).3, &path)?;
                if matches!(
                    selected,
                    HardwareProfile::EthernetPort {
                        forward: EthernetForward::Source {},
                        ..
                    }
                ) {
                    check(
                        first_transfer,
                        &path,
                        "An Ethernet source profile can occur only at the first transfer.",
                    )?;
                }
            }
        }
    }
    for (at, set) in spec.path_sets.iter().enumerate() {
        let mut slots = BTreeSet::new();
        for (index, binding) in set.bindings.iter().enumerate() {
            check(
                slots.insert(&binding.slot),
                &format!("pathSets[{at}].bindings[{index}].slot"),
                "A path set cannot repeat a binding slot.",
            )?;
            reference(
                &routes,
                &binding.route_id,
                &format!("pathSets[{at}].bindings[{index}].routeId"),
            )?;
        }
    }
    Ok(())
}
