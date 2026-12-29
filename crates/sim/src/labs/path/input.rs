//! Private checked input. This factory does not grant immutable pack provenance.
#[cfg(test)]
use super::compile_design::compile_abstract_design;
use super::header::{Header as LevelSpec, LevelInput as SimInput};
use super::{
    bind_board::TrustedPathLevel,
    build_choice::{BuildChoices, Settings},
    compile_design::{CompiledDesign, compile_fixed_board_design, compile_fixed_board_design_with},
    identity::{self, Domain},
    part_map::{FixedBoardPolicy, ValidatedPathPartMap},
    scenario::RunVariant,
};
use crate::{SIM_VERSION, SimOptions, VisualBudget};
#[cfg(test)]
use cogore_content::PhysicsCatalog;
use cogore_content::path::{PhysicsBinding, PhysicsHash, PhysicsVersion};
use cogore_content::{
    BoardSnapshot, LevelType, ParValues,
    path::{Count64, MAX_PATH_INPUT_BYTES, PathError, PathId, PathSelection, PathSpec},
};
use serde::{Serialize, Serializer, ser::SerializeMap};
use std::sync::Arc;

#[cfg(test)]
#[allow(dead_code, reason = "Used by external Path source tests.")]
const EMPTY_SELECTION: &[u8] = br#"{"controls":[]}"#;

fn check(valid: bool, at: &str, message: &str) -> Result<(), PathError> {
    if valid {
        Ok(())
    } else {
        Err(PathError::at(at, message))
    }
}

