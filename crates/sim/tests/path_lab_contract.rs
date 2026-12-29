use cogore_content::LabSpec;
use serde_json::Value;

#[test]
fn a_path_lab_cannot_enter_the_unchecked_legacy_runner() {
    let corpus: Value = serde_json::from_str(include_str!(
        "../../../packages/schema/fixtures/path-json.json"
    ))
    .unwrap();
    let source = corpus["cases"]
        .as_array()
        .unwrap()
        .iter()
        .find(|case| case["target"] == "spec" && case["valid"] == true)
        .unwrap()["raw"]
        .as_str()
        .unwrap();
    let lab: LabSpec =
        serde_json::from_str(&format!(r#"{{"kind":"path","source":{source}}}"#)).unwrap();
    let error = cogore_sim::labs::run(&lab, 0, &[]).unwrap_err();
    assert!(error.to_string().contains("checked Path pack session"));
}
