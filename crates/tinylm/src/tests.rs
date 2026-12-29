use super::*;

fn fixture() -> Trainer {
    let c = Config {
        width: 32,
        layers: 2,
        heads: 4,
        context: 16,
        batch: 4,
        rate: 0.008,
        warmup: 5,
        decay: 0.1,
        seed: 42,
    };
    let corpus = format!(
        "learning from a sequence of letters.\n{}",
        "the other text. ".repeat(600)
    );
    Trainer::new(c, corpus.as_bytes()).unwrap()
}

#[test]
fn every_parameter_group_matches_central_differences() {
    let mut m = fixture();
    // Use identical examples so the loss and the adjoints have the same denominator.
    for _ in 0..m.config.batch {
        m.sequence(0, true);
    }
    let d = m.config.width;
    let mut rng = Random(913);
    for i in 0..m.groups().count() {
        // The combined projections have independent query, key, value, gate and up groups.
        let parts = match i.checked_sub(1).map(|j| j % 4) {
            Some(0) => 3,
            Some(2) => 2,
            _ => 1,
        };
        for part in 0..parts {
            let len = m.groups().nth(i).unwrap().grad.len();
            let stride = if parts == 2 { 2 * d } else { d };
            let mut direction = vec![0.; len];
            for (j, v) in direction.iter_mut().enumerate() {
                if j / stride % parts == part {
                    *v = rng.unit() * 2. - 1.;
                }
            }
            let group = m.groups().nth(i).unwrap();
            let exact = dot(&direction, &group.grad);
            let original = group.weight.clone();
            let mut loss = |delta: f32| {
                let group = m.groups().nth(i).unwrap();
                group.weight.copy_from_slice(&original);
                add(&mut group.weight, &direction, delta);
                m.sequence(0, true)
            };
            let eps = 0.0005;
            let numeric = (loss(eps) - loss(-eps)) / (2. * eps);
            m.groups().nth(i).unwrap().weight = original;
            assert!(
                (numeric - exact).abs() < 0.0015 + 0.01 * exact.abs(),
                "{i}.{part}: numeric {numeric}, backprop {exact}"
            );
            for g in m.groups() {
                g.grad.fill(0.);
            }
            for _ in 0..m.config.batch {
                m.sequence(0, true);
            }
        }
    }
}

#[test]
fn preview_and_validation_do_not_affect_training() {
    let mut a = fixture();
    let mut b = fixture();
    for _ in 0..3 {
        assert_eq!(a.advance().to_bits(), b.advance().to_bits());
        a.sample(b"the ", 0.8, 4, 12);
    }
    a.validate();
    assert_eq!(a.advance().to_bits(), b.advance().to_bits());
    assert_eq!(a.norm, b.norm);
}

#[test]
fn cost_counts_all_weights_and_fits_the_budget() {
    let mut m = fixture();
    let c = m.config;
    assert_eq!(
        m.groups().map(|g| g.weight.len()).sum::<usize>(),
        c.parameters()
    );
    let cost = 6 * c.batch * c.context * (c.parameters() + c.layers * c.width * (c.context + 1));
    assert!(c.steps() * cost <= BUDGET as usize && (c.steps() + 1) * cost > BUDGET as usize);
    assert!(Config { width: 128, ..c }.steps() < c.steps() / 10);
    assert!(!Config { seed: 0, ..c }.valid());
}
