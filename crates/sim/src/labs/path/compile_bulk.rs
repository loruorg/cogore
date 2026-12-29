//! Private alpha-beta task compilation. No runtime, queue or public load gate.
use super::compile_geometry::CompiledGeometrySet;
use super::compile_resources::{
    CompiledResources, FixedTerm, ServiceLaw, TransferFrame, compile_transfer,
};
use crate::physical_timing::{RatioPs, TimingResult, TimingTerms};
use cogore_content::{HardwareProfile, PhysicsCatalog, Ps, path::*};
use std::collections::{BTreeMap, BTreeSet};
use std::ops::Range;

const MAX_TASKS_AND_EDGES: u64 = 131_072;

#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct BulkRoute {
    pub id: PathId,
    pub from: PathId,
    pub to: PathId,
    pub unloaded: TimingTerms,
    pub bottleneck_per_byte: RatioPs,
    pub serial_per_byte: RatioPs,
    pub resources: Vec<(PathId, RatioPs)>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) enum BulkOperation {
    Compute {
        stage_index: u8,
        duration: RatioPs,
    },
    Transfer {
        route_index: u16,
        bytes: u64,
        /// None is a serial store-and-forward pipeline output.
        alpha_ps: Option<Ps>,
        duration: RatioPs,
    },
    Barrier,
}

