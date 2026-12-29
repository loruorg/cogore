#![cfg(feature = "labs")]
//! New loader checks. The old fixed-catalog constructor remains a separate path.
use cogore_content::{
    BoardSnapshot, CorePack, LevelSpec, PartCatalog,
    work_queue_v2::{WorkQueueActorRoleV2, WorkQueueSpecV2},
};
use cogore_sim::{
    SimInput, SimOptions, Simulator, labs::checked_queue::CheckedQueueSession,
    resources::Resources, session::ControlSession,
};
use serde_json::{Value, json};
use std::collections::BTreeMap;

fn fixture() -> (Value, Value, Value) {
    let mut catalog: Value =
        serde_json::from_str(include_str!("fixtures/work_queue_v2/catalog.json")).unwrap();
    catalog["parts"]["queue.producer"]["behaviour"] = json!("client");
    let mut prices = serde_json::to_value(&Resources::builtin().prices).unwrap();
    for (id, part) in catalog["parts"].as_object_mut().unwrap() {
        part["priceItem"] = json!(id);
        part["behaviour"] = json!(match id.as_str() {
            "queue.producer" => "client",
            "queue.inbox" => "queue",
            "queue.records" => "kv_db",
            _ => "service",
        });
        prices["items"][id] = json!({"unit":"month","usd":1});
    }
    let mut given: Value =
        serde_json::from_str(include_str!("fixtures/work_queue_v2/boards/given.json")).unwrap();
    for part in given["parts"].as_array_mut().unwrap() {
        part["locked"] = json!(true);
    }
    let mut level: Value = serde_json::from_str(include_str!(
        "../../../packages/content/levels/queue/queue-01.json"
    ))
    .unwrap();
    let source =
        WorkQueueSpecV2::parse_json(include_bytes!("fixtures/work_queue_v2/sources/s1.json"))
            .unwrap();
    level["type"] = json!("build");
    level["simVersion"] = json!(cogore_sim::SIM_VERSION);
    level["seed"] = json!("0");
    level["given"] = given;
    level["lab"] = json!({"kind":"workQueue","source":source});
    level["traffic"]["classes"][0]["from"] = json!("wqProducer01");
    level["limits"] = json!({"maxParts":24,"allowedParts":catalog["parts"].as_object().unwrap().keys().collect::<Vec<_>>()});
    level["targets"] =
        json!([{"metric":"dataMismatches","max":0},{"metric":"completionTime","max":1}]);
    level["stars"]["third"] = json!({"metric":"completionTime","max":1});
    (level, prices, catalog)
}
fn load(
    level: &Value,
    prices: &Value,
    catalog: &Value,
) -> Result<ControlSession, cogore_sim::SimError> {
    ControlSession::load_work_queue_v2(
        &level.to_string(),
        &prices.to_string(),
        &catalog.to_string(),
    )
}
fn assert_rejected(level: &Value, prices: &Value, catalog: &Value, reason: &str) {
    let error = load(level, prices, catalog)
        .err()
        .expect("invalid input was accepted")
        .to_string();
    assert!(error.contains(reason), "{error}; wanted {reason}");
}
fn first_difference(path: &str, a: &Value, b: &Value) -> Option<String> {
    if a == b {
        return None;
    }
    match (a, b) {
        (Value::Object(a), Value::Object(b)) => {
            for key in a.keys().chain(b.keys()) {
                if let Some(diff) = first_difference(
                    &format!("{path}/{key}"),
                    a.get(key).unwrap_or(&Value::Null),
                    b.get(key).unwrap_or(&Value::Null),
                ) {
                    return Some(diff);
                }
            }
        }
        (Value::Array(a), Value::Array(b)) if a.len() == b.len() => {
            for (i, (a, b)) in a.iter().zip(b).enumerate() {
                if let Some(diff) = first_difference(&format!("{path}/{i}"), a, b) {
                    return Some(diff);
                }
            }
        }
        _ => {}
    }
    Some(format!("{path}: {a} differs from {b}"))
}

