use cogore_content::{Event, LevelSpec};
use cogore_sim::{Engine, PartState, SimInput, SimOptions, Simulator};
use serde_json::json;
use std::{fs, path::Path};

#[path = "support/power_domains.rs"]
mod fixtures;
use fixtures::{fail, input, recover, replay_input};

fn state(engine: &Engine, id: &str) -> PartState {
    let index = engine.part_ids().iter().position(|p| p == id).unwrap();
    engine.frame().parts[index].state
}
fn step_to(engine: &mut Engine, tick: u32) {
    while engine.tick() <= tick {
        engine.step(1).unwrap();
    }
}
#[test]
fn a_single_feed_failure_stops_nested_services_but_not_the_outside_client() {
    let mut input = input(false);
    input.level.events = vec![fail("feed-a", 1.0, 2.0)];
    let mut engine = Simulator::default().live_engine(&input).unwrap();
    step_to(&mut engine, 10);
    assert_eq!(state(&engine, "api"), PartState::Failed);
    assert_eq!(state(&engine, "db"), PartState::Failed);
    assert_ne!(state(&engine, "users"), PartState::Failed);
    step_to(&mut engine, 29);
    assert_eq!(state(&engine, "db"), PartState::Failed);
    step_to(&mut engine, 30);
    assert_ne!(state(&engine, "api"), PartState::Failed);
    assert_ne!(state(&engine, "db"), PartState::Failed);
}
#[test]
fn a_dual_feed_rack_stays_up_until_both_feeds_fail_and_recovers_on_the_first() {
    let mut input = input(true);
    input.level.events = vec![fail("feed-a", 1.0, 5.0), fail("feed-b", 2.0, 2.0)];
    let mut engine = Simulator::default().live_engine(&input).unwrap();
    step_to(&mut engine, 10);
    assert_ne!(state(&engine, "api"), PartState::Failed);
    step_to(&mut engine, 20);
    assert_eq!(state(&engine, "api"), PartState::Failed);
    step_to(&mut engine, 39);
    assert_eq!(state(&engine, "api"), PartState::Failed);
    step_to(&mut engine, 40);
    assert_ne!(state(&engine, "api"), PartState::Failed);
}
#[test]
fn feed_recovery_does_not_clear_a_separate_rack_failure() {
    let mut input = input(false);
    input.level.events = vec![
        fail("feed-a", 1.0, 7.0),
        fail("rack", 2.0, 3.0),
        recover("feed-a", 3.0),
    ];
    let mut engine = Simulator::default().live_engine(&input).unwrap();
    step_to(&mut engine, 30);
    assert_eq!(state(&engine, "api"), PartState::Failed);
    step_to(&mut engine, 50);
    assert_ne!(state(&engine, "api"), PartState::Failed);
}
#[test]
fn overlapping_feed_faults_keep_the_longer_outage_until_explicit_recovery() {
    let mut input = input(false);
    input.level.events = vec![
        fail("feed-a", 1.03, 6.0),
        fail("feed-a", 2.0, 0.5),
        recover("feed-a", 5.0),
    ];
    let mut engine = Simulator::default().live_engine(&input).unwrap();
    step_to(&mut engine, 10);
    assert_ne!(state(&engine, "api"), PartState::Failed);
    step_to(&mut engine, 11);
    assert_eq!(state(&engine, "api"), PartState::Failed);
    step_to(&mut engine, 49);
    assert_eq!(state(&engine, "api"), PartState::Failed);
    step_to(&mut engine, 50);
    assert_ne!(state(&engine, "api"), PartState::Failed);
}
#[cfg(feature = "replay-state")]
#[test]
fn replay_rebuilds_power_state_from_the_event_prefix_and_keeps_future_injections() {
    use cogore_sim::replay_codec::StateBuffer;
    let mut input = input(true);
    input.level.events = vec![fail("feed-a", 1.0, 7.0), fail("feed-b", 2.0, 5.0)];
    let sim = Simulator::default();
    let mut source = sim.live_engine(&input).unwrap();
    let mut target = sim.live_engine(&input).unwrap();
    step_to(&mut source, 25);
    step_to(&mut target, 25);
    let mut saved = StateBuffer::new(4_000_000).unwrap();
    source.save_replay_state([31; 32], &mut saved).unwrap();
    source.inject(recover("feed-b", 4.0)).unwrap();
    target.inject(recover("feed-b", 4.0)).unwrap();
    step_to(&mut target, 60);
    target
        .restore_replay_state([31; 32], saved.bytes(), saved.capacity())
        .unwrap();
    for _ in 0..70 {
        source.step(1).unwrap();
        target.step(1).unwrap();
        assert_eq!(source.frame(), target.frame());
        assert_eq!(source.visual_frame(), target.visual_frame());
    }
    assert_eq!(source.summary(), target.summary());
    let mut other = StateBuffer::new(saved.capacity()).unwrap();
    source.save_replay_state([31; 32], &mut saved).unwrap();
    target.save_replay_state([31; 32], &mut other).unwrap();
    assert!(
        saved.bytes() == other.bytes(),
        "restored power events changed state bytes"
    );
}

