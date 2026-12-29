#![cfg(feature = "lab-codec")]
use cogore_content::{LabSpec, LevelSpec};
use serde::Deserialize;
use serde_json::{Value, json};
use ts_rs::TS;

fn source() -> Value {
    serde_json::from_str(include_str!(
        "../../sim/tests/fixtures/work_queue_v2/sources/s1.json"
    ))
    .unwrap()
}
fn envelope(source: &str) -> String {
    format!(r#"{{"kind":"workQueue","source":{source}}}"#)
}
#[derive(Deserialize)]
struct Selected {
    lab: LabSpec,
    tick_seconds: f64,
}
fn level(raw: &str) -> String {
    let mut level: Value = serde_json::from_str(include_str!(
        "../../../packages/content/levels/queue/queue-01.json"
    ))
    .unwrap();
    level["lab"] = json!("RAW_LAB");
    level.to_string().replace(r#""RAW_LAB""#, raw)
}
fn reject(raw: &str) {
    assert!(serde_json::from_str::<LabSpec>(raw).is_err());
    assert!(serde_json::from_slice::<LabSpec>(raw.as_bytes()).is_err());
    assert!(serde_json::from_reader::<_, LabSpec>(raw.as_bytes()).is_err());
    assert!(serde_json::from_str::<LevelSpec>(&level(raw)).is_err());
    assert!(
        serde_json::from_str::<Selected>(&format!(r#"{{"lab":{raw},"tick_seconds":0.125}}"#))
            .is_err()
    );
}
#[test]
fn raw_dispatch_keeps_v2_sources_through_level_and_selected_wrappers() {
    let expected = source();
    let raw = envelope(&expected.to_string());
    let selected: Selected =
        serde_json::from_str(&format!(r#"{{"lab":{raw},"tick_seconds":0.125}}"#)).unwrap();
    assert_eq!(selected.tick_seconds, 0.125);
    let level: LevelSpec = serde_json::from_str(&level(&raw)).unwrap();
    for lab in [
        serde_json::from_str::<LabSpec>(&raw).unwrap(),
        serde_json::from_slice(raw.as_bytes()).unwrap(),
        serde_json::from_reader(raw.as_bytes()).unwrap(),
        selected.lab,
        level.lab.unwrap(),
    ] {
        assert!(matches!(lab, LabSpec::WorkQueueV2 { .. }));
        assert_eq!(serde_json::to_value(lab).unwrap()["source"], expected);
    }
}
#[test]
fn schema_tokens_are_checked_before_dispatch_without_fallback() {
    let original = source().to_string();
    for token in [
        "2.0000000000000000001",
        "20000000000000000001e-19",
        "-0",
        "0",
        "3",
        "null",
        "true",
        "\"2\"",
    ] {
        reject(&envelope(
            &original.replace("\"schema\":2", &format!("\"schema\":{token}")),
        ));
    }
    for token in ["2e0", "20e-1", "2.0"] {
        let lab: LabSpec = serde_json::from_str(&envelope(
            &original.replace("\"schema\":2", &format!("\"schema\":{token}")),
        ))
        .unwrap();
        assert!(matches!(lab, LabSpec::WorkQueueV2 { .. }));
    }
    reject(&envelope(
        &original.replace("\"schema\":2", "\"schema\":2,\"schema\":1"),
    ));
    reject(&envelope(&original.replace("\"schema\":2", "\"schema\":1")));
    let mut missing = source();
    assert!(missing.as_object_mut().unwrap().remove("schema").is_some());
    reject(&envelope(&missing.to_string()));
}
#[test]
fn v2_source_retains_fraction_duplicate_unknown_and_array_evidence() {
    let original = source().to_string();
    for (old, new) in [
        ("\"horizonMs\":100", "\"horizonMs\":100.00000000000000001"),
        ("\"atMs\":0", "\"atMs\":-0"),
        ("\"maxAttempts\":3", "\"maxAttempts\":3,\"maxAttempts\":3"),
    ] {
        let changed = original.replace(old, new);
        assert_ne!(changed, original);
        reject(&envelope(&changed));
    }
    let mut changed = source();
    changed["policy"]["magic"] = json!(true);
    reject(&envelope(&changed.to_string()));
    reject(&format!(
        r#"{{"kind":"workQueue","source":{original},"seed":0}}"#
    ));
    reject(&format!(
        r#"{{"kind":"workQueue","source":{original},"source":{original}}}"#
    ));
    reject(&format!(
        r#"{{"kind":"workQueue","source":{} {original}}}"#,
        " ".repeat(2 * 1024 * 1024)
    ));
    changed = source();
    let mut deep = json!(0);
    for _ in 0..33 {
        deep = json!([deep]);
    }
    changed["extra"] = deep;
    reject(&envelope(&changed.to_string()));
}
#[test]
fn unique_job_and_operation_arrays_accept_the_limit_and_reject_one_more() {
    let mut changed = source();
    let jobs: Vec<_> = std::iter::once("race".to_owned())
        .chain((1..256).map(|index| format!("job-{index}")))
        .collect();
    changed["jobs"] = json!(jobs);
    changed["expected"]["completed"] = changed["jobs"].clone();
    assert!(serde_json::from_str::<LabSpec>(&envelope(&changed.to_string())).is_ok());
    // Keep the expected set valid at its own limit. Only the job list grows.
    changed["jobs"]
        .as_array_mut()
        .unwrap()
        .push(json!("job-256"));
    reject(&envelope(&changed.to_string()));

    changed = source();
    changed["operations"] = json!(
        (0..4096)
            .map(|index| json!({
                "id": format!("op-{index}"), "atMs": 0,
                "action": {"kind": "enqueue", "jobId": "race"}
            }))
            .collect::<Vec<_>>()
    );
    assert!(serde_json::from_str::<LabSpec>(&envelope(&changed.to_string())).is_ok());
    changed["operations"].as_array_mut().unwrap().push(json!({
        "id": "op-4096", "atMs": 0,
        "action": {"kind": "enqueue", "jobId": "race"}
    }));
    reject(&envelope(&changed.to_string()));
}
fn padded_object(raw: &str, bytes: usize) -> String {
    assert!(raw.ends_with('}') && raw.len() <= bytes);
    format!(
        "{}{}{}",
        &raw[..raw.len() - 1],
        " ".repeat(bytes - raw.len()),
        "}"
    )
}
#[test]
fn source_and_envelope_byte_limits_have_distinct_exact_edges() {
    const SOURCE_BYTES: usize = 2 * 1024 * 1024;
    const ENVELOPE_BYTES: usize = SOURCE_BYTES + 128;
    let raw = source().to_string();
    let at_limit = padded_object(&raw, SOURCE_BYTES);
    assert_eq!(at_limit.len(), SOURCE_BYTES);
    assert!(serde_json::from_str::<LabSpec>(&envelope(&at_limit)).is_ok());
    let over_limit = padded_object(&raw, SOURCE_BYTES + 1);
    let oversized_source = envelope(&over_limit);
    assert!(oversized_source.len() <= ENVELOPE_BYTES);
    assert!(
        serde_json::from_str::<LabSpec>(&oversized_source)
            .unwrap_err()
            .to_string()
            .contains("JSON input exceeds 2 MiB")
    );
    reject(&oversized_source);

    // Source whitespace belongs to the source limit. Extra envelope whitespace
    // can use only the remaining 128-byte allowance.
    let envelope_at_limit = padded_object(&envelope(&at_limit), ENVELOPE_BYTES);
    assert_eq!(envelope_at_limit.len(), ENVELOPE_BYTES);
    assert!(serde_json::from_str::<LabSpec>(&envelope_at_limit).is_ok());
    let envelope_over_limit = padded_object(&envelope(&at_limit), ENVELOPE_BYTES + 1);
    assert!(
        serde_json::from_str::<LabSpec>(&envelope_over_limit)
            .unwrap_err()
            .to_string()
            .contains("Queue lab envelope exceeds")
    );
    reject(&envelope_over_limit);
}
#[derive(Deserialize)]
#[serde(tag = "type")]
#[allow(dead_code)]
enum Buffered {
    Snapshot { lab: LabSpec },
}
#[test]
fn buffered_v2_and_forged_raw_value_maps_cannot_recover_lost_tokens() {
    let raw = envelope(&source().to_string());
    assert!(
        serde_json::from_str::<Buffered>(&format!(r#"{{"type":"Snapshot","lab":{raw}}}"#)).is_err()
    );
    let forged = json!({"type":"Snapshot","lab":{"$serde_json::private::RawValue":raw}});
    assert!(serde_json::from_str::<Buffered>(&forged.to_string()).is_err());
    // A pre-parsed Value has already lost duplicate/numeric token evidence.
    // This round-trip proves valid legacy callers only, not an untrusted boundary.
    let value = json!({"kind":"tx","isolation":"read_committed","rows":{"x":1},"transactions":[],"schedule":[]});
    let legacy: LabSpec = serde_json::from_value(value.clone()).unwrap();
    assert_eq!(serde_json::to_value(legacy).unwrap(), value);
}
#[test]
fn generated_lab_union_has_disjoint_source_schema_types() {
    let text = LabSpec::decl(&ts_rs::Config::default());
    assert!(text.contains("WorkQueueSpec & { schema: 1 }"), "{text}");
    assert!(text.contains("WorkQueueSpecV2 & { schema: 2 }"), "{text}");
    let schema = serde_json::to_value(schemars::schema_for!(LabSpec)).unwrap();
    let branches = schema["oneOf"].as_array().unwrap();
    let queues: Vec<_> = branches
        .iter()
        .filter(|branch| branch["properties"]["kind"]["const"] == "workQueue")
        .collect();
    assert_eq!(queues.len(), 2);
    let first = &queues[0]["properties"]["source"]["$ref"];
    let second = &queues[1]["properties"]["source"]["$ref"];
    assert_ne!(first, second);
    assert_eq!(
        schema["$defs"]["WorkQueueSpec"]["properties"]["schema"]["minimum"].as_f64(),
        Some(1.0)
    );
    assert_eq!(
        schema["$defs"]["WorkQueueSpecV2"]["properties"]["schema"]["minimum"].as_f64(),
        Some(2.0)
    );
    assert_eq!(
        schema["$defs"]["WorkQueueSpec"]["properties"]["schema"]["maximum"].as_f64(),
        Some(1.0)
    );
    assert_eq!(
        schema["$defs"]["WorkQueueSpecV2"]["properties"]["schema"]["maximum"].as_f64(),
        Some(2.0)
    );
}
