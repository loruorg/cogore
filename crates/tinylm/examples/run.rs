use cogore_tinylm::{Config, Trainer};
use std::{env, fs, time::Instant};
fn main() {
    let args: Vec<_> = env::args().skip(1).collect();
    let n = |i: usize| args[i].parse::<usize>().unwrap();
    let config = Config {
        width: n(1),
        layers: n(2),
        heads: n(3),
        context: n(4),
        batch: n(5),
        rate: args[6].parse().unwrap(),
        warmup: n(7),
        decay: args[8].parse().unwrap(),
        seed: args[9].parse().unwrap(),
    };
    let mut model = Trainer::new(config, &fs::read(&args[0]).unwrap()).unwrap();
    let steps = args.get(10).map_or(config.steps(), |v| v.parse().unwrap());
    let now = Instant::now();
    let mut loss = 0.;
    let mut worst = 0.0_f32;
    for _ in 0..steps {
        loss = model.advance();
        worst = worst.max(loss);
    }
    let score = model.validate();
    let sample = String::from_utf8(model.sample(b"the ", 0.65, 37, 60)).unwrap();
    println!(
        "{} {} {} {} {} {} {} {} {:.3} {} the {}",
        loss.to_bits(),
        model.norm.to_bits(),
        model.rate.to_bits(),
        score.to_bits(),
        score,
        steps,
        config.parameters(),
        worst,
        now.elapsed().as_secs_f32(),
        args[1..10].join("/"),
        sample
    );
}
