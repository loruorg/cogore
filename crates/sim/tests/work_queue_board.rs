#![cfg(feature = "labs")]
//! Real board preparation through the trusted source, part catalog and selection policy.
#[path = "../src/labs/work_queue/board.rs"]
mod board;
use board::compile_board;
use cogore_content::{
    BoardSnapshot, Connection, Endpoint, Part, PartCatalog, PartSpec, PropertySpec, PropertyValue,
    Protocol, Zone,
    work_queue::{CompletionMode, ReservationMode, WorkQueueSpec},
};
use serde_json::json;
use std::collections::BTreeMap;

fn catalog() -> PartCatalog {
    let producer: PartSpec = serde_json::from_str(include_str!(
        "../../../packages/content/catalog/parts/client.web.json"
    ))
    .unwrap();
    let worker: PartSpec = serde_json::from_str(include_str!(
        "../../../packages/content/catalog/parts/svc.worker.json"
    ))
    .unwrap();
    let mut queue = serde_json::to_value(&worker).unwrap();
    queue["id"] = json!("queue.work");
    queue["behaviour"] = json!("queue");
    queue["ports"] = json!([
        {"id":"in","dir":"in","protocols":["http2"],"maxLinks":1,"defaultSide":"left"},
        {"id":"out","dir":"out","protocols":["http2"],"maxLinks":8,"defaultSide":"right"}
    ]);
    queue["props"] = json!({
        "capacityJobs":{"type":"number","default":8,"min":1,"max":256,"integer":true,"editable":true},
        "visibilityTimeoutMs":{"type":"number","default":60,"min":1,"max":60000,"integer":true,"editable":true},
        "maxAttempts":{"type":"number","default":3,"min":1,"max":16,"integer":true,"editable":true},
        "retryDelayMs":{"type":"number","default":10,"min":0,"max":60000,"integer":true,"editable":true},
        "activeWorkers":{"type":"number","default":1,"min":1,"max":8,"integer":true,"editable":true},
        "deadLetters":{"type":"boolean","default":true,"editable":true},
        "reservationMode":{"type":"string","default":"compareAndSet","values":["compareAndSet","readThenWrite"],"editable":true},
        "completionMode":{"type":"string","default":"receipt","values":["receipt","jobId"],"editable":true}
    });
    let queue: PartSpec = serde_json::from_value(queue).unwrap();
    PartCatalog {
        version: "test.1".into(),
        parts: BTreeMap::from([
            (producer.id.clone(), producer),
            (worker.id.clone(), worker),
            (queue.id.clone(), queue),
        ]),
    }
}
fn source(workers: usize) -> WorkQueueSpec {
    WorkQueueSpec::parse_json(json!({
        "kind":"workQueue","schema":1,"horizonMs":1000,
        "bindings":{"producerId":"producer","queueId":"queue","workerIds":(0..workers).map(|i|format!("w{i}")).collect::<Vec<_>>()},
        "jobs":["first"],
        "operations":[
            {"id":"enqueue","atMs":0,"action":{"kind":"enqueue","jobId":"first"}},
            {"id":"reserve","atMs":1,"action":{"kind":"reserve","workerId":"w0","reservationId":"call","commitDelayMs":0}},
            {"id":"complete","atMs":20,"action":{"kind":"complete","workerId":"w0","reservationId":"call"}}
        ],
        "expected":{"completed":["first"],"deadLetters":[]},
        "defaults":{"capacityJobs":8,"visibilityTimeoutMs":60,"maxAttempts":3,"retryDelayMs":10,"activeWorkers":1,"deadLetters":true,"reservationMode":"compareAndSet","completionMode":"receipt"},
        "policy":{"capacityJobs":{"min":1,"max":256},"visibilityTimeoutMs":{"min":1,"max":60000},"maxAttempts":{"min":1,"max":16},"retryDelayMs":{"min":0,"max":60000},"activeWorkers":{"min":1,"max":workers},"deadLetters":[true,false],"reservationModes":["compareAndSet","readThenWrite"],"completionModes":["receipt","jobId"]}
    }).to_string().as_bytes()).unwrap()
}
fn actor(id: &str, kind: &str) -> Part {
    Part {
        id: id.into(),
        part_type: kind.into(),
        ..Part::default()
    }
}
fn link(id: &str, from: &str, to: &str) -> Connection {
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
        ..Connection::default()
    }
}
fn design(workers: usize) -> BoardSnapshot {
    let mut board = BoardSnapshot {
        catalog_version: "test.1".into(),
        ..BoardSnapshot::default()
    };
    board.parts.push(actor("producer", "client.web"));
    board.parts.push(actor("queue", "queue.work"));
    board
        .connections
        .push(link("producer_queue", "producer", "queue"));
    for at in 0..workers {
        let id = format!("w{at}");
        board.parts.push(actor(&id, "svc.worker"));
        board
            .connections
            .push(link(&format!("queue_{id}"), "queue", &id));
    }
    board
}
fn queue(board: &mut BoardSnapshot) -> &mut Part {
    board
        .parts
        .iter_mut()
        .find(|part| part.id == "queue")
        .unwrap()
}
fn number(board: &mut BoardSnapshot, key: &str, value: f64) {
    queue(board)
        .props
        .insert(key.into(), PropertyValue::Number(value));
}
fn value(board: &mut BoardSnapshot, key: &str, value: PropertyValue) {
    queue(board).props.insert(key.into(), value);
}
fn reject(board: &BoardSnapshot) {
    assert!(compile_board(&source(8), board, &catalog()).is_err());
}

