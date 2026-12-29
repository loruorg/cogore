#![cfg(feature = "lab-codec")]

use cogore_content::{LabSpec, LevelSpec, path::MAX_PATH_INPUT_BYTES};
use serde::Deserialize;
use serde_json::{Value, json};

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

fn corpus() -> Corpus {
    serde_json::from_str(include_str!(
        "../../../packages/schema/fixtures/path-json.json"
    ))
    .unwrap()
}

fn source() -> String {
    corpus()
        .cases
        .into_iter()
        .find(|case| case.target == "spec" && case.valid)
        .unwrap()
        .raw
}

fn envelope(source: &str) -> String {
    format!(r#"{{"kind":"path","source":{source}}}"#)
}

fn level(lab: &str) -> String {
    let mut value: Value = serde_json::from_str(include_str!(
        "../../../packages/content/levels/queue/queue-01.json"
    ))
    .unwrap();
    value["lab"] = json!("RAW_PATH_LAB");
    value["time"]["tickSeconds"] = json!(0.125);
    value.to_string().replace(r#""RAW_PATH_LAB""#, lab)
}

#[test]
fn all_path_source_tokens_keep_their_result_inside_the_lab_and_level() {
    for case in corpus()
        .cases
        .into_iter()
        .filter(|case| case.target == "spec")
    {
        let raw = envelope(&case.raw);
        let direct = serde_json::from_str::<LabSpec>(&raw);
        let bytes = serde_json::from_slice::<LabSpec>(raw.as_bytes());
        let reader = serde_json::from_reader::<_, LabSpec>(raw.as_bytes());
        let mounted = serde_json::from_str::<LevelSpec>(&level(&raw));
        assert_eq!(mounted.is_ok(), case.valid, "{}: {mounted:?}", case.name);
        if let Ok(level) = &mounted {
            assert_eq!(level.time.tick_seconds, 0.125);
        }
        let mounted = mounted.map(|level| level.lab.unwrap());
        for result in [direct, bytes, reader, mounted] {
            assert_eq!(result.is_ok(), case.valid, "{}: {result:?}", case.name);
            if let Ok(lab) = result {
                let LabSpec::Path { source } = lab else {
                    panic!("Path source required");
                };
                assert_eq!(
                    serde_json::to_value(source).unwrap(),
                    *case.expected.as_ref().unwrap(),
                    "{}",
                    case.name
                );
            }
        }
    }
}

#[test]
fn path_envelope_is_closed_and_requires_unique_fields_in_either_order() {
    let source = source();
    let reversed = format!(r#"{{"source":{source},"kind":"path"}}"#);
    assert!(matches!(
        serde_json::from_str::<LabSpec>(&reversed),
        Ok(LabSpec::Path { .. })
    ));
    for raw in [
        format!(r#"{{"kind":"path","source":{source},"source":{source}}}"#),
        format!(r#"{{"kind":"path","source":{source},"so\u0075rce":{source}}}"#),
        format!(r#"{{"kind":"path","kind":"path","source":{source}}}"#),
        format!(r#"{{"kind":"path","source":{source},"selection":{{}}}}"#),
        format!(r#"{{"kind":"path","source":{source},"par":{{}}}}"#),
        format!(r#"{{"kind":"path-v1","source":{source}}}"#),
        format!(r#"{{"source":{source}}}"#),
        r#"{"kind":"path"}"#.into(),
        r#"{"kind":"path","source":null}"#.into(),
        r#"{"kind":"path","source":[]}"#.into(),
    ] {
        assert!(serde_json::from_str::<LabSpec>(&raw).is_err());
        assert!(serde_json::from_str::<LevelSpec>(&level(&raw)).is_err());
    }
}

fn pad_record(raw: &str, length: usize) -> String {
    format!(
        "{}{}{}",
        &raw[..raw.len() - 1],
        " ".repeat(length - raw.len()),
        "}"
    )
}

#[test]
fn path_source_and_envelope_keep_separate_exact_byte_limits() {
    let raw = source();
    let exact = pad_record(&raw, MAX_PATH_INPUT_BYTES);
    assert!(serde_json::from_str::<LabSpec>(&envelope(&exact)).is_ok());
    let over = pad_record(&raw, MAX_PATH_INPUT_BYTES + 1);
    assert!(
        serde_json::from_str::<LabSpec>(&envelope(&over))
            .unwrap_err()
            .to_string()
            .contains("JSON input exceeds 2 MiB")
    );
    let exact = pad_record(&envelope(&raw), MAX_PATH_INPUT_BYTES + 128);
    assert!(serde_json::from_str::<LabSpec>(&exact).is_ok());
    let over = pad_record(&exact, MAX_PATH_INPUT_BYTES + 129);
    assert!(
        serde_json::from_str::<LabSpec>(&over)
            .unwrap_err()
            .to_string()
            .contains("envelope exceeds")
    );
}

#[derive(Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
enum Buffered {
    Snapshot { lab: LabSpec },
}

#[test]
fn token_losing_outer_buffers_cannot_decode_path_sources() {
    let raw = format!(r#"{{"type":"snapshot","lab":{}}}"#, envelope(&source()));
    assert!(serde_json::from_str::<Buffered>(&raw).is_err());
    // Existing buffered legacy records keep their former decoding path.
    let old = r#"{"type":"snapshot","lab":{"kind":"clock","mode":"version_vector","nodes":[],"writes":[]}}"#;
    let Buffered::Snapshot { lab } = serde_json::from_str::<Buffered>(old).unwrap();
    assert!(matches!(lab, LabSpec::Clock { .. }));
}

#[test]
fn path_serialization_and_schema_use_the_closed_lab_envelope() {
    let raw = envelope(&source());
    let parsed: LabSpec = serde_json::from_str(&raw).unwrap();
    cogore_content::validate::validate_lab(&parsed).unwrap();
    assert_eq!(
        serde_json::to_value(&parsed).unwrap(),
        serde_json::from_str::<Value>(&raw).unwrap()
    );
    let schema = serde_json::to_value(schemars::schema_for!(LabSpec)).unwrap();
    let path = schema["oneOf"]
        .as_array()
        .unwrap()
        .iter()
        .find(|variant| variant["properties"]["kind"]["const"] == "path")
        .unwrap();
    assert_eq!(path["additionalProperties"], false);
    assert_eq!(path["properties"]["source"]["$ref"], "#/$defs/PathSpec");
}
