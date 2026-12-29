//! Curriculum lints for campaign levels.
//! They apply to campaign content only. Challenges, reserves and retired
//! fixtures keep the structural checks in `validate`.
use crate::{ConceptId, CoreLevelId, LevelSpec, LevelText, LevelType, expected};
use std::collections::BTreeMap;

/// Part of a level that a finding refers to.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LintSource {
    Spec,
    Text,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LintFinding {
    pub level: String,
    pub rule: &'static str,
    pub source: LintSource,
    pub message: String,
}

impl std::fmt::Display for LintFinding {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{} {}: {}", self.level, self.rule, self.message)
    }
}

/// Core briefs are shorter than depth briefs (CUR-14).
pub const CORE_BRIEF_MAX: usize = 180;
/// Estimate bands are 10, 25 and 50 percent (CUR-08).
pub const ESTIMATE_BANDS: [f64; 3] = [0.1, 0.25, 0.5];
/// Each taxonomy id needs at least this many campaign levels (CUR-03).
pub const MIN_LEVELS_PER_CONCEPT: usize = 3;
/// Product and unit names that look like camelCase but are normal copy.
const COPY_WORDS: &[&str] = &[
    "iPhone", "iPhones", "iPad", "iPads", "iCloud", "eBay", "kWh", "mAh",
];

fn finding(level: &str, rule: &'static str, source: LintSource, message: String) -> LintFinding {
    LintFinding {
        level: level.into(),
        rule,
        source,
        message,
    }
}

pub fn is_taxonomy_concept(value: &str) -> bool {
    ConceptId::ALL.iter().any(|id| id.as_str() == value)
}

pub fn is_core_level(id: &str) -> bool {
    CoreLevelId::ALL.iter().any(|core| core.as_str() == id)
}

pub fn a19_title(id: &str) -> Option<&'static str> {
    expected::A19_TITLES
        .iter()
        .find(|(level, _)| *level == id)
        .map(|(_, title)| *title)
}

/// A camelCase or snake_case token in player copy (CUR-05).
pub fn identifier_in_copy(text: &str) -> Option<&str> {
    text.split(|c: char| !(c.is_ascii_alphanumeric() || c == '_'))
        .filter(|word| !word.is_empty() && !COPY_WORDS.contains(word))
        .find(|word| {
            let bytes = word.as_bytes();
            let snake = word.trim_matches('_').contains('_');
            let camel = bytes[0].is_ascii_lowercase()
                && bytes
                    .iter()
                    .position(u8::is_ascii_uppercase)
                    .is_some_and(|i| {
                        bytes[..i]
                            .iter()
                            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit())
                            && bytes.get(i + 1).is_some_and(u8::is_ascii_lowercase)
                    });
            snake || camel
        })
}

/// The first number in a label and the word after it ("Lamport time 3" gives 3).
fn label_number(label: &str) -> Option<(f64, String)> {
    let start = label.find(|c: char| c.is_ascii_digit())?;
    let previous = label[..start].chars().next_back();
    // A digit inside a word ("S256", "HTTP/2", "L1") is a name, not a value.
    if previous.is_some_and(|c| c.is_ascii_alphanumeric() || c == '/') {
        return None;
    }
    let rest = &label[start..];
    let end = rest
        .find(|c: char| !(c.is_ascii_digit() || c == '.' || c == ','))
        .unwrap_or(rest.len());
    let value = rest[..end].trim_end_matches(['.', ',']).replace(',', "");
    let unit = rest[end..]
        .trim_start()
        .split(|c: char| !c.is_ascii_alphanumeric())
        .next()
        .unwrap_or("")
        .to_ascii_lowercase();
    value.parse().ok().map(|n| (n, unit))
}

/// Order labels must not show the value the solution sorts by (CUR-02).
pub fn order_sort_key(solution: &[String], labels: &BTreeMap<String, String>) -> Option<String> {
    let numbers: Vec<_> = solution
        .iter()
        .filter_map(|step| labels.get(step).and_then(|label| label_number(label)))
        .collect();
    if numbers.len() < 2 {
        return None;
    }
    let rising = numbers.windows(2).all(|pair| pair[0].0 < pair[1].0);
    let falling = numbers.windows(2).all(|pair| pair[0].0 > pair[1].0);
    let same_unit = numbers.iter().all(|(_, unit)| *unit == numbers[0].1);
    ((rising || falling) && (numbers.len() >= 3 || same_unit)).then(|| {
        numbers
            .iter()
            .map(|(n, unit)| format!("{n} {unit}").trim().to_owned())
            .collect::<Vec<_>>()
            .join(", ")
    })
}