impl BulkOperation {
    pub fn duration(&self) -> RatioPs {
        match self {
            Self::Compute { duration, .. } | Self::Transfer { duration, .. } => *duration,
            Self::Barrier => zero(),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct BulkTask {
    pub message_index: u16,
    pub stage_index: u8,
    pub phase_index: u16,
    pub operation_index: u32,
    pub dependencies: Range<u32>,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) struct BulkCounts {
    pub tasks: u64,
    pub edges: u64,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct BulkPlan {
    pub path_set_index: u8,
    pub path_set_id: PathId,
    pub horizon_ps: Ps,
    pub release_ps: Ps,
    pub messages: u16,
    pub routes: Vec<BulkRoute>,
    pub operations: Vec<BulkOperation>,
    pub tasks: Vec<BulkTask>,
    pub dependencies: Vec<u32>,
    pub message_last_tasks: Vec<u32>,
    pub counts: BulkCounts,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct CompiledBulkSets {
    pub plans: Vec<BulkPlan>,
    pub counts: BulkCounts,
}

fn zero() -> RatioPs {
    RatioPs::integer(Ps::new(0))
}

fn checked<T>(value: TimingResult<T>) -> Result<T, PathError> {
    value.map_err(|error| PathError::at("workload", error.to_string()))
}

fn require(ok: bool, path: &str, message: &str) -> Result<(), PathError> {
    if ok {
        Ok(())
    } else {
        Err(PathError::at(path, message))
    }
}

fn add_ps(target: &mut Ps, value: Ps) -> Result<(), PathError> {
    *target = Ps::new(
        target
            .get()
            .checked_add(value.get())
            .ok_or_else(|| PathError::at("routes", "The unloaded route time overflowed."))?,
    );
    Ok(())
}

fn add_terms(target: &mut TimingTerms, value: TimingTerms) -> Result<(), PathError> {
    add_ps(&mut target.propagation_ps, value.propagation_ps)?;
    add_ps(&mut target.serialization_ps, value.serialization_ps)?;
    add_ps(&mut target.switching_ps, value.switching_ps)?;
    add_ps(&mut target.stack_ps, value.stack_ps)?;
    add_ps(&mut target.queue_ps, value.queue_ps)?;
    add_ps(&mut target.device_ps, value.device_ps)?;
    add_ps(&mut target.compute_ps, value.compute_ps)
}

fn add_fixed(target: &mut TimingTerms, term: FixedTerm, value: Ps) -> Result<(), PathError> {
    add_ps(
        match term {
            FixedTerm::Switching => &mut target.switching_ps,
            FixedTerm::Device => &mut target.device_ps,
            FixedTerm::Stack => &mut target.stack_ps,
        },
        value,
    )
}

fn compile_route(
    route: &PathRoute,
    spec: &PathSpec,
    resources: &CompiledResources,
    geometry: &CompiledGeometrySet,
) -> Result<BulkRoute, PathError> {
    let mut unloaded = TimingTerms::ZERO;
    let mut entries = Vec::new();
    let mut used = BTreeSet::new();
    let mut first = None;
    let mut last = None;
    let mut bottleneck = zero();
    let mut serial = zero();
    for id in &route.segments {
        let segment = spec
            .segments
            .iter()
            .find(|segment| match segment {
                PathSegment::Wire { id: value, .. }
                | PathSegment::Bus { id: value, .. }
                | PathSegment::Delay { id: value, .. } => value == id,
            })
            .ok_or_else(|| PathError::at("routes", "The route segment does not exist."))?;
        let (from, to, resource) = match segment {
            PathSegment::Wire {
                from,
                to,
                resource_id,
                ..
            } => {
                let terms = geometry.wires.get(id).ok_or_else(|| {
                    PathError::at("routes", "The compiled wire geometry does not exist.")
                })?;
                add_terms(&mut unloaded, *terms)?;
                (from, to, Some(resource_id))
            }
            PathSegment::Bus {
                from,
                to,
                resource_id,
                ..
            } => (from, to, Some(resource_id)),
            PathSegment::Delay { from, to, .. } => {
                let delay = resources
                    .delays
                    .get(id)
                    .ok_or_else(|| PathError::at("routes", "The compiled delay does not exist."))?;
                add_fixed(&mut unloaded, delay.fixed_term, delay.fixed_ps)?;
                (from, to, None)
            }
        };
        require(
            last.is_none_or(|value| value == from),
            "routes",
            "The route is not contiguous.",
        )?;
        first.get_or_insert(from);
        last = Some(to);
        if let Some(id) = resource {
            require(
                used.insert(id),
                "routes",
                "The raw route repeats a resource.",
            )?;
            let row = resources.resources.get(id).ok_or_else(|| {
                PathError::at("routes", "The compiled service resource does not exist.")
            })?;
            require(
                !matches!(row.service, ServiceLaw::Ethernet { .. }),
                "routes",
                "Alpha-beta transfers require raw routes.",
            )?;
            let service = compile_transfer(resources, id, TransferFrame::Raw { bytes: 1 }, None)?;
            add_fixed(&mut unloaded, row.fixed_term, row.fixed_ps)?;
            bottleneck = checked(bottleneck.checked_max(service.tail_ps))?;
            serial = checked(serial.checked_add(service.tail_ps))?;
            entries.push((id.clone(), service.tail_ps));
        }
    }
    require(
        !entries.is_empty(),
        "routes",
        "A bulk route needs a byte service.",
    )?;
    checked(unloaded.total())?;
    Ok(BulkRoute {
        id: route.id.clone(),
        from: first
            .ok_or_else(|| PathError::at("routes", "The route is empty."))?
            .clone(),
        to: last
            .ok_or_else(|| PathError::at("routes", "The route is empty."))?
            .clone(),
        unloaded,
        bottleneck_per_byte: bottleneck,
        serial_per_byte: serial,
        resources: entries,
    })
}

fn compute_duration(
    compute: &StageCompute,
    spec: &PathSpec,
    catalog: &PhysicsCatalog,
) -> Result<RatioPs, PathError> {
    match compute {
        StageCompute::Fixed { duration_ps } => {
            require(
                duration_ps.get() != 0,
                "workload",
                "Fixed compute time must be positive.",
            )?;
            Ok(RatioPs::integer(*duration_ps))
        }
        StageCompute::GpuDecode {
            participants,
            precision,
            weight_bytes_per_participant,
            operations_per_participant,
        } => {
            let mut duration = zero();
            for id in participants {
                let node = spec
                    .nodes
                    .iter()
                    .find(|node| &node.id == id)
                    .ok_or_else(|| {
                        PathError::at("workload", "The compute participant does not exist.")
                    })?;
                let NodeDevice::Gpu { profile_id } = &node.device else {
                    return Err(PathError::at(
                        "workload",
                        "GPU compute needs GPU participants.",
                    ));
                };
                let Some(HardwareProfile::Gpu {
                    hbm_capacity_bytes,
                    hbm_bytes_per_second,
                    precisions,
                    ..
                }) = catalog
                    .profiles
                    .iter()
                    .find(|profile| profile.id() == profile_id.as_str())
                else {
                    return Err(PathError::at("workload", "The GPU profile does not exist."));
                };
                require(
                    weight_bytes_per_participant <= hbm_capacity_bytes,
                    "workload",
                    "The weights do not fit GPU memory.",
                )?;
                let rate = precisions
                    .iter()
                    .find(|row| &row.precision == precision)
                    .ok_or_else(|| {
                        PathError::at("workload", "The GPU precision is not supported.")
                    })?;
                let memory = checked(RatioPs::new(
                    u128::from(*weight_bytes_per_participant) * 1_000_000_000_000,
                    u128::from(*hbm_bytes_per_second),
                ))?;
                let operations = checked(RatioPs::new(
                    u128::from(operations_per_participant.get()) * 1_000_000_000_000,
                    u128::from(rate.operations_per_second),
                ))?;
                duration = checked(duration.checked_max(checked(memory.checked_max(operations))?))?;
            }
            checked(duration.ceil())?;
            Ok(duration)
        }
    }
}

#[derive(Clone, Copy)]
struct Boundary {
    task: Option<u32>,
    exact: RatioPs,
}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum OperationKey {
    Compute(u8),
    Transfer(u16, u64, Option<Ps>),
    Barrier,
}

struct Walk<'a> {
    spec: &'a PathSpec,
    catalog: &'a PhysicsCatalog,
    routes: Vec<BulkRoute>,
    slots: BTreeMap<PathId, u16>,
    used_slots: BTreeSet<PathId>,
    counts: BulkCounts,
    plan: Option<BulkPlan>,
    operations: BTreeMap<OperationKey, u32>,
    message: u16,
    stage: u8,
    phase: u16,
}

impl Walk<'_> {
    fn emit(
        &mut self,
        key: OperationKey,
        operation: BulkOperation,
        dependencies: &[u32],
        ready: RatioPs,
    ) -> Result<Boundary, PathError> {
        self.counts.tasks += 1;
        self.counts.edges = self
            .counts
            .edges
            .checked_add(dependencies.len() as u64)
            .ok_or_else(|| PathError::at("workload", "Task dependency count overflowed."))?;
        require(
            self.counts.tasks + self.counts.edges <= MAX_TASKS_AND_EDGES,
            "workload",
            "Task and dependency count exceeds 131072.",
        )?;
        checked(ready.ceil())?;
        let finish = checked(ready.checked_add(operation.duration()))?;
        checked(finish.ceil())?;
        let index = (self.counts.tasks - 1) as u32;
        require(
            dependencies.iter().all(|&dependency| dependency < index),
            "workload",
            "A task dependency must name an earlier task.",
        )?;
        if let Some(plan) = &mut self.plan {
            let operation_index = if let Some(index) = self.operations.get(&key) {
                *index
            } else {
                let index = u32::try_from(plan.operations.len())
                    .map_err(|_| PathError::at("workload", "Operation count overflowed."))?;
                self.operations.insert(key, index);
                plan.operations.push(operation);
                index
            };
            let start = plan.dependencies.len() as u32;
            plan.dependencies.extend_from_slice(dependencies);
            plan.tasks.push(BulkTask {
                message_index: self.message,
                stage_index: self.stage,
                phase_index: self.phase,
                operation_index,
                dependencies: start..plan.dependencies.len() as u32,
            });
        }
        Ok(Boundary {
            task: Some(index),
            exact: finish,
        })
    }

    fn slot(&mut self, slot: &PathId) -> Result<u16, PathError> {
        let index = *self
            .slots
            .get(slot)
            .ok_or_else(|| PathError::at("pathSets", "The bulk route slot is not bound."))?;
        self.used_slots.insert(slot.clone());
        Ok(index)
    }

    fn transfer(
        &mut self,
        index: u16,
        bytes: u64,
        alpha: Option<Ps>,
        before: Boundary,
    ) -> Result<Boundary, PathError> {
        require(
            (1..=1_099_511_627_776).contains(&bytes),
            "workload",
            "Bulk bytes exceed their positive bound.",
        )?;
        let route = &self.routes[usize::from(index)];
        let unloaded = checked(route.unloaded.total())?;
        let duration = if let Some(alpha) = alpha {
            require(
                alpha >= unloaded,
                "workload.alphaPs",
                "Alpha is less than the unloaded route cost.",
            )?;
            checked(
                RatioPs::integer(alpha)
                    .checked_add(checked(route.bottleneck_per_byte.checked_mul(bytes))?),
            )?
        } else {
            checked(
                RatioPs::integer(unloaded)
                    .checked_add(checked(route.serial_per_byte.checked_mul(bytes))?),
            )?
        };
        let dependencies: Vec<_> = before.task.into_iter().collect();
        self.emit(
            OperationKey::Transfer(index, bytes, alpha),
            BulkOperation::Transfer {
                route_index: index,
                bytes,
                alpha_ps: alpha,
                duration,
            },
            &dependencies,
            before.exact,
        )
    }

    fn phase(
        &mut self,
        edges: &[(&CollectiveEdge, Ps)],
        bytes: u64,
        before: Boundary,
    ) -> Result<Boundary, PathError> {
        require(
            !edges.is_empty() && edges.len() <= 64,
            "workload",
            "A collective phase needs 1 to 64 edges.",
        )?;
        let mut owned = BTreeSet::new();
        let mut dependencies = Vec::with_capacity(edges.len());
        let mut finish = before.exact;
        for (edge, alpha) in edges {
            let index = self.slot(&edge.route_slot)?;
            let route = &self.routes[usize::from(index)];
            require(
                route.from == edge.from_node && route.to == edge.to_node,
                "workload",
                "The collective route endpoints do not match.",
            )?;
            for (id, _) in &route.resources {
                require(
                    owned.insert(id.clone()),
                    "workload",
                    "Parallel transfers share a resource.",
                )?;
            }
            let end = self.transfer(index, bytes, Some(*alpha), before)?;
            dependencies.push(end.task.expect("A transfer emits a task."));
            finish = checked(finish.checked_max(end.exact))?;
        }
        let result = self.emit(
            OperationKey::Barrier,
            BulkOperation::Barrier,
            &dependencies,
            finish,
        )?;
        self.phase = self
            .phase
            .checked_add(1)
            .ok_or_else(|| PathError::at("workload", "Phase count overflowed."))?;
        Ok(result)
    }

    fn ring(
        &mut self,
        links: &RingLinks,
        bytes: u64,
        rounds: u64,
        mut before: Boundary,
    ) -> Result<Boundary, PathError> {
        let size = links.order.len() as u64;
        require(
            size >= 2 && bytes.is_multiple_of(size),
            "workload",
            "Ring bytes must divide exactly by participant count.",
        )?;
        let edges: Vec<_> = links
            .edges
            .iter()
            .map(|edge| (edge, links.alpha_ps))
            .collect();
        for _ in 0..rounds * (size - 1) {
            before = self.phase(&edges, bytes / size, before)?;
        }
        Ok(before)
    }

    fn tree_phase(
        links: &TreeLinks,
        power: usize,
        reverse: bool,
    ) -> Result<Vec<(&CollectiveEdge, Ps)>, PathError> {
        let size = links.order.len();
        require(
            size.is_power_of_two(),
            "workload",
            "Tree participant count must be a power of two.",
        )?;
        let step = 1usize << power;
        let mut expected = BTreeSet::new();
        for base in (0..size).step_by(step * 2) {
            let pair = (&links.order[base + step], &links.order[base]);
            expected.insert(if reverse { (pair.1, pair.0) } else { pair });
        }
        let source = if reverse {
            &links.broadcast_edges
        } else {
            &links.reduce_edges
        };
        let edges: Vec<_> = source
            .iter()
            .filter(|edge| expected.contains(&(&edge.from_node, &edge.to_node)))
            .map(|edge| (edge, links.alpha_ps))
            .collect();
        require(
            edges.len() == expected.len(),
            "workload",
            "A tree phase edge is missing or repeated.",
        )?;
        Ok(edges)
    }

    fn tree(
        &mut self,
        links: &TreeLinks,
        bytes: u64,
        mut before: Boundary,
    ) -> Result<Boundary, PathError> {
        require(
            links.order.len().is_power_of_two(),
            "workload",
            "Tree participant count must be a power of two.",
        )?;
        let depth = links.order.len().ilog2() as usize;
        for power in 0..depth {
            before = self.phase(&Self::tree_phase(links, power, false)?, bytes, before)?;
        }
        for power in (0..depth).rev() {
            before = self.phase(&Self::tree_phase(links, power, true)?, bytes, before)?;
        }
        Ok(before)
    }

    fn collective(
        &mut self,
        value: &AllReduceSpec,
        mut before: Boundary,
    ) -> Result<Boundary, PathError> {
        match &value.links {
            CollectiveLinks::Ring(links) => self.ring(links, value.tensor_bytes, 2, before),
            CollectiveLinks::Tree(links) => self.tree(links, value.tensor_bytes, before),
            CollectiveLinks::Hierarchical(links) => {
                let size = links.groups[0].links.order.len();
                require(
                    size.is_power_of_two()
                        && links
                            .groups
                            .iter()
                            .all(|group| group.links.order.len() == size),
                    "workload",
                    "Hierarchical groups need equal power-of-two size.",
                )?;
                let depth = size.ilog2() as usize;
                for power in 0..depth {
                    let mut edges = Vec::new();
                    for group in &links.groups {
                        edges.extend(Self::tree_phase(&group.links, power, false)?);
                    }
                    before = self.phase(&edges, value.tensor_bytes, before)?;
                }
                before = self.ring(&links.inter, value.tensor_bytes, 2, before)?;
                for power in (0..depth).rev() {
                    let mut edges = Vec::new();
                    for group in &links.groups {
                        edges.extend(Self::tree_phase(&group.links, power, true)?);
                    }
                    before = self.phase(&edges, value.tensor_bytes, before)?;
                }
                Ok(before)
            }
        }
    }

    fn run(&mut self) -> Result<(), PathError> {
        let workload = &self.spec.workload;
        let release = match workload {
            PathWorkload::AllReduce { release_ps, .. }
            | PathWorkload::AllGather { release_ps, .. }
            | PathWorkload::ReduceScatter { release_ps, .. } => *release_ps,
            PathWorkload::Pipeline {
                first_release_ps, ..
            } => *first_release_ps,
            _ => {
                return Err(PathError::at(
                    "workload",
                    "This compiler needs a collective or pipeline workload.",
                ));
            }
        };
        require(
            release <= self.spec.horizon_ps,
            "workload",
            "The workload release is after the horizon.",
        )?;
        let initial = Boundary {
            task: None,
            exact: RatioPs::integer(release),
        };
        match workload {
            PathWorkload::AllReduce { collective, .. } => {
                let end = self.collective(collective, initial)?;
                let terminal = end.task.ok_or_else(|| {
                    PathError::at("workload", "A collective must emit at least one task.")
                })?;
                if let Some(plan) = &mut self.plan {
                    plan.message_last_tasks.push(terminal);
                }
            }
            PathWorkload::AllGather { collective, .. }
            | PathWorkload::ReduceScatter { collective, .. } => {
                let end = self.ring(&collective.links, collective.tensor_bytes, 1, initial)?;
                let terminal = end.task.ok_or_else(|| {
                    PathError::at("workload", "A collective must emit at least one task.")
                })?;
                if let Some(plan) = &mut self.plan {
                    plan.message_last_tasks.push(terminal);
                }
            }
            PathWorkload::Pipeline {
                stages,
                microbatches,
                ..
            } => {
                require(
                    (stages.len() as u64) * microbatches <= 8192,
                    "workload",
                    "Stage and microbatch product exceeds 8192.",
                )?;
                let mut previous = vec![initial; stages.len()];
                for batch in 0..*microbatches {
                    self.message = batch as u16;
                    let mut prior_stage = initial;
                    for (at, stage) in stages.iter().enumerate() {
                        self.stage = at as u8;
                        self.phase = 0;
                        let ready = checked(prior_stage.exact.checked_max(previous[at].exact))?;
                        let mut dependencies: Vec<_> = [prior_stage.task, previous[at].task]
                            .into_iter()
                            .flatten()
                            .collect();
                        dependencies.sort_unstable();
                        dependencies.dedup();
                        let duration = compute_duration(&stage.compute, self.spec, self.catalog)?;
                        let mut end = self.emit(
                            OperationKey::Compute(self.stage),
                            BulkOperation::Compute {
                                stage_index: self.stage,
                                duration,
                            },
                            &dependencies,
                            ready,
                        )?;
                        self.phase += 1;
                        if let Some(collective) = &stage.collective {
                            end = self.collective(collective, end)?;
                        }
                        if let Some(output) = &stage.output {
                            require(
                                at + 1 < stages.len(),
                                "workload",
                                "The last pipeline stage cannot have an output.",
                            )?;
                            let index = self.slot(&output.route_slot)?;
                            end = self.transfer(index, output.bytes, None, end)?;
                        } else {
                            require(
                                at + 1 == stages.len(),
                                "workload",
                                "Every non-final stage needs an output.",
                            )?;
                        }
                        previous[at] = end;
                        prior_stage = end;
                    }
                    if let Some(plan) = &mut self.plan {
                        plan.message_last_tasks
                            .push(prior_stage.task.expect("A pipeline stage emits compute."));
                    }
                }
            }
            _ => unreachable!("Workload kind was checked above."),
        }
        require(
            self.used_slots.len() == self.slots.len(),
            "pathSets",
            "A path set has unused bulk bindings.",
        )
    }
}

/// Full assembly validates the selected graph, workload and board first and
/// creates both private products from this exact selected spec and catalog.
pub(super) fn compile_bulk(
    spec: &PathSpec,
    catalog: &PhysicsCatalog,
    resources: &CompiledResources,
    geometry: &CompiledGeometrySet,
) -> Result<CompiledBulkSets, PathError> {
    spec.validate_shape()?;
    let hash = physics_catalog_hash(catalog)?;
    require(
        spec.physics.sha256.as_str() == hash && spec.physics.version.as_str() == catalog.version,
        "physics",
        "The selected physics catalog does not match.",
    )?;
    let (messages, release) = match &spec.workload {
        PathWorkload::Pipeline {
            microbatches,
            first_release_ps,
            ..
        } => (*microbatches as u16, *first_release_ps),
        PathWorkload::AllReduce { release_ps, .. }
        | PathWorkload::AllGather { release_ps, .. }
        | PathWorkload::ReduceScatter { release_ps, .. } => (1, *release_ps),
        _ => {
            return Err(PathError::at(
                "workload",
                "This compiler needs a collective or pipeline workload.",
            ));
        }
    };
    let mut result = CompiledBulkSets {
        plans: Vec::new(),
        counts: BulkCounts::default(),
    };
    let mut preflight = Vec::with_capacity(spec.path_sets.len());
    // First check all independent plans before allocating expanded tasks/edges.
    for build in [false, true] {
        for (set_index, set) in spec.path_sets.iter().enumerate() {
            let ids: BTreeSet<_> = set
                .bindings
                .iter()
                .map(|binding| &binding.route_id)
                .collect();
            let mut routes = Vec::with_capacity(ids.len());
            let mut indices = BTreeMap::new();
            for id in ids {
                let route = spec
                    .routes
                    .iter()
                    .find(|route| &route.id == id)
                    .ok_or_else(|| PathError::at("pathSets", "The bound route does not exist."))?;
                indices.insert(id, routes.len() as u16);
                routes.push(compile_route(route, spec, resources, geometry)?);
            }
            let slots: BTreeMap<_, _> = set
                .bindings
                .iter()
                .map(|binding| (binding.slot.clone(), indices[&binding.route_id]))
                .collect();
            require(
                slots.len() == set.bindings.len(),
                "pathSets",
                "A binding slot is repeated.",
            )?;
            let plan = if build {
                let count: BulkCounts = preflight[set_index];
                Some(BulkPlan {
                    path_set_index: set_index as u8,
                    path_set_id: set.id.clone(),
                    horizon_ps: spec.horizon_ps,
                    release_ps: release,
                    messages,
                    routes: Vec::new(),
                    operations: Vec::new(),
                    tasks: Vec::with_capacity(count.tasks as usize),
                    dependencies: Vec::with_capacity(count.edges as usize),
                    message_last_tasks: Vec::with_capacity(usize::from(messages)),
                    counts: count,
                })
            } else {
                None
            };
            let mut walk = Walk {
                spec,
                catalog,
                routes,
                slots,
                used_slots: BTreeSet::new(),
                counts: BulkCounts::default(),
                plan,
                operations: BTreeMap::new(),
                message: 0,
                stage: 0,
                phase: 0,
            };
            walk.run()?;
            if build {
                require(
                    walk.counts == preflight[set_index],
                    "workload",
                    "Expanded task counts changed after preflight.",
                )?;
                let mut plan = walk.plan.expect("The build pass has a plan.");
                plan.routes = walk.routes;
                result.plans.push(plan);
            } else {
                result.counts.tasks = result
                    .counts
                    .tasks
                    .checked_add(walk.counts.tasks)
                    .ok_or_else(|| PathError::at("workload", "Aggregate task count overflowed."))?;
                result.counts.edges = result
                    .counts
                    .edges
                    .checked_add(walk.counts.edges)
                    .ok_or_else(|| {
                        PathError::at("workload", "Aggregate dependency count overflowed.")
                    })?;
                preflight.push(walk.counts);
            }
        }
    }
    Ok(result)
}
