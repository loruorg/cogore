use cogore_content::{LevelSpec, Span};

fn legacy_level() -> serde_json::Value {
    serde_json::json!({
        "id": "span-contract", "slug": "span-contract", "world": "signal", "order": 1,
        "type": "build", "difficulty": 1, "concepts": ["latency"],
        "priceTable": "2026-10", "simVersion": "1", "seed": "7",
        "time": {"ticks": 1, "tickSeconds": 0.1},
        "traffic": {"classes": [], "primaryClass": "read"},
        "limits": {}, "targets": [], "given": {},
        "stars": {"third": {"metric": "p99", "max": "par"}},
        "reference": {"board": "./reference.json"}, "naive": {"board": "./naive.json"}
    })
}

#[test]
fn legacy_region_wire_baseline() {
    let level: LevelSpec = serde_json::from_value(legacy_level()).unwrap();
    let bytes = serde_json::to_vec(&level).unwrap();
    // Captured from the old LevelSpec before it had a span field.
    assert_eq!(
        cogore_content::sha256(&bytes),
        "b8d7d24cb2cbe3e71a6804ee4bc21bc5f3e2b037d36079affca05c89959c6ec4"
    );
    assert_eq!(level.span, Span::Region);
    assert!(serde_json::to_value(&level).unwrap().get("span").is_none());
    let mut explicit = legacy_level();
    explicit["span"] = "region".into();
    let explicit: LevelSpec = serde_json::from_value(explicit).unwrap();
    assert_eq!(serde_json::to_vec(&explicit).unwrap(), bytes);
}

#[test]
fn all_six_spans_keep_their_wire_name_and_reference_time() {
    for (name, expected, nanos) in [
        ("chip", Span::Chip, 1),
        ("node", Span::Node, 100),
        ("rack", Span::Rack, 1_000),
        ("datacenter", Span::Datacenter, 1_000),
        ("region", Span::Region, 1_000_000),
        ("planet", Span::Planet, 1_000_000),
    ] {
        let mut wire = legacy_level();
        wire["span"] = name.into();
        let level: LevelSpec = serde_json::from_value(wire).unwrap();
        assert_eq!(level.span, expected);
        assert_eq!(level.span.reference_nanoseconds(), nanos);
        let encoded = serde_json::to_value(&level).unwrap();
        if name != "region" {
            assert_eq!(encoded["span"], name);
        }
        let restored: LevelSpec = serde_json::from_value(encoded).unwrap();
        assert_eq!(restored.span, expected);
    }
}

#[test]
fn invalid_spans_and_a_scale_alias_are_rejected() {
    for bad in [
        serde_json::Value::Null,
        serde_json::json!(42),
        serde_json::json!(""),
        serde_json::json!("Region"),
        serde_json::json!("scale"),
        serde_json::json!("world"),
        serde_json::json!(["chip"]),
    ] {
        let mut wire = legacy_level();
        wire["span"] = bad;
        assert!(serde_json::from_value::<LevelSpec>(wire).is_err());
    }
    let mut alias = legacy_level();
    alias["scale"] = "chip".into();
    assert!(serde_json::from_value::<LevelSpec>(alias).is_err());
}

#[test]
fn span_schema_keeps_the_legacy_field_optional_and_the_set_closed() {
    let schema = serde_json::to_value(schemars::schema_for!(LevelSpec)).unwrap();
    assert!(
        schema["required"]
            .as_array()
            .unwrap()
            .iter()
            .all(|field| field != "span")
    );
    assert_eq!(
        schema["$defs"]["Span"]["enum"],
        serde_json::json!(["chip", "node", "rack", "datacenter", "region", "planet"])
    );
}
