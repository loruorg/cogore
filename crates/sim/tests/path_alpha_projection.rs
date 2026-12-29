#![cfg(feature = "labs")]
//! Real private alpha projection proof. No public host or WASM mount is used.
use cogore_content::{EthernetForward, HardwareProfile, Medium, PhysicsCatalog, path::*};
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
#[path = "../src/labs/path/project_alpha.rs"]
mod project_alpha;
#[allow(dead_code)]
#[path = "../src/labs/path/runtime_alpha.rs"]
mod runtime_alpha;
use project_alpha::{AlphaProjection, Detail};
use runtime_alpha::{AlphaSession, AlphaSnapshot, RunStatus};

fn catalog(rate: u64) -> PhysicsCatalog {
    let mut value: Value = serde_json::from_str(include_str!(
        "../../../packages/content/catalog/physics.json"
    ))
    .unwrap();
    value["profiles"] = json!([
        {"kind":"rawPort","id":"raw.port","rateBps":rate*8,"fixedPs":"0"},
        {"kind":"rawPort","id":"raw.slow","rateBps":400_000_000_000_u64,"fixedPs":"0"},
        {"kind":"deviceDelay","id":"delay.five","fixedPs":"5"},
        {"kind":"gpu","id":"gpu.test","hbmCapacityBytes":80_000_000_000_u64,"hbmBytesPerSecond":3_350_000_000_000_u64,
         "peerBytesPerSecond":rate,"peerTotalBytesPerSecond":rate*2,"transferFixedPs":"0",
         "precisions":[{"precision":"bf16","operationsPerSecond":1_000_000_000_000_u64}]}
    ]);
    PhysicsCatalog::parse_json(&value.to_string()).unwrap()
}

fn ring(catalog: &PhysicsCatalog, size: usize, bytes: u64, alpha: u64) -> Value {
    let mut resources = Vec::new();
    let mut segments = Vec::new();
    let mut routes = Vec::new();
    let mut bindings = Vec::new();
    let mut edges = Vec::new();
    for from in 0..size {
        let to = (from + 1) % size;
        resources.push(json!({"kind":"rawEgress","id":format!("r{from}"),"ownerNode":format!("g{from}"),"port":"out","profileId":"raw.port","queue":{"capacityBytes":0,"maxFrames":0}}));
        segments.push(json!({"kind":"wire","id":format!("s{from}"),"from":format!("g{from}"),"to":format!("g{to}"),"resourceId":format!("r{from}"),"geometryId":"length","medium":"vacuum"}));
        routes.push(json!({"id":format!("route{from}"),"segments":[format!("s{from}")]}));
        bindings.push(json!({"slot":format!("slot{from}"),"routeId":format!("route{from}")}));
        edges.push(json!({"fromNode":format!("g{from}"),"toNode":format!("g{to}"),"routeSlot":format!("slot{from}")}));
    }
    let ids: Vec<_> = (0..size).map(|n| format!("g{n}")).collect();
    json!({"kind":"path","schema":1,"physics":{"version":catalog.version,"sha256":physics_catalog_hash(catalog).unwrap()},
        "horizonPs":"3600000000000000","nodes":ids.iter().map(|id|json!({"id":id,"device":{"kind":"gpu","profileId":"gpu.test"}})).collect::<Vec<_>>(),
        "distances":[],"geometries":[{"kind":"length","id":"length","lengthUm":0}],
        "resources":resources,"segments":segments,"routes":routes,"pathSets":[{"id":"set","bindings":bindings}],
        "workload":{"kind":"allReduce","collective":{"participants":ids,"tensorBytes":bytes,
            "links":{"kind":"ring","order":ids,"edges":edges,"alphaPs":alpha.to_string()}},"releasePs":"0"},"controls":[]})
}

fn pipeline(catalog: &PhysicsCatalog, batches: u64, durations: &[u64]) -> Value {
    let mut value = ring(catalog, durations.len().max(2), 2, 0);
    let mut stages = Vec::new();
    let mut bindings = Vec::new();
    for (at, duration) in durations.iter().enumerate() {
        let mut stage = json!({"id":format!("stage{at}"),"compute":{"kind":"fixed","durationPs":duration.to_string()}});
        if at + 1 < durations.len() {
            stage["output"] = json!({"routeSlot":format!("slot{at}"),"bytes":1});
            bindings.push(json!({"slot":format!("slot{at}"),"routeId":format!("route{at}")}));
        }
        stages.push(stage);
    }
    value["pathSets"][0]["bindings"] = json!(bindings);
    value["workload"] =
        json!({"kind":"pipeline","microbatches":batches,"firstReleasePs":"0","stages":stages});
    value
}

