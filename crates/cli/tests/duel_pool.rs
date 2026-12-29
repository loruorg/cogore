use cogore_cli::{
    build,
    source::{Source, read_json},
    verify,
};
use cogore_content::{CorePack, LevelType};
use std::{fs, path::Path};

fn source() -> Source {
    Source::load(&Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")).unwrap()
}

#[test]
fn local_duel_pool_has_checked_board_tasks_and_rejects_invalid_entries() {
    let source = source();
    let ids = source.duel_pool().unwrap();
    assert_eq!(ids.len(), 60);
    for id in ids {
        let level = source.load_level(&id).unwrap();
        assert!(matches!(
            level.spec.level_type,
            LevelType::Build | LevelType::Fix | LevelType::Tune
        ));
        verify::validate_level_runs(&source, &level).unwrap();
    }
    for invalid in [
        vec![],
        vec!["signal-01".into(), "signal-01".into()],
        vec!["queue-06".into()],
        vec!["absent".into()],
    ] {
        assert!(source.validate_duel_pool(&invalid).is_err());
    }
    assert!(cogore_cli::release::check_release(&source).is_err());
}

#[test]
fn partial_pack_only_lists_duel_tasks_it_contains() {
    let source = source();
    let levels = source
        .selected_levels(Some("signal-01,wire-21,signal-05"))
        .unwrap();
    let output = std::env::temp_dir().join(format!("cogore-duel-pack-{}", std::process::id()));
    let manifest = build::build(&source, &levels, &["en"], &output, false).unwrap();
    let core: CorePack = read_json(&output.join(&manifest.core.path)).unwrap();
    assert_eq!(core.duel_pool, ["signal-01", "wire-21"]);
    assert!(core.duel_pool.iter().all(|id| core.levels.contains_key(id)));
    assert!(!core.duel_pool.contains(&"signal-05".into()));
    assert!(!core.levels.contains_key("wire-04"));
    fs::remove_dir_all(output).unwrap();
}
