//! Native author checks for challenges that run on the normal engines.
//! Each stage is a normal Build level. Stage 1 starts from its given board.
//! Each later stage carries the board of the stage before it, plus the locked
//! items that its own given board adds (see `carry`).
//! A pass is local development evidence. It grants no translation QA or release approval.

use super::{CarriedDesign, ChallengeEvidence, RejectedBoard, StageRegression, ValidatedChallenge};
use crate::{
    Result, expected,
    source::{LOCALES, LoadedLevel, Source, read_json},
    text::validate_translation,
    verify::{self, Evidence},
};
use cogore_content::{
    BoardReference, BoardSnapshot, BuiltChallenge, BuiltLevel, ChallengeSpec, ChallengeText,
    ConceptId, LabSpec, LevelSpec, LevelType, Locale, ParValues, sha256,
};
use cogore_sim::{SimError, SimInput, SimOptions, SimOutput};
use std::{
    collections::{BTreeMap, BTreeSet},
    path::PathBuf,
};

/// Path lab stages (round C1): shared Path assets, author proof and runs.
#[path = "path_stage.rs"]
pub mod path_stage;

/// The footer line of every challenge page.
pub const ATTRIBUTION: &str =
    "Product names belong to their owners. Cogore is not affiliated with them.";
pub const TITLE_MAX: usize = 40;
pub const BRIEF_MAX: usize = 280;
pub const FOCUS_MAX: usize = 60;
pub const BURN_IN_MAX: usize = 200;

/// A challenge spec that passed the structure rules. No run has happened yet.
pub struct LoadedChallenge {
    pub path: PathBuf,
    pub spec: ChallengeSpec,
}

/// The checked text of a challenge. Missing translations are listed, not invented.
pub struct CheckedText {
    pub texts: BTreeMap<Locale, ChallengeText>,
    pub missing: Vec<String>,
}

fn fail(id: &str, message: impl std::fmt::Display) -> Box<dyn std::error::Error + Send + Sync> {
    format!("{id}: {message}").into()
}

/// Campaign rank of a world. A later world has a higher rank.
fn world_rank(world: &str) -> Option<usize> {
    expected::LEVELS.iter().position(|row| row.world == world)
}

fn world_name(level: &LevelSpec) -> Result<String> {
    Ok(serde_json::to_value(level.world)?
        .as_str()
        .ok_or("Invalid world name")?
        .to_owned())
}

/// The world of a challenge: the latest world of its prerequisites.
/// The player has seen every part of that world when the challenge opens.
pub fn prerequisite_world(prerequisites: &[String]) -> Option<&'static str> {
    prerequisites
        .iter()
        .filter_map(|id| expected::LEVELS.iter().find(|row| row.id == id))
        .map(|row| row.world)
        .max_by_key(|world| world_rank(world))
}

/// Read and check the spec. This does not run the simulator.
pub fn load(source: &Source, id: &str) -> Result<LoadedChallenge> {
    let extended = path_stage::source_for(source, id)?;
    let source = extended.as_ref().unwrap_or(source);
    if !expected::CHALLENGES.contains(&id) {
        return Err(format!(
            "Unknown challenge {id}. The planned challenge IDs are in crates/content/src/expected.rs (CHALLENGES)."
        )
        .into());
    }
    let path = source.content.join("challenges").join(format!("{id}.json"));
    if !path.is_file() {
        return Err(fail(
            id,
            "packages/content/challenges/<id>.json does not exist",
        ));
    }
    let spec = source.challenge(id).map_err(|error| fail(id, error))?;
    check_structure(source, &spec)?;
    for stage in &spec.stages {
        source
            .check_level(&stage.level)
            .map_err(|error| fail(id, format!("{}: {error}", stage.id)))?;
        source
            .check_reference_unlocks(&LoadedLevel {
                path: path.clone(),
                spec: stage.level.clone(),
            })
            .map_err(|error| fail(id, format!("{}: {error}", stage.id)))?;
    }
    Ok(LoadedChallenge { path, spec })
}