fn add_slow_hop(value: &mut Value, from: usize) {
    let target = value["segments"][from]["to"].clone();
    let nic = format!("nic{from}");
    let resource = format!("net{from}");
    let segment = format!("wire{from}");
    value["segments"][from]["to"] = json!(nic);
    value["nodes"]
        .as_array_mut()
        .unwrap()
        .push(json!({"id":nic,"device":{"kind":"nic"}}));
    value["resources"].as_array_mut().unwrap().push(json!({"kind":"rawEgress","id":resource,
        "ownerNode":nic,"port":"out","profileId":"raw.slow","queue":{"capacityBytes":0,"maxFrames":0}}));
    value["segments"]
        .as_array_mut()
        .unwrap()
        .push(json!({"kind":"wire","id":segment,
        "from":nic,"to":target,"resourceId":resource,"geometryId":"length","medium":"vacuum"}));
    value["routes"][from]["segments"]
        .as_array_mut()
        .unwrap()
        .push(json!(segment));
}
fn node(n: usize) -> String {
    format!("g{n}")
}
fn edge(from: usize, to: usize) -> Value {
    json!({"fromNode":node(from),"toNode":node(to),"routeSlot":format!("slot_{from}_{to}")})
}
fn tree(ids: &[usize], alpha: u64) -> Value {
    let mut reduce = Vec::new();
    let mut broadcast = Vec::new();
    for power in 0..ids.len().ilog2() {
        let step = 1usize << power;
        for base in (0..ids.len()).step_by(step * 2) {
            reduce.push(edge(ids[base + step], ids[base]));
            broadcast.push(edge(ids[base], ids[base + step]));
        }
    }
    json!({"kind":"tree","order":ids.iter().map(|&n| node(n)).collect::<Vec<_>>(),"reduceEdges":reduce,"broadcastEdges":broadcast,"alphaPs":alpha.to_string()})
}

