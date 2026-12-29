#![cfg(feature = "labs")]
//! Exact mixed-pack selection, native execution, and browser-host input parity.
use cogore_content::{BoardSnapshot, CorePack, LevelSpec, PartCatalog};
use cogore_sim::{SimInput, SimOptions, Simulator, resources::Resources, session::ControlSession};
use serde_json::{Value, json};

fn fixture() -> (CorePack, Value) {
    let author: Value = serde_json::from_str(include_str!(
        "../../../packages/board/src/model/queue-v2.fixture.json"
    ))
    .unwrap();
    let base = Resources::builtin();
    let catalog: PartCatalog = serde_json::from_value(author["catalog"].clone()).unwrap();
    let mut prices = serde_json::to_value(&base.prices).unwrap();
    prices["version"] = author["challenge"]["stages"][0]["level"]["priceTable"].clone();
    for (id, part) in &catalog.parts {
        prices["items"][&part.price_item] =
            json!({"unit":"month","usd":if id == "queue.producer" {0} else {4}});
    }
    let stages = author["challenge"]["stages"].as_array().unwrap().iter().map(|stage| {
        (stage["id"].as_str().unwrap().to_owned(), json!({"spec":stage["level"],"par":{"costUsdMonth":32,"p99Ms":0,"parts":3},"boards":{}}))
    }).collect::<serde_json::Map<_,_>>();
    let ordinary: Value = serde_json::from_str(include_str!(
        "../../../packages/content/levels/signal/signal-01.json"
    ))
    .unwrap();
    let tables = std::collections::BTreeMap::from([
        (
            base.prices.version.clone(),
            serde_json::to_value(&base.prices).unwrap(),
        ),
        (prices["version"].as_str().unwrap().to_owned(), prices),
    ]);
    let pack = json!({"schema":1,"contentVersion":"mixed-resource-test","simVersion":cogore_sim::SIM_VERSION,
        "catalog":base.catalog,"workQueueV2Catalog":catalog,"protocols":base.protocols,"network":base.network,
        "prices":tables,
        "levels":{"signal-01":{"spec":ordinary,"par":{"costUsdMonth":0,"p99Ms":0,"parts":0},"boards":{}}},
        "challenges":{"work-queue":{"spec":author["challenge"],"stages":stages}},
        "concepts":{},"comparisons":{},"dailyReserve":{},"duelPool":[]});
    (serde_json::from_value(pack).unwrap(), author)
}
fn input(level: &LevelSpec, board: BoardSnapshot) -> SimInput {
    SimInput {
        level: level.clone(),
        board,
        seed: level.seed,
        options: SimOptions {
            timeline: false,
            visual: false,
            ..Default::default()
        },
        answer: None,
        checkpoints: vec![],
        lab: None,
        par: None,
    }
}
fn native(data: &Resources) -> Simulator {
    Simulator::new(
        data.catalog.clone(),
        data.protocols.clone(),
        data.network.clone(),
        data.prices.clone(),
    )
}
#[test]
fn mixed_pack_skips_path_stages_with_their_own_prices() {
    // A Path stage has its own price table and catalog identity. The mixed
    // pack does not hold them, and the fixed resources never serve it.
    let (pack, _) = fixture();
    let mut value = serde_json::to_value(&pack).unwrap();
    let mut path: Value = serde_json::from_str(include_str!(
        "../../../packages/content/challenges/trading-link.json"
    ))
    .unwrap();
    for stage in path["stages"].as_array_mut().unwrap() {
        let id = format!("trading-link-{}", stage["id"].as_str().unwrap());
        let level = stage["level"].as_object_mut().unwrap();
        assert_eq!(level["lab"]["kind"], "path");
        level.insert("id".into(), json!(id));
        level.insert("world".into(), json!("light"));
        level.insert("order".into(), json!(1));
    }
    value["challenges"]["trading-link"] = json!({"spec": path, "stages": {}});
    let pack: CorePack = serde_json::from_value(value).unwrap();
    let stage = &pack.challenges["trading-link"].spec.stages[0].level;
    assert!(!pack.prices.contains_key(&stage.price_table));
    assert!(Resources::for_pack(&pack, stage).is_err());
    Resources::validate_pack(&pack).unwrap();
}