/// The stage, carry and burn-in rules that a run cannot show.
pub fn check_structure(source: &Source, spec: &ChallengeSpec) -> Result<()> {
    let id = spec.id.as_str();
    if spec.prerequisites.is_empty() {
        return Err(fail(
            id,
            "a challenge needs at least one prerequisite level",
        ));
    }
    for prerequisite in &spec.prerequisites {
        let row = expected::LEVELS
            .iter()
            .find(|row| row.id == prerequisite)
            .ok_or_else(|| {
                fail(
                    id,
                    format!("prerequisite {prerequisite} is not a campaign level"),
                )
            })?;
        let file = source
            .content
            .join("levels")
            .join(row.world)
            .join(format!("{prerequisite}.json"));
        if !file.is_file() {
            return Err(fail(
                id,
                format!("prerequisite {prerequisite} has no level file yet"),
            ));
        }
    }
    let world = prerequisite_world(&spec.prerequisites)
        .ok_or_else(|| fail(id, "the prerequisites name no campaign world"))?;
    let concepts: BTreeSet<_> = ConceptId::ALL
        .iter()
        .map(|concept| concept.as_str())
        .collect();
    for (index, stage) in spec.stages.iter().enumerate() {
        let name = format!("s{}", index + 1);
        let level = &stage.level;
        if stage.id != name || level.id != format!("{id}-{name}") || level.order != index as u32 + 1
        {
            return Err(fail(
                id,
                format!(
                    "stage {} must have ID {name}, level ID {id}-{name} and order {}",
                    index + 1,
                    index + 1
                ),
            ));
        }
        if world_name(level)? != world {
            return Err(fail(
                id,
                format!(
                    "{name}: the stage world must be {world}, the latest world of the prerequisites"
                ),
            ));
        }
        if level.level_type != LevelType::Build {
            return Err(fail(
                id,
                format!("{name}: challenge stages are Build tasks"),
            ));
        }
        if matches!(
            level.lab,
            Some(LabSpec::WorkQueue { .. } | LabSpec::WorkQueueV2 { .. })
        ) {
            return Err(fail(
                id,
                format!("{name}: the queue lab is for the work-queue challenge only"),
            ));
        }
        if level.concepts.is_empty()
            || level
                .concepts
                .iter()
                .any(|concept| !concepts.contains(concept.as_str()))
        {
            return Err(fail(
                id,
                format!(
                    "{name}: stage concepts must be IDs from packages/content/concepts/taxonomy.json"
                ),
            ));
        }
        if index > 0 {
            check_given_grows(id, &name, &spec.stages[index - 1].level.given, &level.given)?;
        }
        let prefix = format!("./{id}.");
        for reference in std::iter::once(&level.reference)
            .chain(std::iter::once(&level.naive))
            .chain(&level.alternatives)
        {
            if !reference.board.starts_with(&prefix) || reference.board.contains("..") {
                return Err(fail(
                    id,
                    format!(
                        "{name}: board file {} must be in packages/content/challenges and start with {prefix}",
                        reference.board
                    ),
                ));
            }
        }
        if index > 0 {
            check_palette(id, &name, &spec.stages[index - 1].level, level)?;
        }
    }
    let last = &spec.stages.last().expect("four to six stages").level;
    if spec.burn_in.seed == last.seed || spec.burn_in.events.is_empty() {
        return Err(fail(
            id,
            "the burn-in needs its own seed and at least one event",
        ));
    }
    Ok(())
}

fn same<T: serde::Serialize>(a: &T, b: &T) -> bool {
    serde_json::to_value(a).ok() == serde_json::to_value(b).ok()
}

/// A later given board keeps every item of the given board before it without a
/// change. It can add locked parts and zones (new actors) and their connections.
fn check_given_grows(
    id: &str,
    name: &str,
    before: &BoardSnapshot,
    after: &BoardSnapshot,
) -> Result<()> {
    let kept = before.catalog_version == after.catalog_version
        && before.price_table == after.price_table
        && before.parts.iter().all(|old| {
            after
                .parts
                .iter()
                .any(|new| new.id == old.id && same(new, old))
        })
        && before.zones.iter().all(|old| {
            after
                .zones
                .iter()
                .any(|new| new.id == old.id && same(new, old))
        })
        && before.connections.iter().all(|old| {
            after
                .connections
                .iter()
                .any(|new| new.id == old.id && same(new, old))
        });
    if !kept {
        return Err(fail(
            id,
            format!(
                "{name}: the given board must keep every given item of the stage before it without a change"
            ),
        ));
    }
    let added_unlocked = after
        .parts
        .iter()
        .filter(|new| !before.parts.iter().any(|old| old.id == new.id))
        .any(|new| !new.locked)
        || after
            .zones
            .iter()
            .filter(|new| !before.zones.iter().any(|old| old.id == new.id))
            .any(|new| !new.locked);
    if added_unlocked {
        return Err(fail(
            id,
            format!("{name}: a part or zone that a later given board adds must be locked"),
        ));
    }
    Ok(())
}