fn copy_values(text: &LevelText) -> Vec<(String, &str)> {
    let mut values = vec![
        ("title".to_owned(), text.title.as_str()),
        ("brief".to_owned(), text.brief.as_str()),
        ("explanation".to_owned(), text.explanation.as_str()),
        ("concept_card".to_owned(), text.concept_card.as_str()),
    ];
    if let Some(pager) = &text.pager {
        values.push(("pager".to_owned(), pager.as_str()));
    }
    for (index, hint) in text.hints.iter().enumerate() {
        values.push((format!("hints[{index}]"), hint.as_str()));
    }
    for (field, map) in [
        ("options", text.options.as_ref()),
        ("steps", text.steps.as_ref()),
        ("worked", Some(&text.worked)),
    ] {
        for (key, value) in map.into_iter().flatten() {
            values.push((format!("{field}.{key}"), value.as_str()));
        }
    }
    values
}

/// Rules that need one level only.
pub fn lint_level(spec: &LevelSpec, text: &LevelText) -> Vec<LintFinding> {
    let id = spec.id.as_str();
    let mut out = vec![];
    for concept in spec.concepts.iter().filter(|c| !is_taxonomy_concept(c)) {
        out.push(finding(
            id,
            "CUR-03",
            LintSource::Spec,
            format!("concept \"{concept}\" is not a taxonomy id"),
        ));
    }
    if let (Some(puzzle), Some(labels)) = (&spec.order_puzzle, &text.steps)
        && let Some(values) = order_sort_key(&puzzle.solution, labels)
    {
        out.push(finding(
            id,
            "CUR-02",
            LintSource::Text,
            format!("step labels show the sort key in solution order ({values})"),
        ));
    }
    if spec.level_type == LevelType::Fix && text.pager.as_deref().is_none_or(str::is_empty) {
        out.push(finding(
            id,
            "CUR-04",
            LintSource::Text,
            "a Fix level needs its own pager text".into(),
        ));
    }
    for (field, value) in copy_values(text) {
        if let Some(word) = identifier_in_copy(value) {
            out.push(finding(
                id,
                "CUR-05",
                LintSource::Text,
                format!("{field} contains the code identifier \"{word}\""),
            ));
        }
    }
    if let Some(puzzle) = &spec.choose
        && puzzle.options.len() < 3
    {
        out.push(finding(
            id,
            "CUR-06",
            LintSource::Spec,
            format!("Choose needs 3 options, found {}", puzzle.options.len()),
        ));
    }
    if let Some(puzzle) = &spec.estimate
        && puzzle
            .bands
            .iter()
            .zip(ESTIMATE_BANDS)
            .any(|(band, want)| (band - want).abs() > 1e-9)
    {
        out.push(finding(
            id,
            "CUR-08",
            LintSource::Spec,
            format!(
                "estimate bands are {:?}, not [0.1, 0.25, 0.5]",
                puzzle.bands
            ),
        ));
    }
    if !text.concept_card.chars().any(|c| c.is_ascii_digit()) {
        out.push(finding(
            id,
            "CUR-09",
            LintSource::Text,
            "concept card has no number (one claim, one number, one effect)".into(),
        ));
    }
    if let Some(title) = a19_title(id)
        && text.title != title
    {
        out.push(finding(
            id,
            "CUR-10",
            LintSource::Text,
            format!("title \"{}\" must be \"{title}\" (A.19)", text.title),
        ));
    }
    let brief = text.brief.chars().count();
    if is_core_level(id) && brief > CORE_BRIEF_MAX {
        out.push(finding(
            id,
            "CUR-14",
            LintSource::Text,
            format!("core brief has {brief} characters; the limit is {CORE_BRIEF_MAX}"),
        ));
    }
    out
}

/// Rules across levels: each Fix pager is unique (CUR-04).
pub fn lint_pagers<'a>(
    texts: impl IntoIterator<Item = (&'a str, &'a LevelText)>,
) -> Vec<LintFinding> {
    let mut seen: BTreeMap<String, &str> = BTreeMap::new();
    let mut out = vec![];
    for (id, text) in texts {
        let Some(pager) = text.pager.as_deref() else {
            continue;
        };
        let key = pager.trim().to_lowercase();
        match seen.get(key.as_str()) {
            Some(first) => out.push(finding(
                id,
                "CUR-04",
                LintSource::Text,
                format!("pager text is the same as in {first}"),
            )),
            None => {
                seen.insert(key, id);
            }
        }
    }
    out
}

