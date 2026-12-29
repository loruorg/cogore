use cogore_content::{
    BoardSnapshot, Connection, Event, GeoMode, LevelSpec, Limits, Medium, NetworkDefaults,
};
use serde_json::{Value, json};

fn link() -> Value {
    json!({"id":"link", "from":{"node":"a","port":"out"},
        "to":{"node":"b","port":"in"}, "protocol":"http2"})
}

#[test]
fn old_connection_bytes_have_no_physical_defaults() {
    let connection: Connection = serde_json::from_value(link()).unwrap();
    assert_eq!(connection.medium, None);
    assert_eq!(connection.length_m, None);
    assert_eq!(
        serde_json::to_string(&connection).unwrap(),
        r#"{"id":"link","from":{"node":"a","port":"out"},"to":{"node":"b","port":"in"},"protocol":"http2","bandwidth":"auto","latency":"auto","tls":true,"loss":0.0,"timeoutMs":10000.0,"retries":0,"backoff":{"kind":"exponential","baseMs":100.0,"maxMs":30000.0},"jitter":0.2,"pool":{"maxConnections":6,"idleTimeoutMs":30000.0,"keepAlive":true},"dir":"both","cut":false}"#
    );
}

#[test]
fn physical_fields_round_trip_without_rounding_a_bad_length() {
    for medium in Medium::ALL {
        for length in [
            0.0,
            -0.0,
            0.000001,
            0.000003,
            2.0,
            100.123456,
            1_000_000_000.0,
        ] {
            let mut value = link();
            value["medium"] = json!(medium);
            value["lengthM"] = json!(length);
            let decoded: Connection = serde_json::from_value(value).unwrap();
            assert_eq!(decoded.medium, Some(*medium));
            assert_eq!(decoded.length_m, Some(length));
            assert!(!decoded.length_m.unwrap().is_sign_negative());
            let wire = serde_json::to_string(&decoded).unwrap();
            assert_eq!(decoded, serde_json::from_str(&wire).unwrap());
        }
    }
    for bad in [
        json!(null),
        json!(-1),
        json!(1_000_000_001_u64),
        json!(0.0000001),
        json!(1.2345678),
        json!("2"),
        json!(true),
    ] {
        let mut value = link();
        value["lengthM"] = bad;
        assert!(serde_json::from_value::<Connection>(value).is_err());
    }
    for bad in [json!(null), json!("fiber"), json!("SMF"), json!(0)] {
        let mut value = link();
        value["medium"] = bad;
        assert!(serde_json::from_value::<Connection>(value).is_err());
    }
    for bad in [f64::INFINITY, f64::NEG_INFINITY, f64::NAN] {
        assert!(cogore_content::link_physics::length_m(bad).is_err());
    }
    let duplicate = serde_json::to_string(&link()).unwrap().replacen(
        '{',
        "{\"medium\":\"smf\",\"medium\":\"air\",",
        1,
    );
    assert!(serde_json::from_str::<Connection>(&duplicate).is_err());
}

#[test]
fn unknown_regions_reject_in_all_typed_native_inputs() {
    for region in cogore_content::RegionId::ALL {
        let board: BoardSnapshot = serde_json::from_value(json!({
            "parts":[{"id":"part","type":"client.web","props":{"region":region}}],
            "zones":[{"id":"zone","type":"zone.region","w":1,"h":1,"props":{"region":region}}]
        }))
        .unwrap();
        assert_eq!(board.parts[0].props["region"].text(), Some(region.as_str()));
        assert_eq!(board.zones[0].props["region"].text(), Some(region.as_str()));
        serde_json::from_value::<Event>(json!({"kind":"region_outage","at":0,"region":region}))
            .unwrap();
        serde_json::from_value::<Event>(
            json!({"kind":"config_change","at":0,"part":"a","props":{"region":region}}),
        )
        .unwrap();
    }
    for bad in [
        json!("moon"),
        json!(""),
        json!(null),
        json!(false),
        json!(2),
        json!({}),
        json!([]),
    ] {
        for collection in ["parts", "zones"] {
            let mut board = json!({collection:[{"id":"a","type":if collection=="parts" {"client.web"} else {"zone.region"},"w":1,"h":1,"props":{"region":bad}}]});
            if collection == "parts" {
                board[collection][0].as_object_mut().unwrap().remove("w");
                board[collection][0].as_object_mut().unwrap().remove("h");
            }
            assert!(serde_json::from_value::<BoardSnapshot>(board).is_err());
        }
        assert!(serde_json::from_value::<Limits>(json!({"regions":[bad]})).is_err());
        assert!(
            serde_json::from_value::<Event>(json!({"kind":"region_outage","at":0,"region":bad}))
                .is_err()
        );
        assert!(
            serde_json::from_value::<Event>(
                json!({"kind":"config_change","at":0,"part":"a","props":{"region":bad}})
            )
            .is_err()
        );
    }
}

