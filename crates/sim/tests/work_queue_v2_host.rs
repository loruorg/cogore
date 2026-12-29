#![cfg(feature = "labs")]
//! Checked-host tests use private authored fixtures. No public pack is changed.
use cogore_content::{
    BehaviourKind, BoardSnapshot, Event, LabSpec, LevelSpec, PropertyValue,
    work_queue_v2::WorkQueueSpecV2,
};
use cogore_sim::{
    SimInput, SimOptions,
    labs::{
        checked_queue::{CheckedQueueSession, WorkQueueAnyView},
        work_queue_v2::*,
    },
    resources::Resources,
};
use serde_json::{Value, json};

const CENTRAL: &[u8] = include_bytes!("fixtures/work_queue_v2/boards/final-central.json");
const SHARED: &[u8] = include_bytes!("fixtures/work_queue_v2/boards/final-shared.json");
const NAIVE: &[u8] = include_bytes!("fixtures/work_queue_v2/boards/s1.naive.json");
const GIVEN: &[u8] = include_bytes!("fixtures/work_queue_v2/boards/given.json");
const SOURCES: [&[u8]; 6] = [
    include_bytes!("fixtures/work_queue_v2/sources/s1.json"),
    include_bytes!("fixtures/work_queue_v2/sources/s2.json"),
    include_bytes!("fixtures/work_queue_v2/sources/s3.json"),
    include_bytes!("fixtures/work_queue_v2/sources/s4.json"),
    include_bytes!("fixtures/work_queue_v2/sources/s5.json"),
    include_bytes!("fixtures/work_queue_v2/sources/s6.json"),
];
fn data() -> Resources {
    let mut data = (*Resources::builtin()).clone();
    data.catalog =
        serde_json::from_slice(include_bytes!("fixtures/work_queue_v2/catalog.json")).unwrap();
    // The generic native fixture used Queue metadata for every role. The host
    // needs a declared client for the trusted level's traffic source.
    data.catalog
        .parts
        .get_mut("queue.producer")
        .unwrap()
        .behaviour = BehaviourKind::Client;
    data
}
fn board(bytes: &[u8]) -> BoardSnapshot {
    let mut board: BoardSnapshot = serde_json::from_slice(bytes).unwrap();
    for part in &mut board.parts {
        if matches!(
            part.part_type.as_str(),
            "queue.producer" | "queue.inbox" | "queue.worker"
        ) {
            part.locked = true;
        }
    }
    board
}
fn input(stage: usize, bytes: &[u8]) -> SimInput {
    let source = WorkQueueSpecV2::parse_json(SOURCES[stage]).unwrap();
    let mut value: Value = serde_json::from_str(include_str!(
        "../../../packages/content/levels/queue/queue-01.json"
    ))
    .unwrap();
    value["id"] = json!(format!("work-queue-s{}", stage + 1));
    value["slug"] = value["id"].clone();
    value["type"] = json!("build");
    value["simVersion"] = json!(cogore_sim::SIM_VERSION);
    value["seed"] = json!("0");
    value["given"] = serde_json::to_value(board(GIVEN)).unwrap();
    value["lab"] = json!({"kind":"workQueue","source":source});
    value["traffic"]["classes"][0]["from"] = json!("wqProducer01");
    value["limits"] = json!({"maxParts":24,"allowedParts":["queue.producer","queue.worker","queue.inbox","queue.dispatcher","queue.records","queue.timer"]});
    value["targets"] =
        json!([{"metric":"dataMismatches","max":0},{"metric":"completionTime","max":1}]);
    value["stars"]["third"] = json!({"metric":"completionTime","max":1});
    let level: LevelSpec = serde_json::from_str(&value.to_string()).unwrap();
    SimInput {
        level,
        board: board(bytes),
        seed: 0,
        options: SimOptions::default(),
        answer: None,
        checkpoints: vec![],
        lab: None,
        par: None,
    }
}
fn hash(input: &SimInput, data: &Resources) -> String {
    WorkQueueSessionV2::open(input, data)
        .unwrap()
        .input_hash()
        .to_owned()
}

