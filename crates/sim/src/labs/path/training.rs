//! GPU training laws (round C1). The fabric runs each collective; this module
//! adds memory fit, compute, pipeline bubble, overlap, checkpoints, stragglers,
//! failures and restarts. Values use IEEE f64 with only + - x / and rounding,
//! so every platform gets the same picoseconds.
use super::scenario::{
    CollectiveKind, DesignFaults, MessageRun, RunVariant, Timeline, choose_routes,
};
use cogore_content::{
    HardwareProfile, PhysicsCatalog,
    path::{
        CheckpointMode, CheckpointSpec, CollectiveLinks, NodeDevice, PathError, PathId, PathSpec,
        PathWorkload, PipelineSchedule, RingLinks, TrainingCollective, TrainingLayout,
        TrainingSpec,
    },
};
use std::collections::{BTreeMap, BTreeSet};

fn error(message: impl Into<String>) -> PathError {
    PathError::at("scenario.training", message)
}

/// The layout of a board: the knob layout, else the first authored layout.
pub(super) fn layout<'a>(
    training: &'a TrainingSpec,
    settings: &super::build_choice::Settings,
) -> Result<&'a TrainingLayout, PathError> {
    match &settings.layout {
        Some(id) => training
            .layouts
            .iter()
            .find(|layout| &layout.id == id)
            .ok_or_else(|| error("The knob layout does not exist.")),
        None => training
            .layouts
            .first()
            .ok_or_else(|| error("The training has no layout.")),
    }
}

/// The GPU profile rates of a layout: the smallest memory and peak rate.
pub(super) struct GpuRates {
    pub hbm_bytes: f64,
    pub ops_per_second: f64,
}

pub(super) fn gpu_rates(
    spec: &PathSpec,
    training: &TrainingSpec,
    layout: &TrainingLayout,
    physics: &PhysicsCatalog,
) -> Result<GpuRates, PathError> {
    let mut hbm = f64::INFINITY;
    let mut ops = f64::INFINITY;
    for id in &layout.gpus {
        let node = spec
            .nodes
            .iter()
            .find(|node| &node.id == id)
            .ok_or_else(|| error("A layout GPU is not in the design."))?;
        let NodeDevice::Gpu { profile_id } = &node.device else {
            return Err(error("A layout GPU must be a GPU node."));
        };
        let Some(HardwareProfile::Gpu {
            hbm_capacity_bytes,
            precisions,
            ..
        }) = physics
            .profiles
            .iter()
            .find(|profile| profile.id() == profile_id.as_str())
        else {
            return Err(error("The GPU profile does not exist."));
        };
        let rate = precisions
            .iter()
            .find(|row| row.precision == training.precision)
            .ok_or_else(|| error("The GPU has no rate for the training precision."))?;
        hbm = hbm.min(*hbm_capacity_bytes as f64);
        ops = ops.min(rate.operations_per_second as f64);
    }
    Ok(GpuRates {
        hbm_bytes: hbm,
        ops_per_second: ops,
    })
}

fn microbatches(training: &TrainingSpec, layout: &TrainingLayout) -> f64 {
    // Round D1: a microbatches control sets the count directly.
    if let Some(count) = training.microbatches {
        return count as f64;
    }
    let per_replica = training.tokens_per_step.get().div_ceil(layout.data);
    per_replica
        .div_ceil(training.microbatch_tokens.get())
        .max(1) as f64
}

/// Bytes per GPU: weights, gradients and optimizer state (sharded by tensor and
/// pipeline ranks, and by data ranks for the ZeRO stage) plus activations.
pub(super) fn memory_per_gpu(training: &TrainingSpec, layout: &TrainingLayout) -> f64 {
    let model_split = (layout.tensor * layout.pipeline) as f64;
    let data = layout.data as f64;
    let parameters = training.parameters.get() as f64;
    let shard = |bytes: u64, stage: u64| {
        parameters * bytes as f64 / model_split / if layout.zero >= stage { data } else { 1.0 }
    };
    let states = shard(training.weight_bytes_per_parameter, 3)
        + shard(training.gradient_bytes_per_parameter, 2)
        + shard(training.optimizer_bytes_per_parameter, 1);
    let in_flight = match training.schedule {
        // Round D1: fill and drain keeps every micro-batch of the step.
        Some(PipelineSchedule::FillDrain) => microbatches(training, layout),
        Some(PipelineSchedule::OneFOneB) | None => {
            (layout.pipeline as f64).min(microbatches(training, layout))
        }
    };
    let activations = training.activation_bytes_per_token.get() as f64 / model_split
        * training.microbatch_tokens.get() as f64
        * in_flight;
    states + activations
}

