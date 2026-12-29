use cogore_content::{AutoOrNumber, Event, LevelSpec, PlayerAnswer, PropertyValue};
use cogore_sim::{SimInput, SimOptions, Simulator};
fn input() -> SimInput {
    let level: LevelSpec = serde_json::from_str(include_str!(
        "../../../packages/content/levels/scale/scale-02.json"
    ))
    .unwrap();
    let board = serde_json::from_str(include_str!(
        "../../../packages/content/levels/scale/scale-02.ref.json"
    ))
    .unwrap();
    SimInput {
        seed: level.seed,
        level,
        board,
        answer: Some(PlayerAnswer::Choose {
            option: "least-connections".into(),
        }),
        checkpoints: vec![],
        lab: None,
        par: None,
        options: SimOptions {
            visual: false,
            ..Default::default()
        },
    }
}
#[test]
fn actual_uneven_backends_pass_only_with_duration_aware_routing() {
    let selected = input();
    let sim = Simulator::default();
    let output = sim.run(&selected).unwrap();
    assert!(output.report.pass, "{:?}", output.report.targets);
    assert_eq!(output.report.classes[0].served, 18_000.0);
    assert_eq!(output.report.classes[0].errors, 0.0);
    assert!(output.report.p99_ms < 315.0);
    let mut naive = selected.clone();
    naive.board = serde_json::from_str(include_str!(
        "../../../packages/content/levels/scale/scale-02.naive.json"
    ))
    .unwrap();
    // Keep the correct answer: the failed result must come from physical work.
    let output = sim.run(&naive).unwrap();
    assert!(!output.report.pass);
    assert!(output.report.p99_ms > 350.0);
    assert!(
        output
            .postmortem
            .iter()
            .any(|step| step.part_id.as_deref() == Some("long") && step.metric == "cpu")
    );
}
#[test]
fn failed_backend_stops_receiving_work_after_health_delay_and_returns_after_recovery() {
    let mut selected = input();
    let balance = selected
        .board
        .parts
        .iter_mut()
        .find(|part| part.id == "balance")
        .unwrap();
    balance
        .props
        .insert("healthIntervalS".into(), PropertyValue::Number(0.1));
    balance
        .props
        .insert("healthThreshold".into(), PropertyValue::Number(1.0));
    selected.level.events.push(Event::Fail {
        at: 2.0,
        part: Some("long".into()),
        zone: None,
        duration: Some(2.0),
    });
    let mut engine = Simulator::default().engine(&selected).unwrap();
    let long = engine
        .part_ids()
        .iter()
        .position(|id| id == "long")
        .unwrap();
    engine.step(10).unwrap();
    assert!(engine.frame().parts[long].cpu > 0);
    engine.step(20).unwrap();
    assert_eq!(engine.frame().parts[long].cpu, 0);
    assert_eq!(engine.frame().classes[0].served_rate, 300.0);
    engine.step(20).unwrap();
    assert!(engine.frame().parts[long].cpu > 0);
    assert_eq!(engine.frame().classes[0].served_rate, 300.0);
}
#[test]
fn backend_network_time_holds_connections_even_when_cpu_work_is_equal() {
    let mut selected = input();
    for board in [&mut selected.board, &mut selected.level.given] {
        board
            .parts
            .iter_mut()
            .find(|part| part.id == "long")
            .unwrap()
            .props
            .insert("cpuMs".into(), PropertyValue::Number(1.0));
        board
            .connections
            .iter_mut()
            .find(|link| link.id == "balance-long")
            .unwrap()
            .latency = AutoOrNumber::Number(100.0);
    }
    let mut engine = Simulator::default().engine(&selected).unwrap();
    let short = engine
        .part_ids()
        .iter()
        .position(|id| id == "short")
        .unwrap();
    let long = engine
        .part_ids()
        .iter()
        .position(|id| id == "long")
        .unwrap();
    engine.step(20).unwrap();
    assert!(engine.frame().parts[short].cpu > 20);
    assert!(engine.frame().parts[long].cpu < engine.frame().parts[short].cpu / 10);
    assert_eq!(engine.frame().classes[0].served_rate, 300.0);
}
