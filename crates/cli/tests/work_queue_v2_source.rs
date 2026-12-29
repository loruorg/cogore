//! Staged promotion boundary tests. These do not publish content or select a version.
use cogore_cli::source::{Source, read_json, write_json};
use cogore_content::{LevelSpec, PartCatalog, PriceTable};
use cogore_sim::{SimInput, SimOptions, resources::Resources, session::ControlSession};
use serde_json::{Value, json};
use std::{
    fs,
    path::{Path, PathBuf},
    sync::atomic::{AtomicU64, Ordering},
};

struct Scratch(PathBuf);
impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}
fn setup() -> (Scratch, LevelSpec, PartCatalog, PriceTable) {
    static NEXT: AtomicU64 = AtomicU64::new(0);
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let fixture: Value =
        read_json(&root.join("packages/board/src/model/queue-v2.fixture.json")).unwrap();
    let level: LevelSpec =
        serde_json::from_value(fixture["challenge"]["stages"][0]["level"].clone()).unwrap();
    let catalog: PartCatalog = serde_json::from_value(fixture["catalog"].clone()).unwrap();
    let scratch = Scratch(std::env::temp_dir().join(format!(
            "cogore-v2-source-{}-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos(),
            NEXT.fetch_add(1, Ordering::Relaxed)
        )));
    let content = scratch.0.join("packages/content");
    fs::create_dir_all(content.join("catalog/parts")).unwrap();
    fs::create_dir_all(content.join("prices")).unwrap();
    for entry in fs::read_dir(root.join("packages/content/catalog/parts")).unwrap() {
        let entry = entry.unwrap();
        if entry.path().extension().is_some_and(|ext| ext == "json") {
            fs::copy(
                entry.path(),
                content.join("catalog/parts").join(entry.file_name()),
            )
            .unwrap();
        }
    }
    for file in ["protocols.json", "network.json"] {
        fs::copy(
            root.join("packages/content/catalog").join(file),
            content.join("catalog").join(file),
        )
        .unwrap();
    }
    for entry in fs::read_dir(root.join("packages/content/prices")).unwrap() {
        let entry = entry.unwrap();
        if entry.path().extension().is_some_and(|ext| ext == "json") {
            fs::copy(entry.path(), content.join("prices").join(entry.file_name())).unwrap();
        }
    }
    let mut prices = serde_json::to_value(&Resources::builtin().prices).unwrap();
    prices["version"] = json!(level.price_table);
    for (id, part) in &catalog.parts {
        write_json(&content.join(format!("catalog/parts/{id}.json")), part).unwrap();
        prices["items"][id] = json!({"unit":"month","usd":1});
    }
    let prices: PriceTable = serde_json::from_value(prices).unwrap();
    write_json(
        &content.join(format!("prices/{}.json", prices.version)),
        &prices,
    )
    .unwrap();
    (scratch, level, catalog, prices)
}
#[test]
fn optional_roles_stay_out_of_base_and_checked_view_matches_native_resources() {
    let (scratch, level, catalog, prices) = setup();
    let base = Source::load(&scratch.0).unwrap();
    assert_eq!(
        serde_json::to_value(&base.catalog).unwrap(),
        serde_json::to_value(&Resources::builtin().catalog).unwrap()
    );
    let source = Source::load_work_queue_v2(&scratch.0, &level).unwrap();
    assert_eq!(source.catalog.parts.len(), base.catalog.parts.len() + 6);
    assert_eq!(source.catalog.version, level.given.catalog_version);
    for id in catalog.parts.keys() {
        assert!(!base.catalog.parts.contains_key(id));
    }
    let input = SimInput {
        level: level.clone(),
        board: level.given.clone(),
        seed: level.seed,
        options: SimOptions::default(),
        answer: None,
        checkpoints: vec![],
        lab: None,
        par: None,
    };
    let native = cogore_cli::verify::simulator(&source, &level)
        .unwrap()
        .checked_work_queue(&input)
        .unwrap();
    let loaded = ControlSession::load_work_queue_v2(
        &serde_json::to_string(&level).unwrap(),
        &serde_json::to_string(&prices).unwrap(),
        &serde_json::to_string(&catalog).unwrap(),
    )
    .unwrap();
    let checked = loaded.checked_work_queue("{}").unwrap();
    assert_eq!(
        serde_json::to_value(native.view().unwrap()).unwrap(),
        serde_json::to_value(checked.view().unwrap()).unwrap()
    );
}
#[test]
fn incomplete_unknown_and_malformed_roles_cannot_enter_an_exact_source() {
    for case in ["missing", "unknown", "port", "price"] {
        let (scratch, level, _, _) = setup();
        let content = scratch.0.join("packages/content");
        match case {
            "missing" => fs::remove_file(content.join("catalog/parts/queue.timer.json")).unwrap(),
            "unknown" => {
                let mut part: Value =
                    read_json(&content.join("catalog/parts/queue.timer.json")).unwrap();
                part["id"] = json!("queue.unlisted");
                write_json(&content.join("catalog/parts/queue.unlisted.json"), &part).unwrap();
            }
            "port" => {
                let path = content.join("catalog/parts/queue.timer.json");
                let mut part: Value = read_json(&path).unwrap();
                part["ports"][0]["dir"] = json!("in");
                write_json(&path, &part).unwrap();
            }
            _ => {
                let path = content.join(format!("prices/{}.json", level.price_table));
                let mut prices: Value = read_json(&path).unwrap();
                prices["items"]["queue.timer"]["unit"] = json!("gb");
                write_json(&path, &prices).unwrap();
            }
        }
        assert!(
            Source::load_work_queue_v2(&scratch.0, &level).is_err(),
            "{case}"
        );
    }
}
#[test]
fn other_models_and_changed_fixed_resources_are_rejected() {
    let (scratch, mut level, _, _) = setup();
    level.lab = None;
    assert!(Source::load_work_queue_v2(&scratch.0, &level).is_err());
    let (scratch, level, _, _) = setup();
    let path = scratch.0.join("packages/content/catalog/network.json");
    let mut network: Value = read_json(&path).unwrap();
    network["sameHostMs"] = json!(999);
    write_json(&path, &network).unwrap();
    assert!(Source::load_work_queue_v2(&scratch.0, &level).is_err());
}

