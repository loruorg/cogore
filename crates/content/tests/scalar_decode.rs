use cogore_content::{Auto, AutoOrNumber, Par, ParBound, PropertyValue};
use serde::{Deserialize, Serialize, de::DeserializeOwned};
use serde_json::Value;

// These are the prior derived decoders. Their order and field types are fixed.
#[derive(Serialize, Deserialize)]
#[serde(untagged)]
enum DerivedProperty {
    Bool(bool),
    Number(f64),
    Text(String),
    TextList(Vec<String>),
}
#[derive(Serialize, Deserialize)]
#[serde(untagged)]
enum DerivedAuto {
    Auto(Auto),
    Number(f64),
}
#[derive(Serialize, Deserialize)]
#[serde(untagged)]
enum DerivedPar {
    Number(f64),
    Par(Par),
}
fn compare<Old: Serialize + DeserializeOwned, New: Serialize + DeserializeOwned>(raw: &str) {
    let old = serde_json::from_str::<Old>(raw);
    let new = serde_json::from_str::<New>(raw);
    assert_eq!(
        old.is_ok(),
        new.is_ok(),
        "string acceptance differs for {raw}"
    );
    if let (Ok(old), Ok(new)) = (old, new) {
        assert_eq!(
            serde_json::to_vec(&old).unwrap(),
            serde_json::to_vec(&new).unwrap(),
            "value bytes differ for {raw}"
        );
    }
    if let Ok(value) = serde_json::from_str::<Value>(raw) {
        let old = serde_json::from_value::<Old>(value.clone());
        let new = serde_json::from_value::<New>(value);
        assert_eq!(
            old.is_ok(),
            new.is_ok(),
            "Value acceptance differs for {raw}"
        );
        if let (Ok(old), Ok(new)) = (old, new) {
            assert_eq!(
                serde_json::to_vec(&old).unwrap(),
                serde_json::to_vec(&new).unwrap()
            );
        }
    }
}
fn all(raw: &str) {
    compare::<DerivedProperty, PropertyValue>(raw);
    compare::<DerivedAuto, AutoOrNumber>(raw);
    compare::<DerivedPar, ParBound>(raw);
}
#[test]
fn scalar_shapes_keep_the_derived_acceptance_and_exact_values() {
    for raw in [
        "null",
        "true",
        "false",
        "0",
        "-0",
        "-0.0",
        "1.0",
        "1.5",
        "-42",
        r#""""#,
        r#""auto""#,
        r#""par""#,
        r#""unknown""#,
        r#""AUTO""#,
        r#""\u0061uto""#,
        r#""a\n\u0000🧪""#,
        "[]",
        r#"["a","b"]"#,
        "[0]",
        "[true]",
        "[null]",
        r#"["a",0]"#,
        "[[]]",
        "[{}]",
        "{}",
        r#"{"auto":null}"#,
        r#"{"par":null}"#,
        r#"{"unknown":null}"#,
        r#"{"auto":false}"#,
        r#"{"par":0}"#,
        r#"{"auto":{}}"#,
        r#"{"auto":null,"extra":null}"#,
        r#"{"par":null,"extra":null}"#,
        r#"{"auto":null,"auto":null}"#,
        r#"{"par":null,"par":null}"#,
        r#"{"\u0061uto":null}"#,
        r#"{"auto":null,"\u0061uto":null}"#,
        r#"["auto"]"#,
        r#"["par",null]"#,
    ] {
        all(raw);
    }
}
#[test]
fn scalar_numeric_boundaries_keep_f64_conversion_and_rejection() {
    for raw in [
        "9007199254740991",
        "9007199254740992",
        "9007199254740993",
        "9223372036854775807",
        "9223372036854775808",
        "18446744073709551615",
        "18446744073709551616",
        "-9223372036854775808",
        "-9223372036854775809",
        "1e308",
        "1e309",
        "-1e309",
        "1e-324",
        "5e-324",
        "-5e-324",
        "0.00000000000000000001",
        "1.7976931348623157e308",
        "NaN",
        "Infinity",
        "01",
    ] {
        all(raw);
    }
    for exponent in -320..=308 {
        all(&format!("1.2345678901234567e{exponent}"));
        all(&format!("-9.876543210987654e{exponent}"));
    }
}
#[test]
fn scalar_values_preserve_the_public_variant_domains() {
    for value in [
        PropertyValue::Bool(true),
        PropertyValue::Number(-0.0),
        PropertyValue::Text("auto".into()),
        PropertyValue::TextList(vec!["par".into()]),
    ] {
        let raw = serde_json::to_string(&value).unwrap();
        compare::<DerivedProperty, PropertyValue>(&raw);
    }
    for value in [AutoOrNumber::Auto(Auto::Auto), AutoOrNumber::Number(-0.0)] {
        compare::<DerivedAuto, AutoOrNumber>(&serde_json::to_string(&value).unwrap());
    }
    for value in [ParBound::Par(Par::Par), ParBound::Number(-0.0)] {
        compare::<DerivedPar, ParBound>(&serde_json::to_string(&value).unwrap());
    }
}
