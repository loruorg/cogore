//! Concept pages (`/learn/{id}`) and comparison pages (`/vs/{a}-vs-{b}`): load the
//! source files, check them, run their boards in the simulator and give the pack its
//! concept and comparison maps.
//!
//! Files:
//! - `concepts/<id>.json` (`ConceptSpec`) and `concepts/boards/<board>.json`;
//! - `comparisons/<a>-vs-<b>.json` (`ComparisonSpec`) and `comparisons/boards/<board>.json`;
//! - `concept-map.json`: every campaign concept label to a concept page;
//! - `text/<locale>/concepts/<id>.json` and `text/<locale>/comparisons/<id>.json`.
use crate::{
    Result,
    source::{Source, json_files, read_json},
    verify::simulator,
};
use cogore_content::{concept, *};
use cogore_sim::{SimInput, SimOptions};
use serde::de::DeserializeOwned;
use std::{
    collections::{BTreeMap, BTreeSet},
    path::{Path, PathBuf},
};

/// The concept and comparison specs of the source, by ID.
#[derive(Clone, Default)]
pub struct Pages {
    pub concepts: BTreeMap<String, ConceptSpec>,
    pub comparisons: BTreeMap<String, ComparisonSpec>,
}

impl Pages {
    pub fn is_empty(&self) -> bool {
        self.concepts.is_empty() && self.comparisons.is_empty()
    }
}

/// What the checks found, for the command output.
#[derive(Clone, Debug, Default, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Summary {
    pub core_concepts: usize,
    pub sub_concepts: usize,
    pub comparisons: usize,
    pub cases: usize,
    pub runs: usize,
    /// Locales other than English that have no text file yet, by page ID.
    pub missing_locales: BTreeMap<String, Vec<String>>,
    /// One line per measured board pair: page, case, and both runs in short form.
    pub results: Vec<String>,
    /// Every failed check. The command fails when this is not empty.
    pub errors: Vec<String>,
}

fn load_specs<T: DeserializeOwned>(
    folder: &Path,
    id: impl Fn(&T) -> &str,
) -> Result<BTreeMap<String, T>> {
    let mut specs = BTreeMap::new();
    for path in json_files(folder)? {
        let stem = path
            .file_stem()
            .and_then(|stem| stem.to_str())
            .ok_or("Invalid page file name")?
            .to_owned();
        if stem == "taxonomy" {
            continue;
        }
        let spec: T = read_json(&path)?;
        if id(&spec) != stem {
            return Err(format!("{}: the ID must match the file name", path.display()).into());
        }
        specs.insert(stem, spec);
    }
    Ok(specs)
}

/// Reads every concept and comparison spec. A source without pages gives empty maps.
pub fn load(source: &Source) -> Result<Pages> {
    Ok(Pages {
        concepts: load_specs(&source.content.join("concepts"), |spec: &ConceptSpec| {
            &spec.id
        })?,
        comparisons: load_specs(
            &source.content.join("comparisons"),
            |spec: &ComparisonSpec| &spec.id,
        )?,
    })
}

fn board(source: &Source, kind: &str, reference: &BoardReference) -> Result<BoardSnapshot> {
    let folder = source.content.join(kind).join("boards").canonicalize()?;
    let path = folder
        .join(&reference.board)
        .canonicalize()
        .map_err(|error| format!("{kind}/boards/{}: {error}", reference.board))?;
    if !path.starts_with(&folder) {
        return Err(format!("{}: the board path leaves {kind}/boards", reference.board).into());
    }
    let snapshot: BoardSnapshot = read_json(&path)?;
    canonicalize(&snapshot, &source.catalog)?;
    Ok(snapshot)
}

fn text_path(source: &Source, kind: &str, locale: &str, id: &str) -> PathBuf {
    source
        .content
        .join("text")
        .join(locale)
        .join(kind)
        .join(format!("{id}.json"))
}

/// The value at a number source such as `part:cache.redis#/latency/median`.
fn source_value(source: &Source, physics: &serde_json::Value, pointer: &str) -> Result<f64> {
    let (document, path) = pointer
        .split_once('#')
        .ok_or_else(|| format!("number source {pointer} needs a # and a JSON pointer"))?;
    let value = match document.split_once(':') {
        Some(("part", id)) => serde_json::to_value(
            source
                .catalog
                .parts
                .get(id)
                .ok_or_else(|| format!("number source {pointer}: unknown part"))?,
        )?,
        Some(("price", version)) => serde_json::to_value(
            source
                .prices
                .get(version)
                .ok_or_else(|| format!("number source {pointer}: unknown price table"))?,
        )?,
        None if document == "network" => serde_json::to_value(&source.network)?,
        None if document == "protocols" => serde_json::to_value(&source.protocols)?,
        None if document == "physics" => physics.clone(),
        _ => {
            return Err(format!(
                "number source {pointer}: use part:<id>, price:<version>, network, protocols or physics"
            )
            .into());
        }
    };
    value
        .pointer(path)
        .and_then(serde_json::Value::as_f64)
        .ok_or_else(|| format!("number source {pointer} is not a number").into())
}

