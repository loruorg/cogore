#![cfg(feature = "labs")]
//! Real private frame projection proof. No public host or WASM mount is used.
use cogore_content::{EthernetForward, HardwareProfile, Medium, PhysicsCatalog, Ps, path::*};
use cogore_sim::resources;
use cogore_sim::{
    SIM_VERSION, SimInput, SimOptions, TestReport, VisualBudget, geo, physical_timing,
};
use serde_json::{Value, json};

#[allow(dead_code)]
#[path = "../src/labs/path/answer.rs"]
mod answer;
#[allow(dead_code)]
#[path = "../src/labs/path/bind_board.rs"]
mod bind_board;
#[path = "../src/labs/path/build_choice.rs"]
#[allow(dead_code, unused_imports)]
mod build_choice;
#[allow(dead_code)]
#[path = "../src/canonical_hash.rs"]
mod canonical_hash;
#[allow(dead_code)]
#[path = "../src/labs/path/compile_bulk.rs"]
mod compile_bulk;
#[allow(dead_code)]
#[path = "../src/labs/path/compile_design.rs"]
mod compile_design;
#[allow(dead_code)]
#[path = "../src/labs/path/compile_frames.rs"]
mod compile_frames;
#[allow(dead_code)]
#[path = "../src/labs/path/compile_geometry.rs"]
mod compile_geometry;
#[allow(dead_code)]
#[path = "../src/labs/path/compile_resources.rs"]
mod compile_resources;
#[path = "../../content/src/path/validate_controls.rs"]
mod controls;
#[allow(dead_code)]
#[path = "../src/labs/path/fork.rs"]
mod fork;
#[path = "../../content/src/path/validate_graph.rs"]
mod graph;
#[allow(dead_code)]
#[path = "../src/labs/path/header.rs"]
mod header;
#[allow(dead_code)]
#[path = "../src/labs/path/identity.rs"]
mod identity;
#[allow(dead_code)]
#[path = "../src/labs/path/input.rs"]
mod input;
#[allow(dead_code)]
#[path = "../src/labs/path/output.rs"]
mod output;
#[allow(dead_code)]
#[path = "../src/labs/path/part_map.rs"]
mod part_map;
#[path = "../src/labs/path/scenario.rs"]
#[allow(dead_code, unused_imports)]
mod scenario;
#[path = "../src/labs/path/training.rs"]
#[allow(dead_code, unused_imports)]
mod training;
#[path = "../../content/src/path/validate_workload.rs"]
mod workload;
use compile_geometry as geometry;
use input::{PreparationTarget, PreparedPathRun, prepare_sandbox};

#[allow(dead_code)]
#[path = "../src/labs/path/alpha_cost.rs"]
mod alpha_cost;
#[path = "../src/labs/path/project_frames.rs"]
mod project_frames;
#[allow(dead_code)]
#[path = "../src/labs/path/runtime_frames.rs"]
mod runtime_frames;
use project_frames::{Detail, FrameProjection};
use runtime_frames::{FrameSession, FrameSnapshot, RunStatus};

fn catalog() -> PhysicsCatalog {
    let mut value: Value = serde_json::from_str(include_str!(
        "../../../packages/content/catalog/physics.json"
    ))
    .unwrap();
    value["profiles"] = json!([
        {"kind":"ethernetPort","id":"source","rateBps":400000000000_u64,"fixedPs":"0","forward":{"kind":"source"}},
        {"kind":"ethernetPort","id":"sf","rateBps":400000000000_u64,"fixedPs":"0","forward":{"kind":"storeAndForward"}},
        {"kind":"ethernetPort","id":"ct","rateBps":400000000000_u64,"fixedPs":"0","forward":{"kind":"cutThrough","headerReadBytes":64}},
        {"kind":"rawPort","id":"raw","rateBps":8000000000000_u64,"fixedPs":"0"},
        {"kind":"pcie","id":"pcie","generation":"gen5","laneRateBps":32000000000_u64,"codingDataBits":128,"codingWireBits":130,"fixedPs":"0"},
        {"kind":"deviceDelay","id":"zero","fixedPs":"0"},
        {"kind":"deviceDelay","id":"ten","fixedPs":"10"},
        {"kind":"deviceDelay","id":"fast","fixedPs":"100000"},
        {"kind":"deviceDelay","id":"slow","fixedPs":"100000000"}
    ]);
    PhysicsCatalog::parse_json(&value.to_string()).unwrap()
}
fn fixture(catalog: &PhysicsCatalog, hops: usize, profile: &str, bytes: u64) -> Value {
    let mut value = json!({"kind":"path","schema":1,"physics":{"version":catalog.version,"sha256":physics_catalog_hash(catalog).unwrap()},
        "horizonPs":"1000000000","nodes":[{"id":"a","device":{"kind":"endpoint"}},{"id":"b","device":{"kind":"endpoint"}}],
        "distances":[],"geometries":[{"kind":"length","id":"g","lengthUm":0}],"resources":[],"segments":[],"routes":[],
        "pathSets":[{"id":"set","bindings":[{"slot":"forward","routeId":"route"}]}],
        "workload":{"kind":"oneWay","routeSlot":"forward","message":{"kind":"ethernetFrame","bytes":bytes},"releasePs":"0"},"controls":[]});
    let mut actions = Vec::new();
    for at in 0..hops {
        let name = format!("r{at}");
        let (from, to) = if at % 2 == 0 { ("a", "b") } else { ("b", "a") };
        value["resources"].as_array_mut().unwrap().push(json!({"kind":"ethernetEgress","id":name,"ownerNode":from,"port":name,"profileId":if at==0{"source"}else{profile},"mtuPayloadBytes":1500,"queue":{"capacityBytes":4096,"maxFrames":16}}));
        value["segments"].as_array_mut().unwrap().push(json!({"kind":"wire","id":name,"from":from,"to":to,"resourceId":name,"geometryId":"g","medium":"vacuum"}));
        actions.push(name);
    }
    value["routes"] = json!([{"id":"route","segments":actions}]);
    value
}
fn burst(value: &mut Value, count: u64, interval: u64) {
    let message = value["workload"]["message"].clone();
    value["workload"] = json!({"kind":"burst","sources":[{"id":"source","routeSlot":"forward","message":message,"count":count,"firstReleasePs":"0","intervalPs":interval.to_string()}]});
}
fn rate(catalog: &mut PhysicsCatalog, id: &str, bps: u64) {
    for row in &mut catalog.profiles {
        match row {
            HardwareProfile::EthernetPort {
                id: at, rate_bps, ..
            }
            | HardwareProfile::RawPort {
                id: at, rate_bps, ..
            } if at == id => *rate_bps = bps,
            _ => {}
        }
    }
}
fn delay(value: &mut Value, after: usize, id: &str, profile: &str) {
    let actions = value["routes"][0]["segments"].as_array().unwrap();
    let node = if after == 0 {
        "a"
    } else {
        let previous = actions[after - 1].as_str().unwrap();
        value["segments"]
            .as_array()
            .unwrap()
            .iter()
            .find(|row| row["id"] == previous)
            .unwrap()["to"]
            .as_str()
            .unwrap()
    }
    .to_owned();
    value["segments"].as_array_mut().unwrap().push(json!({"kind":"delay","id":id,"from":node,"to":node,"delay":{"kind":"device","profileId":profile}}));
    value["routes"][0]["segments"]
        .as_array_mut()
        .unwrap()
        .insert(after, json!(id));
}