/// Only a trusted loader can supply the checked map and fixed board policy.
/// Pack and module provenance remains a separate requirement before public use.
#[derive(Debug)]
pub(super) struct TrustedPathRunContext {
    level: LevelSpec,
    par: Option<ParValues>,
    fixed: TrustedPathLevel,
    /// Round C1 Build choices: the full authored source, policy and choices.
    build: Option<Box<BuildContext>>,
}
#[derive(Debug)]
struct BuildContext {
    source: PathSpec,
    policy: FixedBoardPolicy,
    choices: BuildChoices,
    map: ValidatedPathPartMap,
}
/// One board after the Build reduction (or the plain fixed level).
pub(super) struct BoundLevel<'a> {
    pub fixed: std::borrow::Cow<'a, TrustedPathLevel>,
    pub board: std::borrow::Cow<'a, BoardSnapshot>,
    pub settings: Settings,
    pub backups:
        std::collections::BTreeMap<cogore_content::path::PathId, Vec<cogore_content::path::PathId>>,
}
impl TrustedPathRunContext {
    /// The fixed level for one player board. A Build choice level reduces the
    /// board first; every other level uses its checked fixed level.
    pub(super) fn bind<'a>(
        &'a self,
        board: &'a BoardSnapshot,
    ) -> Result<BoundLevel<'a>, PathError> {
        let Some(build) = &self.build else {
            return Ok(BoundLevel {
                fixed: std::borrow::Cow::Borrowed(&self.fixed),
                board: std::borrow::Cow::Borrowed(board),
                settings: Settings::default(),
                backups: Default::default(),
            });
        };
        let reduced = build.choices.reduce(&build.source, &build.policy, board)?;
        let fixed = TrustedPathLevel::new(&reduced.source, &reduced.policy, build.map.clone())?;
        Ok(BoundLevel {
            fixed: std::borrow::Cow::Owned(fixed),
            board: std::borrow::Cow::Owned(reduced.board),
            settings: reduced.settings,
            backups: reduced.backups,
        })
    }
    pub(super) fn puzzle_selection(
        &self,
        board: &BoardSnapshot,
    ) -> Result<PathSelection, PathError> {
        let bound = self.bind(board)?;
        super::bind_board::puzzle_selection(&bound.fixed, &bound.board)
    }
    #[allow(dead_code)]
    pub fn altitude_property_key(&self, part_type: &str) -> Result<Option<&str>, PathError> {
        self.fixed.altitude_property_key(part_type)
    }
    pub fn from_checked_content(
        raw_level_header: &[u8],
        raw_path_source: &[u8],
        trusted_par: Option<ParValues>,
        policy: &FixedBoardPolicy,
        map: ValidatedPathPartMap,
    ) -> Result<Self, PathError> {
        Self::from_checked_build(
            raw_level_header,
            raw_path_source,
            trusted_par,
            policy,
            map,
            None,
        )
    }
    /// The same checks with optional round C1 Build choices from the policy.
    pub fn from_checked_build(
        raw_level_header: &[u8],
        raw_path_source: &[u8],
        trusted_par: Option<ParValues>,
        policy: &FixedBoardPolicy,
        map: ValidatedPathPartMap,
        build: Option<&BuildChoices>,
    ) -> Result<Self, PathError> {
        check(
            raw_level_header.len() <= MAX_PATH_INPUT_BYTES,
            "level",
            "The trusted level header exceeds 2 MiB.",
        )?;
        let level = super::header::path_level(raw_level_header)?;
        let source = PathSpec::parse_json(raw_path_source)?;
        check(
            level.sim_version == SIM_VERSION,
            "level.simVersion",
            "The level simulation version does not match.",
        )?;
        // Events and waves belong to a round C1 scenario only.
        let scenario = source.scenario.is_some();
        let supported = |event: &cogore_content::Event| {
            matches!(
                event,
                cogore_content::Event::Cut { .. }
                    | cogore_content::Event::Heal { .. }
                    | cogore_content::Event::Fail { .. }
                    | cogore_content::Event::Recover { .. }
                    | cogore_content::Event::Loss { .. }
                    | cogore_content::Event::Slow { .. }
            )
        };
        check(
            level.events.iter().all(supported)
                && level
                    .survive
                    .iter()
                    .flat_map(|survive| survive.waves.iter().flat_map(|wave| &wave.events))
                    .all(supported),
            "level.events",
            "Path scenarios support cut, heal, fail, recover, loss and slow events.",
        )?;
        check(
            level.lab.is_none()
                && (scenario || (level.events.is_empty() && level.survive.is_none()))
                && level.tune_controls.is_none()
                && level.replication_timing.is_empty()
                && level.isolation_rules.is_empty()
                && level.region_rtt.is_empty()
                && (matches!(
                    level.level_type,
                    LevelType::Build
                        | LevelType::Fix
                        | LevelType::Tune
                        | LevelType::Estimate
                        | LevelType::Order
                        | LevelType::Choose
                ) || (scenario && level.level_type == LevelType::Survive)),
            "level",
            "The Path header contains an unsupported lab, control, event, or puzzle.",
        )?;
        if level.level_type != LevelType::Fix {
            super::answer::validate_structure(&level)?;
        }
        check(
            level.given == policy.baseline
                && level.price_table == policy.baseline.price_table
                && level.given.catalog_version == map.parts().version,
            "level.given",
            "The level must use the exact canonical policy baseline and versions.",
        )?;
        if let Some(par) = &trusted_par {
            check(
                par.cost_usd_month.is_finite()
                    && par.cost_usd_month >= 0.0
                    && par.p99_ms.is_finite()
                    && par.p99_ms >= 0.0,
                "par",
                "Trusted reference metrics must be finite and nonnegative.",
            )?;
        }
        if let Some(build) = build {
            check(
                level.level_type != LevelType::Choose,
                "build",
                "Build choices do not apply to a Choose level.",
            )?;
            build.validate(&source, policy)?;
            let reduced = build.reduce(&source, policy, &level.given)?;
            let fixed = TrustedPathLevel::new(&reduced.source, &reduced.policy, map.clone())?;
            compile_fixed_board_design(&fixed, &reduced.board, &PathSelection::default())?;
            return Ok(Self {
                level,
                par: trusted_par,
                fixed,
                build: Some(Box::new(BuildContext {
                    source,
                    policy: policy.clone(),
                    choices: build.clone(),
                    map,
                })),
            });
        }
        let fixed = TrustedPathLevel::new(&source, policy, map)?;
        // A context is issued only after all static compiler stages pass.
        compile_fixed_board_design(&fixed, &level.given, &PathSelection::default())?;
        Ok(Self {
            level,
            par: trusted_par,
            fixed,
            build: None,
        })
    }
}

/// The player cannot replace level metadata, par, policy, physics, or the lab.
pub(super) struct LevelRunRequest<'a> {
    pub board: &'a BoardSnapshot,
    pub seed: Option<Count64>,
    pub options: SimOptions,
}

