//! Engine round D3: table scans over files, top-K sketches, mutual TLS,
//! database grants, id schemes and unique claims. Each feature is opt-in per
//! level.
use cogore_content::{BoardSnapshot, Grant, LevelSpec, Metric, PropertyValue};
use cogore_sim::{SimInput, SimOptions, SimOutput, Simulator};

fn fixture<T: serde::de::DeserializeOwned>(name: &str) -> T {
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures/engine-d3")
        .join(name);
    serde_json::from_slice(&std::fs::read(path).unwrap()).unwrap()
}
fn level(name: &str) -> LevelSpec {
    fixture(name)
}
fn run(level: &LevelSpec, board: &BoardSnapshot) -> SimOutput {
    Simulator::default()
        .run(&SimInput {
            seed: level.seed,
            level: level.clone(),
            board: board.clone(),
            options: SimOptions {
                timeline: false,
                ..Default::default()
            },
            answer: None,
            checkpoints: vec![],
            lab: None,
            par: None,
        })
        .unwrap()
}
fn set(board: &mut BoardSnapshot, id: &str, key: &str, value: PropertyValue) {
    board
        .parts
        .iter_mut()
        .find(|part| part.id == id)
        .unwrap()
        .props
        .insert(key.into(), value);
}
fn text(value: &str) -> PropertyValue {
    PropertyValue::Text(value.into())
}
fn measured(output: &SimOutput, metric: Metric, class: Option<&str>) -> f64 {
    output
        .report
        .targets
        .iter()
        .find(|target| target.metric == metric && target.class.as_deref() == class)
        .unwrap_or_else(|| panic!("no {metric:?} target for {class:?}"))
        .measured
}
fn steps(output: &SimOutput) -> Vec<String> {
    output
        .postmortem
        .iter()
        .map(|step| step.metric.clone())
        .collect()
}
fn has_step(output: &SimOutput, name: &str) -> bool {
    steps(output).iter().any(|step| step == name)
}

// lock-11. Calls with no mutual TLS are counted. Mutual TLS with a new
// connection for each call costs the server handshake CPU; kept-alive
// connections pay it rarely.
#[test]
fn mutual_tls_proves_callers_and_pooling_keeps_its_cpu_low() {
    let base = level("mtls.json");
    let open = run(&base, &base.given);
    assert!(measured(&open, Metric::UnauthenticatedCalls, None) > 100_000.0);
    let mut secured = base.given.clone();
    for link in secured
        .connections
        .iter_mut()
        .filter(|link| link.id != "shop-edge")
    {
        link.mtls = true;
    }
    let churn = run(&base, &secured);
    assert_eq!(measured(&churn, Metric::UnauthenticatedCalls, None), 0.0);
    assert!(measured(&churn, Metric::ErrorRate, Some("checkout")) > 0.3);
    assert!(has_step(&churn, "handshakeCpu"), "{:?}", steps(&churn));
    for link in secured.connections.iter_mut() {
        link.pool.keep_alive = true;
    }
    let pooled = run(&base, &secured);
    assert_eq!(measured(&pooled, Metric::UnauthenticatedCalls, None), 0.0);
    assert!(measured(&pooled, Metric::ErrorRate, Some("checkout")) < 0.01);
    // Mutual TLS needs TLS on the link.
    for link in secured.connections.iter_mut() {
        link.tls = false;
    }
    let plain = run(&base, &secured);
    assert!(measured(&plain, Metric::UnauthenticatedCalls, None) > 100_000.0);
}

