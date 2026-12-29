//! Sealed author proof from reference, naive, blank and alternative native runs.
use super::{DraftPathPack, PathDraftInput, PathGrade, PathGrader};
use crate::{
    Result,
    source::ExpectedFailure,
    verify::{Margin, target_margin},
};
use cogore_content::{CorePack, LabSpec, LevelSpec, LevelType, ParValues, PlayerAnswer};
use std::collections::{BTreeMap, BTreeSet};

/// Author-file bytes indexed by the exact local board references in the level.
/// These inputs contain no grade, result or par claims.
pub struct PathAuthorFixtures {
    pub requests: BTreeMap<String, Vec<u8>>,
    /// Exact answer fixtures for puzzle references. Board levels keep this empty.
    pub answers: BTreeMap<String, PlayerAnswer>,
    pub naive_failure: ExpectedFailure,
}

pub struct PathAuthorEvidence {
    par: ParValues,
    margins: Vec<Margin>,
    reference: PathGrade,
    naive: PathGrade,
    blank: PathGrade,
    alternatives: Vec<PathGrade>,
    choices: BTreeMap<String, PathGrade>,
}
impl PathAuthorEvidence {
    pub fn par(&self) -> &ParValues {
        &self.par
    }
    pub fn margins(&self) -> &[Margin] {
        &self.margins
    }
    pub fn reference(&self) -> &PathGrade {
        &self.reference
    }
    pub fn naive(&self) -> &PathGrade {
        &self.naive
    }
    pub fn blank(&self) -> &PathGrade {
        &self.blank
    }
    pub fn choices(&self) -> &BTreeMap<String, PathGrade> {
        &self.choices
    }
    pub fn alternatives(&self) -> &[PathGrade] {
        &self.alternatives
    }
}

/// A constructor is the only way to obtain this proof. It has no wire decoder.
/// Locale QA, module import closure and publication remain separate gates.
pub struct ValidatedPathAuthorPack {
    draft: DraftPathPack,
    evidence: BTreeMap<String, PathAuthorEvidence>,
}

fn rebuild(input: &PathDraftInput<'_>, core: &CorePack) -> Result<DraftPathPack> {
    DraftPathPack::prepare(PathDraftInput {
        core,
        original_sources: input.original_sources,
        catalog_version: input.catalog_version.clone(),
        physics: input.physics,
        parts_extension: input.parts_extension,
        part_map: input.part_map,
        board_policies: input.board_policies,
        modules: input.modules.clone(),
        module_bytes: input.module_bytes,
    })
}
fn levels(core: &CorePack) -> BTreeMap<String, &LevelSpec> {
    core.levels
        .values()
        .chain(core.daily_reserve.values())
        .chain(
            core.challenges
                .values()
                .flat_map(|challenge| challenge.stages.values()),
        )
        .filter(|row| matches!(row.spec.lab, Some(LabSpec::Path { .. })))
        .map(|row| (row.spec.id.clone(), &row.spec))
        .collect()
}
fn check_fixtures(level: &LevelSpec, fixtures: &PathAuthorFixtures) -> Result<()> {
    let is_puzzle = matches!(
        level.level_type,
        LevelType::Estimate | LevelType::Order | LevelType::Choose
    );
    let mut expected: BTreeSet<_> = std::iter::once(&level.reference)
        .chain(std::iter::once(&level.naive))
        .chain(&level.alternatives)
        .map(|row| row.board.as_str())
        .collect();
    if expected.len() != level.alternatives.len() + 2 {
        return Err("Reference, naive and alternative paths must be distinct.".into());
    }
    if let Some(choose) = &level.choose {
        expected.extend(choose.simulate.values().map(|row| row.board.board.as_str()));
    }
    if fixtures
        .requests
        .keys()
        .map(String::as_str)
        .collect::<BTreeSet<_>>()
        != expected
    {
        return Err("Author requests must cover the exact board references and choices.".into());
    }
    if is_puzzle {
        if fixtures
            .answers
            .keys()
            .map(String::as_str)
            .collect::<BTreeSet<_>>()
            != expected
        {
            return Err("Puzzle answers must cover the exact author requests.".into());
        }
    } else if !fixtures.answers.is_empty() {
        return Err("Board authoring does not accept puzzle answers.".into());
    }
    if !matches!(level.level_type, LevelType::Order | LevelType::Choose)
        && level.alternatives.is_empty()
    {
        return Err("A second valid Path design is required.".into());
    }
    if !level.concepts.contains(&fixtures.naive_failure.concept)
        || fixtures.naive_failure.part.is_some()
    {
        return Err(
            "The naive Path witness needs a declared concept and a supported target failure."
                .into(),
        );
    }
    if fixtures.naive_failure.metric.is_none() {
        return Err("The naive Path witness must name a supported target metric.".into());
    }
    Ok(())
}
fn margins(grade: &PathGrade) -> Result<Vec<Margin>> {
    let margins: Vec<_> = grade.report().targets.iter().map(target_margin).collect();
    if !grade.report().pass || margins.iter().any(|margin| !margin.pass) {
        return Err("The Path reference must pass with the required target margin.".into());
    }
    Ok(margins)
}

