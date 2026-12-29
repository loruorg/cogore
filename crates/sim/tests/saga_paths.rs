use cogore_content::{LevelSpec, Metric, PropertyValue};
use cogore_sim::{SimInput, SimOptions, Simulator};
fn fixture(kind: &str) -> SimInput {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../packages/content/levels/queue");
    let level: LevelSpec =
        serde_json::from_slice(&std::fs::read(root.join("queue-13.json")).unwrap()).unwrap();
    SimInput {
        seed: level.seed,
        level,
        board: serde_json::from_slice(
            &std::fs::read(root.join(format!("queue-13.{kind}.json"))).unwrap(),
        )
        .unwrap(),
        answer: None,
        checkpoints: vec![],
        lab: None,
        par: None,
        options: SimOptions::default(),
    }
}
#[test]
fn failed_shipping_needs_real_reverse_actions_and_a_completed_journal() {
    let sim = Simulator::default();
    let request = fixture("ref");
    let output = sim.run(&request).unwrap();
    assert!(output.report.pass, "{:?}", output.report);
    let node = |id: &str| {
        output
            .timeline
            .part_ids
            .iter()
            .position(|part| part == id)
            .unwrap()
    };
    for id in ["reserve", "charge", "release", "refund"] {
        assert!(
            output
                .timeline
                .frames
                .iter()
                .any(|frame| frame.parts[node(id)].cpu > 0),
            "{id}"
        );
    }
    let naive = sim.run(&fixture("naive")).unwrap();
    assert!(
        naive
            .report
            .targets
            .iter()
            .any(|target| target.metric == Metric::DataMismatches && target.measured == 20.0)
    );
    assert!(!naive.report.pass);
    let mut slow = request.clone();
    slow.board
        .connections
        .iter_mut()
        .find(|link| link.to.node == "refund")
        .unwrap()
        .latency = cogore_content::AutoOrNumber::Number(5000.0);
    let slow = sim.run(&slow).unwrap();
    let time = |output: &cogore_sim::SimOutput| {
        output
            .report
            .targets
            .iter()
            .find(|target| target.metric == Metric::CompletionTime)
            .unwrap()
            .measured
    };
    assert!(time(&slow) > time(&output) + 4.0);
    let mut missing = request;
    missing
        .board
        .connections
        .retain(|link| link.to.node != "refund");
    let missing = sim.run(&missing).unwrap();
    assert!(
        missing
            .report
            .limits
            .iter()
            .any(|limit| !limit.pass && limit.text_key == "sim.limit.sagaComplete")
    );
}
#[test]
fn a_coordinator_control_does_not_replace_the_compensation_path() {
    let mut request = fixture("ref");
    request
        .board
        .parts
        .iter_mut()
        .find(|part| part.id == "coordinator")
        .unwrap()
        .props
        .insert("compensate".into(), PropertyValue::Bool(false));
    let output = Simulator::default().run(&request).unwrap();
    assert!(
        output
            .report
            .targets
            .iter()
            .any(|target| target.metric == Metric::DataMismatches && target.measured > 0.0)
    );
}
#[test]
fn checkpoint_policy_keeps_already_completed_saga_effects() {
    let mut request = fixture("naive");
    request.level.level_type = cogore_content::LevelType::Survive;
    request.level.survive = Some(serde_json::from_value(serde_json::json!({"requiredSloFraction":0,"waves":[{"at":0,"duration":30,"rateFactor":1,"budgetGrant":0,"buildSeconds":5,"events":[]}]})).unwrap());
    request.checkpoints.push(cogore_content::BoardCheckpoint {
        tick: 5,
        board: fixture("ref").board,
    });
    let output = Simulator::default().run(&request).unwrap();
    assert!(output.report.pass, "{:?}", output.report);
    assert_eq!(output.report.correctness.duplicates, 0.0);
    assert!(
        output
            .report
            .targets
            .iter()
            .any(|target| target.metric == Metric::DataMismatches && target.measured == 0.0)
    );
}
