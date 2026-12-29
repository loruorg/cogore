#![cfg(feature = "labs")]
use cogore_content::{
    BehaviourKind, BoardSnapshot, LabSpec, LevelSpec, Part, PartCatalog, PropertyValue, Zone,
    ZoneType, lab_scope::*,
};
use cogore_sim::{SimInput, SimOptions, Simulator, board_check, resources::Resources};
use std::{fs, path::PathBuf};
fn directory() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../packages/content/catalog/path")
}
fn resources() -> Resources {
    let mut data = (*Resources::builtin()).clone();
    let extension: PartCatalog =
        serde_json::from_slice(&fs::read(directory().join("extension.json")).unwrap()).unwrap();
    data.catalog.parts.extend(extension.parts);
    data.catalog.version = "1-2026-10-path-1".into();
    data.prices =
        serde_json::from_slice(&fs::read(directory().join("prices/2026-10-path-1.json")).unwrap())
            .unwrap();
    data
}
fn level(data: &Resources, path: bool) -> LevelSpec {
    let mut level: LevelSpec = serde_json::from_str(include_str!(
        "../../../packages/content/levels/signal/signal-01.json"
    ))
    .unwrap();
    level.lab = if path {
        let row: serde_json::Value = serde_json::from_str(include_str!(
            "../../cli/src/path_pack/fixtures/frame/level.json"
        ))
        .unwrap();
        Some(serde_json::from_value::<LabSpec>(row["spec"]["lab"].clone()).unwrap())
    } else {
        None
    };
    level.price_table = data.prices.version.clone();
    level.limits.max_parts = None;
    level.limits.allowed_parts.clear();
    level.limits.banned_parts.clear();
    level.limits.budget_usd_per_month = None;
    level.given = BoardSnapshot {
        catalog_version: data.catalog.version.clone(),
        price_table: data.prices.version.clone(),
        ..Default::default()
    };
    level
}
fn part(id: &str, kind: &str) -> Part {
    Part {
        id: id.into(),
        part_type: kind.into(),
        ..Default::default()
    }
}
fn board(data: &Resources, parts: Vec<Part>) -> BoardSnapshot {
    BoardSnapshot {
        catalog_version: data.catalog.version.clone(),
        price_table: data.prices.version.clone(),
        parts,
        ..Default::default()
    }
}
fn host(item: &str) -> Zone {
    Zone {
        id: "host".into(),
        zone_type: ZoneType::Host,
        w: 200.0,
        h: 200.0,
        props: std::collections::BTreeMap::from([(
            "priceItem".into(),
            PropertyValue::Text(item.into()),
        )]),
        ..Default::default()
    }
}
fn simulator(data: Resources) -> Simulator {
    Simulator::new(data.catalog, data.protocols, data.network, data.prices)
}
fn input(level: LevelSpec, board: BoardSnapshot) -> SimInput {
    SimInput {
        level,
        board,
        seed: 42,
        options: SimOptions {
            samples_per_class: 1,
            ..Default::default()
        },
        answer: None,
        checkpoints: vec![],
        lab: None,
        par: None,
    }
}

#[test]
fn each_reserved_part_rejects_fluid_and_fixed_path_parts_are_not_addable() {
    let data = resources();
    let fluid = level(&data, false);
    let path = level(&data, true);
    for (id, scope) in LAB_ONLY_PARTS
        .into_iter()
        .filter(|(_, scope)| *scope == LabPartScope::Path)
    {
        let board = board(&data, vec![part("p", id)]);
        assert!(validate_lab_part_scope(&fluid, &board).is_err(), "{id}");
        assert!(validate_lab_part_scope(&path, &board).is_ok(), "{id}");
        assert!(!lab_part_addable(scope, id));
        assert!(!board_check::check(&fluid, &board, &data).valid, "{id}");
        assert!(
            simulator(data.clone())
                .engine(&input(fluid.clone(), board))
                .is_err(),
            "{id}"
        );
    }
}

