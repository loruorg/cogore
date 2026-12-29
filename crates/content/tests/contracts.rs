use cogore_content::validate::validate_event;
use cogore_content::*;
use std::{collections::BTreeMap, fs, path::PathBuf};

fn root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..")
}
fn catalog() -> PartCatalog {
    let mut catalog = PartCatalog {
        version: "1".into(),
        ..Default::default()
    };
    for entry in fs::read_dir(root().join("packages/content/catalog/parts")).unwrap() {
        let entry = entry.unwrap();
        if entry.path().extension().is_some_and(|ext| ext == "json") {
            let part: PartSpec = serde_json::from_slice(&fs::read(entry.path()).unwrap()).unwrap();
            assert!(catalog.parts.insert(part.id.clone(), part).is_none());
        }
    }
    catalog
}

#[test]
fn fixed_boot_flags_keep_every_authored_board_canonical_hash_unchanged() {
    let current = catalog();
    let mut old = current.clone();
    let mut fixed_count = 0;
    for part in old.parts.values_mut() {
        if let Some(PropertySpec::Number {
            editable, default, ..
        }) = part.props.get_mut("bootS")
        {
            assert!(!*editable, "{} bootS must be fixed", part.id);
            assert_eq!(*default, 90.0);
            *editable = true;
            fixed_count += 1;
        }
    }
    assert!(fixed_count > 50);
    let mut folders = vec![
        root().join("packages/content/levels"),
        root().join("packages/content/daily-reserve"),
    ];
    let mut checked = 0;
    let mut path_levels = std::collections::BTreeSet::new();
    while let Some(folder) = folders.pop() {
        for entry in fs::read_dir(folder).unwrap() {
            let path = entry.unwrap().path();
            if path.is_dir() {
                folders.push(path);
            } else if path
                .extension()
                .is_some_and(|extension| extension == "json")
            {
                let value: serde_json::Value =
                    serde_json::from_slice(&fs::read(&path).unwrap()).unwrap();
                if value.get("parts").is_none() {
                    continue;
                }
                let board: BoardSnapshot = serde_json::from_value(value).unwrap();
                // Path boards use their own authored extension. Apply it to both
                // catalog versions; only the ordinary bootS edit flag may differ.
                let id = path
                    .file_name()
                    .unwrap()
                    .to_str()
                    .unwrap()
                    .split('.')
                    .next()
                    .unwrap();
                let spec_path = path.with_file_name(format!("{id}.json"));
                let extension = if spec_path.is_file() {
                    let spec: serde_json::Value =
                        serde_json::from_slice(&fs::read(&spec_path).unwrap()).unwrap();
                    if spec["lab"]["kind"] == "path" {
                        path_levels.insert(id.to_owned());
                        let local = root()
                            .join("packages/content/path")
                            .join(id)
                            .join("extension.json");
                        let extension_path = if local.is_file() {
                            local
                        } else {
                            root().join("packages/content/catalog/path/extension.json")
                        };
                        Some(
                            serde_json::from_slice::<PartCatalog>(
                                &fs::read(extension_path).unwrap(),
                            )
                            .unwrap(),
                        )
                    } else {
                        None
                    }
                } else {
                    None
                };
                let extend = |base: &PartCatalog| {
                    extension.as_ref().map(|extension| {
                        let mut selected = base.clone();
                        for (id, part) in &extension.parts {
                            assert_eq!(id, &part.id);
                            assert_eq!(part.behaviour, BehaviourKind::Path);
                            assert!(selected.parts.insert(id.clone(), part.clone()).is_none());
                        }
                        selected
                    })
                };
                let old_path = extend(&old);
                let current_path = extend(&current);
                let before = canonical_json(&board, old_path.as_ref().unwrap_or(&old)).unwrap();
                let after =
                    canonical_json(&board, current_path.as_ref().unwrap_or(&current)).unwrap();
                assert_eq!(
                    sha256(before.as_bytes()),
                    sha256(after.as_bytes()),
                    "{}",
                    path.display()
                );
                checked += 1;
            }
        }
    }
    assert!(checked >= 400, "checked only {checked} authored boards");
    for id in ["metal-01", "fabric-03", "light-01", "light-02", "light-07"] {
        assert!(path_levels.contains(id), "No canonical check for {id}");
    }
}
fn example() -> LevelSpec {
    serde_json::from_value(serde_json::json!({
        "id":"signal-01", "slug":"this-server-is-melting", "world":"signal", "order":1,
        "type":"build", "difficulty":1, "concepts":["cache","read-load"], "priceTable":"2026-10", "simVersion":"1",
        "seed":"18446744073709551615", "time":{"ticks":600,"tickSeconds":0.1},
        "traffic":{"classes":[{"id":"read","from":"users","rate":{"base":1000,"curve":"flat"},"reqBytes":100,"respBytes":1000,"readRatio":1}],"primaryClass":"read"},
        "limits":{"budgetUsdPerMonth":40,"allowedParts":["cache.redis","svc.api.fast","db.postgres"]},
        "targets":[{"metric":"p99","class":"read","max":200}], "events":[],
        "given":{"parts":[{"id":"users","type":"client.web","locked":true}],"connections":[]},
        "stars":{"third":{"metric":"p99","class":"read","max":"par"}},
        "reference":{"board":"./signal-01.ref.json"},"naive":{"board":"./signal-01.naive.json"}
    })).unwrap()
}

