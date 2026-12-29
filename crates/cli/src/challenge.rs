//! Native author checks and local development assembly for challenges.
//! The work queue challenge keeps its own queue lab path. Every other challenge
//! uses the generic stage model in `generic`.
//! Text structure checks do not grant translation QA or public release approval.

pub mod generic;

use crate::{
    Result,
    source::{LoadedLevel, Source, read_json},
    text::validate_translation,
    verify::{self, Evidence},
};
use cogore_content::{
    BoardSnapshot, BuiltChallenge, BuiltLevel, ChallengeText, LabSpec, LevelSpec, LevelType,
    Locale, ParValues, sha256,
};
use cogore_sim::{SimError, SimInput, SimOptions, SimOutput};
use serde::Serialize;
use std::collections::{BTreeMap, BTreeSet};

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RejectedBoard {
    pub stage: String,
    pub kind: &'static str,
    pub error: Option<String>,
    pub report: Option<SimOutput>,
}

/// A V2 link can be unused in one stage. Keep its actual removal result.
#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RouteRemoval {
    pub stage: String,
    pub link_id: String,
    pub error: Option<String>,
    pub report: Option<SimOutput>,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CarriedDesign {
    pub name: String,
    pub board_hash: String,
    pub stages: BTreeMap<String, SimOutput>,
    pub burn_in: SimOutput,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ChallengeEvidence {
    pub id: String,
    pub scope: &'static str,
    pub text_source: &'static str,
    pub translation_qa_approved: bool,
    pub checked_locales: Vec<Locale>,
    pub source_hash: String,
    pub stages: BTreeMap<String, Evidence>,
    pub carried: Vec<CarriedDesign>,
    pub rejected_boards: Vec<RejectedBoard>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub route_removals: Vec<RouteRemoval>,
    /// Requested locales without a text file. Development only; a release needs all 11.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub missing_locales: Vec<String>,
    /// Earlier stage segments: their last designs pass each stage of the segment.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub regressions: Vec<StageRegression>,
}

/// A run of the last design of a stage segment on one stage of that segment.
#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct StageRegression {
    pub design: String,
    pub stage: String,
    pub report: SimOutput,
}

impl ChallengeEvidence {
    /// Keeps the reports and drops the per-tick frames of every run (see verify::drop_frames).
    pub fn drop_frames(&mut self) {
        self.stages
            .values_mut()
            .for_each(verify::Evidence::drop_frames);
        for design in &mut self.carried {
            design.stages.values_mut().for_each(verify::drop_frames);
            verify::drop_frames(&mut design.burn_in);
        }
        let reports = self
            .rejected_boards
            .iter_mut()
            .filter_map(|board| board.report.as_mut())
            .chain(
                self.route_removals
                    .iter_mut()
                    .filter_map(|removal| removal.report.as_mut()),
            )
            .chain(
                self.regressions
                    .iter_mut()
                    .map(|regression| &mut regression.report),
            );
        reports.for_each(verify::drop_frames);
    }
    /// A short summary for the command line and JSON output.
    pub fn summary(&self) -> serde_json::Value {
        serde_json::json!({
            "id": self.id,
            "scope": self.scope,
            "checkedLocales": self.checked_locales,
            "missingLocales": self.missing_locales,
            "stages": self
                .stages
                .iter()
                .map(|(id, proof)| (id.clone(), verify::report_summary(proof)))
                .collect::<BTreeMap<_, _>>(),
            "rejected": self
                .rejected_boards
                .iter()
                .map(|row| serde_json::json!({
                    "stage": row.stage,
                    "kind": row.kind,
                    "error": row.error,
                    "pass": row.report.as_ref().map(|output| output.report.pass),
                    "postmortem": row.report.as_ref().map(|output| &output.postmortem),
                }))
                .collect::<Vec<_>>(),
            "regressions": self
                .regressions
                .iter()
                .map(|row| serde_json::json!({
                    "design": row.design,
                    "stage": row.stage,
                    "pass": row.report.report.pass,
                }))
                .collect::<Vec<_>>(),
            "carried": self
                .carried
                .iter()
                .map(|design| serde_json::json!({
                    "name": design.name,
                    "boardHash": design.board_hash,
                    "stages": design
                        .stages
                        .iter()
                        .map(|(id, run)| (id.clone(), run.report.pass))
                        .collect::<BTreeMap<_, _>>(),
                    "burnIn": design.burn_in.report.pass,
                    "burnInP99Ms": design.burn_in.report.p99_ms,
                }))
                .collect::<Vec<_>>(),
        })
    }
}

