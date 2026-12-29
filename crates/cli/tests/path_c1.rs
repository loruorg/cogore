//! Round C1 Path features: events and failover, Fix and Survive, Build
//! choices with setting prices, and GPU training laws.
mod support {
    pub mod path_bench;
}
use serde_json::{Value, json};
use support::path_bench::{Bench, limit, target};

const MS: u64 = 1_000_000_000;

/// light-01 assets: a glass pair and a microwave pair, 1,200 km, one message each.
fn trading(failover: bool, events: Value) -> Bench {
    let mut bench = Bench::load("light-01");
    bench.build(json!([{ "metric": "availability", "min": 0.9 }]));
    bench.time(50, 0.001);
    bench.level["events"] = events;
    let mut scenario = json!({
        "rounds": { "kind": "periodic", "periodPs": (MS).to_string() },
        "detectPs": (2 * MS).to_string(),
    });
    if failover {
        scenario["failover"] = json!([{ "slot": "microwave", "routeIds": ["glass"] }]);
    }
    bench.source()["scenario"] = scenario;
    bench
}

fn fade_and_cut() -> Value {
    json!([
        { "kind": "loss", "at": 0.010, "connection": "lightRadioC1", "p": 1.0, "duration": 0.010 },
        { "kind": "cut", "at": 0.030, "connection": "lightGlassC1", "duration": 0.005 }
    ])
}

#[test]
fn failover_moves_orders_after_detection() {
    let bench = trading(true, fade_and_cut());
    let given = bench.level["given"].clone();
    let grade = bench.measure(&given, None).unwrap();
    // 100 messages: microwave lost in rounds 10 and 11 (before detection),
    // glass lost in rounds 30 to 34 (no backup). 7 lost.
    assert!((target(&grade, "availability") - 0.93).abs() < 1e-12);
    assert!(grade.report().pass, "{:?}", grade.report());
    // The same board and seed give the same grade.
    let again = bench.measure(&given, None).unwrap();
    assert_eq!(grade.grade_hash(), again.grade_hash());
}

#[test]
fn no_backup_route_loses_the_whole_fade() {
    let bench = trading(false, fade_and_cut());
    let grade = bench.measure(&bench.level["given"].clone(), None).unwrap();
    assert!((target(&grade, "availability") - 0.85).abs() < 1e-12);
    assert!(!grade.report().pass);
    assert!(
        grade
            .postmortem()
            .iter()
            .any(|step| step.metric == "availability" && step.text_key == "sim.path.target")
    );
}

#[test]
fn partial_fade_uses_the_level_seed() {
    let events = json!([
        { "kind": "loss", "at": 0.0, "connection": "lightRadioC1", "p": 0.5, "duration": 0.050 }
    ]);
    let bench = trading(false, events);
    let given = bench.level["given"].clone();
    let one = bench.measure(&given, None).unwrap();
    let two = bench.measure(&given, None).unwrap();
    let share = target(&one, "availability");
    assert_eq!(share, target(&two, "availability"));
    // About half of the 50 microwave messages arrive; no glass message is lost.
    assert!(share > 0.6 && share < 0.9, "{share}");
    let mut other = trading(
        false,
        json!([
            { "kind": "loss", "at": 0.0, "connection": "lightRadioC1", "p": 0.5, "duration": 0.050 }
        ]),
    );
    other.level["seed"] = json!("424242");
    let three = other.measure(&given, None).unwrap();
    assert!(target(&three, "availability") > 0.6);
}

#[test]
fn unsupported_events_and_neutral_time_rules_hold() {
    // A scenario cannot use a deploy event.
    let bench = trading(
        true,
        json!([{ "kind": "gc_pause", "at": 0.01, "part": "lightRadio01", "ms": 5 }]),
    );
    assert!(bench.draft().is_err());
    // Without a scenario, the old neutral-time rule still applies.
    let mut plain = Bench::load("light-01");
    plain.build(json!([{ "metric": "p99", "max": 8.0 }]));
    plain.time(50, 0.001);
    assert!(plain.measure(&plain.level["given"].clone(), None).is_err());
}

/// A zone knob for the detector: "slow" (20 ms) or "fast" (1 ms).
fn with_detector(bench: &mut Bench, value: &str) {
    let mut given = bench.level["given"].clone();
    given["zones"] = json!([{
        "id": "lightOps0001", "type": "zone.region", "x": 0.0, "y": 0.0, "w": 100.0, "h": 100.0,
        "parent": null, "props": { "detector": value }, "locked": false
    }]);
    bench.given(given);
    bench.policy["build"] = json!({
        "knobs": [{
            "owner": "lightOps0001", "prop": "detector",
            "values": {
                "slow": { "detectPs": (20 * MS).to_string() },
                "fast": { "detectPs": MS.to_string() }
            }
        }]
    });
}