fn close(a: f64, b: f64) -> bool {
    (a - b).abs() <= 1e-9 * a.abs().max(b.abs()).max(1.0)
}

/// Structure, text, number sources, boards and the concept map. No simulator run.
/// English text is required; another locale is checked when its file exists. Each
/// failed check adds one line to `summary.errors`.
pub fn check(source: &Source, pages: &Pages, locales: &[&str]) -> Result<Summary> {
    let mut summary = Summary::default();
    if pages.is_empty() {
        return Ok(summary);
    }
    let ids: BTreeSet<String> = pages.concepts.keys().cloned().collect();
    let physics: serde_json::Value = read_json(&source.content.join("catalog/physics.json"))?;
    for concept in pages.concepts.values() {
        if let Err(error) = check_concept(
            source,
            pages,
            &ids,
            &physics,
            locales,
            &mut summary,
            concept,
        ) {
            summary.errors.push(error.to_string());
        }
        if concept.parent.is_some() {
            summary.sub_concepts += 1;
        } else {
            summary.core_concepts += 1;
        }
    }
    for comparison in pages.comparisons.values() {
        if let Err(error) = check_comparison(source, pages, &ids, locales, &mut summary, comparison)
        {
            summary.errors.push(error.to_string());
        }
        summary.cases += comparison.cases.len();
    }
    summary.comparisons = pages.comparisons.len();
    let map: Result<BTreeMap<String, String>> = read_json(&source.content.join("concept-map.json"));
    match map {
        Ok(map) => {
            if let Err(error) = concept::validate_concept_map(&map, &ids) {
                summary.errors.push(error.to_string());
            }
        }
        Err(error) => summary.errors.push(error.to_string()),
    }
    Ok(summary)
}

fn check_concept(
    source: &Source,
    pages: &Pages,
    ids: &BTreeSet<String>,
    physics: &serde_json::Value,
    locales: &[&str],
    summary: &mut Summary,
    concept: &ConceptSpec,
) -> Result<()> {
    concept::validate_concept(concept, ids, &pages.comparisons)?;
    source
        .check_level(&concept.mini_board.spec)
        .map_err(|error| format!("{}: mini board: {error}", concept.id))?;
    let spec = &concept.mini_board.spec;
    let without = board(source, "concepts", &spec.naive)?;
    let with = board(source, "concepts", &spec.reference)?;
    if let InteractiveControl::Toggle { target } = &concept.mini_board.interactive
        && !without
            .parts
            .iter()
            .chain(&with.parts)
            .any(|part| &part.id == target)
    {
        return Err(format!(
            "{}: the toggle target is not a part on the boards",
            concept.id
        )
        .into());
    }
    for number in &concept.numbers {
        if let Some(pointer) = &number.source {
            let value = source_value(source, physics, pointer)
                .map_err(|error| format!("{}: {error}", concept.id))?;
            if !close(value, number.value) {
                return Err(format!(
                    "{}: number {} is {} but its source has {value}",
                    concept.id, number.label, number.value
                )
                .into());
            }
        }
    }
    check_texts(
        source,
        "concepts",
        &concept.id,
        locales,
        summary,
        |text: &ConceptText| concept::validate_concept_text(concept, text),
    )
}

fn check_comparison(
    source: &Source,
    pages: &Pages,
    ids: &BTreeSet<String>,
    locales: &[&str],
    summary: &mut Summary,
    comparison: &ComparisonSpec,
) -> Result<()> {
    concept::validate_comparison(comparison, ids)?;
    for other in &comparison.concepts {
        if !pages.concepts[other].comparisons.contains(&comparison.id) {
            return Err(format!(
                "{}: concept {other} must list this comparison",
                comparison.id
            )
            .into());
        }
    }
    let base = comparison.base.as_ref().ok_or("Missing base")?;
    source
        .check_level(base)
        .map_err(|error| format!("{}: base: {error}", comparison.id))?;
    for case in &comparison.cases {
        source
            .check_level(&case_spec(base, case))
            .map_err(|error| format!("{}/{}: {error}", comparison.id, case.id))?;
        board(source, "comparisons", &case.board_a)?;
        board(source, "comparisons", &case.board_b)?;
    }
    check_texts(
        source,
        "comparisons",
        &comparison.id,
        locales,
        summary,
        |text: &ComparisonText| concept::validate_comparison_text(comparison, text),
    )
}