impl ValidatedPathAuthorPack {
    pub fn check(
        input: PathDraftInput<'_>,
        fixtures: &BTreeMap<String, PathAuthorFixtures>,
    ) -> Result<Self> {
        Self::checked(input, fixtures, false)
    }

    /// The burn-in of a challenge: the final stage with the burn-in seed and events. Its
    /// par is the measured par of the final stage, which the core already holds, as in the
    /// native challenge check. The reference and the alternatives must pass (stars and
    /// margins can be lower under the faults); the naive and the blank board must fail.
    pub fn check_burn_in(
        input: PathDraftInput<'_>,
        fixtures: &BTreeMap<String, PathAuthorFixtures>,
    ) -> Result<Self> {
        Self::checked(input, fixtures, true)
    }

    fn checked(
        input: PathDraftInput<'_>,
        fixtures: &BTreeMap<String, PathAuthorFixtures>,
        fixed_par: bool,
    ) -> Result<Self> {
        let level_rows = levels(input.core);
        if level_rows.keys().collect::<BTreeSet<_>>() != fixtures.keys().collect::<BTreeSet<_>>() {
            return Err("Author fixtures must cover every checked Path level exactly.".into());
        }
        for (id, level) in &level_rows {
            check_fixtures(level, &fixtures[id])?;
        }
        let mut measured = BTreeMap::new();
        let mut core = input.core.clone();
        if fixed_par {
            for (id, level) in &level_rows {
                if level.level_type != LevelType::Build {
                    return Err("A Path burn-in needs a Build stage.".into());
                }
                let built = core
                    .levels
                    .get(id)
                    .ok_or("A Path burn-in must be a level of its pack.")?;
                measured.insert(id.clone(), built.par.clone());
            }
        } else {
            let first_draft = rebuild(&input, input.core)?;
            let first = PathGrader::new(&first_draft)?;
            for (id, level) in &level_rows {
                let grade = first.author_board(
                    id,
                    &fixtures[id].requests[&level.reference.board],
                    fixtures[id].answers.get(&level.reference.board),
                    &level.reference.board,
                    false,
                )?;
                if level.level_type == LevelType::Estimate {
                    check_estimate_physics(&first, id, level)?;
                }
                margins(&grade)?;
                let report = grade.report();
                measured.insert(
                    id.clone(),
                    ParValues {
                        cost_usd_month: report.cost_usd_month,
                        p99_ms: report.p99_ms,
                        parts: report.parts,
                    },
                );
            }
            for built in core
                .levels
                .values_mut()
                .chain(core.daily_reserve.values_mut())
                .chain(
                    core.challenges
                        .values_mut()
                        .flat_map(|challenge| challenge.stages.values_mut()),
                )
            {
                if let Some(par) = measured.get(&built.spec.id) {
                    built.par = par.clone();
                }
            }
        }
        let draft = rebuild(&input, &core)?;
        let grader = PathGrader::new(&draft)?;
        let mut evidence = BTreeMap::new();
        for (id, level) in &level_rows {
            let fixture = &fixtures[id];
            let reference_request = &fixture.requests[&level.reference.board];
            let reference = grader.author_board(
                id,
                reference_request,
                fixture.answers.get(&level.reference.board),
                &level.reference.board,
                true,
            )?;
            let reference_margins = if fixed_par {
                if !reference.report().pass {
                    return Err("The Path reference fails the burn-in.".into());
                }
                reference
                    .report()
                    .targets
                    .iter()
                    .map(target_margin)
                    .collect()
            } else {
                margins(&reference)?
            };
            if !fixed_par && reference.report().stars != 3 {
                return Err("The measured Path reference must earn three stars.".into());
            }
            let physical_designs = matches!(
                level.level_type,
                LevelType::Build | LevelType::Tune | LevelType::Estimate
            );
            let reference_shape = if physical_designs {
                Some(grader.design_signature(id, reference_request, &level.reference.board)?)
            } else {
                None
            };
            let naive = grader.author_board(
                id,
                &fixture.requests[&level.naive.board],
                fixture.answers.get(&level.naive.board),
                &level.naive.board,
                true,
            )?;
            let expected = &fixture.naive_failure;
            if naive.report().pass
                || !naive.postmortem().iter().any(|cause| {
                    expected.metric.as_ref() == Some(&cause.metric)
                        && expected
                            .text_key
                            .as_ref()
                            .is_none_or(|key| key == &cause.text_key)
                })
            {
                return Err("The naive Path run does not show its declared target failure.".into());
            }
            let blank_request = serde_json::to_vec(&serde_json::json!({"board":level.given}))?;
            let blank = grader.grade(id, &blank_request)?;
            if blank.report().pass {
                return Err("The unedited Path board must fail.".into());
            }
            let mut alternatives = Vec::new();
            for alternative in &level.alternatives {
                let request = &fixture.requests[&alternative.board];
                let result = grader.author_board(
                    id,
                    request,
                    fixture.answers.get(&alternative.board),
                    &alternative.board,
                    true,
                )?;
                if !result.report().pass {
                    return Err("A declared Path alternative does not pass.".into());
                }
                if let Some(shape) = &reference_shape
                    && grader.design_signature(id, request, &alternative.board)? == *shape
                {
                    return Err("A Path alternative changes only board layout or repeats the reference design.".into());
                }
                if level.level_type == LevelType::Estimate
                    && result
                        .report()
                        .targets
                        .iter()
                        .zip(&reference.report().targets)
                        .all(|(a, b)| a.measured == b.measured)
                {
                    return Err(
                        "The Estimate alternative must change a measured physical result.".into(),
                    );
                }
                alternatives.push(result);
            }
            let mut choices = BTreeMap::new();
            if let Some(puzzle) = &level.choose {
                let mut reasons = BTreeSet::new();
                for (option, outcome) in &puzzle.simulate {
                    let answer = PlayerAnswer::Choose {
                        option: option.clone(),
                    };
                    if !matches!(fixture.answers.get(&outcome.board.board),Some(PlayerAnswer::Choose{option:selected}) if selected==option)
                    {
                        return Err(
                            "The option fixture answer differs from its sealed option.".into()
                        );
                    }
                    let grade = grader.grade_answer(
                        id,
                        &fixture.requests[&outcome.board.board],
                        Some(&answer),
                    )?;
                    if option == &puzzle.correct {
                        margins(&grade)?;
                    } else {
                        if grade.report().pass
                            || !grade.report().targets.iter().any(|row| !row.pass)
                        {
                            return Err("Each wrong choice must fail an actual Path target.".into());
                        }
                        let cause = choice_cause(&reference, &grade)?;
                        if cause.is_empty() || !reasons.insert(cause) {
                            return Err(
                                "Wrong choices need distinct measured physical causes.".into()
                            );
                        }
                    }
                    choices.insert(option.clone(), grade);
                }
            }
            evidence.insert(
                id.clone(),
                PathAuthorEvidence {
                    par: measured[id].clone(),
                    margins: reference_margins,
                    reference,
                    naive,
                    blank,
                    alternatives,
                    choices,
                },
            );
        }
        Ok(Self { draft, evidence })
    }
    pub fn draft(&self) -> &DraftPathPack {
        &self.draft
    }
    pub fn evidence(&self) -> &BTreeMap<String, PathAuthorEvidence> {
        &self.evidence
    }
}

