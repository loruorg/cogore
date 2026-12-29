#[path = "support/retired_levels.rs"]
mod retired;

use cogore_cli::{source::Source, verify};
use cogore_content::{LabSpec, Metric, ScheduledOperation};
use cogore_sim::{LabValue, SimInput, SimOptions, labs};
use std::path::PathBuf;

fn source() -> Source {
    Source::load(&PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..")).unwrap()
}

#[test]
fn quorum_puzzles_and_causal_clock_have_complete_local_proof() {
    let source = source();
    for id in [
        "quorum-06",
        "quorum-07",
        "quorum-14",
        "quorum-15",
        "quorum-17",
        "quorum-18",
        "quorum-20",
    ] {
        let level = retired::load(&source, id);
        retired::text(&source, &level, "en");
        let proof = verify::validate_level_runs(&source, &level)
            .unwrap_or_else(|error| panic!("{id}: {error}"));
        assert_eq!(proof.reference.report.stars, 3, "{id}");
        assert!(!proof.naive.report.pass && !proof.blank.report.pass, "{id}");
        assert!(proof.margins.iter().all(|margin| margin.pass), "{id}");
        assert!(proof.alternatives.iter().all(|run| run.report.pass), "{id}");
    }
}

#[test]
fn authored_transaction_rules_reject_serial_schedule_bypasses() {
    let source = source();
    for id in ["quorum-17", "quorum-18"] {
        let level = retired::load(&source, id);
        for design in std::iter::once(&level.spec.reference).chain(&level.spec.alternatives) {
            let fixture = source.run_fixture(&level, design).unwrap();
            let mut selected = fixture.lab.unwrap();
            let result = labs::run(&selected, level.spec.seed, &[]).unwrap();
            assert!(result.pass, "{id}");
            assert_eq!(result.metrics.aborted_transactions, 1, "{id}");
            assert_eq!(
                result.steps.last().unwrap().state["invariant:0:value"],
                LabValue::Text("1".into())
            );
            let LabSpec::Tx {
                transactions,
                schedule,
                ..
            } = &mut selected
            else {
                panic!("tx")
            };
            *schedule = transactions
                .iter()
                .flat_map(|tx| {
                    (0..tx.operations.len()).map(|operation| ScheduledOperation {
                        transaction: tx.id.clone(),
                        operation: operation as u32,
                    })
                })
                .collect();
            let result = labs::run(&selected, level.spec.seed, &[]).unwrap();
            assert!(result.complete, "{id}");
            assert!(!result.pass, "{id}");
            assert_eq!(
                labs::metric(&result, Metric::DataMismatches),
                Some(1.0),
                "{id}"
            );
            assert_eq!(labs::metric(&result, Metric::WriteSkew), Some(0.0), "{id}");
            let output = verify::simulator(&source, &level.spec)
                .unwrap()
                .run(&SimInput {
                    level: level.spec.clone(),
                    board: source.load_board(&level, design).unwrap(),
                    seed: level.spec.seed,
                    options: SimOptions::default(),
                    answer: None,
                    checkpoints: vec![],
                    lab: Some(selected),
                    par: None,
                })
                .unwrap();
            assert!(!output.report.pass, "{id}");
            assert!(
                output
                    .report
                    .targets
                    .iter()
                    .any(|target| target.metric == Metric::DataMismatches && !target.pass),
                "{id}"
            );
        }
    }
}

#[test]
fn causal_clock_modes_keep_the_new_value_and_cannot_remove_fixed_skew() {
    let source = source();
    let level = source.load_level("quorum-14").unwrap();
    let original = level.spec.lab.as_ref().unwrap();
    let naive = labs::run(original, level.spec.seed, &[]).unwrap();
    assert_eq!(naive.metrics.lost_writes, 1);
    assert_eq!(
        naive.steps.last().unwrap().state["clock-a:value:contact:0"],
        LabValue::Text("old-contact".into())
    );
    for design in std::iter::once(&level.spec.reference).chain(&level.spec.alternatives) {
        let fixture = source.run_fixture(&level, design).unwrap();
        let mut selected = fixture.lab.unwrap();
        let result = labs::run(&selected, level.spec.seed, &[]).unwrap();
        assert!(result.pass);
        assert_eq!(result.metrics.lost_writes, 0);
        for node in ["clock-a", "clock-b"] {
            assert_eq!(
                result.steps.last().unwrap().state[&format!("{node}:value:contact:0")],
                LabValue::Text("new-contact".into())
            );
        }
        let LabSpec::Clock { nodes, .. } = &mut selected else {
            panic!("clock lab")
        };
        nodes[0].skew_ms = 0.0;
        let input = SimInput {
            level: level.spec.clone(),
            board: source.load_board(&level, design).unwrap(),
            seed: level.spec.seed,
            options: SimOptions::default(),
            answer: None,
            checkpoints: vec![],
            lab: Some(selected),
            par: None,
        };
        assert!(
            verify::simulator(&source, &level.spec)
                .unwrap()
                .run(&input)
                .is_err()
        );
    }
}
