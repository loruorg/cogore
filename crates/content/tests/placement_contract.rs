use cogore_content::*;
use serde_json::json;
use std::collections::BTreeMap;

fn board() -> BoardSnapshot {
    serde_json::from_value(json!({
        "parts": [], "connections": [],
        "zones": [
            {"id":"dc","type":"zone.datacenter","w":1000,"h":1000},
            {"id":"rack","type":"zone.rack","parent":"dc","w":100,"h":200},
            {"id":"feed-a","type":"zone.power","parent":"dc","w":1000,"h":1000,"props":{"feeds":["rack"]}},
            {"id":"feed-b","type":"zone.power","parent":"dc","w":1000,"h":1000,"props":{"feeds":["rack"]}}
        ]
    })).unwrap()
}

#[test]
fn zone_types_are_closed_and_power_overlays_can_share_a_rack() {
    for name in [
        "die",
        "core",
        "numa",
        "datacenter",
        "row",
        "rack",
        "power",
        "region",
        "az",
        "vpc",
        "host",
    ] {
        let wire = format!("zone.{name}");
        let kind: ZoneType = serde_json::from_value(json!(wire)).unwrap();
        assert_eq!(kind.as_str(), wire);
        assert_eq!(serde_json::to_value(kind).unwrap(), wire);
    }
    assert!(serde_json::from_value::<ZoneType>(json!("zone.campus")).is_err());
    let input = board();
    validate_placement(&input).unwrap();
    let canonical = canonicalize(&input, &PartCatalog::default()).unwrap();
    assert_eq!(
        canonical
            .zones
            .iter()
            .filter(|zone| zone.zone_type == ZoneType::Power)
            .count(),
        2
    );
    assert_eq!(
        canonical
            .zones
            .iter()
            .find(|zone| zone.id == "rack")
            .unwrap()
            .parent
            .as_deref(),
        Some("dc")
    );
    for zone in canonical
        .zones
        .iter()
        .filter(|zone| zone.zone_type == ZoneType::Power)
    {
        assert_eq!(
            zone.props["feeds"],
            PropertyValue::TextList(vec!["rack".into()])
        );
    }
}

#[test]
fn power_feed_membership_is_bounded_and_cannot_replace_containment() {
    for feeds in [
        json!([]),
        json!(["rack", "rack"]),
        json!(["absent"]),
        json!(["dc"]),
        json!(["feed-a"]),
        json!("rack"),
        json!(vec!["rack"; 501]),
    ] {
        let mut input = board();
        input.zones[2]
            .props
            .insert("feeds".into(), serde_json::from_value(feeds).unwrap());
        assert!(validate_placement(&input).is_err());
    }
    let mut missing = board();
    missing.zones[2].props.clear();
    assert!(validate_placement(&missing).is_err());
    let mut wrong_owner = board();
    wrong_owner.zones[1]
        .props
        .insert("feeds".into(), PropertyValue::TextList(vec!["rack".into()]));
    assert!(validate_placement(&wrong_owner).is_err());
    let mut contained = board();
    contained.zones[1].parent = Some("feed-a".into());
    assert!(validate_placement(&contained).is_err());
    let mut contained_part = board();
    contained_part.parts.push(Part {
        id: "part".into(),
        part_type: "client.web".into(),
        parent: Some("feed-a".into()),
        ..Default::default()
    });
    assert!(validate_placement(&contained_part).is_err());
}

#[test]
fn geographic_coordinates_need_a_pair_and_keep_no_inferred_location() {
    let mut empty = BTreeMap::new();
    canonical_coordinates(&mut empty).unwrap();
    assert!(empty.is_empty());
    let mut props: Properties =
        serde_json::from_value(json!({"lat":51.5074004,"lon":180})).unwrap();
    canonical_coordinates(&mut props).unwrap();
    assert_eq!(props["lat"], PropertyValue::Number(51.5074));
    assert_eq!(props["lon"], PropertyValue::Number(-180.0));
    for invalid in [
        json!({"lat":1}),
        json!({"lon":1}),
        json!({"lat":90.0000001,"lon":0}),
        json!({"lat":0,"lon":180.0000001}),
        json!({"lat":"0","lon":0}),
        json!({"lat":false,"lon":0}),
    ] {
        let mut props = serde_json::from_value(invalid).unwrap();
        assert!(canonical_coordinates(&mut props).is_err());
    }
    for value in [f64::NAN, f64::INFINITY, f64::NEG_INFINITY] {
        let mut props = BTreeMap::from([
            ("lat".into(), PropertyValue::Number(value)),
            ("lon".into(), PropertyValue::Number(0.0)),
        ]);
        assert!(canonical_coordinates(&mut props).is_err());
    }
}

#[test]
fn shared_coordinates_pass_catalog_validation_without_new_defaults() {
    let catalog: PartSpec = serde_json::from_str(include_str!(
        "../../../packages/content/catalog/parts/client.web.json"
    ))
    .unwrap();
    let mut legacy = BTreeMap::new();
    catalog.fill_and_validate(&mut legacy).unwrap();
    assert!(!legacy.contains_key("lat") && !legacy.contains_key("lon"));
    let mut placed = legacy.clone();
    placed.insert("lat".into(), PropertyValue::Number(-90.0));
    placed.insert("lon".into(), PropertyValue::Number(180.0));
    catalog.fill_and_validate(&mut placed).unwrap();
    assert_eq!(placed.remove("lon"), Some(PropertyValue::Number(-180.0)));
    placed.remove("lat");
    assert_eq!(placed, legacy);
}

#[test]
fn map_view_metadata_has_one_explicit_projection() {
    let map: BoardMap = serde_json::from_value(json!({"projection":"equirectangular"})).unwrap();
    assert_eq!(
        serde_json::to_value(map).unwrap(),
        json!({"projection":"equirectangular"})
    );
    for invalid in [
        json!({}),
        json!(null),
        json!({"projection":"mercator"}),
        json!({"projection":"equirectangular","lat":0}),
    ] {
        assert!(serde_json::from_value::<BoardMap>(invalid).is_err());
    }
}
