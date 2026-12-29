use cogore_content::{
    BoardSnapshot, Connection, Endpoint, LevelSpec, LevelType, Metric, Part, PropertyValue,
    Protocol, Target,
};
use cogore_sim::{SimInput, SimOptions, Simulator};

fn input(kind: &str, props: &[(&str, f64)], read_ratio: f64, rate: f64) -> SimInput {
    let mut level: LevelSpec = serde_json::from_str(include_str!(
        "../../../packages/content/levels/signal/signal-01.json"
    ))
    .unwrap();
    level.level_type = LevelType::Build;
    level.limits = Default::default();
    level.targets = vec![Target {
        metric: Metric::ErrorRate,
        class: None,
        min: None,
        max: Some(0.01),
    }];
    level.events.clear();
    level.traffic.classes[0].read_ratio = read_ratio;
    level.traffic.classes[0].rate.base = rate;
    level.traffic.classes[0].req_bytes = 1000;
    level.traffic.classes[0].resp_bytes = 1000;
    let mut database = Part {
        id: "db".into(),
        part_type: kind.into(),
        ..Default::default()
    };
    for (key, value) in props {
        database
            .props
            .insert((*key).into(), PropertyValue::Number(*value));
    }
    let board = BoardSnapshot {
        parts: vec![
            Part {
                id: "users".into(),
                part_type: "client.web".into(),
                ..Default::default()
            },
            database,
        ],
        connections: vec![Connection {
            id: "request".into(),
            from: Endpoint {
                node: "users".into(),
                port: "out".into(),
            },
            to: Endpoint {
                node: "db".into(),
                port: "in".into(),
            },
            protocol: if kind == "db.postgres" {
                Protocol::Sql
            } else {
                Protocol::Http2
            },
            ..Default::default()
        }],
        ..Default::default()
    };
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

fn set(input: &mut SimInput, key: &str, value: PropertyValue) {
    input.board.parts[1].props.insert(key.into(), value);
}

#[test]
fn deep_offset_reads_pay_for_discarded_rows() {
    let mut request = input(
        "db.postgres",
        &[("queryOffset", 249950.0), ("pageSize", 50.0), ("vcpu", 4.0)],
        1.0,
        500.0,
    );
    let offset = Simulator::default().run(&request).unwrap();
    set(
        &mut request,
        "pagination",
        PropertyValue::Text("keyset".into()),
    );
    let keyset = Simulator::default().run(&request).unwrap();
    assert!(offset.report.p99_ms > 1000.0);
    assert!(keyset.report.p99_ms < 100.0);
    assert!(offset.report.classes[0].errors > keyset.report.classes[0].errors);
}

#[test]
fn compaction_backlog_stalls_the_real_write_path() {
    let mut request = input(
        "db.kv",
        &[
            ("vcpu", 8.0),
            ("writeAmplification", 10.0),
            ("initialCompactionDebtMb", 512.0),
            ("compactionStallMb", 1024.0),
            ("compactionMbS", 20.0),
            ("diskMbS", 50.0),
        ],
        0.0,
        10_000.0,
    );
    let stalled = Simulator::default().run(&request).unwrap();
    set(&mut request, "compactionMbS", PropertyValue::Number(160.0));
    set(&mut request, "diskMbS", PropertyValue::Number(200.0));
    let drained = Simulator::default().run(&request).unwrap();
    assert!(
        stalled
            .postmortem
            .iter()
            .any(|step| step.metric == "compaction")
    );
    assert!(stalled.report.classes[0].errors > 100_000.0);
    assert_eq!(drained.report.classes[0].errors, 0.0);
    assert!(drained.report.p99_ms < 100.0);
}

#[test]
fn search_freshness_depends_on_refresh_and_index_work() {
    let mut request = input(
        "db.search",
        &[
            ("refreshIntervalS", 10.0),
            ("shards", 4.0),
            ("vcpu", 2.0),
            ("indexDocuments", 10_000_000.0),
        ],
        1.0 / 3.0,
        1500.0,
    );
    request.level.targets.clear();
    request.level.targets.push(Target {
        metric: Metric::Freshness,
        class: None,
        min: None,
        max: Some(5000.0),
    });
    let slow = Simulator::default().run(&request).unwrap();
    assert!(!slow.report.pass);
    assert!(slow.report.targets[0].measured >= 9900.0);
    set(&mut request, "refreshIntervalS", PropertyValue::Number(1.0));
    let fast = Simulator::default().run(&request).unwrap();
    assert!(fast.report.pass, "{:?}", fast.report.targets);
    assert!(fast.report.targets[0].measured <= 1000.0 + 1e-6);
    set(&mut request, "vcpu", PropertyValue::Number(0.05));
    set(&mut request, "shards", PropertyValue::Number(1.0));
    let overloaded = Simulator::default().run(&request).unwrap();
    assert!(!overloaded.report.pass);
    assert!(overloaded.report.targets[0].measured > 5000.0);
}

#[test]
fn replacing_a_database_cannot_remove_fixed_storage_work() {
    for (kind, key, value, replacement) in [
        ("db.postgres", "queryOffset", 249950.0, 0.0),
        ("db.postgres", "datasetGb", 500.0, 0.0),
        ("db.kv", "writeAmplification", 10.0, 1.0),
        ("db.kv", "initialCompactionDebtMb", 512.0, 0.0),
    ] {
        let mut request = input(kind, &[(key, value)], 0.5, 100.0);
        request.board.parts[1].id = "replacement".into();
        request.board.connections[0].to.node = "replacement".into();
        set(&mut request, key, PropertyValue::Number(replacement));
        let check = Simulator::default().validate_board(&request.level, &request.board);
        assert!(!check.valid, "{kind}.{key}");
        assert!(
            check
                .limits
                .iter()
                .any(|limit| !limit.pass && limit.text_key == "sim.limit.storageWorkload")
        );
    }
}

fn authored(number: u32) -> SimInput {
    let mut root = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../packages/content/levels/store");
    // Retired levels (A.19) keep a frozen copy with the CLI fixtures.
    if !root.join(format!("store-{number:02}.json")).exists() {
        root = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../cli/tests/fixtures/retired-levels/levels/store");
    }
    let level: LevelSpec = serde_json::from_slice(
        &std::fs::read(root.join(format!("store-{number:02}.json"))).unwrap(),
    )
    .unwrap();
    SimInput {
        seed: level.seed,
        level,
        board: serde_json::from_slice(
            &std::fs::read(root.join(format!("store-{number:02}.ref.json"))).unwrap(),
        )
        .unwrap(),
        options: SimOptions::default(),
        answer: None,
        checkpoints: vec![],
        lab: None,
        par: None,
    }
}

#[test]
fn hash_partitions_cannot_split_one_logical_counter_without_sharding() {
    let mut request = authored(10);
    let working = Simulator::default().run(&request).unwrap();
    assert!(working.report.pass);
    let counter = request
        .board
        .parts
        .iter_mut()
        .find(|part| part.id == "counter")
        .unwrap();
    counter
        .props
        .insert("shardedCounter".into(), PropertyValue::Bool(false));
    counter
        .props
        .insert("partitions".into(), PropertyValue::Number(100000.0));
    let one_key = Simulator::default().run(&request).unwrap();
    assert!(!one_key.report.pass);
    assert!(
        one_key
            .postmortem
            .iter()
            .any(|step| step.metric == "hotKey")
    );
}

#[test]
fn snapshot_wal_and_real_restore_transfer_meet_the_recovery_targets() {
    let request = authored(20);
    let output = Simulator::default().run(&request).unwrap();
    assert!(
        output.report.pass,
        "{:?} {:?}",
        output.report.targets, output.report.limits
    );
    let rto = output
        .report
        .targets
        .iter()
        .find(|target| target.metric == Metric::Rto)
        .unwrap()
        .measured;
    assert!((2000.0..2020.0).contains(&rto));
    assert!(output.report.classes[0].errors > 100_000.0);
    let egress: f64 = output
        .report
        .invoice
        .iter()
        .filter(|line| line.item == "egress.origin")
        .map(|line| line.quantity)
        .sum();
    assert!(
        (500.0..502.0).contains(&egress),
        "one injected restore costs one transfer: {egress}"
    );
    let mut engine = Simulator::default().engine(&request).unwrap();
    engine.step(request.level.time.ticks).unwrap();
    assert_eq!(engine.output().hash, output.hash);
    assert_eq!(
        engine.snapshot_at(200).unwrap(),
        output.timeline.frames[200]
    );
}

#[test]
fn an_incomplete_backup_cannot_restore_and_a_cut_delays_real_recovery() {
    let mut request = authored(20);
    request.level.events.push(cogore_content::Event::Cut {
        at: 0.0,
        connection: "db-backup".into(),
        duration: Some(1801.0),
    });
    let incomplete = Simulator::default().run(&request).unwrap();
    assert!(!incomplete.report.pass);
    assert!(
        incomplete
            .report
            .limits
            .iter()
            .any(|limit| !limit.pass && limit.text_key == "sim.limit.restoreComplete")
    );
    request.level.events.pop();
    request.level.events.push(cogore_content::Event::Cut {
        at: 2000.0,
        connection: "db-backup".into(),
        duration: Some(2000.0),
    });
    let delayed = Simulator::default().run(&request).unwrap();
    assert!(!delayed.report.pass);
    assert!(
        delayed
            .report
            .targets
            .iter()
            .any(|target| target.metric == Metric::Rto && target.measured >= 4000.0)
    );
}

#[test]
fn a_short_outage_does_not_last_for_a_whole_simulated_day() {
    let mut request = input("db.postgres", &[("vcpu", 4.0)], 1.0, 100.0);
    request.level.time.ticks = 2;
    request.level.time.tick_seconds = 86_400.0;
    request.level.events.push(cogore_content::Event::Fail {
        at: 0.0,
        part: Some("db".into()),
        zone: None,
        duration: Some(30.0),
    });
    let short = Simulator::default().run(&request).unwrap();
    assert!(short.report.classes[0].error_rate < 0.01);
    request.level.events[0] = cogore_content::Event::Fail {
        at: 0.0,
        part: Some("db".into()),
        zone: None,
        duration: Some(86_400.0),
    };
    let day = Simulator::default().run(&request).unwrap();
    assert!(day.report.classes[0].error_rate >= 0.49);
}

#[test]
fn an_index_flag_with_no_indexes_still_has_to_scan() {
    let mut request = input(
        "db.postgres",
        &[("rows", 1_000_000.0), ("vcpu", 4.0)],
        1.0,
        500.0,
    );
    set(&mut request, "indexCount", PropertyValue::Number(0.0));
    let no_index = Simulator::default().run(&request).unwrap();
    assert!(no_index.report.p99_ms > 1000.0);
    assert!(
        no_index
            .postmortem
            .iter()
            .any(|step| step.metric == "readWork")
    );
}

fn replay_input(reference: bool) -> SimInput {
    let level: LevelSpec = serde_json::from_str(include_str!(
        "../../../packages/content/levels/store/store-23.json"
    ))
    .unwrap();
    let board = if reference {
        serde_json::from_str(include_str!(
            "../../../packages/content/levels/store/store-23.ref.json"
        ))
        .unwrap()
    } else {
        level.given.clone()
    };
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

fn replay_seconds(output: &cogore_sim::SimOutput) -> f64 {
    output
        .report
        .targets
        .iter()
        .find(|target| target.metric == Metric::ReplayTime)
        .unwrap()
        .measured
}

#[test]
fn replay_uses_snapshot_bytes_worker_cpu_and_the_real_link() {
    let simulator = Simulator::default();
    let request = replay_input(true);
    let snapshot = simulator.run(&request).unwrap();
    let full_log = simulator.run(&replay_input(false)).unwrap();
    assert!(snapshot.report.pass, "{:?}", snapshot.report);
    assert!(replay_seconds(&snapshot) > 3.0 && replay_seconds(&snapshot) < 10.0);
    assert!(replay_seconds(&full_log) > 500.0);
    assert!(!full_log.report.pass);
    let mut slow = request.clone();
    slow.board
        .connections
        .iter_mut()
        .find(|link| link.id == "log-accounts")
        .unwrap()
        .bandwidth = cogore_content::AutoOrNumber::Number(10.0);
    let slow = simulator.run(&slow).unwrap();
    assert!(replay_seconds(&slow) > 120.0);
    let mut cut = request.clone();
    cut.level.events = vec![cogore_content::Event::Cut {
        at: 0.0,
        connection: "log-accounts".into(),
        duration: Some(20.0),
    }];
    let cut_output = simulator.run(&cut).unwrap();
    assert!(replay_seconds(&cut_output) >= replay_seconds(&snapshot) + 19.0);
    let mut engine = simulator.engine(&cut).unwrap();
    engine.step(cut.level.time.ticks).unwrap();
    assert_eq!(
        engine.snapshot_at(23).unwrap(),
        cut_output.timeline.frames[23]
    );
    let mut unfinished = request.clone();
    unfinished.level.time.ticks = 1;
    assert!(!simulator.run(&unfinished).unwrap().report.pass);
    let mut no_history = request;
    no_history
        .board
        .parts
        .iter_mut()
        .find(|part| part.id == "log")
        .unwrap()
        .props
        .insert("initialEntries".into(), PropertyValue::Number(0.0));
    assert!(!simulator.run(&no_history).unwrap().report.pass);
}
