//! Grade a round C1 scenario: run each needed route variant (and training
//! collective) through the same checked executor, then combine the rounds.
use super::{
    header::Header,
    input::PreparedPathRun,
    loader::TrustedPathPack,
    scenario::{self, MessageRun, Periodic, RoundTotals, RunVariant, Timeline},
    training,
};
use crate::report::{CauseStep, LimitKind, LimitResult};
use cogore_content::{
    BoardSnapshot,
    path::{PathError, PathScenario, PathSpec, ScenarioRounds},
};
use serde::Deserialize;

fn error(message: impl Into<String>) -> PathError {
    PathError::at("scenario", message)
}

pub(super) type Executor<'a> =
    dyn Fn(&PreparedPathRun, Option<&str>) -> Result<Vec<u8>, PathError> + 'a;

/// Scenario metrics in report units (ms, seconds, GB, shares).
#[derive(Clone, Debug, Default)]
pub(super) struct ScenarioResult {
    pub p50_ms: f64,
    pub p99_ms: f64,
    pub completion_ms: f64,
    pub availability: f64,
    pub error_rate: f64,
    pub rpo_s: f64,
    pub rto_s: f64,
    pub ram_gb: f64,
    pub limits: Vec<LimitResult>,
    pub causes: Vec<CauseStep>,
}

#[derive(Deserialize)]
struct Reply {
    result: Summary,
}
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Summary {
    identity: Identity,
}
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Identity {
    input_hash: cogore_content::path::PhysicsHash,
    messages: Vec<Message>,
}
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Message {
    latency_ps: Option<cogore_content::Ps>,
    outcome: String,
}

fn messages(reply: &[u8], input: &PreparedPathRun) -> Result<Vec<MessageRun>, PathError> {
    if reply.len() > super::identity::MAX_OUTPUT_BYTES {
        return Err(error("The run result exceeds its byte limit."));
    }
    let reply: Reply =
        serde_json::from_slice(reply).map_err(|e| PathError::at("scenario", e.to_string()))?;
    if &reply.result.identity.input_hash != input.input_hash() {
        return Err(error("The run result belongs to another input."));
    }
    Ok(reply
        .result
        .identity
        .messages
        .iter()
        .map(|row| MessageRun {
            completed: row.outcome == "completed" && row.latency_ps.is_some(),
            latency_ps: row.latency_ps.map_or(0, |time| time.get()),
        })
        .collect())
}

/// How the grade prepares one variant of one board.
pub(super) struct Runs<'a> {
    pub pack: &'a TrustedPathPack,
    pub level_id: &'a str,
    pub choice: Option<&'a str>,
    /// Estimate, Order and Choose answers use the fixed puzzle board.
    pub puzzle: bool,
    pub execute: &'a Executor<'a>,
}
impl Runs<'_> {
    fn prepare(
        &self,
        request: &[u8],
        board: &BoardSnapshot,
        variant: &RunVariant,
    ) -> Result<PreparedPathRun, PathError> {
        match (self.choice, self.puzzle) {
            (Some(option), puzzle) => {
                self.pack
                    .prepare_choose_variant(self.level_id, option, request, variant, puzzle)
            }
            (None, true) => {
                self.pack
                    .prepare_puzzle_variant(self.level_id, request, board, Some(variant))
            }
            (None, false) => self.pack.prepare_variant(self.level_id, request, variant),
        }
    }
    fn run(
        &self,
        request: &[u8],
        board: &BoardSnapshot,
        variant: &RunVariant,
    ) -> Result<Vec<MessageRun>, PathError> {
        let input = self.prepare(request, board, variant)?;
        let reply = (self.execute)(&input, self.choice)?;
        messages(&reply, &input)
    }
}

/// One board of the run: from its start time, with its request bytes.
pub(super) struct BoardSegment {
    pub from_ps: u64,
    pub board: BoardSnapshot,
    pub request: Vec<u8>,
}

fn ms(value: u64) -> f64 {
    value as f64 / 1.0e9
}

fn limit(pass: bool, measured: f64, maximum: Option<f64>, key: &str) -> LimitResult {
    LimitResult {
        kind: LimitKind::BoardIntegrity,
        pass,
        measured: Some(measured),
        maximum,
        part_ids: vec![],
        text_key: key.into(),
    }
}
fn cause(metric: &str, value: f64, threshold: f64, key: &str) -> CauseStep {
    CauseStep {
        tick: 0,
        part_id: None,
        connection_id: None,
        metric: metric.into(),
        value,
        threshold,
        text_key: key.into(),
        params: Default::default(),
    }
}

