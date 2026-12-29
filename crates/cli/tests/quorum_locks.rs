use std::path::PathBuf;

use cogore_cli::{source::Source, verify};
use cogore_content::{BoardSnapshot, Metric, PropertyValue};
use cogore_sim::{SimInput, SimOutput};

fn source() -> Source {
    Source::load(&PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..")).unwrap()
}

fn input(level: &cogore_content::LevelSpec, board: BoardSnapshot) -> SimInput {
    SimInput {
        level: level.clone(),
        board,
        seed: level.seed,
        options: Default::default(),
        answer: None,
        checkpoints: vec![],
        lab: None,
        par: None,
    }
}

fn set(board: &mut BoardSnapshot, id: &str, key: &str, value: PropertyValue) {
    board
        .parts
        .iter_mut()
        .find(|part| part.id == id)
        .unwrap()
        .props
        .insert(key.into(), value);
}

fn measured(output: &SimOutput, metric: Metric, class: Option<&str>) -> f64 {
    output
        .report
        .targets
        .iter()
        .find(|target| target.metric == metric && target.class.as_deref() == class)
        .unwrap()
        .measured
}

#[test]
fn fenced_job_designs_meet_both_deadlines_with_real_work_and_margin() {
    let source = source();
    let level = source.load_level("quorum-22").unwrap();
    source.text(&level, "en").unwrap();
    let proof = verify::validate_level_runs(&source, &level).unwrap();
    assert_eq!(proof.reference.report.stars, 3);
    assert!(proof.margins.iter().all(|margin| margin.pass));
    assert!(proof.alternatives[0].report.pass);
    assert!(!proof.naive.report.pass && !proof.blank.report.pass);
    assert_eq!(measured(&proof.reference, Metric::Duplicates, None), 0.0);
    assert_eq!(
        measured(&proof.reference, Metric::SplitBrainWrites, None),
        0.0
    );
    assert_eq!(measured(&proof.naive, Metric::Duplicates, None), 100.0);
    assert_eq!(
        measured(&proof.naive, Metric::SplitBrainWrites, None),
        100.0
    );
    assert!((13.0..14.0).contains(&measured(
        &proof.reference,
        Metric::CompletionTime,
        Some("archive")
    )));
    assert!((5.0..5.1).contains(&measured(
        &proof.reference,
        Metric::CompletionTime,
        Some("checks")
    )));
    let accepted = proof
        .reference
        .report
        .limits
        .iter()
        .find(|limit| limit.text_key == "sim.limit.acceptedJobs")
        .unwrap();
    assert_eq!(accepted.measured, Some(120.0));
    assert!(accepted.pass);
    let worker = proof
        .reference
        .timeline
        .part_ids
        .iter()
        .position(|id| id == "jobs")
        .unwrap();
    assert!(proof.reference.timeline.frames.iter().any(|frame| {
        frame.parts[worker].cpu > 0
            && frame.parts[worker].ram > 0
            && frame.connections.iter().any(|link| link.util > 0)
    }));
}

#[test]
fn leases_and_duplicate_guards_cannot_replace_a_fence_on_the_old_owner() {
    let source = source();
    let level = source.load_level("quorum-22").unwrap();
    let sim = verify::simulator(&source, &level.spec).unwrap();
    let reference = source.load_board(&level, &level.spec.reference).unwrap();
    let leases = [
        0.1, 0.5, 1.0, 2.0, 3.0, 4.0, 5.0, 6.0, 10.0, 15.0, 30.0, 600.0,
    ];
    for old_lease in leases {
        for new_lease in leases {
            for idempotency in [false, true] {
                let mut board = reference.clone();
                set(
                    &mut board,
                    "runner-a",
                    "fencing",
                    PropertyValue::Bool(false),
                );
                set(
                    &mut board,
                    "runner-a",
                    "leaseS",
                    PropertyValue::Number(old_lease),
                );
                set(
                    &mut board,
                    "runner-b",
                    "leaseS",
                    PropertyValue::Number(new_lease),
                );
                set(
                    &mut board,
                    "jobs",
                    "idempotency",
                    PropertyValue::Bool(idempotency),
                );
                let result = sim.run(&input(&level.spec, board)).unwrap();
                assert!(
                    !result.report.pass,
                    "lease {old_lease}/{new_lease}, idempotency {idempotency}: {:?}",
                    result.report.targets
                );
                assert!(
                    measured(&result, Metric::SplitBrainWrites, None) > 0.0
                        || measured(&result, Metric::CompletionTime, Some("checks")) > 8.0
                        || measured(&result, Metric::CompletionTime, Some("archive")) > 18.0,
                    "the design must fail an authored physical target"
                );
            }
        }
    }
    // Only the old issuing owner needs a fence in this exact trace. Do not
    // replace the physical law with an all-settings-must-be-true rule.
    let mut mixed = reference;
    set(
        &mut mixed,
        "runner-b",
        "fencing",
        PropertyValue::Bool(false),
    );
    assert!(sim.run(&input(&level.spec, mixed)).unwrap().report.pass);
}

#[test]
fn required_runners_and_effect_paths_cannot_be_removed_or_replaced() {
    let source = source();
    let level = source.load_level("quorum-22").unwrap();
    let sim = verify::simulator(&source, &level.spec).unwrap();
    let reference = source.load_board(&level, &level.spec.reference).unwrap();
    for kind in ["remove", "rename", "replace", "input", "effect"] {
        let mut board = reference.clone();
        match kind {
            "remove" => {
                board.parts.retain(|part| part.id != "runner-b");
                board
                    .connections
                    .retain(|link| link.from.node != "runner-b" && link.to.node != "runner-b");
            }
            "rename" => {
                board
                    .parts
                    .iter_mut()
                    .find(|part| part.id == "runner-b")
                    .unwrap()
                    .id = "replacement".into();
                for link in &mut board.connections {
                    if link.from.node == "runner-b" {
                        link.from.node = "replacement".into();
                    }
                    if link.to.node == "runner-b" {
                        link.to.node = "replacement".into();
                    }
                }
            }
            "replace" => {
                let replacement = board
                    .parts
                    .iter_mut()
                    .find(|part| part.id == "runner-b")
                    .unwrap();
                replacement.part_type = "svc.scheduler".into();
                replacement.props.clear();
            }
            "input" => board.connections.retain(|link| link.to.node != "runner-b"),
            _ => board
                .connections
                .retain(|link| link.from.node != "runner-b"),
        }
        let run = sim.run(&input(&level.spec, board)).unwrap();
        assert!(!run.report.pass, "{kind}");
        assert!(
            run.report
                .limits
                .iter()
                .any(|limit| { limit.text_key == "sim.limit.schedulerMembers" && !limit.pass }),
            "{kind}"
        );
    }
}