#[test]
fn one_live_feed_keeps_completed_and_partial_replay_progress() {
    let plain = replay_input();
    let mut fed = plain.clone();
    fed.level.events = vec![fail("feed-a", 0.0, 30.0)];
    let sim = Simulator::default();
    let mut baseline = sim.live_engine(&plain).unwrap();
    let mut power = sim.live_engine(&fed).unwrap();
    for tick in 0..40 {
        baseline.step(1).unwrap();
        power.step(1).unwrap();
        assert_eq!(baseline.frame(), power.frame(), "one-feed frame {tick}");
        assert_eq!(
            baseline.visual_frame(),
            power.visual_frame(),
            "one-feed visual {tick}"
        );
    }
    assert_eq!(baseline.summary().report, power.summary().report);
}
#[test]
fn loss_of_both_feeds_restarts_partial_and_complete_replay_once_per_outage() {
    for at in [1.0, 10.0] {
        let mut direct = replay_input();
        direct.level.events = vec![Event::Fail {
            at,
            part: Some("accounts".into()),
            zone: None,
            duration: Some(3.0),
        }];
        let mut fed = direct.clone();
        fed.level.events = vec![fail("feed-a", 0.0, 30.0), fail("feed-b", at, 3.0)];
        let sim = Simulator::default();
        let mut baseline = sim.live_engine(&direct).unwrap();
        let mut power = sim.live_engine(&fed).unwrap();
        for tick in 0..40 {
            baseline.step(1).unwrap();
            power.step(1).unwrap();
            assert_eq!(
                baseline.frame(),
                power.frame(),
                "fault at {at}, frame {tick}"
            );
            assert_eq!(
                baseline.visual_frame(),
                power.visual_frame(),
                "fault at {at}, visual {tick}"
            );
        }
        assert_eq!(baseline.summary().report, power.summary().report);
    }
}

#[test]
fn power_faults_stop_queue_log_derived_saga_and_scheduler_work_like_a_direct_fault() {
    let sim = Simulator::default();
    for (id, target) in [
        ("queue-08", "publisher"),
        ("queue-09", "history"),
        ("queue-09", "image-jobs"),
        ("queue-13", "coordinator"),
        ("queue-13", "charge"),
        ("queue-18", "clock-a"),
        ("queue-18", "effect"),
        ("store-24", "cdc"),
        ("store-24", "search"),
    ] {
        let mut root = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../packages/content/levels")
            .join(id.split('-').next().unwrap());
        // Retired levels (A.19) keep a frozen copy with the CLI fixtures.
        if !root.join(format!("{id}.json")).exists() {
            root = Path::new(env!("CARGO_MANIFEST_DIR"))
                .join("../cli/tests/fixtures/retired-levels/levels")
                .join(id.split('-').next().unwrap());
        }
        let mut level: LevelSpec =
            serde_json::from_slice(&fs::read(root.join(format!("{id}.json"))).unwrap()).unwrap();
        let mut board: cogore_content::BoardSnapshot =
            serde_json::from_slice(&fs::read(root.join(format!("{id}.ref.json"))).unwrap())
                .unwrap();
        board
            .parts
            .iter_mut()
            .find(|p| p.id == target)
            .unwrap()
            .parent = Some("test-rack".into());
        board.zones.extend(serde_json::from_value::<Vec<_>>(json!([
            {"id":"test-rack","type":"zone.rack","w":1000,"h":1000},
            {"id":"test-feed","type":"zone.power","w":1000,"h":1000,"props":{"feeds":["test-rack"]}}
        ])).unwrap());
        level.time.ticks = 40;
        level.time.tick_seconds = 1.0;
        level.given = board.clone();
        level.events = vec![Event::Fail {
            at: 2.0,
            part: Some(target.into()),
            zone: None,
            duration: Some(3.0),
        }];
        let direct = SimInput {
            seed: level.seed,
            level,
            board,
            options: SimOptions {
                visual: true,
                timeline: true,
                stop_on_fail: false,
                ..Default::default()
            },
            answer: None,
            checkpoints: vec![],
            lab: None,
            par: None,
        };
        let mut fed = direct.clone();
        fed.level.events = vec![fail("test-feed", 2.0, 3.0)];
        let mut baseline = sim.live_engine(&direct).unwrap();
        let mut power = sim.live_engine(&fed).unwrap();
        for tick in 0..40 {
            baseline.step(1).unwrap();
            power.step(1).unwrap();
            assert_eq!(
                baseline.frame(),
                power.frame(),
                "{id}/{target}: frame {tick}"
            );
            assert_eq!(
                baseline.visual_frame(),
                power.visual_frame(),
                "{id}/{target}: visual {tick}"
            );
        }
        assert_eq!(
            baseline.summary().report,
            power.summary().report,
            "{id}/{target}: report"
        );
    }
}