/// True when the ID names a planned challenge (Appendix B or work-queue).
pub fn is_challenge(id: &str) -> bool {
    crate::expected::CHALLENGES.contains(&id)
}

/// Split a `--challenge` value such as `url-shortener,rate-limiter`.
pub fn selected_ids(value: Option<&str>) -> Result<Vec<String>> {
    let Some(value) = value else {
        return Ok(vec![]);
    };
    let mut ids: Vec<String> = vec![];
    for id in value.split(',').map(str::trim) {
        if id.is_empty() {
            return Err("Each --challenge entry must name a challenge".into());
        }
        if !is_challenge(id) {
            return Err(format!(
                "Unknown challenge {id}. The planned challenge IDs are in crates/content/src/expected.rs (CHALLENGES)."
            )
            .into());
        }
        if ids.iter().any(|known| known == id) {
            return Err(format!("Duplicate challenge {id}.").into());
        }
        ids.push(id.to_owned());
    }
    Ok(ids)
}

/// Structure and text checks for `content lint --challenge`. The simulator does not run.
pub fn lint(source: &Source, id: &str, locales: &[&str]) -> Result<()> {
    if id == "work-queue" {
        // The queue lab path checks its text and runs together.
        return build_queue(source, id, locales).map(|_| ());
    }
    generic::lint(source, id, locales).map(|_| ())
}

/// Load one challenge stage, such as url-shortener-s2, for `sim run` and `board new`.
pub fn author_stage(source: &Source, id: &str) -> Result<Option<LoadedLevel>> {
    generic::author_stage(source, id)
}

/// Constructed only after real native runs and requested text checks pass.
/// The evidence restricts this result to local development and browser tests.
pub struct ValidatedChallenge {
    built: BuiltChallenge,
    texts: BTreeMap<Locale, ChallengeText>,
    evidence: ChallengeEvidence,
    resource_catalog: cogore_content::PartCatalog,
    resource_protocols: cogore_content::ProtocolTable,
    resource_network: cogore_content::NetworkDefaults,
    resource_prices: BTreeMap<String, cogore_content::PriceTable>,
}

impl ValidatedChallenge {
    pub(crate) fn resource_catalog(&self) -> &cogore_content::PartCatalog {
        &self.resource_catalog
    }
    pub(crate) fn matches_pack_resources(&self, pack: &cogore_content::CorePack) -> Result<bool> {
        if serde_json::to_vec(&self.resource_protocols)? != serde_json::to_vec(&pack.protocols)?
            || serde_json::to_vec(&self.resource_network)? != serde_json::to_vec(&pack.network)?
        {
            return Ok(false);
        }
        for stage in self.built.stages.values() {
            let version = &stage.spec.price_table;
            if serde_json::to_vec(&self.resource_prices.get(version))?
                != serde_json::to_vec(&pack.prices.get(version))?
            {
                return Ok(false);
            }
        }
        Ok(true)
    }
    pub fn built(&self) -> &BuiltChallenge {
        &self.built
    }
    pub fn texts(&self) -> &BTreeMap<Locale, ChallengeText> {
        &self.texts
    }
    pub fn evidence(&self) -> &ChallengeEvidence {
        &self.evidence
    }
    pub fn into_parts(
        self,
    ) -> (
        BuiltChallenge,
        BTreeMap<Locale, ChallengeText>,
        ChallengeEvidence,
    ) {
        (self.built, self.texts, self.evidence)
    }
}

fn browser_ids(board: &BoardSnapshot) -> Result<()> {
    for id in board
        .parts
        .iter()
        .map(|part| &part.id)
        .chain(board.connections.iter().map(|link| &link.id))
    {
        if id.len() != 12 || !id.bytes().all(|byte| byte.is_ascii_alphanumeric()) {
            return Err(format!("Challenge board ID {id} needs 12 alphanumeric bytes.").into());
        }
    }
    Ok(())
}

fn input(level: &LevelSpec, board: BoardSnapshot, par: &ParValues) -> SimInput {
    SimInput {
        level: level.clone(),
        board,
        seed: level.seed,
        options: SimOptions {
            visual: false,
            timeline: false,
            ..Default::default()
        },
        answer: None,
        checkpoints: vec![],
        lab: None,
        par: Some(par.clone()),
    }
}

