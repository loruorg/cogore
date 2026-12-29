//! Concept pages (`/learn/{id}`) and comparison pages (`/vs/{a}-vs-{b}`): the build
//! results that a pack carries, and the author checks that need no files.
use crate::{
    BoardSnapshot, ComparisonSpec, ComparisonText, ConceptId, ConceptSpec, ConceptText,
    InteractiveControl, Metric, expected,
};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};
use ts_rs::TS;

/// One simulator run of a concept or comparison board. Only the pack build writes it.
#[derive(Clone, Debug, Serialize, Deserialize, JsonSchema, TS)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct BoardRun {
    pub board: BoardSnapshot,
    pub pass: bool,
    pub p50_ms: f64,
    pub p99_ms: f64,
    pub cost_usd_month: f64,
    pub parts: u32,
    /// Error rate of the primary traffic class, 0 to 1.
    pub error_rate: f64,
    pub availability: f64,
    pub targets: Vec<RunTarget>,
    /// The level rules that the board breaks, by limit kind (`hostCapacity`, `budget`).
    #[serde(default)]
    pub failed_limits: Vec<String>,
}

/// One target of a run, as the simulator measured it.
#[derive(Clone, Debug, Serialize, Deserialize, JsonSchema, TS)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct RunTarget {
    pub metric: Metric,
    #[serde(default)]
    pub class: Option<String>,
    pub measured: f64,
    #[serde(default)]
    pub min: Option<f64>,
    #[serde(default)]
    pub max: Option<f64>,
    pub pass: bool,
}

/// Two runs on the same traffic. On a concept page `a` is the board without the
/// mechanism (the naive board) and `b` is the board with it (the reference board).
/// In a comparison case `a` and `b` are the two choices.
#[derive(Clone, Debug, Serialize, Deserialize, JsonSchema, TS)]
#[serde(deny_unknown_fields)]
pub struct BoardPair {
    pub a: BoardRun,
    pub b: BoardRun,
}

/// A failed author check of a concept or comparison.
#[derive(Clone, Debug, PartialEq, Eq, thiserror::Error)]
#[error("{id}: {message}")]
pub struct ConceptError {
    pub id: String,
    pub message: String,
}

fn fail(id: &str, message: impl Into<String>) -> Result<(), ConceptError> {
    Err(ConceptError {
        id: id.to_owned(),
        message: message.into(),
    })
}

fn check(id: &str, ok: bool, message: &str) -> Result<(), ConceptError> {
    if ok { Ok(()) } else { fail(id, message) }
}

pub fn valid_page_id(value: &str) -> bool {
    (1..=64).contains(&value.len())
        && value
            .bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
        && !value.starts_with('-')
        && !value.ends_with('-')
        && !value.contains("--")
}

fn label_key(value: &str) -> bool {
    let mut bytes = value.bytes();
    bytes.next().is_some_and(|b| b.is_ascii_lowercase())
        && bytes.all(|b| b.is_ascii_alphanumeric())
        && value.len() <= 32
}

fn distinct(values: &[String]) -> bool {
    values.iter().collect::<BTreeSet<_>>().len() == values.len()
}

/// The core taxonomy ID, when `id` is one of the 40 core concepts.
pub fn core_concept(id: &str) -> Option<ConceptId> {
    ConceptId::ALL
        .iter()
        .copied()
        .find(|core| core.as_str() == id)
}

/// The taxonomy ID that the levels of a concept page must teach: the page itself for a
/// core page, else its parent.
pub fn taught_concept(concept: &ConceptSpec) -> &str {
    concept.parent.as_deref().unwrap_or(&concept.id)
}

fn level_teaches(level: &str, concept: &str) -> Option<bool> {
    expected::LEVELS
        .iter()
        .find(|row| row.id == level)
        .map(|row| row.concepts.contains(&concept))
}

