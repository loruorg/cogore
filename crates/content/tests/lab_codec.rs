#![cfg(feature = "lab-codec")]

use cogore_content::{LabSpec, LevelSpec};
use serde::Deserialize;
use serde_json::{Value, json};

fn source() -> Value {
    let corpus: Value = serde_json::from_str(include_str!(
        "../../../packages/schema/fixtures/work-queue-json.json"
    ))
    .unwrap();
    corpus["spec"].clone()
}

fn envelope(source: &str) -> String {
    format!(r#"{{"kind":"workQueue","source":{source}}}"#)
}

fn level(lab: &str) -> String {
    let mut level: Value = serde_json::from_str(include_str!(
        "../../../packages/content/levels/queue/queue-01.json"
    ))
    .unwrap();
    level["lab"] = json!("RAW_LAB_INSERTION");
    level.to_string().replace(r#""RAW_LAB_INSERTION""#, lab)
}

// This is the selected-lab field shape used in session options. The fractional
// time field verifies that queue integer checks do not affect adjacent data.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct SelectedLab {
    lab: Option<LabSpec>,
    tick_seconds: f64,
}

#[derive(Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
enum TaggedWrapper {
    Snapshot { lab: LabSpec },
}

fn selected(lab: &str) -> String {
    format!(r#"{{"tickSeconds":0.125,"lab":{lab}}}"#)
}

fn assert_rejected(lab: &str) {
    assert!(
        serde_json::from_str::<LabSpec>(lab).is_err(),
        "accepted a lab of {} bytes",
        lab.len()
    );
    assert!(serde_json::from_slice::<LabSpec>(lab.as_bytes()).is_err());
    assert!(serde_json::from_reader::<_, LabSpec>(lab.as_bytes()).is_err());
    assert!(serde_json::from_str::<LevelSpec>(&level(lab)).is_err());
    assert!(serde_json::from_str::<SelectedLab>(&selected(lab)).is_err());
}

fn assert_source(lab: &str, expected: &Value) {
    let direct: LabSpec = serde_json::from_str(lab).unwrap();
    let bytes: LabSpec = serde_json::from_slice(lab.as_bytes()).unwrap();
    let reader: LabSpec = serde_json::from_reader(lab.as_bytes()).unwrap();
    let mounted: LevelSpec = serde_json::from_str(&level(lab)).unwrap();
    let selected: SelectedLab = serde_json::from_str(&selected(lab)).unwrap();
    assert_eq!(selected.tick_seconds, 0.125);
    for lab in [
        direct,
        bytes,
        reader,
        mounted.lab.unwrap(),
        selected.lab.unwrap(),
    ] {
        let LabSpec::WorkQueue { source } = lab else {
            panic!("queue source required")
        };
        assert_eq!(serde_json::to_value(source).unwrap(), *expected);
    }
}

#[test]
fn queue_source_survives_direct_level_and_selected_lab_decoding() {
    let source = source();
    let source_json = source.to_string();
    assert_source(&envelope(&source_json), &source);
    // The source can precede the discriminator without an intermediate Value.
    assert_source(
        &format!(r#"{{"source":{source_json},"kind":"workQueue"}}"#),
        &source,
    );
}

#[test]
fn mounted_queue_rejects_fraction_tokens_before_float_rounding() {
    let source = source().to_string();
    for token in [
        "1000.00000000000000001",
        "100000000000000000001e-17",
        "1e-999",
        "-0",
        "-0.0e0",
        "0.5",
        "9007199254740993",
    ] {
        let changed = source.replace("\"horizonMs\":1000", &format!("\"horizonMs\":{token}"));
        assert_ne!(changed, source);
        assert_rejected(&envelope(&changed));
    }
    for (field, old) in [("atMs", 1), ("commitDelayMs", 0), ("maxAttempts", 3)] {
        let changed = source.replace(
            &format!("\"{field}\":{old}"),
            &format!("\"{field}\":{old}.00000000000000001"),
        );
        assert_ne!(changed, source);
        assert_rejected(&envelope(&changed));
    }
}

#[test]
fn mounted_queue_accepts_exact_integral_exponents() {
    let expected = source();
    let source = expected
        .to_string()
        .replace("\"horizonMs\":1000", "\"horizonMs\":1e3")
        .replace("\"commitDelayMs\":0", "\"commitDelayMs\":0e10")
        .replace("\"activeWorkers\":2", "\"activeWorkers\":2e0")
        .replace("\"maxAttempts\":3", "\"maxAttempts\":30e-1");
    assert_source(&envelope(&source), &expected);
}

#[test]
fn queue_envelope_is_closed_and_has_unique_required_fields() {
    let source = source().to_string();
    for lab in [
        format!(r#"{{"kind":"workQueue","source":{source},"source":{source}}}"#),
        format!(r#"{{"kind":"workQueue","kind":"workQueue","source":{source}}}"#),
        format!(r#"{{"kind":"workQueue","source":{source},"seed":"0"}}"#),
        format!(r#"{{"kind":"workQueue","source":{source},"operations":[]}}"#),
        format!(r#"{{"kind":"workQueue","source":{source},"so\u0075rce":{source}}}"#),
        format!(r#"{{"kind":"work_queue","source":{source}}}"#),
        format!(r#"{{"source":{source}}}"#),
        r#"{"kind":"workQueue"}"#.to_owned(),
        r#"{"kind":"workQueue","source":null}"#.to_owned(),
        r#"{"kind":"workQueue","source":[]}"#.to_owned(),
    ] {
        assert_rejected(&lab);
    }
}

#[test]
fn mounted_queue_checks_nested_duplicates_unknown_fields_and_scalar_bounds() {
    let source = source().to_string();
    for changed in [
        source.replace(
            "\"horizonMs\":1000",
            "\"horizonMs\":1000,\"horizonMs\":1000",
        ),
        source.replace("\"atMs\":0", "\"atMs\":0,\"atMs\":0"),
        source.replace(
            "\"capacityJobs\":8",
            "\"capacityJobs\":8,\"capacityJobs\":8",
        ),
        source.replace("\"horizonMs\":1000", "\"horizonMs\":1000,\"future\":true"),
        source.replace("\"commitDelayMs\":0", "\"commitDelayMs\":0,\"future\":true"),
        source.replace("\"horizonMs\":1000", "\"horizonMs\":600001"),
        source.replace("\"maxAttempts\":3", "\"maxAttempts\":17"),
    ] {
        assert_ne!(changed, source);
        assert_rejected(&envelope(&changed));
    }
}

#[test]
fn mounted_queue_applies_array_depth_and_source_byte_limits() {
    let mut jobs = source();
    jobs["jobs"] = json!((0..257).map(|i| format!("job-{i}")).collect::<Vec<_>>());
    assert_rejected(&envelope(&jobs.to_string()));
    let mut workers = source();
    workers["bindings"]["workerIds"] = json!((0..9).map(|i| format!("w{i}")).collect::<Vec<_>>());
    assert_rejected(&envelope(&workers.to_string()));
    let mut operations = source();
    operations["operations"] = json!(
        (0..4097)
            .map(|i| json!({"id":format!("op-{i}"),"atMs":0,"action":{"kind":"enqueue","jobId":"first"}}))
            .collect::<Vec<_>>()
    );
    assert_rejected(&envelope(&operations.to_string()));
    let raw = source().to_string();
    let nested = format!("{}0{}", "[".repeat(33), "]".repeat(33));
    assert_rejected(&envelope(&raw.replace(
        "\"horizonMs\":1000",
        &format!("\"horizonMs\":1000,\"extra\":{nested}"),
    )));
    let too_large = format!(
        "{}{}{}",
        &raw[..raw.len() - 1],
        " ".repeat(2 * 1024 * 1024 + 1 - raw.len()),
        "}"
    );
    assert_eq!(too_large.len(), 2 * 1024 * 1024 + 1);
    assert!(
        serde_json::from_str::<LabSpec>(&envelope(&too_large))
            .unwrap_err()
            .to_string()
            .contains("JSON input exceeds 2 MiB")
    );
}

#[test]
fn queue_envelope_has_a_separate_byte_bound() {
    let raw = envelope(&source().to_string());
    let bounded = format!(
        "{}{}{}",
        &raw[..raw.len() - 1],
        " ".repeat(2 * 1024 * 1024 + 128 - raw.len()),
        "}"
    );
    assert_eq!(bounded.len(), 2 * 1024 * 1024 + 128);
    assert!(serde_json::from_str::<LabSpec>(&bounded).is_ok());
    let oversized = bounded.replacen('{', "{ ", 1);
    assert!(
        serde_json::from_str::<LabSpec>(&oversized)
            .unwrap_err()
            .to_string()
            .contains("Queue lab envelope exceeds")
    );
}

#[test]
fn mounted_queue_checks_source_references_and_expected_results() {
    let mut unknown_job = source();
    unknown_job["operations"][0]["action"]["jobId"] = json!("unknown");
    let mut overlap = source();
    overlap["expected"]["deadLetters"] = json!(["first"]);
    let mut default_outside_policy = source();
    default_outside_policy["defaults"]["capacityJobs"] = json!(1);
    default_outside_policy["policy"]["capacityJobs"]["min"] = json!(2);
    for source in [unknown_job, overlap, default_outside_policy] {
        assert_rejected(&envelope(&source.to_string()));
    }
}

#[test]
fn legacy_labs_keep_fractional_values_defaults_and_round_trips() {
    for raw in [
        r#"{"kind":"tx","isolation":"snapshot","rows":{"a":1},"transactions":[{"id":"t","operations":[{"kind":"commit"}]}],"schedule":[]}"#,
        r#"{"kind":"raft","nodes":[{"id":"a"}],"heartbeatMs":0.25,"electionMinMs":1.125,"electionMaxMs":2.75,"fencing":true,"entries":["a"]}"#,
        r#"{"kind":"clock","mode":"last_write_wins","nodes":[{"id":"a","skewMs":-0.125}],"writes":[{"at":0.25,"node":"a","key":"k","value":"v"}]}"#,
    ] {
        let original: LabSpec = serde_json::from_str(raw).unwrap();
        let expected = serde_json::to_value(&original).unwrap();
        let reader: LabSpec = serde_json::from_reader(raw.as_bytes()).unwrap();
        let mounted: LevelSpec = serde_json::from_str(&level(raw)).unwrap();
        let selected: SelectedLab = serde_json::from_str(&selected(raw)).unwrap();
        let from_value: LabSpec =
            serde_json::from_value(serde_json::from_str(raw).unwrap()).unwrap();
        let TaggedWrapper::Snapshot { lab: buffered } =
            serde_json::from_str(&format!(r#"{{"type":"snapshot","lab":{raw}}}"#)).unwrap();
        for lab in [
            reader,
            mounted.lab.unwrap(),
            selected.lab.unwrap(),
            from_value,
            buffered,
        ] {
            assert_eq!(serde_json::to_value(lab).unwrap(), expected);
        }
        assert_rejected(&format!("{},\"extra\":true}}", &raw[..raw.len() - 1]));
    }
}

#[test]
fn a_buffered_outer_enum_cannot_admit_queue_tokens() {
    for raw in [
        envelope(&source().to_string()),
        envelope(
            &source()
                .to_string()
                .replace("\"horizonMs\":1000", "\"horizonMs\":1000.00000000000000001"),
        ),
    ] {
        let wrapped = format!(r#"{{"type":"snapshot","lab":{raw}}}"#);
        assert!(serde_json::from_str::<TaggedWrapper>(&wrapped).is_err());
    }
}

#[test]
fn forged_raw_value_fields_do_not_enter_the_raw_decoder() {
    let fake_raw = envelope(&source().to_string());
    let token = "$serde_json::private::RawValue";
    for value in [
        json!({token: fake_raw}),
        json!({"kind":"workQueue",token:fake_raw}),
        json!({"kind":"workQueue","source":source(),token:fake_raw}),
        json!({"kind":"tx","isolation":"snapshot","rows":{},"transactions":[],"schedule":[],token:fake_raw}),
    ] {
        let raw = value.to_string();
        assert_rejected(&raw);
        let wrapped = format!(r#"{{"type":"snapshot","lab":{raw}}}"#);
        assert!(serde_json::from_str::<TaggedWrapper>(&wrapped).is_err());
    }
}

#[test]
fn value_conversion_cannot_restore_discarded_raw_json_evidence() {
    let raw = envelope(
        &source()
            .to_string()
            .replace("\"horizonMs\":1000", "\"horizonMs\":1000.00000000000000001"),
    );
    assert_rejected(&raw);
    // A generic Value has already rounded this token. It is suitable for
    // trusted in-memory data, but cannot check the original JSON token.
    let parsed: Value = serde_json::from_str(&raw).unwrap();
    let lab: LabSpec = serde_json::from_value(parsed).unwrap();
    let LabSpec::WorkQueue { source } = lab else {
        panic!("queue source required")
    };
    assert_eq!(source.horizon_ms, 1000);
}