#[cfg(feature = "replay-state")]
#[test]
fn moving_a_consumer_into_a_failed_rack_restarts_replay_and_survives_state_restore() {
    use cogore_content::{BoardCheckpoint, LevelType};
    use cogore_sim::replay_codec::StateBuffer;
    let mut input = replay_input();
    input.level.level_type = LevelType::Survive;
    input.level.survive = Some(serde_json::from_value(json!({
        "requiredSloFraction": 0.0,
        "waves": [{"at":0.0,"duration":40.0,"rateFactor":1.0,"budgetGrant":0.0,"buildSeconds":10.0,"events":[]}]
    })).unwrap());
    let consumer = input
        .board
        .parts
        .iter_mut()
        .find(|p| p.id == "accounts")
        .unwrap();
    consumer.parent = None;
    consumer.locked = false;
    input.level.given = input.board.clone();
    let mut moved = input.board.clone();
    moved
        .parts
        .iter_mut()
        .find(|p| p.id == "accounts")
        .unwrap()
        .parent = Some("rack".into());
    input.checkpoints = vec![
        BoardCheckpoint {
            tick: 2,
            board: moved,
        },
        BoardCheckpoint {
            tick: 5,
            board: input.board.clone(),
        },
    ];
    input.level.events = vec![fail("feed-a", 0.0, 30.0), fail("feed-b", 0.0, 30.0)];
    let mut direct = input.clone();
    direct.level.events = vec![Event::Fail {
        at: 2.0,
        part: Some("accounts".into()),
        zone: None,
        duration: Some(3.0),
    }];
    let sim = Simulator::default();
    let mut baseline = sim.live_engine(&direct).unwrap();
    let mut power = sim.live_engine(&input).unwrap();
    let mut restored: Option<Engine> = None;
    for tick in 0..40 {
        baseline.step(1).unwrap();
        power.step(1).unwrap();
        assert_eq!(baseline.frame(), power.frame(), "checkpoint frame {tick}");
        if let Some(restored) = &mut restored {
            restored.step(1).unwrap();
            assert_eq!(
                power.frame(),
                restored.frame(),
                "restored checkpoint frame {tick}"
            );
            assert_eq!(
                power.visual_frame(),
                restored.visual_frame(),
                "restored checkpoint visual {tick}"
            );
        }
        if tick == 3 {
            let mut saved = StateBuffer::new(4_000_000).unwrap();
            power.save_replay_state([41; 32], &mut saved).unwrap();
            restored = Some(
                sim.engine_from_replay_state(
                    &input,
                    &[],
                    [41; 32],
                    saved.bytes(),
                    saved.capacity(),
                )
                .unwrap(),
            );
        }
    }
    assert_eq!(power.summary().report, baseline.summary().report);
    assert_eq!(power.summary(), restored.unwrap().summary());
}
