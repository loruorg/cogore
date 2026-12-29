//! Private edit-policy checks. Selected fields still need full compiler validation.
use super::{
    ComparisonMetric, ControlValue, DelayAction, NodeDevice, PathControl, PathDistance, PathError,
    PathGeometry, PathId, PathResource, PathSegment, PathSelection, PathSet, PathSpec,
    PathWorkload, ProfileId, ProfileTarget,
};
use crate::{HardwareProfile, PhysicsCatalog};
use std::collections::BTreeSet;

fn check(ok: bool, path: &str, message: &str) -> Result<(), PathError> {
    if ok {
        Ok(())
    } else {
        Err(PathError::at(path, message))
    }
}

fn missing(path: &str) -> PathError {
    PathError::at(path, "The control target or reference does not exist.")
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

fn value_id(value: &ControlValue) -> &PathId {
    match value {
        ControlValue::Distance { control_id, .. }
        | ControlValue::RouteFactor { control_id, .. }
        | ControlValue::Profile { control_id, .. }
        | ControlValue::Route { control_id, .. }
        | ControlValue::Microbatches { control_id, .. } => control_id,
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

fn distance_id(distance: &PathDistance) -> &PathId {
    match distance {
        PathDistance::Literal { id, .. } | PathDistance::GreatCircle { id, .. } => id,
    }
}

fn segment_id(segment: &PathSegment) -> &PathId {
    match segment {
        PathSegment::Wire { id, .. }
        | PathSegment::Bus { id, .. }
        | PathSegment::Delay { id, .. } => id,
    }
}

fn grid(min: u64, max: u64, step: u64, path: &str) -> Result<(), PathError> {
    check(
        min <= max && step > 0,
        path,
        "The grid needs ordered bounds and a positive step.",
    )?;
    check(
        (max - min).is_multiple_of(step),
        path,
        "The grid must include both endpoints exactly.",
    )
}

fn on_grid(value: u64, min: u64, max: u64, step: u64, path: &str) -> Result<(), PathError> {
    grid(min, max, step, path)?;
    check(
        value >= min && value <= max && (value - min).is_multiple_of(step),
        path,
        "The value is outside the permitted grid.",
    )
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum ProfileKind {
    Ethernet,
    Raw,
    Pcie,
    Gpu,
    Stack,
    NicReceive,
    Device,
}

fn profile_kind(profile: &HardwareProfile) -> ProfileKind {
    match profile {
        HardwareProfile::EthernetPort { .. } => ProfileKind::Ethernet,
        HardwareProfile::RawPort { .. } => ProfileKind::Raw,
        HardwareProfile::Pcie { .. } => ProfileKind::Pcie,
        HardwareProfile::Gpu { .. } => ProfileKind::Gpu,
        HardwareProfile::Stack { .. } => ProfileKind::Stack,
        HardwareProfile::NicReceive { .. } => ProfileKind::NicReceive,
        HardwareProfile::DeviceDelay { .. } => ProfileKind::Device,
    }
}

fn resource_fields(resource: &PathResource) -> (&PathId, &ProfileId, ProfileKind) {
    match resource {
        PathResource::EthernetEgress { id, profile_id, .. } => {
            (id, profile_id, ProfileKind::Ethernet)
        }
        PathResource::RawEgress { id, profile_id, .. } => (id, profile_id, ProfileKind::Raw),
        PathResource::PcieEgress { id, profile_id, .. } => (id, profile_id, ProfileKind::Pcie),
    }
}

fn delay_fields(delay: &DelayAction) -> (&ProfileId, ProfileKind) {
    match delay {
        DelayAction::Stack { profile_id, .. } => (profile_id, ProfileKind::Stack),
        DelayAction::NicReceive { profile_id } => (profile_id, ProfileKind::NicReceive),
        DelayAction::Device { profile_id } => (profile_id, ProfileKind::Device),
    }
}

fn profile_target<'a>(
    spec: &'a PathSpec,
    target: &ProfileTarget,
    path: &str,
) -> Result<(&'a ProfileId, ProfileKind), PathError> {
    match target {
        ProfileTarget::Resource { resource_id } => spec
            .resources
            .iter()
            .map(resource_fields)
            .find(|(id, _, _)| *id == resource_id)
            .map(|(_, profile, kind)| (profile, kind))
            .ok_or_else(|| missing(path)),
        ProfileTarget::Gpu { node_id } => {
            let node = spec
                .nodes
                .iter()
                .find(|node| node.id == *node_id)
                .ok_or_else(|| missing(path))?;
            match &node.device {
                NodeDevice::Gpu { profile_id } => Ok((profile_id, ProfileKind::Gpu)),
                _ => Err(PathError::at(
                    path,
                    "The profile target must be a GPU node.",
                )),
            }
        }
        ProfileTarget::Delay { segment_ids } => {
            let mut common = None;
            for id in segment_ids {
                let segment = spec
                    .segments
                    .iter()
                    .find(|segment| segment_id(segment) == id)
                    .ok_or_else(|| missing(path))?;
                let PathSegment::Delay { delay, .. } = segment else {
                    return Err(PathError::at(
                        path,
                        "The profile target must contain only delay actions.",
                    ));
                };
                let fields = delay_fields(delay);
                if let Some(previous) = common {
                    check(
                        previous == fields,
                        path,
                        "Grouped delays need the same kind and authored profile.",
                    )?;
                }
                common = Some(fields);
            }
            common.ok_or_else(|| missing(path))
        }
    }
}

fn endpoints<'a>(
    spec: &'a PathSpec,
    id: &PathId,
    path: &str,
) -> Result<(&'a PathId, &'a PathId), PathError> {
    let route = spec
        .routes
        .iter()
        .find(|route| route.id == *id)
        .ok_or_else(|| missing(path))?;
    let endpoints = |id: &PathId| {
        let segment = spec
            .segments
            .iter()
            .find(|segment| segment_id(segment) == id)
            .ok_or_else(|| missing(path))?;
        Ok::<_, PathError>(match segment {
            PathSegment::Wire { from, to, .. }
            | PathSegment::Bus { from, to, .. }
            | PathSegment::Delay { from, to, .. } => (from, to),
        })
    };
    let first = route.segments.first().ok_or_else(|| missing(path))?;
    let last = route.segments.last().ok_or_else(|| missing(path))?;
    Ok((endpoints(first)?.0, endpoints(last)?.1))
}

#[derive(PartialEq, Eq, PartialOrd, Ord)]
enum Target<'a> {
    Distance(&'a PathId),
    Factor(&'a PathId),
    Resource(&'a PathId),
    Gpu(&'a PathId),
    Delay(&'a PathId),
    Route(&'a PathId, &'a PathId),
    Microbatches,
}

fn targets(control: &PathControl) -> Vec<Target<'_>> {
    match control {
        PathControl::Distance { distance_id, .. } => vec![Target::Distance(distance_id)],
        PathControl::RouteFactor { geometry_ids, .. } => {
            geometry_ids.iter().map(Target::Factor).collect()
        }
        PathControl::Profile { target, .. } => match target {
            ProfileTarget::Resource { resource_id } => vec![Target::Resource(resource_id)],
            ProfileTarget::Gpu { node_id } => vec![Target::Gpu(node_id)],
            ProfileTarget::Delay { segment_ids } => segment_ids.iter().map(Target::Delay).collect(),
        },
        PathControl::Route {
            path_set_id, slot, ..
        } => vec![Target::Route(path_set_id, slot)],
        PathControl::Microbatches { .. } => vec![Target::Microbatches],
    }
}

/// The authored micro-batch count: the training setting, which a pipeline
/// workload must repeat.
fn authored_microbatches(spec: &PathSpec, path: &str) -> Result<u64, PathError> {
    let value = spec
        .scenario
        .as_ref()
        .and_then(|scenario| scenario.training.as_ref())
        .and_then(|training| training.microbatches)
        .ok_or_else(|| {
            PathError::at(
                path,
                "A microbatches control needs a training microbatches value.",
            )
        })?;
    if let PathWorkload::Pipeline { microbatches, .. } = &spec.workload {
        check(
            *microbatches == value,
            path,
            "The pipeline workload must use the training micro-batch count.",
        )?;
    }
    Ok(value)
}

/// Checks edit policy only. The selected graph still needs all compiler stages.
pub(super) fn validate_controls(
    spec: &PathSpec,
    catalog: &PhysicsCatalog,
) -> Result<(), PathError> {
    spec.validate_shape()?;
    catalog
        .validate()
        .map_err(|error| PathError::at(error.path, error.message))?;
    let mut owned = BTreeSet::new();
    for (at, control) in spec.controls.iter().enumerate() {
        let path = format!("controls[{at}]");
        for target in targets(control) {
            check(
                owned.insert(target),
                &path,
                "A target belongs to more than one control.",
            )?;
        }
        match control {
            PathControl::Distance {
                distance_id: id,
                min_um,
                max_um,
                step_um,
                ..
            } => {
                let distance = spec
                    .distances
                    .iter()
                    .find(|distance| distance_id(distance) == id)
                    .ok_or_else(|| missing(&path))?;
                let PathDistance::Literal { distance_um, .. } = distance else {
                    return Err(PathError::at(
                        &path,
                        "A distance control needs a literal distance.",
                    ));
                };
                on_grid(*distance_um, *min_um, *max_um, *step_um, &path)?;
            }
            PathControl::RouteFactor {
                geometry_ids,
                min_ppm,
                max_ppm,
                step_ppm,
                ..
            } => {
                let mut common = None;
                for id in geometry_ids {
                    let geometry = spec
                        .geometries
                        .iter()
                        .find(|geometry| geometry_id(geometry) == id)
                        .ok_or_else(|| missing(&path))?;
                    let PathGeometry::Surface {
                        route_factor_ppm, ..
                    } = geometry
                    else {
                        return Err(PathError::at(
                            &path,
                            "A factor control needs surface geometry.",
                        ));
                    };
                    on_grid(*route_factor_ppm, *min_ppm, *max_ppm, *step_ppm, &path)?;
                    if let Some(previous) = common {
                        check(
                            previous == *route_factor_ppm,
                            &path,
                            "Grouped factors need the same authored value.",
                        )?;
                    }
                    common = Some(*route_factor_ppm);
                }
            }
            PathControl::Profile {
                target,
                allowed_profile_ids,
                ..
            } => {
                let (base, kind) = profile_target(spec, target, &path)?;
                check(
                    allowed_profile_ids.contains(base),
                    &path,
                    "The profile choices must contain the authored choice.",
                )?;
                for id in allowed_profile_ids {
                    let profile = catalog
                        .profiles
                        .iter()
                        .find(|profile| profile.id() == id.as_str())
                        .ok_or_else(|| missing(&path))?;
                    check(
                        profile_kind(profile) == kind,
                        &path,
                        "A control cannot change the profile kind.",
                    )?;
                }
            }
            PathControl::Route {
                path_set_id,
                slot,
                allowed_route_ids,
                ..
            } => {
                let set = spec
                    .path_sets
                    .iter()
                    .find(|set| set.id == *path_set_id)
                    .ok_or_else(|| missing(&path))?;
                let binding = set
                    .bindings
                    .iter()
                    .find(|binding| binding.slot == *slot)
                    .ok_or_else(|| missing(&path))?;
                check(
                    allowed_route_ids.contains(&binding.route_id),
                    &path,
                    "The route choices must contain the authored choice.",
                )?;
                let base = endpoints(spec, &binding.route_id, &path)?;
                for route in allowed_route_ids {
                    check(
                        endpoints(spec, route, &path)? == base,
                        &path,
                        "A route control must preserve both endpoints.",
                    )?;
                }
            }
            PathControl::Microbatches { max, .. } => {
                on_grid(authored_microbatches(spec, &path)?, 1, *max, 1, &path)?;
            }
        }
    }
    comparison(spec)
}

fn uses_distance(spec: &PathSpec, set: &PathSet, id: &PathId) -> bool {
    set.bindings.iter().any(|binding| {
        spec.routes
            .iter()
            .find(|route| route.id == binding.route_id)
            .is_some_and(|route| {
                route.segments.iter().any(|id_segment| {
                    spec.segments
                        .iter()
                        .find(|segment| segment_id(segment) == id_segment)
                        .is_some_and(|segment| {
                            let PathSegment::Wire {
                                geometry_id: id_geometry,
                                ..
                            } = segment
                            else {
                                return false;
                            };
                            spec.geometries
                                .iter()
                                .find(|geometry| geometry_id(geometry) == id_geometry)
                                .is_some_and(|geometry| {
                                    matches!(geometry, PathGeometry::Surface { distance_id, .. } |
                            PathGeometry::SatelliteChain { distance_id, .. } if distance_id == id)
                                })
                        })
                })
            })
    })
}

fn comparison(spec: &PathSpec) -> Result<(), PathError> {
    let Some(comparison) = &spec.comparison else {
        return check(
            spec.path_sets.len() == 1,
            "comparison",
            "Two path sets require a comparison.",
        );
    };
    check(
        spec.path_sets.len() == 2 && comparison.left_path_set_id != comparison.right_path_set_id,
        "comparison",
        "A comparison needs two different path sets.",
    )?;
    for id in [&comparison.left_path_set_id, &comparison.right_path_set_id] {
        check(
            spec.path_sets.iter().any(|set| set.id == *id),
            "comparison",
            "The compared path set does not exist.",
        )?;
    }
    check(
        matches!(
            (&comparison.metric, &spec.workload),
            (ComparisonMetric::OneWay, PathWorkload::OneWay { .. })
                | (ComparisonMetric::Rtt, PathWorkload::Rtt { .. })
                | (ComparisonMetric::Completion, _)
        ),
        "comparison.metric",
        "The comparison metric does not match the workload.",
    )?;
    if let Some(sweep) = &comparison.crossover {
        let path = "comparison.crossover";
        check(
            spec.distances.iter().any(|distance| {
                matches!(distance,
            PathDistance::Literal { id, .. } if id == &sweep.distance_id)
            }),
            path,
            "A sweep needs a literal distance.",
        )?;
        check(
            spec.path_sets
                .iter()
                .all(|set| uses_distance(spec, set, &sweep.distance_id)),
            path,
            "Both paths must use the swept distance.",
        )?;
        grid(sweep.min_um, sweep.max_um, sweep.step_um, path)?;
        let points = (sweep.max_um - sweep.min_um) / sweep.step_um + 1;
        check(
            (2..=4096).contains(&points),
            path,
            "A sweep needs 2 to 4096 grid points.",
        )?;
        for control in &spec.controls {
            if let PathControl::Distance {
                distance_id,
                min_um,
                max_um,
                step_um,
                ..
            } = control
                && distance_id == &sweep.distance_id
            {
                on_grid(sweep.min_um, *min_um, *max_um, *step_um, path)?;
                on_grid(sweep.max_um, *min_um, *max_um, *step_um, path)?;
                check(
                    sweep.step_um.is_multiple_of(*step_um),
                    path,
                    "Every sweep point must lie on the control grid.",
                )?;
            }
        }
    }
    Ok(())
}

fn replace_profile(
    spec: &mut PathSpec,
    target: &ProfileTarget,
    selected: &ProfileId,
    path: &str,
) -> Result<(), PathError> {
    match target {
        ProfileTarget::Resource { resource_id } => {
            let resource = spec
                .resources
                .iter_mut()
                .find(|resource| resource_fields(resource).0 == resource_id)
                .ok_or_else(|| missing(path))?;
            match resource {
                PathResource::EthernetEgress { profile_id, .. }
                | PathResource::RawEgress { profile_id, .. }
                | PathResource::PcieEgress { profile_id, .. } => *profile_id = selected.clone(),
            }
        }
        ProfileTarget::Gpu { node_id } => {
            let node = spec
                .nodes
                .iter_mut()
                .find(|node| node.id == *node_id)
                .ok_or_else(|| missing(path))?;
            let NodeDevice::Gpu { profile_id } = &mut node.device else {
                return Err(missing(path));
            };
            *profile_id = selected.clone();
        }
        ProfileTarget::Delay { segment_ids } => {
            for id in segment_ids {
                let segment = spec
                    .segments
                    .iter_mut()
                    .find(|segment| segment_id(segment) == id)
                    .ok_or_else(|| missing(path))?;
                let PathSegment::Delay { delay, .. } = segment else {
                    return Err(missing(path));
                };
                match delay {
                    DelayAction::Stack { profile_id, .. }
                    | DelayAction::NicReceive { profile_id }
                    | DelayAction::Device { profile_id } => *profile_id = selected.clone(),
                }
            }
        }
    }
    Ok(())
}

/// Returns only selected fields. The caller must validate the full resolved design.
/// The source, policy, workload and array order remain intact on success and error.
pub(super) fn select_controls(
    spec: &PathSpec,
    selection: &PathSelection,
    catalog: &PhysicsCatalog,
) -> Result<PathSpec, PathError> {
    validate_controls(spec, catalog)?;
    // Native callers can construct a value without using the wire decoder.
    let value = serde_json::to_value(selection)
        .map_err(|error| PathError::at("selection", error.to_string()))?;
    serde_json::from_value::<PathSelection>(value)
        .map_err(|error| PathError::at("selection", error.to_string()))?;
    let mut result = spec.clone();
    for (at, selected) in selection.controls.iter().enumerate() {
        let path = format!("selection.controls[{at}]");
        let control = spec
            .controls
            .iter()
            .find(|control| control_id(control) == value_id(selected))
            .ok_or_else(|| missing(&path))?;
        match (control, selected) {
            (
                PathControl::Distance {
                    distance_id: id,
                    min_um,
                    max_um,
                    step_um,
                    ..
                },
                ControlValue::Distance { value_um, .. },
            ) => {
                on_grid(*value_um, *min_um, *max_um, *step_um, &path)?;
                let distance = result
                    .distances
                    .iter_mut()
                    .find(|distance| distance_id(distance) == id)
                    .ok_or_else(|| missing(&path))?;
                let PathDistance::Literal { distance_um, .. } = distance else {
                    return Err(missing(&path));
                };
                *distance_um = *value_um;
            }
            (
                PathControl::RouteFactor {
                    geometry_ids,
                    min_ppm,
                    max_ppm,
                    step_ppm,
                    ..
                },
                ControlValue::RouteFactor { value_ppm, .. },
            ) => {
                on_grid(*value_ppm, *min_ppm, *max_ppm, *step_ppm, &path)?;
                for id in geometry_ids {
                    let geometry = result
                        .geometries
                        .iter_mut()
                        .find(|geometry| geometry_id(geometry) == id)
                        .ok_or_else(|| missing(&path))?;
                    let PathGeometry::Surface {
                        route_factor_ppm, ..
                    } = geometry
                    else {
                        return Err(missing(&path));
                    };
                    *route_factor_ppm = *value_ppm;
                }
            }
            (
                PathControl::Profile {
                    target,
                    allowed_profile_ids,
                    ..
                },
                ControlValue::Profile { profile_id, .. },
            ) => {
                check(
                    allowed_profile_ids.contains(profile_id),
                    &path,
                    "The selected profile is not permitted.",
                )?;
                replace_profile(&mut result, target, profile_id, &path)?;
            }
            (
                PathControl::Route {
                    path_set_id,
                    slot,
                    allowed_route_ids,
                    ..
                },
                ControlValue::Route { route_id, .. },
            ) => {
                check(
                    allowed_route_ids.contains(route_id),
                    &path,
                    "The selected route is not permitted.",
                )?;
                let set = result
                    .path_sets
                    .iter_mut()
                    .find(|set| set.id == *path_set_id)
                    .ok_or_else(|| missing(&path))?;
                let binding = set
                    .bindings
                    .iter_mut()
                    .find(|binding| binding.slot == *slot)
                    .ok_or_else(|| missing(&path))?;
                binding.route_id = route_id.clone();
            }
            (PathControl::Microbatches { max, .. }, ControlValue::Microbatches { value, .. }) => {
                on_grid(*value, 1, *max, 1, &path)?;
                if let PathWorkload::Pipeline { microbatches, .. } = &mut result.workload {
                    *microbatches = *value;
                }
                let training = result
                    .scenario
                    .as_mut()
                    .and_then(|scenario| scenario.training.as_mut())
                    .ok_or_else(|| missing(&path))?;
                training.microbatches = Some(*value);
            }
            _ => {
                return Err(PathError::at(
                    &path,
                    "The selection kind does not match the control.",
                ));
            }
        }
    }
    validate_controls(&result, catalog)?;
    Ok(result)
}