fn topology(value: &mut Value, edges: &[(usize, usize)]) {
    let mut resources = Vec::new();
    let mut segments = Vec::new();
    let mut routes = Vec::new();
    let mut bindings = Vec::new();
    for &(from, to) in edges {
        let id = format!("{from}_{to}");
        resources.push(json!({"kind":"rawEgress","id":format!("r_{id}"),"ownerNode":node(from),"port":format!("p_{to}"),"profileId":"raw.port","queue":{"capacityBytes":0,"maxFrames":0}}));
        segments.push(json!({"kind":"wire","id":format!("s_{id}"),"from":node(from),"to":node(to),"resourceId":format!("r_{id}"),"geometryId":"length","medium":"vacuum"}));
        routes.push(json!({"id":format!("route_{id}"),"segments":[format!("s_{id}")]}));
        bindings.push(json!({"slot":format!("slot_{id}"),"routeId":format!("route_{id}")}));
    }
    value["resources"] = json!(resources);
    value["segments"] = json!(segments);
    value["routes"] = json!(routes);
    value["pathSets"] = json!([{"id":"set","bindings":bindings}]);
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
fn session(run: &PreparedPathRun) -> AlphaSession {
    AlphaSession::new(run.design().clone(), run.set_index()).unwrap()
}
fn finish(session: &mut AlphaSession, chunk: u16) -> AlphaSnapshot {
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
fn timing(compute: u64, serialization: u64, setup: u64) -> Value {
    json!({"propagationPs":"0","serializationPs":serialization.to_string(),"switchingPs":"0","stackPs":"0","queuePs":"0","devicePs":"0","computePs":compute.to_string(),"setupPs":setup.to_string()})
}
fn terminal(
    projection: &AlphaProjection<'_>,
    state: &AlphaSnapshot,
    trace: &[runtime_alpha::Trace],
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
    let pending = output::PathPendingIdentity::AlphaBeta(projection.pending(state).unwrap());
    let encoded_pending = identity::stream::bytes(identity::MAX_OUTPUT_BYTES, |writer| {
        let mut object = identity::stream::Object::new(writer)?;
        projection.pending_fields(state, &mut object)?;
        object.finish()
    })
    .unwrap();
    assert_eq!(encoded_pending, bytes(&pending));
    let encoded_trace = identity::stream::bytes(identity::MAX_OUTPUT_BYTES, |writer| {
        let mut object = identity::stream::Object::new(writer)?;
        projection.trace_fields(state.cursor, state.time_ps, trace, &mut object)?;
        object.finish()
    })
    .unwrap();
    assert_eq!(encoded_trace, bytes(&full["timeline"]));

    assert_eq!(
        full["identity"]["pendingStateHash"],
        hash(b"cogore/path/pending/v1\0", &bytes(&pending))
    );
    full
}

fn compute_only(catalog: &PhysicsCatalog, batches: u64, duration: u64) -> Value {
    let mut source = pipeline(catalog, batches, &[duration]);
    source["resources"] = json!([]);
    source["segments"] = json!([{"kind":"delay","id":"unused","from":"g0","to":"g0","delay":{"kind":"device","profileId":"delay.five"}}]);
    source["routes"] = json!([{"id":"unused","segments":["unused"]}]);
    source
}

#[test]
fn every_cursor_restores_and_scrubs_to_identical_bytes_without_changing_the_live_event() {
    let catalog = catalog(3_000_000_000_000);
    let run = prepared(&pipeline(&catalog, 3, &[1, 5]), &catalog);
    let projection = AlphaProjection::new(&run).unwrap();
    let mut engine = session(&run);
    let mut history = Vec::new();
    loop {
        let before = engine.snapshot().unwrap();
        history.push(before.clone());
        let mut restored =
            AlphaSession::restore(run.design().clone(), run.set_index(), &before).unwrap();
        let first = output::PathPendingIdentity::AlphaBeta(projection.pending(&before).unwrap());
        let second = output::PathPendingIdentity::AlphaBeta(
            projection.pending(&restored.snapshot().unwrap()).unwrap(),
        );
        assert_eq!(bytes(&first), bytes(&second));
        let encoded = identity::stream::bytes(identity::MAX_OUTPUT_BYTES, |writer| {
            let mut object = identity::stream::Object::new(writer)?;
            projection.pending_fields(&before, &mut object)?;
            object.finish()
        })
        .unwrap();
        assert_eq!(encoded, bytes(&first));

        assert_eq!(
            identity::pending_hash(&first).unwrap(),
            identity::pending_hash(&second).unwrap()
        );
        let observation = value(&projection.observation(&before).unwrap());
        for key in ["pass", "resultHash", "pendingStateHash"] {
            assert!(observation.get(key).is_none());
        }
        if before.status == RunStatus::AllTerminal {
            break;
        }
        assert!(
            projection
                .result(&before, engine.trace(), Detail::Summary)
                .unwrap()
                .is_none()
        );
        assert_eq!(engine.step(1).unwrap(), restored.step(1).unwrap());
        assert_eq!(
            bytes(&projection.pending(&engine.snapshot().unwrap()).unwrap()),
            bytes(&projection.pending(&restored.snapshot().unwrap()).unwrap())
        );
        assert_eq!(engine.trace(), restored.trace());
    }
    let final_state = engine.snapshot().unwrap();
    let expected = terminal(&projection, &final_state, engine.trace());
    for state in history {
        let scrub = engine.scrub(state.cursor).unwrap();
        assert_eq!(
            bytes(&projection.observation(&state).unwrap()),
            bytes(&projection.observation(&scrub).unwrap())
        );
        assert_eq!(
            bytes(&projection.pending(&state).unwrap()),
            bytes(&projection.pending(&scrub).unwrap())
        );
        let count = engine
            .trace()
            .partition_point(|row| row.cursor <= state.cursor);
        let trace = projection.trace(&state, engine.trace(), 0..count).unwrap();
        assert_eq!(trace.observed_records as usize, count);
        assert!(
            projection
                .trace(&state, engine.trace(), 0..count + 1)
                .is_err()
        );
    }
    assert_eq!(engine.snapshot().unwrap(), final_state);
    for chunk in 1..=256 {
        let mut repeat = session(&run);
        let state = finish(&mut repeat, chunk);
        let actual = terminal(&projection, &state, repeat.trace());
        assert_eq!(bytes(&expected), bytes(&actual));
        assert_eq!(expected["resultHash"], actual["resultHash"]);
    }
}

#[test]
fn current_scrub_keeps_replay_bytes_hashes_and_next_events_after_rejected_reads() {
    fn pending_bytes(projection: &AlphaProjection<'_>, state: &AlphaSnapshot) -> Vec<u8> {
        identity::stream::bytes(identity::MAX_OUTPUT_BYTES, |writer| {
            let mut object = identity::stream::Object::new(writer)?;
            projection.pending_fields(state, &mut object)?;
            object.finish()
        })
        .unwrap()
    }
    let physics = catalog(3_000_000_000_000);
    let mut horizon = pipeline(&physics, 2, &[10]);
    horizon["horizonPs"] = json!("5");
    let mut zero_work = compute_only(&physics, 3, 1);
    zero_work["workload"]["stages"][0]["compute"] = json!({
        "kind":"gpuDecode", "participants":["g0"], "precision":"bf16",
        "weightBytesPerParticipant":0, "operationsPerParticipant":"0"
    });
    for source in [
        ring(&physics, 3, 3, 1),
        pipeline(&physics, 3, &[1, 5]),
        zero_work,
        horizon,
    ] {
        let input = prepared(&source, &physics);
        let projection = AlphaProjection::new(&input).unwrap();
        let mut engine = session(&input);
        let mut control = session(&input);
        let mut history = Vec::new();
        loop {
            let before = engine.snapshot().unwrap();
            // A new runtime plus exact replay is independent of the scrub shortcut.
            let replay =
                AlphaSession::restore(input.design().clone(), input.set_index(), &before).unwrap();
            let replay = replay.snapshot().unwrap();
            let expected = pending_bytes(&projection, &replay);
            let actual = engine.scrub(before.cursor).unwrap();
            assert_eq!(pending_bytes(&projection, &actual), expected);
            let owned =
                output::PathPendingIdentity::AlphaBeta(projection.pending(&actual).unwrap());
            assert_eq!(bytes(&owned), expected);
            assert_eq!(
                identity::pending_hash(&owned).unwrap().as_str(),
                hash(b"cogore/path/pending/v1\0", &expected)
            );
            assert_eq!(
                bytes(&projection.observation(&actual).unwrap()),
                bytes(&projection.observation(&replay).unwrap())
            );
            for limit in [0, expected.len() - 1] {
                assert!(
                    identity::stream::bytes(limit, |writer| {
                        let mut object = identity::stream::Object::new(writer)?;
                        projection.pending_fields(&actual, &mut object)?;
                        object.finish()
                    })
                    .is_err()
                );
            }
            assert!(engine.scrub(before.cursor + 1).is_err());
            for (cursor, old) in &history {
                assert_eq!(
                    pending_bytes(&projection, &engine.scrub(*cursor).unwrap()),
                    *old
                );
            }
            assert_eq!(engine.snapshot().unwrap(), before);
            history.push((before.cursor, expected));
            let first_trace = engine.trace().len();
            let next = engine.step(1).unwrap();
            assert_eq!(next, control.step(1).unwrap());
            let after = engine.snapshot().unwrap();
            let control_state = control.snapshot().unwrap();
            assert_eq!(
                pending_bytes(&projection, &after),
                pending_bytes(&projection, &control_state)
            );
            assert_eq!(
                bytes(
                    &projection
                        .trace(&after, engine.trace(), first_trace..engine.trace().len())
                        .unwrap()
                ),
                bytes(
                    &projection
                        .trace(
                            &control_state,
                            control.trace(),
                            first_trace..control.trace().len()
                        )
                        .unwrap()
                )
            );
            if matches!(before.status, RunStatus::AllTerminal | RunStatus::Horizon) {
                break;
            }
        }
    }
}

#[test]
fn compute_only_has_literal_full_and_pending_bytes_and_no_resource_or_setup_work() {
    let catalog = catalog(1_000_000_000_000);
    let run = prepared(&compute_only(&catalog, 1, 5), &catalog);
    let projection = AlphaProjection::new(&run).unwrap();
    let mut engine = session(&run);
    let state = finish(&mut engine, 1);
    let message = json!({"pathSetId":"set","messageIndex":0,"releasePs":"0","outcome":"completed","terminalPs":"5","latencyPs":"5","criticalPath":timing(5,0,0)});
    let ratio = |n| json!({"numerator":format!("{n}"),"denominator":"1"});
    let expected_pending = json!({"kind":"alphaBeta","inputHash":run.input_hash(),"pathSetId":"set","timePs":"5","nextSerial":"3","messages":[message],"resources":[],"tasks":[{"taskIndex":0,"messageIndex":0,"status":"completed","remainingDependencies":0,"readyAt":ratio(0),"startAt":ratio(0),"finishAt":ratio(5),"criticalPath":timing(5,0,0)}],"events":[]});
    let actual_pending =
        output::PathPendingIdentity::AlphaBeta(projection.pending(&state).unwrap());
    let expected_bytes = literal_bytes(&expected_pending);
    assert_eq!(bytes(&actual_pending), expected_bytes);
    let pending_hash = hash(b"cogore/path/pending/v1\0", &expected_bytes);
    assert_eq!(
        identity::pending_hash(&actual_pending).unwrap().as_str(),
        pending_hash
    );
    let expected_identity = json!({"schema":1,"inputHash":run.input_hash(),"pathSetId":"set","model":"alphaBeta","complete":true,"pass":true,"stopReason":"allTerminal","observedUntilPs":"5","totals":{"scheduledMessages":"1","notReleasedMessages":"0","releasedMessages":"1","completedMessages":"1","failedMessages":"0","pendingMessages":"0","logicalPayloadBytes":"0","logicalCompleteFrameBytes":"0"},"messages":[message],"resources":{"kind":"alphaBeta","rows":[]},"pendingStateHash":pending_hash});
    let expected_trace = json!({"observedRecords":4,"records":[
        {"index":0,"cursor":1,"timePs":"0","action":{"kind":"release","messageIndex":0}},
        {"index":1,"cursor":2,"timePs":"0","action":{"kind":"computeStart","taskIndex":0,"messageIndex":0}},
        {"index":2,"cursor":3,"timePs":"5","action":{"kind":"computeComplete","taskIndex":0,"messageIndex":0}},
        {"index":3,"cursor":3,"timePs":"5","action":{"kind":"completed","messageIndex":0}}
    ]});
    let expected_full = json!({"detail":"full","kind":"single","identity":expected_identity,"resultHash":hash(b"cogore/path/result/v1\0",&literal_bytes(&expected_identity)),"timeline":expected_trace});
    let actual = value(
        &projection
            .result(&state, engine.trace(), Detail::Full)
            .unwrap()
            .unwrap(),
    );
    assert_eq!(bytes(&actual), literal_bytes(&expected_full));
    assert_eq!(
        actual["resultHash"],
        hash(
            b"cogore/path/result/v1\0",
            &literal_bytes(&expected_identity)
        )
    );
    terminal(&projection, &state, engine.trace());
}

#[test]
fn eight_gpu_ring_has_literal_3930888889_ps_and_resource_hops_do_not_multiply_logical_bytes() {
    let catalog = catalog(450_000_000_000);
    for slow in [false, true] {
        let mut source = ring(&catalog, 8, 1_000_000_000, 3_000_000);
        if slow {
            add_slow_hop(&mut source, 3);
        }
        let run = prepared(&source, &catalog);
        let projection = AlphaProjection::new(&run).unwrap();
        let mut engine = session(&run);
        let state = finish(&mut engine, 1);
        let result = terminal(&projection, &state, engine.trace());
        let identity = &result["identity"];
        assert_eq!(
            identity["messages"][0]["latencyPs"],
            if slow { "35042000000" } else { "3930888889" }
        );
        assert_eq!(
            identity["messages"][0]["criticalPath"],
            timing(0, if slow { 35000000000 } else { 3888888889 }, 42000000)
        );
        assert_eq!(identity["totals"]["logicalPayloadBytes"], "14000000000");
        assert_eq!(identity["totals"]["logicalCompleteFrameBytes"], "0");
        for row in identity["resources"]["rows"].as_array().unwrap() {
            assert_eq!(row["completedTransfers"], "14");
            assert_eq!(row["plannedBytes"], "1750000000");
            assert_eq!(row["startedBytes"], "1750000000");
            assert_eq!(row["completedBytes"], "1750000000");
            assert_eq!(
                row["completedServicePs"],
                if row["resourceId"] == "net3" {
                    json!({"numerator":"35000000000","denominator":"1"})
                } else {
                    json!({"numerator":"35000000000","denominator":"9"})
                }
            );
        }
        for kind in ["collectivePhaseStart", "collectivePhaseComplete"] {
            assert_eq!(
                result["timeline"]["records"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .filter(|row| row["action"]["kind"] == kind)
                    .count(),
                14
            );
        }
    }
}

#[test]
fn full_buffer_tree_has_literal_36_ps_and_reverse_broadcast_order() {
    let catalog = catalog(1_000_000_000_000);
    let mut source = ring(&catalog, 4, 8, 1);
    topology(
        &mut source,
        &[(1, 0), (3, 2), (2, 0), (0, 2), (0, 1), (2, 3)],
    );
    let mut links = tree(&[0, 1, 2, 3], 1);
    links["reduceEdges"].as_array_mut().unwrap().reverse();
    links["broadcastEdges"].as_array_mut().unwrap().reverse();
    source["workload"]["collective"]["links"] = links;
    let run = prepared(&source, &catalog);
    let projection = AlphaProjection::new(&run).unwrap();
    let mut engine = session(&run);
    let state = finish(&mut engine, 1);
    let result = terminal(&projection, &state, engine.trace());
    assert_eq!(result["identity"]["messages"][0]["latencyPs"], "36");
    assert_eq!(
        result["identity"]["messages"][0]["criticalPath"],
        timing(0, 32, 4)
    );
    assert_eq!(result["identity"]["totals"]["logicalPayloadBytes"], "48");
    let rows = result["timeline"]["records"].as_array().unwrap();
    let starts: Vec<_> = rows
        .iter()
        .filter(|r| r["action"]["kind"] == "bulkTransferStart")
        .map(|r| (r["action"]["taskIndex"].clone(), r["timePs"].clone()))
        .collect();
    assert_eq!(
        starts,
        vec![
            (json!(0), json!("0")),
            (json!(1), json!("0")),
            (json!(3), json!("9")),
            (json!(5), json!("18")),
            (json!(7), json!("27")),
            (json!(8), json!("27"))
        ]
    );
}

#[test]
fn pipeline_reuses_operations_but_counts_each_microbatch_transfer_once() {
    let catalog = catalog(1_000_000_000_000);
    for (batches, durations, expected, last) in [
        (3, vec![1, 5], vec![7, 12, 17], 17),
        (4, vec![9, 9, 9, 10], vec![40, 50, 60, 70], 70),
    ] {
        let run = prepared(&pipeline(&catalog, batches, &durations), &catalog);
        let projection = AlphaProjection::new(&run).unwrap();
        let mut engine = session(&run);
        let state = finish(&mut engine, 17);
        let result = terminal(&projection, &state, engine.trace());
        let messages = result["identity"]["messages"].as_array().unwrap();
        assert_eq!(
            messages
                .iter()
                .map(|m| m["latencyPs"].as_str().unwrap().parse::<u64>().unwrap())
                .collect::<Vec<_>>(),
            expected
        );
        assert_eq!(result["identity"]["observedUntilPs"], last.to_string());
        assert_eq!(
            result["identity"]["totals"]["logicalPayloadBytes"],
            (batches * (durations.len() as u64 - 1)).to_string()
        );
    }
}

#[test]
fn horizon_reports_elapsed_compute_without_future_completion_or_physical_drops() {
    let catalog = catalog(1_000_000_000_000);
    let mut source = compute_only(&catalog, 2, 10);
    source["horizonPs"] = json!("5");
    let run = prepared(&source, &catalog);
    let projection = AlphaProjection::new(&run).unwrap();
    let mut engine = session(&run);
    let state = finish(&mut engine, 1);
    let pending = value(&projection.pending(&state).unwrap());
    assert_eq!(pending["tasks"][0]["status"], "running");
    assert_eq!(pending["tasks"][1]["status"], "blocked");
    assert_eq!(
        pending["events"],
        json!([{"timePs":"10","exactTime":{"numerator":"10","denominator":"1"},"serial":"3","action":{"kind":"taskComplete","taskIndex":0}}])
    );
    for message in pending["messages"].as_array().unwrap() {
        assert_eq!(message["outcome"], "pending");
        assert!(message.get("terminalPs").is_none());
        assert!(message.get("latencyPs").is_none());
        assert_eq!(message["criticalPath"], timing(5, 0, 0));
    }
    let result = terminal(&projection, &state, engine.trace());
    assert_eq!(result["identity"]["complete"], false);
    assert_eq!(result["identity"]["pass"], false);
    assert_eq!(result["identity"]["stopReason"], "horizon");
    assert_eq!(result["identity"]["totals"]["pendingMessages"], "2");
    assert_eq!(result["identity"]["totals"]["failedMessages"], "0");
}

#[test]
fn horizon_service_counters_count_only_completed_operations_and_keep_setup_separate() {
    let catalog = catalog(1_000_000_000_000);
    let mut source = ring(&catalog, 2, 20, 3);
    source["horizonPs"] = json!("5");
    let run = prepared(&source, &catalog);
    let projection = AlphaProjection::new(&run).unwrap();
    let mut engine = session(&run);
    let state = finish(&mut engine, 1);
    let pending = value(&projection.pending(&state).unwrap());
    assert_eq!(pending["messages"][0]["criticalPath"], timing(0, 2, 3));
    for row in pending["resources"].as_array().unwrap() {
        assert_eq!(row["plannedTransfers"], "2");
        assert_eq!(row["startedTransfers"], "1");
        assert_eq!(row["completedTransfers"], "0");
        assert_eq!(row["startedBytes"], "10");
        assert_eq!(row["completedBytes"], "0");
        assert_eq!(
            row["plannedServicePs"],
            json!({"numerator":"20","denominator":"1"})
        );
        assert_eq!(
            row["completedServicePs"],
            json!({"numerator":"0","denominator":"1"})
        );
    }
    terminal(&projection, &state, engine.trace());
}

#[test]
fn unequal_same_ceiling_times_and_partial_causal_paths_keep_exact_ratios() {
    let mut catalog = catalog(3_000_000_000_000);
    let mut raw = value(&catalog);
    raw["profiles"][1]["rateBps"] = json!(12_000_000_000_000_u64);
    catalog = PhysicsCatalog::parse_json(&raw.to_string()).unwrap();
    let mut source = ring(&catalog, 2, 2, 0);
    add_slow_hop(&mut source, 0);
    let run = prepared(&source, &catalog);
    let projection = AlphaProjection::new(&run).unwrap();
    let mut engine = session(&run);
    let mut seen = false;
    loop {
        engine.step(1).unwrap();
        let state = engine.snapshot().unwrap();
        let pending = value(&projection.pending(&state).unwrap());
        if state.time_ps.get() == 1 {
            let tasks = pending["tasks"].as_array().unwrap();
            if tasks[0].get("finishAt").is_some() && tasks[1].get("finishAt").is_some() {
                assert_eq!(
                    tasks[0]["finishAt"],
                    json!({"numerator":"2","denominator":"3"})
                );
                assert_eq!(
                    tasks[1]["finishAt"],
                    json!({"numerator":"1","denominator":"3"})
                );
                seen = true;
            }
        }
        if state.status == RunStatus::AllTerminal {
            let result = terminal(&projection, &state, engine.trace());
            assert_eq!(result["identity"]["observedUntilPs"], "2");
            assert_eq!(
                pending["tasks"][5]["finishAt"],
                json!({"numerator":"4","denominator":"3"})
            );
            break;
        }
    }
    assert!(seen);
}

#[test]
fn fractional_compute_and_service_use_absolute_causal_ceiling_differences() {
    let mut raw = value(&catalog(3_000_000_000_000));
    raw["profiles"][3]["hbmBytesPerSecond"] = json!(3_000_000_000_000_u64);
    let catalog = PhysicsCatalog::parse_json(&raw.to_string()).unwrap();
    let mut source = pipeline(&catalog, 1, &[1, 1]);
    for index in 0..2 {
        source["workload"]["stages"][index]["compute"] = json!({"kind":"gpuDecode","participants":[format!("g{index}")],"precision":"bf16","weightBytesPerParticipant":1,"operationsPerParticipant":"0"});
    }
    let run = prepared(&source, &catalog);
    let projection = AlphaProjection::new(&run).unwrap();
    let mut engine = session(&run);
    let state = finish(&mut engine, 1);
    let result = terminal(&projection, &state, engine.trace());
    assert_eq!(result["identity"]["messages"][0]["latencyPs"], "1");
    assert_eq!(
        result["identity"]["messages"][0]["criticalPath"],
        timing(1, 0, 0)
    );
    assert_eq!(
        result["identity"]["resources"]["rows"][0]["completedServicePs"],
        json!({"numerator":"1","denominator":"3"})
    );
}

#[test]
fn pcie_collective_has_literal_3047515_over64_finish_and_exact_service() {
    let mut raw = value(&catalog(450_000_000_000));
    raw["profiles"].as_array_mut().unwrap().push(json!({"kind":"pcie","id":"pcie.test","generation":"gen5","laneRateBps":32_000_000_000_u64,"codingDataBits":128,"codingWireBits":130,"fixedPs":"5"}));
    let catalog = PhysicsCatalog::parse_json(&raw.to_string()).unwrap();
    let mut source = ring(&catalog, 2, 3000, 5);
    for at in 0..2 {
        source["resources"][at]["kind"] = json!("pcieEgress");
        source["resources"][at]["profileId"] = json!("pcie.test");
        source["resources"][at]["lanes"] = json!(16);
        let segment = source["segments"][at].as_object_mut().unwrap();
        segment.insert("kind".into(), json!("bus"));
        segment.remove("geometryId");
        segment.remove("medium");
    }
    let run = prepared(&source, &catalog);
    let projection = AlphaProjection::new(&run).unwrap();
    let mut engine = session(&run);
    let state = finish(&mut engine, 1);
    let pending = value(&projection.pending(&state).unwrap());
    assert_eq!(
        pending["tasks"].as_array().unwrap().last().unwrap()["finishAt"],
        json!({"numerator":"3047515","denominator":"64"})
    );
    for row in pending["resources"].as_array().unwrap() {
        assert_eq!(
            row["completedServicePs"],
            json!({"numerator":"3046875","denominator":"64"})
        );
    }
    let result = terminal(&projection, &state, engine.trace());
    assert_eq!(result["identity"]["messages"][0]["latencyPs"], "47618");
    assert_eq!(
        result["identity"]["messages"][0]["criticalPath"]["setupPs"],
        "0"
    );
    assert_eq!(
        result["identity"]["messages"][0]["criticalPath"]["devicePs"],
        "10"
    );
}

#[test]
fn unused_resources_remain_sorted_zero_rows_and_large_release_buckets_keep_unreleased_messages() {
    let catalog = catalog(1_000_000_000_000);
    let run = prepared(&pipeline(&catalog, 1024, &[1]), &catalog);
    let projection = AlphaProjection::new(&run).unwrap();
    let mut engine = session(&run);
    engine.step(256).unwrap();
    let state = engine.snapshot().unwrap();
    let observation = value(&projection.observation(&state).unwrap());
    assert_eq!(observation["status"], "running");
    assert_eq!(observation["totals"]["notReleasedMessages"], "769");
    let pending = value(&projection.pending(&state).unwrap());
    assert!(
        pending["messages"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|m| m["outcome"] == "notReleased")
            .all(|m| m.get("terminalPs").is_none() && m.get("latencyPs").is_none())
    );
    assert!(
        projection
            .result(&state, engine.trace(), Detail::Full)
            .unwrap()
            .is_none()
    );
    for (index, row) in pending["resources"].as_array().unwrap().iter().enumerate() {
        assert_eq!(row["resourceId"], format!("r{index}"));
        for field in [
            "plannedTransfers",
            "startedTransfers",
            "completedTransfers",
            "plannedBytes",
            "startedBytes",
            "completedBytes",
        ] {
            assert_eq!(row[field], "0");
        }
    }
    let state = finish(&mut engine, 256);
    let result = terminal(&projection, &state, engine.trace());
    assert_eq!(result["identity"]["observedUntilPs"], "1024");
}

#[test]
fn foreign_design_set_operation_and_trace_range_are_rejected() {
    let catalog = catalog(1_000_000_000_000);
    let source = pipeline(&catalog, 2, &[1, 5]);
    let run = prepared(&source, &catalog);
    let projection = AlphaProjection::new(&run).unwrap();
    let mut engine = session(&run);
    let state = finish(&mut engine, 1);
    let mut other = source.clone();
    other["workload"]["stages"][0]["compute"]["durationPs"] = json!("2");
    let other = prepared(&other, &catalog);
    let mut alien = session(&other);
    let alien = finish(&mut alien, 1);
    assert!(projection.pending(&alien).is_err());
    assert!(projection.observation(&alien).is_err());
    assert!(
        projection
            .result(&alien, engine.trace(), Detail::Full)
            .is_err()
    );
    let mut multi = source.clone();
    let mut second = multi["pathSets"][0].clone();
    second["id"] = json!("other");
    multi["pathSets"].as_array_mut().unwrap().push(second);
    multi["comparison"] =
        json!({"leftPathSetId":"set","rightPathSetId":"other","metric":"completion"});
    let raw = serde_json::to_vec(&multi).unwrap();
    let first_id = PathId::new("set").unwrap();
    let second_id = PathId::new("other").unwrap();
    let first = prepare_sandbox(
        &catalog,
        &raw,
        Count64::new(7),
        EMPTY,
        PreparationTarget::OpenSet(&first_id),
    )
    .unwrap();
    let second = prepare_sandbox(
        &catalog,
        &raw,
        Count64::new(7),
        EMPTY,
        PreparationTarget::OpenSet(&second_id),
    )
    .unwrap();
    assert!(
        AlphaProjection::new(&first)
            .unwrap()
            .pending(&session(&second).snapshot().unwrap())
            .is_err()
    );
    let early = engine.scrub(1).unwrap();
    assert!(
        projection
            .trace(&early, engine.trace(), 0..engine.trace().len())
            .is_err()
    );
    let mut trace = engine.trace().to_vec();
    trace[0].index = 99;
    assert!(projection.trace(&state, &trace, 0..1).is_err());
    trace = engine.trace().to_vec();
    trace[1].action = runtime_alpha::TraceAction::BulkTransferStart;
    assert!(projection.trace(&state, &trace, 0..2).is_err());
    trace = engine.trace().to_vec();
    trace[1].message_index = 1;
    assert!(projection.trace(&state, &trace, 0..2).is_err());
    let mut frame = ring(&catalog, 2, 2, 0);
    frame["workload"] = json!({"kind":"oneWay","routeSlot":"slot0","message":{"kind":"raw","bytes":1},"releasePs":"0"});
    frame["pathSets"][0]["bindings"] = json!([{"slot":"slot0","routeId":"route0"}]);
    let frame = prepared(&frame, &catalog);
    assert!(AlphaProjection::new(&frame).is_err());
}

#[test]
fn borrowed_projection_matches_owned_rows_bytes_hashes_and_early_scrub() {
    let physics = catalog(3_000_000_000_000);
    let mut horizon = pipeline(&physics, 4, &[5, 2]);
    horizon["horizonPs"] = json!("3");
    let mut zero = compute_only(&physics, 4, 1);
    zero["workload"]["stages"][0]["compute"] = json!({"kind":"gpuDecode","participants":["g0"],
        "precision":"bf16","weightBytesPerParticipant":0,"operationsPerParticipant":"0"});
    let mut checked = 0usize;
    for source in [
        ring(&physics, 8, 1024, 7),
        pipeline(&physics, 3, &[1, 5]),
        horizon,
        zero,
    ] {
        let run = prepared(&source, &physics);
        let projection = AlphaProjection::new(&run).unwrap();
        let mut engine = session(&run);
        loop {
            let owned = engine.snapshot().unwrap();
            let view = engine.view().unwrap();
            assert_eq!(
                bytes(&projection.observation(&view).unwrap()),
                bytes(&projection.observation(&owned).unwrap())
            );
            let pending = projection.pending(&view).unwrap();
            assert_eq!(bytes(&pending), bytes(&projection.pending(&owned).unwrap()));
            let encoded = identity::stream::bytes(identity::MAX_OUTPUT_BYTES, |writer| {
                let mut object = identity::stream::Object::new(writer)?;
                projection.pending_fields(&view, &mut object)?;
                object.finish()
            })
            .unwrap();
            assert_eq!(
                encoded,
                bytes(&output::PathPendingIdentity::AlphaBeta(pending))
            );
            assert_eq!(
                bytes(
                    &projection
                        .trace(&view, engine.trace(), 0..engine.trace().len())
                        .unwrap()
                ),
                bytes(
                    &projection
                        .trace(&owned, engine.trace(), 0..engine.trace().len())
                        .unwrap()
                )
            );
            for detail in [Detail::Full, Detail::Summary] {
                assert_eq!(
                    bytes(&projection.result(&view, engine.trace(), detail).unwrap()),
                    bytes(&projection.result(&owned, engine.trace(), detail).unwrap())
                );
            }
            checked += 1;
            if engine.step(1).unwrap().processed == 0 {
                break;
            }
        }
        let before = engine.snapshot().unwrap();
        for at in [0, 1, before.cursor / 2, before.cursor] {
            let expected = bytes(&projection.pending(&engine.scrub(at).unwrap()).unwrap());
            let actual = engine
                .at_cursor(at, |state| Ok(bytes(&projection.pending(&state.view()?)?)))
                .unwrap();
            assert_eq!(actual, expected);
            assert_eq!(engine.snapshot().unwrap(), before);
        }
        assert!(
            engine
                .at_cursor(before.cursor + 1, |state| projection
                    .pending(&state.view()?))
                .is_err()
        );
        assert_eq!(engine.snapshot().unwrap(), before);
    }
    println!(
        "Owned/borrowed projection state pairs: {checked}; pending, trace, full, summary and all hashes."
    );
}

#[test]
fn borrowed_view_storage_failures_preserve_the_live_state_and_next_event() {
    let physics = catalog(3_000_000_000_000);
    let run = prepared(&pipeline(&physics, 3, &[1, 5]), &physics);
    for after in 0..3 {
        let mut engine = session(&run);
        let mut control = session(&run);
        engine.step(3).unwrap();
        control.step(3).unwrap();
        let before = engine.snapshot().unwrap();
        assert!(fork::with_allocation_failure(after, || engine.view()).is_err());
        assert_eq!(engine.snapshot().unwrap(), before);
        assert_eq!(engine.step(1).unwrap(), control.step(1).unwrap());
        assert_eq!(engine.snapshot().unwrap(), control.snapshot().unwrap());
    }
}