/// Compute picoseconds of one step on healthy GPUs, with the pipeline bubble.
pub(super) fn compute_ps(training: &TrainingSpec, layout: &TrainingLayout, ops: f64) -> f64 {
    let gpus = (layout.tensor * layout.pipeline * layout.data) as f64;
    let work = training.flops_per_parameter_token as f64
        * training.parameters.get() as f64
        * training.step_tokens(layout) as f64;
    let rate = gpus * ops * training.efficiency_ppm as f64 / 1.0e6;
    let m = microbatches(training, layout);
    let bubble = (m + layout.pipeline as f64 - 1.0) / m;
    work / rate * bubble * 1.0e12
}

fn collective_of<'a>(
    training: &TrainingSpec,
    layout: &'a TrainingLayout,
    kind: CollectiveKind,
) -> Result<(&'a TrainingCollective, u128), PathError> {
    let (collective, bytes) = match kind {
        CollectiveKind::Data => (layout.data_collective.as_ref(), training.data_bytes(layout)),
        CollectiveKind::Tensor => (
            layout.tensor_collective.as_ref(),
            training.tensor_bytes(layout),
        ),
        CollectiveKind::Pipeline => (None, 0),
    };
    let collective = collective.ok_or_else(|| error("The layout has no such collective."))?;
    Ok((collective, bytes))
}

/// The collective workload that replaces the source workload for one run.
/// Round D1: `group` runs one more ring of the collective instead of its main one.
pub(super) fn collective_workload(
    training: &TrainingSpec,
    layout: &TrainingLayout,
    kind: CollectiveKind,
    group: Option<u16>,
) -> Result<PathWorkload, PathError> {
    let (collective, bytes) = collective_of(training, layout, kind)?;
    let tensor_bytes =
        u64::try_from(bytes.max(1)).map_err(|_| error("The collective bytes overflow."))?;
    let (participants, links) = match group {
        None => (collective.participants.clone(), collective.links.clone()),
        Some(index) => {
            let (participants, ring) = collective
                .group_rings()?
                .into_iter()
                .nth(usize::from(index))
                .ok_or_else(|| error("The collective has no such group."))?;
            (participants, CollectiveLinks::Ring(ring))
        }
    };
    Ok(PathWorkload::AllReduce {
        collective: cogore_content::path::AllReduceSpec {
            participants,
            tensor_bytes,
            links,
        },
        release_ps: cogore_content::Ps::new(0),
    })
}

/// Round D1: service time per byte of each fabric resource and the resources
/// of each route. The shared-link wait of concurrent rings uses them.
#[derive(Clone, Debug, Default)]
pub(super) struct Fabric {
    /// Per-byte service by resource ID.
    pub per_byte_ps: BTreeMap<String, f64>,
    pub route_resources: BTreeMap<PathId, Vec<PathId>>,
}