/// The board that a carried stage starts from: the carried board plus each
/// given item that is not on it yet. The web app must build the same board.
pub fn carry(board: &BoardSnapshot, given: &BoardSnapshot) -> BoardSnapshot {
    let mut next = board.clone();
    for part in &given.parts {
        if !next.parts.iter().any(|known| known.id == part.id) {
            next.parts.push(part.clone());
        }
    }
    for zone in &given.zones {
        if !next.zones.iter().any(|known| known.id == zone.id) {
            next.zones.push(zone.clone());
        }
    }
    for link in &given.connections {
        if !next.connections.iter().any(|known| known.id == link.id) {
            next.connections.push(link.clone());
        }
    }
    next
}

/// A carried board must stay legal: the palette, part count, hosts and regions only grow.
fn check_palette(id: &str, name: &str, before: &LevelSpec, after: &LevelSpec) -> Result<()> {
    let (old, new) = (&before.limits, &after.limits);
    let allowed_grows = if old.allowed_parts.is_empty() {
        new.allowed_parts.is_empty()
    } else {
        new.allowed_parts.is_empty()
            || old
                .allowed_parts
                .iter()
                .all(|part| new.allowed_parts.contains(part))
    };
    let banned_shrinks = new
        .banned_parts
        .iter()
        .all(|part| old.banned_parts.contains(part));
    let parts_grow = match (old.max_parts, new.max_parts) {
        (Some(old), Some(new)) => new >= old,
        (None, Some(_)) => false,
        _ => true,
    };
    let regions_grow = old.regions.is_empty()
        || new.regions.is_empty()
        || old
            .regions
            .iter()
            .all(|region| new.regions.contains(region));
    let hosts_grow = match (&old.hosts, &new.hosts) {
        (Some(old), Some(new)) => old
            .fixed
            .iter()
            .all(|host| new.fixed.iter().any(|next| next.id == host.id)),
        (Some(old), None) => old.fixed.is_empty(),
        _ => true,
    };
    if !(allowed_grows && banned_shrinks && parts_grow && regions_grow && hosts_grow) {
        return Err(fail(
            id,
            format!(
                "{name}: the carried board must stay legal; allowed parts, the part limit, fixed hosts and regions can only grow, and banned parts can only shrink"
            ),
        ));
    }
    Ok(())
}

fn check_english(id: &str, spec: &ChallengeSpec, text: &ChallengeText) -> Result<()> {
    for (field, value, max) in [
        ("title", &text.title, TITLE_MAX),
        ("brief", &text.brief, BRIEF_MAX),
        ("focus", &text.focus, FOCUS_MAX),
        ("burnIn", &text.burn_in, BURN_IN_MAX),
    ] {
        if value.trim().is_empty() || value.chars().count() > max {
            return Err(fail(
                id,
                format!("en {field} is empty or longer than {max} characters"),
            ));
        }
    }
    if text.attribution != ATTRIBUTION {
        return Err(fail(
            id,
            format!("en attribution must be \"{ATTRIBUTION}\""),
        ));
    }
    for stage in &spec.stages {
        let words = &text.stages[&stage.id];
        if !words.concept_card.chars().any(|c| c.is_ascii_digit()) {
            return Err(fail(
                id,
                format!(
                    "en {}: the concept card needs one number (one claim, one number, one effect)",
                    stage.id
                ),
            ));
        }
    }
    Ok(())
}

fn check_locale(id: &str, locale: &str, spec: &ChallengeSpec, text: &ChallengeText) -> Result<()> {
    let stage_ids: BTreeSet<_> = spec.stages.iter().map(|stage| stage.id.as_str()).collect();
    if text
        .stages
        .keys()
        .map(String::as_str)
        .collect::<BTreeSet<_>>()
        != stage_ids
    {
        return Err(fail(
            id,
            format!("{locale}: stage text IDs must match the challenge stages"),
        ));
    }
    if [
        &text.title,
        &text.brief,
        &text.focus,
        &text.burn_in,
        &text.attribution,
    ]
    .iter()
    .any(|value| value.trim().is_empty())
    {
        return Err(fail(
            id,
            format!("{locale}: title, brief, focus, burnIn and attribution are required"),
        ));
    }
    for stage in &spec.stages {
        cogore_content::validate::validate_level_text(&stage.level, &text.stages[&stage.id])
            .map_err(|error| fail(id, format!("{locale} {}: {error}", stage.id)))?;
    }
    cogore_content::validate::lint_text_value(&serde_json::to_value(text)?)
        .map_err(|error| fail(id, format!("{locale}: {error}")))?;
    Ok(())
}

