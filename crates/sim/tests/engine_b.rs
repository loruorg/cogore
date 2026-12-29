//! Engine round B: star rounding, route rules, billed items, alerts, probes,
//! rollouts, event selectors, dead letters and ledger parts.
use cogore_content::{
    BoardSnapshot, Connection, Endpoint, LevelSpec, Metric, ParBound, ParValues, Part,
    PropertyValue, Protocol, Target,
};
use cogore_sim::{SimInput, SimOptions, SimOutput, Simulator};

fn level(name: &str) -> LevelSpec {
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures/engine-b")
        .join(name);
    serde_json::from_slice(&std::fs::read(path).unwrap()).unwrap()
}
fn input(level: LevelSpec, board: BoardSnapshot) -> SimInput {
    SimInput {
        seed: level.seed,
        level,
        board,
        options: SimOptions {
            timeline: false,
            ..Default::default()
        },
        answer: None,
        checkpoints: vec![],
        lab: None,
        par: None,
    }
}
fn run(level: &LevelSpec, board: &BoardSnapshot) -> SimOutput {
    Simulator::default()
        .run(&input(level.clone(), board.clone()))
        .unwrap()
}
fn part<'a>(board: &'a mut BoardSnapshot, id: &str) -> &'a mut Part {
    board
        .parts
        .iter_mut()
        .find(|candidate| candidate.id == id)
        .unwrap()
}
fn set(board: &mut BoardSnapshot, id: &str, key: &str, value: PropertyValue) {
    part(board, id).props.insert(key.into(), value);
}
fn list(values: &[&str]) -> PropertyValue {
    PropertyValue::TextList(values.iter().map(|value| (*value).into()).collect())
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
fn link(id: &str, from: &str, to: &str, latency: Option<f64>) -> Connection {
    Connection {
        id: id.into(),
        from: Endpoint {
            node: from.into(),
            port: "out".into(),
        },
        to: Endpoint {
            node: to.into(),
            port: "in".into(),
        },
        protocol: Protocol::Http2,
        latency: latency.map_or(Default::default(), cogore_content::AutoOrNumber::Number),
        ..Default::default()
    }
}
fn new_part(id: &str, kind: &str, props: serde_json::Value) -> Part {
    serde_json::from_value(serde_json::json!({ "id": id, "type": kind, "props": props })).unwrap()
}

// B1. A board at its own par earns the third star for cost and p99.
#[test]
fn a_board_at_its_own_cost_and_p99_par_earns_three_stars() {
    let base = level("routing.json");
    let mut board = base.given.clone();
    // Usage billing gives a cost with many decimals.
    board.parts.push(new_part(
        "store",
        "store.object",
        serde_json::json!({ "storageGb": 1234.567891 }),
    ));
    board
        .connections
        .push(link("api-store", "api", "store", None));
    for (metric, rate) in [
        (Metric::Cost, 101.0),
        (Metric::Cost, 137.0),
        (Metric::Cost, 173.0),
        (Metric::Cost, 211.0),
        (Metric::Cost, 257.0),
        (Metric::Cost, 307.0),
        (Metric::P99, 113.0),
        (Metric::P99, 163.0),
    ] {
        let mut level = base.clone();
        level.traffic.classes[0].rate.base = rate;
        level.stars.third.metric = metric;
        level.stars.third.class = None;
        level.stars.third.max = Some(ParBound::Par(cogore_content::Par::Par));
        let first = run(&level, &board);
        assert!(first.report.pass);
        let mut request = input(level, board.clone());
        request.par = Some(ParValues {
            cost_usd_month: first.report.cost_usd_month,
            p99_ms: first.report.p99_ms,
            parts: first.report.parts,
        });
        let second = Simulator::default().run(&request).unwrap();
        assert_eq!(second.report.stars, 3, "{metric:?} at rate {rate}");
    }
}

// B2. Route rules in the `weights` list.
fn routing() -> (LevelSpec, BoardSnapshot) {
    let level = level("routing.json");
    let board = level.given.clone();
    (level, board)
}
fn p99(output: &SimOutput, class: &str) -> f64 {
    measured(output, Metric::P99, Some(class))
}
fn errors(output: &SimOutput, class: &str) -> f64 {
    measured(output, Metric::ErrorRate, Some(class))
}

#[test]
fn an_l7_balancer_that_ends_tls_routes_by_path_prefix() {
    let (level, mut board) = routing();
    let split = run(&level, &board);
    assert!(p99(&split, "api") > 40.0 && p99(&split, "images") > 40.0);
    set(
        &mut board,
        "lb",
        "weights",
        list(&["/api -> api", "/images -> img"]),
    );
    let routed = run(&level, &board);
    assert!(p99(&routed, "api") < 20.0, "{}", p99(&routed, "api"));
    assert!(p99(&routed, "images") > 40.0);
    // Scan has no path: no rule matches, so it keeps the equal split.
    assert!(p99(&routed, "scan") > 40.0);
    // With no TLS end, the path is encrypted: the balancer splits again.
    let mut passthrough = board.clone();
    set(
        &mut passthrough,
        "lb",
        "terminateTls",
        PropertyValue::Bool(false),
    );
    let blind = run(&level, &passthrough);
    assert!(p99(&blind, "api") > 40.0);
    // An L4 balancer never reads the path.
    let mut l4 = board.clone();
    part(&mut l4, "lb").part_type = "net.lb.l4".into();
    part(&mut l4, "lb").props.remove("terminateTls");
    let transport = run(&level, &l4);
    assert!(p99(&transport, "api") > 40.0);
}

#[test]
fn class_rules_win_over_the_default_and_weights_split_traffic() {
    let (level, mut board) = routing();
    set(
        &mut board,
        "lb",
        "weights",
        list(&["scan -> img", "* -> api"]),
    );
    let output = run(&level, &board);
    assert!(p99(&output, "scan") > 40.0);
    assert!(p99(&output, "api") < 20.0 && p99(&output, "images") < 20.0);
    // Weights 3 to 1 with the second target down: about 1 in 4 fails.
    let mut level = level;
    level.events = vec![cogore_content::Event::Fail {
        at: 0.0,
        part: Some("img".into()),
        zone: None,
        duration: None,
    }];
    set(&mut board, "lb", "weights", list(&["api=3", "img = 1"]));
    let weighted = run(&level, &board);
    for class in ["api", "images", "scan"] {
        let rate = errors(&weighted, class);
        assert!((rate - 0.25).abs() < 0.06, "{class}: {rate}");
    }
    // A rule that names no linked part sends its class nowhere.
    set(&mut board, "lb", "weights", list(&["scan -> nowhere"]));
    let lost = run(&level, &board);
    assert!(errors(&lost, "scan") > 0.99);
    assert!(errors(&lost, "api") < 0.6);
}

#[test]
fn route_rules_must_parse_and_paths_must_start_with_a_slash() {
    let (mut level, mut board) = routing();
    set(&mut board, "lb", "weights", list(&["other -> api"]));
    assert!(
        Simulator::default()
            .run(&input(level.clone(), board.clone()))
            .is_err()
    );
    set(&mut board, "lb", "weights", list(&["api=-2"]));
    assert!(
        Simulator::default()
            .run(&input(level.clone(), board.clone()))
            .is_err()
    );
    level.traffic.classes[0].path = Some("api".into());
    assert!(
        Simulator::default()
            .run(&input(level, level_board()))
            .is_err()
    );
}
fn level_board() -> BoardSnapshot {
    routing().1
}

#[test]
fn new_level_fields_are_absent_from_old_level_bytes() {
    let (level, _) = routing();
    let mut old = level.clone();
    for class in &mut old.traffic.classes {
        class.path = None;
        class.monitoring = None;
    }
    let text = serde_json::to_string(&old).unwrap();
    for name in [
        "\"path\"",
        "monitoring",
        "billedItems",
        "rollout",
        "latency_factor",
    ] {
        assert!(!text.contains(name), "{name}");
    }
}

// B2. Opt-in price items.
#[test]
fn billed_items_add_cache_memory_cdn_storage_and_probe_runs() {
    let (mut level, mut board) = routing();
    board.parts.push(new_part(
        "cache",
        "cache.redis",
        serde_json::json!({ "sizeGb": 2, "replicas": 2 }),
    ));
    board.parts.push(new_part(
        "edge",
        "edge.cdn",
        serde_json::json!({ "sizeGb": 100 }),
    ));
    board.parts.push(new_part(
        "prober",
        "obs.synthetic",
        serde_json::json!({ "syntheticIntervalS": 60 }),
    ));
    board
        .connections
        .push(link("prober-lb", "prober", "lb", None));
    level.traffic.classes[0].monitoring =
        Some(serde_json::from_value(serde_json::json!({ "probe": {} })).unwrap());
    let sim = Simulator::default();
    let base = sim.validate_board(&level, &board).cost_usd_month;
    level.limits.billed_items = vec!["memory.cache".into()];
    let memory = sim.validate_board(&level, &board).cost_usd_month;
    assert!((memory - base - 2.0 * 2.0 * 5.0).abs() < 1e-9);
    level.limits.billed_items = vec!["storage.cdn".into(), "probes.synthetic".into()];
    let other = sim.validate_board(&level, &board).cost_usd_month;
    let runs = 30.0 * 24.0 * 3600.0 / 60.0 / 1000.0;
    assert!((other - base - 100.0 * 0.08 - runs * 0.02).abs() < 1e-9);
    // The run bill and the board check agree.
    let output = run(&level, &board);
    assert!((output.report.cost_usd_month - other).abs() < 1e-6);
    assert!(
        output
            .report
            .invoice
            .iter()
            .any(|line| line.item == "probes.synthetic")
    );
    level.limits.billed_items = vec!["memory.unknown".into()];
    assert!(sim.run(&input(level, board)).is_err());
}

// B3. Alert rules: static rules page on noise, burn-rate rules do not.
fn alerts() -> (LevelSpec, BoardSnapshot) {
    let level = level("alerts.json");
    let board = level.given.clone();
    (level, board)
}
fn pages(output: &SimOutput) -> (f64, f64, f64) {
    (
        measured(output, Metric::Pages, Some("api")),
        measured(output, Metric::FalsePages, Some("api")),
        measured(output, Metric::DetectionTime, Some("api")),
    )
}

#[test]
fn static_rules_page_on_blips_and_burn_rate_rules_page_only_on_the_incident() {
    let (level, mut board) = alerts();
    // Three 40 s blips at 2 percent errors and one real incident at 400 s.
    assert_eq!(pages(&run(&level, &board)), (4.0, 3.0, 1.0));
    set(
        &mut board,
        "alerts",
        "burnRateAlert",
        PropertyValue::Bool(true),
    );
    assert_eq!(pages(&run(&level, &board)), (1.0, 0.0, 2.0));
    // A failed alerts part sends no page: the incident counts to the end.
    let mut down = level.clone();
    down.events.push(cogore_content::Event::Fail {
        at: 0.0,
        part: Some("alerts".into()),
        zone: None,
        duration: None,
    });
    assert_eq!(pages(&run(&down, &board)), (0.0, 0.0, 200.0));
    board.parts.retain(|part| part.id != "alerts");
    let silent = run(&level, &board);
    assert_eq!(pages(&silent), (0.0, 0.0, 200.0));
    let step = silent
        .postmortem
        .iter()
        .find(|step| step.text_key == "sim.cause.detectionTime");
    assert!(step.is_none(), "all targets pass, so no postmortem");
}

#[test]
fn a_rule_can_wait_for_a_time_and_name_its_alerts_part() {
    let (mut level, board) = alerts();
    let monitoring = level.traffic.classes[0].monitoring.as_mut().unwrap();
    // 40 s blips never stay above the threshold for 60 s.
    monitoring.rules[0].for_s = 60.0;
    let (sent, false_pages, detection) = pages(&run(&level, &board));
    assert_eq!((sent, false_pages), (1.0, 0.0));
    assert!((60.0..=62.0).contains(&detection), "{detection}");
    let monitoring = level.traffic.classes[0].monitoring.as_mut().unwrap();
    monitoring.rules[0].for_s = 0.0;
    monitoring.rules[0].part = Some("other".into());
    assert_eq!(pages(&run(&level, &board)), (0.0, 0.0, 200.0));
}

#[test]
fn a_failed_pages_target_names_the_noisy_rule_and_its_part() {
    let (mut level, board) = alerts();
    level.targets[1].max = Some(0.0);
    let output = run(&level, &board);
    assert!(!output.report.pass);
    let step = output
        .postmortem
        .iter()
        .find(|step| step.text_key == "sim.cause.falsePages")
        .unwrap();
    assert_eq!(step.part_id.as_deref(), Some("alerts"));
    assert_eq!(step.text_key, "sim.cause.falsePages");
}

#[test]
fn monitoring_targets_need_monitoring_and_valid_rules() {
    let (mut level, board) = alerts();
    let mut plain = level.clone();
    plain.traffic.classes[0].monitoring = None;
    assert!(
        Simulator::default()
            .run(&input(plain, board.clone()))
            .is_err()
    );
    let monitoring = level.traffic.classes[0].monitoring.as_mut().unwrap();
    monitoring.rules[0].burn_rate = Some(2.0);
    assert!(Simulator::default().run(&input(level, board)).is_err());
}

// B3. Synthetic probes find a failure behind a healthy balancer.
fn probes() -> (LevelSpec, BoardSnapshot) {
    let level = level("probes.json");
    let mut board = level.given.clone();
    board.parts.push(new_part(
        "prober",
        "obs.synthetic",
        serde_json::json!({ "syntheticIntervalS": 5 }),
    ));
    board
        .connections
        .push(link("p-eu", "prober", "lb-eu", None));
    board
        .connections
        .push(link("p-us", "prober", "lb-us", None));
    (level, board)
}

#[test]
fn a_probe_alert_pages_and_moves_dns_traffic_after_the_ttl() {
    let (level, board) = probes();
    let available = |output: &SimOutput| measured(output, Metric::Availability, Some("api"));
    let blind = run(&level, &level.given);
    assert_eq!(pages(&blind), (0.0, 0.0, 90.0));
    assert!((available(&blind) - 0.625).abs() < 0.02);
    let probed = run(&level, &board);
    // Probes at 30 s and 35 s fail; the page is at the end of the 35 s tick.
    assert_eq!(pages(&probed), (1.0, 0.0, 6.0));
    // The DNS answer changes 10 s (the TTL) after the page.
    assert!((available(&probed) - (1.0 - 0.5 * 16.0 / 120.0)).abs() < 0.02);
    // Probe runs are a billed item: 2 links every 5 s.
    let runs = 2.0 * 30.0 * 24.0 * 3600.0 / 5.0 / 1000.0;
    let line = probed
        .report
        .invoice
        .iter()
        .find(|line| line.item == "probes.synthetic")
        .unwrap();
    assert!((line.cost_usd_month - runs * 0.02).abs() < 1e-6);
    // A prober that fails with the region finds nothing.
    let mut level = level;
    level.events.push(cogore_content::Event::Fail {
        at: 30.0,
        part: Some("prober".into()),
        zone: None,
        duration: None,
    });
    assert_eq!(pages(&run(&level, &board)), (0.0, 0.0, 90.0));
}

// B4. Deploys, config pushes and the rollout controller.
fn controller(board: &mut BoardSnapshot, staged: bool, rollback: bool) {
    board.parts.push(new_part(
        "controller",
        "obs.alerts",
        serde_json::json!({ "stagedConfig": staged, "automaticRollback": rollback }),
    ));
}
fn change(output: &SimOutput) -> (f64, f64, f64) {
    (
        measured(output, Metric::ErrorRate, Some("api")),
        measured(output, Metric::ChangeExposure, None),
        measured(output, Metric::RollbackTime, None),
    )
}

#[test]
fn a_bad_deploy_reaches_all_traffic_with_no_controller() {
    let level = level("rollout.json");
    let (errors, exposure, rollback) = change(&run(&level, &level.given));
    // Half of the requests fail from 5 s to 60 s.
    assert!((errors - 0.5 * 55.0 / 60.0).abs() < 0.03, "{errors}");
    assert_eq!((exposure, rollback), (1.0, 55.0));
    // A person rolls back at 20 s.
    let mut manual = level.clone();
    manual.events.push(
        serde_json::from_value(serde_json::json!({
            "kind": "deploy", "at": 20, "part": "api", "mode": "rollback"
        }))
        .unwrap(),
    );
    let (errors, exposure, rollback) = change(&run(&manual, &manual.given));
    assert!((errors - 0.5 * 15.0 / 60.0).abs() < 0.03, "{errors}");
    assert_eq!((exposure, rollback), (1.0, 15.0));
}

#[test]
fn a_controller_stages_the_deploy_and_rolls_back_at_the_gate() {
    let level = level("rollout.json");
    let mut board = level.given.clone();
    controller(&mut board, true, true);
    let output = run(&level, &board);
    let (errors, exposure, rollback) = change(&output);
    assert!(errors < 0.001, "{errors}");
    // 1 percent step, the gate fails for 2 s, the rollback ends the change.
    assert_eq!((exposure, rollback), (0.01, 2.0));
    // With no automatic rollback the controller stops at the first step.
    let mut board = level.given.clone();
    controller(&mut board, true, false);
    let (errors, exposure, rollback) = change(&run(&level, &board));
    assert!((errors - 0.005 * 55.0 / 60.0).abs() < 0.002, "{errors}");
    assert_eq!((exposure, rollback), (0.01, 55.0));
}

#[test]
fn a_healthy_canary_reaches_all_traffic_after_each_bake() {
    let mut level = level("rollout.json");
    level.events = vec![
        serde_json::from_value(serde_json::json!({
            "kind": "deploy", "at": 5, "part": "api", "mode": "canary", "error_rate": 0,
            "latency_factor": 1, "rollout": { "steps": [0.1, 0.5, 1], "bakeS": 10 }
        }))
        .unwrap(),
    ];
    let (errors, exposure, rollback) = change(&run(&level, &level.given));
    assert_eq!((errors, exposure, rollback), (0.0, 1.0, 0.0));
    // A slow build fails a latency gate and the controller rolls it back.
    level.events = vec![serde_json::from_value(serde_json::json!({
        "kind": "deploy", "at": 5, "part": "api", "mode": "canary", "error_rate": 0,
        "latency_factor": 20, "rollout": { "steps": [0.1, 0.5, 1], "bakeS": 10, "maxLatencyFactor": 2, "gateS": 0 }
    }))
    .unwrap()];
    let slow = run(&level, &level.given);
    assert_eq!(change(&slow).1, 1.0);
    let mut healthy = level.clone();
    healthy.events.clear();
    let base = measured(&run(&healthy, &level.given), Metric::P99, Some("api"));
    assert!(measured(&slow, Metric::P99, Some("api")) > 1.5 * base);
    let mut board = level.given.clone();
    controller(&mut board, true, true);
    let caught = run(&level, &board);
    assert_eq!(change(&caught).1, 0.1);
    assert_eq!(change(&caught).2, 0.5);
}

#[test]
fn a_config_push_by_part_type_moves_one_part_at_a_time_under_a_controller() {
    let level = level("config.json");
    let (errors, exposure, rollback) = change(&run(&level, &level.given));
    assert!(errors > 0.5, "{errors}");
    assert_eq!((exposure, rollback), (1.0, 55.0));
    let mut board = level.given.clone();
    controller(&mut board, true, true);
    let (errors, exposure, rollback) = change(&run(&level, &board));
    assert!(errors < 0.02, "{errors}");
    assert!((exposure - 1.0 / 3.0).abs() < 1e-6);
    assert_eq!(rollback, 2.0);
    // A renamed part still gets the push: the event names the part type.
    let mut renamed = level.given.clone();
    for part in &mut renamed.parts {
        if part.id == "api-1" {
            part.id = "api-new".into();
        }
    }
    for link in &mut renamed.connections {
        if link.to.node == "api-1" {
            link.to.node = "api-new".into();
        }
    }
    assert_eq!(change(&run(&level, &renamed)).1, 1.0);
}

#[test]
fn a_bad_config_value_stops_the_run() {
    let mut level = level("config.json");
    level.events = vec![
        serde_json::from_value(serde_json::json!({
            "kind": "config_change", "at": 5, "part": "api-1", "props": { "cpuMs": -1 }
        }))
        .unwrap(),
    ];
    assert!(
        Simulator::default()
            .run(&input(level.clone(), level.given.clone()))
            .is_err()
    );
}

#[test]
fn an_injected_deploy_turns_the_rollout_on_in_a_live_run() {
    let mut level = level("rollout.json");
    level.events.clear();
    let sim = Simulator::default();
    let mut engine = sim
        .live_engine(&input(level.clone(), level.given.clone()))
        .unwrap();
    engine.step(10).unwrap();
    engine
        .inject(
            serde_json::from_value(serde_json::json!({
                "kind": "deploy", "at": 10, "part": "api", "mode": "all_at_once", "error_rate": 1
            }))
            .unwrap(),
        )
        .unwrap();
    engine.step(110).unwrap();
    let output = engine.output();
    assert_eq!(change(&output).1, 1.0);
    assert!(change(&output).0 > 0.7);
}

#[test]
fn a_survive_checkpoint_keeps_the_change_on_the_kept_parts() {
    let mut level = level("rollout.json");
    level.level_type = cogore_content::LevelType::Survive;
    level.survive = Some(
        serde_json::from_value(serde_json::json!({
            "waves": [
                {"at": 0, "duration": 30, "rateFactor": 1, "budgetGrant": 0, "buildSeconds": 1},
                {"at": 30, "duration": 30, "rateFactor": 1, "budgetGrant": 0, "buildSeconds": 1}
            ],
            "requiredSloFraction": 0
        }))
        .unwrap(),
    );
    let mut request = input(level.clone(), level.given.clone());
    let mut second = level.given.clone();
    set(
        &mut second,
        "lb",
        "healthIntervalS",
        PropertyValue::Number(1.0),
    );
    request.checkpoints = vec![cogore_content::BoardCheckpoint {
        tick: 60,
        board: second,
    }];
    let output = Simulator::default().run(&request).unwrap();
    let (errors, exposure, rollback) = change(&output);
    assert!((errors - 0.5 * 55.0 / 60.0).abs() < 0.03, "{errors}");
    assert_eq!((exposure, rollback), (1.0, 55.0));
}

// B5. Event selectors and dead letters.
#[test]
fn a_type_or_zone_selector_fails_every_matching_part() {
    let mut level = level("config.json");
    level.events = vec![
        serde_json::from_value(serde_json::json!({
            "kind": "fail", "at": 0, "part": "type:svc.api.fast", "duration": 10
        }))
        .unwrap(),
    ];
    let output = run(&level, &level.given);
    let errors = measured(&output, Metric::ErrorRate, Some("api"));
    assert!((errors - 10.0 / 60.0).abs() < 0.02, "{errors}");
    let mut zoned = level.given.clone();
    zoned.zones.push(
        serde_json::from_value(serde_json::json!({
            "id": "west", "type": "zone.az", "x": 0, "y": 0, "w": 100, "h": 100
        }))
        .unwrap(),
    );
    part(&mut zoned, "api-2").parent = Some("west".into());
    level.events = vec![
        serde_json::from_value(serde_json::json!({
            "kind": "fail", "at": 0, "part": "zone:west", "duration": 10
        }))
        .unwrap(),
    ];
    let one = run(&level, &zoned);
    let errors = measured(&one, Metric::ErrorRate, Some("api"));
    assert!((errors - 10.0 / 60.0 / 3.0).abs() < 0.02, "{errors}");
}

#[test]
fn dead_letters_count_separately_from_lost_writes() {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../packages/content/levels/queue");
    let mut level: LevelSpec =
        serde_json::from_slice(&std::fs::read(root.join("queue-03.json")).unwrap()).unwrap();
    let board: BoardSnapshot =
        serde_json::from_slice(&std::fs::read(root.join("queue-03.ref.json")).unwrap()).unwrap();
    level.targets.push(Target {
        metric: Metric::DeadLetters,
        class: None,
        min: None,
        max: Some(1e9),
    });
    let output = run(&level, &board);
    assert_eq!(output.report.correctness.lost_writes, 0.0);
    assert_eq!(measured(&output, Metric::DeadLetters, None), 1.0);
}

// B6. Ledger parts run as databases.
#[test]
fn a_ledger_part_runs_with_replication() {
    let level = level("ledger.json");
    let output = run(&level, &level.given);
    assert!(output.report.pass, "{:?}", output.postmortem);
}

#[cfg(feature = "replay-state")]
#[test]
fn monitoring_and_rollout_state_survive_a_replay_restore() {
    use cogore_sim::replay_codec::StateBuffer;
    for (name, extra) in [
        ("alerts.json", false),
        ("config.json", true),
        ("probes.json", false),
        ("egress.json", false),
    ] {
        let level = level(name);
        let mut board = if name == "probes.json" {
            probes().1
        } else {
            level.given.clone()
        };
        if extra {
            controller(&mut board, true, true);
        }
        let request = input(level.clone(), board);
        let sim = Simulator::default();
        let mut source = sim.live_engine(&request).unwrap();
        let mut target = sim.live_engine(&request).unwrap();
        let total = level.time.ticks;
        for _ in 0..total / 3 {
            source.step(1).unwrap();
        }
        let mut saved = StateBuffer::new(8_000_000).unwrap();
        source.save_replay_state([9; 32], &mut saved).unwrap();
        for _ in 0..total / 2 {
            target.step(1).unwrap();
        }
        target
            .restore_replay_state([9; 32], saved.bytes(), saved.capacity())
            .unwrap();
        for _ in 0..total {
            source.step(1).unwrap();
            target.step(1).unwrap();
        }
        assert_eq!(source.summary(), target.summary(), "{name}");
    }
}

// B5. Request destinations and an egress allow-list.
#[test]
fn a_request_goes_only_toward_its_destination_and_an_allow_list_blocks_the_rest() {
    let level = level("egress.json");
    let open = run(&level, &level.given);
    // The fetch class never takes the slow link to the metadata part.
    assert!(measured(&open, Metric::P99, Some("fetch")) < 50.0);
    assert_eq!(measured(&open, Metric::ErrorRate, Some("fetch")), 0.0);
    let reached = measured(&open, Metric::ForbiddenReach, Some("attack"));
    assert!((reached - 20.0 * 5.0).abs() < 1e-6, "{reached}");
    // All egress through a proxy that allows only the internet target.
    let mut board = level.given.clone();
    board
        .connections
        .retain(|link| !link.id.starts_with("fetcher-"));
    board.parts.push(new_part(
        "proxy",
        "net.gateway",
        serde_json::json!({ "weights": ["* -> internet"] }),
    ));
    board
        .connections
        .push(link("fetcher-proxy", "fetcher", "proxy", None));
    board
        .connections
        .push(link("proxy-internet", "proxy", "internet", None));
    board
        .connections
        .push(link("proxy-metadata", "proxy", "metadata", None));
    let closed = run(&level, &board);
    assert_eq!(
        measured(&closed, Metric::ForbiddenReach, Some("attack")),
        0.0
    );
    assert_eq!(measured(&closed, Metric::ErrorRate, Some("attack")), 1.0);
    assert_eq!(measured(&closed, Metric::ErrorRate, Some("fetch")), 0.0);
}

#[test]
fn required_event_targets_stop_a_rename_from_dodging_an_event() {
    let mut level = level("config.json");
    level.events = vec![
        serde_json::from_value(serde_json::json!({
            "kind": "fail", "at": 0, "part": "api-1", "duration": 10
        }))
        .unwrap(),
        serde_json::from_value(serde_json::json!({
            "kind": "cut", "at": 1, "connection": "lb-2", "duration": 1
        }))
        .unwrap(),
        serde_json::from_value(serde_json::json!({
            "kind": "slow", "at": 1, "part": "type:svc.api.fast", "factor": 2, "duration": 1
        }))
        .unwrap(),
    ];
    // An unlocked part can be renamed: the lock rule does not stop the dodge.
    part(&mut level.given, "api-1").locked = false;
    let mut renamed = level.given.clone();
    part(&mut renamed, "api-1").id = "api-new".into();
    for link in &mut renamed.connections {
        if link.to.node == "api-1" {
            link.to.node = "api-new".into();
        }
        if link.id == "lb-2" {
            link.id = "lb-two".into();
        }
    }
    let check = |level: &LevelSpec| {
        Simulator::default()
            .validate_board(level, &renamed)
            .limits
            .into_iter()
            .find(|limit| limit.text_key == "sim.limit.eventTargets")
    };
    assert!(check(&level).is_none());
    assert!(run(&level, &renamed).report.pass);
    level.limits.require_event_targets = true;
    let limit = check(&level).unwrap();
    assert!(!limit.pass);
    assert_eq!(limit.part_ids, vec!["api-1".to_owned(), "lb-2".to_owned()]);
    assert!(!run(&level, &renamed).report.pass);
    let given = level.given.clone();
    assert!(
        Simulator::default()
            .validate_board(&level, &given)
            .limits
            .iter()
            .any(|limit| limit.text_key == "sim.limit.eventTargets" && limit.pass)
    );
}
