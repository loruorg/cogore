use cogore_content::{BoardCheckpoint, LevelSpec, LevelType, PropertyValue};
use cogore_sim::{SimInput, SimOptions, Simulator};

fn input() -> SimInput {
    let mut level: LevelSpec = serde_json::from_str(include_str!(
        "../../../packages/content/levels/quorum/quorum-08.json"
    ))
    .unwrap();
    level.time.ticks = 20;
    let board = serde_json::from_str(include_str!(
        "../../../packages/content/levels/quorum/quorum-08.ref.json"
    ))
    .unwrap();
    SimInput {
        seed: level.seed,
        level,
        board,
        options: SimOptions {
            timeline: false,
            ..Default::default()
        },
        answer: None,
        checkpoints: vec![],
        lab: None,
        par: None,
    }
}

fn bypass(run: &mut SimInput) {
    run.board
        .parts
        .iter_mut()
        .find(|part| part.id == "db")
        .unwrap()
        .props
        .insert("readYourWrites".into(), PropertyValue::Bool(true));
}

fn policy_failed(output: &cogore_sim::SimOutput) -> bool {
    !output.report.pass
        && output.report.limits.iter().any(|limit| {
            limit.text_key == "sim.limit.tuneControls" && !limit.pass && limit.part_ids == ["db"]
        })
}

#[test]
fn sandbox_mode_keeps_the_authored_policy_anchor() {
    let sim = Simulator::default();
    for sandbox in [false, true] {
        let mut run = input();
        run.options.sandbox = sandbox;
        bypass(&mut run);
        assert!(policy_failed(&sim.run(&run).unwrap()));
    }
}

#[test]
fn replay_does_not_clear_a_failed_policy_or_change_the_live_report() {
    let sim = Simulator::default();
    let mut run = input();
    bypass(&mut run);
    let mut engine = sim.engine(&run).unwrap();
    engine.step(run.level.time.ticks).unwrap();
    let before = engine.output();
    assert!(policy_failed(&before));
    let mut rates = vec![];
    for tick in [0, 7, 19] {
        let frame = engine.snapshot_at(tick).unwrap();
        let measured = engine.snapshot_with_densities(tick, &mut rates).unwrap();
        assert_eq!(frame, measured);
        assert_eq!(frame.tick, tick);
        assert!(policy_failed(&engine.output()));
    }
    assert_eq!(before.hash, engine.output().hash);
    assert_eq!(before.report, engine.output().report);
}

#[test]
fn tune_checkpoints_cannot_change_unlisted_settings_after_start() {
    let sim = Simulator::default();
    for tick in [0, 1, 19] {
        let mut run = input();
        let mut changed = run.clone();
        bypass(&mut changed);
        run.checkpoints.push(BoardCheckpoint {
            tick,
            board: changed.board,
        });
        let error = match sim.engine(&run) {
            Ok(_) => panic!("Tune accepted a checkpoint at {tick}"),
            Err(error) => error.to_string(),
        };
        assert!(error.contains("build window"), "{error}");
    }
}

#[test]
fn a_survive_payload_cannot_add_build_windows_to_a_tune_policy() {
    let sim = Simulator::default();
    let survive: LevelSpec = serde_json::from_str(include_str!(
        "../../../packages/content/levels/signal/signal-20.json"
    ))
    .unwrap();
    for level_type in [LevelType::Tune, LevelType::Survive] {
        let mut run = input();
        run.level.level_type = level_type;
        run.level.survive = survive.survive.clone();
        assert!(sim.run(&run).is_err());
    }
}

#[test]
fn removing_the_optional_field_keeps_the_old_serialized_input() {
    let level: LevelSpec = serde_json::from_str(include_str!(
        "../../cli/tests/fixtures/retired-levels/levels/wire/wire-03.json"
    ))
    .unwrap();
    let value = serde_json::to_value(&level).unwrap();
    assert!(value.get("tuneControls").is_none());
    let mut explicit_null = value.clone();
    explicit_null["tuneControls"] = serde_json::Value::Null;
    let parsed: LevelSpec = serde_json::from_value(explicit_null).unwrap();
    assert_eq!(serde_json::to_value(parsed).unwrap(), value);
}
