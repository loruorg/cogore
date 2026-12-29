#[path = "support/retired_levels.rs"]
mod retired;

use std::path::Path;

use cogore_cli::{source::Source, verify};
use cogore_content::{Metric, PropertyValue};
use cogore_sim::{SimInput, SimOptions};

fn source() -> Source {
    Source::load(&Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")).unwrap()
}

#[test]
fn every_cache_level_has_a_real_solution_and_an_intended_failure() {
    let source = source();
    let levels = source.selected_levels(Some("cache")).unwrap();
    assert_eq!(
        levels
            .iter()
            .map(|level| level.spec.id.as_str())
            .collect::<Vec<_>>(),
        cogore_cli::expected::LEVELS
            .iter()
            .filter(|row| row.world == "cache")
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
        if level.spec.id == "cache-05" {
            assert!(evidence.naive.report.correctness.lost_writes > 0.0);
            assert_eq!(evidence.reference.report.correctness.lost_writes, 0.0);
        }
        if level.spec.id == "cache-07" {
            let origin = |output: &cogore_sim::SimOutput| {
                output
                    .report
                    .targets
                    .iter()
                    .find(|target| target.metric == Metric::OriginEgressGb)
                    .unwrap()
                    .measured
            };
            assert!((origin(&evidence.naive) - 6.0).abs() < 1e-6);
            assert!(origin(&evidence.reference) < origin(&evidence.naive) * 0.1);
        }
    }
}

#[test]
fn deleting_edge_locations_cannot_replace_an_origin_shield() {
    let source = source();
    let level = source.load_level("cache-08").unwrap();
    let sim = verify::simulator(&source, &level.spec).unwrap();
    let mut board = source.load_board(&level, &level.spec.naive).unwrap();
    let edge = board
        .parts
        .iter_mut()
        .find(|part| part.id == "edge")
        .unwrap();
    edge.props
        .insert("edgeLocations".into(), PropertyValue::Number(1.0));
    let check = sim.validate_board(&level.spec, &board);
    assert!(!check.valid);
    assert!(
        check
            .limits
            .iter()
            .any(|limit| !limit.pass && limit.text_key == "sim.limit.fixedMeasurement")
    );
}

#[test]
fn a_cut_change_bus_cannot_report_fast_invalidation() {
    let source = source();
    let level = source.load_level("cache-06").unwrap();
    let sim = verify::simulator(&source, &level.spec).unwrap();
    let mut board = source.load_board(&level, &level.spec.reference).unwrap();
    for link in &mut board.connections {
        if link.to.port == "invalidate" {
            link.cut = true;
        }
    }
    let output = sim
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
    assert!(output.report.correctness.stale_reads > 0.0);
    assert!(
        output
            .report
            .targets
            .iter()
            .any(|target| target.metric == Metric::Freshness && !target.pass)
    );
}

#[test]
fn retired_bloom_filter_estimate_keeps_the_original_probability_formula() {
    let source = source();
    let level = retired::load(&source, "cache-14");
    let answer = level.spec.estimate.as_ref().unwrap().answer;
    assert!((answer - -0.01_f64.ln() / 2_f64.ln().powi(2)).abs() < 1e-9);
}
