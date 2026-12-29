use cogore_content::physics::{GeoMode, Medium, RegionId};
use serde_json::json;

#[test]
fn core_scalar_wire_types_have_exact_membership_and_no_aliases() {
    let regions = [
        "eu-central",
        "eu-west",
        "us-east",
        "us-west",
        "ap-northeast",
        "ap-southeast",
        "sa-east",
        "au-east",
    ];
    let media = ["dac", "smf", "mmf", "hcf", "air", "vacuum"];
    let modes = ["distance", "buckets"];
    assert_eq!(
        RegionId::ALL.iter().map(|v| v.as_str()).collect::<Vec<_>>(),
        regions
    );
    assert_eq!(
        Medium::ALL.iter().map(|v| v.as_str()).collect::<Vec<_>>(),
        media
    );
    assert_eq!(
        GeoMode::ALL.iter().map(|v| v.as_str()).collect::<Vec<_>>(),
        modes
    );
    for value in RegionId::ALL {
        assert_eq!(RegionId::from_wire(value.as_str()), Some(*value));
        assert_eq!(
            serde_json::from_value::<RegionId>(json!(value.as_str())).unwrap(),
            *value
        );
        assert_eq!(serde_json::to_value(value).unwrap(), value.as_str());
    }
    for value in Medium::ALL {
        assert_eq!(Medium::from_wire(value.as_str()), Some(*value));
        assert_eq!(
            serde_json::from_value::<Medium>(json!(value.as_str())).unwrap(),
            *value
        );
    }
    for value in GeoMode::ALL {
        assert_eq!(GeoMode::from_wire(value.as_str()), Some(*value));
        assert_eq!(
            serde_json::from_value::<GeoMode>(json!(value.as_str())).unwrap(),
            *value
        );
    }
    for value in ["", "EU-WEST", "eu-west-1", "mars", "eu-west\n"] {
        assert!(RegionId::from_wire(value).is_none());
        assert!(serde_json::from_value::<RegionId>(json!(value)).is_err());
    }
    for value in ["", "SMF", "fiber", "copper", "air ", "vacuum\n"] {
        assert!(Medium::from_wire(value).is_none());
        assert!(serde_json::from_value::<Medium>(json!(value)).is_err());
    }
    for value in ["", "Distance", "bucket", "auto", "buckets\n"] {
        assert!(GeoMode::from_wire(value).is_none());
        assert!(serde_json::from_value::<GeoMode>(json!(value)).is_err());
    }
    for value in [json!(null), json!(1), json!({"kind":"distance"})] {
        assert!(serde_json::from_value::<RegionId>(value.clone()).is_err());
        assert!(serde_json::from_value::<Medium>(value.clone()).is_err());
        assert!(serde_json::from_value::<GeoMode>(value).is_err());
    }
    let schema = serde_json::to_value(schemars::schema_for!(RegionId)).unwrap();
    assert_eq!(schema["enum"], json!(regions));
    let schema = serde_json::to_value(schemars::schema_for!(Medium)).unwrap();
    assert_eq!(schema["enum"], json!(media));
    let schema = serde_json::to_value(schemars::schema_for!(GeoMode)).unwrap();
    assert_eq!(schema["enum"], json!(modes));
}

#[test]
fn region_members_match_the_existing_catalog_bytes_and_order() {
    let network: serde_json::Value = serde_json::from_str(include_str!(
        "../../../packages/content/catalog/network.json"
    ))
    .unwrap();
    let rows = network["regions"].as_array().unwrap();
    assert_eq!(rows.len(), RegionId::ALL.len());
    for (row, region) in rows.iter().zip(RegionId::ALL) {
        assert_eq!(row["id"], region.as_str());
        assert!((-90.0..=90.0).contains(&row["latitude"].as_f64().unwrap()));
        assert!((-180.0..=180.0).contains(&row["longitude"].as_f64().unwrap()));
    }
}

#[cfg(feature = "lab-codec")]
mod full {
    use super::*;
    use cogore_content::{Ps, physics::*};
    use serde_json::Value;
    use ts_rs::TS;

