#[path = "../benches/support/mod.rs"]
mod support;

use cogore_sim::Simulator;
use std::{hint::black_box, time::Instant};

fn main() {
    let simulator = Simulator::default();
    let input = support::input(60, false);
    let mut times = vec![];
    for _ in 0..20 {
        let start = Instant::now();
        black_box(simulator.run(&input).unwrap());
        times.push(start.elapsed().as_secs_f64() * 1000.0);
    }
    times.sort_by(f64::total_cmp);
    let mut input = support::input(300, false);
    input.level.time.ticks = 10_000;
    input.options.visual = true;
    let mut engine = simulator.engine(&input).unwrap();
    engine.live_mode();
    let start = Instant::now();
    engine.step(1_000).unwrap();
    println!(
        "{{\"full60PartsMedianMs\":{},\"live300PartsMeanTickMs\":{}}}",
        times[times.len() / 2],
        start.elapsed().as_secs_f64()
    );
}
