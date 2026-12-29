use cogore_content::{BoardSnapshot, LevelSpec, LevelType, PropertyValue, TuneControls};
use cogore_sim::{SimInput, SimOptions, Simulator};
use serde::Deserialize;
#[path = "support/hash_version.rs"]
mod hash_version;
#[derive(Deserialize)]
struct Fixture {
    given: BoardSnapshot,
    policy: TuneControls,
}
fn input() -> SimInput {
    let fixture: Fixture = serde_json::from_str(include_str!(
        "../../../packages/schema/fixtures/tune-controls.json"
    ))
    .unwrap();
    let mut level: LevelSpec = serde_json::from_str(include_str!(
        "../../../packages/content/levels/signal/signal-01.json"
    ))
    .unwrap();
    level.level_type = LevelType::Tune;
    level.given = fixture.given;
    level.tune_controls = Some(fixture.policy);
    SimInput {
        board: level.given.clone(),
        seed: level.seed,
        level,
        options: SimOptions::default(),
        answer: None,
        checkpoints: vec![],
        lab: None,
        par: None,
    }
}
#[test]
fn full_native_reports_reject_replica_and_read_your_writes_bypasses() {
    let sim = Simulator::default();
    for (key, value) in [
        ("replicas", PropertyValue::Number(1.0)),
        ("readYourWrites", PropertyValue::Bool(true)),
    ] {
        let mut run = input();
        run.board
            .parts
            .iter_mut()
            .find(|part| part.id == "db")
            .unwrap()
            .props
            .insert(key.into(), value);
        let report = sim.run(&run).unwrap().report;
        assert!(!report.pass);
        assert!(
            report
                .limits
                .iter()
                .any(|limit| limit.text_key == "sim.limit.tuneControls"
                    && !limit.pass
                    && limit.part_ids == ["db"])
        );
    }
}
#[test]
fn native_board_check_accepts_listed_control_and_default_equivalence() {
    let sim = Simulator::default();
    let mut run = input();
    run.board
        .parts
        .iter_mut()
        .find(|part| part.id == "db")
        .unwrap()
        .props
        .insert("readQuorum".into(), PropertyValue::Number(2.0));
    let check = sim.validate_board(&run.level, &run.board);
    assert!(
        check
            .limits
            .iter()
            .any(|limit| limit.text_key == "sim.limit.tuneControls" && limit.pass)
    );
}

#[test]
fn old_physics_keeps_recorded_hash_bytes_with_the_original_report_version() {
    let sim = Simulator::default();
    {
        let level: LevelSpec = serde_json::from_str(include_str!(
            "../../../packages/content/levels/signal/signal-01.json"
        ))
        .unwrap();
        assert!(level.tune_controls.is_none());
        let board = serde_json::from_str(include_str!(
            "../../../packages/content/levels/signal/signal-01.ref.json"
        ))
        .unwrap();
        let run = SimInput {
            board,
            seed: level.seed,
            level,
            options: SimOptions {
                visual: false,
                timeline: true,
                ..Default::default()
            },
            answer: None,
            checkpoints: vec![],
            lab: None,
            par: None,
        };
        assert_eq!(
            hash_version::physical_hash_at_recorded_version(&run, &sim.run(&run).unwrap()),
            // Level input since level 1 allows only the Redis cache (allowedParts changed).
            [
                105, 187, 53, 176, 202, 74, 241, 175, 28, 11, 227, 188, 226, 106, 205, 6, 254, 51,
                108, 163, 6, 207, 122, 2, 99, 64, 125, 129, 186, 249, 145, 31
            ],
            "signal-01"
        );
    }
    {
        let level: LevelSpec = serde_json::from_str(include_str!(
            "../../cli/tests/fixtures/retired-levels/levels/wire/wire-03.json"
        ))
        .unwrap();
        assert!(level.tune_controls.is_none());
        let board = serde_json::from_str(include_str!(
            "../../cli/tests/fixtures/retired-levels/levels/wire/wire-03.ref.json"
        ))
        .unwrap();
        let run = SimInput {
            board,
            seed: level.seed,
            level,
            options: SimOptions {
                visual: false,
                timeline: true,
                ..Default::default()
            },
            answer: None,
            checkpoints: vec![],
            lab: None,
            par: None,
        };
        assert_eq!(
            hash_version::physical_hash_at_recorded_version(&run, &sim.run(&run).unwrap()),
            [
                136, 87, 159, 79, 52, 122, 81, 183, 112, 177, 99, 154, 180, 19, 170, 165, 157, 255,
                245, 176, 159, 138, 176, 23, 87, 109, 106, 136, 145, 50, 3, 52
            ],
            "wire-03"
        );
    }
    {
        let level: LevelSpec = serde_json::from_str(include_str!(
            "../../../packages/content/levels/guard/guard-02.json"
        ))
        .unwrap();
        assert!(level.tune_controls.is_none());
        let board = serde_json::from_str(include_str!(
            "../../../packages/content/levels/guard/guard-02.ref.json"
        ))
        .unwrap();
        let run = SimInput {
            board,
            seed: level.seed,
            level,
            options: SimOptions {
                visual: false,
                timeline: true,
                ..Default::default()
            },
            answer: None,
            checkpoints: vec![],
            lab: None,
            par: None,
        };
        assert_eq!(
            hash_version::physical_hash_at_recorded_version(&run, &sim.run(&run).unwrap()),
            [
                21, 66, 65, 223, 100, 191, 113, 30, 156, 71, 93, 164, 191, 92, 187, 215, 7, 6, 96,
                247, 191, 134, 212, 134, 64, 78, 74, 136, 202, 204, 34, 109
            ],
            "guard-02"
        );
    }
}