    const SOURCE: &str = include_str!("../../../packages/content/catalog/physics.json");
    fn source() -> Value {
        serde_json::from_str(SOURCE).unwrap()
    }
    fn parse(value: &Value) -> Result<PhysicsCatalog, PhysicsError> {
        PhysicsCatalog::parse_json(&serde_json::to_string(value).unwrap())
    }
    fn profiles() -> Vec<Value> {
        vec![
            json!({"kind":"ethernetPort","id":"fixture.ethernet","rateBps":400000000000u64,
                "fixedPs":"0","forward":{"kind":"cutThrough","headerReadBytes":64}}),
            json!({"kind":"rawPort","id":"fixture.raw","rateBps":1000,"fixedPs":"1"}),
            json!({"kind":"nicReceive","id":"fixture.nic","fixedPs":"500"}),
            json!({"kind":"stack","id":"fixture.stack","mode":"kernel","sendPs":"6250000","receivePs":"6250000"}),
            json!({"kind":"pcie","id":"fixture.pcie","generation":"gen4","laneRateBps":16000000000u64,
                "codingDataBits":128,"codingWireBits":130,"fixedPs":"0"}),
            json!({"kind":"deviceDelay","id":"fixture.delay","fixedPs":"100"}),
            json!({"kind":"gpu","id":"fixture.gpu","hbmCapacityBytes":1099511627776u64,
                "hbmBytesPerSecond":3350000000000u64,"peerBytesPerSecond":450000000000u64,
                "peerTotalBytesPerSecond":900000000000u64,"transferFixedPs":"0",
                "precisions":[{"precision":"bf16","operationsPerSecond":1000000000000u64}]}),
        ]
    }
    fn with_profiles() -> Value {
        let mut value = source();
        value["profiles"] = json!(profiles());
        value
    }
    fn with_raw_profile(profile: &str) -> String {
        serde_json::to_string(&source()).unwrap().replacen(
            "\"profiles\":[]",
            &format!("\"profiles\":[{profile}]"),
            1,
        )
    }

    #[test]
    fn initial_catalog_pins_constants_and_adds_no_device_or_default_fields() {
        let catalog = PhysicsCatalog::parse_json(SOURCE).unwrap();
        assert_eq!(serde_json::to_value(&catalog).unwrap(), source());
        assert_eq!(catalog.schema, 1);
        assert_eq!(catalog.version, "1");
        assert_eq!(catalog.light_speed_mps, 299_792_458);
        assert_eq!(catalog.sphere_radius_m, 6_371_000);
        assert_eq!(catalog.default_region_route_factor_ppm, 1_300_000);
        assert_eq!(
            catalog
                .media
                .iter()
                .map(|row| row.group_index_ppm)
                .collect::<Vec<_>>(),
            [
                1_500_000, 1_468_200, 1_480_000, 1_003_000, 1_000_300, 1_000_000
            ]
        );
        assert!(catalog.profiles.is_empty());
        assert_eq!(catalog.ethernet.preamble_sfd_bytes, 8);
        assert_eq!(catalog.ethernet.inter_frame_gap_bytes, 12);
        assert_eq!(catalog.ethernet.mac_header_bytes, 14);
        assert_eq!(catalog.ethernet.fcs_bytes, 4);
        assert_eq!(catalog.ethernet.minimum_frame_bytes, 64);
        assert_eq!(catalog.ethernet.default_mtu_payload_bytes, 1500);
        assert_eq!(
            [
                catalog.placement_lengths_um.rack,
                catalog.placement_lengths_um.row,
                catalog.placement_lengths_um.hall,
                catalog.placement_lengths_um.campus
            ],
            [2_000_000, 30_000_000, 100_000_000, 2_000_000_000]
        );
    }

