#[path = "support/retired_levels.rs"]
mod retired;

use cogore_cli::{expected, source::Source, verify};
use std::path::Path;

#[test]
fn retained_scenarios_keep_reference_naive_blank_margin_and_alternative_checks() {
    let source = Source::load(&Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")).unwrap();
    for id in retired::fixture_ids() {
        assert!(expected::RETIRED_LEVEL_IDS.contains(&id.as_str()), "{id}");
        let level = retired::load(&source, &id);
        let proof = verify::validate_level_runs(&source, &level)
            .unwrap_or_else(|error| panic!("{id}: {error}"));
        assert!(proof.reference.report.pass, "{id}");
        assert!(proof.margins.iter().all(|margin| margin.pass), "{id}");
        assert!(!proof.naive.report.pass && !proof.blank.report.pass, "{id}");
        assert!(proof.alternatives.iter().all(|run| run.report.pass), "{id}");
    }
}

#[test]
fn retired_ids_remain_rejected_by_campaign_selectors_and_duel_pool() {
    let source = Source::load(&Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")).unwrap();
    for id in expected::RETIRED_LEVEL_IDS {
        assert!(source.load_level(id).is_err(), "{id}");
        assert!(source.selected_levels(Some(id)).is_err(), "{id}");
        assert!(
            source
                .selected_levels(Some(&format!("signal-01,{id}")))
                .is_err(),
            "{id}"
        );
        assert!(
            source.validate_duel_pool(&[(*id).to_owned()]).is_err(),
            "{id}"
        );
    }
}