#[test]
fn minimum_board_uses_only_catalog_queue_defaults() {
    let source = source(8);
    let board = design(1);
    let catalog = catalog();
    let checked = compile_board(&source, &board, &catalog).unwrap();
    assert_eq!(checked.source(), &source);
    assert_eq!(checked.selection().settings, source.defaults);
    assert_eq!(checked.board().parts.len(), 3);
    assert_eq!(checked.board().connections.len(), 2);
    assert_eq!(
        checked
            .board()
            .parts
            .iter()
            .map(|p| p.id.as_str())
            .collect::<Vec<_>>(),
        vec!["producer", "queue", "w0"]
    );
    assert_eq!(checked.board().parts[1].props.len(), 8);
    assert!(board.parts.iter().all(|p| p.props.is_empty()));
}

#[test]
fn all_eight_settings_are_selected_from_the_queue() {
    let mut board = design(8);
    for (key, n) in [
        ("capacityJobs", 256.0),
        ("visibilityTimeoutMs", 60000.0),
        ("maxAttempts", 16.0),
        ("retryDelayMs", 0.0),
        ("activeWorkers", 8.0),
    ] {
        number(&mut board, key, n);
    }
    value(&mut board, "deadLetters", PropertyValue::Bool(false));
    value(
        &mut board,
        "reservationMode",
        PropertyValue::Text("readThenWrite".into()),
    );
    value(
        &mut board,
        "completionMode",
        PropertyValue::Text("jobId".into()),
    );
    let checked = compile_board(&source(8), &board, &catalog()).unwrap();
    let selected = &checked.selection().settings;
    assert_eq!(
        (
            selected.capacity_jobs,
            selected.visibility_timeout_ms,
            selected.max_attempts,
            selected.retry_delay_ms,
            selected.active_workers
        ),
        (256, 60000, 16, 0, 8)
    );
    assert!(!selected.dead_letters);
    assert_eq!(selected.reservation_mode, ReservationMode::ReadThenWrite);
    assert_eq!(selected.completion_mode, CompletionMode::JobId);
}

#[test]
fn source_defaults_cannot_override_catalog_defaults_or_selected_props() {
    let mut source = source(8);
    source.defaults.capacity_jobs = 17;
    let mut board = design(1);
    assert_eq!(
        compile_board(&source, &board, &catalog())
            .unwrap()
            .selection()
            .settings
            .capacity_jobs,
        8
    );
    number(&mut board, "capacityJobs", 23.0);
    assert_eq!(
        compile_board(&source, &board, &catalog())
            .unwrap()
            .selection()
            .settings
            .capacity_jobs,
        23
    );
    source.policy.capacity_jobs.min = 17;
    queue(&mut board).props.clear();
    assert!(compile_board(&source, &board, &catalog()).is_err());
}

