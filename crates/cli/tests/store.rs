#[path = "support/retired_levels.rs"]
mod retired;

use cogore_cli::{math, source::Source, verify};
use std::path::Path;

fn source() -> Source {
    Source::load(&Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")).unwrap()
}

#[test]
fn checked_store_slice_has_real_design_and_answer_evidence() {
    let source = source();
    // This checks all Store levels, within the partial campaign scope.
    let levels = source.selected_levels(Some("store")).unwrap();
    assert_eq!(
        levels
            .iter()
            .map(|level| level.spec.id.as_str())
            .collect::<Vec<_>>(),
        cogore_cli::expected::LEVELS
            .iter()
            .filter(|row| row.world == "store")
            .map(|row| row.id)
            .collect::<Vec<_>>()
    );
    for level in levels {
        source.text(&level, "en").unwrap();
        let proof = verify::validate_level_runs(&source, &level)
            .unwrap_or_else(|error| panic!("{}: {error}", level.spec.id));
        assert!(proof.reference.report.pass);
        assert!(proof.margins.iter().all(|margin| margin.pass));
        assert!(!proof.naive.report.pass);
        assert!(!proof.blank.report.pass);
    }
}

#[test]
fn storage_estimates_keep_decimal_units_and_the_full_write_boundary() {
    let source = source();
    for (id, expected, unit) in [("store-06", 10.0, "x"), ("store-19", 2550.0, "USD/month")] {
        let mut level = retired::load(&source, id);
        math::validate(&level.spec).unwrap();
        let estimate = level.spec.estimate.as_mut().unwrap();
        assert_eq!(estimate.answer, expected);
        assert_eq!(estimate.unit, unit);
        estimate.answer *= 1000.0;
        assert!(math::validate(&level.spec).is_err(), "{id}");
    }
}

#[test]
fn every_declared_choice_board_runs_and_the_correct_choice_must_work() {
    let source = source();
    let level = source.load_level("store-01").unwrap();
    let proof = verify::validate_level_runs(&source, &level).unwrap();
    assert_eq!(proof.choices.len(), 3);
    assert!(proof.choices["relational"].answer.report.pass);
    assert!(!proof.choices["kv"].answer.report.pass);
    assert!(!proof.choices["document"].answer.report.pass);
    for option in ["kv", "document"] {
        assert!(proof.choices[option].physical.report.pass);
        assert_eq!(
            proof.choices[option].tradeoff_reason.as_deref(),
            Some(option)
        );
    }
    let mut missing_reason = level.clone();
    missing_reason
        .spec
        .choose
        .as_mut()
        .unwrap()
        .simulate
        .get_mut("document")
        .unwrap()
        .reason_key = "missing".into();
    let error = verify::validate_level_runs(&source, &missing_reason).unwrap_err();
    assert!(error.to_string().contains("physicalPassReason"), "{error}");
    let mut changed = source.load_level("store-04").unwrap();
    changed
        .spec
        .choose
        .as_mut()
        .unwrap()
        .simulate
        .get_mut("split")
        .unwrap()
        .board = changed.spec.naive.clone();
    let error = verify::validate_level_runs(&source, &changed).unwrap_err();
    assert!(error.to_string().contains("choice split"), "{error}");
}