fn fan_in(catalog: &PhysicsCatalog, count: usize, interval: u64) -> Value {
    let mut value = fixture(catalog, 1, "sf", 1500);
    value["horizonPs"] = json!("2000000000");
    value["nodes"] = json!([{"id":"hub","device":{"kind":"endpoint"}},{"id":"sink","device":{"kind":"endpoint"}}]);
    value["resources"] = json!([{"kind":"ethernetEgress","id":"shared","ownerNode":"hub","port":"out","profileId":"sf","mtuPayloadBytes":1500,"queue":{"capacityBytes":4500,"maxFrames":3}}]);
    value["segments"] = json!([{"kind":"wire","id":"shared","from":"hub","to":"sink","resourceId":"shared","geometryId":"g","medium":"vacuum"}]);
    value["routes"] = json!([]);
    value["pathSets"][0]["bindings"] = json!([]);
    let mut sources = Vec::new();
    for at in 0..count {
        let node = format!("n{at:03}");
        let resource = format!("src{at:03}");
        let route = format!("route{at:03}");
        value["nodes"]
            .as_array_mut()
            .unwrap()
            .push(json!({"id":node,"device":{"kind":"endpoint"}}));
        value["resources"].as_array_mut().unwrap().push(json!({"kind":"ethernetEgress","id":resource,"ownerNode":node,"port":"out","profileId":"source","mtuPayloadBytes":1500,"queue":{"capacityBytes":0,"maxFrames":0}}));
        value["segments"].as_array_mut().unwrap().push(json!({"kind":"wire","id":resource,"from":node,"to":"hub","resourceId":resource,"geometryId":"g","medium":"vacuum"}));
        value["routes"]
            .as_array_mut()
            .unwrap()
            .push(json!({"id":route,"segments":[resource,"shared"]}));
        value["pathSets"][0]["bindings"]
            .as_array_mut()
            .unwrap()
            .push(json!({"slot":route,"routeId":route}));
        sources.push(json!({"id":node,"routeSlot":route,"count":1,"message":{"kind":"ethernetFrame","bytes":1500},"firstReleasePs":(at as u64*interval).to_string(),"intervalPs":"0"}));
    }
    value["workload"] = json!({"kind":"burst","sources":sources});
    value
}

const EMPTY: &[u8] = br#"{"controls":[]}"#;
fn prepared(value: &Value, catalog: &PhysicsCatalog) -> PreparedPathRun {
    prepare_sandbox(
        catalog,
        &serde_json::to_vec(value).unwrap(),
        Count64::new(7),
        EMPTY,
        PreparationTarget::FullRun,
    )
    .unwrap()
}
fn session(run: &PreparedPathRun) -> FrameSession {
    FrameSession::new(run.design().clone(), run.set_index()).unwrap()
}
fn finish(session: &mut FrameSession, chunk: u16) -> FrameSnapshot {
    loop {
        session.step(chunk).unwrap();
        let state = session.snapshot().unwrap();
        if matches!(state.status, RunStatus::AllTerminal | RunStatus::Horizon) {
            return state;
        }
    }
}
fn bytes(value: &impl serde::Serialize) -> Vec<u8> {
    identity::canonical_bytes(value, identity::MAX_OUTPUT_BYTES).unwrap()
}
// Independent sorted JSON oracle. Do not call the native canonical writer here.
fn literal_bytes(value: &Value) -> Vec<u8> {
    let mut value = value.clone();
    value.sort_all_objects();
    serde_json::to_vec(&value).unwrap()
}
fn hash(domain: &[u8], bytes: &[u8]) -> String {
    let mut hash = blake3::Hasher::new();
    hash.update(domain);
    hash.update(bytes);
    hash.finalize().to_hex().to_string()
}
fn value(value: &impl serde::Serialize) -> Value {
    serde_json::to_value(value).unwrap()
}
fn timing(serialization: u64, device: u64) -> Value {
    json!({"propagationPs":"0","serializationPs":serialization.to_string(),"switchingPs":"0","stackPs":"0","queuePs":"0","devicePs":device.to_string(),"computePs":"0","setupPs":"0"})
}
fn terminal(
    projection: &FrameProjection<'_>,
    state: &FrameSnapshot,
    trace: runtime_frames::TraceRows<'_>,
) -> Value {
    let full = projection
        .result(state, trace, Detail::Full)
        .unwrap()
        .unwrap();
    let summary = projection
        .result(state, trace, Detail::Summary)
        .unwrap()
        .unwrap();
    let full = value(&full);
    let summary = value(&summary);
    assert_eq!(bytes(&full["identity"]), bytes(&summary["identity"]));
    assert_eq!(full["resultHash"], summary["resultHash"]);
    let identity = literal_bytes(&full["identity"]);
    assert_eq!(bytes(&full["identity"]), identity);
    assert_eq!(
        full["resultHash"],
        hash(b"cogore/path/result/v1\0", &identity)
    );
    let pending = output::PathPendingIdentity::FrameEvents(projection.pending(state).unwrap());
    assert_eq!(
        full["identity"]["pendingStateHash"],
        hash(b"cogore/path/pending/v1\0", &bytes(&pending))
    );
    full
}