#[test]
fn optional_workers_remain_present_or_absent_without_becoming_active() {
    for count in 1..=8 {
        let board = design(count);
        let source = source(8);
        let checked = compile_board(&source, &board, &catalog()).unwrap();
        assert_eq!(checked.selection().settings.active_workers, 1);
        assert_eq!(checked.source().bindings.worker_ids.len(), 8);
        assert_eq!(checked.board().parts.len(), count + 2);
        assert_eq!(checked.board().connections.len(), count + 1);
    }
}

#[test]
fn active_workers_follow_protected_order_and_must_be_present() {
    let mut source = source(8);
    source.bindings.worker_ids.swap(0, 7);
    let mut board = design(1);
    assert!(compile_board(&source, &board, &catalog()).is_err());
    board.parts[2].id = "w7".into();
    board.connections[1].to.node = "w7".into();
    assert!(compile_board(&source, &board, &catalog()).is_ok());
    number(&mut board, "activeWorkers", 2.0);
    assert!(compile_board(&source, &board, &catalog()).is_err());
}

#[test]
fn exact_roles_do_not_follow_labels_or_id_prefixes() {
    for (at, wrong) in [(0, "svc.worker"), (1, "queue.rabbit"), (2, "client.web")] {
        let mut board = design(1);
        board.parts[at].part_type = wrong.into();
        reject(&board);
    }
    let mut board = design(1);
    board.parts[2].id = "w0_extra".into();
    board.connections[1].to.node = "w0_extra".into();
    reject(&board);
    for at in 0..3 {
        let mut board = design(1);
        board.parts.remove(at);
        reject(&board);
    }
    reject(&BoardSnapshot::default());
}

#[test]
fn exact_part_and_link_limits_and_no_zones_are_enforced() {
    let full = design(8);
    assert_eq!((full.parts.len(), full.connections.len()), (10, 9));
    assert!(compile_board(&source(8), &full, &catalog()).is_ok());
    let mut changed = full.clone();
    changed.parts.push(actor("extra", "svc.worker"));
    reject(&changed);
    let mut changed = full.clone();
    changed.connections.push(link("extra", "producer", "queue"));
    reject(&changed);
    let mut changed = full.clone();
    changed.zones.push(Zone {
        id: "zone".into(),
        w: 100.0,
        h: 100.0,
        ..Zone::default()
    });
    reject(&changed);
    let mut changed = full;
    changed.parts[0].parent = Some("queue".into());
    reject(&changed);
}

#[test]
fn duplicate_and_invalid_ids_reject_before_normalization() {
    let mut board = design(1);
    board.parts[2].id = "producer".into();
    reject(&board);
    let mut board = design(1);
    board.connections[1].id = "producer".into();
    reject(&board);
    let mut board = design(1);
    board.connections[1].id = board.connections[0].id.clone();
    reject(&board);
    for id in ["", "bad.id", "line\n", "xxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxx"] {
        let mut board = design(1);
        board.connections[0].id = id.into();
        reject(&board);
    }
}

#[test]
fn topology_rejects_missing_duplicate_reversed_and_wrong_port_links() {
    for at in 0..2 {
        let mut board = design(1);
        board.connections.remove(at);
        reject(&board);
    }
    let mut board = design(1);
    board.connections.push(link("repeat", "producer", "queue"));
    reject(&board);
    for at in 0..2 {
        let mut board = design(1);
        let edge = &mut board.connections[at];
        std::mem::swap(&mut edge.from, &mut edge.to);
        reject(&board);
        let mut board = design(1);
        board.connections[at].from.port = "in".into();
        reject(&board);
        let mut board = design(1);
        board.connections[at].to.port = "out".into();
        reject(&board);
        let mut board = design(1);
        board.connections[at].protocol = Protocol::Http1;
        reject(&board);
        let mut board = design(1);
        board.connections[at].cut = true;
        reject(&board);
    }
    let mut board = design(1);
    board.connections[1].from.node = "producer".into();
    reject(&board);
    let mut board = design(1);
    board.connections[1].to.node = "unbound".into();
    reject(&board);
}