/// Round D1: per-byte service of each resource and the resources of each
/// route, only for a training layout whose collective has more rings.
fn fabric(
    design: &super::compile_design::CompiledDesign,
    spec: &PathSpec,
) -> Result<training::Fabric, PathError> {
    use cogore_content::path::PathSegment;
    let grouped = spec
        .scenario
        .iter()
        .filter_map(|scenario| scenario.training.as_ref())
        .flat_map(|training| &training.layouts)
        .flat_map(|layout| {
            layout
                .data_collective
                .iter()
                .chain(&layout.tensor_collective)
        })
        .any(|collective| collective.groups.is_some());
    let mut out = training::Fabric::default();
    if !grouped {
        return Ok(out);
    }
    let resources = design.resources();
    for id in resources.resources.keys() {
        let Ok(transfer) = super::compile_resources::compile_transfer(
            resources,
            id,
            super::compile_resources::TransferFrame::Raw { bytes: 1 },
            None,
        ) else {
            continue;
        };
        out.per_byte_ps.insert(
            id.as_str().to_owned(),
            transfer.tail_ps.numerator() as f64 / transfer.tail_ps.denominator() as f64,
        );
    }
    let by_segment: std::collections::BTreeMap<_, _> = spec
        .segments
        .iter()
        .filter_map(|segment| match segment {
            PathSegment::Wire {
                id, resource_id, ..
            }
            | PathSegment::Bus {
                id, resource_id, ..
            } => Some((id, resource_id)),
            PathSegment::Delay { .. } => None,
        })
        .collect();
    for route in &spec.routes {
        out.route_resources.insert(
            route.id.clone(),
            route
                .segments
                .iter()
                .filter_map(|id| by_segment.get(id).map(|resource| (*resource).clone()))
                .collect(),
        );
    }
    Ok(out)
}

