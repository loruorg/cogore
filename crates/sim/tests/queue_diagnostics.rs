#![cfg(feature = "queue-diagnostics")]
use cogore_content::LevelSpec;
use cogore_sim::{SimInput, Simulator};

fn input() -> SimInput {
    let level: LevelSpec = serde_json::from_str(include_str!(
        "../../../packages/content/levels/queue/queue-01.json"
    ))
    .unwrap();
    SimInput {
        seed: level.seed,
        level,
        board: serde_json::from_str(include_str!(
            "../../../packages/content/levels/queue/queue-01.ref.json"
        ))
        .unwrap(),
        options: Default::default(),
        answer: None,
        checkpoints: vec![],
        lab: None,
        par: None,
    }
}

#[test]
fn explicit_reserve_changes_only_storage_and_keeps_the_production_default() {
    let input = input();
    let sim = Simulator::default();
    let mut normal = sim.live_engine(&input).unwrap();
    let mut diagnostic = sim.diagnostic_queue_engine(&input, 65_536).unwrap();
    assert_eq!(normal.queue_flight_storage()[0], 4096);
    assert_eq!(diagnostic.queue_flight_storage()[0], 65_536);
    for _ in 0..input.level.time.ticks {
        normal.step(1).unwrap();
        diagnostic.step(1).unwrap();
    }
    assert_eq!(
        serde_json::to_value(normal.summary()).unwrap(),
        serde_json::to_value(diagnostic.summary()).unwrap()
    );
    assert_eq!(
        sim.live_engine(&input).unwrap().queue_flight_storage()[0],
        4096
    );
}

#[test]
fn diagnostic_reserve_rejects_excess_capacity_and_checkpoint_runs() {
    let mut input = input();
    let sim = Simulator::default();
    assert!(sim.diagnostic_queue_engine(&input, 65_537).is_err());
    input.checkpoints.push(cogore_content::BoardCheckpoint {
        tick: 50,
        board: input.board.clone(),
    });
    let error = sim.diagnostic_queue_engine(&input, 65_536).err().unwrap();
    assert!(error.to_string().contains("one fixed board"));
}