impl PathGrader<'_> {
    fn design_signature(&self, id: &str, request: &[u8], reference: &str) -> Result<Vec<u8>> {
        let session = self.draft().native().session(id, 1)?;
        Ok(if self.level(id)?.spec.level_type == LevelType::Estimate {
            session.author_design_key(request, reference)?
        } else {
            session.design_key(request)?
        })
    }
}

// The engine reply is produced by the checked native grader. No imported result
// can enter this proof. Compare physical components, not option labels or hashes.
fn choice_cause(reference: &PathGrade, wrong: &PathGrade) -> Result<BTreeSet<String>> {
    fn components(grade: &PathGrade) -> Result<BTreeMap<String, u128>> {
        let raw: serde_json::Value = serde_json::from_slice(grade.native_reply())?;
        let messages = raw["result"]["identity"]["messages"]
            .as_array()
            .ok_or("Path messages are missing.")?;
        let mut result = BTreeMap::new();
        for message in messages {
            let rows = message["criticalPath"]
                .as_object()
                .ok_or("The Path latency components are missing.")?;
            for (key, value) in rows {
                let value = value
                    .as_str()
                    .ok_or("A Path component is not an exact duration.")?
                    .parse::<u64>()?;
                *result.entry(key.clone()).or_insert(0_u128) += u128::from(value);
            }
        }
        Ok(result)
    }
    let base = components(reference)?;
    let changed = components(wrong)?;
    let mut result = BTreeSet::new();
    for target in wrong.report().targets.iter().filter(|row| !row.pass) {
        match target.metric {
            cogore_content::Metric::Cost => {
                result.insert("cost".into());
            }
            cogore_content::Metric::Parts => {
                result.insert("parts".into());
            }
            // Round D1: a scenario option can fail on lost or late messages
            // (rain fade, a cut link) with no latency change.
            cogore_content::Metric::Availability | cogore_content::Metric::ErrorRate => {
                result.insert("availability".into());
            }
            cogore_content::Metric::P50
            | cogore_content::Metric::P99
            | cogore_content::Metric::CompletionTime => {
                for (key, value) in &changed {
                    if *value > base.get(key).copied().unwrap_or(0) {
                        result.insert(key.clone());
                    }
                }
            }
            _ => return Err("The choice uses an unsupported failure cause.".into()),
        }
    }
    Ok(result)
}

