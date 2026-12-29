use cogore_cli::{math, source::Source, verify};
use cogore_content::PlayerAnswer;
use cogore_sim::{SimInput, SimOptions};
use std::path::PathBuf;

fn source() -> Source {
    Source::load(&PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..")).unwrap()
}

#[test]
fn guard_puzzles_have_complete_local_design_and_text_proof() {
    let source = source();
    for id in ["guard-15", "guard-17"] {
        let level = source.load_level(id).unwrap();
        source.text(&level, "en").unwrap();
        math::validate(&level.spec).unwrap();
        let proof = verify::validate_level_runs(&source, &level)
            .unwrap_or_else(|error| panic!("{id}: {error}"));
        assert_eq!(proof.reference.report.stars, 3, "{id}");
        assert!(!proof.naive.report.pass && !proof.blank.report.pass, "{id}");
        assert!(proof.margins.iter().all(|margin| margin.pass), "{id}");
        assert!(proof.alternatives.iter().all(|run| run.report.pass), "{id}");
    }
}

#[test]
fn blue_green_switch_keeps_readiness_detection_and_rollback_in_order() {
    let source = source();
    let level = source.load_level("guard-15").unwrap();
    let solution = &level.spec.order_puzzle.as_ref().unwrap().solution;
    assert_eq!(
        solution,
        &[
            "deploy-green",
            "check-green",
            "switch-green",
            "detect-errors",
            "switch-blue",
            "drain-green",
        ]
    );
    let sim = verify::simulator(&source, &level.spec).unwrap();
    for index in 0..solution.len() - 1 {
        let mut steps = solution.clone();
        steps.swap(index, index + 1);
        let output = sim
            .run(&SimInput {
                level: level.spec.clone(),
                board: level.spec.given.clone(),
                seed: level.spec.seed,
                options: SimOptions::default(),
                answer: Some(PlayerAnswer::Order { steps }),
                checkpoints: vec![],
                lab: None,
                par: None,
            })
            .unwrap();
        assert!(!output.report.pass, "adjacent swap {index}");
        assert!(output.report.targets.iter().all(|target| target.pass));
        assert!(
            output
                .report
                .limits
                .iter()
                .any(|limit| { !limit.pass && limit.text_key == "sim.answer.incorrect" })
        );
    }
}

#[test]
fn availability_math_uses_the_full_independent_chain_and_minutes() {
    let source = source();
    let level = source.load_level("guard-17").unwrap();
    let puzzle = level.spec.estimate.as_ref().unwrap();
    let expected = 30.0 * 24.0 * 60.0 * (1.0 - 0.9995_f64.powi(4));
    assert!((puzzle.answer - expected).abs() < 1e-9);
    let single = puzzle
        .worked
        .iter()
        .find(|step| step.text_key == "single-downtime")
        .unwrap();
    assert!((single.result - 21.6).abs() < 1e-9);
    let availability = puzzle
        .worked
        .iter()
        .find(|step| step.text_key == "chain-availability")
        .unwrap();
    assert!((availability.result - 0.998_001_499_500_062_6).abs() < 1e-12);
    let sim = verify::simulator(&source, &level.spec).unwrap();
    for (value, unit, pass, stars) in [
        (86.34, "minutes", true, 3),
        (21.6, "minutes", false, 0),
        (expected, "seconds", false, 0),
    ] {
        let output = sim
            .run(&SimInput {
                level: level.spec.clone(),
                board: level.spec.given.clone(),
                seed: level.spec.seed,
                options: SimOptions::default(),
                answer: Some(PlayerAnswer::Estimate {
                    value,
                    unit: unit.into(),
                }),
                checkpoints: vec![],
                lab: None,
                par: None,
            })
            .unwrap();
        assert_eq!(output.report.pass, pass, "{value} {unit}");
        assert_eq!(output.report.stars, stars, "{value} {unit}");
        assert!(output.report.targets.iter().all(|target| target.pass));
    }
}

#[test]
fn bounded_retries_recover_the_cut_and_charge_real_work_and_delay() {
    let source = source();
    let level = source.load_level("guard-02").unwrap();
    source.text(&level, "en").unwrap();
    let proof = verify::validate_level_runs(&source, &level).unwrap();
    assert_eq!(proof.reference.report.stars, 3);
    assert!(proof.margins.iter().all(|margin| margin.pass));
    assert!(!proof.naive.report.pass && !proof.blank.report.pass);
    assert_eq!(proof.naive.report.classes[0].errors, 400.0);
    for output in std::iter::once(&proof.reference).chain(&proof.alternatives) {
        let class = &output.report.classes[0];
        assert_eq!(class.requests, 10_000.0);
        assert_eq!(class.served, 10_000.0);
        assert_eq!(class.errors, 0.0);
        assert!(class.retries >= 400.0 && class.retries <= 1_200.0);
        // Requests enter throughout the outage. Their wait is not the full cut duration.
        assert!(class.p99_ms > class.p50_ms + 150.0 && class.p99_ms < 1_500.0);
        assert!(output.report.cost_usd_month > 0.0);
        assert!(output.report.targets.iter().all(|target| target.pass));
    }
    let mut rapid = source.load_board(&level, &level.spec.reference).unwrap();
    rapid.connections[0].backoff = level.spec.given.connections[0].backoff.clone();
    rapid.connections[0].jitter = 0.0;
    let output = verify::simulator(&source, &level.spec)
        .unwrap()
        .run(&SimInput {
            level: level.spec.clone(),
            board: rapid,
            seed: level.spec.seed,
            options: SimOptions::default(),
            answer: None,
            checkpoints: vec![],
            lab: None,
            par: Some(proof.par),
        })
        .unwrap();
    assert!(!output.report.pass);
    assert!(output.report.classes[0].errors > 0.0);
    assert!(output.report.classes[0].retries > 0.0);
}
