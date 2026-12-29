#![cfg(feature = "lab-codec")]
use cogore_content::{
    BehaviourKind, PartCatalog, PhysicsCatalog, PriceTable, PropertySpec, lab_scope::*,
};
use std::{collections::BTreeSet, fs, path::PathBuf};
fn path() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../packages/content/catalog/path")
}

#[test]
fn all_twenty_parts_are_separate_and_have_only_mapped_editable_properties() {
    let catalog: PartCatalog =
        serde_json::from_slice(&fs::read(path().join("extension.json")).unwrap()).unwrap();
    let mappings: serde_json::Value =
        serde_json::from_slice(&fs::read(path().join("part-map.entries.json")).unwrap()).unwrap();
    let expected: BTreeSet<_> = LAB_ONLY_PARTS
        .iter()
        .filter_map(|(id, scope)| (*scope == LabPartScope::Path).then_some(*id))
        .collect();
    assert_eq!(expected.len(), 20);
    assert_eq!(
        catalog
            .parts
            .keys()
            .map(String::as_str)
            .collect::<BTreeSet<_>>(),
        expected
    );
    assert_eq!(mappings.as_array().unwrap().len(), 20);
    for (id, part) in &catalog.parts {
        assert_eq!(part.behaviour, BehaviourKind::Path);
        assert!(!lab_part_addable(LabPartScope::Path, id));
        let raw = fs::read(path().join("parts").join(format!("{id}.json"))).unwrap();
        let separate: cogore_content::PartSpec = serde_json::from_slice(&raw).unwrap();
        assert_eq!(
            serde_json::to_vec(part).unwrap(),
            serde_json::to_vec(&separate).unwrap()
        );
        part.fill_and_validate(&mut Default::default()).unwrap();
        let row = mappings
            .as_array()
            .unwrap()
            .iter()
            .find(|row| row["partType"] == *id)
            .unwrap();
        assert_eq!(row["availability"], "pathOnly");
        for (key, prop) in &part.props {
            if !prop.editable() {
                continue;
            }
            assert!(
                row["configuration"]["key"] == *key || row["altitude"]["key"] == *key,
                "{id}.{key}"
            );
            if let PropertySpec::String { values, .. } = prop {
                let cases = row["configuration"]["cases"].as_array().unwrap();
                assert_eq!(
                    values.iter().map(String::as_str).collect::<BTreeSet<_>>(),
                    cases
                        .iter()
                        .map(|case| case["value"].as_str().unwrap())
                        .collect()
                );
            }
        }
    }
}

#[test]
fn physics_and_price_versions_do_not_change_the_old_constants_or_items() {
    let raw = fs::read(path().join("physics.json")).unwrap();
    let physics = PhysicsCatalog::parse_json(std::str::from_utf8(&raw).unwrap()).unwrap();
    assert_eq!(physics.profiles.len(), 313);
    let mut value = serde_json::to_value(&physics).unwrap();
    value["profiles"] = serde_json::json!([]);
    value["version"] = serde_json::json!("1");
    let base: PhysicsCatalog =
        serde_json::from_slice(&fs::read(path().join("../physics.json")).unwrap()).unwrap();
    assert_eq!(value, serde_json::to_value(base).unwrap());
    let price: PriceTable =
        serde_json::from_slice(&fs::read(path().join("prices/2026-10-path-1.json")).unwrap())
            .unwrap();
    let base: PriceTable =
        serde_json::from_slice(&fs::read(path().join("../../prices/2026-10.json")).unwrap())
            .unwrap();
    assert_eq!(price.items.len(), base.items.len() + 20);
    for (id, item) in base.items {
        assert_eq!(
            serde_json::to_vec(&price.items[&id]).unwrap(),
            serde_json::to_vec(&item).unwrap()
        );
    }
    assert_eq!(price.items["path.hw.gpu.h100"].usd, 1900.0);
}