/// English is required. Another requested locale is checked when its file exists.
/// A missing translation is listed; the release gate requires all 11 locales.
pub fn check_text(source: &Source, spec: &ChallengeSpec, locales: &[&str]) -> Result<CheckedText> {
    let id = spec.id.as_str();
    let file = |locale: &str| {
        source
            .content
            .join("text")
            .join(locale)
            .join("challenges")
            .join(format!("{id}.json"))
    };
    if !file("en").is_file() {
        return Err(fail(
            id,
            "packages/content/text/en/challenges/<id>.json does not exist",
        ));
    }
    let english: ChallengeText = read_json(&file("en")).map_err(|error| fail(id, error))?;
    check_locale(id, "en", spec, &english)?;
    check_english(id, spec, &english)?;
    let english_value = serde_json::to_value(&english)?;
    let mut texts = BTreeMap::new();
    let mut missing = vec![];
    for locale in locales {
        if !LOCALES.contains(locale) {
            return Err(fail(id, format!("unknown locale {locale}")));
        }
        let locale_enum: Locale = serde_json::from_value(serde_json::json!(locale))?;
        if texts.contains_key(&locale_enum) || missing.iter().any(|name| name == locale) {
            return Err(fail(id, format!("duplicate challenge locale {locale}")));
        }
        if *locale == "en" {
            texts.insert(locale_enum, english.clone());
            continue;
        }
        if !file(locale).is_file() {
            missing.push((*locale).to_owned());
            continue;
        }
        let text: ChallengeText = read_json(&file(locale)).map_err(|error| fail(id, error))?;
        validate_translation(&english_value, &serde_json::to_value(&text)?, locale)
            .map_err(|error| fail(id, error))?;
        check_locale(id, locale, spec, &text)?;
        texts.insert(locale_enum, text);
    }
    if texts.is_empty() {
        return Err(fail(id, "no requested locale has challenge text"));
    }
    Ok(CheckedText { texts, missing })
}

/// Structure and text only. The simulator does not run.
pub fn lint(source: &Source, id: &str, locales: &[&str]) -> Result<(LoadedChallenge, CheckedText)> {
    let challenge = load(source, id)?;
    let text = check_text(source, &challenge.spec, locales)?;
    Ok((challenge, text))
}

fn level(challenge: &LoadedChallenge, index: usize) -> LoadedLevel {
    LoadedLevel {
        path: challenge.path.clone(),
        spec: challenge.spec.stages[index].level.clone(),
    }
}

fn run(
    source: &Source,
    level: &LevelSpec,
    board: BoardSnapshot,
    par: Option<&ParValues>,
) -> Result<std::result::Result<SimOutput, SimError>> {
    if path_stage::is_path(level) {
        return path_stage::run(source, level, board, par);
    }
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
    }))
}

fn postmortem(output: &SimOutput) -> String {
    serde_json::to_string(&output.postmortem).unwrap_or_default()
}

fn load_board(
    source: &Source,
    challenge: &LoadedChallenge,
    index: usize,
    reference: &BoardReference,
) -> Result<BoardSnapshot> {
    source
        .load_board(&level(challenge, index), reference)
        .map_err(|error| fail(&challenge.spec.id, format!("{}: {error}", reference.board)))
}

