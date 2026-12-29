mod support {
    pub mod light10;
}
use support::light10::{Fixture, ID, common_proof, common_text_rules};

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

fn grade(leader: &str, drop: &[&str]) -> cogore_cli::path_pack::PathGrade {
    let f = Fixture::load();
    let checked = f.check().unwrap();
    let grader = cogore_cli::path_pack::PathGrader::new(checked.draft()).unwrap();
    let mut board = serde_json::to_value(&f.spec().given).unwrap();
    board["zones"][0]["props"]["leader"] = serde_json::json!(leader);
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

#[test]
fn the_commit_waits_for_the_second_follower() {
    // A leader in New York: its majority needs London and Paris, 59 ms away.
    let new_york = grade("new-york", &["lgt10Singap"]);
    assert!(!new_york.report().pass);
    assert!(
        new_york.report().p99_ms > 100.0,
        "{}",
        new_york.report().p99_ms
    );
    // Two European replicas: the second follower of London is New York.
    let spread = grade("london", &["lgt10Paris"]);
    assert!(spread.report().p99_ms > 60.0, "{}", spread.report().p99_ms);
}

#[test]
fn six_replicas_break_the_budget_and_four_cannot_commit() {
    let six = grade("london", &[]);
    assert!(!six.report().pass);
    assert!(six.report().cost_usd_month > 16_000.0);
    let four = grade("london", &["lgt10Singap", "lgt10Paris"]);
    assert!(!four.report().pass);
    assert!(
        four.report()
            .limits
            .iter()
            .any(|row| row.text_key == "sim.path.unrouted" && !row.pass)
    );
}
