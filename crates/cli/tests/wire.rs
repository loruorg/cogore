#[path = "support/retired_levels.rs"]
mod retired;

use std::path::Path;

use cogore_cli::{math, source::Source, verify};
use cogore_sim::{SimInput, SimOptions};

fn source() -> Source {
    Source::load(&Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")).unwrap()
}

#[test]
fn every_wire_level_has_a_measured_solution_and_an_intended_failure() {
    let source = source();
    let levels = source.selected_levels(Some("wire")).unwrap();
    assert_eq!(
        levels
            .iter()
            .map(|level| level.spec.id.as_str())
            .collect::<Vec<_>>(),
        cogore_cli::expected::LEVELS
            .iter()
            .filter(|row| row.world == "wire")
            .map(|row| row.id)
            .collect::<Vec<_>>()
    );
    for level in levels {
        source.text(&level, "en").unwrap();
        let evidence = verify::validate_level_runs(&source, &level)
            .unwrap_or_else(|error| panic!("{}: {error}", level.spec.id));
        assert!(evidence.reference.report.pass);
        assert!(evidence.margins.iter().all(|margin| margin.pass));
        assert!(!evidence.naive.report.pass);
        assert!(!evidence.blank.report.pass);
        if level.spec.id == "wire-13" {
            let polls = evidence.naive.report.classes[0].requests;
            let updates = evidence.reference.report.classes[0].requests;
            assert!((updates * 10.0 - polls).abs() < 1e-6);
        }
    }
}

#[test]
fn wire_estimates_keep_decimal_units_and_integer_host_capacity() {
    let source = source();
    for (id, answer, unit) in [
        ("wire-15", 4.0, "hosts"),
        ("wire-18", 12.5, "MB"),
        ("wire-25", 2250.0, "Mbps"),
    ] {
        let mut level = retired::load(&source, id);
        math::validate(&level.spec).unwrap();
        let estimate = level.spec.estimate.as_ref().unwrap();
        assert_eq!(estimate.answer, answer);
        assert_eq!(estimate.unit, unit);
        // A bits/bytes conversion error must fail author validation.
        level.spec.estimate.as_mut().unwrap().answer *= 8.0;
        assert!(math::validate(&level.spec).is_err(), "{id}");
    }
}

#[test]
fn a_replacement_broker_cannot_drop_the_required_subscriber_population() {
    let source = source();
    let level = source.load_level("wire-26").unwrap();
    let mut board = source.load_board(&level, &level.spec.reference).unwrap();
    let broker = board
        .parts
        .iter_mut()
        .find(|part| part.id == "broker")
        .unwrap();
    broker.id = "small-broker".into();
    for field in ["subscriberCount", "offlineFraction", "subscriberReconnectS"] {
        broker.props.remove(field);
    }
    for connection in &mut board.connections {
        if connection.to.node == "broker" {
            connection.to.node = "small-broker".into();
        }
    }
    let output = verify::simulator(&source, &level.spec)
        .unwrap()
        .run(&SimInput {
            seed: level.spec.seed,
            level: level.spec,
            board,
            answer: None,
            checkpoints: vec![],
            lab: None,
            par: None,
            options: SimOptions::default(),
        })
        .unwrap();
    assert!(!output.report.pass);
    assert!(output.report.limits.iter().any(|limit| !limit.pass));
}

#[test]
fn a_fixed_wan_measurement_cannot_be_removed_by_tuning_or_link_rename() {
    let source = source();
    for id in ["wire-03", "wire-21"] {
        let level = retired::load(&source, id);
        let mut board = source.load_board(&level, &level.spec.reference).unwrap();
        if id == "wire-03" {
            board.connections[0].latency = cogore_content::AutoOrNumber::Number(0.0);
        } else {
            board.connections[0].id = "new-perfect-link".into();
            board.connections[0].loss = 0.0;
        }
        let output = verify::simulator(&source, &level.spec)
            .unwrap()
            .run(&SimInput {
                seed: level.spec.seed,
                level: level.spec,
                board,
                answer: None,
                checkpoints: vec![],
                lab: None,
                par: None,
                options: SimOptions::default(),
            })
            .unwrap();
        assert!(!output.report.pass, "{id}: removed the physical path limit");
        assert!(output.report.limits.iter().any(|limit| !limit.pass), "{id}");
    }
}

#[test]
fn retired_bandwidth_scenario_keeps_all_six_classes_and_the_real_link_failure() {
    let source = source();
    let level = retired::load(&source, "wire-24");
    let evidence = verify::validate_level_runs(&source, &level).unwrap();

    assert!(
        evidence
            .naive
            .postmortem
            .iter()
            .any(|cause| { cause.metric == "bandwidth" && cause.connection_id.is_some() })
    );
    assert_eq!(evidence.reference.report.classes.len(), 6);
    assert!(
        evidence
            .reference
            .report
            .classes
            .iter()
            .all(|class| class.served > 0.0)
    );
}