#[test]
fn network_regions_keep_the_catalog_values_and_reject_invalid_coordinates() {
    let source = include_str!("../../../packages/content/catalog/network.json");
    let original: Value = serde_json::from_str(source).unwrap();
    let network: NetworkDefaults = serde_json::from_str(source).unwrap();
    for (region, source) in network
        .regions
        .iter()
        .zip(original["regions"].as_array().unwrap())
    {
        assert_eq!(region.id.as_str(), source["id"].as_str().unwrap());
        assert_eq!(region.latitude, source["latitude"].as_f64().unwrap());
        assert_eq!(region.longitude, source["longitude"].as_f64().unwrap());
    }
    for (field, bad) in [
        ("id", json!("moon")),
        ("latitude", json!(90.1)),
        ("longitude", json!(-180.1)),
    ] {
        let mut value = original.clone();
        value["regions"][0][field] = bad;
        assert!(serde_json::from_value::<NetworkDefaults>(value).is_err());
    }
}

#[test]
fn geo_is_optional_but_never_null_or_an_unknown_mode() {
    let original: Value = serde_json::from_str(include_str!(
        "../../../packages/content/levels/signal/signal-01.json"
    ))
    .unwrap();
    let level: LevelSpec = serde_json::from_value(original.clone()).unwrap();
    assert_eq!(level.geo, None);
    let invalid_event = Event::ConfigChange {
        at: 0.0,
        part: "a".into(),
        props: std::collections::BTreeMap::from([(
            "region".into(),
            cogore_content::PropertyValue::Text("moon".into()),
        )]),
        rollout: None,
    };
    assert!(cogore_content::validate::validate_event(&invalid_event, &level).is_err());
    assert!(serde_json::to_value(level).unwrap().get("geo").is_none());
    for mode in GeoMode::ALL {
        let mut value = original.clone();
        value["geo"] = json!(mode);
        let level: LevelSpec = serde_json::from_value(value).unwrap();
        assert_eq!(level.geo, Some(*mode));
    }
    for bad in [json!(null), json!(""), json!("bucket"), json!(false)] {
        let mut value = original.clone();
        value["geo"] = bad;
        assert!(serde_json::from_value::<LevelSpec>(value).is_err());
    }
}

#[test]
fn schemas_keep_new_fields_optional_and_nonnullable() {
    let schema = serde_json::to_value(schemars::schema_for!(Connection)).unwrap();
    assert_eq!(schema["properties"]["medium"]["$ref"], "#/$defs/Medium");
    assert_eq!(schema["properties"]["lengthM"]["type"], "number");
    for name in ["medium", "lengthM"] {
        assert!(
            !schema["required"]
                .as_array()
                .unwrap()
                .contains(&json!(name))
        );
        assert!(schema["properties"][name].get("default").is_none());
    }
    let schema = serde_json::to_value(schemars::schema_for!(BoardSnapshot)).unwrap();
    for name in ["Part", "Zone"] {
        assert_eq!(
            schema["$defs"][name]["properties"]["props"]["properties"]["region"]["$ref"],
            "#/$defs/RegionId"
        );
    }
}
