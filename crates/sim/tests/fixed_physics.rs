use cogore_content::{BoardSnapshot, LevelSpec, PropertyValue};
use cogore_sim::Simulator;

#[test]
fn boot_measurements_survive_given_edits_and_new_parts_use_catalog_defaults() {
    let mut level: LevelSpec = serde_json::from_str(include_str!(
        "../../../packages/content/levels/signal/signal-01.json"
    ))
    .unwrap();
    let mut board: BoardSnapshot = serde_json::from_str(include_str!(
        "../../../packages/content/levels/signal/signal-01.ref.json"
    ))
    .unwrap();
    let simulator = Simulator::default();
    let set = |board: &mut BoardSnapshot, id: &str, value: f64| {
        board
            .parts
            .iter_mut()
            .find(|part| part.id == id)
            .unwrap()
            .props
            .insert("bootS".into(), PropertyValue::Number(value));
    };
    // The authored measurement can differ from the new-part default.
    set(&mut level.given, "api", 120.0);
    set(&mut board, "api", 120.0);
    assert!(simulator.validate_board(&level, &board).valid);
    for (id, value) in [
        ("api", 0.0),
        ("api", 90.0),
        ("cache", 0.0),
        ("cache", 120.0),
    ] {
        let mut tampered = board.clone();
        set(&mut tampered, id, value);
        let result = simulator.validate_board(&level, &tampered);
        assert!(!result.valid, "accepted {id}.bootS={value}");
        assert!(
            result
                .limits
                .iter()
                .any(|limit| { !limit.pass && limit.text_key == "sim.limit.fixedMeasurement" })
        );
    }
    set(&mut board, "cache", 90.0);
    assert!(simulator.validate_board(&level, &board).valid);
    // A replacement has a new identity and uses the catalog measurement.
    level.limits.allowed_parts.clear();
    level.limits.max_parts = None;
    level
        .given
        .parts
        .iter_mut()
        .find(|part| part.id == "api")
        .unwrap()
        .locked = false;
    board
        .parts
        .iter_mut()
        .find(|part| part.id == "api")
        .unwrap()
        .id = "replacement".into();
    for link in &mut board.connections {
        if link.from.node == "api" {
            link.from.node = "replacement".into();
        }
        if link.to.node == "api" {
            link.to.node = "replacement".into();
        }
    }
    set(&mut board, "replacement", 90.0);
    assert!(simulator.validate_board(&level, &board).valid);
    set(&mut board, "replacement", 0.0);
    assert!(!simulator.validate_board(&level, &board).valid);
}
