use cogore_content::{Event, LevelSpec, LevelType, PropertyValue};
use cogore_sim::{SimInput, SimOptions, Simulator};
fn input() -> SimInput {
    let mut level: LevelSpec = serde_json::from_str(include_str!(
        "../../../packages/content/levels/wire/wire-02.json"
    ))
    .unwrap();
    let board: cogore_content::BoardSnapshot = serde_json::from_value(serde_json::json!({"schema":1,"catalogVersion":"1","priceTable":"2026-10","parts":[
        {"id":"users","type":"client.web","props":{"newConnectionRatio":0,"connections":1000}},
        {"id":"front","type":"svc.worker","props":{"vcpu":1,"ramGb":1}},
        {"id":"receiver","type":"ext.api","props":{"vcpu":4,"ramGb":4,"errorRate":0,"rpm":100000,"tpm":10000000}}
    ],"connections":[
        {"id":"request","from":{"node":"users","port":"out"},"to":{"node":"front","port":"in"},"protocol":"http2"},
        {"id":"call","from":{"node":"front","port":"out"},"to":{"node":"receiver","port":"in"},"protocol":"http2","bandwidth":10}
    ],"zones":[]})).unwrap();
    level.level_type = LevelType::Build;
    level.time.ticks = 50;
    level.events.clear();
    level.targets = vec![cogore_content::Target {
        metric: cogore_content::Metric::ErrorRate,
        class: None,
        min: None,
        max: Some(1.0),
    }];
    level.choose = None;
    level.limits = Default::default();
    level.limits.budget_usd_per_month = None;
    level.given = board.clone();
    level.traffic.classes[0].from = "users".into();
    level.traffic.classes[0].rate.base = 100.0;
    SimInput {
        seed: 77,
        level,
        board,
        options: SimOptions::default(),
        answer: None,
        checkpoints: vec![],
        lab: None,
        par: None,
    }
}
fn set(input: &mut SimInput, key: &str, value: PropertyValue) {
    input
        .board
        .parts
        .iter_mut()
        .find(|part| part.id == "front")
        .unwrap()
        .props
        .insert(key.into(), value);
}

#[test]
fn client_connection_retry_is_counted_once_and_includes_backoff_latency() {
    let mut input = input();
    input.level.traffic.classes[0].rate = serde_json::from_value(serde_json::json!({"base":10,"curve":"points","points":[{"at":0,"rate":10},{"at":0.09,"rate":10},{"at":0.1,"rate":0},{"at":5,"rate":0}]})).unwrap();
    let link = &mut input.board.connections[0];
    link.retries = 2;
    link.backoff.base_ms = 100.0;
    link.backoff.max_ms = 1000.0;
    link.jitter = 0.0;
    input.level.events.push(Event::Cut {
        at: 0.0,
        connection: "request".into(),
        duration: Some(0.15),
    });
    let report = Simulator::default().run(&input).unwrap().report;
    assert_eq!(report.classes[0].requests, 1.0);
    assert_eq!(report.classes[0].served, 1.0);
    assert_eq!(report.classes[0].errors, 0.0);
    assert_eq!(report.classes[0].retries, 2.0);
    assert!(report.p50_ms >= 300.0);
}

#[test]
fn circuit_breaker_stops_calls_then_probes_and_recovers() {
    let mut input = input();
    for (key, value) in [
        ("circuitBreaker", PropertyValue::Bool(true)),
        ("breakerThreshold", PropertyValue::Number(0.5)),
        ("breakerWindowS", PropertyValue::Number(0.2)),
        ("breakerCooldownS", PropertyValue::Number(0.3)),
    ] {
        set(&mut input, key, value);
    }
    input.level.events.push(Event::Fail {
        at: 0.0,
        part: Some("receiver".into()),
        zone: None,
        duration: Some(1.0),
    });
    let output = Simulator::default().run(&input).unwrap();
    let link = output
        .timeline
        .connection_ids
        .iter()
        .position(|id| id == "call")
        .unwrap();
    assert_eq!(output.timeline.frames[1].connections[link].util, 0);
    assert!(output.timeline.frames[20].connections[link].util > 0);
    assert_eq!(output.timeline.frames[20].classes[0].error_rate, 0.0);
}

#[test]
fn autoscaling_waits_for_boot_and_bills_the_added_capacity() {
    let mut input = input();
    input.board.parts.retain(|part| part.id != "receiver");
    input.board.connections.retain(|link| link.id != "call");
    input.level.given = input.board.clone();
    input.level.traffic.classes[0].rate.base = 10_000.0;
    for (key, value) in [
        ("autoscale", PropertyValue::Bool(true)),
        ("minReplicas", PropertyValue::Number(1.0)),
        ("maxReplicas", PropertyValue::Number(4.0)),
        ("bootS", PropertyValue::Number(1.0)),
        ("cooldownS", PropertyValue::Number(10.0)),
    ] {
        set(&mut input, key, value);
    }
    // Boot time is a measured fact in this authored scaling scenario.
    input.level.given = input.board.clone();
    let output = Simulator::default().run(&input).unwrap();
    let front = output
        .timeline
        .part_ids
        .iter()
        .position(|id| id == "front")
        .unwrap();
    assert_eq!(output.timeline.frames[5].parts[front].cpu, 255);
    assert!(output.timeline.frames[45].parts[front].cpu < 210);
    assert!(output.report.cost_usd_month > 4.0 && output.report.cost_usd_month <= 16.0);
    let invoice: f64 = output
        .report
        .invoice
        .iter()
        .map(|line| line.cost_usd_month)
        .sum();
    assert!((invoice - output.report.cost_usd_month).abs() < 0.000_001);
}