// lock-12. A compromised part changes rows over a link that can write; a
// read grant rejects its deletes and keeps reads working.
#[test]
fn a_read_grant_stops_a_compromised_service() {
    let base = level("grants.json");
    let admin = run(&base, &base.given);
    assert!((measured(&admin, Metric::CompromisedRows, None) - 4_000.0).abs() < 1.0);
    assert!(has_step(&admin, "compromisedRows"));
    let mut board = base.given.clone();
    let link = |board: &mut BoardSnapshot, id: &str| -> usize {
        board
            .connections
            .iter()
            .position(|link| link.id == id)
            .unwrap()
    };
    let reports = link(&mut board, "reports-db");
    board.connections[reports].grant = Some(Grant::Write);
    let write = run(&base, &board);
    assert!(measured(&write, Metric::CompromisedRows, None) > 3_000.0);
    board.connections[reports].grant = Some(Grant::Read);
    let read = run(&base, &board);
    assert_eq!(measured(&read, Metric::CompromisedRows, None), 0.0);
    assert!(measured(&read, Metric::ErrorRate, Some("reports")) < 0.01);
    assert!(measured(&read, Metric::ErrorRate, Some("orders")) < 0.01);
    // A read grant on the writing service rejects its writes.
    let orders = link(&mut board, "orders-db");
    board.connections[orders].grant = Some(Grant::Read);
    let wrong = run(&base, &board);
    assert!(measured(&wrong, Metric::ErrorRate, Some("orders")) > 0.4);
    assert!(has_step(&wrong, "readGrant"), "{:?}", steps(&wrong));
    // Reads through the orders service: no database link to abuse.
    let api: BoardSnapshot = fixture("grants-api.json");
    let routed = run(&base, &api);
    assert_eq!(measured(&routed, Metric::CompromisedRows, None), 0.0);
    assert!(measured(&routed, Metric::ErrorRate, Some("reports")) < 0.01);
}

// flow-12. An exact counter keeps one entry for each key in the window; a
// count-min sketch fits in kilobytes and finds the keys above its bound.
#[test]
fn a_sketch_finds_the_top_keys_in_little_memory() {
    let base = level("topk.json");
    let exact = run(&base, &base.given);
    assert!(measured(&exact, Metric::TopKError, Some("tags")) > 0.5);
    assert!(has_step(&exact, "memory"), "{:?}", steps(&exact));
    let mut board = base.given.clone();
    set(&mut board, "trend", "sketch", text("count_min"));
    let loose = run(&base, &board);
    assert!(measured(&loose, Metric::TopKError, Some("tags")) > 0.9);
    assert!(has_step(&loose, "topKError"));
    set(
        &mut board,
        "trend",
        "errorBound",
        PropertyValue::Number(0.0001),
    );
    let tight = run(&base, &board);
    assert_eq!(measured(&tight, Metric::TopKError, Some("tags")), 0.0);
    assert!(measured(&tight, Metric::ErrorRate, Some("tags")) < 0.01);
    set(&mut board, "trend", "sketch", text("hyperloglog"));
    let distinct = run(&base, &board);
    assert_eq!(measured(&distinct, Metric::TopKError, Some("tags")), 1.0);
}

// flow-09. Each small file costs an open; compaction rewrites them.
#[test]
fn compaction_turns_many_small_files_into_few_large_ones() {
    let base = level("small-files.json");
    let small = run(&base, &base.given);
    assert!(measured(&small, Metric::ErrorRate, Some("daily")) > 0.5);
    assert!(has_step(&small, "smallFiles"), "{:?}", steps(&small));
    let mut board = base.given.clone();
    set(
        &mut board,
        "events",
        "compaction",
        PropertyValue::Bool(true),
    );
    let compacted = run(&base, &board);
    assert!(measured(&compacted, Metric::P99, Some("daily")) < 20_000.0);
    assert!(measured(&compacted, Metric::ErrorRate, Some("ingest")) < 0.001);
}