fn parity(
    level: &LevelSpec,
    board: &BoardSnapshot,
    par: Option<&cogore_content::ParValues>,
    data: &Resources,
) {
    let subset = PartCatalog {
        version: data.catalog.version.clone(),
        parts: data
            .catalog
            .parts
            .iter()
            .filter(|(id, _)| WorkQueueActorRoleV2::from_catalog_id(id).is_some())
            .map(|(id, part)| (id.clone(), part.clone()))
            .collect(),
    };
    let mut session = ControlSession::load_work_queue_v2(
        &serde_json::to_string(level).unwrap(),
        &serde_json::to_string(&data.prices).unwrap(),
        &serde_json::to_string(&subset).unwrap(),
    )
    .unwrap();
    session
        .set_board(&serde_json::to_string(board).unwrap())
        .unwrap();
    let options = json!({"par":par,"visual":false,"timeline":false}).to_string();
    let expected = SimInput {
        level: level.clone(),
        board: board.clone(),
        seed: level.seed,
        options: SimOptions {
            visual: false,
            timeline: false,
            ..Default::default()
        },
        answer: None,
        checkpoints: vec![],
        lab: None,
        par: par.cloned(),
    };
    assert_eq!(
        serde_json::to_value(session.input(&options).unwrap()).unwrap(),
        serde_json::to_value(&expected).unwrap(),
        "typed input changed"
    );
    let mut merged = (*Resources::builtin()).clone();
    merged.catalog.version = subset.version.clone();
    merged.catalog.parts.extend(subset.parts.clone());
    for (name, left, right) in [
        (
            "catalog",
            serde_json::to_value(&merged.catalog).unwrap(),
            serde_json::to_value(&data.catalog).unwrap(),
        ),
        (
            "protocols",
            serde_json::to_value(&merged.protocols).unwrap(),
            serde_json::to_value(&data.protocols).unwrap(),
        ),
        (
            "network",
            serde_json::to_value(&merged.network).unwrap(),
            serde_json::to_value(&data.network).unwrap(),
        ),
    ] {
        assert_eq!(first_difference(name, &left, &right), None);
    }
    let mut native = CheckedQueueSession::open(&expected, data).unwrap();
    let mut loaded = session.checked_work_queue(&options).unwrap();
    assert_eq!(native.view().unwrap(), loaded.view().unwrap());
    native.finish().unwrap();
    loaded.finish().unwrap();
    assert_eq!(native.view().unwrap(), loaded.view().unwrap());
    let expected = Simulator::new(
        data.catalog.clone(),
        data.protocols.clone(),
        data.network.clone(),
        data.prices.clone(),
    )
    .run(&expected)
    .unwrap();
    let actual = session.run_lab(&options).unwrap();
    assert!(expected.report.pass);
    assert_eq!(actual.report, expected.report);
    assert_eq!(actual.hash, expected.hash);
}

#[test]
fn six_role_loader_reproduces_full_native_resources_and_report() {
    let (level, prices, catalog) = fixture();
    let mut data = (*Resources::builtin()).clone();
    let selected: PartCatalog = serde_json::from_value(catalog).unwrap();
    data.catalog.version = selected.version;
    data.catalog.parts.extend(selected.parts);
    data.prices = serde_json::from_value(prices).unwrap();
    let level: LevelSpec = serde_json::from_str(&level.to_string()).unwrap();
    let mut board: BoardSnapshot = serde_json::from_str(include_str!(
        "fixtures/work_queue_v2/boards/final-central.json"
    ))
    .unwrap();
    for part in &mut board.parts {
        if ["queue.producer", "queue.inbox", "queue.worker"].contains(&part.part_type.as_str()) {
            part.locked = true;
        }
    }
    parity(&level, &board, None, &data);
}

#[test]
fn rejects_other_models_and_keeps_original_constructor_unchanged() {
    let (level, prices, catalog) = fixture();
    assert!(
        ControlSession::load(
            &level.to_string(),
            &prices.to_string(),
            catalog["version"].as_str().unwrap()
        )
        .is_err()
    );
    for lab in [
        Value::Null,
        json!({"kind":"clock","mode":"last_write_wins","nodes":[],"writes":[]}),
    ] {
        let mut candidate = level.clone();
        candidate["lab"] = lab;
        assert_rejected(&candidate, &prices, &catalog, "no V2 queue source");
    }
    let challenge: Value = serde_json::from_str(include_str!(
        "../../cli/tests/fixtures/work-queue-v1/challenges/work-queue.json"
    ))
    .unwrap();
    let v1 = challenge["stages"][0]["level"].to_string();
    assert!(
        ControlSession::load_work_queue_v2(&v1, &prices.to_string(), &catalog.to_string()).is_err()
    );
    let old = include_str!("../../../packages/content/levels/quorum/quorum-17.json");
    let prices = include_str!("../../../packages/content/prices/2026-10.json");
    assert!(ControlSession::load(old, prices, "1").is_ok());
}