fn check_texts<T: DeserializeOwned>(
    source: &Source,
    kind: &str,
    id: &str,
    locales: &[&str],
    summary: &mut Summary,
    validate: impl Fn(&T) -> std::result::Result<(), concept::ConceptError>,
) -> Result<()> {
    for locale in std::iter::once("en").chain(locales.iter().copied().filter(|l| *l != "en")) {
        let path = text_path(source, kind, locale, id);
        if locale != "en" && !path.exists() {
            summary
                .missing_locales
                .entry(id.to_owned())
                .or_default()
                .push(locale.to_owned());
            continue;
        }
        let text: T = read_json(&path)?;
        validate(&text).map_err(|error| format!("{locale}: {error}"))?;
    }
    Ok(())
}

/// The scenario of one case: the base spec with the traffic and targets of the case.
fn case_spec(base: &LevelSpec, case: &ComparisonCase) -> LevelSpec {
    let mut spec = base.clone();
    spec.traffic = case.traffic.clone();
    spec.targets = case.targets.clone();
    spec
}

fn run(source: &Source, spec: &LevelSpec, board: BoardSnapshot) -> Result<BoardRun> {
    let output = simulator(source, spec)?.run(&SimInput {
        level: spec.clone(),
        board: board.clone(),
        seed: spec.seed,
        answer: None,
        checkpoints: vec![],
        lab: None,
        par: None,
        options: SimOptions {
            visual: false,
            timeline: false,
            ..Default::default()
        },
    })?;
    let report = output.report;
    let primary = report
        .classes
        .iter()
        .find(|class| class.id == spec.traffic.primary_class);
    Ok(BoardRun {
        board,
        pass: report.pass,
        p50_ms: report.p50_ms,
        p99_ms: report.p99_ms,
        cost_usd_month: report.cost_usd_month,
        parts: report.parts,
        error_rate: primary.map_or(0.0, |class| class.error_rate),
        availability: report.availability,
        failed_limits: report
            .limits
            .iter()
            .filter(|limit| !limit.pass)
            .filter_map(|limit| {
                serde_json::to_value(limit.kind)
                    .ok()
                    .and_then(|value| value.as_str().map(str::to_owned))
            })
            .collect(),
        targets: report
            .targets
            .iter()
            .map(|target| RunTarget {
                metric: target.metric,
                class: target.class.clone(),
                measured: target.measured,
                min: target.min,
                max: target.max,
                pass: target.pass,
            })
            .collect(),
    })
}

fn short(run: &BoardRun) -> String {
    let failed: Vec<String> = run
        .targets
        .iter()
        .filter(|target| !target.pass)
        .map(|target| format!("{:?} {:.4}", target.metric, target.measured))
        .collect();
    let mut failed = failed;
    failed.extend(run.failed_limits.iter().map(|kind| format!("limit {kind}")));
    format!(
        "{} p99 {:.1} ms, {:.2} USD/mo, errors {:.4}{}",
        if run.pass { "pass" } else { "FAIL" },
        run.p99_ms,
        run.cost_usd_month,
        run.error_rate,
        if failed.is_empty() {
            String::new()
        } else {
            format!(", failed: {}", failed.join(", "))
        }
    )
}

/// Runs every mini board and comparison case. A mini board shows the concept: the
/// reference board passes and the naive board fails. A comparison shows a difference:
/// in at least one case one choice passes and the other fails. The specs come back
/// with their measured runs, ready for the pack. Each failed run check adds one line
/// to `summary.errors`.
pub fn measure(source: &Source, pages: &Pages, summary: &mut Summary) -> Pages {
    let mut built = pages.clone();
    for concept in built.concepts.values_mut() {
        let spec = &concept.mini_board.spec;
        let pair = (|| -> Result<BoardPair> {
            let a = run(source, spec, board(source, "concepts", &spec.naive)?)?;
            let b = run(source, spec, board(source, "concepts", &spec.reference)?)?;
            Ok(BoardPair { a, b })
        })();
        match pair {
            Ok(pair) => {
                summary.runs += 2;
                summary.results.push(format!(
                    "{}: without: {}; with: {}",
                    concept.id,
                    short(&pair.a),
                    short(&pair.b)
                ));
                if !pair.b.pass || pair.a.pass {
                    summary.errors.push(format!(
                        "{}: the mini board must pass with the reference board and fail with the naive board",
                        concept.id
                    ));
                }
                concept.measured = Some(pair);
            }
            Err(error) => summary.errors.push(format!("{}: {error}", concept.id)),
        }
    }
    for comparison in built.comparisons.values_mut() {
        let Some(base) = comparison.base.clone() else {
            continue;
        };
        let mut differs = false;
        for case in &mut comparison.cases {
            let spec = case_spec(&base, case);
            let pair = (|| -> Result<BoardPair> {
                let a = run(source, &spec, board(source, "comparisons", &case.board_a)?)?;
                let b = run(source, &spec, board(source, "comparisons", &case.board_b)?)?;
                Ok(BoardPair { a, b })
            })();
            match pair {
                Ok(pair) => {
                    summary.runs += 2;
                    summary.results.push(format!(
                        "{}/{}: {}: {}; {}: {}",
                        comparison.id,
                        case.id,
                        comparison.a,
                        short(&pair.a),
                        comparison.b,
                        short(&pair.b)
                    ));
                    differs |= pair.a.pass != pair.b.pass;
                    case.measured = Some(pair);
                }
                Err(error) => summary
                    .errors
                    .push(format!("{}/{}: {error}", comparison.id, case.id)),
            }
        }
        if !differs {
            summary.errors.push(format!(
                "{}: no case shows a difference; one choice must pass and the other fail in at least one case",
                comparison.id
            ));
        }
    }
    built
}