/// Round D1: extra picoseconds of each ring when all rings of a collective
/// run at the same time. In each ring phase every edge moves one chunk; a link
/// that carries k edges of all rings serves each at 1/k of its rate. The ring
/// waits for its slowest edge: (max load x per-byte) instead of (max per-byte).
fn shared_link_wait(
    rings: &[&RingLinks],
    chunk_bytes: f64,
    chosen: &BTreeMap<PathId, PathId>,
    fabric: &Fabric,
) -> Result<Vec<f64>, PathError> {
    let resources = |slot: &PathId| -> Result<&Vec<PathId>, PathError> {
        let route = chosen
            .get(slot)
            .ok_or_else(|| error("A group slot is not bound."))?;
        fabric
            .route_resources
            .get(route)
            .ok_or_else(|| error("A group route is missing."))
    };
    let mut load: BTreeMap<String, f64> = BTreeMap::new();
    for ring in rings {
        for edge in &ring.edges {
            for resource in resources(&edge.route_slot)? {
                *load.entry(resource.as_str().to_owned()).or_insert(0.0) += 1.0;
            }
        }
    }
    let mut out = Vec::with_capacity(rings.len());
    for ring in rings {
        let mut alone = 0.0_f64;
        let mut shared = 0.0_f64;
        for edge in &ring.edges {
            for resource in resources(&edge.route_slot)? {
                let per_byte = *fabric
                    .per_byte_ps
                    .get(resource.as_str())
                    .ok_or_else(|| error("A group resource has no rate."))?;
                alone = alone.max(per_byte);
                shared = shared.max(per_byte * load[resource.as_str()]);
            }
        }
        let phases = 2.0 * (ring.order.len() as f64 - 1.0);
        out.push(phases * chunk_bytes * (shared - alone));
    }
    Ok(out)
}

/// Round D1: the stage output slots of a pipeline source workload.
fn pipeline_slots(spec: &PathSpec) -> Vec<PathId> {
    match &spec.workload {
        PathWorkload::Pipeline { stages, .. } => stages
            .iter()
            .filter_map(|stage| stage.output.as_ref().map(|out| out.route_slot.clone()))
            .collect(),
        _ => Vec::new(),
    }
}

pub(super) struct TrainingInput<'a> {
    pub spec: &'a PathSpec,
    /// Round D1: link rates for the shared-link wait of concurrent rings.
    pub fabric: &'a Fabric,
    pub training: &'a TrainingSpec,
    pub layout: &'a TrainingLayout,
    pub checkpoint: Option<CheckpointSpec>,
    pub rates: GpuRates,
    pub backups: &'a BTreeMap<PathId, Vec<PathId>>,
    pub timeline: &'a Timeline,
    pub detect_ps: u64,
    pub run_end_ps: u64,
}

#[derive(Clone, Debug, Default)]
pub(super) struct TrainingOutcome {
    pub memory_bytes: f64,
    pub hbm_bytes: f64,
    pub steps_done: u64,
    pub complete: bool,
    pub end_ps: u64,
    pub productive_ps: u64,
    pub step_ps: Vec<u64>,
    pub lost_ps: u64,
    pub downtime_ps: u64,
    pub crashes: u64,
    /// Steps of the job (round D1: fewer with a microbatches setting).
    pub steps_total: u64,
}

fn next_after(times: &[u64], time: u64) -> Option<u64> {
    times.iter().copied().find(|at| *at > time)
}