// flow-06. A lake with no table format reads every file; a manifest reads
// only the needed ones. A warehouse pays for its own storage.
#[test]
fn a_table_format_keeps_lake_queries_small() {
    let base = level("lake.json");
    let raw = run(&base, &base.given);
    assert!(measured(&raw, Metric::ErrorRate, Some("dash")) > 0.5);
    assert!(has_step(&raw, "fullScan"), "{:?}", steps(&raw));
    let mut board = base.given.clone();
    set(&mut board, "engine", "tableFormat", text("manifest"));
    let table = run(&base, &board);
    assert!(measured(&table, Metric::P99, Some("dash")) < 15_000.0);
    assert!(measured(&table, Metric::ErrorRate, Some("dash")) < 0.01);
    let reads: f64 = table
        .report
        .invoice
        .iter()
        .filter(|line| line.item == "requests.object.read")
        .map(|line| line.quantity)
        .sum();
    assert!(reads > 50_000.0 && reads < 200_000.0, "GETs {reads}");
    let warehouse: BoardSnapshot = fixture("lake-warehouse.json");
    let copy = run(&base, &warehouse);
    let storage: f64 = copy
        .report
        .invoice
        .iter()
        .filter(|line| line.item == "storage.warehouse")
        .map(|line| line.cost_usd_month)
        .sum();
    assert!((storage - 4_000.0).abs() < 1.0, "storage {storage}");
    let direct: BoardSnapshot = fixture("lake-direct.json");
    let store = run(&base, &direct);
    assert_eq!(measured(&store, Metric::ErrorRate, Some("dash")), 1.0);
}

// scale-22. Separate counters repeat ids; random ids do not sort; time and
// node bits sort within the clock offset; leased blocks within one block.
#[test]
fn id_schemes_differ_in_duplicates_and_order() {
    let base = level("ids.json");
    let local = run(&base, &fixture("ids-local.json"));
    assert!(measured(&local, Metric::DuplicateIds, None) > 3_000_000.0);
    assert!(has_step(&local, "duplicateIds"));
    let time_board: BoardSnapshot = fixture("ids-time.json");
    let time = run(&base, &time_board);
    assert_eq!(measured(&time, Metric::DuplicateIds, None), 0.0);
    assert!((measured(&time, Metric::IdDisorder, None) - 300.0).abs() < 1e-6);
    let lease = run(&base, &fixture("ids-lease.json"));
    assert_eq!(measured(&lease, Metric::DuplicateIds, None), 0.0);
    assert!(measured(&lease, Metric::IdDisorder, None) < 50.0);
    let mut random = time_board.clone();
    for id in ["ids-eu", "ids-us", "ids-ap"] {
        set(&mut random, id, "idScheme", text("random"));
    }
    let unordered = run(&base, &random);
    assert!(measured(&unordered, Metric::IdDisorder, None) > 50_000.0);
}

// scale-23. Region copies that sync later give a handle twice; one store
// with conditional writes does not. Region pairs set the round trips.
#[test]
fn one_store_with_conditional_writes_keeps_handles_unique() {
    let base = level("claims.json");
    let copies = run(&base, &base.given);
    assert!(measured(&copies, Metric::ClaimDuplicates, None) > 10.0);
    assert!(has_step(&copies, "claimDuplicates"));
    let mut single: BoardSnapshot = fixture("claims-global.json");
    let one = run(&base, &single);
    assert_eq!(measured(&one, Metric::ClaimDuplicates, None), 0.0);
    let us = one
        .report
        .classes
        .iter()
        .find(|class| class.id == "claims-us")
        .unwrap();
    assert!(
        us.p50_ms > 85.0 && us.p50_ms < 110.0,
        "us p50 {}",
        us.p50_ms
    );
    set(
        &mut single,
        "handles-eu",
        "conditionalWrites",
        PropertyValue::Bool(false),
    );
    let racy = run(&base, &single);
    assert!(measured(&racy, Metric::ClaimDuplicates, None) > 10.0);
    let hash = run(&base, &fixture("claims-hash.json"));
    assert_eq!(measured(&hash, Metric::ClaimDuplicates, None), 0.0);
    assert!(measured(&hash, Metric::P99, Some("*")) > 200.0);
}

// Opt-in: a service with the default id scheme, written or left out, gives
// the same result and hash; an olap with the default table format too.
#[test]
fn default_scheme_and_format_keep_old_hashes() {
    let base = level("mtls.json");
    let mut written = base.given.clone();
    set(&mut written, "ledger", "idScheme", text("random"));
    assert_eq!(run(&base, &base.given).hash, run(&base, &written).hash);
    let lake = level("small-files.json");
    let mut format = lake.given.clone();
    set(&mut format, "events", "tableFormat", text("none"));
    assert_eq!(run(&lake, &lake.given).hash, run(&lake, &format).hash);
}
