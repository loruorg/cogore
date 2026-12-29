use cogore_cli::{source::Source, verify};
use std::path::PathBuf;

fn source() -> Source {
    Source::load(&PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..")).unwrap()
}

#[test]
fn the_narrow_service_boundary_meets_the_work_and_latency_targets() {
    let source = source();
    let level = source.load_level("scale-21").unwrap();
    for locale in cogore_cli::source::LOCALES {
        let text = source.text(&level, locale).unwrap();
        assert_eq!(text.options.as_ref().unwrap().len(), 3);
        assert_eq!(text.worked.len(), 3);
    }
    let proof = verify::validate_level_runs(&source, &level).unwrap();
    assert_eq!(proof.reference.report.stars, 3);
    assert!(proof.margins.iter().all(|margin| margin.pass));
    assert!(!proof.blank.report.pass && !proof.naive.report.pass);
    assert_eq!(proof.alternatives.len(), 1);
    for run in std::iter::once(&proof.reference).chain(&proof.alternatives) {
        assert!(run.report.pass);
        assert_eq!(run.report.classes[0].requests, 3_000.0);
        assert_eq!(run.report.classes[0].served, 3_000.0);
        assert_eq!(run.report.classes[0].errors, 0.0);
    }
    let monolith = &proof.choices["monolith"];
    let boundary = &proof.choices["boundary"];
    let split = &proof.choices["all-services"];
    assert!(monolith.physical.report.pass);
    assert!(!monolith.answer.report.pass);
    assert_eq!(monolith.tradeoff_reason.as_deref(), Some("monolith"));
    assert!(boundary.physical.report.pass && boundary.answer.report.pass);
    assert!(!split.physical.report.pass && !split.answer.report.pass);
    assert!(
        split
            .physical
            .report
            .targets
            .iter()
            .any(|target| !target.pass)
    );
    assert!(monolith.physical.report.p99_ms < boundary.physical.report.p99_ms);
    assert!(boundary.physical.report.p99_ms < split.physical.report.p99_ms);
    assert!(split.physical.report.p99_ms > 60.0);
}

#[test]
fn every_option_keeps_equal_capacity_and_pays_for_each_service_call() {
    let source = source();
    let level = source.load_level("scale-21").unwrap();
    let choose = level.spec.choose.as_ref().unwrap();
    for (option, expected_services) in [("monolith", 1), ("boundary", 2), ("all-services", 6)] {
        let board = source
            .load_board(&level, &choose.simulate[option].board)
            .unwrap();
        let services: Vec<_> = board
            .parts
            .iter()
            .filter(|part| part.part_type == "svc.api.fast")
            .collect();
        assert_eq!(services.len(), expected_services);
        for (key, expected) in [("vcpu", 12.0), ("ramGb", 6.0)] {
            let total: f64 = services
                .iter()
                .map(|part| part.props[key].number().unwrap())
                .sum();
            assert_eq!(total, expected, "{option}: {key}");
        }
        for part in &services {
            assert_eq!(part.props["cpuMs"].number(), Some(0.3));
        }
        assert!(matches!(
            board.connections[0].latency,
            cogore_content::AutoOrNumber::Number(10.0)
        ));
        let boundaries: Vec<_> = board
            .connections
            .iter()
            .filter(|link| link.from.node != "users")
            .collect();
        assert_eq!(boundaries.len(), expected_services - 1);
        for link in boundaries {
            assert!(matches!(
                link.latency,
                cogore_content::AutoOrNumber::Number(12.0)
            ));
        }
    }
}
