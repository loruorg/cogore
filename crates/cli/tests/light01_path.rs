mod support {
    pub mod light01;
}
use cogore_content::{LevelText, PlayerAnswer};
use serde_json::{Value, json};
use support::light01::Fixture;
#[test]
fn light01_text_math_concepts_and_fixture_answers_are_complete() {
    let f = Fixture::load(false);
    let level = &f.core.levels["light-01"].spec;
    cogore_cli::math::validate(level).unwrap();
    let text: LevelText = serde_json::from_slice(
        &std::fs::read(
            support::light01::root().join("packages/content/text/en/levels/light/light-01.json"),
        )
        .unwrap(),
    )
    .unwrap();
    cogore_content::validate::validate_level_text(level, &text).unwrap();
    assert_eq!(level.estimate.as_ref().unwrap().bands, [0.1, 0.25, 0.5]);
    assert_eq!(f.fixtures["light-01"].answers.len(), 3);
    for board in f.core.levels["light-01"].boards.values() {
        for part in &board.parts {
            assert_eq!(part.id.len(), 12);
            assert!(part.id.bytes().all(|b| b.is_ascii_alphanumeric()));
        }
    }
}
#[test]
fn measured_saving_grades_reference_naive_blank_and_real_alternative() {
    let f = Fixture::load(false);
    let checked = f.check().unwrap();
    let evidence = &checked.evidence()["light-01"];
    assert_eq!(evidence.reference().report().stars, 3);
    assert!(evidence.alternatives()[0].report().pass);
    assert!(!evidence.naive().report().pass && !evidence.blank().report().pass);
    assert_eq!(evidence.reference().report().p99_ms, 5.876870775);
    assert_eq!(evidence.alternatives()[0].report().p99_ms, 4.897393166);
    assert!(evidence.margins().iter().all(|m| m.pass));
    if let Some(path) = std::env::var_os("LIGHT01_AUTHOR_REPORT") {
        std::fs::write(path,serde_json::to_vec_pretty(&json!({"reference":evidence.reference().report(),"naive":evidence.naive().report(),"blank":evidence.blank().report(),"alternative":evidence.alternatives()[0].report(),"par":evidence.par(),"margins":evidence.margins()})).unwrap()).unwrap();
    }
}
#[test]
fn physical_delta_answers_keep_units_bands_and_given_board_authority() {
    let f = Fixture::load(false);
    let checked = f.check().unwrap();
    let grader = cogore_cli::path_pack::PathGrader::new(checked.draft()).unwrap();
    let raw = serde_json::to_vec(&json!({"board":f.core.levels["light-01"].spec.given})).unwrap();
    for (value, unit, stars) in [
        (1.872895681, "ms", 3),
        (1872.895681, "us", 3),
        (1.4983165448, "ms", 2),
        (1.1237374086, "ms", 1),
        (5.876870775, "ms", 0),
    ] {
        let answer = PlayerAnswer::Estimate {
            value,
            unit: unit.into(),
        };
        let grade = grader
            .grade_answer("light-01", &raw, Some(&answer))
            .unwrap();
        assert_eq!(grade.report().stars, stars);
    }
    let correct = PlayerAnswer::Estimate {
        value: 1.872895681,
        unit: "ms".into(),
    };
    assert!(
        grader
            .grade_answer(
                "light-01",
                &f.fixtures["light-01"].requests["./light-01.alt.json"],
                Some(&correct)
            )
            .is_err()
    );
    let mut changed: Value = serde_json::from_slice(&f.policies).unwrap();
    changed["light-01"]["answerMeasure"]["minuendSource"] = json!("microwave");
    changed["light-01"]["answerMeasure"]["subtrahendSource"] = json!("glass");
    let mut f = f;
    f.policies = serde_json::to_vec(&changed).unwrap();
    assert!(f.check().is_err());
}