/// Check and measure every page: the build path. It fails on the first list of errors.
pub fn validate(source: &Source, locales: &[&str]) -> Result<(Pages, Summary)> {
    let pages = load(source)?;
    let mut summary = check(source, &pages, locales)?;
    if !summary.errors.is_empty() {
        return Err(format!(
            "Concept pages fail their checks:\n{}",
            summary.errors.join("\n")
        )
        .into());
    }
    let built = measure(source, &pages, &mut summary);
    if !summary.errors.is_empty() {
        return Err(format!(
            "Concept pages fail their runs:\n{}",
            summary.errors.join("\n")
        )
        .into());
    }
    Ok((built, summary))
}

/// The pages of a partial development pack: each page that passes its checks and runs.
/// A page that fails is left out with a warning on stderr, so one draft page does not stop
/// a development build. The release check stays strict (`validate`).
pub fn development(source: &Source, locales: &[&str]) -> Result<(Pages, Summary)> {
    let pages = load(source)?;
    let mut summary = Summary::default();
    if pages.is_empty() {
        return Ok((pages, summary));
    }
    let ids: BTreeSet<String> = pages.concepts.keys().cloned().collect();
    let physics: serde_json::Value = read_json(&source.content.join("catalog/physics.json"))?;
    let mut kept = Pages::default();
    for concept in pages.concepts.values() {
        match check_concept(
            source,
            &pages,
            &ids,
            &physics,
            locales,
            &mut summary,
            concept,
        ) {
            Ok(()) => {
                kept.concepts.insert(concept.id.clone(), concept.clone());
            }
            Err(error) => summary.errors.push(error.to_string()),
        }
    }
    for comparison in pages.comparisons.values() {
        match check_comparison(source, &pages, &ids, locales, &mut summary, comparison) {
            Ok(()) => {
                kept.comparisons
                    .insert(comparison.id.clone(), comparison.clone());
            }
            Err(error) => summary.errors.push(error.to_string()),
        }
    }
    let mut built = measure(source, &kept, &mut summary);
    built.concepts.retain(|_, concept| {
        concept
            .measured
            .as_ref()
            .is_some_and(|pair| pair.b.pass && !pair.a.pass)
    });
    built.comparisons.retain(|_, comparison| {
        comparison.cases.iter().all(|case| case.measured.is_some())
            && comparison.cases.iter().any(|case| {
                case.measured
                    .as_ref()
                    .is_some_and(|pair| pair.a.pass != pair.b.pass)
            })
    });
    for error in &summary.errors {
        eprintln!("Concept page left out of the development pack: {error}");
    }
    summary.core_concepts = built
        .concepts
        .values()
        .filter(|c| c.parent.is_none())
        .count();
    summary.sub_concepts = built.concepts.len() - summary.core_concepts;
    summary.comparisons = built.comparisons.len();
    Ok((built, summary))
}

/// The page texts of one locale. English must exist; another locale includes only the
/// pages that have a text file.
pub fn texts(
    source: &Source,
    pages: &Pages,
    locale: &str,
) -> Result<(
    BTreeMap<String, ConceptText>,
    BTreeMap<String, ComparisonText>,
)> {
    let mut concepts = BTreeMap::new();
    for concept in pages.concepts.values() {
        let path = text_path(source, "concepts", locale, &concept.id);
        if locale == "en" || path.exists() {
            let text: ConceptText = read_json(&path)?;
            concept::validate_concept_text(concept, &text)?;
            concepts.insert(concept.id.clone(), text);
        }
    }
    let mut comparisons = BTreeMap::new();
    for comparison in pages.comparisons.values() {
        let path = text_path(source, "comparisons", locale, &comparison.id);
        if locale == "en" || path.exists() {
            let text: ComparisonText = read_json(&path)?;
            concept::validate_comparison_text(comparison, &text)?;
            comparisons.insert(comparison.id.clone(), text);
        }
    }
    Ok((concepts, comparisons))
}
