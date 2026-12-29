#[path = "../tests/support/power_domains.rs"]
mod power_domains;

use cogore_content::{BoardSnapshot, LabSpec, LevelSpec, PlayerAnswer, ScheduledOperation};
use cogore_sim::{SimInput, SimOptions, Simulator};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let level: LevelSpec = serde_json::from_str(include_str!(
        "../../../packages/content/levels/signal/signal-01.json"
    ))?;
    let reference: BoardSnapshot = serde_json::from_str(include_str!(
        "../../../packages/content/levels/signal/signal-01.ref.json"
    ))?;
    let naive: BoardSnapshot = serde_json::from_str(include_str!(
        "../../../packages/content/levels/signal/signal-01.naive.json"
    ))?;
    let alternative: BoardSnapshot = serde_json::from_str(include_str!(
        "../../../packages/content/levels/signal/signal-01.alt.json"
    ))?;
    let mut cut = reference.clone();
    cut.connections
        .iter_mut()
        .find(|link| link.id == "users-api")
        .expect("client link")
        .cut = true;
    let mut fixtures = vec![];
    let simulator = Simulator::default();
    for (name, board) in [
        ("reference", reference),
        ("naive", naive),
        ("alternative", alternative),
        ("blank", BoardSnapshot::default()),
        ("cut", cut),
    ] {
        let input = SimInput {
            seed: level.seed,
            level: level.clone(),
            board,
            options: SimOptions {
                timeline: false,
                ..Default::default()
            },
            answer: None,
            checkpoints: vec![],
            lab: None,
            par: None,
        };
        let output = simulator.run(&input)?;
        fixtures.push(serde_json::json!({ "name": name, "input": input, "output": output }));
    }
    // Measured display rates are checked separately from sampled marks.
    for (name, source) in [
        ("cache-80", "cache-80"),
        ("retry-wave", "retry-wave"),
        ("async-replica", "async-replica"),
        ("stream-attempts", "retry-wave"),
        ("token-attempts", "retry-wave"),
    ] {
        let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join(format!("tests/fixtures/visual/{source}.json"));
        let case: serde_json::Value = serde_json::from_slice(&std::fs::read(path)?)?;
        let mut visual_level = level.clone();
        visual_level.level_type = cogore_content::LevelType::Build;
        visual_level.time = serde_json::from_value(case["time"].clone())?;
        visual_level.traffic = serde_json::from_value(case["traffic"].clone())?;
        visual_level.events = serde_json::from_value(case["events"].clone())?;
        visual_level.given = serde_json::from_value(case["board"].clone())?;
        visual_level.limits = Default::default();
        visual_level.limits.budget_usd_per_month = None;
        visual_level.targets = serde_json::from_value(serde_json::json!([
            {"metric":"errorRate","max":1}
        ]))?;
        if name == "token-attempts" {
            for class in &mut visual_level.traffic.classes {
                class.output_tokens = 100;
            }
        }
        if name == "stream-attempts" {
            for link in &mut visual_level.given.connections {
                link.protocol = cogore_content::Protocol::Sse;
            }
        }
        let input = SimInput {
            board: visual_level.given.clone(),
            level: visual_level,
            seed: 771,
            options: SimOptions {
                timeline: true,
                visual: true,
                ..Default::default()
            },
            answer: None,
            checkpoints: vec![],
            lab: None,
            par: None,
        };
        density_fixture(&simulator, name, &input, &mut fixtures)?;
    }
    let event_level: LevelSpec = serde_json::from_str(include_str!(
        "../../../packages/content/levels/queue/queue-01.json"
    ))?;
    let event_input = SimInput {
        seed: event_level.seed,
        level: event_level,
        board: serde_json::from_str(include_str!(
            "../../../packages/content/levels/queue/queue-01.ref.json"
        ))?,
        options: SimOptions {
            timeline: true,
            visual: true,
            ..Default::default()
        },
        answer: None,
        checkpoints: vec![],
        lab: None,
        par: None,
    };
    density_fixture(&simulator, "event-attempts", &event_input, &mut fixtures)?;

    let levels =
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../packages/content/levels");
    for (world, total) in [
        ("signal", 20),
        ("wire", 26),
        ("cache", 20),
        ("store", 26),
        ("queue", 20),
    ] {
        let root = levels.join(world);
        for number in 1..=total {
            let name = format!("{world}-{number:02}");
            let file = root.join(format!("{name}.json"));
            // Retired levels leave the catalog. Compare only the levels that ship.
            if !file.exists() {
                continue;
            }
            let level: LevelSpec = serde_json::from_slice(&std::fs::read(file)?)?;
            for kind in ["ref", "naive"] {
                let board = serde_json::from_slice(&std::fs::read(
                    root.join(format!("{name}.{kind}.json")),
                )?)?;
                let sidecar = root.join(format!("{name}.{kind}.run.json"));
                let extra: serde_json::Value = if sidecar.exists() {
                    serde_json::from_slice(&std::fs::read(sidecar)?)?
                } else {
                    serde_json::json!({})
                };
                let answer = if let Some(puzzle) = &level.estimate {
                    Some(PlayerAnswer::Estimate {
                        value: puzzle.answer,
                        unit: puzzle.unit.clone(),
                    })
                } else if let Some(puzzle) = &level.order_puzzle {
                    Some(PlayerAnswer::Order {
                        steps: puzzle.solution.clone(),
                    })
                } else {
                    level.choose.as_ref().map(|puzzle| PlayerAnswer::Choose {
                        option: puzzle.correct.clone(),
                    })
                };
                let input = SimInput {
                    seed: level.seed,
                    level: level.clone(),
                    board,
                    answer,
                    checkpoints: serde_json::from_value(
                        extra
                            .get("checkpoints")
                            .cloned()
                            .unwrap_or_else(|| serde_json::json!([])),
                    )?,
                    lab: None,
                    par: None,
                    options: SimOptions {
                        timeline: false,
                        ..Default::default()
                    },
                };
                let output = simulator.run(&input)?;
                let fixture_name = if kind == "ref" {
                    name.clone()
                } else {
                    format!("{name}-{kind}")
                };
                fixtures.push(
                    serde_json::json!({ "name": fixture_name, "input": input, "output": output }),
                );
            }
        }
    }
    let mut sandbox_level = level.clone();
    sandbox_level.level_type = cogore_content::LevelType::Build;
    sandbox_level.given = BoardSnapshot::default();
    sandbox_level.targets.clear();
    sandbox_level.limits = Default::default();
    sandbox_level.traffic.classes[0].rate.base = 100.0;
    let sandbox = SimInput {
        seed: sandbox_level.seed,
        level: sandbox_level,
        board: serde_json::from_value(serde_json::json!({
            "parts": [{"id":"users","type":"client.web"},{"id":"api","type":"svc.api.fast"}],
            "connections": [{"id":"users-api","from":{"node":"users","port":"out"},"to":{"node":"api","port":"in"},"protocol":"http2"}]
        }))?,
        options: SimOptions {
            sandbox: true,
            timeline: false,
            ..Default::default()
        },
        answer: None,
        checkpoints: vec![],
        lab: None,
        par: None,
    };
    let output = simulator.run(&sandbox)?;
    fixtures.push(serde_json::json!({"name":"sandbox", "input":sandbox, "output":output}));
    for (name, lab) in [
        (
            "tx-lab",
            serde_json::json!({ "kind":"tx", "isolation":"serializable", "rows":{"balance":100}, "transactions":[{"id":"a","operations":[{"kind":"add","row":"balance","value":-10},{"kind":"commit"}]},{"id":"b","operations":[{"kind":"add","row":"balance","value":20},{"kind":"commit"}]}], "schedule":[] }),
        ),
        (
            "raft-lab",
            serde_json::json!({ "kind":"raft", "nodes":[{"id":"a","alive":true},{"id":"b","alive":true},{"id":"c","alive":true}], "heartbeatMs":50, "electionMinMs":150, "electionMaxMs":300, "fencing":true, "entries":["first","second"] }),
        ),
        (
            "clock-lww-lab",
            serde_json::json!({ "kind":"clock", "mode":"last_write_wins", "nodes":[{"id":"a","skewMs":1000},{"id":"b","skewMs":0}], "writes":[{"at":1,"node":"a","key":"row","value":"old"},{"at":1.1,"node":"b","key":"row","value":"new"}] }),
        ),
        (
            "clock-hlc-lab",
            serde_json::json!({ "kind":"clock", "mode":"hybrid_logical", "nodes":[{"id":"a","skewMs":1000},{"id":"b","skewMs":0}], "writes":[{"at":1,"node":"a","key":"row","value":"old"},{"at":1.1,"node":"b","key":"row","value":"new"}] }),
        ),
    ] {
        let mut input: SimInput = serde_json::from_value(fixtures[0]["input"].clone())?;
        input.level.lab = Some(serde_json::from_value(lab)?);
        if name == "raft-lab" {
            let mut board: BoardSnapshot = serde_json::from_str(include_str!(
                "../../../packages/content/levels/quorum/quorum-03.ref.json"
            ))?;
            // A scored Raft run uses its real peer graph. Keep the synthetic
            // lab actor names, with all three matching parts and links.
            for part in &mut board.parts {
                part.id = match part.id.as_str() {
                    "n0" => "a".into(),
                    "n1" => "b".into(),
                    "n2" => "c".into(),
                    _ => part.id.clone(),
                };
            }
            for link in &mut board.connections {
                for endpoint in [&mut link.from, &mut link.to] {
                    endpoint.node = match endpoint.node.as_str() {
                        "n0" => "a".into(),
                        "n1" => "b".into(),
                        "n2" => "c".into(),
                        _ => endpoint.node.clone(),
                    };
                }
            }
            input.board = board.clone();
            input.level.given = board;
        }
        input.level.targets = vec![cogore_content::Target {
            metric: cogore_content::Metric::LostWrites,
            class: None,
            min: None,
            max: Some(0.0),
        }];
        let output = simulator.run(&input)?;
        fixtures.push(serde_json::json!({ "name": name, "input": input, "output": output }));
    }
    for number in [17, 18] {
        let name = format!("quorum-{number}");
        let root = levels.join("quorum");
        let level: LevelSpec =
            serde_json::from_slice(&std::fs::read(root.join(format!("{name}.json")))?)?;
        let board: BoardSnapshot =
            serde_json::from_slice(&std::fs::read(root.join(format!("{name}.ref.json")))?)?;
        let sidecar: serde_json::Value =
            serde_json::from_slice(&std::fs::read(root.join(format!("{name}.ref.run.json")))?)?;
        let selected: LabSpec = serde_json::from_value(sidecar["lab"].clone())?;
        for serial in [false, true] {
            let mut selected = selected.clone();
            if serial
                && let LabSpec::Tx {
                    schedule,
                    transactions,
                    ..
                } = &mut selected
            {
                *schedule = transactions
                    .iter()
                    .flat_map(|transaction| {
                        (0..transaction.operations.len()).map(|operation| ScheduledOperation {
                            transaction: transaction.id.clone(),
                            operation: operation as u32,
                        })
                    })
                    .collect();
            }
            let input = SimInput {
                seed: level.seed,
                level: level.clone(),
                board: board.clone(),
                options: SimOptions {
                    timeline: false,
                    edits: Some(1),
                    ..Default::default()
                },
                answer: None,
                checkpoints: vec![],
                lab: Some(selected.clone()),
                par: None,
            };
            let output = simulator.run(&input)?;
            assert_eq!(output.report.pass, !serial, "{name} serial={serial}");
            let replay = cogore_sim::labs::run(&selected, input.seed, &input.level.events)?;
            let fixture_name = format!(
                "{name}-{}",
                if serial {
                    "serial-invariant"
                } else {
                    "invariant"
                }
            );
            fixtures.push(serde_json::json!({"name":fixture_name,"input":input,"output":output,"labOutput":replay}));
        }
    }
    let mut exact: SimInput = serde_json::from_value(fixtures[0]["input"].clone())?;
    exact.level.lab = Some(serde_json::from_value(serde_json::json!({
        "kind":"tx", "isolation":"serializable",
        "rows":{"a":9_007_199_254_740_991_i64,"b":2,"c":-9_007_199_254_740_991_i64},
        "transactions":[
            {"id":"reader","operations":[{"kind":"read","row":"b"},{"kind":"commit"}]},
            {"id":"other","operations":[{"kind":"read","row":"b"},{"kind":"commit"}]}
        ], "schedule":[],
        "invariants":[{"kind":"sum_at_least","rows":["a","b","c"],"minimum":2}]
    }))?);
    exact.level.targets = vec![cogore_content::Target {
        metric: cogore_content::Metric::DataMismatches,
        class: None,
        min: None,
        max: Some(0.0),
    }];
    let output = simulator.run(&exact)?;
    assert!(output.report.pass);
    let replay = cogore_sim::labs::run(
        exact.level.lab.as_ref().unwrap(),
        exact.seed,
        &exact.level.events,
    )?;
    fixtures.push(serde_json::json!({"name":"exact-invariant-sum","input":exact,"output":output,"labOutput":replay}));
    for (world, name) in [
        ("scale", "scale-02"),
        ("scale", "scale-15"),
        ("scale", "scale-20"),
        ("quorum", "quorum-01"),
        ("quorum", "quorum-02"),
        ("quorum", "quorum-03"),
        ("quorum", "quorum-04"),
        ("quorum", "quorum-28"),
        ("quorum", "quorum-05"),
        ("quorum", "quorum-08"),
    ] {
        let root = levels.join(world);
        let level: LevelSpec =
            serde_json::from_slice(&std::fs::read(root.join(format!("{name}.json")))?)?;
        for kind in ["ref", "naive", "alt"] {
            let path = root.join(format!("{name}.{kind}.json"));
            if !path.exists() {
                continue;
            }
            let board = serde_json::from_slice(&std::fs::read(path)?)?;
            let sidecar = root.join(format!("{name}.{kind}.run.json"));
            let extra: serde_json::Value = if sidecar.exists() {
                serde_json::from_slice(&std::fs::read(sidecar)?)?
            } else {
                serde_json::json!({})
            };
            let input = SimInput {
                seed: level.seed,
                level: level.clone(),
                board,
                options: SimOptions {
                    timeline: name == "quorum-08",
                    edits: extra["edits"].as_u64().map(|v| v as u32),
                    ..Default::default()
                },
                answer: level
                    .estimate
                    .as_ref()
                    .map(|puzzle| PlayerAnswer::Estimate {
                        value: if kind == "naive" && name == "scale-15" {
                            1.0
                        } else {
                            puzzle.answer
                        },
                        unit: puzzle.unit.clone(),
                    })
                    .or_else(|| {
                        level.choose.as_ref().map(|choice| PlayerAnswer::Choose {
                            option: choice.correct.clone(),
                        })
                    }),
                checkpoints: vec![],
                par: None,
                lab: extra
                    .get("lab")
                    .map(|value| serde_json::from_value(value.clone()))
                    .transpose()?,
            };
            let output = simulator.run(&input)?;
            assert_eq!(output.report.pass, kind != "naive", "{name}-{kind}");
            let mut fixture = serde_json::json!({"name":format!("{name}-{kind}"), "input":input, "output":output});
            if let Some(selected) = input.lab.as_ref().or(input.level.lab.as_ref()) {
                fixture["labOutput"] = serde_json::to_value(cogore_sim::labs::run(
                    selected,
                    input.seed,
                    &input.level.events,
                )?)?;
            }
            fixtures.push(fixture);
            if name == "scale-20" && kind == "ref" {
                let mut shared = input.clone();
                for board in [&mut shared.board, &mut shared.level.given] {
                    let part = board
                        .parts
                        .iter_mut()
                        .find(|part| part.id == "shared")
                        .unwrap();
                    for (key, value) in [("vcpu", 32.0), ("ramGb", 8.0), ("workerPool", 256.0)] {
                        part.props
                            .insert(key.into(), cogore_content::PropertyValue::Number(value));
                    }
                }
                shared.level.limits.budget_usd_per_month = None;
                shared
                    .board
                    .connections
                    .iter_mut()
                    .find(|link| link.id == "batch-shared")
                    .unwrap()
                    .to
                    .node = "shared".into();
                let output = simulator.run(&shared)?;
                assert!(output.report.targets.iter().all(|target| target.pass));
                assert!(!output.report.pass);
                assert!(
                    output
                        .report
                        .limits
                        .iter()
                        .any(|limit| limit.text_key == "sim.limit.workerIsolation" && !limit.pass)
                );
                fixtures.push(serde_json::json!({"name":"scale-20-spare-capacity-bypass","input":shared,"output":output}));
            }
            if name == "quorum-08" && kind == "ref" {
                for (key, value, label) in [
                    (
                        "readYourWrites",
                        cogore_content::PropertyValue::Bool(true),
                        "pinning",
                    ),
                    (
                        "replicas",
                        cogore_content::PropertyValue::Number(4.0),
                        "population",
                    ),
                ] {
                    let mut bypass = input.clone();
                    bypass
                        .board
                        .parts
                        .iter_mut()
                        .find(|part| part.id == "db")
                        .unwrap()
                        .props
                        .insert(key.into(), value);
                    let output = simulator.run(&bypass)?;
                    assert!(!output.report.pass);
                    assert!(
                        output
                            .report
                            .limits
                            .iter()
                            .any(|limit| limit.text_key == "sim.limit.tuneControls" && !limit.pass)
                    );
                    fixtures.push(
                        serde_json::json!({"name":format!("quorum-08-{label}-bypass"),
                        "input":bypass,"output":output,"tuneAudit":true}),
                    );
                }
            }
            if name == "quorum-05" && kind == "ref" {
                let mut slow = input.clone();
                let Some(LabSpec::Raft {
                    election_min_ms,
                    election_max_ms,
                    ..
                }) = &mut slow.lab
                else {
                    panic!("selected Raft input");
                };
                *election_min_ms = 2_000.0;
                *election_max_ms = 3_000.0;
                let output = simulator.run(&slow)?;
                assert!(!output.report.pass);
                fixtures.push(serde_json::json!({"name":"quorum-05-slow-election", "input":slow, "output":output}));
            }
        }
    }
    for (name, dual, events) in [
        (
            "power-single",
            false,
            vec![power_domains::fail("feed-a", 1.0, 2.0)],
        ),
        (
            "power-dual",
            true,
            vec![
                power_domains::fail("feed-a", 1.0, 5.0),
                power_domains::fail("feed-b", 2.0, 2.0),
            ],
        ),
        (
            "power-rack-fault",
            false,
            vec![
                power_domains::fail("feed-a", 1.0, 7.0),
                power_domains::fail("rack", 2.0, 3.0),
                power_domains::recover("feed-a", 3.0),
            ],
        ),
        (
            "power-overlap",
            false,
            vec![
                power_domains::fail("feed-a", 1.03, 6.0),
                power_domains::fail("feed-a", 2.0, 0.5),
                power_domains::recover("feed-a", 5.0),
            ],
        ),
    ] {
        let mut input = power_domains::input(dual);
        input.level.events = events;
        let output = simulator.run(&input)?;
        fixtures.push(serde_json::json!({"name": name, "input": input, "output": output}));
    }
    for at in [1.0, 10.0] {
        let mut input = power_domains::replay_input();
        input.level.events = vec![
            power_domains::fail("feed-a", 0.0, 30.0),
            power_domains::fail("feed-b", at, 3.0),
        ];
        let output = simulator.run(&input)?;
        fixtures.push(serde_json::json!({"name": format!("power-replay-{at}"), "input": input, "output": output}));
    }
    // Quality labels and a link lock: native and WASM must agree.
    for name in ["threshold", "drift", "retrieval", "link-lock"] {
        let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join(if name == "link-lock" {
            "tests/fixtures/link-lock/level.json".to_owned()
        } else {
            format!("tests/fixtures/quality/{name}.json")
        });
        let level: LevelSpec = serde_json::from_slice(&std::fs::read(path)?)?;
        let mut board = level.given.clone();
        let mut set =
            |part: &str, key: &str, value: serde_json::Value| -> Result<(), serde_json::Error> {
                if let Some(part) = board
                    .parts
                    .iter_mut()
                    .find(|candidate| candidate.id == part)
                {
                    part.props
                        .insert(key.into(), serde_json::from_value(value)?);
                }
                Ok(())
            };
        match name {
            "threshold" => set("model", "threshold", serde_json::json!(0.6))?,
            "drift" => set("model", "driftMonitor", serde_json::json!(true))?,
            "retrieval" => {
                set("answers", "similarityThreshold", serde_json::json!(0.88))?;
                set("index", "hybridSearch", serde_json::json!(true))?;
            }
            _ => {}
        }
        if name == "drift" {
            board
                .connections
                .push(serde_json::from_value(serde_json::json!({
                    "id": "trainer-model",
                    "from": {"node": "trainer", "port": "out"},
                    "to": {"node": "model", "port": "in"},
                    "protocol": "grpc"
                }))?);
        }
        if name == "link-lock" {
            board.connections[0].latency = cogore_content::AutoOrNumber::Number(5.0);
        }
        let input = SimInput {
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
        };
        let output = simulator.run(&input)?;
        fixtures.push(serde_json::json!({"name": format!("engine-a-{name}"), "input": input, "output": output}));
    }
    // Route rules, alerts, probes, rollouts and destinations: native and WASM must agree.
    for name in ["routing", "alerts", "probes", "rollout", "config", "egress"] {
        let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join(format!("tests/fixtures/engine-b/{name}.json"));
        let level: LevelSpec = serde_json::from_slice(&std::fs::read(path)?)?;
        let mut board = level.given.clone();
        let mut add = |part: serde_json::Value, links: &[(&str, &str, &str)]| {
            board.parts.push(serde_json::from_value(part)?);
            for (id, from, to) in links {
                board
                    .connections
                    .push(serde_json::from_value(serde_json::json!({
                        "id": id, "from": {"node": from, "port": "out"},
                        "to": {"node": to, "port": "in"}, "protocol": "http2"
                    }))?);
            }
            Ok::<(), serde_json::Error>(())
        };
        match name {
            "routing" => {
                if let Some(part) = board.parts.iter_mut().find(|part| part.id == "lb") {
                    part.props.insert(
                        "weights".into(),
                        serde_json::from_value(serde_json::json!(["/api -> api", "scan -> img"]))?,
                    );
                }
            }
            "alerts" => {
                if let Some(part) = board.parts.iter_mut().find(|part| part.id == "alerts") {
                    part.props.insert(
                        "burnRateAlert".into(),
                        serde_json::from_value(serde_json::json!(true))?,
                    );
                }
            }
            "probes" => add(
                serde_json::json!({"id": "prober", "type": "obs.synthetic", "props": {"syntheticIntervalS": 5}}),
                &[("p-eu", "prober", "lb-eu"), ("p-us", "prober", "lb-us")],
            )?,
            "rollout" | "config" => add(
                serde_json::json!({"id": "controller", "type": "obs.alerts",
                    "props": {"stagedConfig": true, "automaticRollback": true}}),
                &[],
            )?,
            _ => {}
        }
        let input = SimInput {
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
        };
        let output = simulator.run(&input)?;
        fixtures.push(serde_json::json!({"name": format!("engine-b-{name}"), "input": input, "output": output}));
    }
    // LLM serving, voice, chain, client, key and stream facts: native and WASM must agree.
    for name in [
        "chat",
        "voice",
        "chain",
        "custody",
        "pricefeed",
        "pixel",
        "feed",
        "keys",
        "stream",
    ] {
        let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join(format!("tests/fixtures/engine-c2/{name}.json"));
        let level: LevelSpec = serde_json::from_slice(&std::fs::read(path)?)?;
        let mut board = level.given.clone();
        let mut set =
            |part: &str, key: &str, value: serde_json::Value| -> Result<(), serde_json::Error> {
                if let Some(part) = board
                    .parts
                    .iter_mut()
                    .find(|candidate| candidate.id == part)
                {
                    part.props
                        .insert(key.into(), serde_json::from_value(value)?);
                }
                Ok(())
            };
        match name {
            "chat" => {
                set("llm", "stream", serde_json::json!(true))?;
                set("llm", "promptCacheRatio", serde_json::json!(1))?;
            }
            "voice" => set("llm", "stream", serde_json::json!(true))?,
            "chain" => set("node", "feeBid", serde_json::json!(3))?,
            "pixel" => set("cdn", "imageResize", serde_json::json!(true))?,
            "feed" => set("gw", "batchRequests", serde_json::json!(true))?,
            _ => {}
        }
        if matches!(name, "chat" | "voice") {
            for link in &mut board.connections {
                link.protocol = if link.id.starts_with("users-") || link.id.starts_with("callers-")
                {
                    cogore_content::Protocol::Sse
                } else {
                    cogore_content::Protocol::Grpc
                };
            }
        }
        let input = SimInput {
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
        };
        let output = simulator.run(&input)?;
        fixtures.push(serde_json::json!({"name": format!("engine-c2-{name}"), "input": input, "output": output}));
    }
    // Deep checks, group commit, corruption, late labels, host facts, bot
    // checks and sessions: native and WASM must agree.
    for name in [
        "deep-health",
        "group-commit",
        "corrupt",
        "late-labels",
        "vps",
        "bots",
        "sessions",
    ] {
        let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join(format!("tests/fixtures/engine-d2/{name}.json"));
        let level: LevelSpec = serde_json::from_slice(&std::fs::read(path)?)?;
        let mut board = level.given.clone();
        let (part, key, value) = match name {
            "deep-health" => ("lb", "deepHealthCheck", serde_json::json!(true)),
            "group-commit" => ("db", "groupCommitMs", serde_json::json!(2)),
            "late-labels" => ("trainer", "labelWaitDays", serde_json::json!(20)),
            _ => ("", "", serde_json::Value::Null),
        };
        if let Some(part) = board
            .parts
            .iter_mut()
            .find(|candidate| candidate.id == part)
        {
            part.props
                .insert(key.into(), serde_json::from_value(value)?);
        }
        let input = SimInput {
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
        };
        let output = simulator.run(&input)?;
        fixtures.push(serde_json::json!({"name": format!("engine-d2-{name}"), "input": input, "output": output}));
    }
    // Table scans, sketches, mutual TLS, grants, ids and claims: native and
    // WASM must agree, for the failing and the passing law.
    for (name, variant) in [
        ("mtls", ""),
        ("mtls", "secure"),
        ("grants", ""),
        ("grants", "read"),
        ("topk", ""),
        ("topk", "sketch"),
        ("small-files", ""),
        ("small-files", "compact"),
        ("lake", ""),
        ("lake", "manifest"),
        ("ids", "time"),
        ("ids", "local"),
        ("claims", ""),
        ("claims", "global"),
    ] {
        let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/engine-d3");
        let level: LevelSpec =
            serde_json::from_slice(&std::fs::read(dir.join(format!("{name}.json")))?)?;
        let mut board = match variant {
            "time" | "local" | "global" => {
                serde_json::from_slice(&std::fs::read(dir.join(format!("{name}-{variant}.json")))?)?
            }
            _ => level.given.clone(),
        };
        let mut set = |part: &str,
                       key: &str,
                       value: serde_json::Value|
         -> Result<(), Box<dyn std::error::Error>> {
            if let Some(part) = board
                .parts
                .iter_mut()
                .find(|candidate| candidate.id == part)
            {
                part.props
                    .insert(key.into(), serde_json::from_value(value)?);
            }
            Ok(())
        };
        match variant {
            "sketch" => {
                set("trend", "sketch", serde_json::json!("count_min"))?;
                set("trend", "errorBound", serde_json::json!(0.0001))?;
            }
            "compact" => set("events", "compaction", serde_json::json!(true))?,
            "manifest" => set("engine", "tableFormat", serde_json::json!("manifest"))?,
            _ => {}
        }
        for link in &mut board.connections {
            if variant == "secure" && link.id != "shop-edge" {
                link.mtls = true;
                link.pool.keep_alive = true;
            }
            if variant == "read" && link.id == "reports-db" {
                link.grant = Some(cogore_content::Grant::Read);
            }
        }
        let input = SimInput {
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
        };
        let output = simulator.run(&input)?;
        let label = if variant.is_empty() {
            format!("engine-d3-{name}")
        } else {
            format!("engine-d3-{name}-{variant}")
        };
        fixtures.push(serde_json::json!({"name": label, "input": input, "output": output}));
    }
    if std::env::var_os("COGORE_NATIVE_SUMMARIES").is_some() {
        for fixture in &mut fixtures {
            let input: SimInput = serde_json::from_value(fixture["input"].clone())?;
            let summary = if input.level.lab.is_some() {
                simulator.run(&input)?.into_summary()
            } else {
                let mut engine = simulator.live_engine(&input)?;
                engine.step(input.level.time.ticks)?;
                engine.summary()
            };
            fixture["summary"] = serde_json::to_value(summary)?;
        }
    }
    println!("{}", serde_json::to_string(&fixtures)?);
    Ok(())
}

fn density_fixture(
    simulator: &Simulator,
    name: &str,
    input: &SimInput,
    fixtures: &mut Vec<serde_json::Value>,
) -> Result<(), Box<dyn std::error::Error>> {
    let mut engine = simulator.engine(input)?;
    let mut density_frames = vec![];
    while !engine.complete() {
        engine.step(1)?;
        density_frames.push(engine.visual_frame().densities.clone());
    }
    fixtures.push(serde_json::json!({"name":format!("density-{name}"),
        "input":input,"output":engine.output(),"densityFrames":density_frames}));
    Ok(())
}