/// Catalog rules (CUR-03): every expected row uses taxonomy ids, and each id
/// has at least three levels.
pub fn lint_expected_concepts() -> Vec<String> {
    let mut out = vec![];
    let mut counts: BTreeMap<&str, usize> =
        ConceptId::ALL.iter().map(|id| (id.as_str(), 0)).collect();
    for row in expected::LEVELS {
        for concept in row.concepts {
            match counts.get_mut(concept) {
                Some(count) => *count += 1,
                None => out.push(format!(
                    "{} CUR-03: catalog concept \"{concept}\" is not a taxonomy id",
                    row.id
                )),
            }
        }
    }
    for (concept, count) in counts {
        if count < MIN_LEVELS_PER_CONCEPT {
            out.push(format!(
                "CUR-03: taxonomy id \"{concept}\" has {count} levels; it needs at least {MIN_LEVELS_PER_CONCEPT}"
            ));
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn labels(values: &[(&str, &str)]) -> BTreeMap<String, String> {
        values
            .iter()
            .map(|(k, v)| ((*k).to_owned(), (*v).to_owned()))
            .collect()
    }

    #[test]
    fn identifiers_are_found_but_product_terms_are_not() {
        assert_eq!(identifier_in_copy("Set maxEdits to 3."), Some("maxEdits"));
        assert_eq!(
            identifier_in_copy("The hit_ratio drops."),
            Some("hit_ratio")
        );
        assert_eq!(identifier_in_copy("p99Ms rises"), Some("p99Ms"));
        for clean in [
            "Two vCPUs and gRPC.",
            "Use HTTP/2, macOS, iPhone and 3 kWh.",
            "PostgreSQL and WebSocket are names.",
            "A 2-vCPU box.",
        ] {
            assert_eq!(identifier_in_copy(clean), None, "{clean}");
        }
    }

    #[test]
    fn order_labels_that_carry_the_sort_key_fail() {
        let solution: Vec<String> = ["a", "b", "c"].map(String::from).to_vec();
        let shown = labels(&[
            ("a", "A acts at Lamport time 1"),
            ("b", "A sends at Lamport time 2"),
            ("c", "B receives at Lamport time 3"),
        ]);
        assert!(order_sort_key(&solution, &shown).is_some());
        let units = labels(&[
            ("a", "CPU cache read (1 ns)"),
            ("b", "RAM read (100 ns)"),
            ("c", "Disk"),
        ]);
        assert!(order_sort_key(&solution, &units).is_some());
        let hidden = labels(&[("a", "A acts"), ("b", "A sends to B"), ("c", "B receives")]);
        assert!(order_sort_key(&solution, &hidden).is_none());
        let names = labels(&[
            ("a", "Derive the S256 challenge"),
            ("b", "Check the S256 verifier"),
            ("c", "Use HTTP/2"),
        ]);
        assert!(order_sort_key(&solution, &names).is_none());
        let unsorted = labels(&[
            ("a", "Wait 5 s"),
            ("b", "Send 2 messages"),
            ("c", "Read 9 rows"),
        ]);
        assert!(order_sort_key(&solution, &unsorted).is_none());
    }

    #[test]
    fn duplicate_pagers_are_reported_once_per_copy() {
        let text = |pager: Option<&str>| LevelText {
            title: "t".into(),
            brief: "b".into(),
            pager: pager.map(String::from),
            hints: ["1".into(), "2".into(), "3".into()],
            explanation: "e".into(),
            concept_card: "1".into(),
            options: None,
            steps: None,
            worked: BTreeMap::new(),
        };
        let a = text(Some("0:10. Disk full."));
        let b = text(Some("0:10. disk full. "));
        let c = text(Some("0:20. CPU at its limit."));
        let d = text(None);
        let found = lint_pagers([("x-01", &a), ("x-02", &b), ("x-03", &c), ("x-04", &d)]);
        assert_eq!(found.len(), 1);
        assert_eq!(found[0].level, "x-02");
        assert_eq!(found[0].rule, "CUR-04");
    }

    #[test]
    fn the_catalog_uses_taxonomy_ids_with_three_levels_each() {
        assert_eq!(lint_expected_concepts(), Vec::<String>::new());
    }

    #[test]
    fn a19_titles_cover_listed_renames_once() {
        let mut ids = std::collections::BTreeSet::new();
        for (id, title) in expected::A19_TITLES {
            assert!(ids.insert(*id), "{id}");
            assert!(expected::LEVELS.iter().any(|row| row.id == *id), "{id}");
            assert!(!title.is_empty() && title.chars().count() <= 40, "{id}");
        }
        assert_eq!(a19_title("signal-08"), Some("One big or three small"));
    }
}