    #[test]
    fn every_declared_profile_round_trips_without_unit_conversion() {
        let value = with_profiles();
        let catalog = parse(&value).unwrap();
        assert_eq!(serde_json::to_value(&catalog).unwrap(), value);
        assert_eq!(
            catalog
                .profiles
                .iter()
                .map(HardwareProfile::id)
                .collect::<Vec<_>>(),
            [
                "fixture.ethernet",
                "fixture.raw",
                "fixture.nic",
                "fixture.stack",
                "fixture.pcie",
                "fixture.delay",
                "fixture.gpu"
            ]
        );
        for forward in [
            json!({"kind":"source"}),
            json!({"kind":"storeAndForward"}),
            json!({"kind":"cutThrough","headerReadBytes":14}),
        ] {
            let mut value = with_profiles();
            value["profiles"][0]["forward"] = forward;
            parse(&value).unwrap();
        }
        for mode in StackMode::ALL {
            let mut value = with_profiles();
            value["profiles"][3]["mode"] = json!(mode);
            parse(&value).unwrap();
        }
        for generation in PcieGeneration::ALL {
            let mut value = with_profiles();
            value["profiles"][4]["generation"] = json!(generation);
            parse(&value).unwrap();
        }
        let mut value = with_profiles();
        value["profiles"][6]["precisions"] = json!(
            Precision::ALL
                .iter()
                .map(|precision| PrecisionRate {
                    precision: *precision,
                    operations_per_second: 1
                })
                .collect::<Vec<_>>()
        );
        parse(&value).unwrap();
    }

    #[test]
    fn unknown_fields_nulls_and_unknown_law_names_reject() {
        for path in [
            "",
            "/media/0",
            "/ethernet",
            "/placementLengthsUm",
            "/profiles/0",
            "/profiles/0/forward",
            "/profiles/6/precisions/0",
        ] {
            let mut value = with_profiles();
            value
                .pointer_mut(path)
                .unwrap()
                .as_object_mut()
                .unwrap()
                .insert("extra".into(), json!(1));
            assert!(parse(&value).is_err(), "{path}");
        }
        for (path, bad) in [
            ("/profiles/0/kind", "switch"),
            ("/profiles/0/forward/kind", "cut-through"),
            ("/profiles/3/mode", "userspace"),
            ("/profiles/4/generation", "gen7"),
            ("/profiles/6/precisions/0/precision", "fp8"),
            ("/media/0/medium", "fiber"),
        ] {
            let mut value = with_profiles();
            *value.pointer_mut(path).unwrap() = json!(bad);
            assert!(parse(&value).is_err(), "{path}");
        }
        for path in [
            "/profiles",
            "/profiles/0/forward",
            "/profiles/1/fixedPs",
            "/media",
            "/version",
        ] {
            let mut value = with_profiles();
            *value.pointer_mut(path).unwrap() = Value::Null;
            assert!(parse(&value).is_err(), "{path}");
        }
        let mut value = with_profiles();
        value["profiles"][1]["bandwidthMbps"] = json!(1);
        assert!(parse(&value).is_err());
    }

    #[test]
    fn duplicate_json_keys_reject_before_a_value_map_can_hide_them() {
        let duplicate = serde_json::to_string(&source()).unwrap().replacen(
            "\"schema\":1",
            "\"schema\":1,\"schema\":1",
            1,
        );
        assert!(PhysicsCatalog::parse_json(&duplicate).is_err());
        for profile in [
            r#"{"kind":"rawPort","kind":"rawPort","id":"a","rateBps":1,"fixedPs":"0"}"#,
            r#"{"kind":"rawPort","id":"a","id":"b","rateBps":1,"fixedPs":"0"}"#,
            r#"{"kind":"rawPort","id":"a","rateBps":1,"rateBps":2,"fixedPs":"0"}"#,
            r#"{"kind":"ethernetPort","id":"a","rateBps":1,"fixedPs":"0","forward":{"kind":"source","kind":"source"}}"#,
        ] {
            assert!(
                PhysicsCatalog::parse_json(&with_raw_profile(profile)).is_err(),
                "{profile}"
            );
        }
        let duplicate = serde_json::to_string(&source()).unwrap().replacen(
            "\"rack\":2000000",
            "\"rack\":2000000,\"rack\":2000000",
            1,
        );
        assert!(PhysicsCatalog::parse_json(&duplicate).is_err());
    }

