//! Shared grading from one sealed pack and an actual native Path run.
use super::header::Header;
use crate::board_check::BoardLevelRules;
use cogore_content::{BoardSnapshot, LevelType, Part};

// Only the sealed loader can supply this header to the grade entry below.
struct CheckedHeader<'a>(&'a Header);
impl BoardLevelRules for CheckedHeader<'_> {
    fn given(&self) -> &BoardSnapshot {
        &self.0.given
    }
    fn limits(&self) -> &cogore_content::Limits {
        &self.0.limits
    }
    fn price_table(&self) -> &str {
        &self.0.price_table
    }
    fn level_type(&self) -> LevelType {
        self.0.level_type
    }
    fn tune_controls(&self) -> Option<&cogore_content::TuneControls> {
        // check_header rejects Path tune controls.
        None
    }
    fn events(&self) -> &[cogore_content::Event] {
        &self.0.events
    }
    fn traffic_classes(&self) -> &[cogore_content::TrafficClass] {
        // check_header rejects Path traffic classes.
        &[]
    }
    fn part_scope_valid(&self, board: &BoardSnapshot, data: &crate::resources::Resources) -> bool {
        use cogore_content::lab_scope::{LabPartScope, lab_part_scope};
        board.parts.iter().all(|part| {
            lab_part_scope(&part.part_type).is_none_or(|scope| scope == LabPartScope::Path)
        }) && crate::board_check::path_parts_allowed_for(true, board, data)
    }
    fn queue_anchor_matches(&self, _: &Part, _: &Part, _: &crate::resources::Resources) -> bool {
        false
    }
    fn replica_violations(&self, _: &BoardSnapshot, _: &BoardSnapshot) -> Option<Vec<String>> {
        None
    }
}

use super::{host::PathHost, loader::TrustedPathPack};
use crate::{
    TestReport, board_check,
    report::{CauseStep, LimitKind, LimitResult, TargetResult},
};
use cogore_content::{
    Metric, ParBound, ParValues, Ps, canonicalize,
    path::{PathError, PhysicsHash},
};
use serde::Deserialize;
type Result<T> = std::result::Result<T, Box<dyn std::error::Error + Send + Sync>>;

/// A grade is created only by the checked runner below.
pub struct PathGrade {
    report: TestReport,
    native_reply: Vec<u8>,
    input_hash: PhysicsHash,
    result_hash: PhysicsHash,
    postmortem: Vec<CauseStep>,
    grade_hash: PhysicsHash,
    level_id: String,
    measured_answer_ps: Option<Ps>,
}
impl PathGrade {
    /// Native author evidence only. The public grade JSON stays unchanged.
    pub fn measured_answer_ps(&self) -> Option<Ps> {
        self.measured_answer_ps
    }

    pub fn grade_hash(&self) -> &PhysicsHash {
        &self.grade_hash
    }
    /// Grade output has a separate domain. Old run replies stay exact.
    pub fn to_json(&self) -> std::result::Result<Vec<u8>, PathError> {
        #[derive(serde::Serialize)]
        #[serde(rename_all = "camelCase")]
        struct Reply<'a> {
            schema: u32,
            level_id: &'a str,
            report: &'a TestReport,
            input_hash: &'a PhysicsHash,
            result_hash: &'a PhysicsHash,
            grade_hash: &'a PhysicsHash,
            postmortem: &'a [CauseStep],
        }
        super::identity::canonical_bytes(
            &Reply {
                schema: 1,
                level_id: &self.level_id,
                report: &self.report,
                input_hash: &self.input_hash,
                result_hash: &self.result_hash,
                grade_hash: &self.grade_hash,
                postmortem: &self.postmortem,
            },
            cogore_content::path::MAX_PATH_INPUT_BYTES,
        )
    }
    pub fn report(&self) -> &TestReport {
        &self.report
    }
    pub fn native_reply(&self) -> &[u8] {
        &self.native_reply
    }
    pub fn input_hash(&self) -> &PhysicsHash {
        &self.input_hash
    }
    pub fn result_hash(&self) -> &PhysicsHash {
        &self.result_hash
    }
    pub fn postmortem(&self) -> &[CauseStep] {
        &self.postmortem
    }
}

