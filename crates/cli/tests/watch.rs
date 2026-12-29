#[path = "support/retired_levels.rs"]
mod retired;

use cogore_cli::{math, source::Source, verify};
use cogore_content::PlayerAnswer;
use cogore_sim::{SimInput, SimOptions};
use std::path::PathBuf;

fn source() -> Source {
    Source::load(&PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..")).unwrap()
}

#[test]
fn watch_puzzles_have_full_text_math_and_design_proof() {
    let source = source();
    for id in ["watch-07", "watch-09", "watch-11", "watch-13"] {
        let level = retired::load(&source, id);
        retired::text(&source, &level, "en");
        math::validate(&level.spec).unwrap();
        let proof = verify::validate_level_runs(&source, &level)
            .unwrap_or_else(|error| panic!("{id}: {error}"));
        assert_eq!(proof.reference.report.stars, 3, "{id}");
        assert!(!proof.naive.report.pass && !proof.blank.report.pass, "{id}");
        assert!(proof.margins.iter().all(|margin| margin.pass), "{id}");
        assert!(proof.alternatives.iter().all(|run| run.report.pass), "{id}");
    }
}

#[test]
fn budget_uses_the_fixed_month_and_capacity_compounds_then_rounds_up() {
    let source = source();
    // watch-11 uses 10, 25 and 50 percent bands (CUR-08): 7 instances earns
    // partial credit, so the wrong value is no growth, rounded down (3).
    for (id, wrong) in [("watch-07", 43.2), ("watch-11", 3.0)] {
        let level = retired::load(&source, id);
        let puzzle = level.spec.estimate.as_ref().unwrap();
        let sim = verify::simulator(&source, &level.spec).unwrap();
        for (value, pass) in [(puzzle.answer, true), (wrong, false)] {
            let output = sim
                .run(&SimInput {
                    level: level.spec.clone(),
                    board: level.spec.given.clone(),
                    seed: level.spec.seed,
                    options: SimOptions::default(),
                    answer: Some(PlayerAnswer::Estimate {
                        value,
                        unit: puzzle.unit.clone(),
                    }),
                    checkpoints: vec![],
                    lab: None,
                    par: None,
                })
                .unwrap();
            assert_eq!(output.report.pass, pass, "{id}: {value}");
            assert!(output.report.targets.iter().all(|target| target.pass));
        }
    }
    let capacity = source.load_level("watch-11").unwrap();
    let load = capacity.spec.estimate.as_ref().unwrap().worked[1].result;
    assert!((load - 2_000.0 * 1.15_f64.powi(6)).abs() < 1e-9);
    assert!(load / (7.0 * 1_000.0) > 0.65);
    assert!(load / (8.0 * 1_000.0) <= 0.65);
    let budget = retired::load(&source, "watch-07");
    assert!((budget.spec.estimate.unwrap().answer - 29.2).abs() < 1e-9);
}

#[test]
fn release_gates_and_safe_disk_recovery_reject_early_actions() {
    let source = source();
    for id in ["watch-09", "watch-13"] {
        let level = retired::load(&source, id);
        let solution = &level.spec.order_puzzle.as_ref().unwrap().solution;
        let sim = verify::simulator(&source, &level.spec).unwrap();
        for index in 0..solution.len() - 1 {
            let mut steps = solution.clone();
            steps.swap(index, index + 1);
            let output = sim
                .run(&SimInput {
                    level: level.spec.clone(),
                    board: level.spec.given.clone(),
                    seed: level.spec.seed,
                    options: SimOptions::default(),
                    answer: Some(PlayerAnswer::Order { steps }),
                    checkpoints: vec![],
                    lab: None,
                    par: None,
                })
                .unwrap();
            assert!(!output.report.pass, "{id}: swap {index}");
            assert!(output.report.targets.iter().all(|target| target.pass));
        }
    }
}