/// Run every native check and assemble a local development challenge.
pub fn build(source: &Source, id: &str, locales: &[&str]) -> Result<ValidatedChallenge> {
    let extended = path_stage::source_for(source, id)?;
    let source = extended.as_ref().unwrap_or(source);
    let (challenge, text) = lint(source, id, locales)?;
    let spec = &challenge.spec;
    let mut rejected_boards = vec![];
    // Each stage asks for new work: the reference that solved the stage before must
    // be a legal board here, and it must fail. This is the cheapest check, so it runs first.
    for index in 1..spec.stages.len() {
        let before = &spec.stages[index - 1];
        let stage = &spec.stages[index];
        let board = carry(
            &load_board(source, &challenge, index - 1, &before.level.reference)?,
            &stage.level.given,
        );
        match run(source, &stage.level, board, None)? {
            Err(SimError::Invalid(reason)) => {
                return Err(fail(
                    id,
                    format!(
                        "{}: the carried {} reference is not a legal board here: {reason}",
                        stage.id, before.id
                    ),
                ));
            }
            Err(error) => return Err(error.into()),
            Ok(output) if output.report.pass => {
                return Err(fail(
                    id,
                    format!(
                        "{}: the carried {} reference already passes; the stage adds no new work",
                        stage.id, before.id
                    ),
                ));
            }
            Ok(output) => rejected_boards.push(RejectedBoard {
                stage: stage.id.clone(),
                kind: "carried",
                error: None,
                report: Some(output),
            }),
        }
    }
    let mut proofs: BTreeMap<String, Evidence> = BTreeMap::new();
    let mut stages = BTreeMap::new();
    for (index, stage) in spec.stages.iter().enumerate() {
        let proof = if path_stage::is_path(&stage.level) {
            path_stage::validate(source, &level(&challenge, index))
        } else {
            verify::validate_level_runs(source, &level(&challenge, index))
        }
        .map_err(|error| fail(id, format!("{}: {error}", stage.id)))?;
        stages.insert(
            stage.id.clone(),
            BuiltLevel {
                spec: stage.level.clone(),
                par: proof.par.clone(),
                // The player starts with given, then carries the current board.
                // Reference and naive solutions are local author evidence only.
                boards: BTreeMap::new(),
            },
        );
        proofs.insert(stage.id.clone(), proof);
    }
    // Stages that share one given board form a segment: the board only grew
    // between them. The last designs of a segment must still pass each stage of
    // that segment with the last limits. A stage that adds given items starts a
    // new segment, because the system changed shape. The final segment also runs
    // the burn-in: the final level with the burn-in seed and events.
    let last = spec.stages.len() - 1;
    let burn_in = burn_in_level(spec)?;
    source
        .check_level(&burn_in)
        .map_err(|error| fail(id, format!("burn-in: {error}")))?;
    let mut carried = vec![];
    let mut regressions = vec![];
    let mut start = 0;
    while start < spec.stages.len() {
        let mut end = start;
        while end + 1 < spec.stages.len()
            && same(
                &spec.stages[end + 1].level.given,
                &spec.stages[start].level.given,
            )
        {
            end += 1;
        }
        let owner = &spec.stages[end];
        for (index, reference) in std::iter::once(&owner.level.reference)
            .chain(&owner.level.alternatives)
            .enumerate()
        {
            let name = if index == 0 {
                format!("{} reference", owner.id)
            } else {
                format!("{} alternative {index}", owner.id)
            };
            let board = load_board(source, &challenge, end, reference)?;
            let mut runs = BTreeMap::new();
            for stage in &spec.stages[start..=end] {
                let mut level = stage.level.clone();
                level.limits = owner.level.limits.clone();
                let output = run(source, &level, board.clone(), Some(&proofs[&stage.id].par))?
                    .map_err(|error| {
                        fail(id, format!("the {name} board in {}: {error}", stage.id))
                    })?;
                if !output.report.pass {
                    return Err(fail(
                        id,
                        format!(
                            "the {name} board fails stage {}: {}",
                            stage.id,
                            postmortem(&output)
                        ),
                    ));
                }
                runs.insert(stage.id.clone(), output);
            }
            if end < last {
                regressions.extend(runs.into_iter().map(|(stage, report)| StageRegression {
                    design: name.clone(),
                    stage,
                    report,
                }));
                continue;
            }
            let output = run(
                source,
                &burn_in,
                board.clone(),
                Some(&proofs[&owner.id].par),
            )?
            .map_err(|error| fail(id, format!("the {name} board in the burn-in: {error}")))?;
            if !output.report.pass {
                return Err(fail(
                    id,
                    format!(
                        "the final {name} board fails the burn-in: {}",
                        postmortem(&output)
                    ),
                ));
            }
            carried.push(CarriedDesign {
                name: if index == 0 {
                    "reference".to_owned()
                } else {
                    format!("alternative-{index}")
                },
                board_hash: sha256(&serde_json::to_vec(&cogore_sim::hashed_board(
                    &cogore_content::canonicalize(&board, &source.catalog)?,
                ))?),
                stages: runs,
                burn_in: output,
            });
        }
        start = end + 1;
    }
    let mut evidence = ChallengeEvidence {
        id: id.into(),
        scope: "local development only",
        text_source: "manual text with structural checks",
        translation_qa_approved: false,
        checked_locales: text.texts.keys().copied().collect(),
        missing_locales: text.missing,
        source_hash: sha256(&serde_json::to_vec(spec)?),
        stages: proofs,
        carried,
        rejected_boards,
        route_removals: vec![],
        regressions,
    };
    Ok(ValidatedChallenge {
        resource_catalog: source.catalog.clone(),
        resource_protocols: source.protocols.clone(),
        resource_network: source.network.clone(),
        resource_prices: source.prices.clone(),
        built: BuiltChallenge {
            spec: challenge.spec,
            stages,
        },
        texts: text.texts,
        evidence: {
            evidence.drop_frames();
            evidence
        },
    })
}