pub(super) fn check_player_board(
    pack: &TrustedPathPack,
    level_id: &str,
    raw: &[u8],
) -> Result<crate::BoardCheck> {
    let data = pack.grade_data(level_id)?;
    check_header(&data.header, &data.resources, data.scenario.is_some())?;
    let board = pack.player_board(raw)?;
    let board = canonicalize(&board, &data.resources.catalog)?;
    Ok(board_check::check_with_rules(
        &CheckedHeader(&data.header),
        &board,
        &data.resources,
    ))
}

fn check_header(
    header: &Header,
    resources: &crate::resources::Resources,
    scenario: bool,
) -> Result<()> {
    use std::collections::BTreeSet;
    let slug = |value: &str| {
        !value.is_empty()
            && !value.starts_with('-')
            && !value.ends_with('-')
            && value
                .bytes()
                .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
    };
    if !slug(&header.id)
        || !slug(&header.slug)
        || !(1..=5).contains(&header.difficulty)
        || header.order == 0
        || !(1..=3).contains(&header.concepts.len())
        || header.concepts.iter().collect::<BTreeSet<_>>().len() != header.concepts.len()
        || header.price_table.is_empty()
        || header.sim_version != crate::SIM_VERSION
        || (header.survive.is_some() && !scenario)
    {
        return Err("The checked Path header metadata is invalid.".into());
    }
    if header
        .limits
        .budget_usd_per_month
        .is_some_and(|n| !n.is_finite() || n < 0.0)
        || header
            .limits
            .allowed_parts
            .iter()
            .chain(&header.limits.banned_parts)
            .any(|id| !resources.catalog.parts.contains_key(id))
        || header
            .limits
            .allowed_parts
            .iter()
            .any(|id| header.limits.banned_parts.contains(id))
    {
        return Err("The Path header limits are invalid.".into());
    }
    if let Some(hosts) = &header.limits.hosts
        && (hosts
            .fixed
            .iter()
            .map(|row| &row.id)
            .collect::<BTreeSet<_>>()
            .len()
            != hosts.fixed.len()
            || hosts.fixed.iter().any(|row| {
                [row.vcpu, row.ram_gb, row.disk_gb, row.nic_mbps]
                    .iter()
                    .any(|n| !n.is_finite() || *n <= 0.0)
            }))
    {
        return Err("The fixed Path hosts are invalid.".into());
    }
    if header.reference.board == header.naive.board
        || std::iter::once(&header.reference)
            .chain(std::iter::once(&header.naive))
            .chain(&header.alternatives)
            .any(|row| {
                !row.board.ends_with(".json")
                    || row.board.starts_with('/')
                    || row.board.split('/').any(|p| p == "..")
            })
    {
        return Err("Path board references must be distinct and local.".into());
    }
    canonicalize(&header.given, &resources.catalog)?;
    if !CheckedHeader(header).part_scope_valid(&header.given, resources) {
        return Err("The Path baseline has an invalid part scope.".into());
    }

    // A round C1 scenario owns its clock, events and waves.
    if (!scenario && (header.time.ticks != 1 || header.time.tick_seconds != 0.001))
        || !(1..=864_000).contains(&header.time.ticks)
        || !header.time.tick_seconds.is_finite()
        || !(0.001..=86_400.0).contains(&header.time.tick_seconds)
        || header.time.ticks as f64 * header.time.tick_seconds > 10_000_000.0
        || !header.traffic.classes.is_empty()
        || !header.traffic.primary_class.is_empty()
        || (!scenario && !header.events.is_empty())
        || header.survive.as_ref().is_some_and(|survive| {
            survive.waves.is_empty()
                || !(0.0..=1.0).contains(&survive.required_slo_fraction)
                || survive.waves.iter().any(|wave| {
                    wave.rate_factor != 1.0
                        || !wave.budget_grant.is_finite()
                        || wave.budget_grant < 0.0
                })
        })
        || !header.replication_timing.is_empty()
        || !header.isolation_rules.is_empty()
        || !header.region_rtt.is_empty()
        || header.geo.is_some()
        || header.tune_controls.is_some()
    {
        return Err(
            "Path grading requires neutral legacy time, traffic, events and controls.".into(),
        );
    }

    let fix = scenario && header.level_type == LevelType::Fix;
    if !(matches!(
        header.level_type,
        LevelType::Build
            | LevelType::Tune
            | LevelType::Estimate
            | LevelType::Order
            | LevelType::Choose
    ) || fix
        || (scenario && header.level_type == LevelType::Survive))
        || (header.limits.max_edits.is_some() != fix)
        || ((header.level_type == LevelType::Survive) != header.survive.is_some())
    {
        return Err("Path grading needs a supported level type and no unproved edit count.".into());
    }
    let supported = |metric| {
        matches!(
            metric,
            Metric::P50 | Metric::P99 | Metric::CompletionTime | Metric::Cost | Metric::Parts
        ) || (scenario
            && matches!(
                metric,
                Metric::Availability
                    | Metric::ErrorRate
                    | Metric::Rpo
                    | Metric::Rto
                    | Metric::RamGb
                    | Metric::Edits
            ))
    };
    if header.targets.is_empty()
        || header.targets.iter().any(|target| {
            target.class.is_some()
                || !supported(target.metric)
                || target.min.is_some() == target.max.is_some()
                || !target
                    .min
                    .or(target.max)
                    .is_some_and(|n| n.is_finite() && n >= 0.0)
        })
    {
        return Err("Path targets need supported finite bounds and no traffic class.".into());
    }
    let star = &header.stars.third;
    if star.class.is_some() || !supported(star.metric) || star.min.is_some() == star.max.is_some() {
        return Err("The Path star objective is invalid.".into());
    }
    for bound in star.min.iter().chain(&star.max) {
        match bound {
            ParBound::Number(n) if n.is_finite() && *n >= 0.0 => {}
            ParBound::Par(_)
                if matches!(star.metric, Metric::Cost | Metric::Parts | Metric::P99) => {}
            _ => return Err("Path par is available only for cost, parts and p99.".into()),
        }
    }
    Ok(())
}