#[test]
fn checked_host_runs_both_carried_topologies_and_replays_every_cursor() {
    let data = data();
    for bytes in [CENTRAL, SHARED] {
        for stage in 0..6 {
            let input = input(stage, bytes);
            let mut session = WorkQueueSessionV2::open(&input, &data).unwrap();
            let mut views = vec![session.view().unwrap()];
            while session.step(1).unwrap() != 0 {
                views.push(session.view().unwrap());
            }
            let final_view = session.view().unwrap();
            assert!(final_view.result.passed);
            // The final trace cursor gains its terminal stop when the event loop
            // is checked once more. Compare prior running views below that cursor.
            for view in views
                .into_iter()
                .filter(|view| view.result.cursor < final_view.result.cursor)
            {
                assert_eq!(session.scrub(view.result.cursor).unwrap(), view);
            }
            assert_eq!(session.scrub(final_view.result.cursor).unwrap(), final_view);
            assert!(session.scrub(final_view.result.cursor + 1).is_err());
            assert_eq!(session.view().unwrap(), final_view);
            let wire: Value = serde_json::from_str(&final_view.encode_json().unwrap()).unwrap();
            assert_eq!(wire["result"]["modelVersion"], "work-queue/2");
            assert!(wire["result"].get("model").is_none());
            let mut adapter = CheckedQueueSession::open(&input, &data).unwrap();
            adapter.finish().unwrap();
            assert_eq!(adapter.view().unwrap(), WorkQueueAnyView::V2(final_view));
        }
    }
}
#[test]
fn naive_overlap_remains_visible_in_the_closed_wire_result() {
    let data = data();
    let mut session = WorkQueueSessionV2::open(&input(0, NAIVE), &data).unwrap();
    let mut saw_two = false;
    while session.step(1).unwrap() != 0 {
        saw_two |= session
            .view()
            .unwrap()
            .result
            .nodes
            .iter()
            .any(|node| node.direct_receipts.len() == 2);
    }
    let view = session.view().unwrap();
    assert!(saw_two);
    assert!(!view.result.passed);
    assert!(view.result.witnesses.contains(&WorkQueueWitnessV2::Overlap));
}
#[test]
fn host_binds_all_resources_protected_seed_and_semantic_options() {
    let input = input(0, CENTRAL);
    let data = data();
    let original = hash(&input, &data);
    let mut display = input.clone();
    display.options.visual = true;
    display.options.visual_budget.global_per_second = 5;
    display.options.visual_budget.per_connection_per_second = 1;
    assert_eq!(hash(&display, &data), original);
    for change in 0..8 {
        let mut selected = input.clone();
        let mut resources = data.clone();
        match change {
            0 => resources.network.same_host_ms += 0.1,
            1 => resources.protocols.protocols[0].header_bytes += 1,
            2 => resources.prices.items.get_mut("queue.rabbit").unwrap().usd += 1.0,
            3 => {
                resources
                    .catalog
                    .parts
                    .get_mut("queue.timer")
                    .unwrap()
                    .capacity
                    .ram_gb += 1.0
            }
            4 => {
                selected.seed = 7;
                selected.level.seed = 7;
            }
            5 => selected.options.hint_tier = 1,
            6 => selected.options.timeline = false,
            _ => selected.level.id = "other-stage".into(),
        }
        assert_ne!(
            hash(&selected, &resources),
            original,
            "unbound resource {change}"
        );
    }
    let mut selected = input.clone();
    selected.lab = selected.level.lab.clone();
    assert_eq!(hash(&selected, &data), original);
    let Some(LabSpec::WorkQueueV2 { source }) = &mut selected.lab else {
        panic!("source")
    };
    source.operations[0].id = cogore_content::work_queue_v2::WorkQueueId::new("edited").unwrap();
    assert!(WorkQueueSessionV2::open(&selected, &data).is_err());
    selected = input;
    selected.seed = 7;
    assert!(WorkQueueSessionV2::open(&selected, &data).is_err());
}
#[test]
fn anchors_stay_locked_while_inbox_numbers_and_auxiliary_graph_remain_editable() {
    let input = input(0, CENTRAL);
    let data = data();
    let mut selected = input.clone();
    let inbox = selected
        .board
        .parts
        .iter_mut()
        .find(|part| part.part_type == "queue.inbox")
        .unwrap();
    inbox
        .props
        .insert("capacityJobs".into(), PropertyValue::Number(2.0));
    inbox
        .props
        .insert("maxAttempts".into(), PropertyValue::Number(2.0));
    assert!(WorkQueueSessionV2::open(&selected, &data).is_ok());
    for edit in 0..6 {
        let mut bad = input.clone();
        let anchor = &mut bad.board.parts[0];
        match edit {
            0 => anchor.x += 1.0,
            1 => anchor.y += 1.0,
            2 => anchor.locked = false,
            3 => anchor.id = "ChangedActor".into(),
            4 => anchor.parent = Some("NewParent001".into()),
            _ => anchor
                .props
                .insert("name".into(), PropertyValue::Text("changed".into()))
                .map(|_| ())
                .unwrap_or(()),
        };
        assert!(
            WorkQueueSessionV2::open(&bad, &data).is_err(),
            "anchor edit {edit}"
        );
    }
    selected = input.clone();
    selected
        .board
        .connections
        .retain(|link| link.from.port != "exhausted");
    assert!(
        WorkQueueSessionV2::open(&selected, &data).is_ok(),
        "unused/missing routes are legal unfinished designs"
    );
    selected = input;
    selected
        .board
        .parts
        .iter_mut()
        .find(|part| part.part_type == "queue.timer")
        .unwrap()
        .x += 10.0;
    assert!(WorkQueueSessionV2::open(&selected, &data).is_ok());
}