/// The burn-in run: the final stage level with the burn-in seed, and the burn-in
/// events after its own events in time order (a stable sort). The level ID stays the
/// ID of the final stage.
pub fn burn_in_level(spec: &ChallengeSpec) -> Result<LevelSpec> {
    let last = spec
        .stages
        .last()
        .ok_or_else(|| fail(&spec.id, "the challenge has no stage"))?;
    let mut burn_in = last.level.clone();
    burn_in.seed = spec.burn_in.seed;
    burn_in.events.extend(spec.burn_in.events.iter().cloned());
    burn_in.events.sort_by(|a, b| {
        a.at()
            .partial_cmp(&b.at())
            .unwrap_or(std::cmp::Ordering::Equal)
    });
    Ok(burn_in)
}

/// The suffix of the level ID of a Path burn-in, such as training-cluster-burn-in.
pub const BURN_IN_SUFFIX: &str = "-burn-in";

/// The burn-in of a challenge whose final stage is a Path level, as one level with the
/// ID `<challenge>-burn-in`: the web runs it from its own checked Path pack. It also
/// gives the ID of the final stage (s4), whose Path source and board policy it uses.
/// Other IDs and challenges with a normal final stage give `None`.
pub fn path_burn_in(source: &Source, id: &str) -> Result<Option<(LoadedLevel, String)>> {
    let Some(challenge) = id.strip_suffix(BURN_IN_SUFFIX) else {
        return Ok(None);
    };
    if challenge == "work-queue" || !expected::CHALLENGES.contains(&challenge) {
        return Ok(None);
    }
    let path = source
        .content
        .join("challenges")
        .join(format!("{challenge}.json"));
    if !path.is_file() {
        return Ok(None);
    }
    let Some(extended) = path_stage::source_for(source, challenge)? else {
        return Ok(None);
    };
    let spec = extended.challenge_draft(challenge)?;
    let Some(last) = spec.stages.last() else {
        return Ok(None);
    };
    if !path_stage::is_path(&last.level) {
        return Ok(None);
    }
    let stage = last.id.clone();
    let mut level = burn_in_level(&spec)?;
    level.id = id.to_owned();
    extended.check_level(&level)?;
    Ok(Some((LoadedLevel { path, spec: level }, stage)))
}

/// Load one stage, such as url-shortener-s2, for an author run.
/// This reads the challenge file without the challenge rules, so a stage can run
/// while the challenge is still in work. It grants no validation.
pub fn author_stage(source: &Source, id: &str) -> Result<Option<LoadedLevel>> {
    if let Some((level, _)) = path_burn_in(source, id)? {
        return Ok(Some(level));
    }
    let Some((challenge, stage)) = id.rsplit_once('-') else {
        return Ok(None);
    };
    if challenge == "work-queue"
        || !expected::CHALLENGES.contains(&challenge)
        || !stage.starts_with('s')
    {
        return Ok(None);
    }
    let path = source
        .content
        .join("challenges")
        .join(format!("{challenge}.json"));
    if !path.is_file() {
        return Ok(None);
    }
    let extended = path_stage::source_for(source, challenge)?;
    let source = extended.as_ref().unwrap_or(source);
    let spec = source.challenge_draft(challenge)?;
    let level = spec
        .stages
        .iter()
        .find(|candidate| candidate.id == stage)
        .map(|candidate| candidate.level.clone())
        .ok_or_else(|| format!("{challenge} has no stage {stage}"))?;
    source.check_level(&level)?;
    Ok(Some(LoadedLevel { path, spec: level }))
}