pub(super) fn run(
    pack: &TrustedPathPack,
    level_id: &str,
    host: &PathHost,
    request: &[u8],
    answer: Option<&cogore_content::PlayerAnswer>,
    use_par: bool,
) -> std::result::Result<PathGrade, PathError> {
    run_inner(
        pack,
        level_id,
        request,
        answer,
        use_par,
        None,
        &|input, _| host.run_reusing(input, super::host::Detail::Summary),
    )
    .map_err(|error| PathError::at("grade", error.to_string()))
}
type CheckedExecutor<'a> = dyn Fn(&super::input::PreparedPathRun, Option<&str>) -> std::result::Result<Vec<u8>, PathError>
    + 'a;

pub(super) fn run_checked_executor(
    pack: &TrustedPathPack,
    level_id: &str,
    request: &[u8],
    answer: Option<&cogore_content::PlayerAnswer>,
    execute: &CheckedExecutor<'_>,
) -> std::result::Result<PathGrade, PathError> {
    run_inner(pack, level_id, request, answer, true, None, execute)
        .map_err(|error| PathError::at("grade", error.to_string()))
}
pub(super) fn run_author_board(
    pack: &TrustedPathPack,
    level_id: &str,
    host: &PathHost,
    request: &[u8],
    answer: Option<&cogore_content::PlayerAnswer>,
    use_par: bool,
    board_reference: &str,
) -> std::result::Result<PathGrade, PathError> {
    run_inner(
        pack,
        level_id,
        request,
        answer,
        use_par,
        Some(board_reference),
        &|input, _| host.run_reusing(input, super::host::Detail::Summary),
    )
    .map_err(|error| PathError::at("authorGrade", error.to_string()))
}
fn run_inner(
    pack: &TrustedPathPack,
    level_id: &str,
    request: &[u8],
    answer: Option<&cogore_content::PlayerAnswer>,
    use_par: bool,
    author_board: Option<&str>,
    execute: &CheckedExecutor<'_>,
) -> Result<PathGrade> {
    if matches!(answer,Some(cogore_content::PlayerAnswer::Estimate{value,..}) if !value.is_finite())
    {
        return Err("The numeric answer must be finite.".into());
    }
    let answer_bytes =
        super::identity::canonical_bytes(&answer, cogore_content::path::MAX_PATH_INPUT_BYTES)?;
    let data = pack.grade_data(level_id)?;
    let header = &data.header;
    check_header(header, &data.resources, data.scenario.is_some())?;
    let answer_check = super::answer::check(header, answer)?;
    let selected_choice = match (&header.choose, answer) {
        (Some(puzzle), Some(cogore_content::PlayerAnswer::Choose { option }))
            if puzzle.simulate.contains_key(option) =>
        {
            Some(option.as_str())
        }
        _ => None,
    };
    let prepared = if let Some(reference) = author_board {
        pack.prepare_estimate_author(level_id, request, reference)
    } else if let Some(option) = selected_choice {
        pack.prepare_choose_option(level_id, option, request)
    } else if answer_check.is_some() {
        pack.prepare_puzzle(level_id, request, &header.given)
    } else {
        pack.prepare_grade(level_id, request)
    };
    let input = match prepared {
        Ok(input) => input,
        // A Build choice board that leaves a slot with no route fails a limit.
        Err(error) if error.path == super::build_choice::UNROUTED => {
            return unrouted(pack, level_id, &data, request, answer_bytes, &error.message);
        }
        Err(error) => return Err(error.into()),
    };
    let player = input.level_input()?;
    if player.options.edits.is_some() {
        return Err("Path edit grading needs checked edit evidence.".into());
    }
    use super::answer_measure::AnswerMeasure;
    let measure = data
        .answer_measure
        .as_ref()
        .map(|measure| -> Result<_> {
            match measure {
                AnswerMeasure::Order { .. } => measure
                    .bind_order(
                        header.level_type,
                        input.design().resolved(),
                        &header
                            .order_puzzle
                            .as_ref()
                            .ok_or("The Order measure has no puzzle.")?
                            .steps,
                    )
                    .map_err(Into::into),
                _ => measure
                    .bind(header.level_type, input.design().resolved())
                    .map_err(Into::into),
            }
        })
        .transpose()?;
    let native_reply = execute(&input, selected_choice)?;
    if native_reply.len() > super::identity::MAX_OUTPUT_BYTES {
        return Err("The Path result exceeds its byte limit.".into());
    }
    let result: Reply = serde_json::from_slice(&native_reply)?;
    if &result.result.identity.input_hash != input.input_hash() {
        return Err("The Path result belongs to another input.".into());
    }
    #[derive(Deserialize)]
    struct RawReply<'a> {
        #[serde(borrow)]
        result: RawSummary<'a>,
    }
    #[derive(Deserialize)]
    struct RawSummary<'a> {
        #[serde(borrow)]
        identity: &'a serde_json::value::RawValue,
    }
    let raw: RawReply<'_> = serde_json::from_slice(&native_reply)?;
    if super::identity::hash_canonical_bytes(
        super::identity::Domain::Result,
        raw.result.identity.get().as_bytes(),
    )? != result.result.result_hash
    {
        return Err("The Path result hash differs from its complete identity.".into());
    }
    let mut measured_answer_ps = None;
    let mut latency_comparison = None;
    if let Some(measure) = measure {
        match data.answer_measure.as_ref().unwrap() {
            AnswerMeasure::Difference { .. } => {
                let value = measure.evaluate(&native_reply, input.input_hash())?;
                if author_board.is_none() {
                    super::answer::check_measured_estimate(header, value)?;
                }
                measured_answer_ps = Some(value);
            }
            AnswerMeasure::Order { .. } => {
                let actual = measure.evaluate_order(&native_reply, input.input_hash())?;
                let puzzle = header.order_puzzle.as_ref().unwrap();
                if puzzle.solution != actual
                    || puzzle
                        .alternative_solutions
                        .iter()
                        .any(|row| row != &actual)
                {
                    return Err("The sealed Order answer differs from the measured times.".into());
                }
            }
            AnswerMeasure::LessThan { .. } => {
                latency_comparison =
                    Some(measure.evaluate_less_than(&native_reply, input.input_hash())?);
            }
        }
    }
    let catalog = &data.resources.catalog;
    let board = canonicalize(&player.board, catalog)?;
    let prices = &data.resources.prices;
    if prices.version != header.price_table
        || prices
            .items
            .values()
            .any(|price| !price.usd.is_finite() || price.usd < 0.0)
    {
        return Err("The Path price table is invalid.".into());
    }
    for part in &board.parts {
        let item = &catalog.parts[&part.part_type].price_item;
        if !prices.items.contains_key(item) {
            return Err("A Path part has no checked price item.".into());
        }
    }
    for zone in board
        .zones
        .iter()
        .filter(|zone| zone.zone_type == cogore_content::ZoneType::Host)
    {
        let item = zone
            .props
            .get("priceItem")
            .and_then(cogore_content::PropertyValue::text)
            .unwrap_or("host.vps.2-8");
        if !prices.items.contains_key(item)
            || !catalog
                .parts
                .get(item)
                .is_some_and(|part| part.family == "hosts")
        {
            return Err("A Path host zone has no checked host price item.".into());
        }
    }
    let rules = CheckedHeader(header);
    let check = board_check::check_with_rules(&rules, &board, &data.resources);
    let invoice = board_check::invoice(&board, &data.resources);
    let cost = invoice.iter().map(|line| line.cost_usd_month).sum::<f64>();
    if invoice.iter().any(|line| {
        [line.quantity, line.unit_cost_usd, line.cost_usd_month]
            .iter()
            .any(|value| !value.is_finite() || *value < 0.0)
    }) || !cost.is_finite()
        || cost < 0.0
        || cost != check.cost_usd_month
    {
        return Err("The Path invoice does not have a finite checked total.".into());
    }
    let (invoice, cost, mut check) = priced(&data, &board, invoice, cost, check)?;
    let parts = board_check::player_parts_given(&header.given, &board);
    let stats = Stats::from_result(&result.result.identity)?;
    let edits = if header.level_type == LevelType::Fix {
        let given = canonicalize(&header.given, catalog)?;
        Some(
            player
                .options
                .edits
                .unwrap_or(0)
                .max(board_check::edit_count(&given, &board)),
        )
    } else {
        None
    };
    if let (Some(maximum), Some(edits)) = (header.limits.max_edits, edits) {
        check.valid &= edits <= maximum;
        check.limits.push(LimitResult {
            kind: LimitKind::MaxEdits,
            pass: edits <= maximum,
            measured: Some(edits as f64),
            maximum: Some(maximum as f64),
            part_ids: vec![],
            text_key: "sim.limit.edits".into(),
        });
    }
    let scenario = if data.scenario.is_some() {
        let mut segments = vec![super::scenario_grade::BoardSegment {
            from_ps: 0,
            board: player.board.clone(),
            request: request.to_vec(),
        }];
        for row in &player.checkpoints {
            segments.push(super::scenario_grade::BoardSegment {
                from_ps: super::scenario::ps(row.tick as f64 * header.time.tick_seconds)?,
                board: row.board.clone(),
                request: serde_json::to_vec(&serde_json::json!({
                    "board": row.board,
                    "seed": player.seed.to_string(),
                    "options": player.options,
                }))?,
            });
        }
        Some(super::scenario_grade::evaluate(
            header,
            &super::scenario_grade::Runs {
                pack,
                level_id,
                choice: selected_choice,
                puzzle: author_board.is_some()
                    || selected_choice.is_some()
                    || answer_check.is_some(),
                execute,
            },
            &segments,
        )?)
    } else {
        None
    };
    let measured = |metric| -> Result<f64> {
        if metric == Metric::Edits {
            return Ok(edits.unwrap_or(0) as f64);
        }
        if let Some(result) = &scenario {
            match metric {
                Metric::P50 => return Ok(result.p50_ms),
                Metric::P99 => return Ok(result.p99_ms),
                Metric::CompletionTime => return Ok(result.completion_ms),
                Metric::Availability => return Ok(result.availability),
                Metric::ErrorRate => return Ok(result.error_rate),
                Metric::Rpo => return Ok(result.rpo_s),
                Metric::Rto => return Ok(result.rto_s),
                Metric::RamGb => return Ok(result.ram_gb),
                _ => {}
            }
        }
        stats.metric(metric, cost, parts)
    };
    let mut targets = Vec::new();
    for target in &header.targets {
        let value = measured(target.metric)?;
        targets.push(TargetResult {
            metric: target.metric,
            class: None,
            measured: value,
            min: target.min,
            max: target.max,
            pass: passes(value, target.min, target.max),
            first_failed_tick: None,
        });
    }
    let identity = &result.result.identity;
    let mut limits = check.limits;
    limits.push(LimitResult {
        kind: LimitKind::BoardIntegrity,
        pass: identity.complete && identity.pass,
        measured: Some(stats.completed as f64),
        maximum: None,
        part_ids: vec![],
        text_key: "sim.path.requiredCompletion".into(),
    });
    if let Some(answer) = &answer_check {
        limits.push(LimitResult {
            kind: LimitKind::BoardIntegrity,
            pass: answer.pass,
            measured: answer.relative_error,
            maximum: answer.maximum,
            part_ids: vec![],
            text_key: "sim.answer.incorrect".into(),
        });
    }
    if let Some(result) = &scenario {
        limits.extend(result.limits.iter().cloned());
    }
    if let Some((left, right)) = latency_comparison {
        limits.push(LimitResult {
            kind: LimitKind::BoardIntegrity,
            pass: left < right,
            measured: Some(left.get() as f64),
            maximum: Some(right.get() as f64),
            part_ids: vec![],
            text_key: "sim.path.latencyComparison".into(),
        });
    }
    let pass = check.valid
        && limits.iter().all(|limit| limit.pass)
        && targets.iter().all(|target| target.pass);
    let mut report = TestReport {
        sim_version: crate::SIM_VERSION.into(),
        pass,
        targets,
        limits,
        cost_usd_month: cost,
        invoice,
        p50_ms: scenario
            .as_ref()
            .map_or(stats.p50_ms, |result| result.p50_ms),
        p99_ms: scenario
            .as_ref()
            .map_or(stats.p99_ms, |result| result.p99_ms),
        parts,
        availability: scenario
            .as_ref()
            .map_or(stats.completed as f64 / stats.scheduled as f64, |result| {
                result.availability
            }),
        stars: u8::from(pass),
        ..Default::default()
    };
    if use_par {
        score(&mut report, &data.par, &header.stars.third, measured)?;
    }
    if let Some(answer) = &answer_check
        && report.pass
    {
        report.stars = answer.stars.unwrap_or(report.stars);
    }
    if player.options.hint_tier >= 3 {
        report.stars = report.stars.min(2);
    }
    let mut postmortem: Vec<CauseStep> = report
        .targets
        .iter()
        .filter(|target| !target.pass)
        .map(|target| CauseStep {
            tick: 0,
            part_id: None,
            connection_id: None,
            metric: serde_json::to_value(target.metric)
                .expect("A metric has a string wire value.")
                .as_str()
                .unwrap()
                .into(),
            value: target.measured,
            threshold: target.max.or(target.min).unwrap(),
            text_key: "sim.path.target".into(),
            params: Default::default(),
        })
        .collect();
    if let Some(answer) = &answer_check
        && !answer.pass
    {
        postmortem.push(CauseStep {
            tick: 0,
            part_id: None,
            connection_id: None,
            metric: "answer".into(),
            value: answer.relative_error.unwrap_or(1.0),
            threshold: answer.maximum.unwrap_or(0.0),
            text_key: "sim.answer.incorrect".into(),
            params: Default::default(),
        });
    }
    if let Some(result) = &scenario {
        postmortem.extend(result.causes.iter().cloned());
    }
    if let Some((left, right)) = latency_comparison
        && left >= right
    {
        postmortem.push(CauseStep {
            tick: 0,
            part_id: None,
            connection_id: None,
            metric: "latencyComparison".into(),
            value: left.get() as f64,
            threshold: right.get() as f64,
            text_key: "sim.path.latencyComparison".into(),
            params: Default::default(),
        });
    }
    let grade_hash = super::identity::canonical_digest(
        super::identity::Domain::Grade,
        &(
            1_u32,
            &data.manifest_sha256,
            level_id,
            &result.result.identity.input_hash,
            &result.result.result_hash,
            serde_json::from_slice::<serde_json::Value>(&answer_bytes)?,
            &report,
            &postmortem,
        ),
        cogore_content::path::MAX_PATH_INPUT_BYTES,
    )?
    .1;
    Ok(PathGrade {
        measured_answer_ps,
        grade_hash,
        level_id: level_id.to_owned(),
        report,
        native_reply,
        input_hash: result.result.identity.input_hash,
        result_hash: result.result.result_hash,
        postmortem,
    })
}