#[test]
fn empty_transaction_invariants_keep_the_old_wire_bytes() {
    let old = r#"{"kind":"tx","isolation":"snapshot","rows":{"a":1,"b":1},"transactions":[{"id":"a","operations":[{"kind":"commit"}]},{"id":"b","operations":[{"kind":"commit"}]}],"schedule":[]}"#;
    let lab: LabSpec = serde_json::from_str(old).unwrap();
    validate::validate_lab(&lab).unwrap();
    assert_eq!(serde_json::to_string(&lab).unwrap(), old);
    let LabSpec::Tx { invariants, .. } = &lab else {
        panic!("tx")
    };
    assert!(invariants.is_empty());
    let mut value: serde_json::Value = serde_json::from_str(old).unwrap();
    value["invariants"] = serde_json::json!([]);
    let explicit: LabSpec = serde_json::from_value(value).unwrap();
    assert_eq!(serde_json::to_string(&explicit).unwrap(), old);
}

#[test]
fn transaction_invariants_have_fixed_typed_bounded_inputs() {
    let base = serde_json::json!({
        "kind":"tx", "isolation":"serializable", "rows":{"a":1,"b":1},
        "transactions":[{"id":"a","operations":[{"kind":"commit"}]},{"id":"b","operations":[{"kind":"commit"}]}], "schedule":[],
        "invariants":[
            {"kind":"sum_at_least","rows":["a","b"],"minimum":1},
            {"kind":"row_count_at_most","prefix":"booking:","maximum":1}
        ]
    });
    let lab: LabSpec = serde_json::from_value(base.clone()).unwrap();
    validate::validate_lab(&lab).unwrap();
    for invalid in [
        serde_json::json!({"kind":"sum_at_least","rows":[],"minimum":1}),
        serde_json::json!({"kind":"sum_at_least","rows":["a","a"],"minimum":1}),
        serde_json::json!({"kind":"sum_at_least","rows":["missing"],"minimum":1}),
        serde_json::json!({"kind":"sum_at_least","rows":["a"],"minimum":9_007_199_254_740_992_i64}),
        serde_json::json!({"kind":"row_count_at_most","prefix":"","maximum":1}),
        serde_json::json!({"kind":"row_count_at_most","prefix":"a".repeat(129),"maximum":1}),
        serde_json::json!({"kind":"row_count_at_most","prefix":"booking:","maximum":257}),
    ] {
        let mut value = base.clone();
        value["invariants"] = serde_json::json!([invalid]);
        let lab: LabSpec = serde_json::from_value(value).unwrap();
        assert!(validate::validate_lab(&lab).is_err());
    }
    let mut too_many = base.clone();
    too_many["invariants"] = serde_json::json!(vec![base["invariants"][0].clone(); 17]);
    assert!(validate::validate_lab(&serde_json::from_value(too_many).unwrap()).is_err());
    let mut unsafe_row = base;
    unsafe_row["rows"]["a"] = serde_json::json!(9_007_199_254_740_992_i64);
    assert!(validate::validate_lab(&serde_json::from_value(unsafe_row).unwrap()).is_err());
}