#[path = "support/work_queue_v2_boundary.rs"]
mod boundary_fixture;
#[path = "support/work_queue_v1_source.rs"]
mod v1_fixture;
use cogore_cli::source;

#[test]
fn normal_source_builds_one_executable_pack_with_ordinary_and_v2_levels() {
    let (scratch, level, _, _) = setup();
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let content = scratch.0.join("packages/content");
    let (_old_scratch, legacy) = boundary_fixture::isolated();
    fn identities(value: &mut Value, catalog: &str, prices: &str) {
        match value {
            Value::Object(fields) => {
                if let Some(identity) = fields.get_mut("catalogVersion") {
                    *identity = json!(catalog);
                }
                if let Some(identity) = fields.get_mut("priceTable") {
                    *identity = json!(prices);
                }
                for value in fields.values_mut() {
                    identities(value, catalog, prices);
                }
            }
            Value::Array(values) => values
                .iter_mut()
                .for_each(|value| identities(value, catalog, prices)),
            _ => {}
        }
    }
    for relative in ["challenges", "text/en/challenges"] {
        for entry in fs::read_dir(legacy.content.join(relative)).unwrap() {
            let entry = entry.unwrap();
            let mut value: Value = read_json(&entry.path()).unwrap();
            identities(&mut value, &level.given.catalog_version, &level.price_table);
            write_json(&content.join(relative).join(entry.file_name()), &value).unwrap();
        }
    }
    fs::create_dir_all(content.join("levels/signal")).unwrap();
    for entry in fs::read_dir(root.join("packages/content/levels/signal")).unwrap() {
        let entry = entry.unwrap();
        if entry
            .file_name()
            .to_str()
            .unwrap()
            .starts_with("signal-01.")
        {
            fs::copy(
                entry.path(),
                content.join("levels/signal").join(entry.file_name()),
            )
            .unwrap();
        }
    }
    for relative in ["text/en/levels/signal/signal-01.json", "duel-pool.json"] {
        fs::create_dir_all(content.join(relative).parent().unwrap()).unwrap();
        fs::copy(
            root.join("packages/content").join(relative),
            content.join(relative),
        )
        .unwrap();
    }
    write_json(&content.join("duel-pool.json"), &vec!["signal-01"]).unwrap();
    let source = Source::load(&scratch.0).unwrap();
    assert_eq!(source.catalog.version, "1");
    let ordinary = source.load_level("signal-01").unwrap();
    let checked = cogore_cli::challenge::build_development(&source, "work-queue", &["en"]).unwrap();
    let output = scratch.0.join("packs");
    let mut changed = source.clone();
    changed
        .prices
        .get_mut(&level.price_table)
        .unwrap()
        .items
        .get_mut("queue.timer")
        .unwrap()
        .usd += 1.;
    assert!(
        cogore_cli::build::build_with_challenges(
            &changed,
            std::slice::from_ref(&ordinary),
            &["en"],
            &scratch.0.join("changed-packs"),
            false,
            std::slice::from_ref(&checked)
        )
        .is_err()
    );
    let manifest = cogore_cli::build::build_with_challenges(
        &source,
        std::slice::from_ref(&ordinary),
        &["en"],
        &output,
        false,
        std::slice::from_ref(&checked),
    )
    .unwrap();
    let pack = cogore_common::content::load(&output.join("manifest.json"), cogore_sim::SIM_VERSION)
        .unwrap();
    assert_eq!(pack.content_version, manifest.content_version);
    assert_eq!(pack.catalog.version, "1");
    assert_eq!(pack.work_queue_v2_catalog.as_ref().unwrap().parts.len(), 6);
    assert!(pack.levels.contains_key("signal-01"));
    assert_eq!(pack.challenges["work-queue"].stages.len(), 6);
    Resources::validate_pack(&pack).unwrap();
    let resources = Resources::for_pack(&pack, &ordinary.spec).unwrap();
    assert_eq!(
        serde_json::to_vec(&resources.catalog).unwrap(),
        serde_json::to_vec(&source.catalog).unwrap()
    );
    assert_eq!(
        serde_json::to_vec(&resources.prices).unwrap(),
        serde_json::to_vec(&source.prices[&ordinary.spec.price_table]).unwrap()
    );
    for stage in pack.challenges["work-queue"].stages.values() {
        let resources = Resources::for_pack(&pack, &stage.spec).unwrap();
        assert_eq!(resources.catalog.version, level.given.catalog_version);
        assert_eq!(
            resources.catalog.parts.len(),
            source.catalog.parts.len() + 6
        );
    }
}