fn passes(value: f64, min: Option<f64>, max: Option<f64>) -> bool {
    value.is_finite() && min.is_none_or(|n| value >= n) && max.is_none_or(|n| value <= n)
}
fn score(
    report: &mut TestReport,
    par: &ParValues,
    objective: &cogore_content::StarObjective,
    metric: impl Fn(Metric) -> Result<f64>,
) -> Result<()> {
    let bound = |value: &Option<ParBound>| -> Result<Option<f64>> {
        value
            .as_ref()
            .map(|value| match value {
                ParBound::Number(n) => Ok(*n),
                ParBound::Par(_) => match objective.metric {
                    Metric::Cost => Ok(par.cost_usd_month),
                    Metric::Parts => Ok(par.parts as f64),
                    Metric::P99 => Ok(par.p99_ms),
                    _ => Err("Path par is available only for cost, parts and p99.".into()),
                },
            })
            .transpose()
    };
    let min = bound(&objective.min)?;
    let max = bound(&objective.max)?;
    if !report.pass {
        return Ok(());
    }
    if report.cost_usd_month <= par.cost_usd_month + 1e-6 {
        report.stars = 2;
        if passes(metric(objective.metric)?, min, max) {
            report.stars = 3;
        }
    }
    let term = |value: f64, par: f64| {
        if value <= 0.0 {
            1.0
        } else {
            (par / value).min(1.5) / 1.5
        }
    };
    report.composite_score = (1000.0
        * (0.4 * term(report.cost_usd_month, par.cost_usd_month)
            + 0.4 * term(report.p99_ms, par.p99_ms)
            + 0.2 * term(report.parts as f64, par.parts as f64)))
    .round() as u16;
    Ok(())
}