#[test]
fn full_catalog_matches_all_appendix_c_ids_and_prices() {
    use std::collections::BTreeSet;
    let mut catalog = catalog();
    assert_eq!(catalog.version, "1");
    assert_eq!(catalog.parts.len(), 118);
    let expected_queue_scopes = BTreeMap::from([
        ("queue.dispatcher", lab_scope::LabPartScope::WorkQueueV2),
        ("queue.inbox", lab_scope::LabPartScope::WorkQueueV2),
        ("queue.producer", lab_scope::LabPartScope::WorkQueueV2),
        ("queue.records", lab_scope::LabPartScope::WorkQueueV2),
        ("queue.timer", lab_scope::LabPartScope::WorkQueueV2),
        ("queue.work", lab_scope::LabPartScope::WorkQueueV1),
        ("queue.worker", lab_scope::LabPartScope::WorkQueueV2),
    ]);
    assert_eq!(
        lab_scope::LAB_ONLY_PARTS
            .iter()
            .filter(|(_, scope)| {
                matches!(
                    scope,
                    lab_scope::LabPartScope::WorkQueueV1 | lab_scope::LabPartScope::WorkQueueV2
                )
            })
            .copied()
            .collect::<BTreeMap<_, _>>(),
        expected_queue_scopes
    );
    let mut queue_parts = BTreeMap::new();
    for id in expected_queue_scopes.keys() {
        let part = catalog.parts.remove(*id).unwrap();
        assert_eq!(part.id, *id);
        queue_parts.insert(part.id.clone(), part);
    }
    assert_eq!(queue_parts.len(), 7);
    assert_eq!(catalog.parts.len(), 111);
    let path: PartCatalog = serde_json::from_slice(
        &fs::read(root().join("packages/content/catalog/path/extension.json")).unwrap(),
    )
    .unwrap();
    assert_eq!(path.version, "2026-10-path-1");
    assert_eq!(path.parts.len(), 20);
    assert!(
        path.parts
            .keys()
            .all(|id| !catalog.parts.contains_key(id) && !queue_parts.contains_key(id))
    );
    let path_ids: BTreeSet<_> = lab_scope::LAB_ONLY_PARTS
        .iter()
        .filter_map(|(id, scope)| (*scope == lab_scope::LabPartScope::Path).then_some(*id))
        .collect();
    assert_eq!(
        path.parts
            .keys()
            .map(String::as_str)
            .collect::<BTreeSet<_>>(),
        path_ids
    );
    let tables = include_str!("catalog.md");
    let section = tables
        .split("## Appendix C.")
        .nth(1)
        .unwrap()
        .split("## Appendix D.")
        .next()
        .unwrap();
    let mut required = vec![];
    for row in section.lines().filter(|line| line.starts_with('|')).skip(2) {
        let ids = row.split('|').nth(2).unwrap();
        required.extend(ids.split('`').skip(1).step_by(2));
    }
    let exact: BTreeSet<_> = required.iter().copied().collect();
    assert_eq!(required.len(), 131);
    assert_eq!(exact.len(), required.len());
    assert_eq!(
        catalog
            .parts
            .keys()
            .map(String::as_str)
            .collect::<BTreeSet<_>>(),
        exact.difference(&path_ids).copied().collect()
    );
    assert_eq!(
        catalog
            .parts
            .keys()
            .chain(path.parts.keys())
            .map(String::as_str)
            .collect::<BTreeSet<_>>(),
        exact
    );
    let prices: PriceTable = serde_json::from_slice(
        &fs::read(root().join("packages/content/prices/2026-10.json")).unwrap(),
    )
    .unwrap();
    let path_prices: PriceTable = serde_json::from_slice(
        &fs::read(root().join("packages/content/catalog/path/prices/2026-10-path-1.json")).unwrap(),
    )
    .unwrap();
    assert_eq!(prices.version, "2026-10");
    assert_eq!(path_prices.version, "2026-10-path-1");
    assert_eq!(path_prices.currency, prices.currency);
    assert_eq!(path_prices.items.len(), prices.items.len() + 20);
    for (id, item) in &prices.items {
        assert_eq!(
            serde_json::to_vec(item).unwrap(),
            serde_json::to_vec(&path_prices.items[id]).unwrap()
        );
    }
    let path_price_ids: BTreeSet<_> = path
        .parts
        .values()
        .map(|part| part.price_item.as_str())
        .collect();
    assert_eq!(path_price_ids.len(), 20);
    assert!(
        path_price_ids
            .iter()
            .all(|id| !prices.items.contains_key(*id))
    );
    assert_eq!(
        path_prices
            .items
            .keys()
            .filter(|id| !prices.items.contains_key(*id))
            .map(String::as_str)
            .collect::<BTreeSet<_>>(),
        path_price_ids
    );
    for (id, part) in &catalog.parts {
        assert_ne!(part.behaviour, BehaviourKind::Path, "{id}");
        assert!(
            prices.items.contains_key(&part.price_item),
            "missing base price for {id}"
        );
    }
    for (id, part) in &path.parts {
        assert_eq!(part.behaviour, BehaviourKind::Path, "{id}");
        let price = &path_prices.items[&part.price_item];
        assert_eq!(price.unit, PriceUnit::Month);
        assert!(price.usd.is_finite() && price.usd >= 0.0, "{id}");
    }
    let queue_prices: PriceTable = serde_json::from_slice(
        &fs::read(root().join("packages/content/prices/2026-10-work-queue-v2.json")).unwrap(),
    )
    .unwrap();
    assert_eq!(queue_prices.version, "2026-10-work-queue-v2");
    for (id, part) in &queue_parts {
        assert_ne!(part.behaviour, BehaviourKind::Path, "{id}");
        let source = if expected_queue_scopes[id.as_str()] == lab_scope::LabPartScope::WorkQueueV1 {
            &prices
        } else {
            &queue_prices
        };
        let price = &source.items[&part.price_item];
        assert_eq!(price.unit, PriceUnit::Month);
        assert_eq!(price.usd, if id == "queue.producer" { 0.0 } else { 4.0 });
    }
    for (id, part) in catalog
        .parts
        .iter()
        .chain(path.parts.iter())
        .chain(queue_parts.iter())
    {
        let mut props = BTreeMap::new();
        part.fill_and_validate(&mut props).unwrap();
        assert_eq!(props.len(), part.props.len(), "{id}");
        assert!(part.latency.p99 >= part.latency.median);
        assert!(
            part.ports
                .iter()
                .all(|p| !p.protocols.is_empty() && p.max_links > 0)
        );
    }
    assert_eq!(prices.items["host.vps.2-8"].usd, 16.0);
    assert_eq!(prices.items["host.gpu.h100"].usd, 1900.0);
    assert_eq!(path_prices.items["path.hw.gpu.h100"].usd, 1900.0);
}

#[test]
fn protocol_and_network_contracts_have_the_required_defaults() {
    let protocols: ProtocolTable = serde_json::from_slice(
        &fs::read(root().join("packages/content/catalog/protocols.json")).unwrap(),
    )
    .unwrap();
    assert_eq!(protocols.protocols.len(), 20);
    assert_eq!(
        protocols
            .protocols
            .iter()
            .find(|p| p.id == Protocol::Http3)
            .unwrap()
            .resumed_rtt,
        0.0
    );
    assert_eq!(
        protocols
            .protocols
            .iter()
            .find(|p| p.id == Protocol::Grpc)
            .unwrap()
            .payload_factor,
        0.4
    );
    let network: NetworkDefaults = serde_json::from_slice(
        &fs::read(root().join("packages/content/catalog/network.json")).unwrap(),
    )
    .unwrap();
    assert_eq!(
        (
            network.same_host_ms,
            network.same_az_ms,
            network.cross_az_ms
        ),
        (0.05, 0.5, 1.5)
    );
}

