use super::super::{BoardCheckpoint, LabSpec, ParValues, PlayerAnswer, RunOptions, SimOptions};
use serde::Deserialize;
use serde_json::{Value, json};
#[derive(Default, Deserialize)]
#[serde(rename_all = "camelCase")]
struct DerivedRunOptions {
    #[serde(default)]
    seed: Option<String>,
    #[serde(default)]
    answer: Option<PlayerAnswer>,
    #[serde(default)]
    checkpoints: Vec<BoardCheckpoint>,
    #[serde(default)]
    lab: Option<LabSpec>,
    #[serde(default)]
    par: Option<ParValues>,
    #[serde(flatten)]
    options: SimOptions,
}

fn normalized(v: RunOptions) -> Value {
    json!({"seed":v.seed,"answer":v.answer,"checkpoints":v.checkpoints,"lab":v.lab,"par":v.par,"options":v.options})
}
fn compare(raw: &str) {
    let old = serde_json::from_str::<DerivedRunOptions>(raw);
    let new = serde_json::from_str::<RunOptions>(raw);
    assert_eq!(
        old.is_ok(),
        new.is_ok(),
        "acceptance differs: {raw}; old {}, new {}",
        old.as_ref()
            .err()
            .map(ToString::to_string)
            .unwrap_or_default(),
        new.as_ref()
            .err()
            .map(ToString::to_string)
            .unwrap_or_default()
    );
    if let (Ok(a), Ok(b)) = (old, new) {
        let a = RunOptions {
            seed: a.seed,
            answer: a.answer,
            checkpoints: a.checkpoints,
            lab: a.lab,
            par: a.par,
            options: a.options,
        };
        assert_eq!(normalized(a), normalized(b), "value differs: {raw}");
    }
}
#[test]
fn options_defaults_and_flattened_fields_match_derived() {
    let fields = [
        ("seed", r#""18446744073709551615""#),
        ("answer", r#"{"type":"choose","option":"a"}"#),
        ("checkpoints", "[]"),
        ("lab", "null"),
        ("par", "null"),
        ("sandbox", "true"),
        ("samplesPerClass", "17"),
        ("visual", "true"),
        ("visualBudget", r#"{"globalPerSecond":4}"#),
        ("stopOnFail", "true"),
        ("timeline", "false"),
        ("edits", "42"),
        ("hintTier", "2"),
    ];
    compare("{}");
    for shift in 0..fields.len() {
        let row = (0..fields.len())
            .map(|i| {
                let (k, v) = fields[(i + shift) % fields.len()];
                format!("\"{k}\":{v}")
            })
            .collect::<Vec<_>>()
            .join(",");
        compare(&format!("{{{row}}}"));
    }
    for (k, v) in fields {
        for raw in [
            format!("{{\"{k}\":{v}}}"),
            format!("{{\"{k}\":{v},\"{k}\":{v}}}"),
            format!("{{\"{k}\":null}}"),
            format!("{{\"{k}\":null,\"{k}\":{v}}}"),
        ] {
            compare(&raw);
        }
        for wrong in ["false", "0", "1.5", r#""text""#, "[]", "{}"] {
            compare(&format!("{{\"{k}\":{wrong}}}"));
        }
    }
}
#[test]
fn options_unknown_fields_nested_values_and_bounds_match_derived() {
    for raw in [
        "null",
        "[]",
        r#"["a"]"#,
        "0",
        "true",
        r#""text""#,
        r#"{"unknown":1,"unknown":{"a":[null,true,{}]}}"#,
        r#"{"options":{"visual":true}}"#,
        r#"{"visualBudget":{}}"#,
        r#"{"visualBudget":{"unknown":4}}"#,
        r#"{"visualBudget":{"globalPerSecond":1,"globalPerSecond":2}}"#,
        r#"{"visualBudget":{"globalPerSecond":null}}"#,
        r#"{"seed":"1","\u0073eed":"2"}"#,
        r#"{"answer":["choose","x"]}"#,
        r#"{"lab":{"kind":"unknown"}}"#,
        r#"{"lab":{"kind":"tx","isolation":"serializable","rows":{},"transactions":[],"schedule":[]}}"#,
    ] {
        compare(raw);
    }
    for field in ["samplesPerClass", "hintTier", "edits"] {
        for value in [
            "-1",
            "-0",
            "0",
            "1",
            "255",
            "256",
            "65535",
            "65536",
            "4294967295",
            "4294967296",
            "18446744073709551615",
            "1.0",
            "1.5",
            "1e100",
            "null",
        ] {
            compare(&format!("{{\"{field}\":{value}}}"));
        }
    }
}

#[test]
fn ignored_option_values_keep_original_number_and_depth_rejections() {
    for prefix in ["", "\"visualBudget\":{"] {
        let suffix = if prefix.is_empty() { "}" } else { "}}" };
        for value in ["1e309", "-1e309", "1e9999", "[1e309]", "{\"x\":1e309}"] {
            compare(&format!("{{{prefix}\"unknown\":{value}{suffix}"));
        }
        for depth in [120, 124, 125, 126, 127, 128, 129, 200] {
            let value = format!("{}0{}", "[".repeat(depth), "]".repeat(depth));
            compare(&format!("{{{prefix}\"unknown\":{value}{suffix}"));
        }
    }
}

#[test]
fn nested_visual_budget_keeps_defaults_sequences_and_integer_bounds() {
    for raw in [
        "[]",
        "[1]",
        "[1,2]",
        "[1,2,3]",
        "[null]",
        "[1,null]",
        r#"{"perConnectionPerSecond":2,"globalPerSecond":3}"#,
        r#"{"globalPerSecond":3,"perConnectionPerSecond":2}"#,
    ] {
        compare(&format!("{{\"visualBudget\":{raw}}}"));
    }
    for key in ["perConnectionPerSecond", "globalPerSecond"] {
        for v in [
            "null", "-1", "-0", "0", "1", "1.0", "1.5", "65535", "65536", "1e309",
        ] {
            compare(&format!("{{\"visualBudget\":{{\"{key}\":{v}}}}}"));
        }
    }
}
