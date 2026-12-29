use cogore_content::PlayerAnswer;
use serde::{Deserialize, Serialize};
use serde_json::Value;
// Exact prior decoder, retained as an independent acceptance oracle.
#[derive(Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "lowercase", deny_unknown_fields)]
enum DerivedAnswer {
    Estimate { value: f64, unit: String },
    Order { steps: Vec<String> },
    Choose { option: String },
}
fn compare(raw: &str) {
    let a = serde_json::from_str::<DerivedAnswer>(raw);
    let b = serde_json::from_str::<PlayerAnswer>(raw);
    assert_eq!(a.is_ok(), b.is_ok(), "string acceptance: {raw}");
    if let (Ok(a), Ok(b)) = (a, b) {
        assert_eq!(
            serde_json::to_vec(&a).unwrap(),
            serde_json::to_vec(&b).unwrap(),
            "string bytes: {raw}"
        );
    }
    if let Ok(value) = serde_json::from_str::<Value>(raw) {
        let a = serde_json::from_value::<DerivedAnswer>(value.clone());
        let b = serde_json::from_value::<PlayerAnswer>(value);
        assert_eq!(a.is_ok(), b.is_ok(), "Value acceptance: {raw}");
        if let (Ok(a), Ok(b)) = (a, b) {
            assert_eq!(
                serde_json::to_vec(&a).unwrap(),
                serde_json::to_vec(&b).unwrap(),
                "Value bytes: {raw}"
            );
        }
    }
}
fn permutations(fields: &[String], prefix: Vec<String>) {
    if fields.is_empty() {
        compare(&format!("{{{}}}", prefix.join(",")));
        return;
    }
    for i in 0..fields.len() {
        let mut rest = fields.to_vec();
        let mut prefix = prefix.clone();
        prefix.push(rest.remove(i));
        permutations(&rest, prefix);
    }
}
#[test]
fn answer_variants_orders_missing_duplicates_and_wrong_fields_match() {
    let cases = [
        r#"{"type":"estimate","value":1.5,"unit":"ms"}"#,
        r#"{"type":"order","steps":["b","a"]}"#,
        r#"{"type":"choose","option":"a"}"#,
    ];
    for raw in cases {
        let object = serde_json::from_str::<Value>(raw)
            .unwrap()
            .as_object()
            .unwrap()
            .clone();
        let fields = object
            .iter()
            .map(|(k, v)| format!("{}:{v}", serde_json::to_string(k).unwrap()))
            .collect::<Vec<_>>();
        permutations(&fields, vec![]);
        for (k, v) in &object {
            let mut missing = object.clone();
            missing.remove(k);
            compare(&serde_json::to_string(&missing).unwrap());
            compare(&format!(
                "{},{}:{v}}}",
                &raw[..raw.len() - 1],
                serde_json::to_string(k).unwrap()
            ));
            for wrong in [
                Value::Null,
                Value::Bool(false),
                serde_json::json!(4),
                serde_json::json!({}),
                serde_json::json!([]),
            ] {
                let mut altered = object.clone();
                altered.insert(k.clone(), wrong);
                compare(&serde_json::to_string(&altered).unwrap());
            }
        }
        for (k, v) in [
            ("extra", "null"),
            ("value", "2"),
            ("unit", r#""s""#),
            ("steps", "[]"),
            ("option", r#""x""#),
        ] {
            compare(&format!("{},\"{k}\":{v}}}", &raw[..raw.len() - 1]));
        }
    }
    for raw in [
        r#"{"type":"choose","\u0074ype":"choose","option":"a"}"#,
        r#"{"type":"Choose","option":"a"}"#,
        "null",
        "[]",
        "{}",
        "true",
        "0",
        r#""estimate""#,
    ] {
        compare(raw);
    }
}
#[test]
fn answer_sequences_and_number_bounds_match() {
    for raw in [
        r#"["estimate",1,"ms"]"#,
        r#"["order",["a","b"]]"#,
        r#"["choose","x"]"#,
        r#"["estimate"]"#,
        r#"["estimate",1]"#,
        r#"["estimate",1,"ms",null]"#,
        r#"["order"]"#,
        r#"["choose"]"#,
        r#"["order",[] ,null]"#,
        r#"["choose","a",null]"#,
        r#"["choose",null]"#,
        r#"["order",[null]]"#,
    ] {
        compare(raw);
    }
    for n in [
        "-0",
        "-0.0",
        "1",
        "1.5",
        "9007199254740991",
        "9007199254740993",
        "18446744073709551615",
        "18446744073709551616",
        "-9223372036854775809",
        "1e308",
        "1e309",
        "5e-324",
    ] {
        compare(&format!(
            "{{\"type\":\"estimate\",\"value\":{n},\"unit\":\"ms\"}}"
        ));
        compare(&format!("[\"estimate\",{n},\"ms\"]"));
    }
    // New variants must extend the oracle table.
    fn variant(a: &PlayerAnswer) -> usize {
        match a {
            PlayerAnswer::Estimate { .. } => 0,
            PlayerAnswer::Order { .. } => 1,
            PlayerAnswer::Choose { .. } => 2,
        }
    }
    assert_eq!(variant(&PlayerAnswer::Choose { option: "a".into() }), 2);
}
