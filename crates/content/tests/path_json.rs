#![cfg(feature = "lab-codec")]
use cogore_content::path::*;
use serde::Deserialize;
use serde_json::Value;

#[derive(Deserialize)]
struct Corpus {
    cases: Vec<Case>,
}
#[derive(Deserialize)]
struct Case {
    name: String,
    target: String,
    raw: String,
    valid: bool,
    expected: Option<Value>,
}

#[test]
fn lazy_integer_records_keep_the_raw_guard_and_their_own_closed_type() {
    #[derive(Debug, Deserialize, PartialEq)]
    #[serde(deny_unknown_fields)]
    struct Record {
        count: u64,
        label: String,
    }
    let input = br#"{"count":30e-1,"label":"3.5"}"#;
    assert_eq!(
        decode_path_integer_json::<Record>(input).unwrap(),
        Record {
            count: 3,
            label: "3.5".into()
        }
    );
    for raw in [
        r#"{"count":3,"\u0063ount":4,"label":"x"}"#,
        r#"{"count":3.00000000000000001,"label":"x"}"#,
        r#"{"count":1e-9999,"label":"x"}"#,
        r#"{"count":9007199254740992,"label":"x"}"#,
        r#"{"count":-0,"label":"x"}"#,
        r#"{"count":3,"label":null}"#,
        r#"{"count":3,"label":"x","extra":true}"#,
    ] {
        assert!(
            decode_path_integer_json::<Record>(raw.as_bytes()).is_err(),
            "{raw}"
        );
    }
}

#[test]
fn shared_raw_corpus_matches_typed_shapes_without_losing_duplicate_keys() {
    let corpus: Corpus = serde_json::from_str(include_str!(
        "../../../packages/schema/fixtures/path-json.json"
    ))
    .unwrap();
    for case in corpus.cases {
        let result = if case.target == "spec" {
            PathSpec::parse_json(case.raw.as_bytes()).map(|v| serde_json::to_value(v).unwrap())
        } else {
            PathSelection::parse_json(case.raw.as_bytes()).map(|v| serde_json::to_value(v).unwrap())
        };
        assert_eq!(result.is_ok(), case.valid, "{}: {result:?}", case.name);
        if let Ok(value) = result {
            assert_eq!(value, case.expected.unwrap(), "{}", case.name);
        }
    }
}

#[test]
fn exact_encoded_limit_passes_and_one_more_byte_rejects_before_syntax() {
    let mut raw = br#"{"controls":[]}"#.to_vec();
    raw.resize(MAX_PATH_INPUT_BYTES, b' ');
    PathSelection::parse_json(&raw).unwrap();
    raw.push(b' ');
    assert!(
        PathSelection::parse_json(&raw)
            .unwrap_err()
            .message
            .contains("2 MiB")
    );
    raw[0] = b'!';
    assert!(
        PathSelection::parse_json(&raw)
            .unwrap_err()
            .message
            .contains("2 MiB")
    );
    let input = format!("{{\"extra\":\"{}\"}}", "é".repeat(MAX_PATH_INPUT_BYTES / 2));
    assert!(
        PathSpec::parse_json(input.as_bytes())
            .unwrap_err()
            .message
            .contains("2 MiB")
    );
}

#[test]
fn depth_and_field_limits_reject_before_typed_shape_allocation() {
    for depth in [MAX_PATH_JSON_DEPTH, MAX_PATH_JSON_DEPTH + 1] {
        let input = format!("{}0{}", "[".repeat(depth), "]".repeat(depth));
        let error = PathSelection::parse_json(input.as_bytes()).unwrap_err();
        assert_eq!(
            error.message.contains("nesting"),
            depth > MAX_PATH_JSON_DEPTH
        );
    }
    for count in [MAX_PATH_OBJECT_FIELDS, MAX_PATH_OBJECT_FIELDS + 1] {
        let fields: Vec<_> = (0..count).map(|i| format!("\"k{i}\":0")).collect();
        let input = format!("{{{}}}", fields.join(","));
        let error = PathSelection::parse_json(input.as_bytes()).unwrap_err();
        assert_eq!(
            error.message.contains("fields exceed"),
            count > MAX_PATH_OBJECT_FIELDS
        );
    }
    for count in [MAX_PATH_ARRAY_ITEMS, MAX_PATH_ARRAY_ITEMS + 1] {
        let input = format!("[{}]", vec!["0"; count].join(","));
        let error = PathSelection::parse_json(input.as_bytes()).unwrap_err();
        assert_eq!(
            error.message.contains("array items"),
            count > MAX_PATH_ARRAY_ITEMS
        );
    }
}

#[test]
fn malformed_utf8_and_escaped_surrogates_reject_without_replacement() {
    for bytes in [
        &b"{\"controls\":[],\"bad\":\"\xff\"}"[..],
        &b"{\"controls\":[],\"\xed\xa0\x80\":0}"[..],
        &br#"{"controls":[],"bad":"\ud800"}"#[..],
        &br#"{"controls":[],"bad":"\udc00"}"#[..],
    ] {
        assert!(PathSelection::parse_json(bytes).is_err());
    }
}

#[test]
fn escaped_equivalent_keys_reject_and_object_scope_does_not_leak() {
    let escaped = br#"{"controls":[],"\u0063ontrols":[]}"#;
    assert!(
        PathSelection::parse_json(escaped)
            .unwrap_err()
            .message
            .contains("repeated")
    );
    let raw = br#"{"controls":[{"kind":"distance","controlId":"a","valueUm":0},{"kind":"distance","controlId":"b","valueUm":1}]}"#;
    let parsed = PathSelection::parse_json(raw).unwrap();
    assert_eq!(serde_json::to_vec(&parsed).unwrap(), raw);
}
