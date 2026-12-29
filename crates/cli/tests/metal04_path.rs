mod support {
    pub mod metal04;
}
use support::metal04::{Fixture, ID, common_proof, common_text_rules};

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

fn grade(share: &str) -> cogore_cli::path_pack::PathGrade {
    let f = Fixture::load();
    let checked = f.check().unwrap();
    let grader = cogore_cli::path_pack::PathGrader::new(checked.draft()).unwrap();
    let mut board = serde_json::to_value(&f.spec().given).unwrap();
    board["parts"][0]["props"]["configuration"] = serde_json::json!(share);
    let request = serde_json::to_vec(&serde_json::json!({
        "board": board,
        "selection": {"controls": [{"kind": "profile", "controlId": "share",
            "profileId": format!("metal04.share.{share}")}]}
    }))
    .unwrap();
    grader.grade(ID, &request).unwrap()
}

#[test]
fn latency_falls_in_steps_and_small_shares_cost_more() {
    // Past the L3 share of a core, the p99 read goes to DRAM.
    let spill = grade("16m");
    assert!(!spill.report().pass);
    assert!((spill.report().p99_ms - 0.00009).abs() < 1e-9);
    // L2-sized shares are faster but need 128 cores.
    let l2 = grade("2m");
    assert!(!l2.report().pass);
    assert!(l2.report().cost_usd_month > 1_500.0);
    assert!((grade("8m").report().p99_ms - grade("4m").report().p99_ms).abs() < 1e-12);
}
