use cogore_content::{BoardSnapshot, LevelSpec, LevelType, Part};
use cogore_sim::{SimInput, SimOptions, Simulator};

fn input() -> SimInput {
    let level: LevelSpec = serde_json::from_str(include_str!(
        "../../../packages/content/levels/signal/signal-01.json"
    ))
    .unwrap();
    let board: BoardSnapshot = serde_json::from_str(include_str!(
        "../../../packages/content/levels/signal/signal-01.ref.json"
    ))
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
fn summary_keeps_the_report_hash_and_true_final_frame_without_history() {
    let sim = Simulator::default();
    for timeline in [false, true] {
        let mut input = input();
        input.options.timeline = timeline;
        let mut engine = sim.live_engine(&input).unwrap();
        engine.step(57).unwrap();
        let full = engine.output();
        let summary = engine.summary();
        assert_eq!(summary.report, full.report);
        assert_eq!(summary.hash, full.hash);
        assert_eq!(summary.postmortem, full.postmortem);
        assert_eq!(summary.final_frame.as_ref(), Some(engine.frame()));
        assert_eq!(summary.timeline.completed_ticks, 57);
        assert_eq!(
            summary.timeline.frame_count as usize,
            full.timeline.frames.len()
        );
        assert_eq!(summary.timeline.part_ids, full.timeline.part_ids);
        assert_eq!(
            summary.timeline.connection_ids,
            full.timeline.connection_ids
        );
        assert_eq!(summary.timeline.class_ids, full.timeline.class_ids);
        let json = serde_json::to_value(summary).unwrap();
        assert!(json.get("visual").is_none());
        assert!(json["timeline"].get("frames").is_none());
    }
    assert!(
        sim.live_engine(&input())
            .unwrap()
            .summary()
            .final_frame
            .is_none()
    );
}

#[test]
fn sparse_timeline_metadata_does_not_replace_the_actual_final_tick() {
    let mut input = input();
    input.options.sandbox = true;
    input.level.level_type = LevelType::Build;
    input.level.given = BoardSnapshot::default();
    input.level.limits = Default::default();
    input.level.time.ticks = 5000;
    input.level.targets.clear();
    input.board = serde_json::from_value(serde_json::json!({
        "parts":[{"id":"users","type":"client.web"}]
    }))
    .unwrap();
    for index in 1..500 {
        input.board.parts.push(Part {
            id: format!("idle-{index}"),
            part_type: "svc.api.fast".into(),
            ..Default::default()
        });
    }
    let mut engine = Simulator::default().live_engine(&input).unwrap();
    engine.step(57).unwrap();
    let full = engine.output();
    assert_eq!(full.timeline.frames.last().unwrap().tick, 50);
    let summary = engine.summary();
    assert_eq!(summary.timeline.frame_count, 2);
    assert_eq!(summary.final_frame.as_ref().unwrap().tick, 56);
    assert_eq!(summary.hash, full.hash);
    assert_eq!(summary.report, full.report);
    assert_eq!(engine.snapshot_at(17).unwrap().tick, 17);
    assert_eq!(engine.summary(), summary);
}

#[test]
fn lab_summary_keeps_native_results_without_a_board_frame() {
    let level = include_str!("../../../packages/content/levels/quorum/quorum-17.json");
    let mut session = cogore_sim::session::ControlSession::load(
        level,
        include_str!("../../../packages/content/prices/2026-10.json"),
        "1",
    )
    .unwrap();
    session
        .set_board(include_str!(
            "../../../packages/content/levels/quorum/quorum-17.ref.json"
        ))
        .unwrap();
    let full = session
        .run_lab(include_str!(
            "../../../packages/content/levels/quorum/quorum-17.ref.run.json"
        ))
        .unwrap();
    let summary = full.clone().into_summary();
    assert_eq!(summary.report, full.report);
    assert_eq!(summary.hash, full.hash);
    assert_eq!(
        summary.timeline.completed_ticks,
        full.report.ticks_completed
    );
    assert_eq!(summary.timeline.frame_count, 0);
    assert!(summary.final_frame.is_none());
}
