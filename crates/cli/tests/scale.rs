use cogore_cli::{source::Source, verify};
use cogore_sim::{SimInput, SimOptions};
use std::path::PathBuf;

fn source() -> Source {
    Source::load(&PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..")).unwrap()
}

#[test]
fn first_scale_scenarios_have_real_design_and_answer_proofs() {
    let source = source();
    for id in [
        "scale-01", "scale-02", "scale-06", "scale-07", "scale-15", "scale-24",
    ] {
        let level = source.load_level(id).unwrap();
        source.text(&level, "en").unwrap();
        let proof = verify::validate_level_runs(&source, &level)
            .unwrap_or_else(|error| panic!("{id}: {error}"));
        assert_eq!(proof.reference.report.stars, 3, "{id}");
        assert!(!proof.naive.report.pass && !proof.blank.report.pass, "{id}");
        assert!(proof.margins.iter().all(|margin| margin.pass), "{id}");
        assert!(proof.alternatives.iter().all(|run| run.report.pass), "{id}");
    }
}

#[test]
fn cells_protect_each_healthy_group_during_the_fault_and_reject_a_shared_path() {
    let source = source();
    let level = source.load_level("scale-19").unwrap();
    let proof = verify::validate_level_runs(&source, &level).unwrap();
    let timeline = &proof.reference.timeline;
    let a = timeline
        .class_ids
        .iter()
        .position(|id| id == "group-a")
        .unwrap();
    for frame in &timeline.frames {
        let offered: f64 = frame.classes.iter().map(|class| class.rate).sum();
        let served: f64 = frame.classes.iter().map(|class| class.served_rate).sum();
        assert!(
            served >= offered * 0.75,
            "tick {}: {served}/{offered}",
            frame.tick
        );
        for (class, id) in timeline.class_ids.iter().enumerate() {
            if class != a {
                assert_eq!(
                    frame.classes[class].error_rate, 0.0,
                    "{id}, tick {}",
                    frame.tick
                );
                assert_eq!(
                    frame.classes[class].served_rate, 500.0,
                    "{id}, tick {}",
                    frame.tick
                );
            }
        }
    }
    assert!(
        timeline
            .frames
            .iter()
            .any(|frame| frame.classes[a].error_rate > 0.99)
    );
    let mut board = source.load_board(&level, &level.spec.reference).unwrap();
    board
        .connections
        .iter_mut()
        .find(|link| link.from.node == "users-b")
        .unwrap()
        .to
        .node = "cell-a".into();
    let output = verify::simulator(&source, &level.spec)
        .unwrap()
        .run(&SimInput {
            level: level.spec.clone(),
            board,
            seed: level.spec.seed,
            options: SimOptions::default(),
            answer: None,
            checkpoints: vec![],
            lab: None,
            par: Some(proof.par),
        })
        .unwrap();
    assert!(!output.report.pass);
    assert!(
        output
            .report
            .targets
            .iter()
            .any(|target| { target.class.as_deref() == Some("group-b") && !target.pass })
    );
}