#[test]
fn every_present_inactive_worker_still_needs_its_exact_link_and_defaults() {
    let mut board = design(2);
    board.connections.pop();
    reject(&board);
    let mut board = design(2);
    board.parts[3]
        .props
        .insert("vcpu".into(), PropertyValue::Number(2.0));
    reject(&board);
}

#[test]
fn every_non_topology_connection_field_must_keep_its_default() {
    let edits = vec![
        (vec!["bandwidth"], json!(1000)),
        (vec!["latency"], json!(0)),
        (vec!["medium"], json!("smf")),
        (vec!["lengthM"], json!(0)),
        (vec!["tls"], json!(false)),
        (vec!["loss"], json!(0.00000001)),
        (vec!["timeoutMs"], json!(10000.00000001)),
        (vec!["retries"], json!(1)),
        (vec!["jitter"], json!(0)),
        (vec!["dir"], json!("one")),
        (vec!["backoff", "kind"], json!("fixed")),
        (vec!["backoff", "baseMs"], json!(101)),
        (vec!["backoff", "maxMs"], json!(30001)),
        (vec!["pool", "maxConnections"], json!(7)),
        (vec!["pool", "idleTimeoutMs"], json!(30001)),
        (vec!["pool", "keepAlive"], json!(false)),
    ];
    for (path, change) in edits {
        let mut raw = serde_json::to_value(design(1)).unwrap();
        let mut field = &mut raw["connections"][0];
        for key in path {
            field = &mut field[key];
        }
        *field = change;
        reject(&serde_json::from_value(raw).unwrap());
    }
}

#[test]
fn every_numeric_setting_checks_exact_values_before_board_rounding() {
    for (key, lower, upper) in [
        ("capacityJobs", 1.0, 256.0),
        ("visibilityTimeoutMs", 1.0, 60000.0),
        ("maxAttempts", 1.0, 16.0),
        ("retryDelayMs", 0.0, 60000.0),
        ("activeWorkers", 1.0, 8.0),
    ] {
        for n in [lower, upper] {
            let mut board = design(8);
            number(&mut board, key, n);
            assert!(
                compile_board(&source(8), &board, &catalog()).is_ok(),
                "{key}: {n}"
            );
        }
        for n in [
            -1.0,
            -0.0,
            upper + 1.0,
            upper + 0.0000001,
            1.00000001,
            f64::NAN,
            f64::INFINITY,
            f64::NEG_INFINITY,
        ] {
            let mut board = design(8);
            number(&mut board, key, n);
            let before = queue(&mut board).props[key].number().unwrap().to_bits();
            reject(&board);
            assert_eq!(
                queue(&mut board).props[key].number().unwrap().to_bits(),
                before
            );
        }
        for invalid in [
            PropertyValue::Text("1".into()),
            PropertyValue::Bool(true),
            PropertyValue::TextList(vec!["1".into()]),
        ] {
            let mut board = design(8);
            value(&mut board, key, invalid);
            reject(&board);
        }
        if lower > 0.0 {
            let mut board = design(8);
            number(&mut board, key, 0.0);
            reject(&board);
        }
    }
}

#[test]
fn boolean_and_modes_use_exact_types_and_values() {
    for (key, bad) in [
        ("deadLetters", PropertyValue::Text("true".into())),
        ("deadLetters", PropertyValue::Number(1.0)),
        (
            "reservationMode",
            PropertyValue::Text("compareandset".into()),
        ),
        ("reservationMode", PropertyValue::Bool(true)),
        ("completionMode", PropertyValue::Text("receipt ".into())),
        ("completionMode", PropertyValue::Text("unknown".into())),
    ] {
        let mut board = design(1);
        value(&mut board, key, bad);
        reject(&board);
    }
}

