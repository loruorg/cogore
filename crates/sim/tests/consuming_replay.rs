use cogore_content::{BoardSnapshot, Event, LevelSpec};
use cogore_sim::{SimInput, SimOptions, Simulator};
use serde_json::Value;

fn source(survive: bool) -> SimInput {
    let path = if survive { "signal-20" } else { "signal-01" };
    let base = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../packages/content/levels/signal");
    let level: LevelSpec =
        serde_json::from_slice(&std::fs::read(base.join(format!("{path}.json"))).unwrap()).unwrap();
    let board: BoardSnapshot =
        serde_json::from_slice(&std::fs::read(base.join(format!("{path}.ref.json"))).unwrap())
            .unwrap();
    let checkpoints = if survive {
        let choices: Value = serde_json::from_slice(
            &std::fs::read(base.join(format!("{path}.ref.run.json"))).unwrap(),
        )
        .unwrap();
        serde_json::from_value(choices["checkpoints"].clone()).unwrap()
    } else {
        vec![]
    };
    SimInput {
        seed: level.seed,
        level,
        board,
        checkpoints,
        options: SimOptions {
            visual: true,
            ..Default::default()
        },
        answer: None,
        lab: None,
        par: None,
    }
}

#[test]
fn consuming_scrub_restores_injected_events_checkpoints_hashes_and_future_steps() {
    for survive in [false, true] {
        let input = source(survive);
        let mut engine = Simulator::default().engine(&input).unwrap();
        engine.live_mode();
        engine.step(2).unwrap();
        engine
            .inject(Event::LinkLatency {
                at: 0.3,
                connection: input.board.connections[0].id.clone(),
                ms: 200.0,
                duration: Some(2.0),
            })
            .unwrap();
        engine.step(if survive { 850 } else { 100 }).unwrap();
        let saved_tick = engine.tick();
        let saved = serde_json::to_value(engine.output()).unwrap();
        let expected_frame = engine.snapshot_at(1).unwrap();
        let mut expected = Simulator::default().engine(&input).unwrap();
        expected.live_mode();
        expected
            .inject(Event::LinkLatency {
                at: 0.3,
                connection: input.board.connections[0].id.clone(),
                ms: 200.0,
                duration: Some(2.0),
            })
            .unwrap();
        expected.step(saved_tick).unwrap();
        let plan = engine.into_replay_plan();
        let mut density = Vec::new();
        assert_eq!(
            plan.snapshot_with_densities(1, &mut density).unwrap(),
            expected_frame
        );
        assert!(
            plan.snapshot_with_densities(saved_tick, &mut density)
                .is_err()
        );
        let mut restored = plan.restore().unwrap();
        assert_eq!(restored.tick(), saved_tick);
        assert_eq!(serde_json::to_value(restored.output()).unwrap(), saved);
        restored.step(10).unwrap();
        expected.step(10).unwrap();
        assert_eq!(
            serde_json::to_value(restored.output()).unwrap(),
            serde_json::to_value(expected.output()).unwrap()
        );
        assert_eq!(restored.frame(), expected.frame());
        assert_eq!(restored.visual_frame(), expected.visual_frame());
    }
}

#[test]
fn repeated_steps_past_a_failed_target_restore_the_full_saved_cursor() {
    let mut input = source(false);
    input.options.stop_on_fail = true;
    input.level.targets[0].max = Some(0.0);
    let mut engine = Simulator::default().engine(&input).unwrap();
    engine.live_mode();
    for _ in 0..20 {
        engine.step(1).unwrap();
    }
    assert_eq!(engine.tick(), 20);
    let expected = serde_json::to_value(engine.output()).unwrap();
    let plan = engine.into_replay_plan();
    let mut densities = Vec::new();
    plan.snapshot_with_densities(3, &mut densities).unwrap();
    let mut restored = plan.restore().unwrap();
    assert_eq!(restored.tick(), 20);
    assert_eq!(serde_json::to_value(restored.output()).unwrap(), expected);
    restored.step(1).unwrap();
    let mut original = Simulator::default().engine(&input).unwrap();
    original.live_mode();
    for _ in 0..21 {
        original.step(1).unwrap();
    }
    assert_eq!(
        serde_json::to_value(restored.output()).unwrap(),
        serde_json::to_value(original.output()).unwrap()
    );
}
