//! Private explicit-workload expansion. Templates contain no runtime state.
use super::{
    compile_geometry::CompiledGeometrySet,
    compile_resources::{
        CompiledDelay, CompiledResource, CompiledResources, CompiledTransfer, DelayKind,
        PayloadPurpose, ServiceLaw, TransferFrame, compile_transfer,
    },
};
use crate::physical_timing::TimingTerms;
use cogore_content::{EthernetForward, Ps, path::*};
use std::collections::{BTreeMap, BTreeSet};

const MAX_MESSAGES: u64 = 1024;
const MAX_FRAMES: u64 = 8192;
const MAX_VISITS: u64 = 131072;
const MAX_TEMPLATES: usize = 256;
const MAX_TEMPLATE_ACTIONS: u64 = 32768;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(super) struct FrameKey {
    pub path_set_index: u8,
    pub message_index: u16,
    pub frame_index: u16,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(super) struct ActionKey {
    pub frame: FrameKey,
    pub route_action_index: u16,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum FrameLeg {
    OneWay,
    Request,
    Response,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum FrameRelease {
    MessageRelease,
    AfterSuccessfulRequest,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(super) enum PhysicalFraming {
    EthernetMac,
    Raw,
}

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(super) struct TemplateKey {
    pub route_id: PathId,
    pub framing: PhysicalFraming,
    pub bytes: u64,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) enum CompiledAction {
    Transfer {
        segment_id: PathId,
        owner_index: u16,
        previous_transfer_action_index: Option<u16>,
        service: CompiledTransfer,
        geometry: TimingTerms,
    },
    Delay {
        owner_index: u16,
        delay: CompiledDelay,
    },
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct ActionTemplate {
    pub key: TemplateKey,
    pub actions: Vec<CompiledAction>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct CompiledFrame {
    pub key: FrameKey,
    pub leg: FrameLeg,
    pub release: FrameRelease,
    pub payload_chunk_bytes: Option<u64>,
    pub template_index: u16,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) struct LogicalBytes {
    pub logical_payload_bytes: u64,
    pub logical_complete_frame_bytes: u64,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) struct ExpansionCounts {
    pub messages: u64,
    pub frames: u64,
    pub action_visits: u64,
    pub templates: u64,
    pub template_actions: u64,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct CompiledMessage {
    pub message_index: u16,
    pub source_index: u16,
    pub source_id: Option<PathId>,
    pub local_message_index: u16,
    pub release_ps: Ps,
    pub message: MessageSize,
    pub response: Option<MessageSize>,
    pub reply_delay_ps: Option<Ps>,
    pub logical_bytes: LogicalBytes,
    pub frame_start: usize,
    pub request_frame_count: u16,
    pub response_frame_count: u16,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct CompiledFramePlan {
    pub path_set_id: PathId,
    pub path_set_index: u8,
    pub horizon_ps: Ps,
    pub owners: BTreeMap<String, u16>,
    pub workload_owner_index: u16,
    pub counts: ExpansionCounts,
    pub logical_bytes: LogicalBytes,
    pub messages: Vec<CompiledMessage>,
    pub frames: Vec<CompiledFrame>,
    pub templates: Vec<ActionTemplate>,
}

impl CompiledFramePlan {
    /// A visit identity is derived, never stored once per expanded route action.
    pub fn action_key(&self, frame: &CompiledFrame, action: u16) -> Result<ActionKey, PathError> {
        let template = self.templates.get(usize::from(frame.template_index));
        check(
            frame.key.path_set_index == self.path_set_index
                && template.is_some_and(|row| usize::from(action) < row.actions.len()),
            "frames",
            "The frame action index does not exist.",
        )?;
        Ok(ActionKey {
            frame: frame.key,
            route_action_index: action,
        })
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct CompiledFrameSets {
    pub plans: Vec<CompiledFramePlan>,
    pub counts: ExpansionCounts,
}

fn check(value: bool, path: &str, message: &str) -> Result<(), PathError> {
    if value {
        Ok(())
    } else {
        Err(PathError::at(path, message))
    }
}
fn add(a: u64, b: u64) -> Result<u64, PathError> {
    a.checked_add(b)
        .ok_or_else(|| PathError::at("frames", "The expansion sum exceeds its integer bound."))
}
fn mul(a: u64, b: u64) -> Result<u64, PathError> {
    a.checked_mul(b)
        .ok_or_else(|| PathError::at("frames", "The expansion product exceeds its integer bound."))
}
fn index(value: u64) -> Result<u16, PathError> {
    u16::try_from(value)
        .map_err(|_| PathError::at("frames", "The frame index exceeds its integer bound."))
}
fn append_bytes(
    total: &mut LogicalBytes,
    message: &MessageSize,
    count: u64,
) -> Result<(), PathError> {
    let (target, bytes) = match message {
        MessageSize::Payload { bytes } | MessageSize::Raw { bytes } => {
            (&mut total.logical_payload_bytes, *bytes)
        }
        MessageSize::EthernetFrame { bytes } => (&mut total.logical_complete_frame_bytes, *bytes),
    };
    *target = add(*target, mul(bytes, count)?)?;
    Ok(())
}

#[derive(Clone, Copy)]
struct Source<'a> {
    index: u16,
    id: Option<&'a PathId>,
    count: u64,
    first_release: Ps,
    interval: Ps,
    slot: &'a PathId,
    message: &'a MessageSize,
    response: Option<(&'a PathId, &'a MessageSize, Ps)>,
}

fn sources(spec: &PathSpec) -> Result<Vec<Source<'_>>, PathError> {
    match &spec.workload {
        PathWorkload::OneWay {
            route_slot,
            message,
            release_ps,
        } => Ok(vec![Source {
            index: 0,
            id: None,
            count: 1,
            first_release: *release_ps,
            interval: Ps::new(0),
            slot: route_slot,
            message,
            response: None,
        }]),
        PathWorkload::Rtt {
            request_slot,
            response_slot,
            request,
            response,
            reply_delay_ps,
            release_ps,
        } => Ok(vec![Source {
            index: 0,
            id: None,
            count: 1,
            first_release: *release_ps,
            interval: Ps::new(0),
            slot: request_slot,
            message: request,
            response: Some((response_slot, response, *reply_delay_ps)),
        }]),
        PathWorkload::Burst { sources } => sources
            .iter()
            .enumerate()
            .map(|(at, source)| {
                Ok(Source {
                    index: index(at as u64)?,
                    id: Some(&source.id),
                    count: source.count,
                    first_release: source.first_release_ps,
                    interval: source.interval_ps,
                    slot: &source.route_slot,
                    message: &source.message,
                    response: None,
                })
            })
            .collect(),
        _ => Err(PathError::at(
            "workload",
            "This frame stage supports only oneWay, rtt and burst.",
        )),
    }
}

struct Context<'a> {
    spec: &'a PathSpec,
    resources: &'a CompiledResources,
    geometry: &'a CompiledGeometrySet,
    nodes: BTreeSet<&'a PathId>,
    segments: BTreeMap<&'a PathId, &'a PathSegment>,
    routes: BTreeMap<&'a PathId, &'a PathRoute>,
    authored_resources: BTreeMap<&'a PathId, &'a PathResource>,
}

fn resource_fields(row: &PathResource) -> (&PathId, &PathId, &PathId, &ProfileId, &QueueLimit) {
    match row {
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

fn segment_fields(row: &PathSegment) -> (&PathId, &PathId, &PathId, Option<&PathId>) {
    match row {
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

impl<'a> Context<'a> {
    fn segment(&self, id: &PathId) -> Result<&'a PathSegment, PathError> {
        self.segments
            .get(id)
            .copied()
            .ok_or_else(|| PathError::at("routes", "The route action does not exist."))
    }
    fn resource(&self, segment: &PathSegment) -> Result<Option<&'a CompiledResource>, PathError> {
        let (_, from, to, Some(id)) = segment_fields(segment) else {
            return Ok(None);
        };
        let row = self.resources.resources.get(id).ok_or_else(|| {
            PathError::at(
                "resources",
                "The compiled transfer resource does not exist.",
            )
        })?;
        let authored = self.authored_resources.get(id).ok_or_else(|| {
            PathError::at(
                "resources",
                "The authored transfer resource does not exist.",
            )
        })?;
        let (authored_id, owner, port, profile, queue) = resource_fields(authored);
        check(
            &row.id == authored_id
                && &row.owner_node == owner
                && &row.port == port
                && &row.profile_id == profile
                && &row.queue == queue
                && from == owner
                && from != to,
            "resources",
            "The compiled resource identity does not match the selected spec.",
        )?;
        let matches = match (segment, *authored, &row.service) {
            (
                PathSegment::Wire { .. },
                PathResource::EthernetEgress {
                    mtu_payload_bytes, ..
                },
                ServiceLaw::Ethernet {
                    mtu_payload_bytes: compiled_mtu,
                    ..
                },
            ) => *mtu_payload_bytes == u64::from(*compiled_mtu),
            (PathSegment::Wire { .. }, PathResource::RawEgress { .. }, ServiceLaw::Raw { .. }) => {
                true
            }
            (
                PathSegment::Bus { .. },
                PathResource::PcieEgress { lanes, .. },
                ServiceLaw::Pcie {
                    lanes: compiled_lanes,
                    ..
                },
            ) => *lanes == u64::from(*compiled_lanes),
            _ => false,
        };
        check(
            matches,
            "resources",
            "The compiled service kind or shape does not match the action.",
        )?;
        Ok(Some(row))
    }
    fn delay(&self, segment: &PathSegment) -> Result<&'a CompiledDelay, PathError> {
        let PathSegment::Delay {
            id,
            from,
            to,
            delay,
        } = segment
        else {
            return Err(PathError::at("segments", "The action is not a delay."));
        };
        let row = self
            .resources
            .delays
            .get(id)
            .ok_or_else(|| PathError::at("segments", "The compiled delay does not exist."))?;
        let profile = match delay {
            DelayAction::Stack { profile_id, .. }
            | DelayAction::NicReceive { profile_id }
            | DelayAction::Device { profile_id } => profile_id,
        };
        check(
            &row.id == id && &row.from == from && &row.to == to && &row.profile_id == profile,
            "segments",
            "The compiled delay identity does not match the selected spec.",
        )?;
        let matches = match (delay, row.kind) {
            (
                DelayAction::Stack { direction, .. },
                DelayKind::Stack {
                    direction: compiled,
                    ..
                },
            ) => *direction == compiled,
            (DelayAction::NicReceive { .. }, DelayKind::NicReceive)
            | (DelayAction::Device { .. }, DelayKind::Device) => true,
            _ => false,
        };
        check(
            matches,
            "segments",
            "The compiled delay kind or direction does not match the selected spec.",
        )?;
        Ok(row)
    }
    fn header_after(&self, route: &PathRoute, at: usize) -> Result<Option<u8>, PathError> {
        for id in &route.segments[at + 1..] {
            if let Some(row) = self.resource(self.segment(id)?)? {
                return Ok(match &row.service {
                    ServiceLaw::Ethernet {
                        forward: EthernetForward::CutThrough { header_read_bytes },
                        ..
                    } => Some(*header_read_bytes),
                    _ => None,
                });
            }
        }
        Ok(None)
    }
}

#[derive(Clone, Copy)]
struct Leg<'a> {
    route: &'a PathRoute,
    message: &'a MessageSize,
    kind: FrameLeg,
    frames: u64,
    source_mtu: Option<u16>,
    first_resource: Option<&'a PathId>,
    from: &'a PathId,
    to: &'a PathId,
}

fn leg<'a>(
    context: &Context<'a>,
    bindings: &BTreeMap<&PathId, &PathId>,
    slot: &PathId,
    message: &'a MessageSize,
    kind: FrameLeg,
) -> Result<Leg<'a>, PathError> {
    let route_id = bindings
        .get(slot)
        .ok_or_else(|| PathError::at("pathSets", "The required route slot is not bound."))?;
    let route = context
        .routes
        .get(route_id)
        .copied()
        .ok_or_else(|| PathError::at("routes", "The bound route does not exist."))?;
    let mut first = None;
    let mut end = None;
    let mut first_resource = None;
    let mut source_mtu = None;
    let mut seen_resources = BTreeSet::new();
    for id in &route.segments {
        let segment = context.segment(id)?;
        let (id, from, to, _) = segment_fields(segment);
        check(
            context.nodes.contains(from) && context.nodes.contains(to),
            "routes",
            "A route endpoint does not exist.",
        )?;
        check(
            end.is_none_or(|previous| previous == from),
            "routes",
            "The route is not contiguous.",
        )?;
        first.get_or_insert(from);
        end = Some(to);
        if let Some(resource) = context.resource(segment)? {
            check(
                seen_resources.insert(&resource.id),
                "routes",
                "A route cannot repeat a physical resource.",
            )?;
            first_resource.get_or_insert(&resource.id);
            match (message, &resource.service) {
                (MessageSize::Raw { .. }, ServiceLaw::Raw { .. } | ServiceLaw::Pcie { .. }) => {}
                (
                    MessageSize::Payload { .. } | MessageSize::EthernetFrame { .. },
                    ServiceLaw::Ethernet {
                        mtu_payload_bytes, ..
                    },
                ) => {
                    let mtu = *source_mtu.get_or_insert(*mtu_payload_bytes);
                    match message {
                        MessageSize::Payload { .. } => check(
                            *mtu_payload_bytes >= mtu,
                            "routes",
                            "A later MTU is smaller than the source MTU.",
                        )?,
                        MessageSize::EthernetFrame { bytes } => check(
                            *bytes <= u64::from(*mtu_payload_bytes) + 18,
                            "routes",
                            "The complete frame exceeds a route MTU.",
                        )?,
                        _ => unreachable!(),
                    }
                }
                _ => {
                    return Err(PathError::at(
                        "routes",
                        "The route changes or mismatches message framing.",
                    ));
                }
            }
            if matches!(segment, PathSegment::Wire { .. }) {
                check(
                    context.geometry.wires.contains_key(id),
                    "segments",
                    "The compiled wire geometry does not exist.",
                )?;
            }
        } else {
            context.delay(segment)?;
        }
    }
    let frames = match message {
        MessageSize::Raw { bytes } => {
            check(
                *bytes > 0,
                "workload",
                "Raw messages must contain positive bytes.",
            )?;
            1
        }
        MessageSize::Payload { bytes } => {
            check(
                *bytes > 0 || kind == FrameLeg::Response,
                "workload",
                "Only an RTT response can have zero payload.",
            )?;
            let mtu = source_mtu.ok_or_else(|| {
                PathError::at(
                    "routes",
                    "Ethernet messages require an Ethernet service resource.",
                )
            })?;
            bytes.div_ceil(u64::from(mtu)).max(1)
        }
        MessageSize::EthernetFrame { .. } => {
            check(
                source_mtu.is_some(),
                "routes",
                "Ethernet messages require an Ethernet service resource.",
            )?;
            1
        }
    };
    Ok(Leg {
        route,
        message,
        kind,
        frames,
        source_mtu,
        first_resource,
        from: first.ok_or_else(|| PathError::at("routes", "A route requires an action."))?,
        to: end.ok_or_else(|| PathError::at("routes", "A route requires an action."))?,
    })
}

struct PreparedSource<'a> {
    source: Source<'a>,
    primary: Leg<'a>,
    response: Option<Leg<'a>>,
}
struct PreparedSet<'a> {
    index: u8,
    id: &'a PathId,
    sources: Vec<PreparedSource<'a>>,
    counts: ExpansionCounts,
    logical_bytes: LogicalBytes,
}

fn preflight<'a>(
    context: &Context<'a>,
    sources: &[Source<'a>],
) -> Result<Vec<PreparedSet<'a>>, PathError> {
    let required: BTreeSet<_> = sources
        .iter()
        .flat_map(|source| {
            std::iter::once(source.slot).chain(source.response.map(|response| response.0))
        })
        .collect();
    let mut prepared = Vec::with_capacity(context.spec.path_sets.len());
    for (at, set) in context.spec.path_sets.iter().enumerate() {
        let bindings: BTreeMap<_, _> = set
            .bindings
            .iter()
            .map(|row| (&row.slot, &row.route_id))
            .collect();
        check(
            bindings.len() == set.bindings.len()
                && bindings.keys().copied().collect::<BTreeSet<_>>() == required,
            "pathSets",
            "Route bindings must match exactly the required workload slots.",
        )?;
        let mut plan = PreparedSet {
            index: at as u8,
            id: &set.id,
            sources: Vec::with_capacity(sources.len()),
            counts: ExpansionCounts::default(),
            logical_bytes: LogicalBytes::default(),
        };
        for source in sources {
            let last_release = add(
                source.first_release.get(),
                mul(source.count - 1, source.interval.get())?,
            )?;
            check(
                last_release <= context.spec.horizon_ps.get(),
                "workload",
                "An explicit release exceeds the horizon.",
            )?;
            let primary = leg(
                context,
                &bindings,
                source.slot,
                source.message,
                if source.response.is_some() {
                    FrameLeg::Request
                } else {
                    FrameLeg::OneWay
                },
            )?;
            let response = source
                .response
                .map(|(slot, message, _)| {
                    leg(context, &bindings, slot, message, FrameLeg::Response)
                })
                .transpose()?;
            if let Some(response) = &response {
                check(
                    primary.from == response.to && primary.to == response.from,
                    "workload",
                    "The RTT response must reverse the request endpoints.",
                )?;
            }
            plan.counts.messages = add(plan.counts.messages, source.count)?;
            append_bytes(&mut plan.logical_bytes, source.message, source.count)?;
            for value in std::iter::once(&primary).chain(response.iter()) {
                let frames = mul(value.frames, source.count)?;
                plan.counts.frames = add(plan.counts.frames, frames)?;
                plan.counts.action_visits = add(
                    plan.counts.action_visits,
                    mul(frames, value.route.segments.len() as u64)?,
                )?;
            }
            if let Some((_, message, _)) = source.response {
                append_bytes(&mut plan.logical_bytes, message, source.count)?;
            }
            check(
                plan.counts.messages <= MAX_MESSAGES,
                "workload",
                "Explicit workloads permit at most 1024 messages.",
            )?;
            check(
                plan.counts.frames <= MAX_FRAMES,
                "frames",
                "A path set permits at most 8192 frames, including reserved responses.",
            )?;
            check(
                plan.counts.action_visits <= MAX_VISITS,
                "frames",
                "A path set permits at most 131072 action visits, including reserved responses.",
            )?;
            plan.sources.push(PreparedSource {
                source: *source,
                primary,
                response,
            });
        }
        prepared.push(plan);
    }
    Ok(prepared)
}

fn owners(spec: &PathSpec) -> Result<BTreeMap<String, u16>, PathError> {
    let keys: BTreeSet<_> = spec
        .resources
        .iter()
        .map(|row| format!("resource:{}", resource_fields(row).0.as_str()))
        .chain(
            spec.segments
                .iter()
                .map(|row| format!("segment:{}", segment_fields(row).0.as_str())),
        )
        .chain(std::iter::once("workload".to_owned()))
        .collect();
    keys.into_iter()
        .enumerate()
        .map(|(at, key)| Ok((key, index(at as u64)?)))
        .collect()
}

fn owner(owners: &BTreeMap<String, u16>, tag: &str, id: &PathId) -> Result<u16, PathError> {
    owners
        .get(&format!("{tag}:{}", id.as_str()))
        .copied()
        .ok_or_else(|| PathError::at("owners", "The event owner does not exist."))
}

fn template(
    context: &Context<'_>,
    owners: &BTreeMap<String, u16>,
    route: &PathRoute,
    key: TemplateKey,
) -> Result<ActionTemplate, PathError> {
    let mut actions = Vec::with_capacity(route.segments.len());
    let mut previous_transfer_action_index = None;
    for (at, id) in route.segments.iter().enumerate() {
        let segment = context.segment(id)?;
        if let Some(resource) = context.resource(segment)? {
            let frame = match key.framing {
                PhysicalFraming::EthernetMac => TransferFrame::EthernetMac { bytes: key.bytes },
                PhysicalFraming::Raw => TransferFrame::Raw { bytes: key.bytes },
            };
            let header = context.header_after(route, at)?;
            let service = compile_transfer(context.resources, &resource.id, frame, header)?;
            let geometry = if matches!(segment, PathSegment::Wire { .. }) {
                *context.geometry.wires.get(id).ok_or_else(|| {
                    PathError::at("segments", "The compiled wire geometry does not exist.")
                })?
            } else {
                TimingTerms::ZERO
            };
            actions.push(CompiledAction::Transfer {
                segment_id: id.clone(),
                owner_index: owner(owners, "resource", &resource.id)?,
                previous_transfer_action_index,
                service,
                geometry,
            });
            previous_transfer_action_index = Some(index(at as u64)?);
        } else {
            actions.push(CompiledAction::Delay {
                owner_index: owner(owners, "segment", id)?,
                delay: context.delay(segment)?.clone(),
            });
        }
    }
    Ok(ActionTemplate { key, actions })
}

fn expand_leg(
    context: &Context<'_>,
    plan: &mut CompiledFramePlan,
    templates: &mut BTreeMap<TemplateKey, u16>,
    leg: Leg<'_>,
    message_index: u16,
    first_index: u16,
) -> Result<(), PathError> {
    for local in 0..leg.frames {
        let (framing, bytes, payload_chunk_bytes) = match leg.message {
            MessageSize::Payload { bytes } => {
                let mtu =
                    u64::from(leg.source_mtu.ok_or_else(|| {
                        PathError::at("frames", "The source MTU does not exist.")
                    })?);
                let used = mul(local, mtu)?;
                let chunk = bytes
                    .checked_sub(used)
                    .ok_or_else(|| {
                        PathError::at("frames", "The payload chunk exceeds its message.")
                    })?
                    .min(mtu);
                let source = leg.first_resource.ok_or_else(|| {
                    PathError::at("frames", "The source resource does not exist.")
                })?;
                let frame = compile_transfer(
                    context.resources,
                    source,
                    TransferFrame::PayloadChunk {
                        bytes: chunk,
                        purpose: if leg.kind == FrameLeg::Response {
                            PayloadPurpose::RttResponse
                        } else {
                            PayloadPurpose::Ordinary
                        },
                    },
                    None,
                )?;
                (
                    PhysicalFraming::EthernetMac,
                    frame.reservation_bytes,
                    Some(chunk),
                )
            }
            MessageSize::EthernetFrame { bytes } => (PhysicalFraming::EthernetMac, *bytes, None),
            MessageSize::Raw { bytes } => (PhysicalFraming::Raw, *bytes, None),
        };
        let key = TemplateKey {
            route_id: leg.route.id.clone(),
            framing,
            bytes,
        };
        let template_index = if let Some(index) = templates.get(&key) {
            *index
        } else {
            check(
                plan.templates.len() < MAX_TEMPLATES,
                "frames",
                "A path set permits at most 256 action templates.",
            )?;
            let count = add(
                plan.counts.template_actions,
                leg.route.segments.len() as u64,
            )?;
            check(
                count <= MAX_TEMPLATE_ACTIONS,
                "frames",
                "Stored template actions exceed 32768.",
            )?;
            let index = index(plan.templates.len() as u64)?;
            let row = template(context, &plan.owners, leg.route, key.clone())?;
            plan.templates.push(row);
            templates.insert(key, index);
            plan.counts.template_actions = count;
            index
        };
        plan.frames.push(CompiledFrame {
            key: FrameKey {
                path_set_index: plan.path_set_index,
                message_index,
                frame_index: index(add(u64::from(first_index), local)?)?,
            },
            leg: leg.kind,
            release: if leg.kind == FrameLeg::Response {
                FrameRelease::AfterSuccessfulRequest
            } else {
                FrameRelease::MessageRelease
            },
            payload_chunk_bytes,
            template_index,
        });
    }
    Ok(())
}

/// The caller supplies physical products from this exact selected spec/catalog.
/// No public run or dynamic queue state is created by this partial stage.
pub(super) fn compile_frames(
    spec: &PathSpec,
    resources: &CompiledResources,
    geometry: &CompiledGeometrySet,
) -> Result<CompiledFrameSets, PathError> {
    spec.validate_shape()?;
    let sources = sources(spec)?;
    let context = Context {
        spec,
        resources,
        geometry,
        nodes: spec.nodes.iter().map(|row| &row.id).collect(),
        segments: spec
            .segments
            .iter()
            .map(|row| (segment_fields(row).0, row))
            .collect(),
        routes: spec.routes.iter().map(|row| (&row.id, row)).collect(),
        authored_resources: spec
            .resources
            .iter()
            .map(|row| (resource_fields(row).0, row))
            .collect(),
    };
    let prepared = preflight(&context, &sources)?;
    let mut counts = ExpansionCounts::default();
    // All path sets must pass before allocating any expanded message/frame vector.
    for plan in &prepared {
        counts.messages = add(counts.messages, plan.counts.messages)?;
        counts.frames = add(counts.frames, plan.counts.frames)?;
        counts.action_visits = add(counts.action_visits, plan.counts.action_visits)?;
    }
    let owners = owners(spec)?;
    let workload_owner_index = *owners
        .get("workload")
        .ok_or_else(|| PathError::at("owners", "The workload owner does not exist."))?;
    let mut plans = Vec::with_capacity(prepared.len());
    for prepared in prepared {
        let mut plan = CompiledFramePlan {
            path_set_id: prepared.id.clone(),
            path_set_index: prepared.index,
            horizon_ps: spec.horizon_ps,
            owners: owners.clone(),
            workload_owner_index,
            counts: prepared.counts,
            logical_bytes: prepared.logical_bytes,
            messages: Vec::with_capacity(prepared.counts.messages as usize),
            frames: Vec::with_capacity(prepared.counts.frames as usize),
            templates: Vec::new(),
        };
        let mut templates = BTreeMap::new();
        for prepared_source in prepared.sources {
            let source = prepared_source.source;
            for local in 0..source.count {
                let message_index = index(plan.messages.len() as u64)?;
                let frame_start = plan.frames.len();
                expand_leg(
                    &context,
                    &mut plan,
                    &mut templates,
                    prepared_source.primary,
                    message_index,
                    0,
                )?;
                let request_frame_count = index(prepared_source.primary.frames)?;
                let response_frame_count = if let Some(response) = prepared_source.response {
                    expand_leg(
                        &context,
                        &mut plan,
                        &mut templates,
                        response,
                        message_index,
                        request_frame_count,
                    )?;
                    index(response.frames)?
                } else {
                    0
                };
                let mut logical_bytes = LogicalBytes::default();
                append_bytes(&mut logical_bytes, source.message, 1)?;
                if let Some((_, response, _)) = source.response {
                    append_bytes(&mut logical_bytes, response, 1)?;
                }
                plan.messages.push(CompiledMessage {
                    message_index,
                    source_index: source.index,
                    source_id: source.id.cloned(),
                    local_message_index: index(local)?,
                    release_ps: Ps::new(add(
                        source.first_release.get(),
                        mul(local, source.interval.get())?,
                    )?),
                    message: source.message.clone(),
                    response: source.response.map(|row| row.1.clone()),
                    reply_delay_ps: source.response.map(|row| row.2),
                    logical_bytes,
                    frame_start,
                    request_frame_count,
                    response_frame_count,
                });
            }
        }
        plan.counts.templates = plan.templates.len() as u64;
        let visits = plan.frames.iter().try_fold(0_u64, |sum, frame| {
            add(
                sum,
                plan.templates[usize::from(frame.template_index)]
                    .actions
                    .len() as u64,
            )
        })?;
        check(
            plan.messages.len() as u64 == plan.counts.messages
                && plan.frames.len() as u64 == plan.counts.frames
                && visits == plan.counts.action_visits,
            "frames",
            "Expansion differs from its checked preflight counts.",
        )?;
        counts.templates = add(counts.templates, plan.counts.templates)?;
        counts.template_actions = add(counts.template_actions, plan.counts.template_actions)?;
        plans.push(plan);
    }
    Ok(CompiledFrameSets { plans, counts })
}