pub(super) fn run(
    input: &TrainingInput<'_>,
    execute: &mut dyn FnMut(&RunVariant) -> Result<Vec<MessageRun>, PathError>,
) -> Result<TrainingOutcome, PathError> {
    let training = input.training;
    let layout = input.layout;
    let design = DesignFaults::new(input.spec);
    let total_steps = training.job_steps(layout);
    let mut out = TrainingOutcome {
        memory_bytes: memory_per_gpu(training, layout),
        hbm_bytes: input.rates.hbm_bytes,
        steps_total: total_steps,
        ..Default::default()
    };
    // Round D1: a pipeline source runs on the engine: one step of compute,
    // stage transfers and the bubble.
    let pipelined = matches!(input.spec.workload, PathWorkload::Pipeline { .. });
    let compute = compute_ps(training, layout, input.rates.ops_per_second);
    let overlap = training.overlap_ppm as f64 / 1.0e6;
    let part_of = |node: &PathId| -> Option<String> {
        input
            .spec
            .nodes
            .iter()
            .find(|row| &row.id == node)
            .and_then(|row| row.board_part_id.as_ref())
            .map(|id| id.as_str().to_owned())
    };
    let mut active: BTreeSet<String> = layout.gpus.iter().filter_map(part_of).collect();
    // GPUs that a spare replaced: the job no longer uses their links.
    let mut retired: BTreeSet<String> = BTreeSet::new();
    let mut spares: Vec<String> = layout.spares.iter().flatten().filter_map(part_of).collect();
    let needed: BTreeSet<PathId> = layout
        .slots()
        .into_iter()
        .filter_map(|slot| PathId::new(slot).ok())
        .chain(pipeline_slots(input.spec))
        .collect();
    let kinds: Vec<CollectiveKind> = [
        layout
            .data_collective
            .as_ref()
            .map(|_| CollectiveKind::Data),
        layout
            .tensor_collective
            .as_ref()
            .map(|_| CollectiveKind::Tensor),
    ]
    .into_iter()
    .flatten()
    .collect();
    let actual_changes = input.timeline.changes(0);
    let known_changes = input.timeline.changes(input.detect_ps);
    let mut memo: Option<RouteMemo> = None;
    // Collective times by kind; `Pipeline` is the pipeline source run (round D1).
    let mut cache: BTreeMap<String, BTreeMap<CollectiveKind, u64>> = BTreeMap::new();
    let checkpoint = input.checkpoint.as_ref();
    let checkpoint_bytes = checkpoint
        .map(|row| training.parameters.get() as f64 * row.bytes_per_parameter as f64)
        .unwrap_or(0.0);
    let gpus = (layout.tensor * layout.pipeline * layout.data) as f64;
    let mut t: u64 = 0;
    let mut step: u64 = 0;
    let mut durable_step: u64 = 0;
    let mut durable_time: u64 = 0;
    let mut pending: Vec<(u64, u64, u64)> = Vec::new();
    let mut upload_free_at: u64 = 0;
    let mut crash_at: Option<u64> = None;
    let mut iterations: u64 = 0;
    let to_ps = |value: f64| -> u64 { value.round().max(0.0) as u64 };
    while step < total_steps {
        iterations += 1;
        if iterations > 4 * total_steps + 100_000 || t >= input.run_end_ps {
            break;
        }
        // Async uploads that finished are now the restore point.
        pending.retain(|(end, done_step, done_time)| {
            if *end <= t {
                durable_step = *done_step;
                durable_time = *done_time;
                false
            } else {
                true
            }
        });
        let mut actual = input.timeline.state(t, 0);
        let mut known = input.timeline.state(t, input.detect_ps);
        actual.parts.retain(|id| !retired.contains(id));
        known.parts.retain(|id| !retired.contains(id));
        // A failed job GPU stops the job. A spare takes its place after a restart.
        let failed: Vec<String> = active
            .iter()
            .filter(|id| actual.parts.contains(*id))
            .cloned()
            .collect();
        if !failed.is_empty() {
            if crash_at.is_none() {
                crash(
                    &mut out,
                    &mut CrashState {
                        t: &mut t,
                        step: &mut step,
                        durable_step: &mut durable_step,
                        durable_time: &mut durable_time,
                        pending: &mut pending,
                        crash_at: &mut crash_at,
                        restart_ps: training.restart_ps.get(),
                    },
                );
                continue;
            }
            let mut blocked = BTreeSet::new();
            for id in failed {
                if let Some(at) = spares
                    .iter()
                    .position(|spare| !actual.parts.contains(spare))
                {
                    active.remove(&id);
                    active.insert(spares.remove(at));
                    retired.insert(id);
                } else {
                    blocked.insert(id);
                }
            }
            if !blocked.is_empty() {
                // The job restarts when the hardware is back.
                match input.timeline.parts_up_after(&blocked, t) {
                    Some(up) => t = up.max(t + 1).saturating_add(training.restart_ps.get()),
                    None => break,
                }
            }
            continue;
        }
        // The fault states change only at event times: reuse the last route
        // choice and its checks while both states stay the same.
        if memo
            .as_ref()
            .is_none_or(|row| row.actual != actual || row.known != known)
        {
            let (moved, chosen) = choose_routes(&design, input.backups, &known);
            let route_down = needed.iter().any(|slot| {
                chosen
                    .get(slot)
                    .is_some_and(|route| design.route(route, &actual).down)
            });
            let known_down = route_down
                && needed.iter().any(|slot| {
                    chosen
                        .get(slot)
                        .is_some_and(|route| design.route(route, &known).down)
                });
            memo = Some(RouteMemo {
                actual: actual.clone(),
                known: known.clone(),
                moved,
                chosen,
                route_down,
                known_down,
            });
        }
        let row = memo.as_ref().expect("The route memo is set above.");
        let (moved, chosen) = (row.moved.clone(), &row.chosen);
        let (route_down, known_down) = (row.route_down, row.known_down);
        if route_down {
            if !known_down {
                // The step waits until the detector sees the fault.
                match next_after(&known_changes, t) {
                    Some(next) => t = next,
                    None => break,
                }
                continue;
            }
            if crash_at.is_none() {
                crash(
                    &mut out,
                    &mut CrashState {
                        t: &mut t,
                        step: &mut step,
                        durable_step: &mut durable_step,
                        durable_time: &mut durable_time,
                        pending: &mut pending,
                        crash_at: &mut crash_at,
                        restart_ps: training.restart_ps.get(),
                    },
                );
                continue;
            }
            match next_after(&actual_changes, t) {
                Some(next) => t = next.max(t),
                None => break,
            }
            continue;
        }
        if let Some(at) = crash_at.take() {
            out.downtime_ps = out.downtime_ps.max(t - at);
        }
        let variant_key = serde_json::to_string(&moved).unwrap_or_default();
        if !cache.contains_key(&variant_key) {
            let mut times = BTreeMap::new();
            for kind in &kinds {
                let collective_time =
                    |group: Option<u16>,
                     execute: &mut dyn FnMut(&RunVariant) -> Result<Vec<MessageRun>, PathError>|
                     -> Result<f64, PathError> {
                        let runs = execute(&RunVariant {
                            routes: moved.clone(),
                            collective: Some(*kind),
                            group,
                        })?;
                        let run = runs
                            .first()
                            .filter(|run| run.completed)
                            .ok_or_else(|| error("A training collective did not complete."))?;
                        Ok(run.latency_ps as f64)
                    };
                let mut time = collective_time(None, execute)?;
                let (collective, bytes) = collective_of(training, layout, *kind)?;
                let groups = collective.group_rings()?;
                if let (false, CollectiveLinks::Ring(main)) = (groups.is_empty(), &collective.links)
                {
                    // Round D1: every ring runs; shared links slow all of them.
                    let rings: Vec<&RingLinks> = std::iter::once(main)
                        .chain(groups.iter().map(|(_, links)| links))
                        .collect();
                    let chunk = bytes.max(1) as f64 / main.order.len() as f64;
                    let waits = shared_link_wait(&rings, chunk, chosen, input.fabric)?;
                    time += waits[0];
                    for index in 0..groups.len() {
                        let alone = collective_time(Some(index as u16), execute)?;
                        time = time.max(alone + waits[index + 1]);
                    }
                }
                times.insert(*kind, to_ps(time));
            }
            if pipelined {
                let runs = execute(&RunVariant {
                    routes: moved.clone(),
                    collective: None,
                    group: None,
                })?;
                if runs.is_empty() || runs.iter().any(|run| !run.completed) {
                    return Err(error("A training pipeline did not complete."));
                }
                let end = runs.iter().map(|run| run.latency_ps).max().unwrap_or(0);
                times.insert(CollectiveKind::Pipeline, end);
            }
            cache.insert(variant_key.clone(), times);
        }
        let times = &cache[&variant_key];
        let slow = active
            .iter()
            .filter_map(|id| actual.slow.get(id))
            .fold(1.0_f64, |a, b| a.max(*b));
        let data = times.get(&CollectiveKind::Data).copied().unwrap_or(0) as f64;
        let tensor = times.get(&CollectiveKind::Tensor).copied().unwrap_or(0) as f64;
        let work = times
            .get(&CollectiveKind::Pipeline)
            .map_or(compute, |time| *time as f64);
        let step_ps = to_ps(work * slow + tensor + (1.0 - overlap) * data).max(1);
        if let Some(at) = input
            .timeline
            .next_part_failure(&active, t, t.saturating_add(step_ps))
        {
            t = at;
            crash(
                &mut out,
                &mut CrashState {
                    t: &mut t,
                    step: &mut step,
                    durable_step: &mut durable_step,
                    durable_time: &mut durable_time,
                    pending: &mut pending,
                    crash_at: &mut crash_at,
                    restart_ps: training.restart_ps.get(),
                },
            );
            continue;
        }
        t = t.saturating_add(step_ps);
        step += 1;
        out.productive_ps += step_ps;
        out.step_ps.push(step_ps);
        let Some(checkpoint) = checkpoint else {
            continue;
        };
        if !step.is_multiple_of(checkpoint.interval_steps) || step >= total_steps {
            continue;
        }
        let done_time = t;
        let upload = to_ps(checkpoint_bytes / checkpoint.write_bytes_per_second as f64 * 1.0e12);
        let stall = match checkpoint.mode {
            CheckpointMode::Sync => upload,
            CheckpointMode::Async => {
                upload_free_at.saturating_sub(t)
                    + to_ps(
                        checkpoint_bytes / gpus / checkpoint.snapshot_bytes_per_second as f64
                            * 1.0e12,
                    )
            }
        };
        if let Some(at) = input
            .timeline
            .next_part_failure(&active, t, t.saturating_add(stall))
        {
            t = at;
            crash(
                &mut out,
                &mut CrashState {
                    t: &mut t,
                    step: &mut step,
                    durable_step: &mut durable_step,
                    durable_time: &mut durable_time,
                    pending: &mut pending,
                    crash_at: &mut crash_at,
                    restart_ps: training.restart_ps.get(),
                },
            );
            continue;
        }
        t = t.saturating_add(stall);
        match checkpoint.mode {
            CheckpointMode::Sync => {
                durable_step = step;
                durable_time = done_time;
            }
            CheckpointMode::Async => {
                upload_free_at = t.saturating_add(upload);
                pending.push((upload_free_at, step, done_time));
            }
        }
    }
    out.steps_done = step;
    out.complete = step >= total_steps && t <= input.run_end_ps;
    out.end_ps = if out.complete { t } else { input.run_end_ps };
    Ok(out)
}

