use cogore_content::{BoardSnapshot, LevelSpec, PlayerAnswer, PropertyValue};
use cogore_sim::{SimInput, SimOptions, Simulator};

fn fixture(number: u32, design: &str) -> SimInput {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../packages/content/levels/signal");
    let stem = format!("signal-{number:02}");
    let level: LevelSpec =
        serde_json::from_slice(&std::fs::read(root.join(format!("{stem}.json"))).unwrap()).unwrap();
    let board: BoardSnapshot =
        serde_json::from_slice(&std::fs::read(root.join(format!("{stem}.{design}.json"))).unwrap())
            .unwrap();
    let path = root.join(format!("{stem}.{design}.run.json"));
    let extra: serde_json::Value = if path.exists() {
        serde_json::from_slice(&std::fs::read(path).unwrap()).unwrap()
    } else {
        serde_json::json!({})
    };
    SimInput {
        seed: level.seed,
        level,
        board,
        options: SimOptions::default(),
        answer: None,
        checkpoints: serde_json::from_value(
            extra
                .get("checkpoints")
                .cloned()
                .unwrap_or_else(|| serde_json::json!([])),
        )
        .unwrap(),
        lab: None,
        par: None,
    }
}

#[test]
fn estimate_stars_follow_the_three_tolerance_bands() {
    let simulator = Simulator::default();
    let mut input = fixture(5, "ref");
    // Bands are 10, 25 and 50 percent of the answer (CUR-08).
    for (value, stars) in [(3.0, 3), (3.6, 2), (4.2, 1), (4.8, 0)] {
        input.answer = Some(PlayerAnswer::Estimate {
            value,
            unit: "hosts".into(),
        });
        let output = simulator.run(&input).unwrap();
        assert_eq!(output.report.stars, stars);
        assert_eq!(output.report.pass, stars > 0);
    }
    input.answer = Some(PlayerAnswer::Estimate {
        value: 3.0,
        unit: "TB".into(),
    });
    assert!(!simulator.run(&input).unwrap().report.pass);
}

#[test]
fn order_and_choose_answers_are_verified_in_native_code() {
    let simulator = Simulator::default();
    let mut order = fixture(3, "ref");
    order.answer = Some(PlayerAnswer::Order {
        steps: order.level.order_puzzle.as_ref().unwrap().solution.clone(),
    });
    assert!(simulator.run(&order).unwrap().report.pass);
    if let Some(PlayerAnswer::Order { steps }) = &mut order.answer {
        steps.swap(0, 1);
    }
    assert!(!simulator.run(&order).unwrap().report.pass);
    let mut choose = fixture(8, "ref");
    choose.answer = Some(PlayerAnswer::Choose {
        option: "three-small".into(),
    });
    assert!(simulator.run(&choose).unwrap().report.pass);
    choose.answer = Some(PlayerAnswer::Choose {
        option: "one-big".into(),
    });
    assert!(!simulator.run(&choose).unwrap().report.pass);
}

#[test]
fn fix_edit_count_cannot_be_set_below_the_changes_in_the_board() {
    let mut input = fixture(13, "ref");
    input.options.edits = Some(0);
    let changed = Simulator::default().run(&input).unwrap();
    assert!(changed.report.edits.unwrap() >= 1);
    input.level.limits.max_edits = Some(1);
    input
        .board
        .parts
        .iter_mut()
        .find(|part| part.id == "api")
        .unwrap()
        .props
        .insert("workerPool".into(), PropertyValue::Number(32.0));
    assert!(!Simulator::default().run(&input).unwrap().report.pass);
}

#[test]
fn tune_keeps_the_topology_and_checks_the_host_price_class() {
    let mut input = fixture(10, "ref");
    input.board.connections.clear();
    assert!(
        !Simulator::default()
            .validate_board(&input.level, &input.board)
            .valid
    );
    let mut dedicated = fixture(17, "ref");
    assert!(
        Simulator::default()
            .validate_board(&dedicated.level, &dedicated.board)
            .valid
    );
    dedicated.board.zones[0].props.insert(
        "priceItem".into(),
        PropertyValue::Text("host.vps.2-8".into()),
    );
    assert!(
        !Simulator::default()
            .validate_board(&dedicated.level, &dedicated.board)
            .valid
    );
}

#[test]
fn survive_starts_small_and_upgrades_only_at_checkpoints() {
    let simulator = Simulator::default();
    let input = fixture(20, "ref");
    let upgraded = simulator.run(&input).unwrap();
    assert!(upgraded.report.pass, "{:?}", upgraded.report);
    assert_eq!(
        upgraded.timeline.frames.len(),
        input.level.time.ticks as usize
    );
    let mut fixed = input.clone();
    fixed.checkpoints.clear();
    assert!(!simulator.run(&fixed).unwrap().report.pass);
    assert_ne!(upgraded.hash, simulator.run(&fixed).unwrap().hash);
    let mut illegal = input;
    illegal.checkpoints[0].tick = 100;
    assert!(simulator.run(&illegal).is_err());
}

#[test]
fn object_storage_bills_bytes_requests_and_storage() {
    let output = Simulator::default().run(&fixture(6, "ref")).unwrap();
    for item in ["storage.object", "requests.object.read", "egress.origin"] {
        assert!(
            output
                .report
                .invoice
                .iter()
                .any(|line| line.item == item && line.cost_usd_month > 0.0)
        );
    }
    let sum: f64 = output
        .report
        .invoice
        .iter()
        .map(|line| line.cost_usd_month)
        .sum();
    assert!((sum - output.report.cost_usd_month).abs() < 0.000_01);
    let edge = Simulator::default().run(&fixture(6, "alt")).unwrap();
    assert!(edge.report.cost_usd_month < output.report.cost_usd_month);
}
