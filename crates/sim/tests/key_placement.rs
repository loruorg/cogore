use cogore_content::{LevelSpec, Metric, PropertyValue};
use cogore_sim::{SimInput, SimOptions, Simulator};

fn input() -> SimInput {
    let mut level: LevelSpec =
        serde_json::from_str(include_str!("fixtures/key-placement/level.json")).unwrap();
    // The fixed board has an editable router and the one added cache.
    // Count both so third-star tests reach their actual metric evaluation.
    level.limits.max_parts = Some(2);
    SimInput {
        seed: level.seed,
        level,
        board: serde_json::from_str(include_str!("fixtures/key-placement/reference.json")).unwrap(),
        options: SimOptions {
            visual: false,
            timeline: false,
            ..Default::default()
        },
        answer: None,
        checkpoints: vec![],
        lab: None,
        par: None,
    }
}
fn measured(input: &SimInput) -> f64 {
    Simulator::default()
        .run(input)
        .unwrap()
        .report
        .targets
        .into_iter()
        .find(|target| target.metric == Metric::RemappedKeys)
        .unwrap()
        .measured
}
fn algorithm(input: &mut SimInput, name: &str) {
    input
        .board
        .parts
        .iter_mut()
        .find(|part| part.id == "cacheRoute01")
        .unwrap()
        .props
        .insert("algorithm".into(), PropertyValue::Text(name.into()));
}

#[test]
fn adding_one_of_four_cache_members_moves_only_its_real_keys() {
    let run = input();
    let fraction = measured(&run);
    assert!((0.20..0.30).contains(&fraction), "{fraction}");
    assert!(Simulator::default().run(&run).unwrap().report.pass);
    assert_eq!(fraction, measured(&run));
    let mut unchanged = run.clone();
    unchanged.board = unchanged.level.given.clone();
    assert_eq!(measured(&unchanged), 0.0);
}

#[test]
fn changing_to_modulo_is_a_real_key_migration_and_fails_the_same_target() {
    let mut run = input();
    algorithm(&mut run, "modulo_hash");
    let fraction = measured(&run);
    assert!((0.60..0.90).contains(&fraction), "{fraction}");
    let output = Simulator::default().run(&run).unwrap();
    let target = output
        .report
        .targets
        .iter()
        .find(|target| target.metric == Metric::RemappedKeys)
        .unwrap();
    assert!(!target.pass);
}

#[test]
fn geometry_array_order_and_connection_names_do_not_change_key_ownership() {
    let mut run = input();
    let before = measured(&run);
    run.board.parts.reverse();
    run.board.connections.reverse();
    run.level.given.parts.reverse();
    run.level.given.connections.reverse();
    for (index, part) in run.board.parts.iter_mut().enumerate() {
        part.x += 20.0 * index as f64;
    }
    for (index, link) in run.board.connections.iter_mut().enumerate() {
        link.id = format!("renamed{index:05}");
    }
    assert_eq!(measured(&run), before);
}

#[test]
fn replacing_all_physical_cache_identities_moves_all_keys_even_with_the_same_algorithm() {
    let mut run = input();
    for part in &mut run.board.parts {
        if part.part_type == "cache.redis" {
            let old = part.id.clone();
            let new = old.replace("cacheNode", "otherNode");
            part.id = new.clone();
            for link in &mut run.board.connections {
                if link.from.node == old {
                    link.from.node.clone_from(&new);
                }
                if link.to.node == old {
                    link.to.node.clone_from(&new);
                }
            }
        }
    }
    assert_eq!(measured(&run), 1.0);
}

#[test]
fn the_exact_population_and_class_target_cannot_be_replaced_by_a_zero_fallback() {
    let sim = Simulator::default();
    let mut no_keys = input();
    no_keys.level.traffic.classes[0].keys = None;
    assert!(
        sim.run(&no_keys)
            .unwrap_err()
            .to_string()
            .contains("key count")
    );
    let mut absent_class = input();
    absent_class.level.targets[0].class = Some("absent".into());
    assert!(sim.run(&absent_class).is_err());
    let mut no_group = input();
    no_group.board.connections.clear();
    assert!(sim.run(&no_group).is_err());
    let mut unsupported = input();
    algorithm(&mut unsupported, "round_robin");
    assert!(
        sim.run(&unsupported)
            .unwrap_err()
            .to_string()
            .contains("ownership algorithm")
    );
    let mut excessive = input();
    excessive.level.traffic.classes[0]
        .keys
        .as_mut()
        .unwrap()
        .count = 1_000_000_000;
    assert!(
        sim.run(&excessive)
            .unwrap_err()
            .to_string()
            .contains("workload exceeds")
    );
}

#[test]
fn class_selection_uses_the_declared_population_and_ignores_other_classes() {
    let mut run = input();
    let before = measured(&run);
    run.level.targets[0].class = Some("reads".into());
    run.level.stars.third.class = Some("reads".into());
    let mut other = run.level.traffic.classes[0].clone();
    other.id = "other".into();
    other.keys = None;
    run.level.traffic.classes.push(other);
    assert_eq!(measured(&run), before);
}

#[test]
fn a_remap_third_star_prepares_ownership_without_a_remap_hard_target() {
    let mut run = input();
    run.level.targets[0].metric = Metric::Parts;
    run.level.targets[0].max = Some(10.0);
    run.par = Some(cogore_content::ParValues {
        cost_usd_month: 1_000_000.0,
        p99_ms: 1_000_000.0,
        parts: 10,
    });
    let output = Simulator::default().run(&run).unwrap();
    assert!(output.report.pass, "{:?}", output.report.limits);
    assert_eq!(output.report.stars, 3);
    run.level.traffic.classes[0].keys = None;
    assert!(
        Simulator::default()
            .run(&run)
            .unwrap_err()
            .to_string()
            .contains("key count")
    );
}

#[test]
fn a_third_star_for_another_class_checks_its_own_population() {
    let mut run = input();
    run.level.targets[0].class = Some("reads".into());
    run.level.stars.third.class = Some("other".into());
    let mut other = run.level.traffic.classes[0].clone();
    other.id = "other".into();
    other.keys = None;
    run.level.traffic.classes.push(other);
    assert!(
        Simulator::default()
            .run(&run)
            .unwrap_err()
            .to_string()
            .contains("key count")
    );
    run.level.traffic.classes[1].keys = run.level.traffic.classes[0].keys.clone();
    run.par = Some(cogore_content::ParValues {
        cost_usd_month: 1_000_000.0,
        p99_ms: 1_000_000.0,
        parts: 10,
    });
    let output = Simulator::default().run(&run).unwrap();
    assert!(output.report.pass, "{:?}", output.report.limits);
    assert_eq!(output.report.stars, 3);
}