fn rejected(
    source: &Source,
    level: &LevelSpec,
    stage: &str,
    kind: &'static str,
    board: BoardSnapshot,
    par: &ParValues,
) -> Result<RejectedBoard> {
    let (error, report) = match verify::simulator(source, level)?.run(&input(level, board, par)) {
        Err(SimError::Invalid(reason)) => (Some(reason), None),
        Err(error) => return Err(error.into()),
        Ok(report) if !report.report.pass => (None, Some(report)),
        Ok(_) => return Err(format!("{stage}: {kind} board passes.").into()),
    };
    Ok(RejectedBoard {
        stage: stage.into(),
        kind,
        error,
        report,
    })
}

fn queue_schema(level: &LevelSpec) -> Option<u8> {
    match (&level.lab, level.level_type) {
        (Some(LabSpec::WorkQueue { .. }), LevelType::Tune) => Some(1),
        (Some(LabSpec::WorkQueueV2 { .. }), LevelType::Build) => Some(2),
        _ => None,
    }
}

/// Build a local development challenge only. Complete/public release callers
/// must keep their publication gate; this function does not grant that approval.
pub fn build_development(
    source: &Source,
    id: &str,
    locales: &[&str],
) -> Result<ValidatedChallenge> {
    if locales.is_empty() {
        return Err("A development challenge needs at least one locale.".into());
    }
    if id == "work-queue" {
        build_queue(source, id, locales)
    } else {
        generic::build(source, id, locales)
    }
}