#[derive(Deserialize)]
struct Reply {
    result: Summary,
}
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Summary {
    identity: Identity,
    result_hash: PhysicsHash,
}
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Identity {
    input_hash: PhysicsHash,
    complete: bool,
    pass: bool,
    totals: Totals,
    messages: Vec<Message>,
}
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Totals {
    scheduled_messages: cogore_content::path::Count64,
    completed_messages: cogore_content::path::Count64,
}
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Message {
    release_ps: Ps,
    terminal_ps: Option<Ps>,
    latency_ps: Option<Ps>,
    outcome: String,
}
struct Stats {
    p50_ms: f64,
    p99_ms: f64,
    completion_ms: f64,
    completed: u64,
    scheduled: u64,
}
impl Stats {
    fn from_result(identity: &Identity) -> Result<Self> {
        let mut values: Vec<u64> = identity
            .messages
            .iter()
            .filter(|m| m.outcome == "completed")
            .map(|m| {
                m.latency_ps
                    .map(|time| time.get())
                    .ok_or("A completed Path message has no latency.")
            })
            .collect::<std::result::Result<_, _>>()?;
        let scheduled = identity.totals.scheduled_messages.get();
        let completed = identity.totals.completed_messages.get();
        if values.is_empty()
            || scheduled == 0
            || completed != values.len() as u64
            || completed > scheduled
        {
            return Err(
                "Path grading needs at least one completed logical message and exact counts."
                    .into(),
            );
        }
        values.sort_unstable();
        let quantile = |percent: usize| {
            values[(values.len() * percent).div_ceil(100) - 1] as f64 / 1_000_000_000.0
        };
        let first = identity
            .messages
            .iter()
            .map(|m| m.release_ps.get())
            .min()
            .unwrap();
        let last = identity
            .messages
            .iter()
            .filter_map(|m| m.terminal_ps.map(|time| time.get()))
            .max()
            .ok_or("Path grading needs a terminal time.")?;
        let span = last
            .checked_sub(first)
            .ok_or("Path terminal time precedes release.")?;
        Ok(Self {
            p50_ms: quantile(50),
            p99_ms: quantile(99),
            completion_ms: span as f64 / 1_000_000_000.0,
            completed,
            scheduled,
        })
    }
    fn metric(&self, metric: Metric, cost: f64, parts: u32) -> Result<f64> {
        Ok(match metric {
            Metric::P50 => self.p50_ms,
            Metric::P99 => self.p99_ms,
            Metric::CompletionTime => self.completion_ms,
            Metric::Cost => cost,
            Metric::Parts => parts as f64,
            _ => return Err("This metric has no supported Path grading meaning.".into()),
        })
    }
}

