mod support {
    pub mod fabric04;
}
use cogore_cli::path_pack::PathGrader;
use cogore_content::PlayerAnswer;
use serde_json::json;
use support::fabric04::{Fixture, ID, common_proof, common_text_rules};

#[test]
fn given_board_time_is_the_sealed_answer_and_the_alternative_changes_it() {
    let f = Fixture::load();
    let checked = common_proof(&f);
    let evidence = &checked.evidence()[ID];
    let estimate = f.spec().estimate.as_ref().unwrap();
    assert_eq!(estimate.bands, [0.1, 0.25, 0.5]);
    for alternative in evidence.alternatives() {
        assert_ne!(
            alternative.report().targets,
            evidence.reference().report().targets
        );
    }
}

#[test]
fn estimate_bands_give_three_two_one_and_zero_stars() {
    let f = Fixture::load();
    let checked = f.check().unwrap();
    let grader = PathGrader::new(checked.draft()).unwrap();
    let estimate = f.spec().estimate.as_ref().unwrap();
    let request = serde_json::to_vec(&json!({"board": f.spec().given})).unwrap();
    for (factor, stars) in [(1.0, 3), (1.05, 3), (1.2, 2), (0.6, 1), (2.0, 0)] {
        let answer = PlayerAnswer::Estimate {
            value: estimate.answer * factor,
            unit: estimate.unit.clone(),
        };
        let grade = grader.grade_answer(ID, &request, Some(&answer)).unwrap();
        assert_eq!(grade.report().stars, stars, "factor {factor}");
        assert_eq!(grade.report().pass, stars > 0);
    }
    assert!(!grader.grade(ID, &request).unwrap().report().pass);
}

#[test]
fn english_text_follows_the_copy_rules() {
    common_text_rules(&Fixture::load());
}
