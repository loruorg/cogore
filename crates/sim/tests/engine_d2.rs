//! Engine round D2: deep health checks, group commit, silent corruption,
//! late labels, host spec facts, bot checks and sticky sessions. Each
//! feature is opt-in per level.
use cogore_content::{BoardSnapshot, LevelSpec, Metric, PropertyValue};
use cogore_sim::{SimInput, SimOptions, SimOutput, Simulator};

fn level(name: &str) -> LevelSpec {
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures/engine-d2")
        .join(name);
    serde_json::from_slice(&std::fs::read(path).unwrap()).unwrap()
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
fn num(value: f64) -> PropertyValue {
    PropertyValue::Number(value)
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
fn cost_of(output: &SimOutput, item: &str) -> f64 {
    output
        .report
        .invoice
        .iter()
        .filter(|line| line.item == item)
        .map(|line| line.cost_usd_month)
        .sum()
}
fn steps(output: &SimOutput) -> Vec<String> {
    output
        .postmortem
        .iter()
        .map(|step| step.metric.clone())
        .collect()
}

// guard-12. A shallow check does not see the dead pooler behind API b. A deep
// check removes it, and fails open while the shared database restarts.
#[test]
fn a_deep_check_sees_a_dead_dependency_and_fails_open() {
    let base = level("deep-health.json");
    let shallow = run(&base, &base.given);
    let shallow_errors = measured(&shallow, Metric::ErrorRate, Some("orders"));
    assert!(shallow_errors > 0.2, "shallow {shallow_errors}");
    let mut board = base.given.clone();
    set(
        &mut board,
        "lb",
        "deepHealthCheck",
        PropertyValue::Bool(true),
    );
    let deep = run(&base, &board);
    let deep_errors = measured(&deep, Metric::ErrorRate, Some("orders"));
    assert!(deep_errors < 0.08, "deep {deep_errors}");
    assert!(deep_errors < shallow_errors / 3.0);
}

// metal-07. One flush carries the commits of one window: no window caps the
// commits at 1,000 per second; a window over the fsync time keeps up, and a
// wide window adds its wait to every commit.
#[test]
fn group_commit_trades_throughput_for_latency() {
    let base = level("group-commit.json");
    let serial = run(&base, &base.given);
    let errors = measured(&serial, Metric::ErrorRate, Some("commits"));
    let p99 = measured(&serial, Metric::P99, Some("commits"));
    assert!(
        errors > 0.2 || p99 > 1_000.0,
        "serial errors {errors} p99 {p99}"
    );
    assert!(
        steps(&serial).contains(&"fsync".to_owned()),
        "{:?}",
        steps(&serial)
    );
    let mut board = base.given.clone();
    set(&mut board, "db", "groupCommitMs", num(2.0));
    let grouped = run(&base, &board);
    assert!(measured(&grouped, Metric::ErrorRate, Some("commits")) < 0.01);
    let fast = measured(&grouped, Metric::P99, Some("commits"));
    assert!(fast < 30.0, "grouped p99 {fast}");
    set(&mut board, "db", "groupCommitMs", num(60.0));
    let wide = run(&base, &board);
    let slow = measured(&wide, Metric::P50, Some("commits"));
    assert!(slow > 25.0, "wide p50 {slow}");
}

// metal-07 opt-in: commits of a class without durableCommits keep the old law.
#[test]
fn group_commit_needs_durable_commits() {
    let mut base = level("group-commit.json");
    base.traffic.classes[0].durable_commits = false;
    let plain = run(&base, &base.given);
    assert!(measured(&plain, Metric::ErrorRate, Some("commits")) < 0.01);
}

// A write does not pay the scan of a database with no index.
#[test]
fn a_write_does_not_scan_a_table_with_no_index() {
    let mut base = level("group-commit.json");
    base.traffic.classes[0].durable_commits = false;
    let mut board = base.given.clone();
    set(&mut board, "db", "index", PropertyValue::Bool(false));
    let output = run(&base, &board);
    let p50 = measured(&output, Metric::P50, Some("commits"));
    assert!(p50 < 20.0, "write p50 {p50}");
}

// watch-14. Silent corruption gives wrong reads with no error. A checker with
// checksums and reconciliation finds and repairs the bad rows from a reference.
#[test]
fn a_checker_repairs_silent_corruption() {
    let base = level("corrupt.json");
    let plain = run(&base, &base.given);
    let wrong = measured(&plain, Metric::CorruptedReads, None);
    assert!(wrong > 800.0, "corrupted reads {wrong}");
    assert!(measured(&plain, Metric::ErrorRate, Some("reads")) < 0.001);
    assert!(steps(&plain).contains(&"corruptedReads".to_owned()));
    let checker = |reconcile: bool, reference: bool| {
        let mut board = base.given.clone();
        board.parts.push(
            serde_json::from_value(serde_json::json!({
                "id": "check", "type": "obs.metrics",
                "props": {"vcpu": 10, "ingestMbps": 1000, "checksums": true, "reconciliation": reconcile}
            }))
            .unwrap(),
        );
        let mut targets = vec!["copy"];
        if reference {
            targets.push("ledger");
        }
        for target in targets {
            board.connections.push(
                serde_json::from_value(serde_json::json!({
                    "id": format!("check-{target}"),
                    "from": {"node": "check", "port": "out"},
                    "to": {"node": target, "port": "in"},
                    "protocol": "sql", "latency": 0.5, "timeoutMs": 60000
                }))
                .unwrap(),
            );
        }
        measured(&run(&base, &board), Metric::CorruptedReads, None)
    };
    let repaired = checker(true, true);
    assert!(repaired < wrong * 0.4, "repaired {repaired} of {wrong}");
    let found_only = checker(false, true);
    assert!(found_only > wrong * 0.95, "checksums only {found_only}");
    let no_reference = checker(true, false);
    assert!(no_reference > wrong * 0.95, "no reference {no_reference}");
}

// model-17. Labels that arrive late: fresh data has few labels, old data
// misses the newest patterns. A wait near the label curve does best.
#[test]
fn a_label_wait_balances_label_share_and_drift() {
    let base = level("late-labels.json");
    let recall = |wait: f64| {
        let mut board = base.given.clone();
        set(&mut board, "trainer", "labelWaitDays", num(wait));
        measured(&run(&base, &board), Metric::Recall, Some("payments"))
    };
    let fresh = recall(0.0);
    let middle = recall(20.0);
    let old = recall(45.0);
    assert!(middle > fresh + 0.01, "fresh {fresh} middle {middle}");
    assert!(middle > old + 0.01, "old {old} middle {middle}");
}

// metal-10. A host zone with spec sheet facts: the transfer quota bills the
// overage, the packet limit caps small or large packets, and a virtual disk
// and network add their time.
#[test]
fn host_facts_bill_overage_cap_packets_and_add_time() {
    let base = level("vps.json");
    let output = run(&base, &base.given);
    // 300 x 200 KB/s is about 155 TB per month, 135 TB over the quota.
    let overage = cost_of(&output, "transfer.overage");
    assert!(
        (1_250.0..1_450.0).contains(&overage),
        "overage {overage} USD/mo"
    );
    assert!(measured(&output, Metric::ErrorRate, Some("downloads")) < 0.01);
    let mut capped = base.clone();
    capped.given.zones[0]
        .props
        .insert("ppsLimit".into(), num(30_000.0));
    let limited = run(&capped, &capped.given);
    assert!(measured(&limited, Metric::ErrorRate, Some("downloads")) > 0.1);
    assert!(
        steps(&limited).contains(&"pps".to_owned()),
        "{:?}",
        steps(&limited)
    );
    let mut slow = base.clone();
    slow.given.zones[0]
        .props
        .insert("virtNetUs".into(), num(20_000.0));
    let slower = run(&slow, &slow.given);
    assert!(
        measured(&slower, Metric::P50, Some("downloads"))
            > measured(&output, Metric::P50, Some("downloads")) + 15.0
    );
    let mut free = base.clone();
    free.limits.billed_items.clear();
    assert_eq!(cost_of(&run(&free, &free.given), "transfer.overage"), 0.0);
}

// lock-08. A bot check blocks most bot requests and few human ones.
#[test]
fn a_bot_check_blocks_bots_and_few_people() {
    let base = level("bots.json");
    let output = run(&base, &base.given);
    let blocked = measured(&output, Metric::BlockRate, Some("bots"));
    assert!((blocked - 0.95).abs() < 0.02, "block rate {blocked}");
    let humans = measured(&output, Metric::ErrorRate, Some("humans"));
    assert!(humans < 0.02, "human errors {humans}");
    // With no bot check, no bot is blocked.
    let mut board = base.given.clone();
    board.parts.retain(|part| part.id != "check");
    board.connections.clear();
    for (id, from, to) in [
        ("botnet-api", "botnet", "api"),
        ("people-api", "people", "api"),
    ] {
        board.connections.push(
            serde_json::from_value(serde_json::json!({
                "id": id, "from": {"node": from, "port": "out"}, "to": {"node": to, "port": "in"},
                "protocol": "http2", "latency": 5, "timeoutMs": 60000
            }))
            .unwrap(),
        );
    }
    let open = run(&base, &board);
    assert_eq!(measured(&open, Metric::BlockRate, Some("bots")), 0.0);
}

// scale-05. After node a restarts, sticky sessions stay on b and c and
// overload them. With no stickiness and local sessions, requests land away
// from their session and fail. A shared session store fixes both.
#[test]
fn sticky_sessions_pile_onto_the_nodes_that_stayed_up() {
    let base = level("sessions.json");
    let sticky = run(&base, &base.given);
    let mut board = base.given.clone();
    set(
        &mut board,
        "lb",
        "stickySessions",
        PropertyValue::Bool(false),
    );
    let local = run(&base, &board);
    let local_errors = measured(&local, Metric::ErrorRate, Some("pages"));
    assert!(
        local_errors > 0.3,
        "non-sticky local sessions {local_errors}"
    );
    for id in ["api-a", "api-b", "api-c"] {
        set(
            &mut board,
            id,
            "sessionStore",
            PropertyValue::Text("shared".into()),
        );
    }
    let shared = run(&base, &board);
    let shared_p99 = measured(&shared, Metric::P99, Some("pages"));
    let sticky_p99 = measured(&sticky, Metric::P99, Some("pages"));
    assert!(
        sticky_p99 > shared_p99 * 3.0,
        "sticky p99 {sticky_p99} shared p99 {shared_p99}"
    );
    assert!(measured(&shared, Metric::ErrorRate, Some("pages")) < local_errors / 3.0);
}

// lock-15. With requireEventTargets, a missing event link is a board limit,
// not a run error.
#[test]
fn a_missing_event_link_is_a_limit() {
    let mut base = level("vps.json");
    base.limits.require_event_targets = true;
    base.events.push(
        serde_json::from_value(serde_json::json!({
            "kind": "link_latency", "at": 10, "connection": "users-web", "ms": 40, "duration": 5
        }))
        .unwrap(),
    );
    let mut board = base.given.clone();
    board.connections.retain(|link| link.id != "users-web");
    let output = run(&base, &board);
    assert!(
        output
            .report
            .limits
            .iter()
            .any(|limit| !limit.pass && limit.text_key == "sim.limit.eventTargets")
    );
}