/// Checks one concept spec against the set of concept pages and comparisons. The file
/// checks (boards, number sources, runs) are in the content tool.
pub fn validate_concept(
    concept: &ConceptSpec,
    concepts: &BTreeSet<String>,
    comparisons: &BTreeMap<String, ComparisonSpec>,
) -> Result<(), ConceptError> {
    let id = concept.id.as_str();
    check(
        id,
        valid_page_id(id),
        "the ID must use lowercase ASCII, digits and single hyphens",
    )?;
    match (core_concept(id), concept.parent.as_deref()) {
        (Some(_), None) => {}
        (Some(_), Some(_)) => fail(id, "a core concept page has no parent")?,
        (None, None) => fail(
            id,
            "a sub-concept page needs a parent from the 40 taxonomy IDs",
        )?,
        (None, Some(parent)) => check(
            id,
            core_concept(parent).is_some(),
            "the parent must be one of the 40 taxonomy IDs",
        )?,
    }
    let taught = taught_concept(concept);
    check(
        id,
        (1..=8).contains(&concept.related.len())
            && distinct(&concept.related)
            && concept
                .related
                .iter()
                .all(|other| other != id && concepts.contains(other)),
        "related needs 1 to 8 distinct other concept pages that exist",
    )?;
    check(
        id,
        (1..=48).contains(&concept.levels.len()) && distinct(&concept.levels),
        "levels needs 1 to 48 distinct level IDs",
    )?;
    for level in &concept.levels {
        match level_teaches(level, taught) {
            None => fail(id, format!("level {level} is not a campaign level"))?,
            Some(false) => fail(id, format!("level {level} does not teach {taught}"))?,
            Some(true) => {}
        }
    }
    check(
        id,
        distinct(&concept.comparisons),
        "comparisons must be distinct",
    )?;
    for other in &concept.comparisons {
        let Some(comparison) = comparisons.get(other) else {
            return fail(id, format!("comparison {other} does not exist"));
        };
        check(
            id,
            comparison.concepts.iter().any(|value| value == id),
            "each listed comparison must list this concept too",
        )?;
    }
    check(
        id,
        (1..=8).contains(&concept.numbers.len()),
        "numbers needs 1 to 8 rows",
    )?;
    let mut keys = BTreeSet::new();
    for number in &concept.numbers {
        check(
            id,
            label_key(&number.label) && keys.insert(number.label.as_str()),
            "each number label is a distinct key such as ramRead",
        )?;
        check(
            id,
            number.value.is_finite()
                && !number.unit.trim().is_empty()
                && number.unit.chars().count() <= 16,
            "each number needs a finite value and a unit of at most 16 characters",
        )?;
        check(
            id,
            !matches!(number.label.as_str(), "without" | "with"),
            "number labels cannot use the board state keys without and with",
        )?;
    }
    let board = &concept.mini_board;
    check(
        id,
        board.spec.lab.is_none(),
        "the mini board must use the fluid simulator: no lab",
    )?;
    check(
        id,
        board.spec.concepts.iter().any(|value| value == taught),
        "the mini board level must teach the concept",
    )?;
    match &board.interactive {
        InteractiveControl::Toggle { target } => check(
            id,
            !target.trim().is_empty(),
            "the toggle needs the ID of the part that makes the difference",
        )?,
        _ => fail(
            id,
            "only the toggle control is built: it shows the naive and the reference board",
        )?,
    }
    check(
        id,
        concept.measured.is_none(),
        "measured runs come from the build; remove them from the source",
    )
}

fn no_em_dash(id: &str, values: &[&str]) -> Result<(), ConceptError> {
    check(
        id,
        values.iter().all(|value| !value.contains('\u{2014}')),
        "copy cannot use the em dash",
    )?;
    check(
        id,
        values.iter().all(|value| !value.contains('!')),
        "copy cannot use exclamation marks",
    )
}

/// Sentence ends: a period, question mark or colon line end that a space or the end
/// of the text follows. Decimal points do not count.
fn sentences(text: &str) -> usize {
    let chars: Vec<char> = text.trim().chars().collect();
    chars
        .iter()
        .enumerate()
        .filter(|(index, c)| {
            matches!(c, '.' | '?') && chars.get(index + 1).is_none_or(|next| next.is_whitespace())
        })
        .count()
}

fn length(value: &str) -> usize {
    value.chars().count()
}

/// Checks the text of one concept page in any locale.
pub fn validate_concept_text(
    concept: &ConceptSpec,
    text: &ConceptText,
) -> Result<(), ConceptError> {
    let id = concept.id.as_str();
    check(
        id,
        (1..=40).contains(&length(&text.title)),
        "the title needs 1 to 40 characters",
    )?;
    check(
        id,
        (1..=300).contains(&length(&text.definition))
            && (2..=3).contains(&sentences(&text.definition)),
        "the definition needs 2 or 3 sentences and at most 300 characters",
    )?;
    check(
        id,
        text.definition.chars().any(|c| c.is_ascii_digit()),
        "the definition needs a number: one claim, one number, one effect",
    )?;
    check(
        id,
        (1..=250).contains(&text.body.split_whitespace().count()),
        "the body needs 1 to 250 words",
    )?;
    check(
        id,
        (1..=160).contains(&length(&text.numbers_caption)),
        "the numbers caption needs 1 to 160 characters",
    )?;
    check(
        id,
        (120..=155).contains(&length(&text.description)),
        "the description needs 120 to 155 characters",
    )?;
    let mut wanted: BTreeSet<&str> = concept
        .numbers
        .iter()
        .map(|number| number.label.as_str())
        .collect();
    wanted.extend(["without", "with"]);
    let present: BTreeSet<&str> = text.labels.keys().map(String::as_str).collect();
    check(
        id,
        wanted == present,
        "labels needs one name for each number label, plus without and with",
    )?;
    check(
        id,
        text.labels
            .values()
            .all(|value| (1..=60).contains(&length(value))),
        "each label needs 1 to 60 characters",
    )?;
    let mut copy = vec![
        text.title.as_str(),
        &text.definition,
        &text.body,
        &text.numbers_caption,
        &text.description,
    ];
    copy.extend(text.labels.values().map(String::as_str));
    no_em_dash(id, &copy)
}