#[test]
fn every_cursor_matches_scrub_and_each_chunk_matches_full_bytes_before_hashes() {
    let catalog = catalog();
    let mut source = fixture(&catalog, 2, "ct", 1500);
    burst(&mut source, 3, 100);
    delay(&mut source, 1, "wait", "ten");
    let run = prepared(&source, &catalog);
    let projection = FrameProjection::new(&run).unwrap();
    let mut engine = session(&run);
    let mut states = vec![engine.snapshot().unwrap()];
    loop {
        engine.step(1).unwrap();
        states.push(engine.snapshot().unwrap());
        if states.last().unwrap().complete {
            break;
        }
    }
    let final_state = states.last().unwrap();
    let expected = terminal(&projection, final_state, engine.trace_rows());
    for state in states {
        let scrub = engine.scrub(state.cursor).unwrap();
        assert_eq!(
            bytes(&projection.observation(&state).unwrap()),
            bytes(&projection.observation(&scrub).unwrap())
        );
        let first = output::PathPendingIdentity::FrameEvents(projection.pending(&state).unwrap());
        let second = output::PathPendingIdentity::FrameEvents(projection.pending(&scrub).unwrap());
        assert_eq!(bytes(&first), bytes(&second));
        assert_eq!(
            identity::pending_hash(&first).unwrap(),
            identity::pending_hash(&second).unwrap()
        );
        let count = engine
            .trace_rows()
            .partition_point(|row| row.cursor <= state.cursor);
        let timeline = projection
            .trace(&state, engine.trace_rows(), 0..count)
            .unwrap();
        assert_eq!(timeline.observed_records as usize, count);
        assert!(
            timeline
                .records
                .iter()
                .all(|row| row.cursor <= state.cursor && row.time_ps <= state.time_ps)
        );
        assert!(
            projection
                .trace(&state, engine.trace_rows(), 0..count + 1)
                .is_err()
        );
        let observation = value(&projection.observation(&state).unwrap());
        for key in ["pass", "resultHash", "pendingStateHash"] {
            assert!(observation.get(key).is_none());
        }
        if !state.complete {
            assert!(
                projection
                    .result(&state, engine.trace_rows(), Detail::Full)
                    .unwrap()
                    .is_none()
            );
        }
    }
    for chunk in [1, 2, 3, 7, 32, 128, 256] {
        let mut replay = session(&run);
        let state = finish(&mut replay, chunk);
        let result = terminal(&projection, &state, replay.trace_rows());
        assert_eq!(bytes(&expected), bytes(&result));
        assert_eq!(expected["resultHash"], result["resultHash"]);
    }
}

#[test]
fn literal_64_byte_output_keeps_1440_tail_and_1680_port_free() {
    let catalog = catalog();
    let run = prepared(&fixture(&catalog, 1, "sf", 64), &catalog);
    let projection = FrameProjection::new(&run).unwrap();
    let mut engine = session(&run);
    let mut tail = None;
    loop {
        engine.step(1).unwrap();
        let state = engine.snapshot().unwrap();
        if state.time_ps.get() == 1440 && state.messages[0].latency_ps.is_some() {
            tail = Some(state.clone());
        }
        if state.complete {
            break;
        }
    }
    let tail = tail.unwrap();
    assert!(!tail.complete);
    assert!(
        projection
            .result(&tail, engine.trace_rows(), Detail::Full)
            .unwrap()
            .is_none()
    );
    let pending = value(&projection.pending(&tail).unwrap());
    assert_eq!(
        pending["visits"][0]["portFreeAt"],
        json!({"numerator":"1680","denominator":"1"})
    );
    assert_eq!(
        pending["visits"][0]["txTailAt"],
        json!({"numerator":"1440","denominator":"1"})
    );
    assert_eq!(pending["visits"][0]["occupancyBits"], "672");
    let state = engine.snapshot().unwrap();
    let full = terminal(&projection, &state, engine.trace_rows());
    let expected_resource = json!({"resourceId":"r0","offeredFrames":"1","admittedFrames":"1","droppedFrames":"0","queuedFrames":"0","inServiceFrames":"0","serviceCompletedFrames":"1","offeredReservationBytes":"64","droppedReservationBytes":"0","queuedReservationBytes":"0","inServiceReservationBytes":"0","serviceCompletedReservationBytes":"64","tailsSentFrames":"1","tailsReceivedFrames":"1","inPropagationFrames":"0","tailsSentBytes":"64","tailsReceivedBytes":"64","inPropagationBytes":"0","wireOccupancyBitsCompleted":"672","wireOccupancyBitsInService":"0"});
    let expected_message = json!({"pathSetId":"set","messageIndex":0,"releasePs":"0","outcome":"completed","terminalPs":"1440","latencyPs":"1440","criticalPath":timing(1440,0)});
    let expected_pending = json!({"kind":"frameEvents","inputHash":run.input_hash(),"pathSetId":"set","timePs":"1680","nextSerial":"5","messages":[expected_message],"frames":[{"messageIndex":0,"frameIndex":0,"leg":"oneWay","outcome":"delivered","nextActionIndex":1,"criticalPath":timing(1440,0)}],"queues":[{"resourceId":"r0","waiting":[]}],"resources":[expected_resource],"visits":[],"events":[]});
    let actual_pending =
        output::PathPendingIdentity::FrameEvents(projection.pending(&state).unwrap());
    let expected_bytes = literal_bytes(&expected_pending);
    assert_eq!(bytes(&actual_pending), expected_bytes);
    let pending_hash = hash(b"cogore/path/pending/v1\0", &expected_bytes);
    let expected_identity = json!({"schema":1,"inputHash":run.input_hash(),"pathSetId":"set","model":"frameEvents","complete":true,"pass":true,"stopReason":"allTerminal","observedUntilPs":"1680","totals":{"scheduledMessages":"1","notReleasedMessages":"0","releasedMessages":"1","completedMessages":"1","failedMessages":"0","pendingMessages":"0","logicalPayloadBytes":"0","logicalCompleteFrameBytes":"64"},"messages":[expected_message],"resources":{"kind":"frameEvents","rows":[expected_resource]},"pendingStateHash":pending_hash});
    assert_eq!(bytes(&full["identity"]), literal_bytes(&expected_identity));
    assert_eq!(
        full["resultHash"],
        hash(
            b"cogore/path/result/v1\0",
            &literal_bytes(&expected_identity)
        )
    );
    let visit = json!({"messageIndex":0,"frameIndex":0,"actionIndex":0});
    let queue = json!({"reservationBytes":0,"frames":0});
    let timeline = json!({"observedRecords":6,"records":[
        {"index":0,"cursor":1,"timePs":"0","action":{"kind":"release","messageIndex":0}},
        {"index":1,"cursor":2,"timePs":"0","action":{"kind":"transmitStart","resourceId":"r0","visit":visit},"queue":queue},
        {"index":2,"cursor":3,"timePs":"1440","action":{"kind":"transmitTail","resourceId":"r0","visit":visit},"queue":queue},
        {"index":3,"cursor":4,"timePs":"1440","action":{"kind":"receiveTail","resourceId":"r0","visit":visit},"queue":queue},
        {"index":4,"cursor":4,"timePs":"1440","action":{"kind":"completed","messageIndex":0}},
        {"index":5,"cursor":5,"timePs":"1680","action":{"kind":"portFree","resourceId":"r0","visit":visit},"queue":queue}
    ]});
    let expected_full = json!({"detail":"full","kind":"single","identity":expected_identity,
        "resultHash":hash(b"cogore/path/result/v1\0",&literal_bytes(&expected_identity)),"timeline":timeline});
    assert_eq!(bytes(&full), literal_bytes(&expected_full));
}

