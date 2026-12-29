#![cfg(feature = "labs")]
//! Private native host tests. No public Path or WASM mount is used.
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
#[path = "../src/labs/path/host.rs"]
mod host;
#[allow(dead_code)]
#[path = "../src/labs/path/project_alpha.rs"]
mod project_alpha;
#[path = "../src/labs/path/project_frames.rs"]
mod project_frames;
#[allow(dead_code)]
#[path = "../src/labs/path/runtime_alpha.rs"]
mod runtime_alpha;
#[allow(dead_code)]
#[path = "../src/labs/path/runtime_frames.rs"]
mod runtime_frames;
use host::{Detail, PathHost};

#[allow(dead_code)]
#[path = "../src/labs/path/fork.rs"]
mod fork;

const EMPTY: &[u8] = br#"{"controls":[]}"#;
fn catalog() -> PhysicsCatalog {
    let mut value: Value = serde_json::from_str(include_str!(
        "../../../packages/content/catalog/physics.json"
    ))
    .unwrap();
    value["profiles"] = json!([
        {"kind":"ethernetPort","id":"source","rateBps":400000000000_u64,"fixedPs":"0","forward":{"kind":"source"}},
        {"kind":"rawPort","id":"raw","rateBps":8000000000000_u64,"fixedPs":"0"},
        {"kind":"deviceDelay","id":"wait","fixedPs":"5"}
    ]);
    PhysicsCatalog::parse_json(&value.to_string()).unwrap()
}
fn frame_source(catalog: &PhysicsCatalog) -> Value {
    json!({"kind":"path","schema":1,
        "physics":{"version":catalog.version,"sha256":physics_catalog_hash(catalog).unwrap()},
        "horizonPs":"10000",
        "nodes":[{"id":"a","device":{"kind":"endpoint"}},{"id":"b","device":{"kind":"endpoint"}}],
        "distances":[],"geometries":[{"kind":"length","id":"g","lengthUm":0}],
        "resources":[{"kind":"ethernetEgress","id":"egress","ownerNode":"a","port":"out","profileId":"source","mtuPayloadBytes":1500,"queue":{"capacityBytes":4096,"maxFrames":16}}],
        "segments":[{"kind":"wire","id":"wire","from":"a","to":"b","resourceId":"egress","geometryId":"g","medium":"vacuum"}],
        "routes":[{"id":"route","segments":["wire"]}],
        "pathSets":[{"id":"set","bindings":[{"slot":"forward","routeId":"route"}]}],
        "workload":{"kind":"oneWay","routeSlot":"forward","message":{"kind":"ethernetFrame","bytes":64},"releasePs":"0"},"controls":[]})
}
fn alpha_source(catalog: &PhysicsCatalog, compute_only: bool) -> Value {
    let mut source = frame_source(catalog);
    source["resources"] = json!([{"kind":"rawEgress","id":"egress","ownerNode":"a","port":"out","profileId":"raw","queue":{"capacityBytes":0,"maxFrames":0}}]);
    source["workload"] = json!({"kind":"pipeline","microbatches":3,"firstReleasePs":"0","stages":[
        {"id":"first","compute":{"kind":"fixed","durationPs":"1"},"output":{"routeSlot":"forward","bytes":1}},
        {"id":"last","compute":{"kind":"fixed","durationPs":"5"}}
    ]});
    if compute_only {
        source["resources"] = json!([]);
        source["segments"] = json!([{"kind":"delay","id":"wait","from":"a","to":"a","delay":{"kind":"device","profileId":"wait"}}]);
        source["routes"] = json!([{"id":"unused","segments":["wait"]}]);
        source["pathSets"][0]["bindings"] = json!([]);
        source["workload"] = json!({"kind":"pipeline","microbatches":1,"firstReleasePs":"0","stages":[{"id":"compute","compute":{"kind":"fixed","durationPs":"5"}}]});
    }
    source
}
fn prepare(catalog: &PhysicsCatalog, source: &Value) -> PreparedPathRun {
    prepare_sandbox(
        catalog,
        &serde_json::to_vec(source).unwrap(),
        Count64::new(7),
        EMPTY,
        PreparationTarget::FullRun,
    )
    .unwrap()
}
fn prepared(alpha: bool) -> PreparedPathRun {
    let catalog = catalog();
    let source = if alpha {
        alpha_source(&catalog, false)
    } else {
        frame_source(&catalog)
    };
    prepare(&catalog, &source)
}
fn value(bytes: &[u8]) -> Value {
    serde_json::from_slice(bytes).unwrap()
}
fn canonical(value: &Value) -> Vec<u8> {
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
fn open(host: &mut PathHost, alpha: bool) -> (String, Value) {
    let reply = value(&host.open(prepared(alpha)).unwrap());
    (reply["session"].as_str().unwrap().to_owned(), reply)
}
fn cursor(reply: &Value) -> u32 {
    reply["state"]["cursor"]
        .as_u64()
        .unwrap()
        .try_into()
        .unwrap()
}
fn terminal(reply: &Value) -> bool {
    matches!(
        reply["state"]["status"].as_str(),
        Some("allTerminal" | "horizon")
    )
}

#[test]
fn frame_run_keeps_literal_1440_ps_tail_and_1680_ps_port_free() {
    let run = prepared(false);
    let reply_bytes = PathHost::run(&run, Detail::Full).unwrap();
    let reply = value(&reply_bytes);
    assert_eq!(reply_bytes, canonical(&reply));
    assert_eq!(reply["kind"], "path");
    assert_eq!(reply["schema"], 1);
    let identity = &reply["result"]["identity"];
    assert_eq!(identity["model"], "frameEvents");
    assert_eq!(identity["observedUntilPs"], "1680");
    assert_eq!(identity["messages"][0]["latencyPs"], "1440");
    assert_eq!(identity["messages"][0]["terminalPs"], "1440");
    assert_eq!(
        identity["messages"][0]["criticalPath"]["serializationPs"],
        "1440"
    );
    assert_eq!(identity["messages"][0]["criticalPath"]["setupPs"], "0");
    assert_eq!(identity["totals"]["logicalPayloadBytes"], "0");
    assert_eq!(identity["totals"]["logicalCompleteFrameBytes"], "64");
    assert_eq!(
        identity["resources"]["rows"][0]["wireOccupancyBitsCompleted"],
        "672"
    );
    assert_eq!(
        identity["resources"]["rows"][0]["serviceCompletedReservationBytes"],
        "64"
    );
    let records = reply["result"]["timeline"]["records"].as_array().unwrap();
    assert!(
        records
            .iter()
            .any(|row| row["action"]["kind"] == "receiveTail" && row["timePs"] == "1440")
    );
    assert!(
        records
            .iter()
            .any(|row| row["action"]["kind"] == "portFree" && row["timePs"] == "1680")
    );

    let mut host = PathHost::new(7);
    let (id, _) = open(&mut host, false);
    let mut saw_tail = false;
    for _ in 0..32 {
        let step = value(&host.step(&id, 1).unwrap());
        if step["state"]["timePs"] == "1440" && step["state"]["totals"]["completedMessages"] == "1"
        {
            assert!(!terminal(&step));
            let pending = value(&host.scrub(&id, cursor(&step)).unwrap());
            assert_eq!(
                pending["state"]["visits"][0]["txTailAt"],
                json!({"numerator":"1440","denominator":"1"})
            );
            assert_eq!(
                pending["state"]["visits"][0]["portFreeAt"],
                json!({"numerator":"1680","denominator":"1"})
            );
            saw_tail = true;
        }
        if terminal(&step) {
            break;
        }
    }
    assert!(saw_tail);
}

#[test]
fn alpha_compute_and_unequal_pipeline_have_literal_durations() {
    let catalog = catalog();
    let run = prepare(&catalog, &alpha_source(&catalog, true));
    let reply = value(&PathHost::run(&run, Detail::Full).unwrap());
    let identity = &reply["result"]["identity"];
    assert_eq!(identity["model"], "alphaBeta");
    assert_eq!(identity["observedUntilPs"], "5");
    assert_eq!(identity["messages"][0]["latencyPs"], "5");
    assert_eq!(identity["messages"][0]["criticalPath"]["computePs"], "5");
    assert_eq!(
        identity["messages"][0]["criticalPath"]["serializationPs"],
        "0"
    );
    assert_eq!(identity["resources"]["rows"], json!([]));
    let reply = value(&PathHost::run(&prepared(true), Detail::Full).unwrap());
    let identity = &reply["result"]["identity"];
    let times: Vec<_> = identity["messages"]
        .as_array()
        .unwrap()
        .iter()
        .map(|row| row["latencyPs"].as_str().unwrap())
        .collect();
    assert_eq!(times, vec!["7", "12", "17"]);
    assert_eq!(identity["observedUntilPs"], "17");
    assert_eq!(identity["totals"]["logicalPayloadBytes"], "3");
    assert_eq!(identity["totals"]["logicalCompleteFrameBytes"], "0");
    assert!(
        reply["result"]["timeline"]["records"]
            .as_array()
            .unwrap()
            .iter()
            .all(|row| row.get("queue").is_none())
    );
}

#[test]
fn full_and_summary_keep_identical_semantic_bytes_and_domain_hashes() {
    for alpha in [false, true] {
        let run = prepared(alpha);
        let full = value(&PathHost::run(&run, Detail::Full).unwrap());
        let summary = value(&PathHost::run(&run, Detail::Summary).unwrap());
        assert_eq!(full["result"]["detail"], "full");
        assert_eq!(summary["result"]["detail"], "summary");
        assert!(summary["result"].get("timeline").is_none());
        assert_eq!(
            canonical(&full["result"]["identity"]),
            canonical(&summary["result"]["identity"])
        );
        assert_eq!(
            full["result"]["resultHash"],
            summary["result"]["resultHash"]
        );
        assert_eq!(
            full["result"]["resultHash"],
            hash(
                b"cogore/path/result/v1\0",
                &canonical(&full["result"]["identity"])
            )
        );
        let mut host = PathHost::new(8);
        let (id, mut reply) = open(&mut host, alpha);
        for _ in 0..32 {
            reply = value(&host.step(&id, 256).unwrap());
            if terminal(&reply) {
                break;
            }
        }
        assert!(terminal(&reply));
        let pending = value(&host.scrub(&id, cursor(&reply)).unwrap());
        assert_eq!(
            full["result"]["identity"]["pendingStateHash"],
            hash(b"cogore/path/pending/v1\0", &canonical(&pending["state"]))
        );
    }
}

#[test]
fn open_step_scrub_and_close_keep_each_stored_cursor_and_exact_trace_ranges() {
    for alpha in [false, true] {
        let mut host = PathHost::new(9);
        let (id, opened) = open(&mut host, alpha);
        assert_eq!(opened["cursor"], 0);
        assert_eq!(opened["timePs"], "0");
        assert_eq!(opened["state"]["status"], "ready");
        let mut states = vec![(0, host.scrub(&id, 0).unwrap())];
        let mut first_trace = 0;
        let mut last_cursor = 0;
        let mut done = false;
        for _ in 0..128 {
            let reply = value(&host.step(&id, 1).unwrap());
            let at = cursor(&reply);
            assert!((last_cursor..=last_cursor + 1).contains(&at));
            assert_eq!(reply["trace"]["firstIndex"], first_trace);
            let records = reply["trace"]["records"].as_array().unwrap();
            assert_eq!(
                reply["trace"]["observedRecords"].as_u64().unwrap(),
                (first_trace + records.len()) as u64
            );
            assert!(records.len() <= 4);
            for (offset, row) in records.iter().enumerate() {
                assert_eq!(row["index"], first_trace + offset);
                assert_eq!(row["cursor"], at);
            }
            for field in ["pass", "resultHash", "pendingStateHash"] {
                assert!(reply["state"].get(field).is_none());
            }
            first_trace += records.len();
            if at != last_cursor {
                states.push((at, host.scrub(&id, at).unwrap()));
            }
            last_cursor = at;
            if terminal(&reply) {
                done = true;
                break;
            }
        }
        assert!(done);
        for (at, pending) in states {
            assert_eq!(host.scrub(&id, at).unwrap(), pending);
        }
        assert_eq!(
            value(&host.close(&id).unwrap()),
            json!({"session":id,"closed":true})
        );
        assert!(host.step(&id, 1).is_err());
        assert!(host.scrub(&id, 0).is_err());
        assert!(host.close(&id).is_err());
        let (replacement, _) = open(&mut host, alpha);
        assert_ne!(id, replacement);
    }
}

#[test]
fn independent_handles_and_generations_do_not_share_live_state() {
    for alpha in [false, true] {
        let mut host = PathHost::new(10);
        let (first, _) = open(&mut host, alpha);
        let (second, _) = open(&mut host, alpha);
        let second_zero = host.scrub(&second, 0).unwrap();
        host.step(&first, 256).unwrap();
        assert_eq!(host.scrub(&second, 0).unwrap(), second_zero);
        assert!(host.scrub(&second, 1).is_err());
        host.close(&first).unwrap();
        host.step(&second, 1).unwrap();
        let mut later = PathHost::new(11);
        let (new, _) = open(&mut later, alpha);
        assert_ne!(second, new);
        for stale in [&first, &second] {
            assert!(later.step(stale, 1).is_err());
            assert!(later.scrub(stale, 0).is_err());
            assert!(later.close(stale).is_err());
        }
        assert!(later.step(&new, 1).is_ok());
    }
}

#[test]
fn rejected_step_counts_and_future_cursors_preserve_the_next_event() {
    for alpha in [false, true] {
        let mut host = PathHost::new(12);
        let mut control = PathHost::new(12);
        let (id, _) = open(&mut host, alpha);
        let (control_id, _) = open(&mut control, alpha);
        assert_eq!(id, control_id);
        let accepted = host.scrub(&id, 0).unwrap();
        for count in [0, 257, u16::MAX] {
            assert!(host.step(&id, count).is_err());
        }
        for cursor in [1, 524_288, 524_289, u32::MAX] {
            assert!(host.scrub(&id, cursor).is_err());
        }
        for bad_id in ["", "has space", "é", &"a".repeat(129)] {
            assert!(host.step(bad_id, 1).is_err());
            assert!(host.scrub(bad_id, 0).is_err());
            assert!(host.close(bad_id).is_err());
        }
        assert_eq!(host.scrub(&id, 0).unwrap(), accepted);
        assert_eq!(
            host.step(&id, 1).unwrap(),
            control.step(&control_id, 1).unwrap()
        );
    }
}

#[test]
fn a_rejected_step_reply_preserves_pending_bytes_and_the_next_step() {
    for alpha in [false, true] {
        let mut host = PathHost::new(13);
        let mut control = PathHost::new(13);
        let (id, _) = open(&mut host, alpha);
        let (control_id, _) = open(&mut control, alpha);
        let accepted = host.scrub(&id, 0).unwrap();
        let next = control.step(&control_id, 2).unwrap();
        for cap in [0, next.len() - 1] {
            assert!(host.step_at_limit(&id, 2, cap).is_err());
            assert_eq!(host.scrub(&id, 0).unwrap(), accepted);
            assert!(host.scrub(&id, 1).is_err());
        }
        assert_eq!(host.step_at_limit(&id, 2, next.len()).unwrap(), next);
        assert_eq!(
            host.step(&id, 1).unwrap(),
            control.step(&control_id, 1).unwrap()
        );
    }
}

#[test]
fn a_second_event_error_preserves_both_runtime_states_and_allows_recovery() {
    for alpha in [false, true] {
        let mut host = PathHost::new(14);
        let mut control = PathHost::new(14);
        let (id, _) = open(&mut host, alpha);
        let (control_id, _) = open(&mut control, alpha);
        let before = host.scrub(&id, 0).unwrap();
        let failure = host.step_failure_after_for_test(&id, 2, 1).unwrap_err();
        assert!(
            failure
                .to_string()
                .contains("Injected command event failure.")
        );
        assert_eq!(host.scrub(&id, 0).unwrap(), before);
        assert!(host.scrub(&id, 1).is_err());
        assert_eq!(
            host.step(&id, 2).unwrap(),
            control.step(&control_id, 2).unwrap()
        );
        assert_eq!(
            host.step(&id, 1).unwrap(),
            control.step(&control_id, 1).unwrap()
        );
    }
}

#[test]
fn failed_open_and_close_reply_limits_leave_existing_handles_usable() {
    for alpha in [false, true] {
        let mut host = PathHost::new(15);
        let mut control = PathHost::new(15);
        let (id, _) = open(&mut host, alpha);
        let (control_id, _) = open(&mut control, alpha);
        let before = host.scrub(&id, 0).unwrap();
        assert!(host.open_at_limit(prepared(alpha), 0).is_err());
        assert_eq!(host.scrub(&id, 0).unwrap(), before);
        let next_open = control.open(prepared(alpha)).unwrap();
        assert!(
            host.open_at_limit(prepared(alpha), next_open.len() - 1)
                .is_err()
        );
        assert_eq!(
            host.open_at_limit(prepared(alpha), next_open.len())
                .unwrap(),
            next_open
        );
        let next_id = value(&next_open)["session"].as_str().unwrap().to_owned();
        let close = canonical(&json!({"session":id,"closed":true}));
        assert!(host.close_at_limit(&id, close.len() - 1).is_err());
        assert_eq!(host.scrub(&id, 0).unwrap(), before);
        assert_eq!(
            host.step(&id, 1).unwrap(),
            control.step(&control_id, 1).unwrap()
        );
        assert_eq!(host.close_at_limit(&id, close.len()).unwrap(), close);
        assert!(host.step(&id, 1).is_err());
        assert_eq!(
            host.step(&next_id, 1).unwrap(),
            control.step(&next_id, 1).unwrap()
        );
    }
}

#[test]
fn scrub_reply_limits_and_old_cursor_reads_preserve_the_live_event() {
    for alpha in [false, true] {
        let mut host = PathHost::new(16);
        let mut control = PathHost::new(16);
        let (id, _) = open(&mut host, alpha);
        let (control_id, _) = open(&mut control, alpha);
        assert_eq!(
            host.step(&id, 2).unwrap(),
            control.step(&control_id, 2).unwrap()
        );
        let before = host.scrub(&id, 2).unwrap();
        assert!(host.scrub_at_limit(&id, 2, before.len() - 1).is_err());
        assert_eq!(host.scrub_at_limit(&id, 2, before.len()).unwrap(), before);
        for at in [0, 1, 0, 2] {
            assert_eq!(
                host.scrub(&id, at).unwrap(),
                control.scrub(&control_id, at).unwrap()
            );
        }
        assert_eq!(
            host.step(&id, 1).unwrap(),
            control.step(&control_id, 1).unwrap()
        );
    }
}

#[test]
fn raw_commands_accept_exact_integral_tokens_without_rounding() {
    for alpha in [false, true] {
        for token in ["1", "1.0", "1e0", "10e-1", "0.1e1"] {
            let mut host = PathHost::new(17);
            let mut control = PathHost::new(17);
            let (id, _) = open(&mut host, alpha);
            let (control_id, _) = open(&mut control, alpha);
            let raw = format!(r#"{{"kind":"step","session":"{id}","maxEvents":{token}}}"#);
            assert_eq!(
                host.command(raw.as_bytes()).unwrap(),
                control.step(&control_id, 1).unwrap()
            );
            for token in ["0", "0.0", "0e8", "1e0"] {
                let raw = format!(r#"{{"kind":"scrub","session":"{id}","cursor":{token}}}"#);
                let expected = u32::from(token == "1e0");
                assert_eq!(
                    host.command(raw.as_bytes()).unwrap(),
                    control.scrub(&control_id, expected).unwrap()
                );
            }
            let raw = format!(r#"{{"kind":"close","session":"{id}"}}"#);
            assert_eq!(
                host.command(raw.as_bytes()).unwrap(),
                control.close(&control_id).unwrap()
            );
        }
    }
}

#[test]
fn raw_commands_reject_invalid_counts_duplicate_keys_and_extra_authority() {
    for alpha in [false, true] {
        let mut host = PathHost::new(18);
        let mut control = PathHost::new(18);
        let (id, _) = open(&mut host, alpha);
        let (control_id, _) = open(&mut control, alpha);
        let before = host.scrub(&id, 0).unwrap();
        for token in [
            "0",
            "257",
            "65536",
            "9007199254740992",
            "1.00000000000000000001",
            "1e-1000",
            "-0",
            "-0.0",
            "-1",
            "1.5",
            "null",
            "true",
            "\"1\"",
        ] {
            let raw = format!(r#"{{"kind":"step","session":"{id}","maxEvents":{token}}}"#);
            assert!(
                host.command(raw.as_bytes()).is_err(),
                "accepted count {token}"
            );
        }
        for token in [
            "-0",
            "-0e1",
            "0.00000000000000000001",
            "524289",
            "4294967296",
            "9007199254740992",
            "null",
            "\"0\"",
        ] {
            let raw = format!(r#"{{"kind":"scrub","session":"{id}","cursor":{token}}}"#);
            assert!(
                host.command(raw.as_bytes()).is_err(),
                "accepted cursor {token}"
            );
        }
        for raw in [
            format!(r#"{{"kind":"step","session":"{id}","maxEvents":1,"maxEvents":2}}"#),
            format!(r#"{{"kind":"step","session":"{id}","maxEvents":1,"max\u0045vents":2}}"#),
            format!(r#"{{"kind":"step","session":"{id}","maxEvents":1,"state":{{}}}}"#),
            format!(r#"{{"kind":"scrub","session":"{id}","cursor":0,"cursor":1}}"#),
            format!(r#"{{"kind":"close","session":"{id}","input":{{}}}}"#),
            format!(r#"{{"kind":"close","session":"{id}","session":"other"}}"#),
            format!(r#"{{"kind":"open","session":"{id}","input":{{}}}}"#),
            format!(r#"{{"kind":"run","session":"{id}","input":{{}}}}"#),
            format!(r#"{{"kind":"step","session":"{id}"}}"#),
            format!(r#"{{"kind":"step","session":"{id}","maxEvents":1}} trailing"#),
        ] {
            assert!(host.command(raw.as_bytes()).is_err(), "accepted {raw}");
        }
        let too_large = vec![b' '; MAX_PATH_INPUT_BYTES + 1];
        assert!(host.command(&too_large).is_err());
        assert_eq!(host.scrub(&id, 0).unwrap(), before);
        assert_eq!(
            host.step(&id, 256).unwrap(),
            control.step(&control_id, 256).unwrap()
        );
    }
}

#[test]
fn one_selected_set_cannot_bypass_the_full_comparison_run_guard() {
    let catalog = catalog();
    for alpha in [false, true] {
        let mut source = if alpha {
            alpha_source(&catalog, false)
        } else {
            frame_source(&catalog)
        };
        let mut second = source["pathSets"][0].clone();
        second["id"] = json!("second");
        source["pathSets"].as_array_mut().unwrap().push(second);
        source["comparison"] = json!({"leftPathSetId":"set","rightPathSetId":"second","metric":if alpha {"completion"} else {"oneWay"}});
        let raw = serde_json::to_vec(&source).unwrap();
        let mut host = PathHost::new(19);
        let mut ids = Vec::new();
        for name in ["set", "second"] {
            let set = PathId::new(name).unwrap();
            let run = prepare_sandbox(
                &catalog,
                &raw,
                Count64::new(7),
                EMPTY,
                PreparationTarget::OpenSet(&set),
            )
            .unwrap();
            assert!(PathHost::run(&run, Detail::Full).is_err());
            assert!(PathHost::run(&run, Detail::Summary).is_err());
            assert!(host.run_reusing(&run, Detail::Full).is_err());
            assert!(host.run_reusing(&run, Detail::Summary).is_err());
            let opened = value(&host.open(run).unwrap());
            assert_eq!(opened["state"]["pathSetId"], name);
            ids.push(opened["session"].as_str().unwrap().to_owned());
        }
        let untouched = host.scrub(&ids[1], 0).unwrap();
        host.step(&ids[0], 256).unwrap();
        assert_eq!(host.scrub(&ids[1], 0).unwrap(), untouched);
        assert!(host.scrub(&ids[1], 1).is_err());
        assert!(host.step(&ids[1], 256).is_ok());
    }
}

mod measured {
    use std::{
        alloc::{GlobalAlloc, Layout, System},
        cell::Cell,
    };
    struct MeasuredAllocator;
    thread_local! {
        static ENABLED: Cell<bool> = const { Cell::new(false) };
        static ALLOCATIONS: Cell<usize> = const { Cell::new(0) };
        static LIVE: Cell<isize> = const { Cell::new(0) };
        static PEAK: Cell<usize> = const { Cell::new(0) };
    }
    fn record(bytes: isize, allocation: bool) {
        if ENABLED.try_with(Cell::get).unwrap_or(false) {
            if allocation {
                ALLOCATIONS.with(|value| value.set(value.get() + 1));
            }
            LIVE.with(|value| {
                value.set(value.get() + bytes);
                PEAK.with(|peak| peak.set(peak.get().max(value.get().max(0) as usize)));
            });
        }
    }
    // Count only the current test thread. System still owns each allocation.
    unsafe impl GlobalAlloc for MeasuredAllocator {
        unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
            let pointer = unsafe { System.alloc(layout) };
            if !pointer.is_null() {
                record(layout.size() as isize, true);
            }
            pointer
        }
        unsafe fn dealloc(&self, pointer: *mut u8, layout: Layout) {
            record(-(layout.size() as isize), false);
            unsafe { System.dealloc(pointer, layout) };
        }
        unsafe fn realloc(&self, pointer: *mut u8, layout: Layout, size: usize) -> *mut u8 {
            let pointer = unsafe { System.realloc(pointer, layout, size) };
            if !pointer.is_null() {
                record(size as isize - layout.size() as isize, true);
            }
            pointer
        }
    }
    #[global_allocator]
    static ALLOCATOR: MeasuredAllocator = MeasuredAllocator;
    pub fn begin() {
        ALLOCATIONS.set(0);
        LIVE.set(0);
        PEAK.set(0);
        ENABLED.set(true);
    }
    pub fn end() -> (usize, usize) {
        ENABLED.set(false);
        (ALLOCATIONS.get(), PEAK.get())
    }
}

#[test]
fn small_frame_and_alpha_host_memory_includes_preparation_candidates_and_replies() {
    for alpha in [false, true] {
        measured::begin();
        let run = prepared(alpha);
        let mut host = PathHost::new(20);
        let opened = host.open(run).unwrap();
        let parsed = value(&opened);
        let id = parsed["session"].as_str().unwrap();
        let initial = host.scrub(id, 0).unwrap();
        assert!(host.step_failure_after_for_test(id, 2, 1).is_err());
        assert!(host.step_at_limit(id, 2, 0).is_err());
        let first = host.step(id, 2).unwrap();
        let second = host.step(id, 256).unwrap();
        let (allocations, peak) = measured::end();
        std::hint::black_box((&host, &opened, &parsed, &initial, &first, &second));
        assert!(allocations > 0);
        assert!(peak > opened.len() + initial.len() + first.len() + second.len());
        eprintln!(
            "private Path host memory: model={}, allocations={allocations}, peak_bytes={peak}",
            if alpha { "alphaBeta" } else { "frameEvents" }
        );
    }
}

#[test]
fn failed_fork_storage_keeps_pending_bytes_and_the_next_normal_step() {
    for alpha in [false, true] {
        for after in [0, 3] {
            let mut host = PathHost::new(21);
            let mut control = PathHost::new(21);
            let (id, _) = open(&mut host, alpha);
            let (control_id, _) = open(&mut control, alpha);
            assert_eq!(
                host.step(&id, 1).unwrap(),
                control.step(&control_id, 1).unwrap()
            );
            let before = host.scrub(&id, 1).unwrap();
            let failure = host
                .step_storage_failure_after_for_test(&id, 2, after)
                .unwrap_err();
            assert!(
                failure
                    .to_string()
                    .contains("Command storage is unavailable.")
            );
            assert_eq!(host.scrub(&id, 1).unwrap(), before);
            assert!(host.scrub(&id, 2).is_err());
            assert_eq!(
                host.step(&id, 2).unwrap(),
                control.step(&control_id, 2).unwrap()
            );
        }
    }
}

#[test]
fn frame_growth_failure_at_first_and_later_candidate_events_preserves_accepted_state() {
    let catalog = catalog();
    let segments: Vec<_> = (0..63).map(|i| format!("delay{i}")).collect();
    let source = json!({"kind":"path","schema":1,
        "physics":{"version":catalog.version,"sha256":physics_catalog_hash(&catalog).unwrap()},
        "horizonPs":"1000000","nodes":[{"id":"a","device":{"kind":"endpoint"}}],
        "distances":[],"geometries":[],"resources":[],
        "segments":segments.iter().map(|id|json!({"kind":"delay","id":id,"from":"a","to":"a","delay":{"kind":"device","profileId":"wait"}})).collect::<Vec<_>>(),
        "routes":[{"id":"route","segments":segments}],
        "pathSets":[{"id":"set","bindings":[{"slot":"forward","routeId":"route"}]}],
        "workload":{"kind":"burst","sources":[{"id":"burst","routeSlot":"forward","message":{"kind":"raw","bytes":1},"count":1024,"firstReleasePs":"0","intervalPs":"0"}]},"controls":[]});
    for accepted_cursor in [0, 1000] {
        let mut host = PathHost::new(27);
        let mut control = PathHost::new(27);
        let opened = value(&host.open(prepare(&catalog, &source)).unwrap());
        let control_opened = value(&control.open(prepare(&catalog, &source)).unwrap());
        assert_eq!(opened, control_opened);
        let id = opened["session"].as_str().unwrap();
        let mut cursor = 0;
        while cursor < accepted_cursor {
            let count = (accepted_cursor - cursor).min(256) as u16;
            assert_eq!(
                host.step(id, count).unwrap(),
                control.step(id, count).unwrap()
            );
            cursor += u32::from(count);
        }
        let before = host.scrub(id, accepted_cursor).unwrap();
        assert_eq!(before, control.scrub(id, accepted_cursor).unwrap());
        let failure =
            runtime_frames::with_growth_failure_for_test(0, || host.step(id, 256)).unwrap_err();
        let failed_cursor: u32 = failure
            .message
            .strip_prefix("Injected frame growth storage failure at cursor ")
            .and_then(|text| text.strip_suffix('.'))
            .expect("This must be a real growth failure.")
            .parse()
            .unwrap();
        if accepted_cursor == 0 {
            assert_eq!(failed_cursor, 0);
        } else {
            assert!(
                failed_cursor > accepted_cursor,
                "The failure must follow earlier candidate events."
            );
            assert!(
                failed_cursor < accepted_cursor + 256,
                "The failure must be inside the candidate command."
            );
        }
        eprintln!(
            "frame reserve failure: accepted cursor {accepted_cursor}, candidate cursor {failed_cursor}"
        );
        assert_eq!(host.scrub(id, accepted_cursor).unwrap(), before);
        assert!(host.scrub(id, accepted_cursor + 1).is_err());
        let expected = control.step(id, 256).unwrap();
        assert!(host.step_at_limit(id, 256, expected.len() - 1).is_err());
        assert_eq!(host.scrub(id, accepted_cursor).unwrap(), before);
        assert!(host.scrub(id, accepted_cursor + 1).is_err());
        assert_eq!(host.step(id, 256).unwrap(), expected);
        assert_eq!(host.step(id, 1).unwrap(), control.step(id, 1).unwrap());
    }
}

#[test]
fn streamed_full_and_summary_match_the_old_typed_writer_and_exact_byte_limits() {
    for alpha in [false, true] {
        for detail in [Detail::Full, Detail::Summary] {
            let input = prepared(alpha);
            let expected = PathHost::run_reference_for_test(&input, detail).unwrap();
            assert_eq!(PathHost::run(&input, detail).unwrap(), expected);
            assert_eq!(
                PathHost::run_at_limit(&input, detail, expected.len()).unwrap(),
                expected
            );
            for limit in [
                0,
                1,
                2,
                expected.len() / 2,
                expected.len() - 1,
                identity::MAX_OUTPUT_BYTES + 1,
            ] {
                assert!(PathHost::run_at_limit(&input, detail, limit).is_err());
            }
            assert_eq!(PathHost::run(&input, detail).unwrap(), expected);
        }
    }
}

#[test]
fn streamed_scrub_matches_every_old_cursor_and_keeps_live_state_after_limit_errors() {
    for alpha in [false, true] {
        let mut host = PathHost::new(34);
        let mut control = PathHost::new(34);
        let (id, _) = open(&mut host, alpha);
        let (control_id, _) = open(&mut control, alpha);
        let mut last = 0;
        loop {
            let expected = host.scrub_reference_for_test(&id, last).unwrap();
            assert_eq!(host.scrub(&id, last).unwrap(), expected);
            for limit in [
                0,
                1,
                expected.len() / 2,
                expected.len() - 1,
                identity::MAX_OUTPUT_BYTES + 1,
            ] {
                assert!(host.scrub_at_limit(&id, last, limit).is_err());
                assert_eq!(
                    host.scrub_at_limit(&id, last, expected.len()).unwrap(),
                    expected
                );
            }
            let next = host.step(&id, 1).unwrap();
            assert_eq!(next, control.step(&control_id, 1).unwrap());
            let next = value(&next);
            last = cursor(&next);
            if terminal(&next) {
                break;
            }
        }
        for at in 0..=last {
            assert_eq!(
                host.scrub(&id, at).unwrap(),
                host.scrub_reference_for_test(&id, at).unwrap()
            );
        }
        assert_eq!(
            host.step(&id, 1).unwrap(),
            control.step(&control_id, 1).unwrap()
        );
    }
}

#[test]
fn ordered_sink_keeps_scalar_rows_hash_domains_and_detects_bad_field_order() {
    use identity::stream::{self, Object};
    let rows = [
        json!(null),
        json!(true),
        json!("quote\" and \\ and \n and λ"),
        json!(-0.0),
        json!(u64::MAX),
        json!(i64::MIN),
        json!({"z":[3,2,1],"a":"first"}),
    ];
    let expected = canonical(&json!({"a":rows,"z":"done"}));
    let emit = |output: &mut dyn std::io::Write| {
        let mut object = Object::new(output)?;
        object.array("a", rows.iter().map(Ok))?;
        object.field("z", "done")?;
        object.finish()
    };
    assert_eq!(stream::bytes(expected.len(), emit).unwrap(), expected);
    for domain in [
        identity::Domain::Input,
        identity::Domain::Pending,
        identity::Domain::Result,
        identity::Domain::Comparison,
    ] {
        assert_eq!(
            stream::digest(domain, emit).unwrap(),
            identity::digest(domain, &json!({"a":rows,"z":"done"})).unwrap()
        );
    }
    for keys in [["b", "a"], ["a", "a"]] {
        assert!(
            stream::bytes(4096, |output| {
                let mut object = Object::new(output)?;
                object.field(keys[0], &1u32)?;
                object.field(keys[1], &2u32)?;
                object.finish()
            })
            .is_err()
        );
    }
}

#[test]
fn ordered_sink_rejects_late_rows_second_pass_failures_and_changed_sizes() {
    use identity::stream::{self, Object};
    use std::cell::Cell;
    let emit = |output: &mut dyn std::io::Write| {
        let mut object = Object::new(output)?;
        object.array(
            "rows",
            (0..10).map(|row| {
                if row == 7 {
                    Err(cogore_content::path::PathError::at(
                        "test",
                        "Later row failed.",
                    ))
                } else {
                    Ok(row)
                }
            }),
        )?;
        object.finish()
    };
    assert!(
        stream::bytes(4096, emit)
            .unwrap_err()
            .message
            .contains("Later row failed")
    );
    for smaller in [false, true] {
        let call = Cell::new(0);
        assert!(
            stream::bytes(4096, |output| {
                let pass = call.get();
                call.set(pass + 1);
                let mut object = Object::new(output)?;
                object.field(
                    "a",
                    if pass == 0 || smaller {
                        "long"
                    } else {
                        "longer"
                    },
                )?;
                if pass != 0 && smaller {
                    return Err(cogore_content::path::PathError::at(
                        "test",
                        "Second pass failed.",
                    ));
                }
                object.finish()
            })
            .is_err()
        );
        assert_eq!(call.get(), 2);
    }
    let call = Cell::new(0);
    assert!(
        stream::bytes(4096, |output| {
            let pass = call.get();
            call.set(pass + 1);
            let mut object = Object::new(output)?;
            object.field("a", if pass == 0 { "long" } else { "x" })?;
            object.finish()
        })
        .is_err()
    );
    assert_eq!(
        stream::bytes(7, |output| {
            let mut object = Object::new(output)?;
            object.field("x", &0)?;
            object.finish()
        })
        .unwrap(),
        b"{\"x\":0}"
    );
}

#[test]
fn frame_pending_hash_streams_each_array_without_a_whole_array_buffer() {
    let input = prepared(false);
    let mut session =
        runtime_frames::FrameSession::new(input.design().clone(), input.set_index()).unwrap();
    session.step(2).unwrap();
    let projection = project_frames::FrameProjection::new(&input).unwrap();
    let pending = projection.pending(&session.snapshot().unwrap()).unwrap();
    // Repeat real projected rows to test each writer array in isolation. This is
    // a serialization probe, not a claim that duplicate runtime rows are valid.
    for field in [
        "events",
        "frames",
        "messages",
        "queues",
        "resources",
        "visits",
    ] {
        let mut rows = pending.clone();
        match field {
            "events" => rows.events.resize(1024, rows.events[0].clone()),
            "frames" => rows.frames.resize(1024, rows.frames[0].clone()),
            "messages" => rows.messages.resize(1024, rows.messages[0].clone()),
            "queues" => rows.queues.resize(256, rows.queues[0].clone()),
            "resources" => rows.resources.resize(256, rows.resources[0].clone()),
            "visits" => rows.visits.resize(1024, rows.visits[0].clone()),
            _ => unreachable!(),
        }
        let value = output::PathPendingIdentity::FrameEvents(rows);
        let expected_bytes = identity::canonical_bytes(&value, identity::MAX_OUTPUT_BYTES).unwrap();
        let actual_bytes = identity::stream::bytes(identity::MAX_OUTPUT_BYTES, |output| {
            let mut object = identity::stream::Object::new(output)?;
            identity::stream::pending_fields(&value, &mut object)?;
            object.finish()
        })
        .unwrap();
        assert_eq!(actual_bytes, expected_bytes, "{field}");
        measured::begin();
        let reference_hash = identity::digest(identity::Domain::Pending, &value).unwrap();
        let (_, reference_peak) = measured::end();
        measured::begin();
        let actual_hash = identity::pending_hash(&value).unwrap();
        let (_, row_peak) = measured::end();
        assert_eq!(actual_hash, reference_hash, "{field}");
        assert!(row_peak < 65_536, "{field}: row peak {row_peak}");
        assert!(
            row_peak < reference_peak,
            "{field}: {row_peak} vs {reference_peak}"
        );
    }
}

#[test]
fn current_frame_scrub_borrows_accepted_rows_without_a_replay_allocation() {
    let mut host = PathHost::new(41);
    let (id, _) = open(&mut host, false);
    let mut at = 0;
    loop {
        let expected = host.scrub_reference_for_test(&id, at).unwrap();
        let actual = fork::with_allocation_failure(0, || host.scrub(&id, at)).unwrap();
        assert_eq!(actual, expected);
        assert!(host.scrub(&id, at + 1).is_err());
        if at > 0 {
            let error = fork::with_allocation_failure(0, || host.scrub(&id, 0)).unwrap_err();
            assert_eq!(error.message, "Command storage is unavailable.");
            assert_eq!(host.scrub(&id, at).unwrap(), expected);
        }
        let next = value(&host.step(&id, 1).unwrap());
        at = cursor(&next);
        if terminal(&next) {
            let expected = host.scrub_reference_for_test(&id, at).unwrap();
            assert_eq!(
                fork::with_allocation_failure(0, || host.scrub(&id, at)).unwrap(),
                expected
            );
            break;
        }
    }
}

#[test]
fn terminal_reuse_keeps_full_summary_bytes_caps_and_independent_handles() {
    let catalog = catalog();
    for alpha in [false, true] {
        for horizon in [false, true] {
            let mut source = if alpha {
                alpha_source(&catalog, false)
            } else {
                frame_source(&catalog)
            };
            if horizon {
                source["horizonPs"] = json!("1");
            }
            let input = prepare(&catalog, &source);
            let mut host = PathHost::new(42);
            let id = value(&host.open(prepare(&catalog, &source)).unwrap())["session"]
                .as_str()
                .unwrap()
                .to_owned();
            let other_id = value(&host.open(prepare(&catalog, &source)).unwrap())["session"]
                .as_str()
                .unwrap()
                .to_owned();
            let other = host.scrub(&other_id, 0).unwrap();
            let last = loop {
                let step = value(&host.step(&id, 256).unwrap());
                if terminal(&step) {
                    break cursor(&step);
                }
            };
            let accepted = host.scrub(&id, last).unwrap();
            let mut replies = Vec::new();
            for detail in [Detail::Full, Detail::Summary] {
                let expected = PathHost::run_reference_for_test(&input, detail).unwrap();
                assert_eq!(PathHost::run(&input, detail).unwrap(), expected);
                let actual = host.run_reusing(&input, detail).unwrap();
                assert_eq!(actual, expected);
                for cap in [0, 1, expected.len() - 1, identity::MAX_OUTPUT_BYTES + 1] {
                    assert!(host.run_reusing_at_limit(&input, detail, cap).is_err());
                    assert_eq!(host.scrub(&id, last).unwrap(), accepted);
                    assert_eq!(host.scrub(&other_id, 0).unwrap(), other);
                }
                assert_eq!(
                    host.run_reusing_at_limit(&input, detail, expected.len())
                        .unwrap(),
                    expected
                );
                replies.push((actual, expected));
            }
            host.step(&id, 1).unwrap();
            host.close(&id).unwrap();
            assert_eq!(host.scrub(&other_id, 0).unwrap(), other);
            for (reply, expected) in replies {
                assert_eq!(reply, expected);
            }
            host.step(&other_id, 1).unwrap();
        }
    }
}

#[test]
fn only_an_exact_completed_input_skips_new_frame_runtime_storage() {
    let catalog = catalog();
    let source = frame_source(&catalog);
    let input = prepare(&catalog, &source);
    let mut host = PathHost::new(43);
    let id = value(&host.open(prepare(&catalog, &source)).unwrap())["session"]
        .as_str()
        .unwrap()
        .to_owned();
    let before = host.scrub(&id, 0).unwrap();
    assert!(fork::with_allocation_failure(0, || host.run_reusing(&input, Detail::Full)).is_err());
    assert_eq!(host.scrub(&id, 0).unwrap(), before);
    let last = loop {
        let step = value(&host.step(&id, 256).unwrap());
        if terminal(&step) {
            break cursor(&step);
        }
    };
    let accepted = host.scrub(&id, last).unwrap();
    for detail in [Detail::Full, Detail::Summary] {
        let expected = PathHost::run(&input, detail).unwrap();
        assert_eq!(
            fork::with_allocation_failure(0, || host.run_reusing(&input, detail)).unwrap(),
            expected
        );
    }
    let mut changed = source.clone();
    changed["workload"]["message"]["bytes"] = json!(65);
    let changed_work = prepare(&catalog, &changed);
    let mut changed = source.clone();
    changed["pathSets"][0]["id"] = json!("other");
    let changed_set = prepare(&catalog, &changed);
    let changed_seed = prepare_sandbox(
        &catalog,
        &serde_json::to_vec(&source).unwrap(),
        Count64::new(8),
        EMPTY,
        PreparationTarget::FullRun,
    )
    .unwrap();
    for other in [changed_work, changed_set, changed_seed] {
        assert_ne!(input.input_hash(), other.input_hash());
        assert!(
            fork::with_allocation_failure(0, || host.run_reusing(&other, Detail::Full)).is_err()
        );
        assert_eq!(
            host.run_reusing(&other, Detail::Full).unwrap(),
            PathHost::run(&other, Detail::Full).unwrap()
        );
        assert_eq!(host.scrub(&id, last).unwrap(), accepted);
    }
    assert_eq!(value(&host.step(&id, 1).unwrap())["state"]["cursor"], last);
}

#[test]
fn external_output_sink_keeps_fresh_and_reused_bytes_and_next_event_after_failure() {
    struct Fails {
        remaining: usize,
    }
    impl std::io::Write for Fails {
        fn write(&mut self, bytes: &[u8]) -> std::io::Result<usize> {
            if bytes.len() > self.remaining {
                return Err(std::io::Error::other("Injected output failure."));
            }
            self.remaining -= bytes.len();
            Ok(bytes.len())
        }
        fn flush(&mut self) -> std::io::Result<()> {
            Ok(())
        }
    }
    let catalog = catalog();
    for alpha in [false, true] {
        let source = if alpha {
            alpha_source(&catalog, false)
        } else {
            frame_source(&catalog)
        };
        let input = prepare(&catalog, &source);
        let mut host = PathHost::new(51);
        let mut control = PathHost::new(51);
        let id = value(&host.open(prepare(&catalog, &source)).unwrap())["session"]
            .as_str()
            .unwrap()
            .to_owned();
        control.open(prepare(&catalog, &source)).unwrap();
        for detail in [Detail::Full, Detail::Summary] {
            let expected = PathHost::run_reference_for_test(&input, detail).unwrap();
            let mut actual = Vec::new();
            host.write_run(&input, detail, &mut actual).unwrap();
            assert_eq!(actual, expected);
            for remaining in [0, 1, expected.len() / 2, expected.len() - 1] {
                assert!(
                    host.write_run(&input, detail, &mut Fails { remaining })
                        .is_err()
                );
                assert_eq!(host.scrub(&id, 0).unwrap(), control.scrub(&id, 0).unwrap());
            }
        }
        assert_eq!(host.step(&id, 1).unwrap(), control.step(&id, 1).unwrap());
        let cursor = loop {
            let step = value(&host.step(&id, 256).unwrap());
            if terminal(&step) {
                break cursor(&step);
            }
        };
        let accepted = host.scrub(&id, cursor).unwrap();
        for detail in [Detail::Full, Detail::Summary] {
            let expected = PathHost::run_reference_for_test(&input, detail).unwrap();
            for remaining in [0, expected.len() / 2, expected.len() - 1] {
                assert!(
                    host.write_run(&input, detail, &mut Fails { remaining })
                        .is_err()
                );
                assert_eq!(host.scrub(&id, cursor).unwrap(), accepted);
            }
            let mut actual = Vec::new();
            host.write_run(&input, detail, &mut actual).unwrap();
            assert_eq!(actual, expected);
        }
        assert_eq!(
            value(&host.step(&id, 1).unwrap())["state"]["cursor"],
            cursor
        );
    }
}

#[test]
fn external_output_sink_checks_limits_and_both_pass_lengths() {
    use identity::stream::{self, Object};
    use std::cell::Cell;
    let emit = |output: &mut dyn std::io::Write| {
        let mut object = Object::new(output)?;
        object.field("x", &0)?;
        object.finish()
    };
    for limit in [0, 6, identity::MAX_OUTPUT_BYTES + 1] {
        let mut output = Vec::new();
        assert!(stream::write(limit, &mut output, emit).is_err());
        assert!(output.is_empty());
    }
    let mut output = Vec::new();
    stream::write(7, &mut output, emit).unwrap();
    assert_eq!(output, b"{\"x\":0}");
    for second in ["x", "longer"] {
        let mut output = Vec::new();
        let calls = Cell::new(0);
        assert!(
            stream::write(4096, &mut output, |sink| {
                let pass = calls.get();
                calls.set(pass + 1);
                let mut object = Object::new(sink)?;
                object.field("a", if pass == 0 { "long" } else { second })?;
                object.finish()
            })
            .is_err()
        );
        assert_eq!(calls.get(), 2);
    }
}

#[test]
fn scrub_sink_keeps_exact_frame_alpha_bytes_and_state_after_failures() {
    struct Fails(usize);
    impl std::io::Write for Fails {
        fn write(&mut self, bytes: &[u8]) -> std::io::Result<usize> {
            if bytes.len() > self.0 {
                return Err(std::io::Error::other("Injected scrub output failure."));
            }
            self.0 -= bytes.len();
            Ok(bytes.len())
        }
        fn flush(&mut self) -> std::io::Result<()> {
            Ok(())
        }
    }
    let catalog = catalog();
    for alpha in [false, true] {
        let source = if alpha {
            alpha_source(&catalog, false)
        } else {
            frame_source(&catalog)
        };
        let mut host = PathHost::new(61);
        let mut control = PathHost::new(61);
        let opened = host.open(prepare(&catalog, &source)).unwrap();
        assert_eq!(opened, control.open(prepare(&catalog, &source)).unwrap());
        let id = value(&opened)["session"].as_str().unwrap().to_owned();
        for _ in 0..4 {
            let next = host.step(&id, 1).unwrap();
            assert_eq!(next, control.step(&id, 1).unwrap());
            let at = cursor(&value(&next));
            for read_at in [0, at / 2, at] {
                let raw =
                    serde_json::to_vec(&json!({"kind":"scrub","session":id,"cursor":read_at}))
                        .unwrap();
                let expected = host.scrub_reference_for_test(&id, read_at).unwrap();
                let mut bytes = Vec::new();
                assert!(host.try_write_scrub(&raw, &mut bytes).unwrap());
                assert_eq!(bytes, expected);
                assert_eq!(host.command(&raw).unwrap(), expected);
                for left in [0, 1, expected.len() / 2, expected.len() - 1] {
                    assert!(host.try_write_scrub(&raw, &mut Fails(left)).is_err());
                    assert_eq!(
                        host.scrub(&id, at).unwrap(),
                        control.scrub(&id, at).unwrap()
                    );
                }
            }
            for malformed in [
                br#"{"kind":"scrub","session":"p61_1","cursor":0,"extra":1}"#.to_vec(),
                br#"{"kind":"scrub","session":"p61_1","cursor":0,"cursor":1}"#.to_vec(),
                br#"{"kind":"scrub","session":"p61_1","cursor":0.1}"#.to_vec(),
                br#"{"kind":"scrub","session":"p61_1","cursor":4294967296}"#.to_vec(),
                br#"{"kind":"scrub","session":"p61_1","cursor":524289}"#.to_vec(),
                br#"{"kind":"scrub","session":"foreign","cursor":0}"#.to_vec(),
                b"{".to_vec(),
                vec![b' '; 2 * 1024 * 1024 + 1],
                serde_json::to_vec(&json!({"kind":"scrub","session":id,"cursor":at+1})).unwrap(),
            ] {
                let mut bytes = Vec::new();
                assert!(host.try_write_scrub(&malformed, &mut bytes).is_err());
                assert!(bytes.is_empty());
            }
            for raw in [
                json!({"kind":"step","session":id,"maxEvents":1}),
                json!({"kind":"close","session":id}),
            ] {
                let mut bytes = Vec::new();
                assert!(
                    !host
                        .try_write_scrub(&serde_json::to_vec(&raw).unwrap(), &mut bytes)
                        .unwrap()
                );
                assert!(bytes.is_empty());
                assert_eq!(
                    host.scrub(&id, at).unwrap(),
                    control.scrub(&id, at).unwrap()
                );
            }
        }
        assert_eq!(host.step(&id, 1).unwrap(), control.step(&id, 1).unwrap());
    }
}
