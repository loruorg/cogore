mod support {
    pub mod fabric08;
}
use support::fabric08::{Fixture, ID, common_proof, common_text_rules};

#[test]
fn reference_and_alternative_pass_while_naive_and_blank_fail() {
    let f = Fixture::load();
    let checked = common_proof(&f);
    assert!(!checked.evidence()[ID].alternatives().is_empty());
}

#[test]
fn english_text_follows_the_copy_rules() {
    common_text_rules(&Fixture::load());
}

/// Grade the given board without the named parts (and their links).
fn without(drop: &[&str]) -> cogore_cli::path_pack::PathGrade {
    let f = Fixture::load();
    let checked = f.check().unwrap();
    let grader = cogore_cli::path_pack::PathGrader::new(checked.draft()).unwrap();
    let mut board = serde_json::to_value(&f.spec().given).unwrap();
    let gone = |id: &serde_json::Value| drop.iter().any(|d| id.as_str().unwrap().starts_with(d));
    board["parts"]
        .as_array_mut()
        .unwrap()
        .retain(|p| !gone(&p["id"]));
    board["connections"]
        .as_array_mut()
        .unwrap()
        .retain(|c| !gone(&c["from"]["node"]) && !gone(&c["to"]["node"]));
    let request = serde_json::to_vec(&serde_json::json!({ "board": board })).unwrap();
    grader.grade(ID, &request).unwrap()
}

fn target(grade: &cogore_cli::path_pack::PathGrade, metric: cogore_content::Metric) -> f64 {
    grade
        .report()
        .targets
        .iter()
        .find(|t| t.metric == metric)
        .unwrap()
        .measured
}

#[test]
fn server_leaves_share_the_spine_uplinks() {
    // Four spines carry the 8 rings at full rate but break the budget.
    let four = without(&["fab08Rail"]);
    assert!(!four.report().pass);
    assert!(four.report().cost_usd_month > 132_000.0);
    // Fewer spines: each uplink carries more rings and the step grows.
    let two = without(&["fab08Rail", "fab08Spine2", "fab08Spine3"]);
    let one = without(&["fab08Rail", "fab08Spine1", "fab08Spine2", "fab08Spine3"]);
    let p50 = |g: &cogore_cli::path_pack::PathGrade| target(g, cogore_content::Metric::P50);
    assert!(
        p50(&four) < p50(&two) && p50(&two) < p50(&one),
        "{} {} {}",
        p50(&four),
        p50(&two),
        p50(&one)
    );
    // Rail leaves with one spine reach the four-spine step time.
    let rail = without(&["fab08Tor", "fab08Spine1", "fab08Spine2", "fab08Spine3"]);
    assert!((p50(&rail) - p50(&four)).abs() < 1.0);
}

#[test]
fn both_cabling_plans_break_the_budget() {
    let both = without(&["fab08Spine1", "fab08Spine2", "fab08Spine3"]);
    assert!(!both.report().pass);
    assert!(both.report().cost_usd_month > 132_000.0);
}