#[test]
fn literal_1500_byte_store_and_cut_through_latencies_and_terms() {
    let catalog = catalog();
    for (profile, latency) in [("sf", 60320), ("ct", 31600)] {
        let run = prepared(&fixture(&catalog, 2, profile, 1500), &catalog);
        let projection = FrameProjection::new(&run).unwrap();
        let mut engine = session(&run);
        let state = finish(&mut engine, 1);
        let result = terminal(&projection, &state, engine.trace_rows());
        let message = &result["identity"]["messages"][0];
        assert_eq!(message["latencyPs"], latency.to_string());
        assert_eq!(
            bytes(&message["criticalPath"]),
            literal_bytes(&timing(latency, 0))
        );
        for row in result["identity"]["resources"]["rows"].as_array().unwrap() {
            assert_eq!(row["wireOccupancyBitsCompleted"], "12160");
        }
    }
}

#[test]
fn queues_keep_fifo_unused_resources_and_compiled_message_frame_keys() {
    let catalog = catalog();
    let mut source = fixture(&catalog, 1, "sf", 64);
    source["resources"][0]["mtuPayloadBytes"] = json!(46);
    source["workload"]["message"] = json!({"kind":"payload","bytes":92});
    burst(&mut source, 2, 0);
    let mut unused = source["resources"][0].clone();
    unused["id"] = json!("idle");
    unused["port"] = json!("idle");
    source["resources"].as_array_mut().unwrap().push(unused);
    let mut idle_segment = source["segments"][0].clone();
    idle_segment["id"] = json!("idle");
    idle_segment["resourceId"] = json!("idle");
    source["segments"]
        .as_array_mut()
        .unwrap()
        .push(idle_segment);
    let run = prepared(&source, &catalog);
    let projection = FrameProjection::new(&run).unwrap();
    let mut engine = session(&run);
    let mut seen = false;
    loop {
        engine.step(1).unwrap();
        let state = engine.snapshot().unwrap();
        let pending = value(&projection.pending(&state).unwrap());
        assert_eq!(pending["resources"][0]["resourceId"], "idle");
        assert_eq!(pending["resources"][0]["offeredFrames"], "0");
        if pending["queues"][1]["waiting"].as_array().unwrap().len() == 3 {
            assert_eq!(
                pending["queues"][1]["inService"],
                json!({"messageIndex":0,"frameIndex":0,"actionIndex":0})
            );
            assert_eq!(
                pending["queues"][1]["waiting"],
                json!([{"messageIndex":0,"frameIndex":1,"actionIndex":0},{"messageIndex":1,"frameIndex":0,"actionIndex":0},{"messageIndex":1,"frameIndex":1,"actionIndex":0}])
            );
            seen = true;
        }
        if state.complete {
            terminal(&projection, &state, engine.trace_rows());
            break;
        }
    }
    assert!(seen);
}

#[test]
fn mixed_and_all_drop_results_wait_for_physical_drain() {
    let catalog = catalog();
    for all_drop in [false, true] {
        let mut source = fixture(&catalog, 1, "sf", 64);
        source["resources"][0]["queue"] = json!({"capacityBytes":0,"maxFrames":0});
        if all_drop {
            source["resources"][0]["mtuPayloadBytes"] = json!(46);
            source["workload"]["message"] = json!({"kind":"payload","bytes":92});
        } else {
            burst(&mut source, 2, 0);
        }
        let run = prepared(&source, &catalog);
        let projection = FrameProjection::new(&run).unwrap();
        let mut engine = session(&run);
        let mut saw_drop = false;
        loop {
            engine.step(1).unwrap();
            let state = engine.snapshot().unwrap();
            if state.totals.failed_messages > 0 && !state.complete {
                saw_drop = true;
                assert!(
                    projection
                        .result(&state, engine.trace_rows(), Detail::Summary)
                        .unwrap()
                        .is_none()
                );
                let pending = projection.pending(&state).unwrap();
                assert!(!pending.visits.is_empty());
                assert!(!pending.events.is_empty());
            }
            if state.complete {
                let result = terminal(&projection, &state, engine.trace_rows());
                let id = &result["identity"];
                assert_eq!(id["pass"], false);
                assert_eq!(id["complete"], true);
                assert_eq!(id["totals"]["failedMessages"], "1");
                assert_eq!(
                    id["totals"]["completedMessages"],
                    if all_drop { "0" } else { "1" }
                );
                assert_eq!(id["resources"]["rows"][0]["tailsReceivedFrames"], "1");
                assert_eq!(id["observedUntilPs"], "1680");
                assert!(
                    id["messages"]
                        .as_array()
                        .unwrap()
                        .iter()
                        .filter(|m| m["outcome"] == "dropped")
                        .all(|m| m.get("latencyPs").is_none())
                );
                break;
            }
        }
        assert!(saw_drop);
    }
}