fn board_with_detector(bench: &Bench, value: &str) -> Value {
    let mut board = bench.level["given"].clone();
    board["zones"][0]["props"]["detector"] = json!(value);
    board
}

#[test]
fn fix_counts_edits_and_a_faster_detector_passes() {
    let mut bench = trading(true, fade_and_cut());
    with_detector(&mut bench, "slow");
    bench.level["type"] = json!("fix");
    bench.level["limits"]["maxEdits"] = json!(1);
    let broken = bench.measure(&bench.level["given"].clone(), None).unwrap();
    // Slow detection: microwave lost in rounds 10 to 19; in rounds 30 to 34
    // both messages are lost (the late detector moved microwave to the cut glass).
    assert!((target(&broken, "availability") - 0.80).abs() < 1e-12);
    assert!(!broken.report().pass);
    let fixed = bench
        .measure(&board_with_detector(&bench, "fast"), None)
        .unwrap();
    // Fast detection: only round 10 loses its microwave message.
    assert!((target(&fixed, "availability") - 0.94).abs() < 1e-12);
    assert_eq!(limit(&fixed, "sim.limit.edits"), Some((true, Some(1.0))));
    assert!(fixed.report().pass, "{:?}", fixed.report());
    // A shorter link pair is two more edits: over the budget.
    let mut two = board_with_detector(&bench, "fast");
    for link in two["connections"].as_array_mut().unwrap() {
        link["lengthM"] = json!(1100000.0);
    }
    let over = bench.measure(&two, None).unwrap();
    assert!(!limit(&over, "sim.limit.edits").unwrap().0);
}

#[test]
fn survive_waves_and_a_checkpoint_board() {
    let mut bench = trading(true, json!([]));
    with_detector(&mut bench, "slow");
    bench.level["type"] = json!("survive");
    bench.level["survive"] = json!({
        "requiredSloFraction": 0.9,
        "waves": [
            { "at": 0.0, "duration": 0.02, "rateFactor": 1, "budgetGrant": 0, "buildSeconds": 0,
              "events": [{ "kind": "loss", "at": 0.005, "connection": "lightRadioC1", "p": 1.0, "duration": 0.010 }] },
            { "at": 0.02, "duration": 0.03, "rateFactor": 1, "budgetGrant": 0, "buildSeconds": 0.005,
              "events": [{ "kind": "loss", "at": 0.010, "connection": "lightRadioC1", "p": 1.0, "duration": 0.010 }] }
        ]
    });
    let given = bench.level["given"].clone();
    let stay = bench.measure(&given, None).unwrap();
    // Slow detection: rounds 5 to 14 and 35 to 39 lose their microwave message.
    assert_eq!(
        limit(&stay, "sim.limit.surviveSlo"),
        Some((false, Some(0.7)))
    );
    let checkpoint = json!([{ "tick": 20, "board": board_with_detector(&bench, "fast") }]);
    let adapt = bench.measure(&given, Some(checkpoint)).unwrap();
    // After the checkpoint the second wave loses only one round.
    assert_eq!(
        limit(&adapt, "sim.limit.surviveSlo"),
        Some((false, Some(0.78)))
    );
    // A checkpoint outside a build window is an error.
    let late = json!([{ "tick": 30, "board": board_with_detector(&bench, "fast") }]);
    assert!(bench.measure(&given, Some(late)).is_err());
}

/// Build choices on light-01: the microwave link is a candidate the player
/// draws, the towers are optional and cost 900 USD/mo each.
fn optional_link() -> Bench {
    let mut bench = Bench::load("light-01");
    bench.build(json!([{ "metric": "p50", "max": 5.0 }]));
    bench.policy["build"] = json!({ "optionalConnections": ["lightRadioC1"] });
    bench
}

