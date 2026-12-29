mod support {
    pub mod fabric06;
}
use support::fabric06::{Fixture, ID, common_proof, common_text_rules};

#[test]
fn reference_and_alternative_pass_while_naive_and_blank_fail() {
    let f = Fixture::load();
    let checked = common_proof(&f);
    let evidence = &checked.evidence()[ID];
    assert!(!evidence.alternatives().is_empty());
    // The given layout (data parallel only) does not fit in 80 GB.
    assert!(
        evidence
            .blank()
            .report()
            .limits
            .iter()
            .any(|row| row.text_key == "sim.path.memoryFit" && !row.pass)
    );
}

#[test]
fn english_text_follows_the_copy_rules() {
    common_text_rules(&Fixture::load());
}

fn grade(layout: &str) -> cogore_cli::path_pack::PathGrade {
    let f = Fixture::load();
    let checked = f.check().unwrap();
    let grader = cogore_cli::path_pack::PathGrader::new(checked.draft()).unwrap();
    let mut board = serde_json::to_value(&f.spec().given).unwrap();
    for zone in board["zones"].as_array_mut().unwrap() {
        if zone["props"].get("layout").is_some() {
            zone["props"]["layout"] = serde_json::json!(layout);
        }
    }
    let request = serde_json::to_vec(&serde_json::json!({ "board": board })).unwrap();
    grader.grade(ID, &request).unwrap()
}

#[test]
fn tensor_groups_across_servers_wait_on_the_rails() {
    let inside = grade("tp8-node");
    let split = grade("tp8-split");
    assert!(inside.report().pass);
    assert!(!split.report().pass);
    // The split tensor all-reduce runs at rail speed: the step is about 2x longer.
    assert!(split.report().p50_ms > 1.8 * inside.report().p50_ms);
}
