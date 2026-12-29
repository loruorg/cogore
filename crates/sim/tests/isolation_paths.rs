use cogore_content::{BoardCheckpoint, BoardSnapshot, PropertyValue};
use cogore_sim::{SimInput, SimOptions, Simulator, report::LimitResult};

fn input() -> SimInput {
    let level = serde_json::from_str(include_str!(
        "../../../packages/content/levels/scale/scale-20.json"
    ))
    .unwrap();
    let board = serde_json::from_str(include_str!(
        "../../../packages/content/levels/scale/scale-20.ref.json"
    ))
    .unwrap();
    let mut input = SimInput {
        level,
        board,
        seed: 3_046_291,
        answer: None,
        checkpoints: vec![],
        lab: None,
        par: None,
        options: SimOptions {
            stop_on_fail: false,
            visual: false,
            ..Default::default()
        },
    };
    input.level.isolation_rules = serde_json::from_value(serde_json::json!([
        {"classes":["checkout","batch"], "resource":"serviceWorkerPool"}
    ]))
    .unwrap();
    input
}

fn check(report: &cogore_sim::report::TestReport) -> &LimitResult {
    report
        .limits
        .iter()
        .find(|limit| limit.text_key == "sim.limit.workerIsolation")
        .unwrap()
}

fn mixed(input: &mut SimInput) {
    for board in [&mut input.board, &mut input.level.given] {
        let shared = board
            .parts
            .iter_mut()
            .find(|part| part.id == "shared")
            .unwrap();
        for (key, value) in [("vcpu", 32.0), ("ramGb", 8.0), ("workerPool", 256.0)] {
            shared
                .props
                .insert(key.into(), PropertyValue::Number(value));
        }
    }
    input.level.limits.budget_usd_per_month = None;
    input
        .board
        .connections
        .iter_mut()
        .find(|link| link.id == "batch-shared")
        .unwrap()
        .to
        .node = "shared".into();
}

#[test]
fn spare_capacity_and_unused_parts_cannot_hide_shared_work() {
    let selected = input();
    let sim = Simulator::default();
    let separate = sim.run(&selected).unwrap();
    assert!(check(&separate.report).pass);
    let mut shared = selected.clone();
    mixed(&mut shared);
    let output = sim.run(&shared).unwrap();
    assert!(output.report.targets.iter().all(|target| target.pass));
    assert_eq!(check(&output.report).part_ids, ["shared"]);
    assert_eq!(check(&output.report).measured, Some(1.0));
    assert!(!check(&output.report).pass);
    assert!(!output.report.pass);
    // The spare worker has no work. Its presence does not clear or add a fault.
    assert!(
        !check(&output.report)
            .part_ids
            .contains(&"batch-workers".into())
    );
    assert!(!sim.verify(&shared, &separate.report).unwrap().accepted);
    shared.level.isolation_rules.clear();
    assert!(
        sim.run(&shared)
            .unwrap()
            .report
            .targets
            .iter()
            .all(|target| target.pass)
    );
    // A new run starts a new history.
    assert!(check(&sim.run(&selected).unwrap().report).pass);
}

#[test]
fn a_later_checkpoint_cannot_erase_a_shared_owner() {
    let mut selected = input();
    selected.level.level_type = cogore_content::LevelType::Survive;
    selected.level.survive = Some(serde_json::from_value(serde_json::json!({
        "requiredSloFraction":0.0,
        "waves":[{"at":0,"duration":60,"rateFactor":1,"budgetGrant":0,"buildSeconds":10,"events":[]}]
    })).unwrap());
    let mut separate = selected.board.clone();
    mixed(&mut selected);
    let measured = selected
        .board
        .parts
        .iter()
        .find(|part| part.id == "shared")
        .unwrap()
        .clone();
    *separate
        .parts
        .iter_mut()
        .find(|part| part.id == "shared")
        .unwrap() = measured;
    selected.checkpoints.push(BoardCheckpoint {
        tick: 50,
        board: separate,
    });
    let mut engine = Simulator::default().engine(&selected).unwrap();
    engine.step(1).unwrap();
    assert!(!check(&engine.summary().report).pass);
    engine.step(100).unwrap();
    assert_eq!(check(&engine.summary().report).part_ids, ["shared"]);
}

#[test]
fn sequential_classes_in_one_owner_still_share_the_run_worker_pool() {
    let mut selected = input();
    mixed(&mut selected);
    selected.level.traffic.classes[0].rate = serde_json::from_value(serde_json::json!({
        "base":1500,"curve":"points","points":[
            {"at":0,"rate":1500},{"at":4.9,"rate":1500},{"at":5,"rate":0},{"at":60,"rate":0}
        ]
    }))
    .unwrap();
    selected.level.traffic.classes[1].rate = serde_json::from_value(serde_json::json!({
        "base":0,"curve":"points","points":[
            {"at":0,"rate":0},{"at":4.9,"rate":0},{"at":5,"rate":600},{"at":60,"rate":600}
        ]
    }))
    .unwrap();
    let mut engine = Simulator::default().engine(&selected).unwrap();
    engine.step(50).unwrap();
    assert!(check(&engine.summary().report).pass);
    engine.step(1).unwrap();
    assert!(!check(&engine.summary().report).pass);
    assert_eq!(check(&engine.summary().report).part_ids, ["shared"]);
}

#[test]
fn shared_network_and_database_work_remain_outside_service_pool_rules() {
    let mut selected = input();
    let extra: BoardSnapshot = serde_json::from_value(serde_json::json!({
        "schema":1,"catalogVersion":"1","priceTable":"2026-10",
        "parts":[
            {"id":"network","type":"net.lb.l7","x":600,"y":100,"parent":null,"props":{},"locked":false},
            {"id":"database","type":"db.kv","x":800,"y":100,"parent":null,"props":{"vcpu":16,"ramGb":8},"locked":false}
        ],
        "connections":[
            {"id":"checkout-network","from":{"node":"shared","port":"out"},"to":{"node":"network","port":"in"},"protocol":"http2"},
            {"id":"batch-network","from":{"node":"batch-workers","port":"out"},"to":{"node":"network","port":"in"},"protocol":"http2"},
            {"id":"network-database","from":{"node":"network","port":"out"},"to":{"node":"database","port":"in"},"protocol":"http2"}
        ],"zones":[]
    })).unwrap();
    selected.board.parts.extend(extra.parts);
    selected.board.connections.extend(extra.connections);
    selected.level.limits.allowed_parts.clear();
    selected.level.limits.max_parts = None;
    selected.level.limits.budget_usd_per_month = None;
    let output = Simulator::default().run(&selected).unwrap();
    assert!(check(&output.report).pass);
    assert!(output.report.classes.iter().all(|class| class.served > 0.0));
}

#[cfg(feature = "replay-state")]
#[test]
fn exact_restore_keeps_owner_history_and_future_failure() {
    use cogore_sim::replay_codec::StateBuffer;
    let mut selected = input();
    mixed(&mut selected);
    let sim = Simulator::default();
    let mut source = sim.live_engine(&selected).unwrap();
    let mut target = sim.live_engine(&selected).unwrap();
    source.step(50).unwrap();
    target.step(100).unwrap();
    let mut bytes = StateBuffer::new(4_000_000).unwrap();
    source.save_replay_state([5; 32], &mut bytes).unwrap();
    target
        .restore_replay_state([5; 32], bytes.bytes(), bytes.capacity())
        .unwrap();
    assert_eq!(source.summary(), target.summary());
    assert!(!check(&target.summary().report).pass);
    source.step(50).unwrap();
    target.step(50).unwrap();
    assert_eq!(source.summary(), target.summary());
}