fn build_choice(routes: bool) -> Bench {
    let mut bench = Bench::load("light-01");
    bench.build(json!([{ "metric": "p50", "max": 5.0 }]));
    let mut given = bench.level["given"].clone();
    let links = given["connections"].as_array_mut().unwrap();
    let at = links
        .iter()
        .position(|link| link["id"] == "lightRadioC1")
        .unwrap();
    let microwave = links.remove(at);
    bench.given(given);
    let bindings = bench.policy["connections"].as_array_mut().unwrap();
    bindings.retain(|row| row["connectionId"] != "lightRadioC1");
    let mut build = json!({
        "optionalParts": ["lightRadio01", "lightRadio02"],
        "candidateConnections": [{ "connection": microwave, "segmentId": "microwaveWire", "length": "explicit" }],
        "prices": [{ "partType": "geo.tower", "prop": "altitudeMm", "value": "100000", "usdPerMonth": 900 }]
    });
    if routes {
        build["routes"] = json!([{ "slot": "microwave", "routeIds": ["microwave", "glass"] }]);
    }
    bench.policy["build"] = build;
    bench
}

fn with_drawn_link(bench: &Bench) -> Value {
    let mut board = bench.level["given"].clone();
    board["connections"].as_array_mut().unwrap().push(json!({
        "id": "playerLink77",
        "from": { "node": "lightRadio01", "port": "a" },
        "to": { "node": "lightRadio02", "port": "a" },
        "protocol": "tcp", "dir": "one"
    }));
    board
}

fn without_towers(bench: &Bench) -> Value {
    let mut board = bench.level["given"].clone();
    board["parts"]
        .as_array_mut()
        .unwrap()
        .retain(|part| part["type"] != "geo.tower");
    board
}

#[test]
fn build_choice_wiring_routes_and_setting_prices() {
    let bench = build_choice(true);
    let drawn = bench.measure(&with_drawn_link(&bench), None).unwrap();
    // The player link matches the candidate by its ports: microwave carries the slot.
    assert!(target(&drawn, "p50") < 4.1, "{}", target(&drawn, "p50"));
    assert!(drawn.report().pass);
    let towers: f64 = drawn
        .report()
        .invoice
        .iter()
        .filter(|line| {
            line.part_id
                .as_deref()
                .is_some_and(|id| id.starts_with("lightRadio"))
        })
        .map(|line| line.cost_usd_month)
        .sum();
    assert_eq!(towers, 1800.0);
    // No towers: the slot moves to the glass route, cost falls, latency fails.
    let cheap = bench.measure(&without_towers(&bench), None).unwrap();
    assert!(target(&cheap, "p50") > 5.8);
    assert!(cheap.report().cost_usd_month + 1800.0 - drawn.report().cost_usd_month < 1e-9);
    // Towers kept but no link: same glass route, towers still billed.
    let idle = bench.measure(&bench.level["given"].clone(), None).unwrap();
    assert!(target(&idle, "p50") > 5.8);
    // A budget below the tower price rejects the fast board.
    let mut tight = build_choice(true);
    let budget = drawn.report().cost_usd_month - 1.0;
    tight.level["limits"]["budgetUsdPerMonth"] = json!(budget);
    let over = tight.measure(&with_drawn_link(&tight), None).unwrap();
    assert!(!over.report().pass);
    assert!(
        over.report()
            .limits
            .iter()
            .any(|row| row.text_key == "sim.limit.budget" && !row.pass)
    );
}

#[test]
fn build_choice_rejects_unpermitted_links_and_unrouted_slots() {
    // With no route list, a slot with no link fails a board limit.
    let optional = optional_link();
    let mut board = optional.level["given"].clone();
    board["connections"]
        .as_array_mut()
        .unwrap()
        .retain(|link| link["id"] != "lightRadioC1");
    let grade = optional.measure(&board, None).unwrap();
    assert_eq!(limit(&grade, "sim.path.unrouted"), Some((false, None)));
    assert!(grade.report().targets.is_empty());
    assert!(!grade.report().pass);
    // A given board with an unrouted slot is an author error.
    assert!(build_choice(false).draft().is_err());
    let bench = build_choice(true);
    // A link between other ports is not a permitted connection.
    let mut odd = with_drawn_link(&bench);
    odd["connections"][1]["from"]["node"] = json!("lightGlass01");
    assert!(bench.measure(&odd, None).is_err());
    // A required given link cannot be removed.
    let mut cut = bench.level["given"].clone();
    cut["connections"] = json!([]);
    assert!(bench.measure(&cut, None).is_err());
}

