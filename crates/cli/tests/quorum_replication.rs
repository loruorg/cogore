use std::path::PathBuf;

use cogore_cli::{source::Source, verify};
use cogore_content::{BoardSnapshot, Metric, PropertyValue};
use cogore_sim::{SimInput, SimOptions, SimOutput};

fn source() -> Source {
    Source::load(&PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..")).unwrap()
}
fn input(level: &cogore_content::LevelSpec, board: BoardSnapshot) -> SimInput {
    SimInput {
        level: level.clone(),
        board,
        seed: level.seed,
        options: SimOptions::default(),
        answer: None,
        checkpoints: vec![],
        lab: None,
        par: None,
    }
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
fn change(board: &mut BoardSnapshot, key: &str, value: PropertyValue) {
    board
        .parts
        .iter_mut()
        .find(|part| part.id == "db")
        .unwrap()
        .props
        .insert(key.into(), value);
}

#[test]
fn replication_scenarios_have_three_star_reference_margin_and_distinct_failures() {
    let source = source();
    for id in ["quorum-01", "quorum-02"] {
        let level = source.load_level(id).unwrap();
        source.text(&level, "en").unwrap();
        let proof = verify::validate_level_runs(&source, &level).unwrap();
        assert_eq!(proof.reference.report.stars, 3, "{id}");
        assert!(proof.margins.iter().all(|margin| margin.pass), "{id}");
        assert!(!proof.naive.report.pass && !proof.blank.report.pass, "{id}");
        assert!(proof.alternatives.iter().all(|run| run.report.pass), "{id}");
        assert_eq!(measured(&proof.reference, Metric::LostWrites, None), 0.0);
        assert_eq!(measured(&proof.naive, Metric::LostWrites, None), 50.0);
        assert_eq!(
            measured(&proof.reference, Metric::Availability, Some("reads")),
            1.0
        );
        assert_eq!(
            proof
                .reference
                .report
                .classes
                .iter()
                .find(|class| class.id == "writes")
                .unwrap()
                .requests,
            30_000.0
        );
        assert_eq!(
            proof
                .reference
                .report
                .classes
                .iter()
                .find(|class| class.id == "reads")
                .unwrap()
                .served,
            6_000.0
        );
        let fault = &proof.reference.timeline.frames[400];
        let write_index = proof
            .reference
            .timeline
            .class_ids
            .iter()
            .position(|id| id == "writes")
            .unwrap();
        let read_index = proof
            .reference
            .timeline
            .class_ids
            .iter()
            .position(|id| id == "reads")
            .unwrap();
        assert!(fault.classes[read_index].served_rate > 0.0);
        if id == "quorum-01" {
            assert_eq!(
                proof
                    .reference
                    .report
                    .classes
                    .iter()
                    .find(|class| class.id == "writes")
                    .unwrap()
                    .errors,
                500.0
            );
            assert_eq!(fault.classes[write_index].served_rate, 0.0);
        } else {
            assert_eq!(
                proof
                    .reference
                    .report
                    .classes
                    .iter()
                    .find(|class| class.id == "writes")
                    .unwrap()
                    .errors,
                0.0
            );
            assert!(fault.classes[write_index].served_rate > 0.0);
        }
    }
}

#[test]
fn copy_modes_and_zero_lag_control_cannot_remove_the_authored_work() {
    let source = source();
    for id in ["quorum-01", "quorum-02"] {
        let level = source.load_level(id).unwrap();
        let sim = verify::simulator(&source, &level.spec).unwrap();
        let connected = source.load_board(&level, &level.spec.reference).unwrap();
        for mode in ["none", "async", "semi_sync", "sync"] {
            let mut board = connected.clone();
            change(&mut board, "replication", PropertyValue::Text(mode.into()));
            let run = sim.run(&input(&level.spec, board.clone())).unwrap();
            let pass = mode == "semi_sync" || (mode == "sync" && id == "quorum-01");
            assert_eq!(
                run.report.pass, pass,
                "{id}/{mode}: {:?}",
                run.report.targets
            );
            if matches!(mode, "none" | "async") {
                assert_eq!(
                    measured(&run, Metric::LostWrites, None),
                    if mode == "none" { 20_000.0 } else { 50.0 }
                );
            }
            if mode == "sync" && id == "quorum-02" {
                assert!(measured(&run, Metric::P99, Some("writes")) >= 500.0);
                assert!(measured(&run, Metric::Availability, Some("writes")) < 0.7);
            }
            change(&mut board, "replicaLagS", PropertyValue::Number(0.0));
            let zero = sim.run(&input(&level.spec, board)).unwrap();
            assert_eq!(
                zero.report.targets, run.report.targets,
                "zero lag {id}/{mode}"
            );
            assert_eq!(zero.report.pass, pass, "zero lag {id}/{mode}");
        }
        let mut missing_read = connected.clone();
        missing_read
            .connections
            .retain(|link| link.from.node != "readers");
        let output = sim.run(&input(&level.spec, missing_read)).unwrap();
        assert!(!output.report.pass);
        assert_eq!(measured(&output, Metric::Availability, Some("reads")), 0.0);
    }
}

#[test]
fn fixed_build_and_fix_populations_reject_imported_or_ranked_bypasses() {
    let source = source();
    for id in ["quorum-01", "quorum-02"] {
        let level = source.load_level(id).unwrap();
        let sim = verify::simulator(&source, &level.spec).unwrap();
        let reference = source.load_board(&level, &level.spec.reference).unwrap();
        let claimed = sim
            .run(&input(&level.spec, reference.clone()))
            .unwrap()
            .report;
        for count in [1.0, 2.0, 5.0] {
            let mut changed = reference.clone();
            change(&mut changed, "replicas", PropertyValue::Number(count));
            let check = sim.validate_board(&level.spec, &changed);
            assert!(
                check
                    .limits
                    .iter()
                    .any(|limit| !limit.pass && limit.text_key == "sim.limit.replicationTiming")
            );
            assert!(
                !sim.verify(&input(&level.spec, changed), &claimed)
                    .unwrap()
                    .accepted
            );
        }
        for kind in ["rename", "remove", "replace"] {
            let mut changed = reference.clone();
            let db = changed
                .parts
                .iter_mut()
                .find(|part| part.id == "db")
                .unwrap();
            match kind {
                "rename" => {
                    db.id = "replacement".into();
                    for link in &mut changed.connections {
                        link.to.node = "replacement".into();
                    }
                }
                "replace" => db.part_type = "db.mysql".into(),
                _ => {
                    changed.parts.retain(|part| part.id != "db");
                    changed.connections.clear();
                }
            }
            let check = sim.validate_board(&level.spec, &changed);
            assert!(!check.valid, "{id}/{kind}");
            assert!(
                check
                    .limits
                    .iter()
                    .any(|limit| !limit.pass && limit.text_key == "sim.limit.replicationTiming")
            );
        }
    }
}
