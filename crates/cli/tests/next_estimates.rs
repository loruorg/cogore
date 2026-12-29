use cogore_cli::{math, source::Source, verify};
use cogore_content::PlayerAnswer;
use cogore_sim::{SimInput, SimOptions};
use std::path::PathBuf;

#[test]
fn sample_size_confirmations_and_distinct_count_memory_keep_their_fixed_assumptions() {
    let source = Source::load(&PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..")).unwrap();
    for (id, wrong) in [
        // Bands are 10, 25 and 50 percent (CUR-08). Each wrong value is more
        // than 50 percent off: a relative lift used as absolute (1), one arm
        // with all users (14), the per-arm count doubled (57); blocks as
        // seconds (5), one interval (12), the count as seconds (6); no square
        // (0.076), one power of two too many (24), bits as bytes (96).
        ("model-08", vec![1.0, 14.0, 57.0]),
        ("chain-05", vec![5.0, 12.0, 6.0]),
        ("flow-13", vec![0.076, 24.0, 96.0]),
    ] {
        let level = source.load_level(id).unwrap();
        source.text(&level, "en").unwrap();
        math::validate(&level.spec).unwrap();
        let evidence = verify::validate_level_runs(&source, &level).unwrap();
        assert_eq!(evidence.reference.report.stars, 3, "{id}");
        assert!(evidence.margins.iter().all(|margin| margin.pass));
        assert!(!evidence.naive.report.pass && !evidence.blank.report.pass);
        assert!(evidence.alternatives.iter().all(|run| run.report.pass));
        let puzzle = level.spec.estimate.as_ref().unwrap();
        let sim = verify::simulator(&source, &level.spec).unwrap();
        for (value, unit) in wrong
            .into_iter()
            .map(|n| (n, puzzle.unit.clone()))
            .chain([(puzzle.answer, "wrong unit".into())])
        {
            let output = sim
                .run(&SimInput {
                    board: level.spec.given.clone(),
                    seed: level.spec.seed,
                    level: level.spec.clone(),
                    options: SimOptions::default(),
                    answer: Some(PlayerAnswer::Estimate { value, unit }),
                    checkpoints: vec![],
                    lab: None,
                    par: Some(evidence.par.clone()),
                })
                .unwrap();
            assert!(!output.report.pass, "{id}");
            assert!(output.report.targets.iter().all(|target| target.pass));
        }
    }
    let sample = source
        .load_level("model-08")
        .unwrap()
        .spec
        .estimate
        .unwrap();
    assert_eq!(
        sample
            .worked
            .iter()
            .find(|step| step.text_key == "per-arm")
            .unwrap()
            .result,
        1_411_200.0
    );
    assert_eq!(sample.answer, 29.0);
    let hll = source.load_level("flow-13").unwrap().spec.estimate.unwrap();
    assert_eq!(
        hll.worked
            .iter()
            .find(|step| step.text_key == "power-two")
            .unwrap()
            .result,
        16_384.0
    );
    assert!(1.04_f64 / 16_384.0_f64.sqrt() <= 0.01);
    assert!(1.04_f64 / 8_192.0_f64.sqrt() > 0.01);
    assert_eq!(hll.answer * 1024.0 * 8.0, 16_384.0 * 6.0);
}
