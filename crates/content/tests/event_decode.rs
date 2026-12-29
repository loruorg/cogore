use cogore_content::{DeployKind, Event, Properties};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

include!("support/event_derive_oracle.rs");

fn kind(event: &Event) -> &'static str {
    match event {
        Event::Delete { .. } => "delete",
        Event::DataLoss { .. } => "data_loss",
        Event::Fail { .. } => "fail",
        Event::Recover { .. } => "recover",
        Event::Slow { .. } => "slow",
        Event::Partition { .. } => "partition",
        Event::Cut { .. } => "cut",
        Event::Heal { .. } => "heal",
        Event::LinkLatency { .. } => "link_latency",
        Event::Loss { .. } => "loss",
        Event::Spike { .. } => "spike",
        Event::HotKey { .. } => "hot_key",
        Event::GcPause { .. } => "gc_pause",
        Event::NoisyNeighbor { .. } => "noisy_neighbor",
        Event::ClockSkew { .. } => "clock_skew",
        Event::Deploy { .. } => "deploy",
        Event::RegionOutage { .. } => "region_outage",
        Event::PriceChange { .. } => "price_change",
        Event::ConfigChange { .. } => "config_change",
        Event::Corrupt { .. } => "corrupt",
        Event::Compromise { .. } => "compromise",
    }
}
fn compare(raw: &str) {
    let old = serde_json::from_str::<DerivedEvent>(raw);
    let new = serde_json::from_str::<Event>(raw);
    assert_eq!(
        old.is_ok(),
        new.is_ok(),
        "acceptance differs: {raw}; old={old:?}; new={new:?}"
    );
    if let (Ok(old), Ok(new)) = (old, new) {
        assert_eq!(
            serde_json::to_vec(&old).unwrap(),
            serde_json::to_vec(&new).unwrap(),
            "value differs: {raw}"
        );
        assert!(!kind(&new).is_empty());
    }
    if let Ok(value) = serde_json::from_str::<Value>(raw) {
        let old = serde_json::from_value::<DerivedEvent>(value.clone());
        let new = serde_json::from_value::<Event>(value);
        assert_eq!(old.is_ok(), new.is_ok(), "Value acceptance differs: {raw}");
        if let (Ok(old), Ok(new)) = (old, new) {
            assert_eq!(
                serde_json::to_vec(&old).unwrap(),
                serde_json::to_vec(&new).unwrap()
            );
        }
    }
}
fn cases() -> Vec<Value> {
    vec![
        json!({"kind":"delete","at":1,"part":"p","class":"read","fraction":0.5}),
        json!({"kind":"data_loss","at":1,"part":"p"}),
        json!({"kind":"fail","at":1,"part":"p","zone":null,"duration":2}),
        json!({"kind":"recover","at":1,"part":"p","zone":null}),
        json!({"kind":"slow","at":1,"part":"p","factor":2,"duration":3}),
        json!({"kind":"partition","at":1,"a":"a","b":"b","duration":3}),
        json!({"kind":"cut","at":1,"connection":"link","duration":3}),
        json!({"kind":"heal","at":1,"connection":"link"}),
        json!({"kind":"link_latency","at":1,"connection":"link","ms":0.000001,"duration":3}),
        json!({"kind":"loss","at":1,"connection":"link","p":0.5,"duration":3}),
        json!({"kind":"spike","at":1,"class":"read","factor":2,"duration":3}),
        json!({"kind":"hot_key","at":1,"class":"read","share":0.5,"duration":3}),
        json!({"kind":"gc_pause","at":1,"part":"p","ms":2}),
        json!({"kind":"noisy_neighbor","at":1,"host":"h","factor":2,"duration":3}),
        json!({"kind":"clock_skew","at":1,"part":"p","ms":-5}),
        json!({"kind":"deploy","at":1,"part":"p","mode":"rolling","error_rate":0.5}),
        json!({"kind":"region_outage","at":1,"region":"us-east","duration":3}),
        json!({"kind":"price_change","at":1,"item":"cpu","factor":2}),
        json!({"kind":"config_change","at":1,"part":"p","props":{"key":true,"number":-0.0,"strings":["a","b"]}}),
        json!({"kind":"corrupt","at":1,"part":"p","share":0.02}),
        json!({"kind":"compromise","at":1,"part":"p","rate":50}),
    ]
}
fn object(entries: &[(String, Value)]) -> String {
    format!(
        "{{{}}}",
        entries
            .iter()
            .map(|(name, value)| format!("{}:{}", serde_json::to_string(name).unwrap(), value))
            .collect::<Vec<_>>()
            .join(",")
    )
}
fn permute(entries: &mut [(String, Value)], offset: usize) {
    if offset == entries.len() {
        compare(&object(entries));
        return;
    }
    for next in offset..entries.len() {
        entries.swap(offset, next);
        permute(entries, offset + 1);
        entries.swap(offset, next);
    }
}
#[test]
fn all_event_variants_keep_every_field_order_and_typed_value() {
    for value in cases() {
        let raw = value.to_string();
        assert!(
            serde_json::from_str::<DerivedEvent>(&raw).is_ok(),
            "invalid positive fixture: {raw}"
        );
        let mut entries: Vec<_> = value
            .as_object()
            .unwrap()
            .iter()
            .map(|(k, v)| (k.clone(), v.clone()))
            .collect();
        permute(&mut entries, 0);
    }
}
#[test]
fn fields_keep_absent_null_duplicate_unknown_and_wrong_type_rules() {
    let wrong = [
        Value::Null,
        json!(true),
        json!(false),
        json!(0),
        json!(1.5),
        json!([]),
        json!({}),
        json!([1]),
        json!("text"),
    ];
    let known: Vec<_> = cases()
        .iter()
        .flat_map(|c| c.as_object().unwrap().keys().cloned())
        .collect();
    for value in cases() {
        let entries: Vec<_> = value
            .as_object()
            .unwrap()
            .iter()
            .map(|(k, v)| (k.clone(), v.clone()))
            .collect();
        for index in 0..entries.len() {
            let mut missing = entries.clone();
            missing.remove(index);
            compare(&object(&missing));
            for replacement in &wrong {
                let mut bad = entries.clone();
                bad[index].1 = replacement.clone();
                compare(&object(&bad));
            }
            let mut duplicate = entries.clone();
            duplicate.push(entries[index].clone());
            compare(&object(&duplicate));
        }
        for name in known.iter().chain(["unknown".to_string()].iter()) {
            if entries.iter().any(|(key, _)| key == name) {
                continue;
            }
            let mut extra = entries.clone();
            extra.push((name.clone(), Value::Null));
            compare(&object(&extra));
        }
        let mut unknown = entries.clone();
        unknown.iter_mut().find(|(key, _)| key == "kind").unwrap().1 = json!("unknown");
        compare(&object(&unknown));
        let raw = object(&entries);
        compare(&raw.replacen("\"at\"", "\"\\u0061t\"", 1));
        compare(&format!("{},\"\\u0061t\":1}}", &raw[..raw.len() - 1]));
    }
}
#[test]
fn numeric_tokens_properties_and_top_level_shapes_keep_prior_domain() {
    for token in [
        "-0",
        "-0.0",
        "1e-300",
        "1e308",
        "1e309",
        "9007199254740993",
        "18446744073709551615",
        "-9223372036854775809",
        "0.0000000000000000001",
    ] {
        compare(&format!(
            "{{\"kind\":\"link_latency\",\"at\":{token},\"connection\":\"x\",\"ms\":{token},\"duration\":{token}}}"
        ));
    }
    for props in [
        r#"{"region":"unknown"}"#,
        r#"{"x":null}"#,
        r#"{"x":[true]}"#,
        r#"{"x":{}}"#,
        r#"{"x":[]}"#,
        r#"{"x":"a","x":"b"}"#,
    ] {
        compare(&format!(
            "{{\"kind\":\"config_change\",\"at\":0,\"part\":\"p\",\"props\":{props}}}"
        ));
    }
    for raw in [
        "null",
        "true",
        "0",
        "[]",
        "[\"fail\",0]",
        "{}",
        r#"{"kind":null}"#,
        r#"{"kind":42}"#,
    ] {
        compare(raw);
    }
}