#[test]
fn scheduled_delays_and_late_tail_after_downstream_drop_remain_in_pending_output() {
    let catalog = catalog();
    let mut source = fan_in(&catalog, 2, 0);
    source["resources"][0]["profileId"] = json!("ct");
    source["resources"][0]["queue"] = json!({"capacityBytes":0,"maxFrames":0});
    for at in 0..2 {
        let name = format!("delay{at}");
        source["segments"].as_array_mut().unwrap().push(json!({"kind":"delay","id":name,"from":"hub","to":"hub","delay":{"kind":"device","profileId":"ten"}}));
        source["routes"][at]["segments"]
            .as_array_mut()
            .unwrap()
            .insert(1, json!(name));
    }
    source["horizonPs"] = json!("2000");
    let run = prepared(&source, &catalog);
    let projection = FrameProjection::new(&run).unwrap();
    let mut engine = session(&run);
    let mut scheduled = false;
    loop {
        engine.step(1).unwrap();
        let state = engine.snapshot().unwrap();
        let pending = value(&projection.pending(&state).unwrap());
        for visit in pending["visits"].as_array().unwrap() {
            if visit["kind"] == "delay" && visit["state"] == "scheduled" {
                scheduled = true;
                assert!(visit.get("tailAt").is_none());
                assert!(visit.get("headerAt").is_none());
            }
        }
        if state.status == RunStatus::Horizon {
            break;
        }
    }
    assert!(scheduled);
    let state = engine.snapshot().unwrap();
    let pending = value(&projection.pending(&state).unwrap());
    assert_eq!(pending["messages"][1]["outcome"], "dropped");
    let delays: Vec<_> = pending["visits"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|v| v["kind"] == "delay")
        .collect();
    assert_eq!(delays.len(), 2);
    assert_eq!(
        delays[1]["key"],
        json!({"messageIndex":1,"frameIndex":0,"actionIndex":1})
    );
    assert_eq!(
        delays[1]["tailAt"],
        json!({"numerator":"30170","denominator":"1"})
    );
    assert!(pending["events"].as_array().unwrap().iter().any(|e|e["timePs"]=="30170"&&e["action"]==json!({"kind":"delayComplete","segmentId":"delay1","visit":{"messageIndex":1,"frameIndex":0,"actionIndex":1}})));
    let result = terminal(&projection, &state, engine.trace_rows());
    assert_eq!(result["identity"]["complete"], false);
    assert_eq!(result["identity"]["stopReason"], "horizon");
}

#[test]
fn exact_fractional_times_are_not_replaced_with_their_equal_integer_ceiling() {
    let mut catalog = catalog();
    rate(&mut catalog, "source", 1000000000000000);
    rate(&mut catalog, "ct", 1000000000000000);
    if let HardwareProfile::EthernetPort { forward, .. } = &mut catalog.profiles[2] {
        *forward = EthernetForward::CutThrough {
            header_read_bytes: 14,
        };
    }
    let mut source = fixture(&catalog, 2, "ct", 64);
    delay(&mut source, 1, "d0", "zero");
    delay(&mut source, 2, "d1", "ten");
    let run = prepared(&source, &catalog);
    let projection = FrameProjection::new(&run).unwrap();
    let mut engine = session(&run);
    let mut seen = false;
    loop {
        engine.step(1).unwrap();
        let state = engine.snapshot().unwrap();
        let pending = value(&projection.pending(&state).unwrap());
        for visit in pending["visits"].as_array().unwrap() {
            if visit["key"]["actionIndex"] == 3 {
                assert_eq!(
                    visit["upstreamHeaderAt"],
                    json!({"numerator":"1272","denominator":"125"})
                );
                assert_eq!(
                    visit["upstreamTailAt"],
                    json!({"numerator":"1322","denominator":"125"})
                );
                seen = true;
            }
        }
        if state.complete {
            let result = terminal(&projection, &state, engine.trace_rows());
            assert_eq!(result["identity"]["messages"][0]["latencyPs"], "12");
            break;
        }
    }
    assert!(seen);
}

#[test]
fn one_hundred_source_fan_in_has_96_drops_and_keeps_all_physical_tails() {
    let mut catalog = catalog();
    rate(&mut catalog, "sf", 1000000000);
    let run = prepared(&fan_in(&catalog, 100, 0), &catalog);
    let projection = FrameProjection::new(&run).unwrap();
    let mut engine = session(&run);
    let state = finish(&mut engine, 1);
    let result = terminal(&projection, &state, engine.trace_rows());
    assert_eq!(result["identity"]["totals"]["failedMessages"], "96");
    assert_eq!(result["identity"]["totals"]["completedMessages"], "4");
    let rows = result["identity"]["resources"]["rows"].as_array().unwrap();
    assert_eq!(rows[0]["resourceId"], "shared");
    assert_eq!(rows[0]["droppedFrames"], "96");
    assert_eq!(
        rows.iter()
            .filter(|r| r["resourceId"].as_str().unwrap().starts_with("src"))
            .map(|r| r["tailsReceivedFrames"]
                .as_str()
                .unwrap()
                .parse::<u64>()
                .unwrap())
            .sum::<u64>(),
        100
    );
    let trace = result["timeline"]["records"].as_array().unwrap();
    let first = trace
        .iter()
        .position(|r| r["action"]["kind"] == "dropped")
        .unwrap();
    assert!(trace[first + 1..].iter().any(
        |r| r["action"]["kind"] == "receiveTail" && r["action"]["visit"]["messageIndex"] == 99
    ));
    assert!(
        trace
            .iter()
            .any(|r| r["queue"] == json!({"reservationBytes":4500,"frames":3}))
    );
}

#[test]
fn metal_fifty_delay_chain_has_literal_1004000000_ps_and_no_queue_rows() {
    let catalog = catalog();
    let mut source = fixture(&catalog, 1, "sf", 1);
    source["resources"] = json!([]);
    source["segments"] = json!([]);
    source["routes"][0]["segments"] = json!([]);
    source["workload"]["message"] = json!({"kind":"raw","bytes":1});
    source["horizonPs"] = json!("2000000000");
    for at in 0..50 {
        delay(
            &mut source,
            at,
            &format!("d{at}"),
            if at < 40 { "fast" } else { "slow" },
        );
    }
    let run = prepared(&source, &catalog);
    let projection = FrameProjection::new(&run).unwrap();
    let mut engine = session(&run);
    let state = finish(&mut engine, 1);
    let result = terminal(&projection, &state, engine.trace_rows());
    assert_eq!(state.cursor, 101);
    assert_eq!(result["identity"]["messages"][0]["latencyPs"], "1004000000");
    assert_eq!(
        bytes(&result["identity"]["messages"][0]["criticalPath"]),
        literal_bytes(&timing(0, 1004000000))
    );
    assert_eq!(result["identity"]["resources"]["rows"], json!([]));
    let pending = projection.pending(&state).unwrap();
    assert!(pending.queues.is_empty());
    assert!(pending.visits.is_empty());
    assert_eq!(
        result["timeline"]["records"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|r| r["action"]["kind"] == "delayComplete")
            .count(),
        50
    );
}