/// The route choice for one pair of fault states.
struct RouteMemo {
    actual: super::scenario::FaultState,
    known: super::scenario::FaultState,
    moved: Vec<cogore_content::path::RouteBinding>,
    chosen: BTreeMap<PathId, PathId>,
    route_down: bool,
    known_down: bool,
}

struct CrashState<'a> {
    t: &'a mut u64,
    step: &'a mut u64,
    durable_step: &'a mut u64,
    durable_time: &'a mut u64,
    pending: &'a mut Vec<(u64, u64, u64)>,
    crash_at: &'a mut Option<u64>,
    restart_ps: u64,
}

/// The job stops at `t`: it loses the steps after its restore point and restarts.
fn crash(out: &mut TrainingOutcome, state: &mut CrashState<'_>) {
    let at = *state.t;
    for (end, done_step, done_time) in state.pending.iter() {
        if *end <= at && *done_step > *state.durable_step {
            *state.durable_step = *done_step;
            *state.durable_time = *done_time;
        }
    }
    out.crashes += 1;
    out.lost_ps = out.lost_ps.max(at.saturating_sub(*state.durable_time));
    // Productive time of the lost steps leaves the total.
    let lost_steps = state.step.saturating_sub(*state.durable_step);
    let lost_time: u64 = out.step_ps.iter().rev().take(lost_steps as usize).sum();
    out.productive_ps = out.productive_ps.saturating_sub(lost_time);
    *state.step = *state.durable_step;
    state.pending.clear();
    *state.crash_at = Some(at);
    *state.t = at.saturating_add(state.restart_ps);
}
