//! Private resource plans. This stage has no queues, clock, or event scheduler.
use crate::physical_timing::{BitRate, PhysicsScalars, RatioPs, TimingResult, raw_service};
use cogore_content::{
    EthernetForward, HardwareProfile, PcieGeneration, PhysicsCatalog, Ps, StackMode, path::*,
};
use std::collections::{BTreeMap, BTreeSet};

const MAX_TRANSFER_BYTES: u64 = 1_099_511_627_776;

/// Labels the one fixed cost. The later causal gate decides how much it adds.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum FixedTerm {
    Switching,
    Device,
    Stack,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) enum ServiceLaw {
    Ethernet {
        rate: BitRate,
        mtu_payload_bytes: u16,
        forward: EthernetForward,
    },
    Raw {
        rate: BitRate,
    },
    Pcie {
        lane_rate: BitRate,
        lanes: u8,
        coding_data_bits: u16,
        coding_wire_bits: u16,
        generation: PcieGeneration,
    },
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct CompiledResource {
    pub id: PathId,
    pub owner_node: PathId,
    pub port: PathId,
    pub profile_id: ProfileId,
    pub queue: QueueLimit,
    pub fixed_ps: Ps,
    pub fixed_term: FixedTerm,
    pub service: ServiceLaw,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum DelayKind {
    Stack {
        mode: StackMode,
        direction: StackDirection,
    },
    NicReceive,
    Device,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct CompiledDelay {
    pub id: PathId,
    pub from: PathId,
    pub to: PathId,
    pub profile_id: ProfileId,
    pub fixed_ps: Ps,
    pub fixed_term: FixedTerm,
    pub kind: DelayKind,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct CompiledResources {
    pub resources: BTreeMap<PathId, CompiledResource>,
    pub delays: BTreeMap<PathId, CompiledDelay>,
    physics: PhysicsScalars,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum PayloadPurpose {
    Ordinary,
    RttResponse,
}

/// A payload is one source chunk. Full-message segmentation belongs to assembly.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum TransferFrame {
    PayloadChunk { bytes: u64, purpose: PayloadPurpose },
    EthernetMac { bytes: u64 },
    Raw { bytes: u64 },
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct CompiledTransfer {
    pub resource_id: PathId,
    pub reservation_bytes: u64,
    pub tail_ps: RatioPs,
    pub occupancy_ps: RatioPs,
    pub header_ps: Option<RatioPs>,
    pub fixed_ps: Ps,
    pub fixed_term: FixedTerm,
}

fn check(condition: bool, path: &str, message: &str) -> Result<(), PathError> {
    if condition {
        Ok(())
    } else {
        Err(PathError::at(path, message))
    }
}

fn checked<T>(result: TimingResult<T>, path: &str) -> Result<T, PathError> {
    result.map_err(|error| PathError::at(path, error.to_string()))
}

fn profile<'a>(
    profiles: &BTreeMap<&str, &'a HardwareProfile>,
    id: &ProfileId,
    path: &str,
) -> Result<&'a HardwareProfile, PathError> {
    profiles
        .get(id.as_str())
        .copied()
        .ok_or_else(|| PathError::at(path, "The hardware profile does not exist."))
}

fn resource_fields(
    resource: &PathResource,
) -> (&PathId, &PathId, &PathId, &ProfileId, &QueueLimit) {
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
        } => (id, owner_node, port, profile_id, queue),
    }
}

/// Input is the selected spec. The complete compiler also runs graph, workload,
/// control, and trusted board checks. This private stage does not enable a run.
pub(super) fn compile_resources(
    spec: &PathSpec,
    catalog: &PhysicsCatalog,
) -> Result<CompiledResources, PathError> {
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
    let profiles: BTreeMap<_, _> = catalog.profiles.iter().map(|row| (row.id(), row)).collect();
    let nodes: BTreeMap<_, _> = spec.nodes.iter().map(|node| (&node.id, node)).collect();
    for (at, node) in spec.nodes.iter().enumerate() {
        if let NodeDevice::Gpu { profile_id } = &node.device {
            let path = format!("nodes[{at}].device.profileId");
            check(
                matches!(
                    profile(&profiles, profile_id, &path)?,
                    HardwareProfile::Gpu { .. }
                ),
                &path,
                "A GPU node needs a GPU profile.",
            )?;
        }
    }
    let mut resources = BTreeMap::new();
    let mut ports = BTreeSet::new();
    let mut waiting_frames = 0_u64;
    for (at, resource) in spec.resources.iter().enumerate() {
        let (id, owner, port, profile_id, queue) = resource_fields(resource);
        let owner_path = format!("resources[{at}].ownerNode");
        let node = nodes
            .get(owner)
            .ok_or_else(|| PathError::at(&owner_path, "The resource owner does not exist."))?;
        check(
            ports.insert((owner, port)),
            &format!("resources[{at}].port"),
            "A physical output port can have only one resource.",
        )?;
        waiting_frames = waiting_frames
            .checked_add(queue.max_frames)
            .ok_or_else(|| PathError::at("resources", "The waiting-frame total overflowed."))?;
        check(
            waiting_frames <= 8192,
            "resources",
            "All queues together permit at most 8192 waiting frames.",
        )?;
        let path = format!("resources[{at}].profileId");
        let selected = profile(&profiles, profile_id, &path)?;
        let (fixed_ps, service) = match (resource, selected) {
            (
                PathResource::EthernetEgress {
                    mtu_payload_bytes, ..
                },
                HardwareProfile::EthernetPort {
                    rate_bps,
                    fixed_ps,
                    forward,
                    ..
                },
            ) => (
                *fixed_ps,
                ServiceLaw::Ethernet {
                    rate: checked(BitRate::new(*rate_bps), &path)?,
                    mtu_payload_bytes: u16::try_from(*mtu_payload_bytes)
                        .map_err(|_| PathError::at(&path, "The MTU exceeds its integer bound."))?,
                    forward: forward.clone(),
                },
            ),
            (
                PathResource::RawEgress { .. },
                HardwareProfile::RawPort {
                    rate_bps, fixed_ps, ..
                },
            ) => {
                if let NodeDevice::Gpu { profile_id: gpu_id } = &node.device {
                    let HardwareProfile::Gpu {
                        peer_bytes_per_second,
                        transfer_fixed_ps,
                        ..
                    } = profile(&profiles, gpu_id, &path)?
                    else {
                        return Err(PathError::at(&path, "A GPU node needs a GPU profile."));
                    };
                    check(
                        u128::from(*rate_bps) == u128::from(*peer_bytes_per_second) * 8,
                        &path,
                        "A GPU peer resource must use the one-direction peer rate.",
                    )?;
                    check(
                        fixed_ps == transfer_fixed_ps,
                        &path,
                        "A GPU peer resource must use the selected GPU transfer fixed cost.",
                    )?;
                }
                (
                    *fixed_ps,
                    ServiceLaw::Raw {
                        rate: checked(BitRate::new(*rate_bps), &path)?,
                    },
                )
            }
            (
                PathResource::PcieEgress { lanes, .. },
                HardwareProfile::Pcie {
                    lane_rate_bps,
                    coding_data_bits,
                    coding_wire_bits,
                    generation,
                    fixed_ps,
                    ..
                },
            ) => (
                *fixed_ps,
                ServiceLaw::Pcie {
                    lane_rate: checked(BitRate::new(*lane_rate_bps), &path)?,
                    lanes: u8::try_from(*lanes).map_err(|_| {
                        PathError::at(&path, "The lane count exceeds its integer bound.")
                    })?,
                    coding_data_bits: *coding_data_bits,
                    coding_wire_bits: *coding_wire_bits,
                    generation: *generation,
                },
            ),
            _ => {
                return Err(PathError::at(
                    &path,
                    "The profile kind must match the resource kind.",
                ));
            }
        };
        resources.insert(
            id.clone(),
            CompiledResource {
                id: id.clone(),
                owner_node: owner.clone(),
                port: port.clone(),
                profile_id: profile_id.clone(),
                queue: queue.clone(),
                fixed_ps,
                fixed_term: if matches!(node.device, NodeDevice::Switch {}) {
                    FixedTerm::Switching
                } else {
                    FixedTerm::Device
                },
                service,
            },
        );
    }

    let mut delays = BTreeMap::new();
    for (at, segment) in spec.segments.iter().enumerate() {
        let PathSegment::Delay {
            id,
            from,
            to,
            delay,
        } = segment
        else {
            continue;
        };
        for (endpoint, field) in [(from, "from"), (to, "to")] {
            check(
                nodes.contains_key(endpoint),
                &format!("segments[{at}].{field}"),
                "The delay endpoint does not exist.",
            )?;
        }
        let profile_id = match delay {
            DelayAction::Stack { profile_id, .. }
            | DelayAction::NicReceive { profile_id }
            | DelayAction::Device { profile_id } => profile_id,
        };
        let path = format!("segments[{at}].delay.profileId");
        let (fixed_ps, fixed_term, kind) = match (delay, profile(&profiles, profile_id, &path)?) {
            (
                DelayAction::Stack { direction, .. },
                HardwareProfile::Stack {
                    mode,
                    send_ps,
                    receive_ps,
                    ..
                },
            ) => (
                match direction {
                    StackDirection::Send => *send_ps,
                    StackDirection::Receive => *receive_ps,
                },
                FixedTerm::Stack,
                DelayKind::Stack {
                    mode: *mode,
                    direction: *direction,
                },
            ),
            (DelayAction::NicReceive { .. }, HardwareProfile::NicReceive { fixed_ps, .. }) => {
                (*fixed_ps, FixedTerm::Device, DelayKind::NicReceive)
            }
            (DelayAction::Device { .. }, HardwareProfile::DeviceDelay { fixed_ps, .. }) => {
                (*fixed_ps, FixedTerm::Device, DelayKind::Device)
            }
            _ => {
                return Err(PathError::at(
                    &path,
                    "The profile kind must match the delay kind.",
                ));
            }
        };
        delays.insert(
            id.clone(),
            CompiledDelay {
                id: id.clone(),
                from: from.clone(),
                to: to.clone(),
                profile_id: profile_id.clone(),
                fixed_ps,
                fixed_term,
                kind,
            },
        );
    }
    Ok(CompiledResources {
        resources,
        delays,
        physics,
    })
}

fn raw_bytes(frame: TransferFrame, header: Option<u8>, path: &str) -> Result<u64, PathError> {
    let TransferFrame::Raw { bytes } = frame else {
        return Err(PathError::at(path, "The resource requires raw bytes."));
    };
    check(
        header.is_none(),
        path,
        "Raw service has no Ethernet header observation.",
    )?;
    check(
        (1..=MAX_TRANSFER_BYTES).contains(&bytes),
        path,
        "A raw transfer must contain 1 to 1099511627776 bytes.",
    )?;
    Ok(bytes)
}

/// Plan one transfer without rounding service, adding fixed cost, or making events.
/// The optional header threshold belongs to the downstream observation, not this port.
pub(super) fn compile_transfer(
    compiled: &CompiledResources,
    resource_id: &PathId,
    frame: TransferFrame,
    observed_header_bytes: Option<u8>,
) -> Result<CompiledTransfer, PathError> {
    let path = format!("resources.{}", resource_id.as_str());
    let resource = compiled
        .resources
        .get(resource_id)
        .ok_or_else(|| PathError::at(&path, "The transfer resource does not exist."))?;
    let (reservation_bytes, tail_ps, occupancy_ps, header_ps) = match &resource.service {
        ServiceLaw::Ethernet {
            rate,
            mtu_payload_bytes,
            ..
        } => {
            let ethernet = checked(
                match frame {
                    TransferFrame::PayloadChunk { bytes, purpose } => {
                        compiled.physics.ethernet_payload(
                            bytes,
                            *mtu_payload_bytes,
                            purpose == PayloadPurpose::RttResponse,
                        )
                    }
                    TransferFrame::EthernetMac { bytes } => {
                        compiled.physics.ethernet_frame(bytes, *mtu_payload_bytes)
                    }
                    TransferFrame::Raw { .. } => {
                        return Err(PathError::at(
                            &path,
                            "The resource requires Ethernet framing.",
                        ));
                    }
                },
                &path,
            )?;
            if let Some(header) = observed_header_bytes {
                let service = checked(ethernet.service(*rate, header), &path)?;
                (
                    ethernet.reservation_bytes(),
                    service.tail,
                    service.occupancy,
                    Some(service.header),
                )
            } else {
                (
                    ethernet.reservation_bytes(),
                    checked(raw_service(ethernet.tail_bytes(), *rate), &path)?,
                    checked(raw_service(ethernet.occupancy_bytes(), *rate), &path)?,
                    None,
                )
            }
        }
        ServiceLaw::Raw { rate } => {
            let bytes = raw_bytes(frame, observed_header_bytes, &path)?;
            let service = checked(raw_service(bytes, *rate), &path)?;
            (bytes, service, service, None)
        }
        ServiceLaw::Pcie {
            lane_rate,
            lanes,
            coding_data_bits,
            coding_wire_bits,
            ..
        } => {
            let bytes = raw_bytes(frame, observed_header_bytes, &path)?;
            let overflow =
                || PathError::at(&path, "PCIe service arithmetic exceeds its integer bound.");
            let numerator = u128::from(bytes)
                .checked_mul(8)
                .and_then(|v| v.checked_mul(1_000_000_000_000))
                .and_then(|v| v.checked_mul(u128::from(*coding_wire_bits)))
                .ok_or_else(overflow)?;
            let denominator = u128::from(lane_rate.get())
                .checked_mul(u128::from(*lanes))
                .and_then(|v| v.checked_mul(u128::from(*coding_data_bits)))
                .ok_or_else(overflow)?;
            let service = checked(RatioPs::new(numerator, denominator), &path)?;
            (bytes, service, service, None)
        }
    };
    // Validate the future event representation, retaining each unrounded ratio.
    for ratio in [Some(tail_ps), Some(occupancy_ps), header_ps]
        .into_iter()
        .flatten()
    {
        checked(ratio.ceil(), &path)?;
    }
    Ok(CompiledTransfer {
        resource_id: resource_id.clone(),
        reservation_bytes,
        tail_ps,
        occupancy_ps,
        header_ps,
        fixed_ps: resource.fixed_ps,
        fixed_term: resource.fixed_term,
    })
}
