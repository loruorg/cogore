//! Partial workload checks. Graph checks must run first; this does not enable a Path run.
use super::{
    AllReduceSpec, CollectiveEdge, CollectiveLinks, HierarchicalLinks, MessageSize, NodeDevice,
    PathError, PathId, PathResource, PathSegment, PathSet, PathSpec, PathWorkload, PipelineStage,
    RingLinks, StageCompute, TreeLinks,
};
use crate::{EthernetForward, HardwareProfile, PhysicsCatalog};
use std::collections::{BTreeMap, BTreeSet};

fn check(condition: bool, path: &str, message: &str) -> Result<(), PathError> {
    if condition {
        Ok(())
    } else {
        Err(PathError::at(path, message))
    }
}

fn checked_add(a: u128, b: u128, path: &str) -> Result<u128, PathError> {
    a.checked_add(b)
        .ok_or_else(|| PathError::at(path, "The sum exceeds its integer bound."))
}

fn checked_mul(a: u128, b: u128, path: &str) -> Result<u128, PathError> {
    a.checked_mul(b)
        .ok_or_else(|| PathError::at(path, "The product exceeds its integer bound."))
}

fn unique_ids<'a>(ids: &'a [PathId], path: &str) -> Result<BTreeSet<&'a str>, PathError> {
    let set: BTreeSet<_> = ids.iter().map(PathId::as_str).collect();
    check(set.len() == ids.len(), path, "An ID is repeated.")?;
    Ok(set)
}

#[derive(Default)]
struct Counts {
    frames: u128,
    visits: u128,
}

impl Counts {
    fn add(
        &mut self,
        frames: u128,
        actions: usize,
        count: u64,
        path: &str,
    ) -> Result<(), PathError> {
        let frames = checked_mul(frames, u128::from(count), path)?;
        self.frames = checked_add(self.frames, frames, path)?;
        self.visits = checked_add(
            self.visits,
            checked_mul(frames, actions as u128, path)?,
            path,
        )?;
        check(
            self.frames <= 8192,
            path,
            "A path-set run exceeds 8192 expanded frames.",
        )?;
        check(
            self.visits <= 131072,
            path,
            "A path-set run exceeds 131072 frame/action visits.",
        )
    }
}

struct Route<'a> {
    from: &'a PathId,
    to: &'a PathId,
    resources: Vec<&'a PathResource>,
    actions: usize,
}

