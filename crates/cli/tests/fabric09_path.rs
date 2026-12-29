mod support {
    pub mod fabric09;
}
use support::fabric09::{Fixture, ID, common_proof, common_text_rules};

#[test]
fn reference_and_alternative_pass_while_naive_and_blank_fail() {
    let f = Fixture::load();
    let checked = common_proof(&f);
    let evidence = &checked.evidence()[ID];
    assert!(!evidence.alternatives().is_empty());
    assert!(
        evidence
            .naive()
            .postmortem()
            .iter()
            .any(|c| c.text_key == "sim.path.target")
    );
}

#[test]
fn english_text_follows_the_copy_rules() {
    common_text_rules(&Fixture::load());
}

fn grade_with(value: &str) -> cogore_cli::path_pack::PathGrade {
    let f = Fixture::load();
    let checked = f.check().unwrap();
    let grader = cogore_cli::path_pack::PathGrader::new(checked.draft()).unwrap();
    let mut board = f.spec().given.clone();
    board.zones[0].props.insert(
        "checkpoint".into(),
        cogore_content::PropertyValue::Text(value.into()),
    );
    let request = serde_json::to_vec(&serde_json::json!({ "board": board })).unwrap();
    grader.grade(ID, &request).unwrap()
}

#[test]
fn rare_synchronous_checkpoints_lose_too_much_work() {
    let grade = grade_with("sync-every-200");
    let rpo = grade
        .report()
        .targets
        .iter()
        .find(|t| t.metric == cogore_content::Metric::Rpo)
        .unwrap();
    // No checkpoint is durable before the failure at 1,000 s.
    assert!(!rpo.pass && rpo.measured > 900.0, "{}", rpo.measured);
    assert!(!grade.report().pass);
}
