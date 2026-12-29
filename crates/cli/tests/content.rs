use std::path::Path;

use cogore_cli::{source::Source, verify};
use cogore_content::{BoardReference, LevelType};
use cogore_sim::{SimInput, SimOptions};

fn source() -> Source {
    Source::load(
        Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../..")
            .as_path(),
    )
    .unwrap()
}

#[test]
fn selected_worlds_exclude_incomplete_worlds_and_remove_overlap() {
    let source = source();
    let levels = source
        .selected_levels(Some("signal,wire,signal-01"))
        .unwrap();
    assert_eq!(
        levels
            .iter()
            .map(|level| level.spec.id.as_str())
            .collect::<Vec<_>>(),
        cogore_cli::expected::LEVELS
            .iter()
            .filter(|row| matches!(row.world, "signal" | "wire"))
            .map(|row| row.id)
            .collect::<Vec<_>>()
    );
    assert_eq!(levels[0].spec.id, "signal-01");
    assert_eq!(levels.last().unwrap().spec.id, "wire-26");
    assert!(source.selected_levels(Some("signal,unknown")).is_err());
    assert!(source.selected_levels(Some("signal,,wire")).is_err());
}

#[test]
fn reference_must_meet_the_authored_third_star_bound() {
    let source = source();
    let mut level = source.load_level("signal-01").unwrap();
    level.spec.stars.third.metric = cogore_content::Metric::Cost;
    level.spec.stars.third.class = None;
    level.spec.stars.third.max = Some(cogore_content::ParBound::Number(0.0));
    let error = verify::validate_level_runs(&source, &level).unwrap_err();
    assert!(
        error
            .to_string()
            .contains("reference must earn three stars"),
        "{error}"
    );
}

#[test]
fn one_cache_with_normal_defaults_wins_the_first_level() {
    let source = source();
    let level = source.load_level("signal-01").unwrap();
    let sim = verify::simulator(&source, &level.spec).unwrap();
    // Every cache the level allows wins with its default settings.
    let caches: Vec<String> = level
        .spec
        .limits
        .allowed_parts
        .iter()
        .filter(|kind| kind.starts_with("cache."))
        .cloned()
        .collect();
    assert!(!caches.is_empty());
    for kind in &caches {
        let mut board = source.load_board(&level, &level.spec.reference).unwrap();
        let cache = board
            .parts
            .iter_mut()
            .find(|part| part.id == "cache")
            .unwrap();
        cache.part_type = kind.as_str().into();
        cache.props.clear();
        let output = sim
            .run(&SimInput {
                level: level.spec.clone(),
                board,
                seed: level.spec.seed,
                answer: None,
                checkpoints: vec![],
                lab: None,
                par: None,
                options: SimOptions::default(),
            })
            .unwrap();
        assert!(output.report.pass, "{kind}: {:#?}", output.report);
        assert_eq!(output.report.parts, 1);
        assert!(
            output
                .report
                .targets
                .iter()
                .all(|target| verify::target_margin(target).pass)
        );
    }
}

#[test]
fn partial_content_cannot_pass_a_release_check() {
    let source = source();
    let inventory = source.inventory();
    assert_eq!(inventory.expected_levels, 306);
    assert_eq!(inventory.expected_challenges, 41);
    if !inventory.complete {
        assert!(cogore_cli::release::check_release(&source).is_err());
    }
    let levels = source.selected_levels(Some("signal")).unwrap();
    assert_eq!(levels.len(), 19);
    for kind in [
        LevelType::Build,
        LevelType::Fix,
        LevelType::Tune,
        LevelType::Estimate,
        LevelType::Order,
        LevelType::Choose,
        LevelType::Survive,
    ] {
        assert!(levels.iter().any(|level| level.spec.level_type == kind));
    }
    for level in levels {
        source.text(&level, "en").unwrap();
    }
}

#[test]
fn author_board_paths_cannot_leave_the_level_folder() {
    let source = source();
    let level = source.load_level("signal-01").unwrap();
    let outside = BoardReference {
        board: "../../catalog/network.json".into(),
    };
    assert!(source.board_path(&level, &outside).is_err());
}

#[test]
fn reference_unlocks_exempt_only_the_exact_supplied_part() {
    let mut source = source();
    let level = source.load_level("signal-01").unwrap();
    let board = source.load_board(&level, &level.spec.reference).unwrap();
    source
        .catalog
        .parts
        .get_mut("svc.api.fast")
        .unwrap()
        .unlock_world = "chain".into();
    // The supplied locked API remains available in the introductory board.
    source.check_board_unlocks(&level.spec, &board).unwrap();
    let mut copied = board.clone();
    let mut api = copied
        .parts
        .iter()
        .find(|part| part.part_type == "svc.api.fast")
        .unwrap()
        .clone();
    api.id = "new-api".into();
    copied.parts.push(api);
    assert!(source.check_board_unlocks(&level.spec, &copied).is_err());

    // A supplied part stays exempt when it is not locked, so a player can
    // change its props before its palette unlock.
    let mut unlocked = board.clone();
    unlocked
        .parts
        .iter_mut()
        .find(|part| part.part_type == "svc.api.fast")
        .unwrap()
        .locked = false;
    source.check_board_unlocks(&level.spec, &unlocked).unwrap();
    let mut open_spec = level.spec.clone();
    open_spec
        .given
        .parts
        .iter_mut()
        .find(|part| part.part_type == "svc.api.fast")
        .unwrap()
        .locked = false;
    source.check_board_unlocks(&open_spec, &unlocked).unwrap();

    // The same ID with another type is not the supplied part.
    let mut retyped = board.clone();
    let api_id = level
        .spec
        .given
        .parts
        .iter()
        .find(|part| part.part_type == "svc.api.fast")
        .unwrap()
        .id
        .clone();
    source
        .catalog
        .parts
        .get_mut("svc.api.node")
        .unwrap()
        .unlock_world = "chain".into();
    retyped
        .parts
        .iter_mut()
        .find(|part| part.id == api_id)
        .unwrap()
        .part_type = "svc.api.node".into();
    assert!(source.check_board_unlocks(&level.spec, &retyped).is_err());

    source
        .catalog
        .parts
        .get_mut("cache.redis")
        .unwrap()
        .unlock_world = "cache".into();
    let error = source.check_board_unlocks(&level.spec, &board).unwrap_err();
    assert!(error.to_string().contains("later world cache"));
}