#[test]
fn trusted_queue_defaults_cannot_supply_invalid_or_missing_settings() {
    for invalid in [-0.0, 10.00000001, 60001.0, f64::NAN] {
        let mut catalog = catalog();
        let PropertySpec::Number { default, .. } = catalog
            .parts
            .get_mut("queue.work")
            .unwrap()
            .props
            .get_mut("retryDelayMs")
            .unwrap()
        else {
            unreachable!()
        };
        *default = invalid;
        assert!(compile_board(&source(8), &design(1), &catalog).is_err());
    }
    let mut catalog = catalog();
    catalog
        .parts
        .get_mut("queue.work")
        .unwrap()
        .props
        .remove("maxAttempts");
    assert!(compile_board(&source(8), &design(1), &catalog).is_err());
}

#[test]
fn trusted_catalog_ranges_apply_in_addition_to_source_policy() {
    let mut catalog = catalog();
    let PropertySpec::Number { max, .. } = catalog
        .parts
        .get_mut("queue.work")
        .unwrap()
        .props
        .get_mut("capacityJobs")
        .unwrap()
    else {
        unreachable!()
    };
    *max = 16.0;
    let mut board = design(1);
    number(&mut board, "capacityJobs", 17.0);
    assert!(compile_board(&source(8), &board, &catalog).is_err());
}

#[test]
fn explicit_values_cannot_conceal_invalid_catalog_defaults() {
    let source = source(8);
    let original_catalog = catalog();
    let explicit = compile_board(&source, &design(1), &original_catalog)
        .unwrap()
        .board()
        .clone();
    for key in [
        "capacityJobs",
        "visibilityTimeoutMs",
        "maxAttempts",
        "retryDelayMs",
        "activeWorkers",
    ] {
        for invalid in [-0.0, 1.00000001, f64::NAN] {
            let mut catalog = original_catalog.clone();
            let PropertySpec::Number { default, .. } = catalog
                .parts
                .get_mut("queue.work")
                .unwrap()
                .props
                .get_mut(key)
                .unwrap()
            else {
                unreachable!()
            };
            *default = invalid;
            assert!(
                compile_board(&source, &explicit, &catalog).is_err(),
                "{key}: {invalid}"
            );
        }
    }
    for key in ["reservationMode", "completionMode"] {
        let mut catalog = original_catalog.clone();
        let PropertySpec::String { default, .. } = catalog
            .parts
            .get_mut("queue.work")
            .unwrap()
            .props
            .get_mut(key)
            .unwrap()
        else {
            unreachable!()
        };
        *default = "unknown".into();
        assert!(compile_board(&source, &explicit, &catalog).is_err());
    }
    let mut catalog = original_catalog.clone();
    catalog.parts.get_mut("queue.work").unwrap().props.insert(
        "deadLetters".into(),
        PropertySpec::String {
            default: "true".into(),
            values: vec!["true".into()],
            editable: true,
        },
    );
    assert!(compile_board(&source, &explicit, &catalog).is_err());
    let mut catalog = original_catalog;
    let PropertySpec::Number { max, .. } = catalog
        .parts
        .get_mut("queue.work")
        .unwrap()
        .props
        .get_mut("capacityJobs")
        .unwrap()
    else {
        unreachable!()
    };
    *max = 4.0;
    let mut valid_value = explicit;
    number(&mut valid_value, "capacityJobs", 4.0);
    assert!(compile_board(&source, &valid_value, &catalog).is_err());
}

#[test]
fn invalid_large_selected_values_reject_before_board_preparation() {
    let mut board = design(1);
    value(
        &mut board,
        "capacityJobs",
        PropertyValue::TextList(vec!["x".repeat(1024); 4096]),
    );
    let values = &queue(&mut board).props["capacityJobs"];
    let PropertyValue::TextList(values) = values else {
        unreachable!()
    };
    let pointer = values.as_ptr();
    reject(&board);
    let PropertyValue::TextList(values) = &queue(&mut board).props["capacityJobs"] else {
        unreachable!()
    };
    assert_eq!(values.as_ptr(), pointer);
    assert_eq!(values.len(), 4096);
}