    #[test]
    fn uint_numbers_match_schema_integers_and_reject_unsafe_values_and_negative_zero() {
        for number in ["1000", "1000.0", "1e3"] {
            let text = with_raw_profile(&format!(
                r#"{{"kind":"rawPort","id":"a","rateBps":{number},"fixedPs":"0"}}"#
            ));
            let parsed = PhysicsCatalog::parse_json(&text).unwrap();
            assert_eq!(
                serde_json::to_value(parsed).unwrap()["profiles"][0]["rateBps"],
                1000
            );
        }
        for number in [
            "-0",
            "-0.0",
            "-1",
            "1.5",
            "9007199254740992",
            "1e309",
            "NaN",
            "null",
            "true",
            "\"1\"",
        ] {
            let text = with_raw_profile(&format!(
                r#"{{"kind":"rawPort","id":"a","rateBps":{number},"fixedPs":"0"}}"#
            ));
            assert!(PhysicsCatalog::parse_json(&text).is_err(), "{number}");
        }
    }

    #[test]
    fn fixed_times_use_canonical_ps_strings_and_keep_the_scalar_u64_limit_separate() {
        for value in ["0", "1", "3600000000000000"] {
            let mut input = with_profiles();
            input["profiles"][1]["fixedPs"] = json!(value);
            parse(&input).unwrap();
        }
        for value in [
            json!(0),
            json!(1.5),
            json!("01"),
            json!("-0"),
            json!("1e3"),
            json!("NaN"),
            json!("3600000000000001"),
            json!("18446744073709551615"),
        ] {
            let mut input = with_profiles();
            input["profiles"][1]["fixedPs"] = value;
            assert!(parse(&input).is_err());
        }
        assert_eq!(
            serde_json::from_value::<Ps>(json!("18446744073709551615")).unwrap(),
            Ps::new(u64::MAX)
        );
        for path in [
            "/profiles/3/sendPs",
            "/profiles/3/receivePs",
            "/profiles/4/fixedPs",
            "/profiles/6/transferFixedPs",
        ] {
            let mut input = with_profiles();
            *input.pointer_mut(path).unwrap() = json!("3600000000000001");
            assert!(parse(&input).is_err(), "{path}");
        }
    }

    #[test]
    fn rates_capacities_and_operations_have_independent_exact_bounds() {
        for path in [
            "/profiles/0/rateBps",
            "/profiles/1/rateBps",
            "/profiles/4/laneRateBps",
            "/profiles/6/hbmBytesPerSecond",
            "/profiles/6/peerBytesPerSecond",
            "/profiles/6/peerTotalBytesPerSecond",
        ] {
            for invalid in [0, 1_000_000_000_000_001u64] {
                let mut value = with_profiles();
                *value.pointer_mut(path).unwrap() = json!(invalid);
                assert!(parse(&value).is_err(), "{path}:{invalid}");
            }
        }
        let mut value = with_profiles();
        value["profiles"][0]["rateBps"] = json!(1_000_000_000_000_000u64);
        value["profiles"][1]["rateBps"] = json!(1);
        value["profiles"][6]["precisions"][0]["operationsPerSecond"] =
            json!(9_007_199_254_740_991u64);
        parse(&value).unwrap();
        for (path, maximum) in [
            ("/profiles/6/hbmCapacityBytes", 1_099_511_627_776u64),
            (
                "/profiles/6/precisions/0/operationsPerSecond",
                9_007_199_254_740_991,
            ),
        ] {
            for invalid in [0, maximum + 1] {
                let mut value = with_profiles();
                *value.pointer_mut(path).unwrap() = json!(invalid);
                assert!(parse(&value).is_err(), "{path}:{invalid}");
            }
        }
        let mut value = with_profiles();
        value["profiles"][6]["peerTotalBytesPerSecond"] = json!(449_999_999_999u64);
        assert!(parse(&value).is_err());
        value["profiles"][6]["peerTotalBytesPerSecond"] =
            value["profiles"][6]["peerBytesPerSecond"].clone();
        parse(&value).unwrap();
    }