#[test]
fn seeds_keep_all_bits_and_reject_numeric_wire_values() {
    let level = example();
    assert_eq!(level.seed, u64::MAX);
    let mut value = serde_json::to_value(&level).unwrap();
    assert_eq!(value["seed"], "18446744073709551615");
    value["seed"] = serde_json::json!(42);
    assert!(serde_json::from_value::<LevelSpec>(value.clone()).is_err());
    value["seed"] = serde_json::json!("042");
    assert!(serde_json::from_value::<LevelSpec>(value).is_err());
}

#[test]
fn level_validation_rejects_invalid_types_targets_and_board_paths() {
    let catalog = catalog();
    let mut level = example();
    validate_level(&level, &catalog).unwrap();
    level.level_type = LevelType::Choose;
    assert!(validate_level(&level, &catalog).unwrap_err().path == "choose");
    level.level_type = LevelType::Build;
    level.targets[0].min = Some(0.0);
    assert!(validate_level(&level, &catalog).is_err());
    level.targets[0].min = None;
    level.reference.board = "../private.json".into();
    assert!(validate_level(&level, &catalog).is_err());
}

#[test]
fn board_canonicalization_fills_defaults_and_is_idempotent() {
    let fixture: serde_json::Value = serde_json::from_slice(
        &fs::read(root().join("packages/schema/generated/canonical-board.fixture.json")).unwrap(),
    )
    .unwrap();
    let board: BoardSnapshot = serde_json::from_value(fixture["input"].clone()).unwrap();
    let catalog = catalog();
    let canonical = canonicalize(&board, &catalog).unwrap();
    assert_eq!(canonical.parts[0].id, "a-client");
    assert_eq!(canonical, canonicalize(&canonical, &catalog).unwrap());
    assert_eq!(
        canonical_json(&board, &catalog).unwrap(),
        fixture["expected"].as_str().unwrap()
    );
    assert_eq!(canonical.parts[0].x, 0.0);
    assert!(!canonical.parts[0].x.is_sign_negative());
    assert_eq!(canonical.parts[1].x, -1.234567);
}

#[test]
fn board_ids_match_the_shared_ascii_contract_without_rewriting() {
    let fixture: serde_json::Value = serde_json::from_slice(
        &fs::read(root().join("packages/schema/fixtures/board-ids.json")).unwrap(),
    )
    .unwrap();
    let catalog = catalog();
    let base: BoardSnapshot = serde_json::from_value(serde_json::json!({
        "parts": [{"id":"source","type":"client.web"},{"id":"service","type":"svc.api.fast"}],
        "zones": [{"id":"host","type":"zone.host","w":100,"h":100}],
        "connections": [{"id":"path","from":{"node":"source","port":"out"},"to":{"node":"service","port":"in"},"protocol":"http2"}]
    })).unwrap();
    for case in fixture["cases"].as_array().unwrap() {
        let id = case["id"].as_str().unwrap();
        let valid = case["valid"].as_bool().unwrap();
        assert_eq!(is_valid_board_id(id), valid, "{id:?}");
        for kind in ["part", "zone", "connection"] {
            let mut board = base.clone();
            match kind {
                "part" => {
                    board.parts[0].id = id.into();
                    board.connections[0].from.node = id.into();
                }
                "zone" => {
                    board.zones[0].id = id.into();
                    board.parts[0].parent = Some(id.into());
                }
                _ => board.connections[0].id = id.into(),
            }
            let result = canonicalize(&board, &catalog);
            assert_eq!(result.is_ok(), valid, "{kind}: {id:?}: {result:?}");
            if valid {
                let result = result.unwrap();
                assert!(
                    result.parts.iter().any(|part| part.id == id)
                        || result.zones.iter().any(|zone| zone.id == id)
                        || result.connections.iter().any(|link| link.id == id)
                );
            } else {
                assert_eq!(result.unwrap_err().path, "board.id");
            }
        }
        if !valid {
            for field in ["part-parent", "zone-parent", "from", "to"] {
                let mut board = base.clone();
                match field {
                    "part-parent" => board.parts[0].parent = Some(id.into()),
                    "zone-parent" => board.zones[0].parent = Some(id.into()),
                    "from" => board.connections[0].from.node = id.into(),
                    _ => board.connections[0].to.node = id.into(),
                }
                assert_eq!(canonicalize(&board, &catalog).unwrap_err().path, "board.id");
            }
        }
    }
    for pair in fixture["duplicatePairs"].as_array().unwrap() {
        let mut board = BoardSnapshot::default();
        for kind in pair.as_array().unwrap() {
            match kind.as_str().unwrap() {
                "part" => {
                    let mut part = base.parts[0].clone();
                    part.id = "same".into();
                    board.parts.push(part);
                }
                "zone" => {
                    let mut zone = base.zones[0].clone();
                    zone.id = "same".into();
                    board.zones.push(zone);
                }
                _ => {
                    let mut link = base.connections[0].clone();
                    link.id = "same".into();
                    board.connections.push(link);
                }
            }
        }
        let error = canonicalize(&board, &catalog).unwrap_err();
        assert_eq!(error.path, "board.id");
        assert!(error.message.contains("duplicate"));
    }
}

