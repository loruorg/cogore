//! Native checks for the three-stage core bosses.
use cogore_cli::{core_boss, source::Source};
use cogore_content::{ConceptId, Event};
use std::path::PathBuf;

fn source() -> Source {
    Source::load(&PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..")).unwrap()
}

#[test]
fn selector_splits_bosses_from_campaign_ids() {
    assert_eq!(
        core_boss::split_selector(Some("signal-01, boss-likes,scale,boss-shortener")),
        (
            vec!["boss-likes".to_owned(), "boss-shortener".to_owned()],
            Some("signal-01,scale".to_owned())
        )
    );
    assert_eq!(
        core_boss::split_selector(Some("boss-continents")),
        (vec!["boss-continents".to_owned()], None)
    );
    assert_eq!(core_boss::split_selector(None), (vec![], None));
    assert!(!core_boss::is_boss("boss-shortener-s1"));
}

#[test]
fn author_runs_load_one_boss_stage_only() {
    let source = source();
    let stage = core_boss::author_stage(&source, "boss-shortener-s2")
        .unwrap()
        .unwrap();
    assert_eq!(stage.spec.id, "boss-shortener-s2");
    assert_eq!(stage.spec.order, 2);
    assert!(
        core_boss::author_stage(&source, "signal-01")
            .unwrap()
            .is_none()
    );
    assert!(core_boss::author_stage(&source, "boss-shortener-s4").is_err());
}

#[test]
fn path_lab_review_levels_load_with_their_taxonomy_concepts() {
    let source = source();
    // metal-01 and light-01 are Path lab levels. They must load as review links.
    let shortener = core_boss::lint(&source, "boss-shortener").unwrap();
    assert_eq!(
        shortener.spec.review_levels[&ConceptId::Latency].as_str(),
        "metal-01"
    );
    let continents = core_boss::lint(&source, "boss-continents").unwrap();
    assert!(
        continents
            .spec
            .review_levels
            .values()
            .any(|level| level.as_str().starts_with("light-"))
    );
}

#[test]
fn a_later_locked_part_must_be_on_the_first_given_board() {
    let source = source();
    let mut boss = source.load_core_boss("boss-likes").unwrap();
    let mut extra = boss.spec.stages[1].level.given.parts[0].clone();
    extra.id = "late-client".into();
    extra.locked = true;
    boss.spec.stages[1].level.given.parts.push(extra);
    let error = core_boss::check_text_and_carry(&source, &boss)
        .unwrap_err()
        .to_string();
    assert!(error.contains("not on the first given board"), "{error}");
}

#[test]
fn a_stage_that_the_carried_board_already_passes_is_rejected() {
    let source = source();
    let mut boss = source.load_core_boss("boss-shortener").unwrap();
    let first = boss.spec.stages[0].level.clone();
    let second = &mut boss.spec.stages[1].level;
    second.traffic = first.traffic;
    second.targets = first.targets;
    second.events = first.events;
    let error = core_boss::validate_loaded(&source, &boss)
        .unwrap_err()
        .to_string();
    assert!(
        error.contains("s2: the carried s1 reference already passes"),
        "{error}"
    );
}

#[test]
fn a_burn_in_that_the_final_board_cannot_survive_is_rejected() {
    let source = source();
    let mut boss = source.load_core_boss("boss-shortener").unwrap();
    // Box B and box C fail with box A: no API is left to answer creates.
    for zone in ["box-b", "box-c"] {
        boss.spec.burn_in.events.push(
            serde_json::from_value::<Event>(
                serde_json::json!({"kind": "fail", "at": 31, "zone": zone, "duration": 20}),
            )
            .unwrap(),
        );
    }
    let error = core_boss::validate_loaded(&source, &boss)
        .unwrap_err()
        .to_string();
    assert!(error.contains("fails the burn-in"), "{error}");
}

fn validates(id: &str) {
    let source = source();
    let proof = core_boss::validate(&source, id).unwrap();
    assert_eq!(proof.stages.len(), 3);
    // s2 and s3 each reject the board that solved the stage before.
    assert_eq!(proof.steps.len(), 2);
    assert!(proof.steps.iter().all(|step| !step.report.report.pass));
    // The reference and at least one other final design pass all stages and the burn-in.
    assert!(proof.carried.len() >= 2);
    for design in &proof.carried {
        assert_eq!(design.stages.len(), 3);
        assert!(design.stages.values().all(|run| run.report.pass));
        assert!(design.burn_in.report.pass);
    }
    assert_eq!(proof.review_levels.len(), 3);
}

#[test]
fn boss_shortener_validates_end_to_end() {
    validates("boss-shortener");
}

#[test]
fn boss_likes_validates_end_to_end() {
    validates("boss-likes");
}

#[test]
fn boss_continents_validates_end_to_end() {
    validates("boss-continents");
}
