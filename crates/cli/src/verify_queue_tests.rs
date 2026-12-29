//! Boundary checks use actual native reports, not fabricated passing evidence.
use super::*;
#[path = "../tests/support/work_queue_v2_boundary.rs"]
mod fixture;

#[test]
fn v2_intended_failures_match_only_the_observed_closed_key_and_actor() {
    let (_scratch, source) = fixture::isolated();
    let challenge = source.challenge("work-queue").unwrap();
    for (index, stage) in challenge.stages.iter().enumerate() {
        let loaded = LoadedLevel {
            path: source.content.join("challenges/work-queue.json"),
            spec: stage.level.clone(),
        };
        let (concept, key) = fixture::PAIRS[index];
        let sim = simulator(&source, &stage.level).unwrap();
        let output = sim
            .run(&input(
                &stage.level,
                source.load_board(&loaded, &stage.level.naive).unwrap(),
                RunFixture::default(),
                false,
                false,
                None,
            ))
            .unwrap();
        let mut expected = ExpectedFailure {
            concept: concept.into(),
            part: None,
            metric: Some("invariant_violation".into()),
            text_key: Some(key.into()),
        };
        assert!(
            failure_matches(&stage.level, &expected, &output),
            "{}: {:?}",
            stage.id,
            output.postmortem
        );
        for wrong in [
            "lab.workQueue.overlap",
            "lab.workQueueV2.witness.invented",
            "lab.workQueueV2.witness.exhaustedPendingRetention",
            "lab.workQueueV2.expectedOutcome.extra",
        ] {
            expected.text_key = Some(wrong.into());
            assert!(!failure_matches(&stage.level, &expected, &output));
        }
        expected.text_key = Some(key.into());
        expected.part = Some("not-an-observed-actor".into());
        assert!(!failure_matches(&stage.level, &expected, &output));
        expected.part = None;
        expected.metric = None;
        assert!(!failure_matches(&stage.level, &expected, &output));
        expected.metric = Some("invariant_violation".into());
        expected.concept = "not-the-intended-law".into();
        assert!(!failure_matches(&stage.level, &expected, &output));
        expected.concept = concept.into();
        let passing = sim
            .run(&input(
                &stage.level,
                source.load_board(&loaded, &stage.level.reference).unwrap(),
                RunFixture::default(),
                true,
                false,
                None,
            ))
            .unwrap();
        assert!(passing.report.pass);
        assert!(!failure_matches(&stage.level, &expected, &passing));
    }
}

#[test]
fn v1_actual_witness_stays_valid_and_rejects_v2_namespace() {
    let source = crate::v1_fixture::source();
    let challenge = source.challenge("work-queue").unwrap();
    let level = &challenge.stages[0].level;
    let model = serde_json::to_value(&level.lab).unwrap();
    assert_eq!(model["kind"], "workQueue");
    assert_eq!(model["source"]["schema"], 1);
    let loaded = LoadedLevel {
        path: source.content.join("challenges/work-queue.json"),
        spec: level.clone(),
    };
    let output = simulator(&source, level)
        .unwrap()
        .run(&input(
            level,
            source.load_board(&loaded, &level.naive).unwrap(),
            RunFixture::default(),
            false,
            false,
            None,
        ))
        .unwrap();
    let mut expected = ExpectedFailure {
        concept: "concurrency".into(),
        part: None,
        metric: Some("invariant_violation".into()),
        text_key: Some("lab.workQueue.overlap".into()),
    };
    assert!(failure_matches(level, &expected, &output));
    expected.text_key = Some("lab.workQueueV2.witness.overlap".into());
    assert!(!failure_matches(level, &expected, &output));
}