#[test]
fn closes_role_ids_ports_defaults_and_prices_even_for_unused_roles() {
    let (level, prices, catalog) = fixture();
    for (path, value, reason) in [
        ("/parts/queue.timer/id", json!("queue.records"), "role ID"),
        ("/parts/queue.timer/behaviour", json!("client"), "behavior"),
        (
            "/parts/queue.timer/priceItem",
            json!("queue.rabbit"),
            "price item",
        ),
        ("/parts/queue.timer/ports/0/dir", json!("both"), "direction"),
        (
            "/parts/queue.timer/ports/0/protocols",
            json!(["http1"]),
            "protocol",
        ),
        ("/parts/queue.timer/ports/0/maxLinks", json!(0), "bound"),
        (
            "/parts/queue.timer/ports/0/id",
            json!("reserve"),
            "another role",
        ),
        (
            "/parts/queue.timer/props/retryDelayMs/default",
            json!(999),
            "default",
        ),
        (
            "/parts/queue.timer/props/retryDelayMs/integer",
            json!(false),
            "integer schema",
        ),
        (
            "/parts/queue.timer/props/retryDelayMs/min",
            json!(-1),
            "range",
        ),
        (
            "/parts/queue.timer/props/retryDelayMs/max",
            json!(60001),
            "range",
        ),
    ] {
        let mut value_catalog = catalog.clone();
        *value_catalog.pointer_mut(path).unwrap() = value;
        assert_rejected(&level, &prices, &value_catalog, reason);
    }
    let mut changed = catalog.clone();
    changed["parts"]
        .as_object_mut()
        .unwrap()
        .remove("queue.timer");
    assert_rejected(&level, &prices, &changed, "six V2");
    changed = catalog.clone();
    changed["parts"]["queue.rabbit"] =
        serde_json::to_value(&Resources::builtin().catalog.parts["queue.rabbit"]).unwrap();
    assert_rejected(&level, &prices, &changed, "six V2");
    changed = catalog.clone();
    changed["parts"]["queue.timer"]["ports"]
        .as_array_mut()
        .unwrap()
        .pop();
    assert_rejected(&level, &prices, &changed, "port is missing");
    changed = catalog.clone();
    let port = changed["parts"]["queue.timer"]["ports"][0].clone();
    changed["parts"]["queue.timer"]["ports"]
        .as_array_mut()
        .unwrap()
        .push(port);
    assert_rejected(&level, &prices, &changed, "direction");
    for (path, value, reason) in [
        ("/version", json!("different"), "price identity"),
        ("/currency", json!("EUR"), "USD"),
        ("/items/queue.timer/unit", json!("gb"), "monthly price"),
        ("/items/queue.timer/usd", json!(-1), "nonnegative"),
    ] {
        let mut changed = prices.clone();
        *changed.pointer_mut(path).unwrap() = value;
        assert_rejected(&level, &changed, &catalog, reason);
    }
    let mut changed = prices.clone();
    changed["items"]
        .as_object_mut()
        .unwrap()
        .remove("queue.timer");
    assert_rejected(&level, &changed, &catalog, "price item");
}

#[test]
fn applies_native_identity_source_anchor_and_route_checks() {
    let (level, prices, catalog) = fixture();
    for (path, value, reason) in [
        (
            "/given/catalogVersion",
            json!("different"),
            "catalog identity",
        ),
        ("/given/priceTable", json!("different"), "price identity"),
        ("/simVersion", json!("different"), "version"),
        ("/type", json!("tune"), "Build"),
        ("/given/parts/1/locked", json!(false), "protected"),
        ("/given/connections/0/to/port", json!("transaction"), "port"),
    ] {
        let mut changed = level.clone();
        *changed.pointer_mut(path).unwrap() = value;
        assert_rejected(&changed, &prices, &catalog, reason);
    }
    let mut changed = level.clone();
    changed["given"]["parts"] = json!([]);
    changed["given"]["connections"] = json!([]);
    assert!(load(&changed, &prices, &catalog).is_err());
    let raw = level
        .to_string()
        .replace("\"schema\":2", "\"schema\":2.0000000000000001");
    assert_ne!(raw, level.to_string());
    assert!(
        ControlSession::load_work_queue_v2(&raw, &prices.to_string(), &catalog.to_string())
            .is_err()
    );
}