/// Checks one comparison spec against the set of concept pages.
pub fn validate_comparison(
    comparison: &ComparisonSpec,
    concepts: &BTreeSet<String>,
) -> Result<(), ConceptError> {
    let id = comparison.id.as_str();
    check(
        id,
        valid_page_id(&comparison.a)
            && valid_page_id(&comparison.b)
            && comparison.a != comparison.b,
        "a and b need two different IDs",
    )?;
    check(
        id,
        comparison.id == format!("{}-vs-{}", comparison.a, comparison.b),
        "the ID must be {a}-vs-{b}",
    )?;
    check(
        id,
        (1..=4).contains(&comparison.concepts.len())
            && distinct(&comparison.concepts)
            && comparison
                .concepts
                .iter()
                .all(|concept| concepts.contains(concept)),
        "concepts needs 1 to 4 distinct concept pages that exist",
    )?;
    check(
        id,
        (1..=8).contains(&comparison.levels.len())
            && distinct(&comparison.levels)
            && comparison
                .levels
                .iter()
                .all(|level| expected::LEVELS.iter().any(|row| row.id == level)),
        "levels needs 1 to 8 distinct campaign levels; the first one is the Play link",
    )?;
    let Some(base) = &comparison.base else {
        return fail(id, "base needs the scenario level spec of the cases");
    };
    check(
        id,
        base.lab.is_none()
            && base.choose.is_none()
            && base.estimate.is_none()
            && base.order_puzzle.is_none()
            && base.survive.is_none(),
        "the base scenario must be a fluid board task: no lab and no answer puzzle",
    )?;
    check(
        id,
        (1..=4).contains(&comparison.cases.len()),
        "cases needs 1 to 4 cases",
    )?;
    let mut cases = BTreeSet::new();
    for case in &comparison.cases {
        check(
            id,
            valid_page_id(&case.id) && cases.insert(case.id.as_str()),
            "each case needs a distinct lowercase ID",
        )?;
        check(
            id,
            (1..=6).contains(&case.targets.len()),
            "each case needs 1 to 6 targets",
        )?;
        check(
            id,
            !case.board_a.board.is_empty()
                && !case.board_b.board.is_empty()
                && case.board_a.board != case.board_b.board,
            "each case needs two different board files",
        )?;
        check(
            id,
            case.measured.is_none(),
            "measured runs come from the build; remove them from the source",
        )?;
    }
    Ok(())
}

/// Checks the text of one comparison page in any locale.
pub fn validate_comparison_text(
    comparison: &ComparisonSpec,
    text: &ComparisonText,
) -> Result<(), ConceptError> {
    let id = comparison.id.as_str();
    check(
        id,
        (1..=60).contains(&length(&text.title)),
        "the title needs 1 to 60 characters",
    )?;
    check(
        id,
        (1..=300).contains(&length(&text.summary))
            && text.summary.chars().any(|c| c.is_ascii_digit()),
        "the summary needs at most 300 characters and a number",
    )?;
    check(
        id,
        (120..=155).contains(&length(&text.description)),
        "the description needs 120 to 155 characters",
    )?;
    check(
        id,
        ["a", "b"].iter().all(|key| {
            text.labels
                .get(*key)
                .is_some_and(|value| (1..=40).contains(&length(value)))
        }),
        "labels needs the names a and b, 1 to 40 characters each",
    )?;
    let wanted: BTreeSet<&str> = comparison
        .cases
        .iter()
        .map(|case| case.id.as_str())
        .collect();
    let present: BTreeSet<&str> = text.cases.keys().map(String::as_str).collect();
    check(
        id,
        wanted == present,
        "cases needs one sentence for each case ID",
    )?;
    check(
        id,
        text.cases
            .values()
            .all(|value| (1..=240).contains(&length(value))),
        "each case text needs 1 to 240 characters",
    )?;
    let mut copy = vec![text.title.as_str(), &text.summary, &text.description];
    copy.extend(text.labels.values().map(String::as_str));
    copy.extend(text.cases.values().map(String::as_str));
    no_em_dash(id, &copy)
}

/// The concept map gives every concept label of the campaign a concept page.
pub fn validate_concept_map(
    map: &BTreeMap<String, String>,
    concepts: &BTreeSet<String>,
) -> Result<(), ConceptError> {
    for row in expected::LEVELS {
        for label in row.concepts {
            if !map.get(*label).is_some_and(|page| concepts.contains(page)) {
                return fail("concept-map", format!("label {label} has no concept page"));
            }
        }
    }
    check(
        "concept-map",
        map.values().all(|page| concepts.contains(page)),
        "every mapped page must exist",
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sentence_count_ignores_decimal_points() {
        assert_eq!(sentences("A read takes 0.5 ms. It adds up."), 2);
        assert_eq!(sentences("One. Two? Three."), 3);
        assert_eq!(sentences("No end"), 0);
    }

    #[test]
    fn page_ids_and_label_keys() {
        assert!(valid_page_id("cache-aside-vs-write-through"));
        assert!(!valid_page_id("Cache"));
        assert!(!valid_page_id("a--b"));
        assert!(label_key("ramRead"));
        assert!(!label_key("ram-read"));
        assert_eq!(core_concept("caching"), Some(ConceptId::Caching));
        assert_eq!(core_concept("cache-aside"), None);
    }
}