#[test]
fn trusted_port_direction_protocol_and_link_limits_are_checked() {
    for (port, field, value) in [
        (0, "dir", json!("out")),
        (1, "protocols", json!(["http1"])),
        (1, "maxLinks", json!(1)),
    ] {
        let mut catalog = catalog();
        let mut queue = serde_json::to_value(&catalog.parts["queue.work"]).unwrap();
        queue["ports"][port][field] = value;
        catalog
            .parts
            .insert("queue.work".into(), serde_json::from_value(queue).unwrap());
        let error = compile_board(&source(8), &design(2), &catalog)
            .err()
            .unwrap();
        assert!(error.message.contains("port"), "{error}");
    }
}

#[test]
fn every_authored_edit_policy_is_enforced() {
    for (key, chosen) in [
        ("capacityJobs", 9.0),
        ("visibilityTimeoutMs", 61.0),
        ("maxAttempts", 4.0),
        ("retryDelayMs", 0.0),
        ("activeWorkers", 2.0),
    ] {
        let mut raw = serde_json::to_value(source(8)).unwrap();
        let n = raw["defaults"][key].clone();
        raw["policy"][key] = json!({"min":n,"max":n});
        let source = WorkQueueSpec::parse_json(raw.to_string().as_bytes()).unwrap();
        let mut board = design(8);
        number(&mut board, key, chosen);
        assert!(compile_board(&source, &board, &catalog()).is_err());
    }
    for (policy, key, allowed, chosen) in [
        ("deadLetters", "deadLetters", json!(true), json!(false)),
        (
            "reservationModes",
            "reservationMode",
            json!("compareAndSet"),
            json!("readThenWrite"),
        ),
        (
            "completionModes",
            "completionMode",
            json!("receipt"),
            json!("jobId"),
        ),
    ] {
        let mut raw = serde_json::to_value(source(8)).unwrap();
        raw["policy"][policy] = json!([allowed]);
        let source = WorkQueueSpec::parse_json(raw.to_string().as_bytes()).unwrap();
        let mut board = design(1);
        value(&mut board, key, serde_json::from_value(chosen).unwrap());
        assert!(compile_board(&source, &board, &catalog()).is_err());
    }
}

#[test]
fn actor_props_cannot_change_service_or_round_back_to_defaults() {
    for (at, key, changed) in [
        (0, "connections", 1000.00000001),
        (0, "radioLatencyMs", 0.00000001),
        (2, "vcpu", 1.00000001),
        (2, "replicas", 2.0),
    ] {
        let mut board = design(1);
        board.parts[at]
            .props
            .insert(key.into(), PropertyValue::Number(changed));
        reject(&board);
    }
    let mut board = design(1);
    board.parts[0]
        .props
        .insert("keepAlive".into(), PropertyValue::Bool(false));
    reject(&board);
    let mut board = design(1);
    board.parts[2]
        .props
        .insert("region".into(), PropertyValue::Text("not-a-region".into()));
    reject(&board);
}

#[test]
fn queue_rejects_extra_settings_even_when_a_catalog_declares_them() {
    let mut board = design(1);
    value(&mut board, "vcpu", PropertyValue::Number(1.0));
    reject(&board);
    let mut catalog = catalog();
    catalog.parts.get_mut("queue.work").unwrap().props.insert(
        "vcpu".into(),
        PropertySpec::Number {
            default: 1.0,
            min: 1.0,
            max: 2.0,
            integer: true,
            editable: true,
            unit: None,
        },
    );
    assert!(compile_board(&source(8), &design(1), &catalog).is_err());
}