#[test]
fn design_set_and_trace_boundary_mismatches_fail_before_output() {
    let catalog = catalog();
    let source = fixture(&catalog, 1, "sf", 64);
    let run = prepared(&source, &catalog);
    let projection = FrameProjection::new(&run).unwrap();
    let mut engine = session(&run);
    let state = finish(&mut engine, 1);
    let mut other = source.clone();
    other["workload"]["releasePs"] = json!("1");
    let other = prepared(&other, &catalog);
    let mut alien = session(&other);
    let alien = finish(&mut alien, 1);
    assert!(projection.observation(&alien).is_err());
    assert!(projection.pending(&alien).is_err());
    assert!(
        projection
            .result(&alien, engine.trace_rows(), Detail::Full)
            .is_err()
    );
    let mut multi = source.clone();
    multi["pathSets"]
        .as_array_mut()
        .unwrap()
        .push(json!({"id":"other","bindings":[{"slot":"forward","routeId":"route"}]}));
    multi["comparison"] = json!({"leftPathSetId":"set","rightPathSetId":"other","metric":"oneWay"});
    let first_id = PathId::new("set").unwrap();
    let other_id = PathId::new("other").unwrap();
    let multi_raw = serde_json::to_vec(&multi).unwrap();
    let first = prepare_sandbox(
        &catalog,
        &multi_raw,
        Count64::new(7),
        EMPTY,
        PreparationTarget::OpenSet(&first_id),
    )
    .unwrap();
    let second = prepare_sandbox(
        &catalog,
        &multi_raw,
        Count64::new(7),
        EMPTY,
        PreparationTarget::OpenSet(&other_id),
    )
    .unwrap();
    let mut second_session = session(&second);
    let second_state = finish(&mut second_session, 1);
    assert!(
        FrameProjection::new(&first)
            .unwrap()
            .pending(&second_state)
            .is_err()
    );
    let mut bulk = source.clone();
    bulk["pathSets"][0]["bindings"] = json!([]);
    bulk["workload"] = json!({"kind":"pipeline","stages":[{"id":"compute","compute":{"kind":"fixed","durationPs":"7"}}],"microbatches":2,"firstReleasePs":"0"});
    let bulk = prepared(&bulk, &catalog);
    assert!(FrameProjection::new(&bulk).is_err());
    let mut altered = state.clone();
    altered.path_set_id = PathId::new("other").unwrap();
    assert!(projection.pending(&altered).is_err());
    altered = state.clone();
    altered.resources[0].resource_id = PathId::new("other").unwrap();
    assert!(projection.observation(&altered).is_err());
    let mut trace = engine.trace_rows().to_vec();
    trace[0].index = 4;
    assert!(
        projection
            .trace(&state, runtime_frames::TraceRows::Slice(&trace), 0..1)
            .is_err()
    );
    trace = engine.trace_rows().to_vec();
    trace[0].message_index = 100;
    assert!(
        projection
            .trace(&state, runtime_frames::TraceRows::Slice(&trace), 0..1)
            .is_err()
    );
    trace = engine.trace_rows().to_vec();
    trace[0].time_ps = Ps::new(999999);
    assert!(
        projection
            .trace(&state, runtime_frames::TraceRows::Slice(&trace), 0..1)
            .is_err()
    );
    let early = engine.scrub(1).unwrap();
    assert!(
        projection
            .trace(&early, engine.trace_rows(), 0..engine.trace_rows().len())
            .is_err()
    );
    assert_eq!(
        projection
            .trace(&early, engine.trace_rows(), 0..1)
            .unwrap()
            .observed_records,
        1
    );
}

#[test]
fn future_messages_and_both_horizon_service_propagation_phases_are_kept() {
    let catalog = catalog();
    let mut future = fixture(&catalog, 1, "sf", 64);
    burst(&mut future, 2, 10000);
    let future = prepared(&future, &catalog);
    let future_projection = FrameProjection::new(&future).unwrap();
    let mut future_session = session(&future);
    future_session.step(1).unwrap();
    let state = future_session.snapshot().unwrap();
    let pending = value(&future_projection.pending(&state).unwrap());
    assert_eq!(pending["messages"][1]["outcome"], "notReleased");
    assert!(pending["messages"][1].get("terminalPs").is_none());
    assert_eq!(pending["frames"][1]["outcome"], "notReleased");
    assert!(
        future_projection
            .result(&state, future_session.trace_rows(), Detail::Full)
            .unwrap()
            .is_none()
    );
    for horizon in [1500, 2000] {
        let mut source = fixture(&catalog, 1, "sf", 64);
        source["geometries"][0]["lengthUm"] = json!(1000000);
        source["horizonPs"] = json!(horizon.to_string());
        let run = prepared(&source, &catalog);
        let projection = FrameProjection::new(&run).unwrap();
        let mut engine = session(&run);
        let state = finish(&mut engine, 1);
        let pending = value(&projection.pending(&state).unwrap());
        assert_eq!(
            pending["visits"][0]["state"],
            if horizon == 1500 {
                "serviceAndPropagation"
            } else {
                "propagation"
            }
        );
        assert_eq!(pending["resources"][0]["tailsSentFrames"], "1");
        assert_eq!(pending["resources"][0]["tailsReceivedFrames"], "0");
        assert_eq!(pending["resources"][0]["inPropagationFrames"], "1");
        let result = terminal(&projection, &state, engine.trace_rows());
        assert_eq!(result["identity"]["complete"], false);
        assert_eq!(result["identity"]["totals"]["notReleasedMessages"], "0");
        let path = &result["identity"]["messages"][0]["criticalPath"];
        assert_eq!(path["serializationPs"], "1440");
        assert_eq!(path["propagationPs"], (horizon - 1440).to_string());
        assert_eq!(path["setupPs"], "0");
    }
}

#[test]
fn rtt_request_response_keys_and_reply_delay_are_projected_without_a_setup_cost() {
    let catalog = catalog();
    let mut source = fixture(&catalog, 2, "sf", 64);
    source["routes"] = json!([{"id":"route","segments":["r0"]},{"id":"reverse","segments":["r1"]}]);
    source["pathSets"][0]["bindings"]
        .as_array_mut()
        .unwrap()
        .push(json!({"slot":"reverse","routeId":"reverse"}));
    source["workload"] = json!({"kind":"rtt","requestSlot":"forward","responseSlot":"reverse","request":{"kind":"payload","bytes":1},"response":{"kind":"payload","bytes":0},"replyDelayPs":"10","releasePs":"0"});
    let run = prepared(&source, &catalog);
    let projection = FrameProjection::new(&run).unwrap();
    let mut engine = session(&run);
    let mut reply = false;
    loop {
        engine.step(1).unwrap();
        let state = engine.snapshot().unwrap();
        let pending = value(&projection.pending(&state).unwrap());
        assert_eq!(pending["frames"][0]["leg"], "request");
        assert_eq!(pending["frames"][1]["leg"], "response");
        assert_eq!(pending["frames"][1]["frameIndex"], 1);
        reply |= pending["events"].as_array().unwrap().iter().any(|e| {
            e["action"] == json!({"kind":"replyRelease","messageIndex":0}) && e["timePs"] == "1450"
        });
        if state.complete {
            let result = terminal(&projection, &state, engine.trace_rows());
            assert_eq!(result["identity"]["messages"][0]["latencyPs"], "2890");
            assert_eq!(
                bytes(&result["identity"]["messages"][0]["criticalPath"]),
                literal_bytes(&timing(2880, 10))
            );
            break;
        }
    }
    assert!(reply);
}

