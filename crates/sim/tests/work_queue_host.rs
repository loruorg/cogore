#![cfg(feature = "labs")]
use cogore_content::{LabSpec, LevelSpec};
use cogore_sim::{
    Simulator,
    labs::work_queue::{WorkQueueJobState, WorkQueueRunStatus},
    session::ControlSession,
};
use serde_json::{Value, json};
const PRICES: &str = include_str!("../../../packages/content/prices/2026-10.json");

fn level() -> Value {
    let corpus: Value = serde_json::from_str(include_str!(
        "../../../packages/schema/fixtures/work-queue-json.json"
    ))
    .unwrap();
    let mut source = corpus["spec"].clone();
    source["expected"]["deadLetters"] = json!([]);
    let settings = source["defaults"].clone();
    let mut level: Value = serde_json::from_str(include_str!(
        "../../../packages/content/levels/queue/queue-01.json"
    ))
    .unwrap();
    level["id"] = json!("work-queue-s1");
    level["slug"] = json!("work-queue-s1");
    level["seed"] = json!("0");
    level["simVersion"] = json!(cogore_sim::SIM_VERSION);
    level["lab"] = json!({"kind":"workQueue","source":source});
    level["given"] = json!({
        "catalogVersion":"1", "priceTable":"2026-10",
        "parts":[
            {"id":"producer","type":"client.web"},
            {"id":"queue","type":"queue.work","props":settings},
            {"id":"w0","type":"svc.worker"},
            {"id":"w1","type":"svc.worker"}
        ],
        "connections":[
            {"id":"in","from":{"node":"producer","port":"out"},"to":{"node":"queue","port":"in"},"protocol":"http2"},
            {"id":"out-0","from":{"node":"queue","port":"out"},"to":{"node":"w0","port":"in"},"protocol":"http2"},
            {"id":"out-1","from":{"node":"queue","port":"out"},"to":{"node":"w1","port":"in"},"protocol":"http2"}
        ]
    });
    level["traffic"]["classes"][0]["from"] = json!("producer");
    level["limits"]["allowedParts"] = json!(["queue.work", "svc.worker"]);
    level["targets"] =
        json!([{"metric":"dataMismatches","max":0},{"metric":"completionTime","max":0.1}]);
    level["stars"]["third"] = json!({"metric":"completionTime","max":0.1});
    level
}
fn host(value: &Value) -> ControlSession {
    ControlSession::load(&value.to_string(), PRICES, "1").unwrap()
}

#[test]
fn real_catalog_checked_host_steps_reports_and_replays_the_same_run() {
    let level = level();
    let control = host(&level);
    let mut queue = control.work_queue("{}").unwrap();
    let initial = queue.view();
    assert_eq!(initial.result.status, WorkQueueRunStatus::Ready);
    assert_eq!(initial.input_hash.len(), 64);
    let mut views = vec![initial];
    while queue.step(1).unwrap() != 0 {
        views.push(queue.view());
    }
    let final_view = queue.view();
    assert!(final_view.result.pass);
    assert_eq!(final_view.result.metrics.completed, 1);
    assert_eq!(final_view.result.metrics.reservations, 1);
    assert!(matches!(
        final_view.result.jobs[0].state,
        WorkQueueJobState::Completed { at_ms: 20, .. }
    ));
    for before in views {
        assert_eq!(queue.scrub(before.result.cursor).unwrap(), before);
    }
    assert!(queue.scrub(final_view.result.cursor + 1).is_err());
    assert_eq!(queue.view(), final_view);
    assert_eq!(
        serde_json::from_str::<Value>(&final_view.encode_json().unwrap()).unwrap(),
        serde_json::to_value(&final_view).unwrap()
    );
    let report = control.run_lab("{}").unwrap();
    assert!(report.report.pass);
    assert_eq!(report.report.targets[0].measured, 0.0);
    assert_eq!(report.report.targets[1].measured, 0.02);
    let simulator = Simulator::with_prices(serde_json::from_str(PRICES).unwrap());
    let input = control.input("{}").unwrap();
    let mut server_queue = simulator.work_queue(&input).unwrap();
    assert_eq!(server_queue.input_hash(), final_view.input_hash);
    server_queue.finish().unwrap();
    assert_eq!(server_queue.view(), final_view);
    let native = simulator.run(&input).unwrap();
    assert_eq!(native, report);
    for count in [2, 3, 16, 256] {
        let mut other = control.work_queue("{}").unwrap();
        while other.step(count).unwrap() != 0 {}
        assert_eq!(other.view(), final_view);
    }
}