#[test]
fn placement_floats_are_valid_and_do_not_change_selected_settings() {
    let mut board = design(1);
    for actor in &mut board.parts {
        actor.x = 1.12345678;
        actor.y = -2.12345678;
        actor
            .props
            .insert("lat".into(), PropertyValue::Number(51.507351));
        actor
            .props
            .insert("lon".into(), PropertyValue::Number(180.0));
    }
    let checked = compile_board(&source(8), &board, &catalog()).unwrap();
    assert_eq!(checked.selection().settings, source(8).defaults);
    for actor in &checked.board().parts {
        assert_eq!(actor.x, 1.123457);
        assert_eq!(actor.y, -2.123457);
        assert_eq!(actor.props["lon"].number(), Some(-180.0));
    }
}

#[test]
fn invalid_and_partial_map_coordinates_reject_on_every_actor() {
    for at in 0..3 {
        let mut board = design(1);
        board.parts[at]
            .props
            .insert("lat".into(), PropertyValue::Number(0.0));
        reject(&board);
        for lat in [90.00000001, f64::NAN, f64::INFINITY] {
            let mut board = design(1);
            board.parts[at]
                .props
                .insert("lat".into(), PropertyValue::Number(lat));
            board.parts[at]
                .props
                .insert("lon".into(), PropertyValue::Number(0.0));
            reject(&board);
        }
    }
}

#[test]
fn explicit_defaults_and_canonical_reload_preserve_the_owned_design() {
    let source = source(8);
    let catalog = catalog();
    let mut board = design(1);
    board.parts.reverse();
    board.connections.reverse();
    let first = compile_board(&source, &board, &catalog).unwrap();
    let restored: BoardSnapshot =
        serde_json::from_slice(&serde_json::to_vec(first.board()).unwrap()).unwrap();
    let second = compile_board(&source, &restored, &catalog).unwrap();
    assert_eq!(first.board(), second.board());
    assert_eq!(first.selection(), second.selection());
    assert_eq!(first.source(), second.source());
}

#[test]
fn checked_design_owns_the_complete_input_after_callers_change() {
    let mut source = source(8);
    let mut board = design(1);
    let catalog = catalog();
    let before_source = source.clone();
    let checked = compile_board(&source, &board, &catalog).unwrap();
    number(&mut board, "capacityJobs", 256.0);
    source.operations.clear();
    source.bindings.worker_ids.clear();
    source.horizon_ms = 0;
    assert_eq!(checked.source(), &before_source);
    assert_eq!(checked.selection().settings.capacity_jobs, 8);
    assert_eq!(
        checked.board().parts[1].props["capacityJobs"].number(),
        Some(8.0)
    );
}

#[test]
fn errors_do_not_mutate_board_source_or_catalog() {
    let source = source(8);
    let catalog = catalog();
    let mut board = design(1);
    board.connections[0].loss = 0.1;
    let source_before = source.clone();
    let board_before = board.clone();
    let catalog_before = serde_json::to_value(&catalog).unwrap();
    assert!(compile_board(&source, &board, &catalog).is_err());
    assert_eq!(source, source_before);
    assert_eq!(board, board_before);
    assert_eq!(serde_json::to_value(&catalog).unwrap(), catalog_before);
}

#[test]
fn source_catalog_and_board_identity_errors_fail_closed() {
    let mut invalid_source = source(8);
    invalid_source.schema = 2;
    assert!(compile_board(&invalid_source, &design(1), &catalog()).is_err());
    let source = source(8);
    let mut board = design(1);
    board.schema = 2;
    assert!(compile_board(&source, &board, &catalog()).is_err());
    let mut board = design(1);
    board.catalog_version = "old".into();
    assert!(compile_board(&source, &board, &catalog()).is_err());
    for missing in ["client.web", "queue.work", "svc.worker"] {
        let mut catalog = catalog();
        catalog.parts.remove(missing);
        assert!(compile_board(&source, &design(1), &catalog).is_err());
    }
    let mut catalog = catalog();
    catalog.parts.get_mut("queue.work").unwrap().id = "queue.rabbit".into();
    assert!(compile_board(&source, &design(1), &catalog).is_err());
}
