mod support;

use cogore_sim::Simulator;
use criterion::{Criterion, criterion_group, criterion_main};
use std::hint::black_box;

fn benchmarks(c: &mut Criterion) {
    let simulator = Simulator::default();
    let input = support::input(60, false);
    c.bench_function("full_run_60_parts_600_ticks_k48", |b| {
        b.iter(|| black_box(simulator.run(black_box(&input)).unwrap()));
    });
    let mut live = support::input(300, false);
    live.level.time.ticks = 100_000;
    live.options.visual = true;
    c.bench_function("live_tick_300_parts_k48", |b| {
        let mut engine = simulator.engine(&live).unwrap();
        engine.live_mode();
        b.iter(|| {
            if engine.complete() {
                engine = simulator.engine(&live).unwrap();
                engine.live_mode();
            }
            black_box(engine.step(1).unwrap());
        });
    });
}
criterion_group!(benches, benchmarks);
criterion_main!(benches);
