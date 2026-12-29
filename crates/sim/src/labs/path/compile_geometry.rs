//! Private geometry compilation. Graph and trusted board checks belong to the full compiler.
use crate::{
    geo,
    physical_timing::{LengthUm, PhysicsScalars, Ppm, TimingResult, TimingTerms, surface_length},
};
use cogore_content::{Medium, PhysicsCatalog, Ps, path::*};
use std::collections::BTreeMap;

/// Integer physical legs. Their sum can exceed the bound for one leg.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct CompiledGeometry {
    pub legs: Vec<LengthUm>,
    pub required_medium: Option<Medium>,
    pub forwarding_ps: Ps,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct CompiledGeometrySet {
    pub distances: BTreeMap<PathId, LengthUm>,
    pub geometries: BTreeMap<PathId, CompiledGeometry>,
    pub wires: BTreeMap<PathId, TimingTerms>,
}

fn checked<T>(value: TimingResult<T>, path: &str) -> Result<T, PathError> {
    value.map_err(|error| PathError::at(path, error.to_string()))
}

fn check(condition: bool, path: &str, message: &str) -> Result<(), PathError> {
    if condition {
        Ok(())
    } else {
        Err(PathError::at(path, message))
    }
}

fn reference<'a, T>(
    map: &'a BTreeMap<PathId, T>,
    id: &PathId,
    path: &str,
) -> Result<&'a T, PathError> {
    map.get(id)
        .ok_or_else(|| PathError::at(path, "The geometry reference does not exist."))
}

fn position(
    map: &BTreeMap<PathId, geo::Position>,
    id: &PathId,
    path: &str,
) -> Result<geo::Position, PathError> {
    map.get(id)
        .copied()
        .ok_or_else(|| PathError::at(path, "The geometry node needs a position."))
}

fn positions(
    spec: &PathSpec,
    board: &BTreeMap<PathId, geo::Position>,
) -> Result<BTreeMap<PathId, geo::Position>, PathError> {
    for id in board.keys() {
        let node = spec
            .nodes
            .iter()
            .find(|node| node.id == *id)
            .ok_or_else(|| {
                PathError::at("boardPositions", "The projected Path node does not exist.")
            })?;
        check(
            node.board_part_id.is_some(),
            "boardPositions",
            "A projected position requires a board-bound node.",
        )?;
    }
    let mut result = BTreeMap::new();
    for (at, node) in spec.nodes.iter().enumerate() {
        let path = format!("nodes[{at}].position");
        check(
            !(node.position.is_some() && board.contains_key(&node.id)),
            &path,
            "A node cannot have both authored and board positions.",
        )?;
        let resolved = if let Some(authored) = &node.position {
            Some(checked(
                geo::Position::new(
                    authored.lat_microdegrees,
                    authored.lon_microdegrees,
                    authored.altitude_mm,
                ),
                &path,
            )?)
        } else {
            board.get(&node.id).copied()
        };
        if let Some(resolved) = resolved {
            result.insert(node.id.clone(), resolved);
        }
    }
    Ok(result)
}

fn single(length: LengthUm) -> CompiledGeometry {
    CompiledGeometry {
        legs: vec![length],
        required_medium: None,
        forwarding_ps: Ps::new(0),
    }
}

fn chain(value: geo::ChainGeometry) -> CompiledGeometry {
    CompiledGeometry {
        legs: value.legs().to_vec(),
        required_medium: Some(value.medium()),
        forwarding_ps: value.forwarding_ps(),
    }
}