#[derive(Clone, Copy)]
pub(super) enum PreparationTarget<'a> {
    FullRun,
    OpenSet(&'a PathId),
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
struct ExecutionScope {
    kind: ScopeKind,
    path_set_id: PathId,
}
#[derive(Debug, Serialize)]
enum ScopeKind {
    #[serde(rename = "pathSet")]
    PathSet,
}

#[derive(Debug)]
enum PreparedSource {
    Level(Box<SimInput>),
    #[cfg(test)]
    #[allow(dead_code, reason = "Used by external Path source tests.")]
    Sandbox {
        seed: Count64,
    },
}

/// All products are built together. There is no state restore or from-parts path.
#[derive(Debug)]
pub(super) struct PreparedPathRun {
    _source: PreparedSource,
    design: Arc<CompiledDesign>,
    execution: ExecutionScope,
    set_index: usize,
    _canonical_input: Box<[u8]>,
    input_hash: PhysicsHash,
    variant: Option<RunVariant>,
}
impl PreparedPathRun {
    /// The round C1 scenario run that this input executes, if any.
    pub(super) fn variant(&self) -> Option<&RunVariant> {
        self.variant.as_ref()
    }
    pub(super) fn level_input(&self) -> Result<&SimInput, PathError> {
        match &self._source {
            PreparedSource::Level(input) => Ok(input),
            #[cfg(test)]
            PreparedSource::Sandbox { .. } => {
                Err(PathError::at("grade", "A grade needs a checked level."))
            }
        }
    }
    pub fn design(&self) -> &Arc<CompiledDesign> {
        &self.design
    }
    pub fn set_index(&self) -> usize {
        self.set_index
    }
    pub fn path_set_id(&self) -> &PathId {
        &self.execution.path_set_id
    }
    #[cfg(test)]
    #[allow(dead_code, reason = "Used by external Path source tests.")]
    pub fn canonical_input(&self) -> &[u8] {
        &self._canonical_input
    }
    /// Compare only sealed, fully validated input. The canonical bytes bind the
    /// source, seed, options, events, board, selection, and execution path set.
    #[cfg_attr(
        test,
        allow(dead_code, reason = "Some source tests use only owned snapshots.")
    )]
    pub fn same_execution(&self, other: &Self) -> bool {
        self.input_hash == other.input_hash
            && self._canonical_input == other._canonical_input
            && self.execution.path_set_id == other.execution.path_set_id
            && self.set_index == other.set_index
    }
    pub fn input_hash(&self) -> &PhysicsHash {
        &self.input_hash
    }
    #[cfg(test)]
    #[allow(dead_code, reason = "Used by external Path source tests.")]
    pub fn is_level(&self) -> bool {
        matches!(self._source, PreparedSource::Level(_))
    }
}

/// This raw scalar helper retains the full canonical decimal u64 string law.
pub(super) fn parse_seed(input: &[u8]) -> Result<Count64, PathError> {
    check(
        input.len() <= 22,
        "seed",
        "The seed exceeds its byte limit.",
    )?;
    serde_json::from_slice(input).map_err(|error| PathError::at("seed", error.to_string()))
}

fn options(mut options: SimOptions) -> Result<SimOptions, PathError> {
    check(
        !options.sandbox && !options.stop_on_fail,
        "options",
        "Level Path runs do not support sandbox or stop-on-failure options.",
    )?;
    check(
        (1..=256).contains(&options.samples_per_class) && options.hint_tier <= 3,
        "options",
        "Samples and hint tier must stay within their existing bounds.",
    )?;
    // The same two display fields are normalized in the current native hash.
    options.visual = false;
    options.visual_budget = VisualBudget::default();
    Ok(options)
}

#[allow(dead_code, reason = "Older Path source tests prepare plain levels.")]
pub(super) fn prepare_level(
    trusted: &TrustedPathRunContext,
    request: LevelRunRequest<'_>,
    raw_selection: &[u8],
    target: PreparationTarget<'_>,
) -> Result<PreparedPathRun, PathError> {
    prepare_level_variant(trusted, request, raw_selection, target, None)
}