fn resource_id(resource: &PathResource) -> &PathId {
    match resource {
        PathResource::EthernetEgress { id, .. }
        | PathResource::RawEgress { id, .. }
        | PathResource::PcieEgress { id, .. } => id,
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

struct Context<'a> {
    spec: &'a PathSpec,
    catalog: &'a PhysicsCatalog,
    set: &'a PathSet,
    slots: BTreeSet<&'a str>,
    counts: Counts,
}

impl<'a> Context<'a> {
    fn route(&mut self, slot: &'a PathId, path: &str) -> Result<Route<'a>, PathError> {
        self.slots.insert(slot.as_str());
        let binding = self
            .set
            .bindings
            .iter()
            .find(|binding| binding.slot == *slot)
            .ok_or_else(|| PathError::at(path, "The path set does not bind this workload slot."))?;
        let route = self
            .spec
            .routes
            .iter()
            .find(|route| route.id == binding.route_id)
            .ok_or_else(|| PathError::at(path, "The bound route does not exist."))?;
        let mut segments = Vec::with_capacity(route.segments.len());
        let mut resources = Vec::new();
        for id in &route.segments {
            let segment = self
                .spec
                .segments
                .iter()
                .find(|segment| segment_fields(segment).0 == id)
                .ok_or_else(|| PathError::at(path, "A route segment does not exist."))?;
            if let Some(id) = segment_fields(segment).3 {
                resources.push(
                    self.spec
                        .resources
                        .iter()
                        .find(|resource| resource_id(resource) == id)
                        .ok_or_else(|| PathError::at(path, "A route resource does not exist."))?,
                );
            }
            segments.push(segment);
        }
        let first = segments
            .first()
            .ok_or_else(|| PathError::at(path, "The route has no actions."))?;
        let last = segments
            .last()
            .ok_or_else(|| PathError::at(path, "The route has no actions."))?;
        Ok(Route {
            from: segment_fields(first).1,
            to: segment_fields(last).2,
            resources,
            actions: segments.len(),
        })
    }

    fn raw_route(&mut self, slot: &'a PathId, path: &str) -> Result<Route<'a>, PathError> {
        let route = self.route(slot, path)?;
        check(
            !route.resources.is_empty(),
            path,
            "This transfer requires a byte-service resource.",
        )?;
        check(
            route
                .resources
                .iter()
                .all(|resource| !matches!(resource, PathResource::EthernetEgress { .. })),
            path,
            "This operation requires a raw or PCIe route.",
        )?;
        Ok(route)
    }

    fn message(
        &mut self,
        slot: &'a PathId,
        message: &MessageSize,
        zero_response: bool,
        count: u64,
        path: &str,
    ) -> Result<Route<'a>, PathError> {
        let route = self.route(slot, path)?;
        let frames = match message {
            MessageSize::Raw { .. } => {
                check(
                    route
                        .resources
                        .iter()
                        .all(|resource| !matches!(resource, PathResource::EthernetEgress { .. })),
                    path,
                    "Raw bytes require a raw or PCIe route.",
                )?;
                1
            }
            MessageSize::Payload { bytes } | MessageSize::EthernetFrame { bytes } => {
                check(
                    !route.resources.is_empty(),
                    path,
                    "Ethernet messages require an Ethernet service resource.",
                )?;
                let mut mtus = Vec::with_capacity(route.resources.len());
                for resource in &route.resources {
                    let PathResource::EthernetEgress {
                        mtu_payload_bytes,
                        profile_id,
                        ..
                    } = resource
                    else {
                        return Err(PathError::at(
                            path,
                            "Ethernet messages require uniform Ethernet framing.",
                        ));
                    };
                    let profile = self
                        .catalog
                        .profiles
                        .iter()
                        .find(|profile| profile.id() == profile_id.as_str());
                    let Some(HardwareProfile::EthernetPort { forward, .. }) = profile else {
                        return Err(PathError::at(
                            path,
                            "The Ethernet resource requires an Ethernet profile.",
                        ));
                    };
                    mtus.push((*mtu_payload_bytes, forward));
                }
                let source_mtu = mtus[0].0;
                let (frames, smallest_frame) = if matches!(message, MessageSize::Payload { .. }) {
                    check(
                        *bytes > 0 || zero_response,
                        path,
                        "Only an RTT response can have zero payload.",
                    )?;
                    for (mtu, _) in &mtus {
                        check(
                            *mtu >= source_mtu,
                            path,
                            "A later MTU is smaller than the source MTU.",
                        )?;
                    }
                    let frames = u128::from((*bytes).div_ceil(source_mtu).max(1));
                    let tail = if *bytes == 0 {
                        0
                    } else {
                        (*bytes - 1) % source_mtu + 1
                    };
                    (frames, (tail + 18).max(64))
                } else {
                    for (mtu, _) in &mtus {
                        check(
                            *bytes <= mtu + 18,
                            path,
                            "The complete frame exceeds a route MTU.",
                        )?;
                    }
                    (1, *bytes)
                };
                for (_, forward) in mtus {
                    if let EthernetForward::CutThrough { header_read_bytes } = forward {
                        check(
                            u64::from(*header_read_bytes) <= smallest_frame,
                            path,
                            "The cut-through header exceeds the smallest frame.",
                        )?;
                    }
                }
                frames
            }
        };
        self.counts.add(frames, route.actions, count, path)?;
        Ok(route)
    }

    fn release(&self, value: u128, path: &str) -> Result<(), PathError> {
        check(
            value <= u128::from(self.spec.horizon_ps.get()),
            path,
            "The explicit release exceeds the horizon.",
        )
    }

    fn gpu(&self, id: &PathId, path: &str) -> Result<&'a HardwareProfile, PathError> {
        let node = self
            .spec
            .nodes
            .iter()
            .find(|node| node.id == *id)
            .ok_or_else(|| PathError::at(path, "The participant node does not exist."))?;
        let NodeDevice::Gpu { profile_id } = &node.device else {
            return Err(PathError::at(path, "The participant must be a GPU node."));
        };
        let profile = self
            .catalog
            .profiles
            .iter()
            .find(|profile| profile.id() == profile_id.as_str())
            .ok_or_else(|| PathError::at(path, "The GPU profile does not exist."))?;
        check(
            matches!(profile, HardwareProfile::Gpu { .. }),
            path,
            "The participant requires a GPU profile.",
        )?;
        Ok(profile)
    }

    fn participants(
        &self,
        participants: &'a [PathId],
        path: &str,
    ) -> Result<BTreeSet<&'a str>, PathError> {
        let ids = unique_ids(participants, path)?;
        for id in participants {
            self.gpu(id, path)?;
        }
        Ok(ids)
    }

    fn phase(
        &mut self,
        edges: &[&'a CollectiveEdge],
        path: &str,
        all_resources: &mut BTreeSet<&'a str>,
    ) -> Result<(), PathError> {
        let mut resources = BTreeSet::new();
        for edge in edges {
            let route = self.raw_route(&edge.route_slot, path)?;
            check(
                route.from == &edge.from_node && route.to == &edge.to_node,
                path,
                "The collective route endpoints do not match its edge.",
            )?;
            for resource in route.resources {
                let id = resource_id(resource).as_str();
                check(
                    resources.insert(id),
                    path,
                    "Simultaneous collective transfers share an egress resource.",
                )?;
                all_resources.insert(id);
            }
        }
        Ok(())
    }

    fn ring(
        &mut self,
        links: &'a RingLinks,
        members: &BTreeSet<&str>,
        bytes: u64,
        path: &str,
        resources: &mut BTreeSet<&'a str>,
    ) -> Result<(), PathError> {
        check(
            unique_ids(&links.order, path)? == *members,
            path,
            "Ring order must contain the exact participant set.",
        )?;
        check(
            bytes.is_multiple_of(links.order.len() as u64),
            path,
            "Tensor bytes must divide exactly by ring size.",
        )?;
        let expected: Vec<_> = links
            .order
            .iter()
            .enumerate()
            .map(|(i, id)| {
                (
                    id.as_str(),
                    links.order[(i + 1) % links.order.len()].as_str(),
                )
            })
            .collect();
        let edges = exact_edges(&links.edges, &expected, path)?;
        self.phase(&edges, path, resources)
    }

    fn collective(
        &mut self,
        collective: &'a AllReduceSpec,
        path: &str,
    ) -> Result<BTreeSet<&'a str>, PathError> {
        let participants = self.participants(&collective.participants, path)?;
        let mut resources = BTreeSet::new();
        match &collective.links {
            CollectiveLinks::Ring(links) => self.ring(
                links,
                &participants,
                collective.tensor_bytes,
                path,
                &mut resources,
            )?,
            CollectiveLinks::Tree(links) => {
                for phase in tree_phases(links, &participants, path)? {
                    self.phase(&phase, path, &mut resources)?;
                }
            }
            CollectiveLinks::Hierarchical(links) => self.hierarchy(
                links,
                &participants,
                collective.tensor_bytes,
                path,
                &mut resources,
            )?,
        }
        Ok(resources)
    }

    fn hierarchy(
        &mut self,
        links: &'a HierarchicalLinks,
        participants: &BTreeSet<&str>,
        bytes: u64,
        path: &str,
        resources: &mut BTreeSet<&'a str>,
    ) -> Result<(), PathError> {
        let size = links.groups[0].links.order.len();
        let mut group_ids = BTreeSet::new();
        let mut union = BTreeSet::new();
        let mut representatives = BTreeSet::new();
        let mut parallel: Vec<Vec<&CollectiveEdge>> = Vec::new();
        for group in &links.groups {
            check(
                group_ids.insert(group.id.as_str()),
                path,
                "A local group ID is repeated.",
            )?;
            check(
                group.links.order.len() == size,
                path,
                "Local groups must have equal size.",
            )?;
            let members = unique_ids(&group.links.order, path)?;
            for id in &members {
                check(union.insert(*id), path, "Local groups must be disjoint.")?;
            }
            representatives.insert(group.links.order[0].as_str());
            let phases = tree_phases(&group.links, &members, path)?;
            if parallel.is_empty() {
                parallel.resize_with(phases.len(), Vec::new);
            }
            for (at, phase) in phases.into_iter().enumerate() {
                parallel[at].extend(phase);
            }
        }
        check(
            union == *participants,
            path,
            "Local groups must contain the exact participant set.",
        )?;
        for phase in parallel {
            self.phase(&phase, path, resources)?;
        }
        self.ring(&links.inter, &representatives, bytes, path, resources)
    }

    fn pipeline(
        &mut self,
        stages: &'a [PipelineStage],
        microbatches: u64,
    ) -> Result<(), PathError> {
        check(
            checked_mul(
                stages.len() as u128,
                u128::from(microbatches),
                "workload.stages",
            )? <= 8192,
            "workload.stages",
            "Stages times microbatches exceeds 8192.",
        )?;
        let mut ids = BTreeSet::new();
        let mut reserved_participants = BTreeSet::new();
        let mut reserved_resources = BTreeSet::new();
        for (at, stage) in stages.iter().enumerate() {
            let path = format!("workload.stages[{at}]");
            check(
                ids.insert(stage.id.as_str()),
                &path,
                "A stage ID is repeated.",
            )?;
            let mut participants = BTreeSet::new();
            let mut resources = BTreeSet::new();
            match &stage.compute {
                StageCompute::Fixed { duration_ps } => check(
                    duration_ps.get() > 0,
                    &path,
                    "Fixed compute duration must be positive.",
                )?,
                StageCompute::GpuDecode {
                    participants: gpu_ids,
                    precision,
                    weight_bytes_per_participant,
                    operations_per_participant,
                } => {
                    participants.extend(self.participants(gpu_ids, &path)?);
                    for id in gpu_ids {
                        let HardwareProfile::Gpu {
                            hbm_capacity_bytes,
                            hbm_bytes_per_second,
                            precisions,
                            ..
                        } = self.gpu(id, &path)?
                        else {
                            unreachable!()
                        };
                        check(
                            weight_bytes_per_participant <= hbm_capacity_bytes,
                            &path,
                            "GPU weight bytes exceed HBM capacity.",
                        )?;
                        let rate = precisions
                            .iter()
                            .find(|rate| rate.precision == *precision)
                            .ok_or_else(|| {
                                PathError::at(
                                    &path,
                                    "The GPU profile does not support this precision.",
                                )
                            })?;
                        for (amount, divisor) in [
                            (*weight_bytes_per_participant, *hbm_bytes_per_second),
                            (operations_per_participant.get(), rate.operations_per_second),
                        ] {
                            let numerator =
                                checked_mul(u128::from(amount), 1_000_000_000_000, &path)?;
                            check(
                                numerator.div_ceil(u128::from(divisor)) <= u128::from(u64::MAX),
                                &path,
                                "GPU compute duration exceeds the Ps integer bound.",
                            )?;
                        }
                    }
                }
            }
            if let Some(collective) = &stage.collective {
                participants.extend(collective.participants.iter().map(PathId::as_str));
                resources.extend(self.collective(collective, &path)?);
            }
            check(
                stage.output.is_some() == (at + 1 < stages.len()),
                &path,
                "Each non-final stage requires output; the final stage cannot have output.",
            )?;
            if let Some(output) = &stage.output {
                let route = self.raw_route(&output.route_slot, &path)?;
                resources.extend(
                    route
                        .resources
                        .into_iter()
                        .map(|resource| resource_id(resource).as_str()),
                );
            }
            if microbatches > 1 {
                check(
                    reserved_participants.is_disjoint(&participants),
                    &path,
                    "Concurrent stages share GPU participants.",
                )?;
                check(
                    reserved_resources.is_disjoint(&resources),
                    &path,
                    "Concurrent stages share egress resources.",
                )?;
                reserved_participants.extend(participants);
                reserved_resources.extend(resources);
            }
        }
        Ok(())
    }

    fn validate(&mut self) -> Result<(), PathError> {
        match &self.spec.workload {
            PathWorkload::OneWay {
                route_slot,
                message,
                release_ps,
            } => {
                self.release(u128::from(release_ps.get()), "workload.releasePs")?;
                self.message(route_slot, message, false, 1, "workload.message")?;
            }
            PathWorkload::Rtt {
                request_slot,
                response_slot,
                request,
                response,
                release_ps,
                ..
            } => {
                self.release(u128::from(release_ps.get()), "workload.releasePs")?;
                let request = self.message(request_slot, request, false, 1, "workload.request")?;
                let response =
                    self.message(response_slot, response, true, 1, "workload.response")?;
                check(
                    request.from == response.to && request.to == response.from,
                    "workload.responseSlot",
                    "The RTT response route must reverse the request endpoints.",
                )?;
            }
            PathWorkload::Burst { sources } => {
                let mut ids = BTreeSet::new();
                let mut count = 0;
                for (at, source) in sources.iter().enumerate() {
                    let path = format!("workload.sources[{at}]");
                    check(
                        ids.insert(source.id.as_str()),
                        &path,
                        "A burst source ID is repeated.",
                    )?;
                    count = checked_add(count, u128::from(source.count), &path)?;
                    check(
                        count <= 1024,
                        &path,
                        "A burst exceeds 1024 explicit messages.",
                    )?;
                    let last = checked_add(
                        u128::from(source.first_release_ps.get()),
                        checked_mul(
                            u128::from(source.count - 1),
                            u128::from(source.interval_ps.get()),
                            &path,
                        )?,
                        &path,
                    )?;
                    self.release(last, &path)?;
                    self.message(
                        &source.route_slot,
                        &source.message,
                        false,
                        source.count,
                        &path,
                    )?;
                }
            }
            PathWorkload::AllReduce {
                collective,
                release_ps,
            } => {
                self.release(u128::from(release_ps.get()), "workload.releasePs")?;
                self.collective(collective, "workload.collective")?;
            }
            PathWorkload::AllGather {
                collective,
                release_ps,
            }
            | PathWorkload::ReduceScatter {
                collective,
                release_ps,
            } => {
                self.release(u128::from(release_ps.get()), "workload.releasePs")?;
                let members = self.participants(&collective.participants, "workload.collective")?;
                self.ring(
                    &collective.links,
                    &members,
                    collective.tensor_bytes,
                    "workload.collective",
                    &mut BTreeSet::new(),
                )?;
            }
            PathWorkload::Pipeline {
                stages,
                microbatches,
                first_release_ps,
            } => {
                self.release(
                    u128::from(first_release_ps.get()),
                    "workload.firstReleasePs",
                )?;
                self.pipeline(stages, *microbatches)?;
            }
        }
        let bound: BTreeSet<_> = self
            .set
            .bindings
            .iter()
            .map(|binding| binding.slot.as_str())
            .collect();
        // Round D1: a training source can also bind the slots of its layout
        // collectives. Each run then binds only the slots of its workload.
        let collective: BTreeSet<&str> = self
            .spec
            .scenario
            .iter()
            .filter_map(|scenario| scenario.training.as_ref())
            .flat_map(|training| training.collective_slots())
            .collect();
        check(
            self.slots.is_subset(&bound)
                && bound
                    .iter()
                    .all(|slot| self.slots.contains(slot) || collective.contains(slot))
                && bound.len() == self.set.bindings.len(),
            "pathSets.bindings",
            "Each path set must bind the exact workload slot set once.",
        )
    }
}