/// The position map is a trusted complete board projection, never player input.
/// This partial stage does not validate board bindings or enable a Path run.
pub(super) fn compile_geometry(
    spec: &PathSpec,
    catalog: &PhysicsCatalog,
    board_positions: &BTreeMap<PathId, geo::Position>,
) -> Result<CompiledGeometrySet, PathError> {
    spec.validate_shape()?;
    let hash = physics_catalog_hash(catalog)?;
    check(
        spec.physics.version.as_str() == catalog.version,
        "physics.version",
        "The selected physics version does not match the catalog.",
    )?;
    check(
        spec.physics.sha256.as_str() == hash,
        "physics.sha256",
        "The selected physics hash does not match the catalog.",
    )?;
    let physics = checked(PhysicsScalars::from_catalog(catalog), "physics")?;
    let positions = positions(spec, board_positions)?;
    let mut distances = BTreeMap::new();
    for (at, distance) in spec.distances.iter().enumerate() {
        let path = format!("distances[{at}]");
        let (id, length) = match distance {
            PathDistance::Literal { id, distance_um } => {
                (id, checked(LengthUm::new(*distance_um), &path)?)
            }
            PathDistance::GreatCircle {
                id,
                from_node,
                to_node,
            } => {
                let from = position(&positions, from_node, &format!("{path}.fromNode"))?;
                let to = position(&positions, to_node, &format!("{path}.toNode"))?;
                (id, checked(geo::great_circle(physics, from, to), &path)?)
            }
        };
        distances.insert(id.clone(), length);
    }

    let mut geometries = BTreeMap::new();
    for (at, geometry) in spec.geometries.iter().enumerate() {
        let path = format!("geometries[{at}]");
        let (id, value) = match geometry {
            PathGeometry::Length { id, length_um } => {
                (id, single(checked(LengthUm::new(*length_um), &path)?))
            }
            PathGeometry::Surface {
                id,
                distance_id,
                route_factor_ppm,
            } => {
                let length = *reference(&distances, distance_id, &format!("{path}.distanceId"))?;
                let factor = checked(
                    Ppm::new(*route_factor_ppm),
                    &format!("{path}.routeFactorPpm"),
                )?;
                (id, single(checked(surface_length(length, factor), &path)?))
            }
            PathGeometry::Slant {
                id,
                ground_node,
                altitude_mm,
                elevation_microdegrees,
            } => {
                let ground = position(&positions, ground_node, &format!("{path}.groundNode"))?;
                let elevation = u32::try_from(*elevation_microdegrees).map_err(|_| {
                    PathError::at(&path, "The elevation exceeds its integer bound.")
                })?;
                (
                    id,
                    single(checked(
                        geo::slant(physics, ground, *altitude_mm, elevation),
                        &path,
                    )?),
                )
            }
            PathGeometry::Chord {
                id,
                from_node,
                to_node,
            } => {
                let from = position(&positions, from_node, &format!("{path}.fromNode"))?;
                let to = position(&positions, to_node, &format!("{path}.toNode"))?;
                (id, single(checked(geo::chord(physics, from, to), &path)?))
            }
            PathGeometry::SatelliteChain {
                id,
                distance_id,
                altitude_mm,
                links,
                zigzag_ppm,
                forward_ps_per_satellite,
            } => {
                let length = *reference(&distances, distance_id, &format!("{path}.distanceId"))?;
                let links = u8::try_from(*links).map_err(|_| {
                    PathError::at(&path, "The link count exceeds its integer bound.")
                })?;
                let zigzag = checked(Ppm::new(*zigzag_ppm), &format!("{path}.zigzagPpm"))?;
                (
                    id,
                    chain(checked(
                        geo::satellite_chain(
                            physics,
                            length,
                            *altitude_mm,
                            links,
                            zigzag,
                            *forward_ps_per_satellite,
                        ),
                        &path,
                    )?),
                )
            }
            PathGeometry::TowerChain {
                id,
                nodes,
                forward_ps_per_tower,
            } => {
                let mut towers = Vec::with_capacity(nodes.len());
                for (index, id) in nodes.iter().enumerate() {
                    let path = format!("{path}.nodes[{index}]");
                    let node = spec
                        .nodes
                        .iter()
                        .find(|node| node.id == *id)
                        .ok_or_else(|| PathError::at(&path, "The tower node does not exist."))?;
                    check(
                        matches!(node.device, NodeDevice::Tower {}),
                        &path,
                        "A tower chain needs tower nodes.",
                    )?;
                    towers.push(geo::TowerPoint {
                        id: id.as_str(),
                        position: position(&positions, id, &path)?,
                    });
                }
                (
                    id,
                    chain(checked(
                        geo::tower_chain(physics, &towers, *forward_ps_per_tower),
                        &path,
                    )?),
                )
            }
        };
        geometries.insert(id.clone(), value);
    }

    let mut wires = BTreeMap::new();
    for (at, segment) in spec.segments.iter().enumerate() {
        if let PathSegment::Wire {
            id,
            geometry_id,
            medium,
            ..
        } = segment
        {
            let path = format!("segments[{at}].geometryId");
            let geometry = reference(&geometries, geometry_id, &path)?;
            check(
                geometry
                    .required_medium
                    .is_none_or(|required| required == *medium),
                &format!("segments[{at}].medium"),
                "The wire medium does not match its chain geometry.",
            )?;
            let terms = TimingTerms {
                propagation_ps: checked(physics.propagation_legs(&geometry.legs, *medium), &path)?,
                switching_ps: geometry.forwarding_ps,
                ..TimingTerms::ZERO
            };
            checked(terms.total(), &path)?;
            wires.insert(id.clone(), terms);
        }
    }
    Ok(CompiledGeometrySet {
        distances,
        geometries,
        wires,
    })
}