#[test]
fn board_validation_rejects_missing_ports_cycles_and_unknown_properties() {
    let catalog = catalog();
    let mut board = example().given;
    board.parts[0]
        .props
        .insert("unknown".into(), PropertyValue::Bool(true));
    assert!(canonicalize(&board, &catalog).is_err());
    board.parts[0].props.clear();
    board.parts.push(board.parts[0].clone());
    assert!(canonicalize(&board, &catalog).is_err());
    board.parts.pop();
    board.connections.push(Connection {
        id: "link".into(),
        from: Endpoint {
            node: "users".into(),
            port: "absent".into(),
        },
        to: Endpoint {
            node: "users".into(),
            port: "out".into(),
        },
        ..Default::default()
    });
    assert!(canonicalize(&board, &catalog).is_err());
    board.connections.clear();
    board.zones.push(Zone {
        id: "a".into(),
        parent: Some("b".into()),
        w: 100.0,
        h: 100.0,
        ..Default::default()
    });
    board.zones.push(Zone {
        id: "b".into(),
        parent: Some("a".into()),
        w: 100.0,
        h: 100.0,
        ..Default::default()
    });
    assert!(canonicalize(&board, &catalog).is_err());
}

#[test]
fn copy_limits_and_pager_rules_are_checked() {
    let level = example();
    let mut text = LevelText {
        title: "This server is melting".into(),
        brief: "Keep p99 below 200 ms with a cache.".into(),
        pager: None,
        hints: [
            "Look at the database.".into(),
            "Read traffic can use a cache.".into(),
            "Put a cache before the database.".into(),
        ],
        explanation: "A cache removes repeated reads from the database.".into(),
        concept_card: "Cache repeated reads to make room for writes.".into(),
        options: None,
        steps: None,
        worked: BTreeMap::new(),
    };
    validate::validate_level_text(&level, &text).unwrap();
    text.brief = "x".repeat(281);
    assert!(validate::validate_level_text(&level, &text).is_err());
    text.brief = "A \u{2014} B".into();
    assert!(validate::validate_level_text(&level, &text).is_err());
}

#[test]
fn pack_hash_uses_standard_lowercase_sha256() {
    assert_eq!(
        sha256(b"abc"),
        "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
    );
}

#[test]
fn player_answers_use_one_exact_tagged_payload() {
    for value in [
        serde_json::json!({"type":"estimate","value":300.0,"unit":"requests"}),
        serde_json::json!({"type":"order","steps":["dns","tcp","tls"]}),
        serde_json::json!({"type":"choose","option":"a"}),
    ] {
        let answer: PlayerAnswer = serde_json::from_value(value.clone()).unwrap();
        assert_eq!(serde_json::to_value(answer).unwrap(), value);
    }
    assert!(
        serde_json::from_value::<PlayerAnswer>(
            serde_json::json!({"type":"choose","option":"a","value":3})
        )
        .is_err()
    );
    assert!(
        serde_json::from_value::<PlayerAnswer>(serde_json::json!({"type":"order","steps":"dns"}))
            .is_err()
    );
    let checkpoint = BoardCheckpoint {
        tick: 100,
        board: BoardSnapshot::default(),
    };
    assert_eq!(serde_json::to_value(checkpoint).unwrap()["tick"], 100);
}

#[test]
fn normal_and_time_lapse_levels_use_a_fixed_valid_tick_duration() {
    let catalog = catalog();
    let mut level = example();
    for seconds in [0.1, 3600.0, 86400.0] {
        level.time.tick_seconds = seconds;
        validate_level(&level, &catalog).unwrap();
    }
    for seconds in [0.0, -1.0, 86400.1, f64::NAN, f64::INFINITY] {
        level.time.tick_seconds = seconds;
        assert!(validate_level(&level, &catalog).is_err());
    }
}

#[test]
fn key_scenario_defaults_and_bounds_are_explicit() {
    let catalog = catalog();
    let mut level = example();
    let keys: KeyDistribution = serde_json::from_value(serde_json::json!({
        "count":1000,"zipf":1.0
    }))
    .unwrap();
    assert_eq!(keys.variants_per_key, 1);
    assert_eq!(keys.missing_ratio, 0.0);
    level.traffic.classes[0].keys = Some(keys);
    validate_level(&level, &catalog).unwrap();
    for (variants, missing, valid) in [
        (1000, 1.0, true),
        (0, 0.0, false),
        (1001, 0.0, false),
        (1, -0.01, false),
        (1, 1.01, false),
        (1, f64::NAN, false),
    ] {
        let keys = level.traffic.classes[0].keys.as_mut().unwrap();
        keys.variants_per_key = variants;
        keys.missing_ratio = missing;
        assert_eq!(validate_level(&level, &catalog).is_ok(), valid);
    }
}

