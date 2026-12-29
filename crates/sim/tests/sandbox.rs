use cogore_content::{BoardSnapshot, LevelSpec, LevelType};
use cogore_sim::{SimInput, SimOptions, Simulator};
fn input() -> SimInput {
    let mut level: LevelSpec = serde_json::from_str(include_str!(
        "../../../packages/content/levels/signal/signal-01.json"
    ))
    .unwrap();
    let board: BoardSnapshot = serde_json::from_value(serde_json::json!({
        "parts": [{"id":"users","type":"client.web"},{"id":"api","type":"svc.api.fast"}],
        "connections": [{"id":"users-api","from":{"node":"users","port":"out"},"to":{"node":"api","port":"in"},"protocol":"http2"}]
    })).unwrap();
    level.level_type = LevelType::Build;
    level.given = BoardSnapshot::default();
    level.targets.clear();
    level.traffic.classes[0].rate.base = 100.0;
    level.limits = Default::default();
    level.limits.max_parts = Some(100);
    level.limits.budget_usd_per_month = Some(1000.0);
    SimInput {
        seed: level.seed,
        level,
        board,
        options: SimOptions {
            sandbox: true,
            ..Default::default()
        },
        answer: None,
        checkpoints: vec![],
        lab: None,
        par: None,
    }
}
#[test]
fn free_board_uses_current_sources_and_empty_baseline_without_rank_awards() {
    let sim = Simulator::default();
    let input = input();
    let output = sim.run(&input).unwrap();
    assert!(output.report.pass, "{:?}", output.report);
    assert!(output.report.targets.is_empty());
    assert_eq!(output.report.stars, 0);
    assert!(!sim.verify(&input, &output.report).unwrap().accepted);
    assert!(!cogore_sim::verify(&input, &output.report).accepted);
    let mut authored = input.clone();
    authored.options.sandbox = false;
    assert!(sim.run(&authored).is_err());
    let mut constrained = input;
    constrained.level.limits.max_parts = Some(1);
    assert!(
        sim.run(&constrained)
            .unwrap()
            .report
            .limits
            .iter()
            .any(|limit| !limit.pass && limit.text_key == "sim.limit.parts")
    );
}
#[test]
fn sandbox_still_checks_numbers_sources_and_fixed_board_data() {
    let sim = Simulator::default();
    let mut wrong = input();
    wrong.level.traffic.classes[0].rate.base = -1.0;
    assert!(sim.run(&wrong).is_err());
    let mut wrong = input();
    wrong.level.traffic.classes[0].from = "missing".into();
    assert!(sim.run(&wrong).is_err());
    let mut wrong = input();
    wrong.board.parts[0].x = f64::NAN;
    assert!(sim.run(&wrong).is_err());
    let mut wrong = input();
    wrong.level.time.tick_seconds = 0.0;
    assert!(sim.run(&wrong).is_err());
}

#[test]
fn sandbox_edits_have_an_engine_lower_bound_from_the_empty_given_board() {
    let sim = Simulator::default();
    let mut request = input();
    request.level.limits.max_edits = Some(1);
    request.options.edits = Some(0);
    let output = sim.run(&request).unwrap();
    assert!(output.report.edits.unwrap() > 1);
    assert!(
        output
            .report
            .limits
            .iter()
            .any(|limit| !limit.pass && limit.text_key == "sim.limit.edits")
    );
}