/// A scenario run changes only the slot routes and the training collective.
/// Each choice must be a permitted backup or a layout collective.
fn apply_variant(
    spec: &mut PathSpec,
    variant: &RunVariant,
    build_backups: &std::collections::BTreeMap<
        cogore_content::path::PathId,
        Vec<cogore_content::path::PathId>,
    >,
    settings: &Settings,
) -> Result<(), PathError> {
    let scenario = spec
        .scenario
        .clone()
        .ok_or_else(|| PathError::at("variant", "Only a scenario level has runs."))?;
    let backups = super::scenario::backups(spec, Some(build_backups));
    for row in &variant.routes {
        let binding = spec
            .path_sets
            .first_mut()
            .and_then(|set| {
                set.bindings
                    .iter_mut()
                    .find(|binding| binding.slot == row.slot)
            })
            .ok_or_else(|| PathError::at("variant.routes", "The slot is not bound."))?;
        check(
            binding.route_id == row.route_id
                || backups
                    .get(&row.slot)
                    .is_some_and(|list| list.contains(&row.route_id)),
            "variant.routes",
            "The route is not a permitted backup.",
        )?;
        binding.route_id = row.route_id.clone();
    }
    if let Some(kind) = variant.collective {
        let training = scenario
            .training
            .as_ref()
            .ok_or_else(|| PathError::at("variant.collective", "The level has no training."))?;
        let layout = super::training::layout(training, settings)?;
        spec.workload =
            super::training::collective_workload(training, layout, kind, variant.group)?;
    } else {
        check(
            variant.group.is_none(),
            "variant.group",
            "A group needs a training collective.",
        )?;
    }
    Ok(())
}

pub(super) fn prepare_level_variant(
    trusted: &TrustedPathRunContext,
    request: LevelRunRequest<'_>,
    raw_selection: &[u8],
    target: PreparationTarget<'_>,
    variant: Option<&RunVariant>,
) -> Result<PreparedPathRun, PathError> {
    prepare_level_checked(trusted, request, raw_selection, target, variant, Vec::new())
}

/// Survive checkpoints: in time order, before the end and in a build window.
fn check_checkpoints(
    trusted: &TrustedPathRunContext,
    checkpoints: &[cogore_content::BoardCheckpoint],
) -> Result<(), PathError> {
    if checkpoints.is_empty() {
        return Ok(());
    }
    let level = &trusted.level;
    let survive = level
        .survive
        .as_ref()
        .ok_or_else(|| PathError::at("checkpoints", "Only a Survive level has checkpoints."))?;
    let mut previous = None;
    for (at, row) in checkpoints.iter().enumerate() {
        let path = format!("checkpoints[{at}]");
        let time = row.tick as f64 * level.time.tick_seconds;
        check(
            row.tick < level.time.ticks
                && previous.is_none_or(|tick| row.tick > tick)
                && survive
                    .waves
                    .iter()
                    .any(|wave| time >= wave.at && time <= wave.at + wave.build_seconds),
            &path,
            "Checkpoint must be in a build window, in time order, and before the last tick.",
        )?;
        previous = Some(row.tick);
        let bound = trusted.bind(&row.board)?;
        compile_fixed_board_design(&bound.fixed, &bound.board, &PathSelection::default()).or_else(
            |_| {
                let selection = super::bind_board::puzzle_selection(&bound.fixed, &bound.board)?;
                compile_fixed_board_design(&bound.fixed, &bound.board, &selection)
            },
        )?;
    }
    Ok(())
}

pub(super) fn prepare_level_checked(
    trusted: &TrustedPathRunContext,
    request: LevelRunRequest<'_>,
    raw_selection: &[u8],
    target: PreparationTarget<'_>,
    variant: Option<&RunVariant>,
    checkpoints: Vec<cogore_content::BoardCheckpoint>,
) -> Result<PreparedPathRun, PathError> {
    check_checkpoints(trusted, &checkpoints)?;
    let options = options(request.options)?;
    let selection = PathSelection::parse_json(raw_selection)?;
    let bound = trusted.bind(request.board)?;
    let design = match variant {
        None => compile_fixed_board_design(&bound.fixed, &bound.board, &selection)?,
        Some(variant) => {
            compile_fixed_board_design_with(&bound.fixed, &bound.board, &selection, |spec| {
                apply_variant(spec, variant, &bound.backups, &bound.settings)
            })?
        }
    };
    let board = design.board().ok_or_else(|| {
        PathError::at(
            "boardBinding",
            "A level requires a checked fixed-board design.",
        )
    })?;
    check(
        design.board_binding().is_some(),
        "boardBinding",
        "The fixed-board identity is missing.",
    )?;
    let input = SimInput {
        level: trusted.level.clone(),
        board: board.clone(),
        seed: request.seed.map_or(trusted.level.seed, Count64::get),
        options,
        answer: None,
        checkpoints,
        lab: None,
        par: trusted.par.clone(),
    };
    let mut prepared = finish(
        PreparedSource::Level(Box::new(input)),
        design,
        target,
        identity::MAX_OUTPUT_BYTES,
    )?;
    prepared.variant = variant.filter(|variant| !variant.is_empty()).cloned();
    Ok(prepared)
}