#[test]
fn store_facts_have_explicit_units_and_data_loss_is_typed() {
    let catalog = catalog();
    let sql = &catalog.parts["db.postgres"];
    for key in ["queryOffset", "pageSize", "datasetGb"] {
        assert!(!sql.props[key].editable());
    }
    assert!(
        sql.ports
            .iter()
            .any(|port| port.id == "backup" && port.protocols == [Protocol::S3])
    );
    let kv = &catalog.parts["db.kv"];
    assert!(!kv.props.contains_key("compactionMbps"));
    for key in [
        "writeAmplification",
        "compactionStallMb",
        "initialCompactionDebtMb",
    ] {
        assert!(!kv.props[key].editable());
    }
    assert!(kv.props["diskMbS"].editable());
    let event: Event =
        serde_json::from_value(serde_json::json!({"kind":"data_loss","at":300,"part":"db"}))
            .unwrap();
    assert_eq!(event.at(), 300.0);
    assert!(matches!(event, Event::DataLoss { part, .. } if part == "db"));
    assert!(
        serde_json::from_value::<Event>(serde_json::json!({"kind":"data_loss","at":300})).is_err()
    );
}

#[test]
fn fixed_storage_query_defaults_and_bounds_are_checked() {
    let mut level = example();
    assert!(level.traffic.classes[0].query.is_none());
    level.traffic.classes[0].query = Some(QuerySpec {
        kind: QueryKind::Nearby,
        rows: 2_000_000,
        result_rows: 20,
        terms: 1,
    });
    validate_level(&level, &catalog()).unwrap();
    for (rows, result_rows, terms) in [
        (0, 20, 1),
        (9_007_199_254_740_992, 20, 1),
        (1, 0, 1),
        (1, 10001, 1),
        (1, 1, 0),
        (1, 1, 1001),
    ] {
        let query = level.traffic.classes[0].query.as_mut().unwrap();
        query.rows = rows;
        query.result_rows = result_rows;
        query.terms = terms;
        assert!(validate_level(&level, &catalog()).is_err());
    }
}

#[test]
fn retention_requires_ordered_finite_durations() {
    let mut level = example();
    level.traffic.classes[0].retention = Some(RetentionSpec {
        total_seconds: 31536000.0,
        raw_seconds: 604800.0,
        aggregate_seconds: 60.0,
    });
    validate_level(&level, &catalog()).unwrap();
    for (total, raw, aggregate) in [
        (0.0, 1.0, 1.0),
        (1.0, 2.0, 1.0),
        (2.0, 1.0, 2.0),
        (f64::INFINITY, 1.0, 1.0),
        (3153600001.0, 1.0, 1.0),
    ] {
        level.traffic.classes[0].retention = Some(RetentionSpec {
            total_seconds: total,
            raw_seconds: raw,
            aggregate_seconds: aggregate,
        });
        assert!(validate_level(&level, &catalog()).is_err());
    }
}

#[test]
fn delete_events_need_a_source_class_and_a_valid_fraction() {
    let mut level = example();
    level
        .given
        .parts
        .push(serde_json::from_value(serde_json::json!({"id":"db","type":"db.postgres"})).unwrap());
    let delete = |part: &str, class: &str, fraction: f64| Event::Delete {
        at: 10.0,
        part: part.into(),
        class: class.into(),
        fraction,
    };
    validate_event(&delete("db", "read", 0.2), &level).unwrap();
    for event in [
        delete("absent", "read", 0.2),
        delete("db", "absent", 0.2),
        delete("db", "read", -0.1),
        delete("db", "read", 1.1),
        delete("db", "read", f64::NAN),
    ] {
        assert!(validate_event(&event, &level).is_err());
    }
}

#[test]
fn shared_data_identity_is_optional_bounded_and_fixed_in_level_data() {
    let mut level = example();
    assert!(level.traffic.classes[0].dataset.is_none());
    level.traffic.classes[0].dataset = Some("orders-v1".into());
    validate_level(&level, &catalog()).unwrap();
    let encoded = serde_json::to_value(&level).unwrap();
    assert_eq!(encoded["traffic"]["classes"][0]["dataset"], "orders-v1");
    for invalid in [
        "".to_owned(),
        "A".into(),
        "two words".into(),
        "-a".into(),
        "a-".into(),
        "a--b".into(),
        "x".repeat(65),
    ] {
        level.traffic.classes[0].dataset = Some(invalid);
        assert!(validate_level(&level, &catalog()).is_err());
    }
}