#[test]
fn workload_tampering_and_the_unbound_lab_entry_fail() {
    let level = level();
    let control = host(&level);
    let protected = level["lab"].clone();
    let mut changed = protected.clone();
    changed["source"]["expected"]["completed"] = json!([]);
    assert!(
        control
            .work_queue(&json!({"lab":changed}).to_string())
            .is_err()
    );
    assert!(
        control
            .run_lab(&json!({"lab":changed}).to_string())
            .is_err()
    );
    let original = control.work_queue("{}").unwrap().input_hash().to_owned();
    assert_eq!(
        control
            .work_queue(&json!({"lab":protected}).to_string())
            .unwrap()
            .input_hash(),
        original
    );
    for option in [
        json!({"sandbox":true}),
        json!({"answer":{"type":"choose","option":"skip"}}),
        json!({"checkpoints":[{"tick":0,"board":level["given"]}]}),
    ] {
        assert!(control.work_queue(&option.to_string()).is_err());
    }
    let typed: LevelSpec = serde_json::from_value(level).unwrap();
    let lab = typed.lab.unwrap();
    assert!(
        cogore_sim::labs::run(&lab, 0, &[])
            .unwrap_err()
            .to_string()
            .contains("checked board")
    );
}

#[test]
fn identity_binds_source_board_settings_seed_prices_and_stage() {
    let level = level();
    let control = host(&level);
    let original = control.work_queue("{}").unwrap().input_hash().to_owned();
    assert_ne!(
        control
            .work_queue(r#"{"seed":"18446744073709551615"}"#)
            .unwrap()
            .input_hash(),
        original
    );
    assert_eq!(
        control
            .work_queue(
                r#"{"visual":true,"visualBudget":{"globalPerSecond":5,"perConnectionPerSecond":1}}"#
            )
            .unwrap()
            .input_hash(),
        original
    );
    for changed in [
        {
            let mut v = level.clone();
            v["id"] = json!("work-queue-s2");
            v
        },
        {
            let mut v = level.clone();
            v["lab"]["source"]["horizonMs"] = json!(101);
            v
        },
        {
            let mut v = level.clone();
            v["given"]["parts"][1]["props"]["capacityJobs"] = json!(3);
            v
        },
        {
            let mut v = level.clone();
            v["given"]["parts"][0]["x"] = json!(30);
            v
        },
    ] {
        assert_ne!(
            host(&changed).work_queue("{}").unwrap().input_hash(),
            original
        );
    }
    let mut prices: Value = serde_json::from_str(PRICES).unwrap();
    prices["items"]["queue.rabbit"]["usd"] = json!(27);
    let changed = ControlSession::load(&level.to_string(), &prices.to_string(), "1").unwrap();
    assert_ne!(changed.work_queue("{}").unwrap().input_hash(), original);
}

#[test]
fn board_changes_need_a_new_checked_session_and_do_not_change_an_existing_run() {
    let level = level();
    let mut control = host(&level);
    let mut old = control.work_queue("{}").unwrap();
    let mut board = level["given"].clone();
    board["parts"][1]["props"]["capacityJobs"] = json!(1.0001);
    control.set_board(&board.to_string()).unwrap();
    assert!(control.work_queue("{}").is_err());
    old.finish().unwrap();
    assert!(old.view().result.pass);
    board["parts"][1]["props"]["capacityJobs"] = json!(2);
    board["connections"] = json!([]);
    control.set_board(&board.to_string()).unwrap();
    assert!(control.work_queue("{}").is_err());
}

#[test]
fn unsafe_runs_have_real_witnesses_and_cannot_pass_the_generic_report() {
    let mut level = level();
    level["given"]["parts"][1]["props"]["reservationMode"] = json!("readThenWrite");
    level["lab"]["source"]["operations"] = json!([
        {"id":"e","atMs":0,"action":{"kind":"enqueue","jobId":"first"}},
        {"id":"a","atMs":1,"action":{"kind":"reserve","workerId":"w0","reservationId":"a","commitDelayMs":1}},
        {"id":"b","atMs":1,"action":{"kind":"reserve","workerId":"w1","reservationId":"b","commitDelayMs":1}},
        {"id":"c","atMs":3,"action":{"kind":"complete","workerId":"w1","reservationId":"b"}}
    ]);
    let control = host(&level);
    let mut queue = control.work_queue("{}").unwrap();
    queue.finish().unwrap();
    let result = queue.view().result;
    assert!(!result.pass);
    assert_eq!(result.metrics.reservations, 2);
    assert_eq!(result.metrics.completed, 1);
    let report = control.run_lab("{}").unwrap();
    assert!(!report.report.pass);
    assert!(report.report.targets[0].measured >= 1.0);
    assert!(!report.postmortem.is_empty());
    assert!(
        report
            .postmortem
            .iter()
            .any(|cause| cause.text_key == "lab.workQueue.overlap")
    );
}

#[test]
fn incomplete_work_and_unsupported_faults_are_not_silent_success() {
    let mut value = level();
    value["lab"]["source"]["horizonMs"] = json!(10);
    value["lab"]["source"]["operations"]
        .as_array_mut()
        .unwrap()
        .retain(|op| op["atMs"].as_u64().unwrap() <= 10);
    let control = host(&value);
    let report = control.run_lab("{}").unwrap();
    assert!(!report.report.pass);
    assert!(
        report
            .postmortem
            .iter()
            .any(|cause| cause.text_key == "lab.workQueue.expectedOutcome")
    );
    assert_eq!(report.report.targets[1].measured, 0.01);
    // Event wire tags are checked by the typed reader; a supported generic event is still rejected by the queue.
    let mut typed: LevelSpec = serde_json::from_value(level()).unwrap();
    typed.events = vec![cogore_content::Event::GcPause {
        at: 0.001,
        part: "w0".into(),
        ms: 1.0,
    }];
    let control = host(&serde_json::to_value(typed).unwrap());
    assert!(control.work_queue("{}").is_err());
    let LabSpec::WorkQueue { .. } = control.level().lab.as_ref().unwrap() else {
        panic!("queue source");
    };
}

#[test]
fn fluid_runs_reject_the_lab_only_part() {
    let mut value = level();
    value["lab"] = Value::Null;
    value["targets"] = json!([{"metric":"completionTime","max":1}]);
    let control = host(&value);
    let error = Simulator::with_prices(serde_json::from_str(PRICES).unwrap())
        .run(&control.input("{}").unwrap())
        .unwrap_err();
    assert!(error.to_string().contains("queue.work"), "{error}");
}

#[test]
fn report_identity_uses_the_same_checked_input_binding_as_the_named_view() {
    let value = level();
    let control = host(&value);
    let first = control.run_lab("{}").unwrap();
    assert_eq!(
        first.hash,
        control
            .run_lab(&json!({"lab":value["lab"]}).to_string())
            .unwrap()
            .hash
    );
    let mut prices: Value = serde_json::from_str(PRICES).unwrap();
    // A price outside this board still changes the bound table identity.
    prices["items"]["unused-proof-item"] = prices["items"]["queue.rabbit"].clone();
    let other = ControlSession::load(&value.to_string(), &prices.to_string(), "1").unwrap();
    assert_eq!(first.report, other.run_lab("{}").unwrap().report);
    assert_ne!(first.hash, other.run_lab("{}").unwrap().hash);
    let input = control.input("{}").unwrap();
    let data = cogore_sim::resources::Resources::builtin();
    let mut changed = (*data).clone();
    let mut unused = changed.catalog.parts["queue.rabbit"].clone();
    unused.id = "queue.unused-proof".into();
    changed.catalog.parts.insert(unused.id.clone(), unused);
    let engine = Simulator::new(
        changed.catalog,
        changed.protocols,
        changed.network,
        changed.prices,
    );
    let other = engine.run(&input).unwrap();
    assert_eq!(first.report, other.report);
    assert_ne!(first.hash, other.hash);
}

#[test]
fn queue_host_requires_exact_simulation_and_price_versions() {
    for version in ["1", "1.0.0", "999.0.0"] {
        let mut value = level();
        value["simVersion"] = json!(version);
        assert!(host(&value).work_queue("{}").is_err());
    }
    let mut input = host(&level()).input("{}").unwrap();
    input.level.price_table = "other-prices".into();
    assert!(
        Simulator::with_prices(serde_json::from_str(PRICES).unwrap())
            .run(&input)
            .is_err()
    );
}

#[test]
fn final_timestamp_fault_uses_the_queue_horizon_and_retains_its_future_pause() {
    let mut value = level();
    value["time"] = json!({"ticks":1000,"tickSeconds":0.001});
    value["events"] = serde_json::to_value(vec![cogore_content::Event::Fail {
        at: 1.0,
        part: Some("w0".into()),
        zone: None,
        duration: Some(0.043),
    }])
    .unwrap();
    let control = host(&value);
    let mut queue = control.work_queue("{}").unwrap();
    queue.finish().unwrap();
    assert_eq!(queue.time_ms(), 1000);
    assert_eq!(queue.view().result.workers[0].paused_until_ms, 1043);
    assert_eq!(queue.view().result.trace.last().unwrap().event.at_ms, 1000);
    assert!(queue.view().result.pass);
}

#[test]
fn native_queue_rejects_a_board_from_another_price_table() {
    let mut input = host(&level()).input("{}").unwrap();
    input.board.price_table = "other-prices".into();
    assert!(
        Simulator::with_prices(serde_json::from_str(PRICES).unwrap())
            .run(&input)
            .is_err()
    );
}