#[cfg(test)]
#[allow(dead_code, reason = "Used by external Path source tests.")]
pub(super) fn prepare_sandbox(
    trusted_physics: &PhysicsCatalog,
    raw_spec: &[u8],
    seed: Count64,
    raw_selection: &[u8],
    target: PreparationTarget<'_>,
) -> Result<PreparedPathRun, PathError> {
    sandbox_at_limit(
        trusted_physics,
        raw_spec,
        seed,
        raw_selection,
        target,
        identity::MAX_OUTPUT_BYTES,
    )
}

#[cfg(test)]
#[allow(dead_code, reason = "Used by external Path source tests.")]
fn sandbox_at_limit(
    trusted_physics: &PhysicsCatalog,
    raw_spec: &[u8],
    seed: Count64,
    raw_selection: &[u8],
    target: PreparationTarget<'_>,
    byte_limit: usize,
) -> Result<PreparedPathRun, PathError> {
    let source = PathSpec::parse_json(raw_spec)?;
    let selection = PathSelection::parse_json(raw_selection)?;
    let design = compile_abstract_design(&source, &selection, trusted_physics)?;
    finish(PreparedSource::Sandbox { seed }, design, target, byte_limit)
}

fn finish(
    source: PreparedSource,
    design: CompiledDesign,
    target: PreparationTarget<'_>,
    byte_limit: usize,
) -> Result<PreparedPathRun, PathError> {
    let spec = design.resolved();
    let set_index = match target {
        PreparationTarget::FullRun => {
            check(
                spec.comparison.is_none() && spec.path_sets.len() == 1,
                "execution",
                "A full comparison requires the separate comparison factory.",
            )?;
            0
        }
        PreparationTarget::OpenSet(id) => spec
            .path_sets
            .iter()
            .position(|set| set.id == *id)
            .ok_or_else(|| PathError::at("execution.pathSetId", "The path set is not declared."))?,
    };
    let execution = ExecutionScope {
        kind: ScopeKind::PathSet,
        path_set_id: spec.path_sets[set_index].id.clone(),
    };
    let value = InputIdentity {
        schema: 1,
        sim_version: SIM_VERSION,
        capability: Capability::PathV1,
        physics: &design.source().physics,
        source: SourceView {
            source: &source,
            design: &design,
        },
        resolved_spec: spec,
        execution: &execution,
        board_binding: design
            .board_binding()
            .map(|(version, sha256, policy_sha256)| BoardBinding {
                version,
                sha256,
                policy_sha256,
            }),
    };
    let (bytes, input_hash) = identity::canonical_digest(Domain::Input, &value, byte_limit)?;
    Ok(PreparedPathRun {
        _source: source,
        design: Arc::new(design),
        execution,
        set_index,
        _canonical_input: bytes.into_boxed_slice(),
        input_hash,
        variant: None,
    })
}

#[derive(Serialize)]
enum Capability {
    #[serde(rename = "path-v1")]
    PathV1,
}
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct BoardBinding<'a> {
    version: &'a PhysicsVersion,
    sha256: &'a str,
    policy_sha256: &'a str,
}
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct InputIdentity<'a> {
    schema: u8,
    sim_version: &'static str,
    capability: Capability,
    physics: &'a PhysicsBinding,
    source: SourceView<'a>,
    resolved_spec: &'a PathSpec,
    execution: &'a ExecutionScope,
    #[serde(skip_serializing_if = "Option::is_none")]
    board_binding: Option<BoardBinding<'a>>,
}

