#[path = "support/retired_levels.rs"]
mod retired;

use cogore_cli::{math, source::Source, verify};
use cogore_content::PlayerAnswer;
use cogore_sim::{SimInput, SimOptions};
use std::path::PathBuf;

#[test]
fn mobile_and_model_release_puzzles_keep_each_gate_before_its_effect() {
    let source = Source::load(&PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..")).unwrap();
    for id in ["pixel-11", "model-09", "model-19"] {
        let level = retired::load(&source, id);
        retired::text(&source, &level, "en");
        math::validate(&level.spec).unwrap();
        let proof = verify::validate_level_runs(&source, &level).unwrap();
        assert_eq!(proof.reference.report.stars, 3, "{id}");
        assert!(proof.margins.iter().all(|margin| margin.pass), "{id}");
        assert!(!proof.naive.report.pass && !proof.blank.report.pass, "{id}");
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