pub(super) fn evaluate(
    header: &Header,
    runs: &Runs<'_>,
    segments: &[BoardSegment],
) -> Result<ScenarioResult, PathError> {
    let run_end = scenario::ps(header.time.ticks as f64 * header.time.tick_seconds)?;
    if segments.is_empty() || segments[0].from_ps != 0 {
        return Err(error("The scenario needs its first board at time 0."));
    }
    let mut out = ScenarioResult::default();
    // The resolved design and Build settings of each board.
    let mut designs = Vec::with_capacity(segments.len());
    for segment in segments {
        let input = runs.prepare(&segment.request, &segment.board, &RunVariant::default())?;
        let context = runs.pack.context(runs.level_id)?;
        let bound = context.bind(&segment.board)?;
        let settings = bound.settings.clone();
        let build_backups = bound.backups.clone();
        // Round D1: the full spec keeps the slots of every training collective.
        let spec: PathSpec = input.design().scenario_spec().clone();
        let fabric = fabric(input.design(), &spec)?;
        designs.push((spec, settings, build_backups, fabric));
    }
    let scenario: PathScenario = designs[0]
        .0
        .scenario
        .clone()
        .ok_or_else(|| error("The level has no scenario."))?;
    // Round D1: the law blocks are checked only here (the run module keeps them as JSON).
    scenario.validate_laws(&designs[0].0)?;
    match &scenario.rounds {
        ScenarioRounds::Periodic { period_ps } => {
            let mut totals = RoundTotals::default();
            for (index, segment) in segments.iter().enumerate() {
                let to = segments
                    .get(index + 1)
                    .map_or(run_end, |next| next.from_ps.min(run_end));
                let (spec, settings, build_backups, _) = &designs[index];
                let backups = scenario::backups(spec, Some(build_backups));
                let timeline =
                    Timeline::new(&header.events, header.survive.as_ref(), &segment.board)?;
                let detect = settings
                    .detect_ps
                    .or(scenario.detect_ps)
                    .map_or(0, |ps| ps.get());
                scenario::periodic(
                    &Periodic {
                        spec,
                        backups: &backups,
                        timeline: &timeline,
                        detect_ps: detect,
                        period_ps: period_ps.get(),
                        deadline_ps: scenario.deadline_ps.map(|ps| ps.get()),
                        seed: header.seed,
                        from: segment.from_ps,
                        to,
                    },
                    &mut totals,
                    &mut |variant| runs.run(&segment.request, &segment.board, variant),
                )?;
            }
            if totals.messages == 0 {
                return Err(error("The scenario has no rounds."));
            }
            totals.latencies.sort_unstable();
            out.p50_ms = ms(scenario::quantile(&totals.latencies, 50));
            out.p99_ms = ms(scenario::quantile(&totals.latencies, 99));
            out.completion_ms = ms(totals.last_end_ps);
            out.availability = totals.on_time as f64 / totals.messages as f64;
            out.error_rate = totals.failed as f64 / totals.messages as f64;
            if let Some(survive) = &header.survive {
                let fraction = totals.good_rounds as f64 / totals.rounds.max(1) as f64;
                let pass = fraction >= survive.required_slo_fraction;
                out.limits
                    .push(limit(pass, fraction, None, "sim.limit.surviveSlo"));
                if !pass {
                    out.causes.push(cause(
                        "availability",
                        fraction,
                        survive.required_slo_fraction,
                        "sim.limit.surviveSlo",
                    ));
                }
            }
        }
        ScenarioRounds::BackToBack {} => {
            if segments.len() != 1 {
                return Err(error(
                    "A training scenario cannot change its board during the run.",
                ));
            }
            let segment = &segments[0];
            let (spec, settings, build_backups, fabric) = &designs[0];
            if let Some(lines) = &scenario.cache_line_law()? {
                // Round D1: the engine times a line hit and a line move.
                let messages =
                    runs.run(&segment.request, &segment.board, &RunVariant::default())?;
                let slots = scenario::message_slots(spec);
                let time = |slot: &cogore_content::path::PathId| -> Result<u64, PathError> {
                    slots
                        .iter()
                        .zip(&messages)
                        .find(|(row, _)| row.as_slice() == std::slice::from_ref(slot))
                        .filter(|(_, run)| run.completed)
                        .map(|(_, run)| run.latency_ps)
                        .ok_or_else(|| error("A cache-line slot has no completed message."))
                };
                let result = super::cache_line::run(
                    lines,
                    settings.layout.as_ref(),
                    time(&lines.hit_slot)?,
                    time(&lines.move_slot)?,
                )?;
                out.p50_ms = ms(super::cache_line::quantile(&result.latencies, 50));
                out.p99_ms = ms(super::cache_line::quantile(&result.latencies, 99));
                out.completion_ms = ms(result.end_ps);
                out.availability = 1.0;
                out.error_rate = 0.0;
                return Ok(out);
            }
            let training_spec = scenario
                .training
                .as_ref()
                .ok_or_else(|| error("A back-to-back scenario needs training."))?;
            let layout = training::layout(training_spec, settings)?;
            let mut checkpoint = training_spec.checkpoint.clone();
            if let Some(row) = &mut checkpoint {
                row.interval_steps = settings
                    .checkpoint_interval_steps
                    .unwrap_or(row.interval_steps);
                row.mode = settings.checkpoint_mode.unwrap_or(row.mode);
                row.write_bytes_per_second = settings
                    .write_bytes_per_second
                    .unwrap_or(row.write_bytes_per_second);
            }
            let backups = scenario::backups(spec, Some(build_backups));
            let timeline = Timeline::new(&header.events, header.survive.as_ref(), &segment.board)?;
            let detect = settings
                .detect_ps
                .or(scenario.detect_ps)
                .map_or(0, |ps| ps.get());
            let rates = training::gpu_rates(spec, training_spec, layout, runs.pack.physics())?;
            let result = training::run(
                &training::TrainingInput {
                    spec,
                    fabric,
                    training: training_spec,
                    layout,
                    checkpoint,
                    rates,
                    backups: &backups,
                    timeline: &timeline,
                    detect_ps: detect,
                    run_end_ps: run_end,
                },
                &mut |variant| runs.run(&segment.request, &segment.board, variant),
            )?;
            let mut steps = result.step_ps.clone();
            steps.sort_unstable();
            out.p50_ms = ms(scenario::quantile(&steps, 50));
            out.p99_ms = ms(scenario::quantile(&steps, 99));
            out.completion_ms = ms(result.end_ps);
            out.availability = if result.end_ps == 0 {
                0.0
            } else {
                result.productive_ps as f64 / result.end_ps as f64
            };
            out.error_rate = 0.0;
            out.rpo_s = result.lost_ps as f64 / scenario::PS_PER_SECOND;
            out.rto_s = result.downtime_ps as f64 / scenario::PS_PER_SECOND;
            out.ram_gb = result.memory_bytes / 1.0e9;
            let fits = result.memory_bytes <= result.hbm_bytes;
            out.limits.push(limit(
                fits,
                out.ram_gb,
                Some(result.hbm_bytes / 1.0e9),
                "sim.path.memoryFit",
            ));
            if !fits {
                out.causes.push(cause(
                    "ramGb",
                    out.ram_gb,
                    result.hbm_bytes / 1.0e9,
                    "sim.path.memoryFit",
                ));
            }
            out.limits.push(limit(
                result.complete,
                result.steps_done as f64,
                Some(result.steps_total as f64),
                "sim.path.trainingComplete",
            ));
            if !result.complete {
                out.causes.push(cause(
                    "completionTime",
                    result.steps_done as f64,
                    result.steps_total as f64,
                    "sim.path.trainingComplete",
                ));
            }
            if let Some(survive) = &header.survive {
                let pass = out.availability >= survive.required_slo_fraction;
                out.limits
                    .push(limit(pass, out.availability, None, "sim.limit.surviveSlo"));
                if !pass {
                    out.causes.push(cause(
                        "availability",
                        out.availability,
                        survive.required_slo_fraction,
                        "sim.limit.surviveSlo",
                    ));
                }
            }
        }
    }
    Ok(out)
}
