use cogore_cli::{math, source::Source, verify};
use cogore_content::PlayerAnswer;
use cogore_sim::{SimInput, SimOptions};
use std::path::PathBuf;

#[test]
fn token_cost_and_kv_capacity_keep_their_units_and_resource_limits() {
    let source = Source::load(&PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..")).unwrap();
    // Bands are 10, 25 and 50 percent (CUR-08). Swapped prices (8,500 USD), one
    // price for all tokens (10,000 USD), no reserve (24) and keys only with no
    // reserve (48) stay outside the widest band.
    for (id, wrong_values) in [
        ("agent-01", [8_500.0, 10_000.0]),
        ("agent-04", [24.0, 48.0]),
    ] {
        let level = source.load_level(id).unwrap();
        source.text(&level, "en").unwrap();
        math::validate(&level.spec).unwrap();
        let proof = verify::validate_level_runs(&source, &level).unwrap();
        assert_eq!(proof.reference.report.stars, 3, "{id}");
        assert!(proof.margins.iter().all(|margin| margin.pass), "{id}");
        assert!(!proof.naive.report.pass && !proof.blank.report.pass, "{id}");
        assert_eq!(proof.alternatives.len(), 1);
        assert!(proof.alternatives[0].report.pass);
        let puzzle = level.spec.estimate.as_ref().unwrap();
        let sim = verify::simulator(&source, &level.spec).unwrap();
        for value in wrong_values {
            let result = sim
                .run(&SimInput {
                    level: level.spec.clone(),
                    board: level.spec.given.clone(),
                    seed: level.spec.seed,
                    options: SimOptions::default(),
                    answer: Some(PlayerAnswer::Estimate {
                        value,
                        unit: puzzle.unit.clone(),
                    }),
                    checkpoints: vec![],
                    lab: None,
                    par: None,
                })
                .unwrap();
            assert!(!result.report.pass, "{id}: {value}");
            assert!(result.report.targets.iter().all(|target| target.pass));
        }
    }
    let kv = source.load_level("agent-04").unwrap();
    let worked = &kv.spec.estimate.unwrap().worked;
    assert_eq!(worked[0].result, 131_072.0);
    assert_eq!(worked[1].result, 1_073_741_824.0);
    assert_eq!(worked[3].result, 1.0);
    assert_eq!(worked[4].result, 12.0);
    assert!(13.0 * worked[3].result > worked[4].result);
}