/// fabric-04 assets: 8 H100 in a ring through one InfiniBand switch.
fn training(events: Value, layout: &str, port: &str) -> Bench {
    let mut bench = Bench::load("fabric-04");
    bench.build(json!([
        { "metric": "completionTime", "max": 300000.0 },
        { "metric": "rpo", "max": 600.0 }
    ]));
    bench.time(3600, 1.0);
    bench.level["events"] = events;
    let ring = bench.source()["workload"]["collective"]["links"].clone();
    let gpus: Vec<String> = (0..8).map(|n| format!("gpu{n}")).collect();
    let layout_row = |id: &str, zero: u64, job: &[String], spares: Option<Vec<String>>| {
        let mut row = json!({
            "id": id, "tensor": 1, "pipeline": 1, "data": 8, "zero": zero,
            "gpus": job,
            "dataCollective": { "participants": gpus, "links": ring }
        });
        if let Some(spares) = spares {
            row["spares"] = json!(spares);
        }
        row
    };
    bench.source()["scenario"] = json!({
        "rounds": { "kind": "backToBack" },
        "training": {
            "parameters": "8000000000", "precision": "bf16",
            "weightBytesPerParameter": 2, "gradientBytesPerParameter": 2, "optimizerBytesPerParameter": 12,
            "activationBytesPerToken": "100000", "tensorBytesPerToken": "0",
            "tokensPerStep": "65536", "microbatchTokens": "8192",
            "flopsPerParameterToken": 6, "efficiencyPpm": 400000, "overlapPpm": 0,
            "steps": 20, "restartPs": "60000000000000",
            "layouts": [
                layout_row("plain", 0, &gpus, None),
                layout_row("sharded", 1, &gpus, None),
                layout_row("spare", 1, &gpus[..7], Some(vec!["gpu7".into()]))
            ],
            "checkpoint": {
                "bytesPerParameter": 14, "intervalSteps": 5, "mode": "sync",
                "writeBytesPerSecond": 20000000000_u64, "snapshotBytesPerSecond": 100000000000_u64
            }
        }
    });
    let mut given = bench.level["given"].clone();
    given["zones"] = json!([{
        "id": "fabricJob004", "type": "zone.rack", "x": 0.0, "y": 0.0, "w": 100.0, "h": 100.0,
        "parent": null, "props": { "layout": "plain" }, "locked": false
    }]);
    bench.given(given);
    bench.board = json!({ "layout": layout, "port": port });
    bench.policy["build"] = json!({
        "knobs": [{
            "owner": "fabricJob004", "prop": "layout",
            "values": {
                "plain": { "layout": "plain" },
                "sharded": { "layout": "sharded" },
                "spare": { "layout": "spare" }
            }
        }]
    });
    bench
}

/// The player board: the layout knob and the switch port setting.
fn given(bench: &Bench) -> Value {
    let mut board = bench.level["given"].clone();
    board["zones"][0]["props"]["layout"] = bench.board["layout"].clone();
    for part in board["parts"].as_array_mut().unwrap() {
        if part["id"] == "fabricIbSw04" {
            part["props"]["configuration"] = bench.board["port"].clone();
        }
    }
    board
}

#[test]
fn memory_fit_needs_sharded_optimizer_state() {
    let bench = training(json!([]), "plain", "all-400g");
    let plain = bench.measure(&given(&bench), None).unwrap();
    // 8B x (2 + 2 + 12) bytes = 128 GB per GPU: it does not fit in 80 GB.
    let (fits, gb) = limit(&plain, "sim.path.memoryFit").unwrap();
    assert!(!fits && (gb.unwrap() - 128.8192).abs() < 1e-6, "{gb:?}");
    let mut board = given(&bench);
    board["zones"][0]["props"]["layout"] = json!("sharded");
    let sharded = bench.measure(&board, None).unwrap();
    // ZeRO-1: 32 GB + 96/8 GB + 0.82 GB activations.
    let (fits, gb) = limit(&sharded, "sim.path.memoryFit").unwrap();
    assert!(fits && (gb.unwrap() - 44.8192).abs() < 1e-6, "{gb:?}");
    assert_eq!(
        limit(&sharded, "sim.path.trainingComplete"),
        Some((true, Some(20.0)))
    );
    assert!(sharded.report().pass, "{:?}", sharded.report());
}

#[test]
fn step_time_uses_the_fabric_all_reduce() {
    let fast = training(json!([]), "sharded", "all-400g");
    let slow = training(json!([]), "sharded", "p1-200g");
    let fast = fast.measure(&given(&fast), None).unwrap();
    let slow = slow.measure(&given(&slow), None).unwrap();
    let step = target(&fast, "completionTime");
    // Compute 0.9935 s + ring all-reduce of 16 GB: 2 x 7/8 x 16 GB / 50 GB/s = 0.56 s.
    let p50 = fast.report().p50_ms;
    assert!((p50 - 1553.6).abs() < 2.0, "{p50}");
    // One 200 Gb/s port slows the whole ring.
    assert!(
        slow.report().p50_ms > p50 + 500.0,
        "{}",
        slow.report().p50_ms
    );
    // 20 steps and three sync checkpoints of 112 GB at 20 GB/s.
    assert!((step - (20.0 * p50 + 3.0 * 5600.0)).abs() < 50.0, "{step}");
}