#[test]
fn geometry_and_fixed_cost_terms_remain_separate_and_sum_to_latency() {
    let mut catalog = catalog();
    if let HardwareProfile::EthernetPort { fixed_ps, .. } = &mut catalog.profiles[0] {
        *fixed_ps = Ps::new(7);
    }
    let mut source = fixture(&catalog, 1, "sf", 64);
    source["distances"] = json!([{"kind":"literal","id":"d","distanceUm":0}]);
    source["geometries"][0] = json!({"kind":"satelliteChain","id":"g","distanceId":"d","altitudeMm":1000,"links":1,"zigzagPpm":1000000,"forwardPsPerSatellite":"3"});
    delay(&mut source, 0, "before", "ten");
    delay(&mut source, 2, "after", "ten");
    let run = prepared(&source, &catalog);
    let projection = FrameProjection::new(&run).unwrap();
    let mut engine = session(&run);
    let state = finish(&mut engine, 1);
    let result = terminal(&projection, &state, engine.trace_rows());
    let message = &result["identity"]["messages"][0];
    assert_eq!(message["latencyPs"], "8145");
    assert_eq!(
        bytes(&message["criticalPath"]),
        literal_bytes(
            &json!({"propagationPs":"6672","serializationPs":"1440","switchingPs":"6","stackPs":"0","queuePs":"0","devicePs":"27","computePs":"0","setupPs":"0"})
        )
    );
}

#[test]
fn borrowed_open_and_each_step_match_full_snapshot_bytes_for_frame_edge_cases() {
    let catalog = catalog();
    let mut cases = Vec::new();
    for profile in ["sf", "ct"] {
        for size in [64, 1500] {
            for hops in [1, 3] {
                let mut source = fixture(&catalog, hops, profile, size);
                cases.push(source.clone());
                burst(&mut source, 5, 0);
                cases.push(source.clone());
                source["horizonPs"] = json!("1");
                cases.push(source);
            }
        }
    }
    cases.push(fan_in(&catalog, 8, 0));
    let mut delayed = fixture(&catalog, 2, "ct", 1500);
    delay(&mut delayed, 0, "pause", "ten");
    cases.push(delayed);
    let mut future = fixture(&catalog, 1, "sf", 64);
    future["horizonPs"] = json!("10000");
    future["workload"]["releasePs"] = json!("2");
    cases.push(future);
    for source in cases {
        let run = prepared(&source, &catalog);
        let projection = FrameProjection::new(&run).unwrap();
        let mut engine = session(&run);
        let initial = engine.snapshot().unwrap();
        assert_eq!(
            bytes(&projection.observation_live(&engine).unwrap()),
            bytes(&projection.observation(&initial).unwrap())
        );
        for _ in 0..512 {
            let step = engine.step(1).unwrap();
            let state = engine.snapshot().unwrap();
            let range = step.first_trace..step.first_trace + step.trace_count;
            let (timeline, observation) =
                projection.step_output_live(&engine, range.clone()).unwrap();
            assert_eq!(
                bytes(&timeline),
                bytes(
                    &projection
                        .trace(&state, engine.trace_rows(), range)
                        .unwrap()
                )
            );
            assert_eq!(
                bytes(&observation),
                bytes(&projection.observation(&state).unwrap())
            );
            let encoded_trace = identity::stream::bytes(identity::MAX_OUTPUT_BYTES, |writer| {
                let mut object = identity::stream::Object::new(writer)?;
                projection.trace_fields(
                    state.cursor,
                    state.time_ps,
                    engine.trace_rows(),
                    &mut object,
                )?;
                object.finish()
            })
            .unwrap();
            assert_eq!(
                encoded_trace,
                bytes(
                    &projection
                        .trace(&state, engine.trace_rows(), 0..engine.trace_rows().len())
                        .unwrap()
                )
            );
            let expected_pending = bytes(&projection.pending(&state).unwrap());
            assert_eq!(
                bytes(&projection.pending_live(&engine).unwrap()),
                expected_pending
            );
            let replay = engine.replay_at(state.cursor).unwrap();
            assert_eq!(
                bytes(&projection.pending_live(&replay).unwrap()),
                expected_pending
            );
            for detail in [Detail::Full, Detail::Summary] {
                assert_eq!(
                    bytes(&projection.result_live(&engine, detail).unwrap()),
                    bytes(
                        &projection
                            .result(&state, engine.trace_rows(), detail)
                            .unwrap()
                    )
                );
            }
            assert_eq!(engine.snapshot().unwrap(), state);
            if matches!(step.status, RunStatus::AllTerminal | RunStatus::Horizon) {
                assert_eq!(engine.scrub(state.cursor).unwrap(), state);
                break;
            }
        }
        assert!(matches!(
            engine.snapshot().unwrap().status,
            RunStatus::AllTerminal | RunStatus::Horizon
        ));
    }
}

#[test]
fn borrowed_output_rejects_foreign_design_and_unobserved_trace_ranges() {
    let catalog = catalog();
    let source = fixture(&catalog, 1, "sf", 64);
    let run = prepared(&source, &catalog);
    let projection = FrameProjection::new(&run).unwrap();
    let mut changed = source.clone();
    changed["workload"]["releasePs"] = json!("1");
    let foreign = prepared(&changed, &catalog);
    let foreign = session(&foreign);
    assert!(projection.observation_live(&foreign).is_err());
    assert!(projection.pending_live(&foreign).is_err());
    assert!(projection.result_live(&foreign, Detail::Full).is_err());
    assert!(projection.step_output_live(&foreign, 0..0).is_err());
    let mut engine = session(&run);
    assert!(projection.step_output_live(&engine, 0..1).is_err());
    let state = engine.snapshot().unwrap();
    assert_eq!(engine.snapshot().unwrap(), state);
    let step = engine.step(1).unwrap();
    let after = engine.snapshot().unwrap();
    assert!(
        projection
            .step_output_live(
                &engine,
                step.first_trace + step.trace_count + 1..step.first_trace + step.trace_count + 1
            )
            .is_err()
    );
    assert_eq!(engine.snapshot().unwrap(), after);
}

