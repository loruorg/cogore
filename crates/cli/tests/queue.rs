#[path = "support/retired_levels.rs"]
mod retired;

use cogore_cli::{math, source::Source, verify};
use std::path::Path;

#[test]
fn signup_acknowledges_admission_and_requires_email_completion() {
    let source = Source::load(&Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")).unwrap();
    let level = source.load_level("queue-01").unwrap();
    let proof = verify::validate_level_runs(&source, &level).unwrap();
    assert!(proof.reference.report.pass);
    assert!(!proof.naive.report.pass);
    assert!(!proof.blank.report.pass);
    assert_eq!(proof.alternatives.len(), 1);
    assert!(proof.alternatives[0].report.pass);
    let finish = proof
        .reference
        .report
        .targets
        .iter()
        .find(|target| target.metric == cogore_content::Metric::CompletionTime)
        .unwrap();
    assert!(finish.measured > 20.0 && finish.measured < 22.5);
    assert!(proof.reference.report.p99_ms < 150.0);
    assert!(proof.naive.postmortem.iter().any(|step| step.part_id.as_deref() == Some("email") && step.metric == "serviceLatency"));
}

#[test]
fn outbox_retains_committed_orders_through_a_read_view_outage() {
    let source = Source::load(&Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")).unwrap();
    let level = source.load_level("queue-14").unwrap();
    let proof = verify::validate_level_runs(&source, &level).unwrap();
    assert_eq!(proof.reference.report.stars, 3);
    assert!(!proof.naive.report.pass);
    assert!(!proof.blank.report.pass);
    assert!(proof.alternatives[0].report.pass);
    let mismatches = |output: &cogore_sim::SimOutput| {
        output
            .report
            .targets
            .iter()
            .find(|target| target.metric == cogore_content::Metric::DataMismatches)
            .unwrap()
            .measured
    };
    assert!(mismatches(&proof.reference) < 650.0);
    assert!(mismatches(&proof.naive) > 30_000.0);
    // The two classes retain the same fixed dataset when the design changes.
    assert!(
        level
            .spec
            .traffic
            .classes
            .iter()
            .all(|class| class.dataset.as_deref() == Some("orders"))
    );
}

#[test]
fn queue_partition_estimate_uses_capacity_headroom_and_decimal_byte_units() {
    let source = Source::load(&Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")).unwrap();
    let mut level = retired::load(&source, "queue-06");
    let proof = verify::validate_level_runs(&source, &level).unwrap();
    assert!(proof.reference.report.pass);
    assert!(!proof.naive.report.pass);
    assert!(!proof.blank.report.pass);
    assert_eq!(proof.alternatives.len(), 1);
    assert!(proof.alternatives[0].report.pass);
    let estimate = level.spec.estimate.as_mut().unwrap();
    assert_eq!(estimate.answer, 60.0);
    assert_eq!(estimate.unit, "partitions");
    estimate.answer = 30.0;
    assert!(math::validate(&level.spec).is_err());
}

#[test]
fn removing_or_disconnecting_the_queue_cannot_remove_the_fixed_backlog() {
    let source = Source::load(&Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")).unwrap();
    let level = source.load_level("queue-02").unwrap();
    let simulator = verify::simulator(&source, &level.spec).unwrap();
    for keep_disconnected_queue in [false, true] {
        let mut spec = level.spec.clone();
        // This exercises the workload guard without Tune topology protection.
        spec.level_type = cogore_content::LevelType::Build;
        let mut board = source.load_board(&level, &level.spec.reference).unwrap();
        board
            .connections
            .retain(|link| link.from.node != "jobs" && link.to.node != "jobs");
        board.connections.push(
            serde_json::from_value(serde_json::json!({
                "id":"direct", "from":{"node":"users","port":"out"},
                "to":{"node":"worker","port":"in"}, "protocol":"http2"
            }))
            .unwrap(),
        );
        if !keep_disconnected_queue {
            board.parts.retain(|part| part.id != "jobs");
        }
        let output = simulator
            .run(&cogore_sim::SimInput {
                level: spec.clone(),
                board,
                seed: spec.seed,
                options: Default::default(),
                answer: None,
                checkpoints: vec![],
                lab: None,
                par: None,
            })
            .unwrap();
        assert!(!output.report.pass);
        assert!(
            output
                .report
                .limits
                .iter()
                .any(|limit| limit.text_key == "sim.limit.acceptedJobs"
                    && !limit.pass
                    && limit.measured == Some(0.0))
        );
        assert_eq!(
            spec.traffic.classes[0].jobs.as_ref().unwrap().initial_count,
            2_000_000
        );
    }
}

#[test]
fn retry_backoff_recovers_the_same_callers_without_inventing_more_requests() {
    let source = Source::load(&Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")).unwrap();
    let level = source.load_level("queue-19").unwrap();
    let proof = verify::validate_level_runs(&source, &level).unwrap();
    let reference = &proof.reference.report.classes[0];
    let naive = &proof.naive.report.classes[0];
    assert_eq!(reference.requests, 10_000.0);
    assert_eq!(naive.requests, reference.requests);
    assert_eq!(reference.served, reference.requests);
    assert_eq!(reference.errors, 0.0);
    assert!(reference.retries > 0.0);
    assert!(naive.errors > 1_000.0);
    assert!(naive.retries > reference.retries);
    assert!(proof.reference.report.p99_ms < 4_500.0);
    assert_eq!(proof.reference.report.stars, 3);
    assert!(proof.alternatives[0].report.pass);
}

#[test]
fn retained_replay_and_pending_jobs_need_their_own_physical_paths() {
    let source = Source::load(&Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")).unwrap();
    let level = source.load_level("queue-09").unwrap();
    let proof = verify::validate_level_runs(&source, &level).unwrap();
    let measured = |output: &cogore_sim::SimOutput, metric| {
        output
            .report
            .targets
            .iter()
            .find(|target| target.metric == metric)
            .unwrap()
            .measured
    };
    let replay = measured(&proof.reference, cogore_content::Metric::ReplayTime);
    let jobs = measured(&proof.reference, cogore_content::Metric::CompletionTime);
    assert!(replay > 5.0 && replay < 9.0);
    assert!(jobs > 5.0 && jobs < 18.0);
    // Even with the correct answer supplied, the empty event queue cannot
    // replace the disconnected retained source's physical replay path.
    assert!(!proof.choices["queue-both"].physical.report.pass);
    assert!(
        measured(
            &proof.choices["queue-both"].physical,
            cogore_content::Metric::ReplayTime
        ) >= 30.0
    );
    assert_eq!(proof.reference.report.stars, 3);
}