#[test]
fn legacy_positional_events_keep_defaults_types_and_complete_length() {
    for value in cases() {
        let names: &[&str] = match value["kind"].as_str().unwrap() {
            "delete" => &["at", "part", "class", "fraction"],
            "data_loss" => &["at", "part"],
            "fail" => &["at", "part", "zone", "duration"],
            "recover" => &["at", "part", "zone"],
            "slow" => &["at", "part", "factor", "duration"],
            "partition" => &["at", "a", "b", "duration"],
            "cut" => &["at", "connection", "duration"],
            "heal" => &["at", "connection"],
            "link_latency" => &["at", "connection", "ms", "duration"],
            "loss" => &["at", "connection", "p", "duration"],
            "spike" => &["at", "class", "factor", "duration"],
            "hot_key" => &["at", "class", "share", "duration"],
            "gc_pause" => &["at", "part", "ms"],
            "noisy_neighbor" => &["at", "host", "factor", "duration"],
            "clock_skew" => &["at", "part", "ms"],
            "deploy" => &["at", "part", "mode", "error_rate"],
            "region_outage" => &["at", "region", "duration"],
            "price_change" => &["at", "item", "factor"],
            "config_change" => &["at", "part", "props"],
            "corrupt" => &["at", "part", "share"],
            "compromise" => &["at", "part", "rate"],
            _ => unreachable!(),
        };
        let mut sequence = vec![value["kind"].clone()];
        sequence.extend(names.iter().map(|name| value[*name].clone()));
        let raw = serde_json::to_string(&sequence).unwrap();
        assert!(
            serde_json::from_str::<DerivedEvent>(&raw).is_ok(),
            "invalid sequence fixture: {raw}"
        );
        compare(&raw);
        for end in 0..sequence.len() {
            compare(&serde_json::to_string(&sequence[..end]).unwrap());
        }
        for index in 0..sequence.len() {
            for replacement in [
                Value::Null,
                json!(true),
                json!(0),
                json!([]),
                json!({}),
                json!("text"),
            ] {
                let mut changed = sequence.clone();
                changed[index] = replacement;
                compare(&serde_json::to_string(&changed).unwrap());
            }
        }
        sequence.push(Value::Null);
        compare(&serde_json::to_string(&sequence).unwrap());
    }
}