#[test]
fn failure_restarts_from_the_last_checkpoint() {
    let events = json!([{ "kind": "fail", "at": 20.0, "part": "fabricGpu043", "duration": 100.0 }]);
    let bench = training(events.clone(), "sharded", "all-400g");
    let grade = bench.measure(&given(&bench), None).unwrap();
    let p50 = grade.report().p50_ms / 1000.0;
    // The checkpoint after step 5 ends at 5 steps; the failure is at 20 s.
    let rpo = target(&grade, "rpo");
    assert!((rpo - (20.0 - 5.0 * p50)).abs() < 0.01, "{rpo}");
    // No spare: restart after the repair at 120 s, plus 60 s.
    let rto = serde_json::to_value(grade.report()).unwrap();
    let _ = rto;
    assert!(grade.report().availability < 0.5);
    // A spare GPU takes the place of the failed one after one restart.
    let mut spare = training(events, "spare", "all-400g");
    spare.level["targets"] = json!([{ "metric": "rto", "max": 61.0 }]);
    let with_spare = spare.measure(&given(&spare), None).unwrap();
    assert!((target(&with_spare, "rto") - 60.0).abs() < 1e-9);
    let mut none = training(
        json!([{ "kind": "fail", "at": 20.0, "part": "fabricGpu043", "duration": 100.0 }]),
        "sharded",
        "all-400g",
    );
    none.level["targets"] = json!([{ "metric": "rto", "max": 61.0 }]);
    let no_spare = none.measure(&given(&none), None).unwrap();
    assert!((target(&no_spare, "rto") - 160.0).abs() < 1e-9);
    assert!(!no_spare.report().pass);
}

#[test]
fn a_straggler_slows_every_step() {
    let events = json!([{ "kind": "slow", "at": 0.0, "part": "fabricGpu045", "factor": 2.0, "duration": 3600.0 }]);
    let slow = training(events, "sharded", "all-400g");
    let base = training(json!([]), "sharded", "all-400g");
    let slow = slow.measure(&given(&slow), None).unwrap();
    let base = base.measure(&given(&base), None).unwrap();
    // Compute doubles; the all-reduce stays the same.
    let added = slow.report().p50_ms - base.report().p50_ms;
    assert!((added - 993.5).abs() < 2.0, "{added}");
}

#[test]
fn async_checkpoints_stall_less() {
    let mut sync = training(json!([]), "sharded", "all-400g");
    let mut asynch = training(json!([]), "sharded", "all-400g");
    asynch.source()["scenario"]["training"]["checkpoint"]["mode"] = json!("async");
    sync.source()["scenario"]["training"]["steps"] = json!(20);
    let sync = sync.measure(&given(&sync), None).unwrap();
    let asynch = asynch.measure(&given(&asynch), None).unwrap();
    assert!(target(&asynch, "completionTime") < target(&sync, "completionTime") - 10000.0);
}

/// light-09 as a rain-fade Choose: each option source has the same rounds; a
/// storm takes the radio link. The correct option keeps every update.
#[test]
fn choose_options_run_their_own_scenario() {
    let mut bench = Bench::load("light-09");
    bench.time(20, 0.001);
    bench.level["targets"] = json!([
        { "metric": "p99", "max": 0.4 },
        { "metric": "availability", "min": 0.9 }
    ]);
    bench.level["events"] = json!([
        { "kind": "loss", "at": 0.0, "connection": "lightLinkRa9", "p": 1.0, "duration": 0.005 }
    ]);
    let scenario = json!({ "rounds": { "kind": "periodic", "periodPs": MS.to_string() } });
    bench.source()["scenario"] = scenario.clone();
    for option in ["standard", "hollow", "radio"] {
        bench.policy["choiceSources"][option]["source"]["scenario"] = scenario.clone();
    }
    let hollow = bench.measure_choice("hollow").unwrap();
    assert!((target(&hollow, "availability") - 1.0).abs() < 1e-12);
    // The storm loses every radio update in 5 of 20 rounds.
    let radio = bench.measure_choice("radio").unwrap();
    assert!((target(&radio, "availability") - 0.75).abs() < 1e-12);
    assert!(!radio.report().pass);
}