// Estimate proof uses a sealed exact measure when present, otherwise one time metric.
fn check_estimate_physics(grader: &PathGrader<'_>, id: &str, level: &LevelSpec) -> Result<()> {
    use cogore_content::{Metric, Unit};
    let estimate = level
        .estimate
        .as_ref()
        .ok_or("The Estimate source is missing.")?;
    let name = match estimate.unit.as_str() {
        "µs" | "μs" => "us",
        value => value,
    };
    let unit: Unit = serde_json::from_value(serde_json::Value::String(name.into()))?;
    if unit.family() != Unit::Millisecond.family() {
        return Err("Path Estimate publication needs a measured time unit.".into());
    }
    let request = serde_json::to_vec(&serde_json::json!({"board":level.given}))?;
    let answer = PlayerAnswer::Estimate {
        value: estimate.answer,
        unit: estimate.unit.clone(),
    };
    let grade = grader.measure_answer(id, &request, Some(&answer))?;
    if let Some(measured) = grade.measured_answer_ps() {
        let expected = estimate.answer * unit.scale_to_base() as f64;
        if !grade.report().pass
            || !expected.is_finite()
            || (expected - measured.get() as f64).abs() > 1.0
        {
            return Err("The Estimate answer differs from the exact measured time.".into());
        }
        return Ok(());
    }
    let metrics: BTreeSet<_> = level
        .targets
        .iter()
        .filter(|row| {
            matches!(
                row.metric,
                Metric::P50 | Metric::P99 | Metric::CompletionTime
            )
        })
        .map(|row| row.metric)
        .collect();
    if metrics.len() != 1 {
        return Err("The Estimate needs one unambiguous measured time metric.".into());
    }
    let measured = grade
        .report()
        .targets
        .iter()
        .find(|row| metrics.contains(&row.metric))
        .ok_or("The measured Estimate metric is missing.")?
        .measured;
    let expected_ms =
        estimate.answer * unit.scale_to_base() as f64 / Unit::Millisecond.scale_to_base() as f64;
    if !grade.report().pass || !expected_ms.is_finite() || (expected_ms - measured).abs() > 1e-9 {
        return Err("The Estimate answer differs from the actual given-board time.".into());
    }
    Ok(())
}