/// The work queue challenge: six queue lab stages that share one reference design.
fn build_queue(source: &Source, id: &str, locales: &[&str]) -> Result<ValidatedChallenge> {
    if locales.is_empty() {
        return Err("A development challenge needs at least one locale.".into());
    }
    let selected = source.queue_challenge_source(id)?;
    let source = selected.as_ref().unwrap_or(source);
    let spec = source.challenge(id)?;
    let expected_stages: Vec<_> = (1..=6).map(|index| format!("s{index}")).collect();
    if spec
        .stages
        .iter()
        .map(|stage| &stage.id)
        .collect::<Vec<_>>()
        != expected_stages.iter().collect::<Vec<_>>()
    {
        return Err("The work queue challenge needs stages s1 through s6 in order.".into());
    }
    let final_level = &spec.stages.last().expect("six stages checked").level;
    let schema = queue_schema(final_level).ok_or("Queue stage model or level type is invalid.")?;
    if spec.burn_in.seed == final_level.seed || spec.burn_in.events.is_empty() {
        return Err("The final burn-in needs a different seed and a worker fault.".into());
    }
    let mut evidence = ChallengeEvidence {
        id: id.into(),
        scope: "local development only",
        text_source: "manual text with structural checks",
        translation_qa_approved: false,
        checked_locales: vec![],
        source_hash: sha256(&serde_json::to_vec(&spec)?),
        stages: BTreeMap::new(),
        carried: vec![],
        rejected_boards: vec![],
        route_removals: vec![],
        missing_locales: vec![],
        regressions: vec![],
    };
    let path = source.content.join("challenges").join(format!("{id}.json"));
    let mut stages = BTreeMap::new();
    for (index, stage) in spec.stages.iter().enumerate() {
        let level = &stage.level;
        if level.id != format!("{id}-{}", stage.id)
            || level.order != (index + 1) as u32
            || queue_schema(level) != Some(schema)
        {
            return Err(format!("{}: queue stage identity or model is invalid.", stage.id).into());
        }
        browser_ids(&level.given)?;
        let loaded = LoadedLevel {
            path: path.clone(),
            spec: level.clone(),
        };
        source.check_reference_unlocks(&loaded)?;
        for reference in std::iter::once(&level.reference)
            .chain(std::iter::once(&level.naive))
            .chain(&level.alternatives)
        {
            browser_ids(&source.load_board(&loaded, reference)?)?;
        }
        let proof = verify::validate_level_runs(source, &loaded)?;
        let mut blank = source.load_board(&loaded, &level.reference)?;
        blank.parts.clear();
        blank.connections.clear();
        blank.zones.clear();
        evidence.rejected_boards.push(rejected(
            source, level, &stage.id, "empty", blank, &proof.par,
        )?);
        let reference = source.load_board(&loaded, &level.reference)?;
        for link in &reference.connections {
            let mut disconnected = reference.clone();
            disconnected
                .connections
                .retain(|candidate| candidate.id != link.id);
            if schema == 1 {
                evidence.rejected_boards.push(rejected(
                    source,
                    level,
                    &stage.id,
                    "disconnected",
                    disconnected,
                    &proof.par,
                )?);
            } else {
                let (error, report) = match verify::simulator(source, level)?.run(&input(
                    level,
                    disconnected,
                    &proof.par,
                )) {
                    Err(SimError::Invalid(reason)) => (Some(reason), None),
                    Err(error) => return Err(error.into()),
                    Ok(output) => (None, Some(output)),
                };
                evidence.route_removals.push(RouteRemoval {
                    stage: stage.id.clone(),
                    link_id: link.id.clone(),
                    error,
                    report,
                });
            }
        }
        stages.insert(
            stage.id.clone(),
            BuiltLevel {
                spec: level.clone(),
                par: proof.par.clone(),
                // The player starts with given, then carries the current board.
                // Reference and naive solutions are local author evidence only.
                boards: BTreeMap::new(),
            },
        );
        evidence.stages.insert(stage.id.clone(), proof);
    }
    let loaded = LoadedLevel {
        path,
        spec: final_level.clone(),
    };
    let mut burn_in = final_level.clone();
    burn_in.seed = spec.burn_in.seed;
    burn_in.events.extend(spec.burn_in.events.clone());
    for (index, reference) in std::iter::once(&final_level.reference)
        .chain(&final_level.alternatives)
        .enumerate()
    {
        let board = source.load_board(&loaded, reference)?;
        let mut runs = BTreeMap::new();
        for stage in &spec.stages {
            let report = verify::simulator(source, &stage.level)?.run(&input(
                &stage.level,
                board.clone(),
                &stages[&stage.id].par,
            ))?;
            if !report.report.pass {
                return Err(format!("Carried design {index} fails stage {}.", stage.id).into());
            }
            runs.insert(stage.id.clone(), report);
        }
        let report = verify::simulator(source, &burn_in)?.run(&input(
            &burn_in,
            board.clone(),
            &stages["s6"].par,
        ))?;
        if !report.report.pass {
            return Err(format!("Carried design {index} fails final burn-in.").into());
        }
        evidence.carried.push(CarriedDesign {
            name: if index == 0 {
                "reference".into()
            } else {
                format!("alternative-{index}")
            },
            board_hash: sha256(&serde_json::to_vec(&cogore_sim::hashed_board(
                &cogore_content::canonicalize(&board, &source.catalog)?,
            ))?),
            stages: runs,
            burn_in: report,
        });
    }
    let english: ChallengeText = read_json(
        &source
            .content
            .join("text/en/challenges")
            .join(format!("{id}.json")),
    )?;
    let english_value = serde_json::to_value(&english)?;
    let stage_ids: BTreeSet<_> = spec.stages.iter().map(|stage| stage.id.as_str()).collect();
    let mut texts = BTreeMap::new();
    for locale in locales {
        let locale_enum: Locale = serde_json::from_value(serde_json::json!(locale))?;
        if texts.contains_key(&locale_enum) {
            return Err(format!("Duplicate challenge locale {locale}.").into());
        }
        let text: ChallengeText = read_json(
            &source
                .content
                .join("text")
                .join(locale)
                .join("challenges")
                .join(format!("{id}.json")),
        )?;
        validate_translation(&english_value, &serde_json::to_value(&text)?, locale)?;
        if text
            .stages
            .keys()
            .map(String::as_str)
            .collect::<BTreeSet<_>>()
            != stage_ids
        {
            return Err(format!("{id}/{locale}: stage text IDs must match the challenge.").into());
        }
        for stage in &spec.stages {
            cogore_content::validate::validate_level_text(&stage.level, &text.stages[&stage.id])?;
        }
        if [
            &text.title,
            &text.brief,
            &text.focus,
            &text.burn_in,
            &text.attribution,
        ]
        .iter()
        .any(|text| text.trim().is_empty())
        {
            return Err(
                format!("{id}/{locale}: challenge text and attribution are required.").into(),
            );
        }
        evidence.checked_locales.push(locale_enum);
        texts.insert(locale_enum, text);
    }
    Ok(ValidatedChallenge {
        resource_catalog: source.catalog.clone(),
        resource_protocols: source.protocols.clone(),
        resource_network: source.network.clone(),
        resource_prices: source.prices.clone(),
        built: BuiltChallenge { spec, stages },
        texts,
        evidence: {
            evidence.drop_frames();
            evidence
        },
    })
}