#[test]
fn task_facts_have_zero_defaults_and_safe_finite_bounds() {
    let mut level = example();
    assert!(level.traffic.classes[0].jobs.is_none());
    let defaults: JobSpec = serde_json::from_value(serde_json::json!({})).unwrap();
    assert_eq!(defaults.initial_count, 0);
    assert_eq!(defaults.duration_seconds, 0.0);
    assert_eq!(defaults.poison_ratio, 0.0);
    assert_eq!(defaults.delay_seconds, 0.0);
    for count in [0, 2_000_000, 9_007_199_254_740_991] {
        level.traffic.classes[0].jobs = Some(JobSpec {
            initial_count: count,
            duration_seconds: 60.0,
            poison_ratio: 0.25,
            delay_seconds: 120.0,
        });
        validate_level(&level, &catalog()).unwrap();
    }
    for jobs in [
        JobSpec {
            initial_count: 9_007_199_254_740_992,
            ..Default::default()
        },
        JobSpec {
            duration_seconds: -1.0,
            ..Default::default()
        },
        JobSpec {
            duration_seconds: f64::INFINITY,
            ..Default::default()
        },
        JobSpec {
            delay_seconds: -1.0,
            ..Default::default()
        },
        JobSpec {
            delay_seconds: f64::NAN,
            ..Default::default()
        },
        JobSpec {
            poison_ratio: -0.01,
            ..Default::default()
        },
        JobSpec {
            poison_ratio: 1.01,
            ..Default::default()
        },
        JobSpec {
            poison_ratio: f64::NAN,
            ..Default::default()
        },
    ] {
        level.traffic.classes[0].jobs = Some(jobs);
        assert!(validate_level(&level, &catalog()).is_err());
    }
    assert!(serde_json::from_value::<JobSpec>(serde_json::json!({"initialCount": 0.5})).is_err());
    assert!(serde_json::from_value::<JobSpec>(serde_json::json!({"initialCount": -1})).is_err());
}

#[test]
fn third_star_par_uses_only_metrics_in_the_trusted_par_values() {
    let mut level = example();
    for metric in [Metric::Cost, Metric::Parts, Metric::P99] {
        level.stars.third.metric = metric;
        level.stars.third.min = None;
        level.stars.third.max = Some(ParBound::Par(Par::Par));
        validate_level(&level, &catalog()).unwrap();
    }
    for metric in [
        Metric::P50,
        Metric::Rto,
        Metric::ReplayTime,
        Metric::DataMismatches,
        Metric::DiskGb,
        Metric::CompletionTime,
    ] {
        level.stars.third.metric = metric;
        assert!(validate_level(&level, &catalog()).is_err(), "{metric:?}");
        level.stars.third.max = Some(ParBound::Number(10.0));
        validate_level(&level, &catalog()).unwrap();
        level.stars.third.max = Some(ParBound::Par(Par::Par));
    }
    for value in [f64::NAN, f64::INFINITY, f64::NEG_INFINITY] {
        level.stars.third.max = Some(ParBound::Number(value));
        assert!(validate_level(&level, &catalog()).is_err());
    }
}

#[test]
fn fixed_destinations_are_optional_unique_bounded_given_parts() {
    let mut level = example();
    assert!(level.traffic.classes[0].destinations.is_empty());
    let mut sink = level.given.parts[0].clone();
    sink.part_type = "svc.api.fast".into();
    for index in 0..501 {
        sink.id = format!("sink-{index}");
        level.given.parts.push(sink.clone());
    }
    level.traffic.classes[0].destinations = (0..500).map(|i| format!("sink-{i}")).collect();
    validate_level(&level, &catalog()).unwrap();
    let encoded = serde_json::to_value(&level).unwrap();
    assert_eq!(
        encoded["traffic"]["classes"][0]["destinations"]
            .as_array()
            .unwrap()
            .len(),
        500
    );
    for invalid in [
        vec!["absent".into()],
        vec!["users".into()],
        vec!["sink-0".into(), "sink-0".into()],
        (0..501).map(|i| format!("sink-{i}")).collect(),
    ] {
        level.traffic.classes[0].destinations = invalid;
        let error = validate_level(&level, &catalog()).unwrap_err();
        assert!(error.to_string().contains("traffic.destinations"));
    }
}

#[test]
fn saga_targets_are_fixed_unique_and_checked_against_the_board_context() {
    let mut level = example();
    assert!(level.traffic.classes[0].saga.is_none());
    let mut target = level.given.parts[0].clone();
    target.part_type = "svc.worker".into();
    for index in 0..34 {
        target.id = format!("action-{index}");
        level.given.parts.push(target.clone());
    }
    let saga = SagaSpec {
        steps: (0..16)
            .map(|i| SagaStep {
                forward: format!("action-{}", i * 2),
                compensate: Some(format!("action-{}", i * 2 + 1)),
            })
            .collect(),
    };
    level.traffic.classes[0].saga = Some(saga.clone());
    validate_level(&level, &catalog()).unwrap();
    let json = serde_json::to_value(&level).unwrap();
    let round_trip: LevelSpec = serde_json::from_value(json).unwrap();
    assert_eq!(
        round_trip.traffic.classes[0]
            .saga
            .as_ref()
            .unwrap()
            .steps
            .len(),
        16
    );
    for invalid in [
        SagaSpec { steps: vec![] },
        SagaSpec {
            steps: (0..17)
                .map(|i| SagaStep {
                    forward: format!("action-{i}"),
                    compensate: None,
                })
                .collect(),
        },
        SagaSpec {
            steps: vec![SagaStep {
                forward: "missing".into(),
                compensate: None,
            }],
        },
        SagaSpec {
            steps: vec![SagaStep {
                forward: "users".into(),
                compensate: None,
            }],
        },
        SagaSpec {
            steps: vec![SagaStep {
                forward: "action-0".into(),
                compensate: Some("action-0".into()),
            }],
        },
        SagaSpec {
            steps: vec![
                SagaStep {
                    forward: "action-0".into(),
                    compensate: Some("action-1".into()),
                },
                SagaStep {
                    forward: "action-1".into(),
                    compensate: None,
                },
            ],
        },
        SagaSpec {
            steps: vec![SagaStep {
                forward: "action-0".into(),
                compensate: Some("missing".into()),
            }],
        },
    ] {
        level.traffic.classes[0].saga = Some(invalid);
        assert_eq!(
            validate_level(&level, &catalog()).unwrap_err().path,
            "traffic.saga"
        );
    }
    level.traffic.classes[0].saga = Some(saga);
    let board = level.given.clone();
    level.given = BoardSnapshot::default();
    level.targets.clear();
    validate_sandbox(&level, &catalog(), &board).unwrap();
    assert!(level.given.parts.is_empty());
    let mut missing = board;
    missing.parts.retain(|part| part.id != "action-1");
    assert_eq!(
        validate_sandbox(&level, &catalog(), &missing)
            .unwrap_err()
            .path,
        "traffic.saga"
    );
    let scheduler = &catalog().parts["svc.scheduler"];
    let mut props = BTreeMap::new();
    scheduler.fill_and_validate(&mut props).unwrap();
    assert_eq!(props["durable"], PropertyValue::Bool(false));
    assert_eq!(props["compensate"], PropertyValue::Bool(false));
}

