mod support {
    pub mod metal13;
}
use support::metal13::{Fixture, ID, common_proof, common_text_rules};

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

fn availability_with(plan: &str) -> f64 {
    let f = Fixture::load();
    let checked = f.check().unwrap();
    let grader = cogore_cli::path_pack::PathGrader::new(checked.draft()).unwrap();
    let mut board = f.spec().given.clone();
    board.zones[0].props.insert(
        "fanIn".into(),
        cogore_content::PropertyValue::Text(plan.into()),
    );
    let request = serde_json::to_vec(&serde_json::json!({ "board": board })).unwrap();
    let grade = grader.grade(ID, &request).unwrap();
    grade.report().targets[0].measured
}

#[test]
fn pacing_that_is_too_tight_still_overflows() {
    // One answer every 5 us arrives at 13 GB/s: the queue still passes 1 MB.
    assert!(availability_with("stagger-5us") < 0.9);
    // Waves of 50 still overflow the 1 MB buffer.
    assert!(availability_with("waves-of-50") < 0.5);
}
