use cogore_content::{LevelSpec, Metric, PropertyValue, Target};
use cogore_sim::{SimInput, SimOptions, Simulator};
fn fixture(number: u32, kind: &str) -> SimInput {
    let root =
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../packages/content/levels/wire");
    let level: LevelSpec = serde_json::from_slice(
        &std::fs::read(root.join(format!("wire-{number:02}.json"))).unwrap(),
    )
    .unwrap();
    let board = serde_json::from_slice(
        &std::fs::read(root.join(format!("wire-{number:02}.{kind}.json"))).unwrap(),
    )
    .unwrap();
    SimInput {
        seed: level.seed,
        level,
        board,
        options: SimOptions::default(),
        answer: None,
        checkpoints: vec![],
        lab: None,
        par: None,
    }
}
fn set(input: &mut SimInput, id: &str, key: &str, value: PropertyValue) {
    input
        .board
        .parts
        .iter_mut()
        .find(|part| part.id == id)
        .unwrap()
        .props
        .insert(key.into(), value);
}
fn target(output: &cogore_sim::SimOutput, metric: Metric) -> f64 {
    output
        .report
        .targets
        .iter()
        .find(|target| target.metric == metric)
        .unwrap()
        .measured
}

#[test]
fn real_retry_attempts_use_resources_and_dead_letters_keep_exhausted_messages() {
    let sim = Simulator::default();
    let reference = sim.run(&fixture(17, "ref")).unwrap();
    let naive = sim.run(&fixture(17, "naive")).unwrap();
    assert!(reference.report.pass);
    assert_eq!(reference.report.correctness.lost_writes, 0.0);
    assert!(naive.report.correctness.lost_writes > 0.0);
    assert!(reference.report.classes[0].retries > 0.0);
    assert_eq!(naive.report.classes[0].retries, 0.0);
    assert_eq!(target(&reference, Metric::SecurityScore), 1.0);
    assert_eq!(target(&naive, Metric::SecurityScore), 0.0);
    let mut no_dead_letters = fixture(17, "ref");
    set(
        &mut no_dead_letters,
        "queue",
        "deadLetters",
        PropertyValue::Bool(false),
    );
    let lost = sim.run(&no_dead_letters).unwrap();
    assert!(lost.report.correctness.lost_writes > 0.0);
}

#[test]
fn longer_backoff_keeps_more_work_pending_and_unsigned_retries_stay_unsigned() {
    let sim = Simulator::default();
    let mut fast = fixture(17, "ref");
    fast.level.targets.push(Target {
        metric: Metric::QueueLag,
        class: None,
        min: Some(0.0),
        max: None,
    });
    let normal = sim.run(&fast).unwrap();
    let mut slow = fast;
    let link = slow
        .board
        .connections
        .iter_mut()
        .find(|link| link.id == "sender-receiver")
        .unwrap();
    link.backoff.base_ms = 5000.0;
    link.backoff.max_ms = 5000.0;
    set(
        &mut slow,
        "sender",
        "signRequests",
        PropertyValue::Bool(false),
    );
    let delayed = sim.run(&slow).unwrap();
    assert!(target(&delayed, Metric::QueueLag) > target(&normal, Metric::QueueLag));
    assert_eq!(target(&delayed, Metric::SecurityScore), 0.0);
}

#[test]
fn mqtt_replays_retained_state_after_reconnect_and_charges_delivery_work() {
    let sim = Simulator::default();
    let mut input = fixture(26, "ref");
    let output = sim.run(&input).unwrap();
    assert!(output.report.pass);
    assert_eq!(output.report.correctness.lost_writes, 0.0);
    let broker = output
        .timeline
        .part_ids
        .iter()
        .position(|id| id == "broker")
        .unwrap();
    assert!(output.timeline.frames[5].parts[broker].cpu > 200);
    assert!(output.timeline.frames[90].parts[broker].queue > 0);
    assert_eq!(output.timeline.frames[150].parts[broker].queue, 0);
    set(
        &mut input,
        "broker",
        "retainedCommands",
        PropertyValue::Bool(false),
    );
    let unretained = sim.run(&input).unwrap();
    assert!((unretained.report.correctness.lost_writes - 10_000.0).abs() < 0.01);
    assert!(!sim.run(&fixture(26, "naive")).unwrap().report.pass);
}

#[test]
fn a_replacement_or_empty_board_cannot_remove_the_fixed_subscriber_workload() {
    let sim = Simulator::default();
    let mut input = fixture(26, "ref");
    let broker = input
        .board
        .parts
        .iter_mut()
        .find(|part| part.id == "broker")
        .unwrap();
    broker.id = "replacement".into();
    broker.props.remove("subscriberCount");
    broker.props.remove("offlineFraction");
    broker.props.remove("subscriberReconnectS");
    input.board.connections[0].to.node = "replacement".into();
    let changed = sim.run(&input).unwrap();
    assert!(
        changed
            .report
            .limits
            .iter()
            .any(|limit| !limit.pass && limit.text_key == "sim.limit.fixedMeasurement")
    );
    input.board.parts.retain(|part| part.id != "replacement");
    input.board.connections.clear();
    let empty = sim.run(&input).unwrap();
    assert!(
        empty
            .report
            .limits
            .iter()
            .any(|limit| !limit.pass && limit.text_key == "sim.limit.subscriberWorkload")
    );
}

#[test]
fn cutting_the_publisher_cannot_hide_missing_subscriber_commands() {
    let mut input = fixture(26, "ref");
    input.board.connections[0].cut = true;
    let output = Simulator::default().run(&input).unwrap();
    assert!(!output.report.pass);
    assert!((output.report.correctness.lost_writes - 200_000.0).abs() < 1e-6);
}