#[test]
fn rejects_duplicate_unknown_and_deep_resource_fields_before_buffering() {
    let (level, prices, catalog) = fixture();
    let cat = catalog.to_string();
    let price = prices.to_string();
    let level = level.to_string();
    let part = catalog["parts"]["queue.timer"].to_string();
    let duplicate_part = cat.replace(
        "\"parts\":{",
        &format!("\"parts\":{{\"queue.timer\":{part},"),
    );
    let duplicate_price = price.replace(
        "\"items\":{",
        "\"items\":{\"queue.timer\":{\"usd\":1,\"unit\":\"month\"},",
    );
    let duplicate_property = cat.replace("\"retryDelayMs\":{", "\"retryDelayMs\":{\"default\":1,");
    for raw in [&duplicate_part, &duplicate_property] {
        let error = ControlSession::load_work_queue_v2(&level, &price, raw)
            .err()
            .unwrap()
            .to_string();
        assert!(error.contains("repeated"), "{error}");
    }
    assert!(
        ControlSession::load_work_queue_v2(&level, &duplicate_price, &cat)
            .err()
            .unwrap()
            .to_string()
            .contains("repeated")
    );
    for raw in [
        format!("{{\"unknown\":0,{}", &cat[1..]),
        format!(
            "{{\"unknown\":{}0{},{}",
            "[".repeat(33),
            "]".repeat(33),
            &cat[1..]
        ),
        format!(
            "{{\"unknown\":[{}],{}",
            vec!["0"; 1025].join(","),
            &cat[1..]
        ),
    ] {
        assert!(ControlSession::load_work_queue_v2(&level, &price, &raw).is_err());
    }
    let mut many = BTreeMap::new();
    for i in 0..1025 {
        many.insert(format!("item{i}"), json!({"unit":"month","usd":1}));
    }
    let mut prices: Value = serde_json::from_str(&price).unwrap();
    prices["items"] = json!(many);
    assert!(
        ControlSession::load_work_queue_v2(&level, &prices.to_string(), &cat)
            .err()
            .unwrap()
            .to_string()
            .contains("1024")
    );
}

#[test]
fn checks_exact_byte_bounds_before_allocating_typed_resources() {
    let (level, prices, catalog) = fixture();
    let original = [level.to_string(), prices.to_string(), catalog.to_string()];
    for (index, bound) in [
        (0, 2 * 1024 * 1024 + 64 * 1024),
        (1, 256 * 1024),
        (2, 64 * 1024),
    ] {
        let mut values = original.clone();
        values[index].push_str(&" ".repeat(bound - values[index].len()));
        assert!(ControlSession::load_work_queue_v2(&values[0], &values[1], &values[2]).is_ok());
        values[index].push(' ');
        assert!(
            ControlSession::load_work_queue_v2(&values[0], &values[1], &values[2])
                .err()
                .unwrap()
                .to_string()
                .contains("exceeds")
        );
    }
}

#[test]
#[ignore = "requires a checked private pack; set WORK_QUEUE_V2_PACK to its core.json"]
fn private_pack_matches_native_for_two_carried_boards_six_stages_and_final() {
    let path = std::env::var("WORK_QUEUE_V2_PACK").expect("set WORK_QUEUE_V2_PACK");
    let pack: CorePack = serde_json::from_slice(&std::fs::read(&path).unwrap()).unwrap();
    let content = std::path::Path::new(&path)
        .parent()
        .unwrap()
        .parent()
        .unwrap()
        .parent()
        .unwrap()
        .join("packages/content/challenges");
    let challenge = &pack.challenges["work-queue"];
    let mut count = 0;
    for stage in &challenge.spec.stages {
        let built = &challenge.stages[&stage.id];
        let data = Resources {
            catalog: pack.catalog.clone(),
            protocols: pack.protocols.clone(),
            network: pack.network.clone(),
            prices: pack.prices[&built.spec.price_table].clone(),
        };

        for design in ["ref", "alt"] {
            let board: BoardSnapshot = serde_json::from_slice(
                &std::fs::read(content.join(format!("work-queue.{design}.json"))).unwrap(),
            )
            .unwrap();
            parity(&built.spec, &board, Some(&built.par), &data);
            count += 1;
            if stage.id == challenge.spec.stages.last().unwrap().id {
                let mut burn_in = built.spec.clone();
                burn_in.seed = challenge.spec.burn_in.seed;
                burn_in.events.extend(challenge.spec.burn_in.events.clone());
                parity(&burn_in, &board, Some(&built.par), &data);
                count += 1;
            }
        }
    }
    assert_eq!(count, 14);
}
