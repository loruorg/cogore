//! Core bosses in development packs: the challenge stage shape, measured par and texts.
use cogore_cli::{
    build, core_boss,
    source::{LOCALES, Source, read_json},
};
use cogore_content::{CorePack, Locale, LocalePack};
use std::{fs, path::Path};

fn source() -> Source {
    Source::load(&Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")).unwrap()
}

#[test]
fn a_boss_enters_the_pack_with_its_stages_par_and_english_text() {
    let source = source();
    let boss = core_boss::build_development(&source, "boss-shortener", &LOCALES).unwrap();
    let built = boss.built();
    assert_eq!(built.spec.id.as_str(), "boss-shortener");
    assert_eq!(
        built.stages.keys().map(String::as_str).collect::<Vec<_>>(),
        ["s1", "s2", "s3"]
    );
    for (index, stage) in built.spec.stages.iter().enumerate() {
        let level = &built.stages[&stage.id];
        // The pack stage is the authored stage level, with the par of its reference.
        assert_eq!(
            serde_json::to_value(&level.spec).unwrap(),
            serde_json::to_value(&stage.level).unwrap()
        );
        assert_eq!(stage.carry_board, index > 0);
        assert!(level.par.cost_usd_month > 0.0 && level.par.p99_ms > 0.0);
        assert!(level.boards.is_empty());
    }
    assert!(boss.texts().contains_key(&Locale::En));

    let output = std::env::temp_dir().join(format!("cogore-boss-pack-{}", std::process::id()));
    let levels = source.selected_levels(Some("signal-01")).unwrap();
    let manifest = build::build_with_content(
        &source,
        &levels,
        &["en"],
        &output,
        false,
        &[],
        std::slice::from_ref(&boss),
    )
    .unwrap();
    let core: CorePack = read_json(&output.join(&manifest.core.path)).unwrap();
    let packed = &core.bosses.as_ref().unwrap()["boss-shortener"];
    assert_eq!(
        serde_json::to_value(packed).unwrap(),
        serde_json::to_value(built).unwrap()
    );
    let english: LocalePack = read_json(&output.join(&manifest.locales[&Locale::En].path)).unwrap();
    let text = &english.bosses.as_ref().unwrap()["boss-shortener"];
    assert_eq!(
        text.stages.keys().map(String::as_str).collect::<Vec<_>>(),
        ["s1", "s2", "s3"]
    );
    fs::remove_dir_all(&output).unwrap();

    // A pack with no boss keeps the old bytes: no bosses key at all.
    let plain = build::build(&source, &levels, &["en"], &output, false).unwrap();
    let bytes = fs::read_to_string(output.join(&plain.core.path)).unwrap();
    assert!(!bytes.contains("\"bosses\""));
    let text = fs::read_to_string(output.join(&plain.locales[&Locale::En].path)).unwrap();
    assert!(!text.contains("\"bosses\""));
    let old: CorePack = serde_json::from_str(&bytes).unwrap();
    assert!(old.bosses.is_none());
    fs::remove_dir_all(output).unwrap();
}

#[test]
fn an_unknown_boss_cannot_enter_a_pack() {
    assert!(core_boss::build_development(&source(), "boss-unknown", &["en"]).is_err());
}