#[test]
fn locked_inbox_changes_require_the_catalog_editable_flag() {
    let original = input(0, CENTRAL);
    for key in ["capacityJobs", "maxAttempts"] {
        let mut data = data();
        let schema = data
            .catalog
            .parts
            .get_mut("queue.inbox")
            .unwrap()
            .props
            .get_mut(key)
            .unwrap();
        let cogore_content::PropertySpec::Number { editable, .. } = schema else {
            panic!("integer property")
        };
        *editable = false;
        assert!(
            WorkQueueSessionV2::open(&original, &data).is_ok(),
            "unchanged {key} remains valid"
        );
        let mut changed = original.clone();
        let inbox = changed
            .board
            .parts
            .iter_mut()
            .find(|part| part.part_type == "queue.inbox")
            .unwrap();
        inbox.props.insert(key.into(), PropertyValue::Number(2.0));
        assert!(
            WorkQueueSessionV2::open(&changed, &data).is_err(),
            "locked {key} was edited"
        );
    }
}
#[test]
fn wrong_versions_model_and_input_modes_reject_before_a_session_is_returned() {
    let original = input(0, CENTRAL);
    let data = data();
    for edit in 0..8 {
        let mut input = original.clone();
        let mut data = data.clone();
        match edit {
            0 => input.level.sim_version = "unknown".into(),
            1 => input.board.price_table = "unknown".into(),
            2 => input.board.catalog_version = "unknown".into(),
            3 => input.options.sandbox = true,
            4 => input.level.lab = None,
            5 => input.level.level_type = cogore_content::LevelType::Tune,
            6 => input.board.parts[0].part_type = "queue.work".into(),
            _ => {
                data.prices.items.remove("queue.rabbit");
            }
        };
        assert!(
            WorkQueueSessionV2::open(&input, &data).is_err(),
            "input edit {edit}"
        );
    }
    let mut session = WorkQueueSessionV2::open(&original, &data).unwrap();
    assert!(session.step(0).is_err());
    assert!(session.step(257).is_err());
    assert_eq!(session.cursor(), 0);
}
#[test]
fn official_fault_preserves_source_order_and_creates_a_real_final_failure_at_capacity_two() {
    for bytes in [CENTRAL, SHARED] {
        let data = data();
        let mut input = input(5, bytes);
        input
            .board
            .parts
            .iter_mut()
            .find(|part| part.part_type == "queue.inbox")
            .unwrap()
            .props
            .insert("capacityJobs".into(), PropertyValue::Number(2.0));
        let mut stage = WorkQueueSessionV2::open(&input, &data).unwrap();
        stage.finish().unwrap();
        assert!(stage.view().unwrap().result.passed);
        input.seed = 20261005;
        input.level.seed = input.seed;
        input.level.events = vec![Event::Fail {
            at: 0.144,
            part: Some("wqWorker0001".into()),
            zone: None,
            duration: Some(0.010),
        }];
        let mut final_run = WorkQueueSessionV2::open(&input, &data).unwrap();
        final_run.finish().unwrap();
        assert!(!final_run.view().unwrap().result.passed);
        assert_ne!(stage.input_hash(), final_run.input_hash());
        let closed = final_run.view().unwrap();
        let retained: Vec<_> = closed
            .result
            .nodes
            .iter()
            .flat_map(|node| &node.retained)
            .collect();
        assert_eq!(retained.len(), 1);
        assert_eq!(retained[0].receipt.job_id.as_str(), "poison");
        assert_eq!(retained[0].receipt.attempt, 3);
        assert_eq!(retained[0].reason, WorkQueueCloseReasonV2::Failed);
        assert!(
            closed
                .result
                .nodes
                .iter()
                .flat_map(|node| &node.timers)
                .any(|timer| timer.closure.reason == WorkQueueCloseReasonV2::Expired)
        );
    }
}
#[test]
fn v2_faults_use_exact_milliseconds_and_allow_the_horizon_boundary() {
    let original = input(0, CENTRAL);
    let data = data();
    for (at, duration, pass) in [
        (0.1, 0.001, true),
        (0.1001, 0.001, false),
        (-0.0, 0.001, false),
        (0.0, -0.0, false),
        (0.0, f64::NAN, false),
        (0.0, f64::INFINITY, false),
    ] {
        let mut input = original.clone();
        input.level.events = vec![Event::Fail {
            at,
            part: Some("wqWorker0001".into()),
            zone: None,
            duration: Some(duration),
        }];
        assert_eq!(WorkQueueSessionV2::open(&input, &data).is_ok(), pass);
    }
}

