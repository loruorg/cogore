use cogore_content::{BoardSnapshot, LevelSpec, ParValues, PropertyValue};
use cogore_sim::{SimInput, SimOptions, Simulator, verify};

fn level() -> LevelSpec {
    serde_json::from_str(include_str!(
        "../../../packages/content/levels/signal/signal-01.json"
    ))
    .unwrap()
}
fn reference() -> BoardSnapshot {
    serde_json::from_str(include_str!(
        "../../../packages/content/levels/signal/signal-01.ref.json"
    ))
    .unwrap()
}
fn input(board: BoardSnapshot) -> SimInput {
    let level = level();
    let seed = level.seed;
    SimInput {
        level,
        board,
        seed,
        options: SimOptions::default(),
        answer: None,
        checkpoints: vec![],
        lab: None,
        par: None,
    }
}

#[test]
fn signal_reference_and_second_design_pass_with_margin() {
    for board in [
        reference(),
        serde_json::from_str(include_str!(
            "../../../packages/content/levels/signal/signal-01.alt.json"
        ))
        .unwrap(),
    ] {
        let output = Simulator::default().run(&input(board)).unwrap();
        assert!(output.report.pass, "{:#?}", output.report);
        assert!(output.report.p99_ms <= 180.0);
        assert!(output.report.classes[0].error_rate <= 0.0009);
        assert_eq!(output.report.cost_usd_month, 16.0);
        assert_eq!(output.report.parts, 1);
        assert_eq!(output.timeline.frames.len(), 600);
    }
}

#[test]
fn naive_and_blank_fail_for_real_reasons() {
    let naive: BoardSnapshot = serde_json::from_str(include_str!(
        "../../../packages/content/levels/signal/signal-01.naive.json"
    ))
    .unwrap();
    let result = Simulator::default().run(&input(naive)).unwrap();
    assert!(!result.report.pass);
    assert!(result.report.p99_ms > 200.0);
    assert!(
        result
            .postmortem
            .iter()
            .any(|step| step.part_id.as_deref() == Some("db") && step.metric == "cpu")
    );
    let blank = Simulator::default()
        .run(&input(BoardSnapshot::default()))
        .unwrap();
    assert!(!blank.report.pass);
    assert!(blank.report.limits.iter().any(|limit| !limit.pass));
}

#[test]
fn scores_need_trusted_par_and_tier_three_hints_cap_stars() {
    let mut input = input(reference());
    let simulator = Simulator::default();
    let measured = simulator.run(&input).unwrap();
    assert_eq!(measured.report.stars, 1);
    assert_eq!(measured.report.composite_score, 0);
    input.par = Some(ParValues {
        cost_usd_month: measured.report.cost_usd_month,
        p99_ms: measured.report.p99_ms,
        parts: measured.report.parts,
    });
    let scored = simulator.run(&input).unwrap();
    assert_eq!(scored.report.stars, 3);
    assert_eq!(scored.report.composite_score, 667);
    input.options.hint_tier = 3;
    assert_eq!(simulator.run(&input).unwrap().report.stars, 2);
}

#[test]
fn hashes_match_on_repeat_and_on_board_permutations() {
    let mut input = input(reference());
    input.options.timeline = false;
    let simulator = Simulator::default();
    let first = simulator.run(&input).unwrap();
    assert_eq!(first.hash, simulator.run(&input).unwrap().hash);
    input.board.parts.reverse();
    input.board.connections.reverse();
    input.board.zones.reverse();
    assert_eq!(first.hash, simulator.run(&input).unwrap().hash);
    assert!(verify(&input, &first.report).accepted);
    let mut false_claim = first.report.clone();
    false_claim.p99_ms = 0.0;
    assert!(!verify(&input, &false_claim).accepted);
}

