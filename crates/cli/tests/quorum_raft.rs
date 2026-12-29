use cogore_cli::{source::Source, verify};
use cogore_content::{LabSpec, Metric};
use cogore_sim::{LabValue, SimInput, SimOptions, labs};
use std::path::PathBuf;
fn source() -> Source {
    Source::load(&PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..")).unwrap()
}
#[test]
fn partition_keeps_fencing_and_majority_log_evidence() {
    let source = source();
    let level = source.load_level("quorum-03").unwrap();
    let lab = level.spec.lab.as_ref().unwrap();
    let baseline = labs::run(lab, level.spec.seed, &[]).unwrap();
    let leader = &baseline
        .steps
        .iter()
        .find(|step| step.action == "leader")
        .unwrap()
        .actor;
    assert_eq!(leader, "n1");
    let naive = labs::run(lab, level.spec.seed, &level.spec.events).unwrap();
    assert!(naive.complete);
    assert!(naive.metrics.stale_leader_writes > 0);
    assert_eq!(naive.metrics.committed_entries, 12);
    for design in std::iter::once(&level.spec.reference).chain(&level.spec.alternatives) {
        let fixture = source.run_fixture(&level, design).unwrap();
        let result = labs::run(
            fixture.lab.as_ref().unwrap(),
            level.spec.seed,
            &level.spec.events,
        )
        .unwrap();
        assert!(result.complete && result.pass);
        assert_eq!(result.metrics.stale_leader_writes, 0);
        assert_eq!(result.metrics.committed_entries, 12);
        assert!(
            result
                .steps
                .iter()
                .any(|step| step.action == "fenceRejected")
        );
        let final_state = &result.steps.last().unwrap().state;
        let LabValue::Number(index) = final_state["n0:commitIndex"] else {
            panic!("commit")
        };
        for entry in 1..=index as usize {
            let value = &final_state[&format!("n0:log:{entry}:value")];
            for peer in ["n1", "n2"] {
                assert_eq!(&final_state[&format!("{peer}:log:{entry}:value")], value);
            }
        }
    }
    let proof = verify::validate_level_runs(&source, &level).unwrap();
    assert_eq!(proof.reference.report.stars, 3);
    assert!(!proof.naive.report.pass && !proof.blank.report.pass);
    assert!(proof.margins.iter().all(|m| m.pass));
}
#[test]
fn timeout_range_must_recover_within_the_real_second_limit() {
    let source = source();
    let level = source.load_level("quorum-05").unwrap();
    let proof = verify::validate_level_runs(&source, &level).unwrap();
    assert_eq!(proof.reference.report.stars, 3);
    assert!(proof.margins.iter().all(|m| m.pass));
    assert!(!proof.naive.report.pass && !proof.blank.report.pass);
    let naive = labs::run(level.spec.lab.as_ref().unwrap(), level.spec.seed, &[]).unwrap();
    assert!(!naive.complete);
    assert!(naive.metrics.split_votes > 0);
    assert!(labs::metric(&naive, Metric::Rto).unwrap() > 0.5);
    let mut selected = source
        .run_fixture(&level, &level.spec.reference)
        .unwrap()
        .lab
        .unwrap();
    let LabSpec::Raft {
        election_min_ms,
        election_max_ms,
        ..
    } = &mut selected
    else {
        panic!("raft")
    };
    *election_min_ms = 2_000.0;
    *election_max_ms = 3_000.0;
    let report = verify::simulator(&source, &level.spec)
        .unwrap()
        .run(&SimInput {
            seed: level.spec.seed,
            level: level.spec.clone(),
            board: source.load_board(&level, &level.spec.reference).unwrap(),
            lab: Some(selected),
            answer: None,
            checkpoints: vec![],
            par: None,
            options: SimOptions::default(),
        })
        .unwrap()
        .report;
    assert!(!report.pass);
    let target = report
        .targets
        .iter()
        .find(|t| t.metric == Metric::Rto)
        .unwrap();
    assert!(!target.pass && target.measured > 0.5);
}
