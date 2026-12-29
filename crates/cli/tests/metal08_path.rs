mod support {
    pub mod metal08;
}
use cogore_cli::path_pack::PathGrader;
use cogore_content::PlayerAnswer;
use support::metal08::{Fixture, ID, common_proof, common_text_rules};

#[test]
fn each_wrong_choice_fails_its_own_measured_target() {
    let f = Fixture::load();
    let checked = common_proof(&f);
    let evidence = &checked.evidence()[ID];
    let puzzle = f.spec().choose.as_ref().unwrap();
    assert_eq!(puzzle.options.len(), 3);
    for (option, grade) in evidence.choices() {
        assert_eq!(grade.report().pass, option == &puzzle.correct, "{option}");
        if option != &puzzle.correct {
            assert!(grade.report().targets.iter().any(|t| !t.pass), "{option}");
        }
    }
}

#[test]
fn only_the_correct_answer_passes_on_each_sealed_board() {
    let f = Fixture::load();
    let checked = f.check().unwrap();
    let grader = PathGrader::new(checked.draft()).unwrap();
    let puzzle = f.spec().choose.as_ref().unwrap();
    for option in &puzzle.options {
        let answer = PlayerAnswer::Choose {
            option: option.clone(),
        };
        let request = f.request(&puzzle.simulate[option].board.board);
        let grade = grader.grade_answer(ID, request, Some(&answer)).unwrap();
        assert_eq!(grade.report().pass, option == &puzzle.correct, "{option}");
    }
}

#[test]
fn english_text_follows_the_copy_rules() {
    common_text_rules(&Fixture::load());
}
