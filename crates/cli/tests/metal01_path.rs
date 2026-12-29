mod support {
    pub mod metal01;
}
use cogore_cli::path_pack::PathGrader;
use cogore_content::PlayerAnswer;
use serde_json::{Value, json};
use support::metal01::{Fixture, root};

#[test]
fn fifty_serial_reads_have_exact_physics_and_two_real_designs() {
    let fixture = Fixture::load(false);
    let checked = fixture.check().unwrap();
    let evidence = &checked.evidence()["metal-01"];
    assert_eq!(evidence.reference().report().stars, 3);
    assert!(evidence.reference().report().pass && evidence.alternatives()[0].report().pass);
    assert!(!evidence.naive().report().pass && !evidence.blank().report().pass);
    assert_eq!(evidence.reference().report().p99_ms, 1.004);
    assert_eq!(evidence.alternatives()[0].report().p99_ms, 0.754);
    assert!(evidence.margins().iter().all(|m| m.pass));
    for (grade, expected) in [
        (evidence.reference(), "1004000000"),
        (&evidence.alternatives()[0], "754000000"),
    ] {
        let reply: Value = serde_json::from_slice(grade.native_reply()).unwrap();
        assert_eq!(
            reply["result"]["identity"]["messages"][0]["latencyPs"],
            expected
        );
        assert_eq!(
            reply["result"]["identity"]["messages"][0]["criticalPath"]["devicePs"],
            expected
        );
    }
    assert_eq!(
        fixture.core.levels["metal-01"].spec.concepts,
        ["memory-hierarchy", "latency"]
    );
    let report = json!({"reference":evidence.reference().report(),"naive":evidence.naive().report(),"blank":evidence.blank().report(),"alternative":evidence.alternatives()[0].report(),"par":evidence.par(),"margins":evidence.margins()});
    if let Some(path) = std::env::var_os("METAL01_REPORT") {
        std::fs::write(path, serde_json::to_vec_pretty(&report).unwrap()).unwrap();
    }
}
#[test]
fn player_answers_keep_given_board_and_reject_authority_fields() {
    let f = Fixture::load(false);
    let checked = f.check().unwrap();
    let grader = PathGrader::new(checked.draft()).unwrap();
    let given = &f.core.levels["metal-01"].spec.given;
    let request = serde_json::to_vec(&json!({"board":given})).unwrap();
    for (value, unit, pass, stars) in [
        (1004.0, "us", true, 3),
        (1.004, "ms", true, 3),
        (5.0, "us", false, 0),
        (1004.0, "MB", false, 0),
        (1600.0, "us", false, 0),
    ] {
        let answer = PlayerAnswer::Estimate {
            value,
            unit: unit.into(),
        };
        let grade = grader
            .grade_answer("metal-01", &request, Some(&answer))
            .unwrap();
        assert_eq!(grade.report().pass, pass);
        assert_eq!(grade.report().stars, stars);
    }
    assert!(!grader.grade("metal-01", &request).unwrap().report().pass);
    let correct = PlayerAnswer::Estimate {
        value: 1004.0,
        unit: "us".into(),
    };
    let alternate = &f.fixtures["metal-01"].requests["./metal-01.alt.json"];
    assert!(
        grader
            .grade_answer("metal-01", alternate, Some(&correct))
            .is_err()
    );
    for key in ["source", "policy", "physics", "catalog", "prices", "par"] {
        let mut raw = json!({"board":given});
        raw[key] = json!({});
        assert!(
            grader
                .grade_answer(
                    "metal-01",
                    &serde_json::to_vec(&raw).unwrap(),
                    Some(&correct)
                )
                .is_err(),
            "{key}"
        );
    }
    assert!(
        grader
            .grade_answer("metal-01", &request, Some(&correct))
            .unwrap()
            .report()
            .pass
    );
}
#[test]
fn all_authored_parts_have_twelve_character_ids_and_the_global_profile_stays_fixed() {
    let f = Fixture::load(false);
    for board in f.core.levels["metal-01"].boards.values() {
        for part in &board.parts {
            assert_eq!(part.id.len(), 12);
            assert!(part.id.bytes().all(|c| c.is_ascii_alphanumeric()));
        }
    }
    let original: Value = serde_json::from_slice(
        &std::fs::read(root().join("packages/content/catalog/path/physics.json")).unwrap(),
    )
    .unwrap();
    assert_eq!(
        original["profiles"]
            .as_array()
            .unwrap()
            .iter()
            .find(|p| p["id"] == "hw.dram.delay")
            .unwrap()["fixedPs"],
        "90000"
    );
    let authored: Value = serde_json::from_slice(&f.physics).unwrap();
    assert_eq!(
        authored["profiles"]
            .as_array()
            .unwrap()
            .iter()
            .find(|p| p["id"] == "metal01.dram.100ns")
            .unwrap()["fixedPs"],
        "100000"
    );
}

#[test]
fn english_copy_passes_the_shared_level_text_gate() {
    let f = Fixture::load(false);
    let text: cogore_content::LevelText = serde_json::from_slice(
        &std::fs::read(root().join("packages/content/text/en/levels/metal/metal-01.json")).unwrap(),
    )
    .unwrap();
    cogore_content::validate::validate_level_text(&f.core.levels["metal-01"].spec, &text).unwrap();
    assert_eq!(text.worked.len(), 4);
}
