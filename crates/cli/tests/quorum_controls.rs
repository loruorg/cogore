use cogore_cli::{source::Source, verify};
use cogore_content::{Metric, PropertyValue};
use cogore_sim::{SimInput, SimOptions};
use std::path::PathBuf;
fn source() -> Source {
    Source::load(&PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..")).unwrap()
}
fn metric(output: &cogore_sim::SimOutput, metric: Metric) -> f64 {
    output
        .report
        .targets
        .iter()
        .find(|target| target.metric == metric)
        .unwrap()
        .measured
}
#[test]
fn all_nine_quorum_pairs_prove_intersection_work_and_the_fastest_safe_reference() {
    let source = source();
    let level = source.load_level("quorum-08").unwrap();
    source.text(&level, "en").unwrap();
    let proof = verify::validate_level_runs(&source, &level).unwrap();
    assert_eq!(proof.reference.report.stars, 3);
    assert!(!proof.naive.report.pass && !proof.blank.report.pass);
    assert!(proof.margins.iter().all(|margin| margin.pass));
    assert!(proof.reference.report.p99_ms < proof.alternatives[0].report.p99_ms);
    let sim = verify::simulator(&source, &level.spec).unwrap();
    for read in 1..=3 {
        for write in 1..=3 {
            let mut board = level.spec.given.clone();
            let db = board.parts.iter_mut().find(|part| part.id == "db").unwrap();
            db.props
                .insert("readQuorum".into(), PropertyValue::Number(f64::from(read)));
            db.props.insert(
                "writeQuorum".into(),
                PropertyValue::Number(f64::from(write)),
            );
            let output = sim
                .run(&SimInput {
                    board,
                    seed: level.spec.seed,
                    level: level.spec.clone(),
                    options: SimOptions::default(),
                    answer: None,
                    checkpoints: vec![],
                    lab: None,
                    par: Some(proof.par.clone()),
                })
                .unwrap();
            assert_eq!(
                output.report.pass,
                read + write > 3,
                "R={read}, W={write}: {:?}",
                output.report.targets
            );
            if read + write > 3 {
                assert_eq!(metric(&output, Metric::StaleReads), 0.0);
                assert!(
                    output.report.p99_ms >= proof.reference.report.p99_ms,
                    "R={read}, W={write}"
                );
            } else {
                assert!(metric(&output, Metric::StaleReads) > 0.0);
            }
            if read == 3 && write == 1 {
                assert!(
                    metric(&output, Metric::CpuUtilization)
                        > metric(&proof.naive, Metric::CpuUtilization)
                );
            }
        }
    }
}
#[test]
fn board_and_ranked_checks_reject_nonquorum_changes_and_fixed_topology_bypasses() {
    let source = source();
    let level = source.load_level("quorum-08").unwrap();
    let sim = verify::simulator(&source, &level.spec).unwrap();
    let proof = verify::validate_level_runs(&source, &level).unwrap();
    for (key, value) in [
        ("replicas", PropertyValue::Number(1.0)),
        ("readYourWrites", PropertyValue::Bool(true)),
        ("replication", PropertyValue::Text("sync".into())),
        ("replicaLagS", PropertyValue::Number(0.0)),
        ("vcpu", PropertyValue::Number(100.0)),
    ] {
        let mut board = level.spec.given.clone();
        board
            .parts
            .iter_mut()
            .find(|part| part.id == "db")
            .unwrap()
            .props
            .insert(key.into(), value);
        let check = sim.validate_board(&level.spec, &board);
        assert!(
            check
                .limits
                .iter()
                .any(|limit| !limit.pass && limit.text_key == "sim.limit.tuneControls"),
            "{key}"
        );
        let run = SimInput {
            board,
            seed: level.spec.seed,
            level: level.spec.clone(),
            options: SimOptions::default(),
            answer: None,
            checkpoints: vec![],
            lab: None,
            par: Some(proof.par.clone()),
        };
        assert!(
            !sim.verify(&run, &proof.reference.report).unwrap().accepted,
            "{key}"
        );
    }
    for remove in [false, true] {
        let mut board = level.spec.given.clone();
        if remove {
            board.parts.retain(|part| part.id != "db");
            board.connections.clear();
        } else {
            board.parts[1].id = "replacement".into();
            board.connections[0].to.node = "replacement".into();
        }
        assert!(!sim.validate_board(&level.spec, &board).valid);
    }
}