    #[test]
    fn pcie_coding_and_ethernet_thresholds_reject_unsupported_shapes() {
        for (data, wire, valid) in [
            (1, 1, true),
            (1024, 1024, true),
            (128, 130, true),
            (0, 130, false),
            (128, 0, false),
            (1025, 1025, false),
            (130, 128, false),
        ] {
            let mut value = with_profiles();
            value["profiles"][4]["codingDataBits"] = json!(data);
            value["profiles"][4]["codingWireBits"] = json!(wire);
            assert_eq!(parse(&value).is_ok(), valid, "{data}/{wire}");
        }
        for (bytes, valid) in [(13, false), (14, true), (64, true), (65, false)] {
            let mut value = with_profiles();
            value["profiles"][0]["forward"]["headerReadBytes"] = json!(bytes);
            assert_eq!(parse(&value).is_ok(), valid);
        }
        let mut value = with_profiles();
        value["profiles"][0]["forward"] = json!({"kind":"source","headerReadBytes":14});
        assert!(parse(&value).is_err());
    }

    #[test]
    fn identifiers_and_profiles_are_bounded_and_unique_across_kinds() {
        for id in ["", "Upper", ".prefix", "has space", "part/one", "part\n"] {
            let mut value = with_profiles();
            value["profiles"][0]["id"] = json!(id);
            assert!(parse(&value).is_err(), "{id:?}");
        }
        for (length, valid) in [(1, true), (80, true), (81, false)] {
            let mut value = with_profiles();
            value["profiles"][0]["id"] = json!("a".repeat(length));
            assert_eq!(parse(&value).is_ok(), valid);
        }
        for version in ["", "_first", "bad version", "bad\n"] {
            let mut value = source();
            value["version"] = json!(version);
            assert!(parse(&value).is_err());
        }
        for (length, valid) in [(1, true), (64, true), (65, false)] {
            let mut value = source();
            value["version"] = json!("A".repeat(length));
            assert_eq!(parse(&value).is_ok(), valid);
        }
        let mut value = with_profiles();
        value["profiles"][1]["id"] = value["profiles"][0]["id"].clone();
        assert!(parse(&value).is_err());
        for count in [512, 513] {
            let mut value = source();
            value["profiles"] = json!(
                (0..count)
                    .map(|index| json!({"kind":"deviceDelay",
                "id":format!("fixture.{index}"),"fixedPs":"0"}))
                    .collect::<Vec<_>>()
            );
            assert_eq!(parse(&value).is_ok(), count == 512);
        }
    }

    #[test]
    fn arrays_and_fixed_constants_cannot_change_under_schema_one() {
        for path in [
            "/schema",
            "/lightSpeedMps",
            "/sphereRadiusM",
            "/defaultRegionRouteFactorPpm",
            "/media/0/groupIndexPpm",
            "/ethernet/preambleSfdBytes",
            "/ethernet/interFrameGapBytes",
            "/ethernet/macHeaderBytes",
            "/ethernet/fcsBytes",
            "/ethernet/minimumFrameBytes",
            "/ethernet/defaultMtuPayloadBytes",
            "/placementLengthsUm/rack",
            "/placementLengthsUm/row",
            "/placementLengthsUm/hall",
            "/placementLengthsUm/campus",
        ] {
            let mut value = source();
            let old = value.pointer(path).unwrap().as_u64().unwrap();
            *value.pointer_mut(path).unwrap() = json!(old + 1);
            assert!(parse(&value).is_err(), "{path}");
        }
        let mut value = source();
        value["media"][1] = value["media"][0].clone();
        assert!(parse(&value).is_err());
        for count in [0, 5, 7] {
            let mut value = source();
            value["media"] = json!(vec![source()["media"][0].clone(); count]);
            assert!(parse(&value).is_err());
        }
        let mut value = with_profiles();
        value["profiles"][6]["precisions"] = json!([
            {"precision":"bf16","operationsPerSecond":1}, {"precision":"bf16","operationsPerSecond":2}]);
        assert!(parse(&value).is_err());
        for count in [0, 6] {
            let mut value = with_profiles();
            value["profiles"][6]["precisions"] = json!(vec![
                json!({"precision":"bf16","operationsPerSecond":1});
                count
            ]);
            assert!(parse(&value).is_err());
        }
        // Validate manually constructed data too, not only the JSON loader.
        let mut typed = parse(&with_profiles()).unwrap();
        typed.profiles.push(typed.profiles[0].clone());
        assert!(typed.validate().is_err());
    }

