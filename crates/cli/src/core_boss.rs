//! Native author checks for the three-stage core bosses.
//! A pass is local author evidence. It does not grant translation QA or release approval.

use crate::{
    Result, expected,
    source::{LoadedCoreBoss, LoadedLevel, Source},
    verify::{self, Evidence},
};
use cogore_content::{
    BoardSnapshot, BuiltBoss, BuiltLevel, CoreBossText, LevelSpec, Locale, ParValues, sha256,
};
use cogore_sim::{SimInput, SimOptions, SimOutput};
use serde::Serialize;
use std::collections::BTreeMap;

/// Core briefs are shorter than depth briefs (CUR-14).
pub const CORE_BRIEF_MAX: usize = 180;

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct StageStep {
    /// The stage that receives the carried board.
    pub stage: String,
    /// The earlier stage whose reference board is carried in.
    pub carried_from: String,
    pub report: SimOutput,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CarriedBossDesign {
    pub name: String,
    pub board_hash: String,
    pub stages: BTreeMap<String, SimOutput>,
    pub burn_in: SimOutput,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BossEvidence {
    pub id: String,
    pub scope: &'static str,
    pub source_hash: String,
    pub review_levels: BTreeMap<String, String>,
    pub stages: BTreeMap<String, Evidence>,
    pub steps: Vec<StageStep>,
    pub carried: Vec<CarriedBossDesign>,
}

impl BossEvidence {
    /// A short summary for the command line and JSON output.
    pub fn summary(&self) -> serde_json::Value {
        serde_json::json!({
            "id": self.id,
            "scope": self.scope,
            "reviewLevels": self.review_levels,
            "stages": self
                .stages
                .iter()
                .map(|(id, proof)| (id.clone(), verify::report_summary(proof)))
                .collect::<BTreeMap<_, _>>(),
            "steps": self
                .steps
                .iter()
                .map(|step| serde_json::json!({
                    "stage": step.stage,
                    "carriedFrom": step.carried_from,
                    "pass": step.report.report.pass,
                    "postmortem": step.report.postmortem,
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

/// True when the ID names one of the three core bosses.
pub fn is_boss(id: &str) -> bool {
    expected::CORE_BOSSES.contains(&id)
}

/// Split a comma list into boss IDs and the other campaign selectors.
pub fn split_selector(selector: Option<&str>) -> (Vec<String>, Option<String>) {
    let Some(value) = selector else {
        return (vec![], None);
    };
    let (bosses, rest): (Vec<_>, Vec<_>) = value
        .split(',')
        .map(str::trim)
        .filter(|part| !part.is_empty())
        .partition(|part| is_boss(part));
    let rest = (!rest.is_empty()).then(|| rest.join(","));
    (bosses.into_iter().map(str::to_owned).collect(), rest)
}

/// Load one boss stage, such as boss-shortener-s2, for an author run.
/// This reads the boss file without its review and text checks, so a stage
/// can run while the boss is still in work. It grants no validation.
pub fn author_stage(source: &Source, id: &str) -> Result<Option<LoadedLevel>> {
    let Some((boss, stage)) = id.rsplit_once('-') else {
        return Ok(None);
    };
    if !is_boss(boss) {
        return Ok(None);
    }
    let path = source.content.join("core").join(format!("{boss}.json"));
    let spec: cogore_content::CoreBossSpec = crate::source::read_json(&path)?;
    let level = spec
        .stages
        .iter()
        .find(|candidate| candidate.id == stage)
        .map(|candidate| candidate.level.clone())
        .ok_or_else(|| format!("{boss} has no stage {stage}"))?;
    source.check_level(&level)?;
    Ok(Some(LoadedLevel { path, spec: level }))
}

fn stage_level(boss: &LoadedCoreBoss, index: usize) -> LoadedLevel {
    LoadedLevel {
        path: boss.path.clone(),
        spec: boss.spec.stages[index].level.clone(),
    }
}

fn run(
    source: &Source,
    level: &LevelSpec,
    board: BoardSnapshot,
    par: Option<&ParValues>,
) -> Result<SimOutput> {
    Ok(verify::simulator(source, level)?.run(&SimInput {
        level: level.clone(),
        board,
        seed: level.seed,
        answer: None,
        checkpoints: vec![],
        lab: None,
        par: par.cloned(),
        options: SimOptions {
            visual: false,
            timeline: true,
            ..Default::default()
        },
    })?)
}

/// Structure and English text only. The simulator does not run.
pub fn lint(source: &Source, id: &str) -> Result<LoadedCoreBoss> {
    let boss = source.load_core_boss(id)?;
    check_text_and_carry(source, &boss)?;
    Ok(boss)
}

/// English text limits and the locked parts that a carried board must keep.
pub fn check_text_and_carry(source: &Source, boss: &LoadedCoreBoss) -> Result<()> {
    let id = boss.spec.id.as_str();
    let text = source.core_boss_text(boss, "en")?;
    for stage in &boss.spec.stages {
        let words = &text.stages[&stage.id];
        if words.brief.chars().count() > CORE_BRIEF_MAX {
            return Err(format!(
                "{id} {}: a core stage brief has at most {CORE_BRIEF_MAX} characters",
                stage.id
            )
            .into());
        }
    }
    let first = &boss.spec.stages[0].level.given;
    for stage in &boss.spec.stages[1..] {
        // A carried board starts from the first given board. Later locked parts
        // must already be on it, or the carried board could never contain them.
        for part in stage.level.given.parts.iter().filter(|part| part.locked) {
            if !first.parts.iter().any(|given| {
                given.locked && given.id == part.id && given.part_type == part.part_type
            }) {
                return Err(format!(
                    "{id} {}: locked part {} is not on the first given board",
                    stage.id, part.id
                )
                .into());
            }
        }
    }
    Ok(())
}

/// Run every stage, the carried boards and the burn-in in the native simulator.
pub fn validate(source: &Source, id: &str) -> Result<BossEvidence> {
    validate_loaded(source, &lint(source, id)?)
}

/// The run checks for a boss that is already loaded and linted.
pub fn validate_loaded(source: &Source, boss: &LoadedCoreBoss) -> Result<BossEvidence> {
    let id = boss.spec.id.as_str();
    // Each stage asks for new work: the board that solved the stage before fails it.
    // This runs first because it is the cheapest check and names the stage at fault.
    let mut steps = vec![];
    for index in 1..boss.spec.stages.len() {
        let previous = stage_level(boss, index - 1);
        let board = source.load_board(&previous, &previous.spec.reference)?;
        let stage = &boss.spec.stages[index];
        let report = run(source, &stage.level, board, None)?;
        if report.report.pass {
            return Err(format!(
                "{id} {}: the carried {} reference already passes; the stage adds no new work",
                stage.id,
                boss.spec.stages[index - 1].id
            )
            .into());
        }
        steps.push(StageStep {
            stage: stage.id.clone(),
            carried_from: boss.spec.stages[index - 1].id.clone(),
            report,
        });
    }
    let mut stages = BTreeMap::new();
    let mut pars = vec![];
    for (index, stage) in boss.spec.stages.iter().enumerate() {
        let proof = verify::validate_level_runs(source, &stage_level(boss, index))
            .map_err(|error| format!("{id} {}: {error}", stage.id))?;
        pars.push(proof.par.clone());
        stages.insert(stage.id.clone(), proof);
    }
    // The final design must still pass every earlier stage and the burn-in.
    let last = boss.spec.stages.len() - 1;
    let final_level = stage_level(boss, last);
    let mut burn_in = final_level.spec.clone();
    burn_in.seed = boss.spec.burn_in.seed;
    burn_in
        .events
        .extend(boss.spec.burn_in.events.iter().cloned());
    burn_in.events.sort_by(|a, b| {
        a.at()
            .partial_cmp(&b.at())
            .unwrap_or(std::cmp::Ordering::Equal)
    });
    let mut carried = vec![];
    for (index, reference) in std::iter::once(&final_level.spec.reference)
        .chain(&final_level.spec.alternatives)
        .enumerate()
    {
        let board = source.load_board(&final_level, reference)?;
        let name = if index == 0 {
            "reference".to_owned()
        } else {
            format!("alternative-{index}")
        };
        let mut runs = BTreeMap::new();
        for (stage_index, stage) in boss.spec.stages.iter().enumerate() {
            // The board grew through the stages, so it keeps the final budget,
            // parts and hosts. The earlier traffic, events and targets still apply.
            let mut level = stage.level.clone();
            level.limits = final_level.spec.limits.clone();
            let report = run(source, &level, board.clone(), Some(&pars[stage_index]))?;
            if !report.report.pass {
                return Err(format!(
                    "{id}: the final {name} board fails stage {}: {}",
                    stage.id,
                    serde_json::to_string(&report.postmortem)?
                )
                .into());
            }
            runs.insert(stage.id.clone(), report);
        }
        let report = run(source, &burn_in, board.clone(), Some(&pars[last]))?;
        if !report.report.pass {
            return Err(format!(
                "{id}: the final {name} board fails the burn-in: {}",
                serde_json::to_string(&report.postmortem)?
            )
            .into());
        }
        carried.push(CarriedBossDesign {
            name,
            board_hash: sha256(&serde_json::to_vec(&cogore_sim::hashed_board(
                &cogore_content::canonicalize(&board, &source.catalog)?,
            ))?),
            stages: runs,
            burn_in: report,
        });
    }
    Ok(BossEvidence {
        id: id.to_owned(),
        scope: "local author evidence",
        source_hash: sha256(&serde_json::to_vec(&boss.spec)?),
        review_levels: boss
            .spec
            .review_levels
            .iter()
            .map(|(concept, level)| (concept.as_str().to_owned(), level.as_str().to_owned()))
            .collect(),
        stages,
        steps,
        carried,
    })
}

/// A boss that passed every native check, ready for a development pack.
#[derive(Clone, Debug)]
pub struct ValidatedBoss {
    built: BuiltBoss,
    texts: BTreeMap<Locale, CoreBossText>,
    evidence: BossEvidence,
}

impl ValidatedBoss {
    pub fn built(&self) -> &BuiltBoss {
        &self.built
    }
    /// English always; another locale only when its boss text file exists.
    pub fn texts(&self) -> &BTreeMap<Locale, CoreBossText> {
        &self.texts
    }
    pub fn evidence(&self) -> &BossEvidence {
        &self.evidence
    }
}

/// Run every boss check, then put the stages with their measured par in the
/// challenge stage shape. Boards stay out of the pack: the player starts from the
/// given board of stage 1 and carries it.
pub fn build_development(source: &Source, id: &str, locales: &[&str]) -> Result<ValidatedBoss> {
    let boss = lint(source, id)?;
    let evidence = validate_loaded(source, &boss)?;
    let mut stages = BTreeMap::new();
    for stage in &boss.spec.stages {
        let proof = evidence
            .stages
            .get(&stage.id)
            .ok_or_else(|| format!("{id} {}: the stage proof is missing", stage.id))?;
        stages.insert(
            stage.id.clone(),
            BuiltLevel {
                spec: stage.level.clone(),
                par: proof.par.clone(),
                boards: BTreeMap::new(),
            },
        );
    }
    let mut texts = BTreeMap::new();
    for locale in locales {
        let file = source
            .content
            .join("text")
            .join(locale)
            .join("levels/core")
            .join(format!("{id}.json"));
        if *locale != "en" && !file.exists() {
            continue;
        }
        let key: Locale = serde_json::from_value(serde_json::json!(locale))?;
        texts.insert(key, source.core_boss_text(&boss, locale)?);
    }
    Ok(ValidatedBoss {
        built: BuiltBoss {
            spec: boss.spec.clone(),
            stages,
        },
        texts,
        evidence,
    })
}