#[test]
fn cutting_a_real_trace_breaks_the_reference() {
    let mut board = reference();
    board
        .connections
        .iter_mut()
        .find(|link| link.id == "users-api")
        .unwrap()
        .cut = true;
    let output = Simulator::default().run(&input(board)).unwrap();
    assert!(!output.report.pass);
    assert_eq!(output.report.classes[0].error_rate, 1.0);
}

#[test]
fn cache_capacity_is_not_a_cosmetic_setting() {
    let mut board = reference();
    board
        .parts
        .iter_mut()
        .find(|part| part.id == "cache")
        .unwrap()
        .props
        .insert("sizeGb".into(), PropertyValue::Number(0.001));
    let small = Simulator::default().run(&input(board)).unwrap();
    let large = Simulator::default().run(&input(reference())).unwrap();
    let db = small
        .timeline
        .part_ids
        .iter()
        .position(|id| id == "db")
        .unwrap();
    assert!(small.timeline.frames[100].parts[db].cpu > large.timeline.frames[100].parts[db].cpu);
    assert!(small.report.p99_ms >= large.report.p99_ms);
}

#[test]
fn fixed_measurements_cannot_be_changed_on_new_or_given_parts() {
    let simulator = Simulator::default();
    for (id, key, value) in [("api", "cpuMs", 0.001), ("cache", "keyOverheadBytes", 1.0)] {
        let mut board = reference();
        board
            .parts
            .iter_mut()
            .find(|part| part.id == id)
            .unwrap()
            .props
            .insert(key.into(), PropertyValue::Number(value));
        let result = simulator.validate_board(&level(), &board);
        assert!(!result.valid, "accepted changed measurement {id}.{key}");
    }
    assert!(
        simulator.validate_board(&level(), &reference()).valid,
        "The measured DB capacity in the given board must be accepted."
    );
}

#[test]
fn a_disconnected_database_cannot_pass() {
    let mut board = reference();
    board.connections.retain(|link| link.to.node != "db");
    let output = Simulator::default().run(&input(board)).unwrap();
    assert!(!output.report.pass);
    assert!(
        output
            .report
            .limits
            .iter()
            .any(|limit| !limit.pass && limit.part_ids.contains(&"db".into()))
    );
}

#[test]
fn visuals_have_a_budget_and_do_not_change_measured_results() {
    let simulator = Simulator::default();
    let mut input = input(reference());
    let plain = simulator.run(&input).unwrap();
    input.options.visual = true;
    let shown = simulator.run(&input).unwrap();
    assert_eq!(
        serde_json::to_value(&plain.report).unwrap(),
        serde_json::to_value(&shown.report).unwrap()
    );
    let visual = shown.visual.unwrap();
    assert!(!visual.pulses.is_empty());
    assert!(!visual.densities.is_empty());
    assert!(visual.pulses.iter().any(|pulse| {
        pulse.dir == cogore_sim::PulseDirection::Response
            && pulse.t0 >= (pulse.tick + 1) as f64 * input.level.time.tick_seconds
    }));
    for tick in 0..input.level.time.ticks {
        let end = (tick + 1) as f64 * input.level.time.tick_seconds;
        let pending = visual
            .pulses
            .iter()
            .filter(|pulse| pulse.tick <= tick && pulse.t0 >= end)
            .count();
        assert!(pending <= cogore_sim::visual::packet::MAX_PULSES);
    }
    for second in 0..60 {
        let pulses: Vec<_> = visual
            .pulses
            .iter()
            .filter(|pulse| {
                // C-09 charges marks when emitted. A response can start in a
                // later display window, after its measured transport delay.
                let emitted_at = pulse.tick as f64 * input.level.time.tick_seconds;
                emitted_at >= second as f64 && emitted_at < (second + 1) as f64
            })
            .collect();
        assert!(pulses.len() <= 1200);
        for connection in 0..input.board.connections.len() {
            assert!(
                pulses
                    .iter()
                    .filter(|pulse| pulse.connection == connection as u16)
                    .count()
                    <= 24
            );
        }
    }
}