#[test]
fn sandbox_uses_current_sources_without_changing_given_parts_or_limits() {
    let mut level = example();
    let board = level.given.clone();
    level.given = BoardSnapshot::default();
    level.targets.clear();
    level.limits.max_parts = Some(0);
    validate_sandbox(&level, &catalog(), &board).unwrap();
    assert!(level.given.parts.is_empty());
    assert_eq!(level.limits.max_parts, Some(0));
    assert!(level.targets.is_empty());
    assert!(validate_level(&level, &catalog()).is_err());
    level.given = board.clone();
    assert_eq!(
        validate_level(&level, &catalog()).unwrap_err().path,
        "targets"
    );
    // This uses an ordinary campaign ID; the entry point selects the policy.
    assert_eq!(level.id, "signal-01");
    validate_sandbox(&level, &catalog(), &board).unwrap();
}

#[test]
fn sandbox_preserves_numeric_event_and_canonical_checks() {
    let mut level = example();
    let mut board = level.given.clone();
    let mut db = board.parts[0].clone();
    db.id = "db".into();
    db.part_type = "db.postgres".into();
    board.parts.push(db);
    level.given = BoardSnapshot::default();
    level.targets.clear();
    level.traffic.classes[0].destinations = vec!["db".into()];
    level.events.push(Event::Delete {
        at: 1.0,
        part: "db".into(),
        class: "read".into(),
        fraction: 0.1,
    });
    validate_sandbox(&level, &catalog(), &board).unwrap();
    let mut bad = level.clone();
    bad.traffic.classes[0].rate.base = f64::NAN;
    assert!(validate_sandbox(&bad, &catalog(), &board).is_err());
    let mut bad = level.clone();
    bad.id = "Bad ID".into();
    assert!(validate_sandbox(&bad, &catalog(), &board).is_err());
    let mut bad = level.clone();
    bad.events[0] = Event::Delete {
        at: 1.0,
        part: "absent".into(),
        class: "read".into(),
        fraction: 0.1,
    };
    assert!(validate_sandbox(&bad, &catalog(), &board).is_err());
    let mut bad = level.clone();
    bad.traffic.classes[0].from = "db".into();
    assert!(validate_sandbox(&bad, &catalog(), &board).is_err());
    let mut bad_board = board.clone();
    bad_board.parts.push(board.parts[0].clone());
    assert!(validate_sandbox(&level, &catalog(), &bad_board).is_err());
    let mut bad_given = level.clone();
    bad_given.given = bad_board;
    assert!(validate_sandbox(&bad_given, &catalog(), &board).is_err());
}

#[test]
fn link_latency_uses_a_known_connection_and_finite_units() {
    let mut level = example();
    let mut sink = level.given.parts[0].clone();
    sink.id = "api".into();
    sink.part_type = "svc.api.fast".into();
    level.given.parts.push(sink);
    level.given.connections.push(serde_json::from_value(serde_json::json!({"id":"path", "from":{"node":"users","port":"out"}, "to":{"node":"api","port":"in"}, "protocol":"http2"})).unwrap());
    let event = |connection: &str, ms: f64, duration: Option<f64>| Event::LinkLatency {
        at: 1.0,
        connection: connection.into(),
        ms,
        duration,
    };
    for valid in [event("path", 0.0, None), event("path", 200.0, Some(3.0))] {
        validate_event(&valid, &level).unwrap();
        assert_eq!(valid.at(), 1.0);
        assert_eq!(serde_json::to_value(valid).unwrap()["kind"], "link_latency");
    }
    for invalid in [
        event("absent", 200.0, None),
        event("path", -1.0, None),
        event("path", f64::INFINITY, None),
        event("path", f64::NAN, None),
        event("path", 200.0, Some(0.0)),
        event("path", 200.0, Some(-1.0)),
        event("path", 200.0, Some(f64::INFINITY)),
    ] {
        assert!(validate_event(&invalid, &level).is_err());
    }
    let decoded: Event = serde_json::from_value(
        serde_json::json!({"kind":"link_latency", "at":1.0, "connection":"path", "ms":200.0}),
    )
    .unwrap();
    assert!(matches!(decoded, Event::LinkLatency { duration: None, .. }));
}