#[test]
fn aliases_reserved_id_relabels_and_host_price_items_reject_before_fluid_state() {
    let mut data = resources();
    let mut alias = data.catalog.parts["hw.core"].clone();
    alias.id = "part.alias".into();
    alias.family = "hosts".into();
    data.catalog.parts.insert(alias.id.clone(), alias);
    let fluid = level(&data, false);
    for board in [board(&data, vec![part("p", "part.alias")]), {
        let mut board = board(&data, vec![]);
        board.zones.push(host("part.alias"));
        board
    }] {
        assert!(!board_check::check(&fluid, &board, &data).valid);
        assert!(
            simulator(data.clone())
                .engine(&input(fluid.clone(), board))
                .is_err()
        );
    }
    data.catalog.parts.get_mut("hw.core").unwrap().behaviour = BehaviourKind::Service;
    let relabeled = board(&data, vec![part("p", "hw.core")]);
    assert!(
        simulator(data.clone())
            .engine(&input(fluid.clone(), relabeled))
            .is_err()
    );
    for (id, _) in LAB_ONLY_PARTS
        .into_iter()
        .filter(|(_, scope)| *scope == LabPartScope::Path)
    {
        for item in [id, data.catalog.parts[id].price_item.as_str()] {
            let mut board = board(&data, vec![]);
            board.zones.push(host(item));
            assert!(!board_check::check(&fluid, &board, &data).valid, "{item}");
            assert!(
                !board_check::check(&level(&data, true), &board, &data).valid,
                "{item}"
            );
            assert!(
                simulator(data.clone())
                    .engine(&input(fluid.clone(), board))
                    .is_err(),
                "{item}"
            );
        }
    }
}

#[test]
fn physical_parts_charge_one_explicit_price_inside_and_outside_hosts() {
    let data = resources();
    let level = level(&data, true);
    let all = board(
        &data,
        LAB_ONLY_PARTS
            .iter()
            .filter(|(_, scope)| *scope == LabPartScope::Path)
            .map(|(id, _)| part(&id.replace('.', "_"), id))
            .collect(),
    );
    assert!(
        board_check::check(&level, &all, &data)
            .limits
            .iter()
            .any(
                |result| result.kind == cogore_sim::report::LimitKind::BoardIntegrity
                    && result.pass
            )
    );
    let all_lines = board_check::invoice(&all, &data);
    assert_eq!(all_lines.len(), 20);
    assert!(all_lines.iter().all(|line| line.quantity == 1.0));
    assert_eq!(
        all_lines
            .iter()
            .map(|line| line.cost_usd_month)
            .sum::<f64>(),
        42_330.0
    );
    let mut board = board(
        &data,
        vec![
            part("cpu", "hw.core"),
            part("cache", "hw.l1"),
            part("gpu", "hw.gpu.h100"),
        ],
    );
    let direct = board_check::invoice(&board, &data);
    assert_eq!(direct.len(), 3);
    assert_eq!(
        direct.iter().map(|line| line.cost_usd_month).sum::<f64>(),
        1921.0
    );
    assert!(direct.iter().all(|line| line.quantity == 1.0));
    board.zones.push(host("host.vps.2-8"));
    for part in &mut board.parts {
        part.parent = Some("host".into());
    }
    let nested = board_check::invoice(&board, &data);
    for line in &direct {
        let found = nested
            .iter()
            .find(|item| item.part_id == line.part_id)
            .unwrap();
        assert_eq!(
            serde_json::to_value(found).unwrap(),
            serde_json::to_value(line).unwrap()
        );
    }
    assert_eq!(
        nested.iter().map(|line| line.cost_usd_month).sum::<f64>(),
        1937.0
    );
    let mut missing = data.clone();
    missing.prices.items.remove("path.hw.core");
    assert!(!board_check::check(&level, &board, &missing).valid);
    let mut wrong = data.clone();
    wrong.prices.items.get_mut("path.hw.core").unwrap().unit = cogore_content::PriceUnit::Gb;
    assert!(!board_check::check(&level, &board, &wrong).valid);
}

#[test]
fn adding_separate_path_data_does_not_change_old_invoices_or_fluid_output() {
    let fixed = (*Resources::builtin()).clone();
    let mut extended = resources();
    extended.catalog.version = fixed.catalog.version.clone();
    extended.prices = fixed.prices.clone();
    let original: LevelSpec = serde_json::from_str(include_str!(
        "../../../packages/content/levels/signal/signal-01.json"
    ))
    .unwrap();
    let board = original.given.clone();
    assert_eq!(
        serde_json::to_vec(&board_check::invoice(&board, &fixed)).unwrap(),
        serde_json::to_vec(&board_check::invoice(&board, &extended)).unwrap()
    );
    let input = input(original, board);
    let before = simulator(fixed).run(&input).unwrap();
    let after = simulator(extended).run(&input).unwrap();
    assert_eq!(
        serde_json::to_vec(&before).unwrap(),
        serde_json::to_vec(&after).unwrap()
    );
}