fn exact_edges<'a>(
    edges: &'a [CollectiveEdge],
    expected: &[(&str, &str)],
    path: &str,
) -> Result<Vec<&'a CollectiveEdge>, PathError> {
    let mut indexed = BTreeMap::new();
    for edge in edges {
        check(
            indexed
                .insert((edge.from_node.as_str(), edge.to_node.as_str()), edge)
                .is_none(),
            path,
            "A collective directed edge is repeated.",
        )?;
    }
    check(
        indexed.len() == expected.len(),
        path,
        "The collective edge count is incorrect.",
    )?;
    expected
        .iter()
        .map(|pair| {
            indexed.get(pair).copied().ok_or_else(|| {
                PathError::at(path, "A required collective directed edge is missing.")
            })
        })
        .collect()
}

fn tree_phases<'a>(
    links: &'a TreeLinks,
    members: &BTreeSet<&str>,
    path: &str,
) -> Result<Vec<Vec<&'a CollectiveEdge>>, PathError> {
    check(
        unique_ids(&links.order, path)? == *members,
        path,
        "Tree order must contain the exact participant set.",
    )?;
    check(
        links.order.len().is_power_of_two(),
        path,
        "Tree size must be a power of two.",
    )?;
    let mut expected = Vec::new();
    let mut phase_lengths = Vec::new();
    let mut stride = 1;
    while stride < links.order.len() {
        let before = expected.len();
        for at in (0..links.order.len()).step_by(2 * stride) {
            expected.push((links.order[at + stride].as_str(), links.order[at].as_str()));
        }
        phase_lengths.push(expected.len() - before);
        stride *= 2;
    }
    let reduce = exact_edges(&links.reduce_edges, &expected, path)?;
    let reverse: Vec<_> = expected.iter().map(|(from, to)| (*to, *from)).collect();
    let broadcast = exact_edges(&links.broadcast_edges, &reverse, path)?;
    let mut phases = Vec::new();
    let mut reverse_phases = Vec::new();
    let mut offset = 0;
    for length in phase_lengths {
        phases.push(reduce[offset..offset + length].to_vec());
        reverse_phases.push(broadcast[offset..offset + length].to_vec());
        offset += length;
    }
    phases.extend(reverse_phases.into_iter().rev());
    Ok(phases)
}

/// This is one private compiler stage. Geometry, controls, schedules and runtime bounds remain separate.
pub(super) fn validate_workload(
    spec: &PathSpec,
    catalog: &PhysicsCatalog,
) -> Result<(), PathError> {
    spec.validate_shape()?;
    catalog
        .validate()
        .map_err(|error| PathError::at("physics", error.to_string()))?;
    let mut aggregate = Counts::default();
    for set in &spec.path_sets {
        let mut context = Context {
            spec,
            catalog,
            set,
            slots: BTreeSet::new(),
            counts: Counts::default(),
        };
        context.validate()?;
        aggregate.frames = checked_add(aggregate.frames, context.counts.frames, "pathSets")?;
        aggregate.visits = checked_add(aggregate.visits, context.counts.visits, "pathSets")?;
    }
    Ok(())
}