#[test]
fn mixed_pack_preserves_ordinary_resources_and_actual_report_bytes() {
    let (pack, _) = fixture();
    Resources::validate_pack(&pack).unwrap();
    let level = &pack.levels["signal-01"].spec;
    let resources = Resources::for_pack(&pack, level).unwrap();
    let old = Resources::builtin();
    assert_eq!(
        serde_json::to_value((
            &resources.catalog,
            &resources.protocols,
            &resources.network,
            &resources.prices
        ))
        .unwrap(),
        serde_json::to_value((&old.catalog, &old.protocols, &old.network, &old.prices)).unwrap()
    );
    assert!(!resources.catalog.parts.contains_key("queue.inbox"));
    let session = ControlSession::load(
        &serde_json::to_string(level).unwrap(),
        &serde_json::to_string(&resources.prices).unwrap(),
        &resources.catalog.version,
    )
    .unwrap();
    let supplied = input(level, level.given.clone());
    let before = session
        .simulator()
        .run(
            &session
                .input(r#"{"timeline":false,"visual":false}"#)
                .unwrap(),
        )
        .unwrap();
    let after = native(&resources).run(&supplied).unwrap();
    assert_eq!(
        serde_json::to_vec(&before).unwrap(),
        serde_json::to_vec(&after).unwrap()
    );
}
#[test]
fn every_mixed_queue_stage_and_final_has_exact_native_host_parity() {
    let (pack, author) = fixture();
    let challenge = &pack.challenges["work-queue"];
    let catalog = pack.work_queue_v2_catalog.as_ref().unwrap();
    for design in ["reference", "alternative"] {
        let board: BoardSnapshot = serde_json::from_value(author[design].clone()).unwrap();
        let mut levels: Vec<_> = challenge
            .spec
            .stages
            .iter()
            .map(|stage| stage.level.clone())
            .collect();
        let mut final_level = levels.last().unwrap().clone();
        final_level.seed = challenge.spec.burn_in.seed;
        final_level
            .events
            .extend(challenge.spec.burn_in.events.clone());
        levels.push(final_level);
        for level in levels {
            let resources = Resources::for_pack(&pack, &level).unwrap();
            assert_eq!(resources.catalog.parts.len(), pack.catalog.parts.len() + 6);
            let mut host = ControlSession::load_work_queue_v2(
                &serde_json::to_string(&level).unwrap(),
                &serde_json::to_string(&resources.prices).unwrap(),
                &serde_json::to_string(catalog).unwrap(),
            )
            .unwrap();
            host.set_board(&serde_json::to_string(&board).unwrap())
                .unwrap();
            let supplied = input(&level, board.clone());
            let mut expected = native(&resources).checked_work_queue(&supplied).unwrap();
            let mut actual = host
                .checked_work_queue(r#"{"timeline":false,"visual":false}"#)
                .unwrap();
            assert_eq!(expected.input_hash(), actual.input_hash());
            assert_eq!(expected.view().unwrap(), actual.view().unwrap());
            expected.finish().unwrap();
            actual.finish().unwrap();
            assert_eq!(expected.view().unwrap(), actual.view().unwrap());
            let report = native(&resources).run(&supplied).unwrap();
            assert!(report.report.pass, "{design}: {}", level.id);
            assert_eq!(
                report.report.cost_usd_month,
                if design == "reference" { 32.0 } else { 40.0 }
            );
            assert_eq!(
                serde_json::to_value(report).unwrap(),
                serde_json::to_value(
                    host.run_lab(r#"{"timeline":false,"visual":false}"#)
                        .unwrap()
                )
                .unwrap()
            );
        }
    }
}
#[test]
fn a_trusted_source_alone_selects_the_optional_catalog() {
    let (mut pack, _) = fixture();
    let ordinary = pack.levels["signal-01"].spec.clone();
    let queue = pack.challenges["work-queue"].stages["s1"].spec.clone();
    pack.work_queue_v2_catalog = None;
    assert!(Resources::for_pack(&pack, &ordinary).is_ok());
    assert!(Resources::for_pack(&pack, &queue).is_err());
    assert!(Resources::validate_pack(&pack).is_err());
    let (pack, _) = fixture();
    let mut forged = ordinary;
    forged.given.catalog_version = queue.given.catalog_version;
    assert!(Resources::for_pack(&pack, &forged).is_err());
}
#[test]
fn changed_base_roles_and_resource_identities_fail_closed() {
    for case in 0..10 {
        let (pack, _) = fixture();
        let mut raw = serde_json::to_value(pack).unwrap();
        match case {
            0 => {
                raw["workQueueV2Catalog"]["parts"]
                    .as_object_mut()
                    .unwrap()
                    .remove("queue.timer");
            }
            1 => {
                raw["catalog"]["parts"]["queue.timer"] =
                    raw["workQueueV2Catalog"]["parts"]["queue.timer"].clone()
            }
            2 => {
                raw["workQueueV2Catalog"]["parts"]["client.web"] =
                    raw["catalog"]["parts"]["client.web"].clone()
            }
            3 => raw["workQueueV2Catalog"]["version"] = json!("1"),
            4 => raw["network"]["sameHostMs"] = json!(998),
            5 => raw["protocols"]["protocols"][0]["headerBytes"] = json!(998),
            6 => {
                raw["challenges"]["work-queue"]["spec"]["stages"][0]["level"]["given"]["priceTable"] =
                    json!("wrong")
            }
            7 => {
                raw["workQueueV2Catalog"]["parts"]["queue.worker"]["ports"][0]["dir"] = json!("in")
            }
            8 => raw["workQueueV2Catalog"]["version"] = json!("wrong"),
            _ => raw["catalog"]["parts"]["client.web"]["latency"]["median"] = json!(-0.0),
        }
        match serde_json::from_value::<CorePack>(raw) {
            Ok(pack) => assert!(Resources::validate_pack(&pack).is_err(), "case {case}"),
            Err(_) => assert!(case == 2 || case == 5),
        }
    }
}
#[test]
fn absent_v2_catalog_remains_absent_from_old_pack_encoding() {
    let (mut pack, _) = fixture();
    pack.work_queue_v2_catalog = None;
    pack.challenges.clear();
    let encoded = serde_json::to_vec(&pack).unwrap();
    assert!(
        !String::from_utf8(encoded.clone())
            .unwrap()
            .contains("workQueueV2Catalog")
    );
    let decoded: CorePack = serde_json::from_value(serde_json::to_value(&pack).unwrap()).unwrap();
    assert!(decoded.work_queue_v2_catalog.is_none());
    assert_eq!(encoded, serde_json::to_vec(&decoded).unwrap());
    Resources::validate_pack(&decoded).unwrap();
}

#[test]
fn native_and_wasm_resource_paths_reject_the_same_container_bound() {
    let (mut pack, _) = fixture();
    let level = pack.challenges["work-queue"].stages["s1"].spec.clone();
    let prices = pack.prices.get_mut(&level.price_table).unwrap();
    for index in 0..1025 {
        prices.items.insert(
            format!("unused-{index}"),
            serde_json::from_value(json!({"unit":"month","usd":1})).unwrap(),
        );
    }
    let raw_prices = serde_json::to_string(prices).unwrap();
    assert!(raw_prices.len() < 256 * 1024);
    assert!(Resources::for_pack(&pack, &level).is_err());
    assert!(
        ControlSession::load_work_queue_v2(
            &serde_json::to_string(&level).unwrap(),
            &raw_prices,
            &serde_json::to_string(pack.work_queue_v2_catalog.as_ref().unwrap()).unwrap()
        )
        .is_err()
    );
}
