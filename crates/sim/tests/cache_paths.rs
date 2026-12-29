use cogore_content::{BoardSnapshot, LevelSpec, PropertyValue};
use cogore_sim::{SimInput, SimOptions, Simulator};

fn fixture(number: u32, kind: &str) -> SimInput {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../packages/content/levels/cache");
    let level: LevelSpec = serde_json::from_slice(
        &std::fs::read(root.join(format!("cache-{number:02}.json"))).unwrap(),
    )
    .unwrap();
    let board: BoardSnapshot = serde_json::from_slice(
        &std::fs::read(root.join(format!("cache-{number:02}.{kind}.json"))).unwrap(),
    )
    .unwrap();
    SimInput {
        seed: level.seed,
        level,
        board,
        options: SimOptions::default(),
        answer: None,
        checkpoints: vec![],
        lab: None,
        par: None,
    }
}

#[test]
fn a_shared_personalized_header_is_a_real_data_mismatch() {
    let safe = Simulator::default().run(&fixture(15, "ref")).unwrap();
    let leaked = Simulator::default().run(&fixture(15, "naive")).unwrap();
    assert!(
        safe.report.pass,
        "{:?}; {:?}",
        safe.report.targets, safe.postmortem
    );
    assert!(!leaked.report.pass);
    let mismatch = |output: &cogore_sim::SimOutput| {
        output
            .report
            .targets
            .iter()
            .find(|target| target.metric == cogore_content::Metric::DataMismatches)
            .unwrap()
            .measured
    };
    assert_eq!(mismatch(&safe), 0.0);
    assert!(mismatch(&leaked) > 1000.0);
    assert!(
        leaked
            .postmortem
            .iter()
            .any(|step| step.metric == "dataMismatches")
    );
}

#[test]
fn an_idle_origin_link_does_not_delay_the_next_shielded_fill() {
    let output = Simulator::default().run(&fixture(8, "ref")).unwrap();
    assert!(output.report.pass, "{:?}", output.report.targets);
    assert_eq!(output.report.classes[0].errors, 0.0);
    let origin_link = output
        .timeline
        .connection_ids
        .iter()
        .position(|id| id == "edge-origin")
        .unwrap();
    for frame in &output.timeline.frames {
        assert!(
            cogore_sim::gauge::decode_latency_ns(frame.connections[origin_link].latency_log2)
                < 100_000_000.0
        );
    }
    // The expiry at 20 seconds must wait for one real source fill.
    assert!(output.timeline.frames[200].classes[0].p50_ms >= 20.0);
}

#[test]
fn a_hot_key_has_one_owner_until_local_copies_spread_the_reads() {
    let spread = Simulator::default().run(&fixture(11, "ref")).unwrap();
    let hot = Simulator::default().run(&fixture(11, "naive")).unwrap();
    assert!(spread.report.pass, "{:?}", spread.report.targets);
    assert!(!hot.report.pass);
    assert!(hot.postmortem.iter().any(|step| step.metric == "cpu"));
}

#[test]
fn renaming_a_cdn_cannot_reduce_the_fixed_edge_population() {
    let mut input = fixture(8, "ref");
    let cdn = input
        .board
        .parts
        .iter_mut()
        .find(|part| part.part_type == "edge.cdn")
        .unwrap();
    let original = cdn.id.clone();
    cdn.id = "replacement".into();
    cdn.props
        .insert("edgeLocations".into(), PropertyValue::Number(1.0));
    for link in &mut input.board.connections {
        if link.from.node == original {
            link.from.node = "replacement".into();
        }
        if link.to.node == original {
            link.to.node = "replacement".into();
        }
    }
    let result = Simulator::default().run(&input).unwrap();
    assert!(!result.report.pass);
    assert!(
        result
            .report
            .limits
            .iter()
            .any(|limit| !limit.pass && limit.text_key == "sim.limit.fixedMeasurement")
    );
}
