use cogore_cli::{source::Source, verify};
use cogore_content::{AutoOrNumber, LevelType, PlayerAnswer};
use cogore_sim::{SimInput, SimOptions};
use std::path::PathBuf;

fn source() -> Source {
    Source::load(&PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..")).unwrap()
}

fn reference_input(source: &Source) -> SimInput {
    let level = source.load_level("scale-15").unwrap();
    let fixture = source.run_fixture(&level, &level.spec.reference).unwrap();
    SimInput {
        board: source.load_board(&level, &level.spec.reference).unwrap(),
        seed: level.spec.seed,
        level: level.spec,
        options: SimOptions::default(),
        answer: fixture.answer,
        checkpoints: fixture.checkpoints,
        lab: fixture.lab,
        par: None,
    }
}

#[test]
fn fanout_answer_and_two_physical_designs_have_real_native_proof() {
    let source = source();
    let level = source.load_level("scale-15").unwrap();
    assert_eq!(level.spec.level_type, LevelType::Estimate);
    assert_eq!(level.spec.concepts, ["latency", "partitioning"]);
    assert_eq!(level.spec.difficulty, 1);
    let estimate = level.spec.estimate.as_ref().unwrap();
    let independent_answer = 100.0 * (1.0 - (99.0_f64 / 100.0).powi(100));
    assert!((estimate.answer - independent_answer).abs() < 1e-12);
    assert_eq!(estimate.bands, [0.1, 0.25, 0.5]);
    assert_eq!(estimate.unit, "percent");
    let reference = source.load_board(&level, &level.spec.reference).unwrap();
    let alternate = source
        .load_board(&level, &level.spec.alternatives[0])
        .unwrap();
    assert!(matches!(
        reference.connections[0].bandwidth,
        AutoOrNumber::Number(100.0)
    ));
    assert!(matches!(
        alternate.connections[0].bandwidth,
        AutoOrNumber::Number(1000.0)
    ));
    for board in [&level.spec.given, &reference, &alternate] {
        for id in board
            .parts
            .iter()
            .map(|part| &part.id)
            .chain(board.connections.iter().map(|link| &link.id))
        {
            assert_eq!(id.len(), 12);
            assert!(id.bytes().all(|byte| byte.is_ascii_alphanumeric()));
        }
    }
    let proof = verify::validate_level_runs(&source, &level).unwrap();
    assert_eq!(proof.reference.report.stars, 3);
    assert!(!proof.naive.report.pass && !proof.blank.report.pass);
    assert_eq!(proof.alternatives.len(), 1);
    assert!(proof.alternatives[0].report.pass);
    assert!(proof.margins.iter().all(|margin| margin.pass));
    // A changed capacity must reach the engine, not only the design hash.
    assert!(proof.alternatives[0].report.p99_ms < proof.reference.report.p99_ms);
    assert_ne!(
        proof.reference.timeline.frames[0].connections[0].util,
        proof.alternatives[0].timeline.frames[0].connections[0].util,
    );
    let naive = source.run_fixture(&level, &level.spec.naive).unwrap();
    assert!(
        matches!(naive.answer, Some(PlayerAnswer::Estimate { value: 1.0, ref unit }) if unit == "percent")
    );
    assert!(
        proof
            .naive
            .postmortem
            .iter()
            .any(|step| step.text_key == "sim.answer.incorrect")
    );
}

#[test]
fn positive_answers_keep_both_edges_of_all_three_estimate_bands() {
    let source = source();
    let mut input = reference_input(&source);
    let answer = input.level.estimate.as_ref().unwrap().answer;
    let simulator = verify::simulator(&source, &input.level).unwrap();
    for (band, stars, outside_stars) in [(0.1, 3, 2), (0.25, 2, 1), (0.5, 1, 0)] {
        for sign in [-1.0, 1.0] {
            for offset in [-1e-8, 0.0, 1e-8] {
                let value = answer * (1.0 + sign * (band + offset));
                assert!(value > 0.0);
                input.answer = Some(PlayerAnswer::Estimate {
                    value,
                    unit: "percent".into(),
                });
                let output = simulator.run(&input).unwrap();
                let expected = if offset > 0.0 { outside_stars } else { stars };
                assert_eq!(
                    output.report.stars, expected,
                    "band {band}, sign {sign}, offset {offset}"
                );
                assert_eq!(output.report.pass, expected > 0);
                assert!(output.report.targets.iter().all(|target| target.pass));
            }
        }
    }
}

#[test]
fn missing_single_shard_and_wrong_unit_answers_fail_the_answer_check() {
    let source = source();
    let mut input = reference_input(&source);
    let answer = input.level.estimate.as_ref().unwrap().answer;
    let simulator = verify::simulator(&source, &input.level).unwrap();
    for submitted in [
        None,
        Some(PlayerAnswer::Estimate {
            value: 1.0,
            unit: "percent".into(),
        }),
        Some(PlayerAnswer::Estimate {
            value: answer,
            unit: "ms".into(),
        }),
    ] {
        input.answer = submitted;
        let output = simulator.run(&input).unwrap();
        assert!(!output.report.pass);
        assert_eq!(output.report.stars, 0);
        assert!(output.report.targets.iter().all(|target| target.pass));
        assert!(
            output
                .postmortem
                .iter()
                .any(|step| step.text_key == "sim.answer.incorrect")
        );
    }
}