/// Round C1 setting prices: a Build choice row replaces the base part price.
#[allow(clippy::type_complexity)]
fn priced(
    data: &super::loader::GradeData,
    board: &cogore_content::BoardSnapshot,
    mut invoice: Vec<crate::report::CostLine>,
    cost: f64,
    mut check: crate::BoardCheck,
) -> Result<(Vec<crate::report::CostLine>, f64, crate::BoardCheck)> {
    let Some(build) = data.build.as_ref().filter(|build| !build.prices.is_empty()) else {
        return Ok((invoice, cost, check));
    };
    for line in &mut invoice {
        let Some(part) = line
            .part_id
            .as_ref()
            .and_then(|id| board.parts.iter().find(|part| &part.id == id))
        else {
            continue;
        };
        if let Some(usd) = build.price(part) {
            line.unit_cost_usd = usd;
            line.cost_usd_month = usd * line.quantity;
        }
    }
    let cost = invoice.iter().map(|line| line.cost_usd_month).sum::<f64>();
    if !cost.is_finite() || cost < 0.0 {
        return Err("The Path setting prices do not have a finite total.".into());
    }
    check.cost_usd_month = cost;
    check.valid = true;
    for limit in &mut check.limits {
        if limit.kind == LimitKind::Budget {
            limit.measured = Some(cost);
            limit.pass = limit.maximum.is_none_or(|maximum| cost <= maximum);
        }
        check.valid &= limit.pass;
    }
    Ok((invoice, cost, check))
}

