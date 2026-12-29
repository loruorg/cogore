use cogore_content::{AutoOrNumber, BoardSnapshot, Event, LevelSpec, LevelType, PropertyValue};
use cogore_sim::{SimInput, SimOptions, Simulator};

fn input() -> SimInput {
    let mut level: LevelSpec = serde_json::from_str(include_str!(
        "../../../packages/content/levels/signal/signal-01.json"
    ))
    .unwrap();
    let mut board: BoardSnapshot = serde_json::from_str(include_str!(
        "../../../packages/content/levels/signal/signal-01.ref.json"
    ))
    .unwrap();
    for part in &mut board.parts {
        part.locked = false;
        part.parent = None;
    }
    board.zones.clear();
    level.level_type = LevelType::Build;
    level.limits = Default::default();
    level.time.ticks = 100;
    level.traffic.classes[0].rate.base = 500.0;
    level.given = board.clone();
    SimInput {
        seed: 42,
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
    input.level.given = input.board.clone();
}
fn database(input: &mut SimInput) {
    input.board.parts.retain(|part| part.id != "cache");
    input
        .board
        .connections
        .retain(|link| link.from.node != "cache");
    for link in &mut input.board.connections {
        if link.to.node == "cache" {
            link.to.node = "db".into();
            link.to.port = "in".into();
            link.protocol = cogore_content::Protocol::Sql;
        }
    }
    input.level.given = input.board.clone();
}

#[test]
fn coalescing_reduces_origin_work_but_waits_for_the_real_fill() {
    let mut input = input();
    input.level.traffic.classes[0].read_ratio = 1.0;
    input
        .board
        .connections
        .iter_mut()
        .find(|link| link.from.node == "cache")
        .unwrap()
        .latency = AutoOrNumber::Number(500.0);
    input
        .board
        .connections
        .iter_mut()
        .find(|link| link.from.node == "cache")
        .unwrap()
        .pool
        .max_connections = 1000;
    input.level.given = input.board.clone();
    input.level.events.push(Event::HotKey {
        at: 1.0,
        class: input.level.traffic.primary_class.clone(),
        share: 1.0,
        duration: 2.0,
    });
    let plain = Simulator::default().run(&input).unwrap();
    set(&mut input, "cache", "coalescing", PropertyValue::Bool(true));
    let merged = Simulator::default().run(&input).unwrap();
    let db = merged
        .timeline
        .part_ids
        .iter()
        .position(|id| id == "db")
        .unwrap();
    assert!(
        plain.timeline.frames[10].parts[db].cpu > merged.timeline.frames[10].parts[db].cpu * 10
    );
    assert!(merged.timeline.frames[10].classes[0].p50_ms >= 500.0);
    assert_eq!(merged.timeline.frames[10].classes[0].error_rate, 0.0);
    assert!(merged.timeline.frames[20].classes[0].p50_ms < 100.0);
}

#[test]
fn cache_crash_loses_only_the_unflushed_write_back_queue() {
    let mut input = input();
    input.level.traffic.classes[0].read_ratio = 0.0;
    input.level.traffic.classes[0].rate.base = 100.0;
    input
        .board
        .connections
        .iter_mut()
        .find(|link| link.from.node == "cache")
        .unwrap()
        .latency = AutoOrNumber::Number(1000.0);
    input.level.events.push(Event::Fail {
        at: 0.5,
        part: Some("cache".into()),
        zone: None,
        duration: Some(0.1),
    });
    set(
        &mut input,
        "cache",
        "writePolicy",
        PropertyValue::Text("back".into()),
    );
    let lost = Simulator::default().run(&input).unwrap();
    assert!((lost.report.correctness.lost_writes - 50.0).abs() < 1e-6);
    set(
        &mut input,
        "cache",
        "writePolicy",
        PropertyValue::Text("through".into()),
    );
    assert_eq!(
        Simulator::default()
            .run(&input)
            .unwrap()
            .report
            .correctness
            .lost_writes,
        0.0
    );
}

#[test]
fn primary_failure_keeps_replica_reads_but_sync_writes_need_all_members() {
    let mut input = input();
    database(&mut input);
    input.level.traffic.classes[0].read_ratio = 0.5;
    set(&mut input, "db", "replicas", PropertyValue::Number(3.0));
    set(&mut input, "db", "replicaLagS", PropertyValue::Number(0.5));
    input.level.events.push(Event::Fail {
        at: 2.0,
        part: Some("db".into()),
        zone: None,
        duration: Some(2.0),
    });
    let asynchronous = Simulator::default().run(&input).unwrap();
    assert!(asynchronous.report.correctness.lost_writes > 100.0);
    assert_eq!(asynchronous.timeline.frames[25].classes[0].error_rate, 0.0);
    set(
        &mut input,
        "db",
        "replication",
        PropertyValue::Text("sync".into()),
    );
    let synchronous = Simulator::default().run(&input).unwrap();
    assert_eq!(synchronous.report.correctness.lost_writes, 0.0);
    assert!(synchronous.timeline.frames[25].classes[0].error_rate > 0.25);
    assert!(synchronous.timeline.frames[25].classes[0].error_rate < 0.75);
    assert_eq!(synchronous.timeline.frames[45].classes[0].error_rate, 0.0);
}

#[test]
fn partition_fencing_rejects_minority_writes_and_read_your_writes_removes_stale_reads() {
    let mut input = input();
    database(&mut input);
    set(&mut input, "db", "replicas", PropertyValue::Number(3.0));
    set(&mut input, "db", "replicaLagS", PropertyValue::Number(1.0));
    // The client endpoint is not the DB's incoming service. The group split
    // leaves the request path open and tests the replica decision itself.
    input.level.events.push(Event::Partition {
        at: 1.0,
        a: "db".into(),
        b: "users".into(),
        duration: 2.0,
    });
    let unfenced = Simulator::default().run(&input).unwrap();
    assert!(unfenced.report.correctness.split_brain_writes > 0.0);
    set(&mut input, "db", "fencing", PropertyValue::Bool(true));
    let fenced = Simulator::default().run(&input).unwrap();
    assert_eq!(fenced.report.correctness.split_brain_writes, 0.0);
    assert!(fenced.report.classes[0].errors > unfenced.report.classes[0].errors);
    input.level.events.clear();
    let stale = Simulator::default().run(&input).unwrap();
    assert!(stale.report.correctness.read_your_writes_violations > 0.0);
    set(
        &mut input,
        "db",
        "readYourWrites",
        PropertyValue::Bool(true),
    );
    let sticky = Simulator::default().run(&input).unwrap();
    assert_eq!(sticky.report.correctness.read_your_writes_violations, 0.0);
    assert_eq!(sticky.report.correctness.stale_reads, 0.0);
}

#[test]
fn only_real_client_read_hits_count_and_origin_bytes_follow_the_flow() {
    let mut input = input();
    set(&mut input, "cache", "ttlS", PropertyValue::Number(600.0));
    input.level.traffic.classes[0].read_ratio = 1.0;
    input.level.targets = vec![
        cogore_content::Target {
            metric: cogore_content::Metric::HitRatio,
            class: None,
            min: Some(0.5),
            max: None,
        },
        cogore_content::Target {
            metric: cogore_content::Metric::OriginEgressGb,
            class: None,
            min: None,
            max: Some(1.0),
        },
    ];
    let cached = Simulator::default().run(&input).unwrap();
    assert!(
        cached.report.targets[0].measured > 0.8,
        "{:?}",
        cached.report.targets
    );
    let unused = input
        .board
        .parts
        .iter()
        .find(|part| part.id == "cache")
        .unwrap()
        .clone();
    database(&mut input);
    input.board.parts.push(unused);
    input.level.given = input.board.clone();
    let direct = Simulator::default().run(&input).unwrap();
    assert_eq!(direct.report.targets[0].measured, 0.0);
    assert!(direct.report.targets[1].measured > cached.report.targets[1].measured * 5.0);
    let expected = 500.0 * 10.0 * input.level.traffic.classes[0].resp_bytes as f64 / 1e9;
    assert!((direct.report.targets[1].measured - expected).abs() < 1e-6);
}

#[test]
fn invalidation_bus_uses_a_separate_path_with_real_delay_and_cuts() {
    let mut input = input();
    input.level.time.ticks = 600;
    input.level.traffic.classes[0].read_ratio = 0.9;
    input.level.traffic.classes[0].keys.as_mut().unwrap().count = 1000;
    set(&mut input, "cache", "ttlS", PropertyValue::Number(600.0));
    set(
        &mut input,
        "cache",
        "invalidateOnWrite",
        PropertyValue::Bool(true),
    );
    let mut other = input
        .board
        .parts
        .iter()
        .find(|part| part.id == "cache")
        .unwrap()
        .clone();
    other.id = "cache-b".into();
    input.board.parts.push(other);
    input.board.parts.push(cogore_content::Part {
        id: "bus".into(),
        part_type: "pubsub.managed".into(),
        ..Default::default()
    });
    for (id, source, source_port, target, target_port, protocol) in [
        (
            "api-cache-b",
            "api",
            "out",
            "cache-b",
            "in",
            cogore_content::Protocol::Resp,
        ),
        (
            "cache-b-db",
            "cache-b",
            "out",
            "db",
            "in",
            cogore_content::Protocol::Sql,
        ),
        (
            "changes",
            "db",
            "changes",
            "bus",
            "in",
            cogore_content::Protocol::Amqp,
        ),
        (
            "invalidate-a",
            "bus",
            "out",
            "cache",
            "invalidate",
            cogore_content::Protocol::Amqp,
        ),
        (
            "invalidate-b",
            "bus",
            "out",
            "cache-b",
            "invalidate",
            cogore_content::Protocol::Amqp,
        ),
    ] {
        input.board.connections.push(cogore_content::Connection {
            id: id.into(),
            from: cogore_content::Endpoint {
                node: source.into(),
                port: source_port.into(),
            },
            to: cogore_content::Endpoint {
                node: target.into(),
                port: target_port.into(),
            },
            protocol,
            ..Default::default()
        });
    }
    input.level.given = input.board.clone();
    let simulator = Simulator::default();
    let fast = simulator.run(&input).unwrap();
    let mut slow = input.clone();
    for link in &mut slow.board.connections {
        if link.to.port == "invalidate" {
            link.latency = AutoOrNumber::Number(2000.0);
        }
    }
    slow.level.given = slow.board.clone();
    let slow = simulator.run(&slow).unwrap();
    let mut cut = input.clone();
    for link in &mut cut.board.connections {
        if link.to.port == "invalidate" {
            link.cut = true;
        }
    }
    let cut = simulator.run(&cut).unwrap();
    assert!(
        slow.report.correctness.stale_reads > fast.report.correctness.stale_reads * 3.0,
        "fast {}, slow {}",
        fast.report.correctness.stale_reads,
        slow.report.correctness.stale_reads
    );
    assert!(cut.report.correctness.stale_reads > slow.report.correctness.stale_reads);
    assert_eq!(fast.report.classes[0].requests, 30_000.0);
    assert_eq!(fast.report.classes[0].error_rate, 0.0);
    let bus = fast
        .timeline
        .part_ids
        .iter()
        .position(|id| id == "bus")
        .unwrap();
    assert!(fast.timeline.frames[500].parts[bus].cpu > 0);
}
