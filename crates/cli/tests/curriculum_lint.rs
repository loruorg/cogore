//! The content check: curriculum lints on every campaign level on disk, and
//! one failing case for each lint (CUR-02 to CUR-10, CUR-14).
use cogore_cli::{expected, lint_curriculum, source::Source};
use cogore_content::{
    LevelSpec, LevelText,
    curriculum_lint::{lint_level, lint_pagers},
};
use std::path::Path;

fn source() -> Source {
    Source::load(&Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")).unwrap()
}

fn level(source: &Source, id: &str) -> (LevelSpec, LevelText) {
    let entry = lint_curriculum::campaign_on_disk(source)
        .unwrap()
        .into_iter()
        .find(|entry| entry.id == id)
        .unwrap_or_else(|| panic!("{id} is not on disk"));
    (entry.spec, entry.text)
}

fn rules(spec: &LevelSpec, text: &LevelText) -> Vec<&'static str> {
    lint_level(spec, text).iter().map(|f| f.rule).collect()
}

#[test]
fn every_campaign_level_on_disk_passes_the_curriculum_lints() {
    let source = source();
    let entries = lint_curriculum::campaign_on_disk(&source).unwrap();
    assert!(entries.len() > 200, "{}", entries.len());
    let found = lint_curriculum::findings(&source, &entries, None);
    assert!(found.is_empty(), "{}", found.join("\n"));
}

#[test]
fn findings_name_the_file_and_the_rule() {
    let source = source();
    let mut entries = lint_curriculum::campaign_on_disk(&source).unwrap();
    let entry = entries.iter_mut().find(|e| e.id == "signal-02").unwrap();
    entry.text.concept_card = "A host is one pool of CPU.".into();
    let selected = ["signal-02".to_owned()].into_iter().collect();
    let found = lint_curriculum::findings(&source, &entries, Some(&selected));
    assert_eq!(
        found,
        [
            "packages/content/text/en/levels/signal/signal-02.json: CUR-09: concept card has no number (one claim, one number, one effect)"
        ]
    );
}

#[test]
fn cur02_order_labels_with_the_sort_key_fail() {
    let source = source();
    let (spec, mut text) = level(&source, "quorum-15");
    assert!(!rules(&spec, &text).contains(&"CUR-02"));
    let solution = spec.order_puzzle.as_ref().unwrap().solution.clone();
    let steps = text.steps.as_mut().unwrap();
    for (index, step) in solution.iter().enumerate() {
        let label = steps.get_mut(step).unwrap();
        *label = format!("{label} with Lamport time {}", index + 1);
    }
    assert!(rules(&spec, &text).contains(&"CUR-02"));
}

#[test]
fn cur03_free_text_concepts_fail() {
    let source = source();
    let (mut spec, text) = level(&source, "signal-01");
    spec.concepts = vec!["read load".into()];
    assert!(rules(&spec, &text).contains(&"CUR-03"));
    for row in expected::LEVELS {
        assert!(
            row.concepts
                .iter()
                .all(|c| cogore_content::curriculum_lint::is_taxonomy_concept(c)),
            "{}",
            row.id
        );
    }
}

#[test]
fn cur04_fix_pagers_must_be_unique_and_present() {
    let source = source();
    let (fix, mut text) = level(&source, "signal-13");
    let (_, other) = level(&source, "signal-16");
    let mut copy = other.clone();
    copy.pager = text.pager.clone();
    let found = lint_pagers([("signal-13", &text), ("signal-16", &copy)]);
    assert_eq!(found.len(), 1);
    assert_eq!(
        (found[0].level.as_str(), found[0].rule),
        ("signal-16", "CUR-04")
    );
    assert!(lint_pagers([("signal-13", &text), ("signal-16", &other)]).is_empty());
    text.pager = None;
    assert!(rules(&fix, &text).contains(&"CUR-04"));
}

#[test]
fn cur05_code_identifiers_in_copy_fail() {
    let source = source();
    let (spec, mut text) = level(&source, "signal-01");
    text.hints[1] = "Check the cacheHit metric.".into();
    assert!(rules(&spec, &text).contains(&"CUR-05"));
    text.hints[1] = "Check the hit_ratio metric.".into();
    assert!(rules(&spec, &text).contains(&"CUR-05"));
}

#[test]
fn cur06_choose_needs_three_options() {
    let source = source();
    let (mut spec, text) = level(&source, "scale-08");
    assert!(!rules(&spec, &text).contains(&"CUR-06"));
    spec.choose.as_mut().unwrap().options.truncate(2);
    assert!(rules(&spec, &text).contains(&"CUR-06"));
}

#[test]
fn cur08_estimate_bands_are_ten_25_and_50_percent() {
    let source = source();
    let (mut spec, text) = level(&source, "signal-09");
    assert!(!rules(&spec, &text).contains(&"CUR-08"));
    spec.estimate.as_mut().unwrap().bands = [0.05, 0.15, 0.3];
    assert!(rules(&spec, &text).contains(&"CUR-08"));
}

#[test]
fn cur09_concept_card_needs_a_digit() {
    let source = source();
    let (spec, mut text) = level(&source, "signal-05");
    assert!(!rules(&spec, &text).contains(&"CUR-09"));
    text.concept_card = "Use matching units.".into();
    assert!(rules(&spec, &text).contains(&"CUR-09"));
}

#[test]
fn cur10_titles_match_appendix_a19() {
    let source = source();
    let (spec, mut text) = level(&source, "signal-08");
    assert_eq!(text.title, "One big or three small");
    text.title = "Up or out".into();
    assert!(rules(&spec, &text).contains(&"CUR-10"));
}

#[test]
fn cur14_core_briefs_are_at_most_180_characters() {
    let source = source();
    let (spec, mut text) = level(&source, "signal-05");
    assert!(!rules(&spec, &text).contains(&"CUR-14"));
    text.brief = "x".repeat(181);
    assert!(rules(&spec, &text).contains(&"CUR-14"));
    let (depth, mut depth_text) = level(&source, "signal-06");
    depth_text.brief = "x".repeat(181);
    assert!(!rules(&depth, &depth_text).contains(&"CUR-14"));
}