/// A Build choice board with an unconnected slot: no run, a failed limit.
fn unrouted(
    pack: &TrustedPathPack,
    level_id: &str,
    data: &super::loader::GradeData,
    request: &[u8],
    answer_bytes: Vec<u8>,
    slot: &str,
) -> Result<PathGrade> {
    #[derive(Deserialize)]
    struct Board<'a> {
        #[serde(borrow)]
        board: &'a serde_json::value::RawValue,
    }
    let raw: Board<'_> = serde_json::from_slice(request)?;
    let board = pack.player_board(raw.board.get().as_bytes())?;
    let board = canonicalize(&board, &data.resources.catalog)?;
    let header = &data.header;
    let check = board_check::check_with_rules(&CheckedHeader(header), &board, &data.resources);
    let invoice = board_check::invoice(&board, &data.resources);
    let cost = invoice.iter().map(|line| line.cost_usd_month).sum::<f64>();
    let (invoice, cost, check) = priced(data, &board, invoice, cost, check)?;
    let mut limits = check.limits;
    limits.push(LimitResult {
        kind: LimitKind::BoardIntegrity,
        pass: false,
        measured: None,
        maximum: None,
        part_ids: vec![],
        text_key: "sim.path.unrouted".into(),
    });
    let report = TestReport {
        sim_version: crate::SIM_VERSION.into(),
        pass: false,
        targets: vec![],
        limits,
        cost_usd_month: cost,
        invoice,
        parts: board_check::player_parts_given(&header.given, &board),
        ..Default::default()
    };
    let postmortem = vec![CauseStep {
        tick: 0,
        part_id: None,
        connection_id: None,
        metric: "route".into(),
        value: 0.0,
        threshold: 1.0,
        text_key: "sim.path.unrouted".into(),
        params: std::collections::BTreeMap::from([(
            "slot".into(),
            crate::report::CauseParam::Text(slot.into()),
        )]),
    }];
    let input_hash = super::identity::canonical_digest(
        super::identity::Domain::Input,
        &(
            level_id,
            serde_json::from_slice::<serde_json::Value>(request)?,
        ),
        cogore_content::path::MAX_PATH_INPUT_BYTES,
    )?
    .1;
    let result_hash = super::identity::canonical_digest(
        super::identity::Domain::Result,
        &("unrouted", slot),
        cogore_content::path::MAX_PATH_INPUT_BYTES,
    )?
    .1;
    let grade_hash = super::identity::canonical_digest(
        super::identity::Domain::Grade,
        &(
            1_u32,
            &data.manifest_sha256,
            level_id,
            &input_hash,
            &result_hash,
            serde_json::from_slice::<serde_json::Value>(&answer_bytes)?,
            &report,
            &postmortem,
        ),
        cogore_content::path::MAX_PATH_INPUT_BYTES,
    )?
    .1;
    Ok(PathGrade {
        report,
        native_reply: Vec::new(),
        input_hash,
        result_hash,
        postmortem,
        grade_hash,
        level_id: level_id.to_owned(),
        measured_answer_ps: None,
    })
}
