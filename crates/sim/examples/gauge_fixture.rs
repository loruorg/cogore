//! Exact native input/output for the C-12 real-worker test.
use cogore_content::{AutoOrNumber, BoardSnapshot, LevelSpec};
use cogore_sim::{SimInput, SimOptions, Simulator};

fn main() {
    let mut level: LevelSpec = serde_json::from_str(include_str!(
        "../../../packages/content/levels/signal/signal-01.json"
    ))
    .unwrap();
    let mut board: BoardSnapshot = serde_json::from_str(include_str!(
        "../../../packages/content/levels/signal/signal-01.ref.json"
    ))
    .unwrap();
    level.time.ticks = 60;
    level.traffic.classes[0].rate.base = 1.0;
    level.limits = Default::default();
    for connection in &mut board.connections {
        connection.latency = AutoOrNumber::Number(0.00008);
    }
    board.connections[0].bandwidth = AutoOrNumber::Number(1000.0);
    level.given = board.clone();
    let input = SimInput {
        seed: level.seed,
        level,
        board,
        options: SimOptions {
            visual: true,
            ..Default::default()
        },
        answer: None,
        checkpoints: vec![],
        lab: None,
        par: None,
    };
    let simulator = Simulator::default();
    let mut engine = simulator.live_engine(&input).unwrap();
    engine.step(1).unwrap();
    let first = engine.frame().clone();
    for _ in 1..input.level.time.ticks {
        engine.step(1).unwrap();
    }
    println!(
        "{}",
        serde_json::json!({
            "input": input,
            "firstFrame": first,
            "summary": engine.summary(),
            "displayVersion": cogore_sim::visual::packet::VERSION,
        })
    );
}