mod live_allocation {
    use std::{
        alloc::{GlobalAlloc, Layout, System},
        cell::Cell,
    };
    thread_local! {
        static ENABLED: Cell<bool> = const { Cell::new(false) };
        static LIVE: Cell<isize> = const { Cell::new(0) };
        static PEAK: Cell<usize> = const { Cell::new(0) };
    }
    struct Measured;
    fn record(bytes: isize) {
        if ENABLED.try_with(Cell::get).unwrap_or(false) {
            LIVE.with(|live| {
                live.set(live.get() + bytes);
                PEAK.with(|peak| peak.set(peak.get().max(live.get().max(0) as usize)));
            });
        }
    }
    unsafe impl GlobalAlloc for Measured {
        unsafe fn alloc(&self, l: Layout) -> *mut u8 {
            let p = unsafe { System.alloc(l) };
            if !p.is_null() {
                record(l.size() as isize);
            }
            p
        }
        unsafe fn dealloc(&self, p: *mut u8, l: Layout) {
            record(-(l.size() as isize));
            unsafe { System.dealloc(p, l) }
        }
        unsafe fn realloc(&self, p: *mut u8, l: Layout, n: usize) -> *mut u8 {
            let out = unsafe { System.realloc(p, l, n) };
            if !out.is_null() {
                record(n as isize - l.size() as isize);
            }
            out
        }
    }
    #[global_allocator]
    static ALLOCATOR: Measured = Measured;
    pub fn peak<T>(f: impl FnOnce() -> T) -> (usize, T) {
        struct Stop;
        impl Drop for Stop {
            fn drop(&mut self) {
                ENABLED.set(false);
            }
        }
        LIVE.set(0);
        PEAK.set(0);
        ENABLED.set(true);
        let guard = Stop;
        let result = f();
        let peak = PEAK.get();
        drop(guard);
        (peak, result)
    }
}

#[test]
fn borrowed_output_does_not_allocate_a_visit_table_for_the_fixed_frame_history_shape() {
    let catalog = catalog();
    let ids: Vec<_> = (0..63).map(|i| format!("delay{i}")).collect();
    let source = json!({"kind":"path","schema":1,"physics":{"version":catalog.version,"sha256":physics_catalog_hash(&catalog).unwrap()},"horizonPs":"1000000",
        "nodes":[{"id":"a","device":{"kind":"endpoint"}}],"distances":[],"geometries":[],"resources":[],
        "segments":ids.iter().map(|id|json!({"kind":"delay","id":id,"from":"a","to":"a","delay":{"kind":"device","profileId":"ten"}})).collect::<Vec<_>>(),
        "routes":[{"id":"route","segments":ids}],"pathSets":[{"id":"main","bindings":[{"slot":"send","routeId":"route"}]}],
        "workload":{"kind":"burst","sources":[{"id":"burst","routeSlot":"send","message":{"kind":"raw","bytes":1},"count":1024,"firstReleasePs":"0","intervalPs":"0"}]},"controls":[]});
    let run = prepared(&source, &catalog);
    let mut engine = session(&run);
    eprintln!(
        "frame array storage at open (name, live bytes, capacity bytes): {:?}",
        engine.storage_for_test()
    );
    let (open_peak, live) = live_allocation::peak(|| {
        FrameProjection::new(&run)
            .unwrap()
            .observation_live(&engine)
            .unwrap()
    });
    let state = engine.snapshot().unwrap();
    assert_eq!(state.frames.len(), 1024);
    assert_eq!(state.visits.len(), 64512);
    assert_eq!(
        bytes(&live),
        bytes(
            &FrameProjection::new(&run)
                .unwrap()
                .observation(&state)
                .unwrap()
        )
    );
    assert!(
        open_peak < 1_048_576,
        "borrowed open allocated {open_peak} bytes"
    );
    let step = engine.step(256).unwrap();
    let (step_peak, output) = live_allocation::peak(|| {
        FrameProjection::new(&run)
            .unwrap()
            .step_output_live(
                &engine,
                step.first_trace..step.first_trace + step.trace_count,
            )
            .unwrap()
    });
    let state = engine.snapshot().unwrap();
    let projection = FrameProjection::new(&run).unwrap();
    assert_eq!(
        bytes(&output.0),
        bytes(
            &projection
                .trace(
                    &state,
                    engine.trace_rows(),
                    step.first_trace..step.first_trace + step.trace_count
                )
                .unwrap()
        )
    );
    assert_eq!(
        bytes(&output.1),
        bytes(&projection.observation(&state).unwrap())
    );
    assert!(
        step_peak < 1_048_576,
        "borrowed step allocated {step_peak} bytes"
    );
    loop {
        if matches!(engine.step(256).unwrap().status, RunStatus::AllTerminal) {
            break;
        }
    }
    assert_eq!(engine.trace_rows().len(), 131072);
    eprintln!(
        "frame array storage at terminal (name, live bytes, capacity bytes): {:?}",
        engine.storage_for_test()
    );
    let (terminal_peak, terminal) = live_allocation::peak(|| {
        FrameProjection::new(&run)
            .unwrap()
            .step_output_live(
                &engine,
                engine.trace_rows().len()..engine.trace_rows().len(),
            )
            .unwrap()
    });
    assert_eq!(terminal.1.cursor, 130048);
    assert!(
        terminal_peak < 1_048_576,
        "borrowed terminal step allocated {terminal_peak} bytes"
    );
    let (pending_peak, pending) = live_allocation::peak(|| {
        FrameProjection::new(&run)
            .unwrap()
            .pending_live(&engine)
            .unwrap()
    });
    let snapshot = engine.snapshot().unwrap();
    assert_eq!(
        bytes(&pending),
        bytes(&projection.pending(&snapshot).unwrap())
    );
    assert!(
        pending_peak < 2_097_152,
        "borrowed pending allocated {pending_peak} bytes"
    );
    let (summary_peak, summary) = live_allocation::peak(|| {
        FrameProjection::new(&run)
            .unwrap()
            .result_live(&engine, Detail::Summary)
            .unwrap()
    });
    assert_eq!(
        bytes(&summary),
        bytes(
            &projection
                .result(&snapshot, engine.trace_rows(), Detail::Summary)
                .unwrap()
        )
    );
    assert!(
        summary_peak < 4_194_304,
        "borrowed summary allocated {summary_peak} bytes"
    );
    eprintln!(
        "borrowed terminal frame output scratch: pending={pending_peak}, summary={summary_peak} bytes; accepted state and reply encoding are separate"
    );
    eprintln!("borrowed terminal frame projection scratch: {terminal_peak} bytes");
    eprintln!(
        "borrowed frame projection scratch: open={open_peak}, step={step_peak} bytes; this excludes accepted/candidate state and is not total-memory acceptance"
    );
}