struct SourceView<'a> {
    source: &'a PreparedSource,
    design: &'a CompiledDesign,
}
impl Serialize for SourceView<'_> {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        let mut map = serializer.serialize_map(None)?;
        match self.source {
            #[cfg(test)]
            PreparedSource::Sandbox { seed } => {
                map.serialize_entry("kind", "sandbox")?;
                map.serialize_entry("spec", self.design.source())?;
                map.serialize_entry("seed", seed)?;
            }
            PreparedSource::Level(input) => {
                map.serialize_entry("kind", "level")?;
                map.serialize_entry(
                    "input",
                    &LevelInputView {
                        input,
                        source: self.design.source(),
                    },
                )?;
            }
        }
        map.serialize_entry("selection", self.design.selection())?;
        map.end()
    }
}

struct LevelInputView<'a> {
    input: &'a SimInput,
    source: &'a PathSpec,
}
impl Serialize for LevelInputView<'_> {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        let SimInput {
            level,
            board,
            seed,
            options,
            answer,
            checkpoints,
            lab,
            par,
        } = self.input;
        let mut map = serializer.serialize_map(Some(8))?;
        map.serialize_entry(
            "level",
            &LevelView {
                level,
                source: self.source,
            },
        )?;
        map.serialize_entry("board", board)?;
        map.serialize_entry("seed", &seed.to_string())?;
        map.serialize_entry("options", options)?;
        map.serialize_entry("answer", answer)?;
        map.serialize_entry("checkpoints", checkpoints)?;
        if lab.is_some() {
            return Err(serde::ser::Error::custom(
                "A sealed Path run cannot hold a second lab.",
            ));
        }
        map.serialize_entry("lab", &Option::<()>::None)?;
        map.serialize_entry("par", par)?;
        map.end()
    }
}

#[derive(Serialize)]
struct PathLabView<'a> {
    kind: &'static str,
    source: &'a PathSpec,
}
struct LevelView<'a> {
    level: &'a LevelSpec,
    source: &'a PathSpec,
}
impl Serialize for LevelView<'_> {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        // A new native field makes this pattern fail until its wire rule is added.
        let LevelSpec {
            id,
            slug,
            world,
            span,
            geo,
            order,
            level_type,
            difficulty,
            concepts,
            price_table,
            sim_version,
            seed,
            time,
            traffic,
            limits,
            targets,
            events,
            given,
            tune_controls,
            replication_timing,
            isolation_rules,
            region_rtt,
            stars,
            reference,
            naive,
            alternatives,
            lab: _,
            estimate,
            order_puzzle,
            choose,
            survive,
        } = self.level;
        let mut map = serializer.serialize_map(None)?;
        macro_rules! field {
            ($name:literal, $value:expr) => {
                map.serialize_entry($name, $value)?
            };
        }
        field!("id", id);
        field!("slug", slug);
        field!("world", world);
        if !span.is_region() {
            field!("span", span);
        }
        if let Some(geo) = geo {
            field!("geo", geo);
        }
        field!("order", order);
        field!("type", level_type);
        field!("difficulty", difficulty);
        field!("concepts", concepts);
        field!("priceTable", price_table);
        field!("simVersion", sim_version);
        field!("seed", &seed.to_string());
        field!("time", time);
        field!("traffic", traffic);
        field!("limits", limits);
        field!("targets", targets);
        field!("events", events);
        field!("given", given);
        if let Some(controls) = tune_controls {
            field!("tuneControls", controls);
        }
        if !replication_timing.is_empty() {
            field!("replicationTiming", replication_timing);
        }
        if !isolation_rules.is_empty() {
            field!("isolationRules", isolation_rules);
        }
        if !region_rtt.is_empty() {
            field!("regionRtt", region_rtt);
        }
        field!("stars", stars);
        field!("reference", reference);
        field!("naive", naive);
        field!("alternatives", alternatives);
        field!(
            "lab",
            &PathLabView {
                kind: "path",
                source: self.source
            }
        );
        field!("estimate", estimate);
        field!("orderPuzzle", order_puzzle);
        field!("choose", choose);
        field!("survive", survive);
        map.end()
    }
}

#[cfg(test)]
#[allow(dead_code, reason = "Used by external Path source tests.")]
pub(super) fn sandbox_with_byte_limit(
    trusted_physics: &PhysicsCatalog,
    raw_spec: &[u8],
    byte_limit: usize,
) -> Result<PreparedPathRun, PathError> {
    sandbox_at_limit(
        trusted_physics,
        raw_spec,
        Count64::new(0),
        EMPTY_SELECTION,
        PreparationTarget::FullRun,
        byte_limit,
    )
}