    #[test]
    fn generated_schema_keeps_closed_records_and_exact_wire_units() {
        let schema = serde_json::to_value(schemars::schema_for!(PhysicsCatalog)).unwrap();
        assert_eq!(schema["additionalProperties"], false);
        assert_eq!(schema["properties"]["media"]["minItems"], 6);
        assert_eq!(schema["properties"]["media"]["maxItems"], 6);
        assert_eq!(schema["properties"]["media"]["uniqueItems"], true);
        assert_eq!(schema["properties"]["media"]["x-uniqueBy"], "medium");
        assert_eq!(schema["properties"]["profiles"]["maxItems"], 512);
        assert_eq!(schema["properties"]["profiles"]["x-uniqueBy"], "id");
        assert_eq!(
            schema["properties"]["lightSpeedMps"]["minimum"],
            299_792_458
        );
        let mediums = schema["$defs"]["MediumConstant"]["oneOf"]
            .as_array()
            .unwrap();
        assert_eq!(mediums.len(), 6);
        for (entry, row) in mediums.iter().zip(source()["media"].as_array().unwrap()) {
            assert_eq!(entry["additionalProperties"], false);
            assert_eq!(entry["properties"]["medium"]["const"], row["medium"]);
            assert_eq!(
                entry["properties"]["groupIndexPpm"]["const"],
                row["groupIndexPpm"]
            );
            assert_eq!(
                entry["properties"]["groupIndexPpm"]["x-rejectNegativeZero"],
                true
            );
        }
        let profiles = schema["$defs"]["HardwareProfile"]["oneOf"]
            .as_array()
            .unwrap();
        assert_eq!(profiles.len(), 7);
        for profile in profiles {
            assert_eq!(profile["additionalProperties"], false);
            assert_eq!(profile["properties"]["id"]["maxLength"], 80);
            for field in ["fixedPs", "sendPs", "receivePs", "transferFixedPs"] {
                if let Some(value) = profile["properties"].get(field) {
                    assert_eq!(value["type"], "string");
                    assert_eq!(value["maxLength"], 16);
                }
            }
            match profile["properties"]["kind"]["const"].as_str().unwrap() {
                "pcie" => assert_eq!(
                    profile["x-fieldLte"],
                    json!(["codingDataBits", "codingWireBits"])
                ),
                "gpu" => {
                    assert_eq!(
                        profile["x-fieldLte"],
                        json!(["peerBytesPerSecond", "peerTotalBytesPerSecond"])
                    );
                    assert_eq!(
                        profile["properties"]["precisions"]["x-uniqueBy"],
                        "precision"
                    );
                }
                _ => assert!(profile.get("x-fieldLte").is_none()),
            }
        }
        fn check_uint_markers(value: &Value, path: &str) {
            match value {
                Value::Object(fields) => {
                    if fields.get("type").and_then(Value::as_str) == Some("integer") {
                        assert_eq!(
                            fields.get("x-rejectNegativeZero"),
                            Some(&json!(true)),
                            "{path}"
                        );
                    }
                    for (key, field) in fields {
                        check_uint_markers(field, &format!("{path}/{key}"));
                    }
                }
                Value::Array(items) => {
                    for (index, item) in items.iter().enumerate() {
                        check_uint_markers(item, &format!("{path}/{index}"));
                    }
                }
                _ => {}
            }
        }
        check_uint_markers(&schema, "");
        let ts = HardwareProfile::decl(&ts_rs::Config::default().with_large_int("number"));
        assert!(ts.contains("rateBps: number"));
        assert!(ts.contains("fixedPs: Ps"));
        assert!(!ts.contains("bigint"));
    }
}