#[test]
fn normal_and_sandbox_engine_paths_reject_lab_only_roles() {
    let mut input = input(0, CENTRAL);
    let data = data();
    let simulator =
        cogore_sim::Simulator::new(data.catalog, data.protocols, data.network, data.prices);
    input.level.lab = None;
    assert!(simulator.run(&input).is_err());
    input.options.sandbox = true;
    assert!(simulator.run(&input).is_err());
}

#[test]
fn native_report_requires_machine_pass_and_binds_its_full_report() {
    let data = data();
    let simulator =
        cogore_sim::Simulator::new(data.catalog, data.protocols, data.network, data.prices);
    let good = input(0, CENTRAL);
    let output = simulator.run(&good).unwrap();
    assert!(output.report.pass);
    assert!(
        simulator
            .verify(&good, &output.report)
            .unwrap()
            .differences
            .is_empty()
    );
    let mut forged = output.report.clone();
    forged.stars = 0;
    assert!(
        !simulator
            .verify(&good, &forged)
            .unwrap()
            .differences
            .is_empty()
    );
    let mut changed = good.clone();
    changed.options.hint_tier = 1;
    assert_ne!(simulator.run(&changed).unwrap().hash, output.hash);
    let naive = input(0, NAIVE);
    assert!(!simulator.run(&naive).unwrap().report.pass);
}
