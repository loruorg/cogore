//! training-cluster: a challenge of four Path stages on one GPU board (fit the
//! model, data parallel on rails, checkpoints, a straggler and a failed server).
#[path = "support/burn_in_pack.rs"]
mod burn_in_pack;
#[path = "../../../fixtures/support/path_current.rs"]
mod current;
use cogore_content::{PartCatalog, PhysicsCatalog};
use serde_json::Value;
use std::{fs, path::PathBuf};

const ID: &str = "training-cluster";

fn root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..")
}

#[test]
fn shared_assets_match_their_hashes() {
    let assets = root().join("packages/content/path").join(ID);
    let physics = fs::read_to_string(assets.join("physics.json")).unwrap();
    let typed = PhysicsCatalog::parse_json(&physics).unwrap();
    let physics_hash = cogore_content::path::physics_catalog_hash(&typed).unwrap();
    let extension: PartCatalog =
        serde_json::from_slice(&fs::read(assets.join("extension.json")).unwrap()).unwrap();
    let map: Value =
        serde_json::from_slice(&fs::read(assets.join("part-map.json")).unwrap()).unwrap();
    let version = map["partCatalog"]["version"].as_str().unwrap();
    let base = cogore_sim::resources::Resources::builtin();
    let parts_hash = current::parts_hash(&base.catalog, &extension, version);
    if std::env::var_os("PATH_AUTHOR_HASHES").is_some() {
        println!("HASHES {ID} physics={physics_hash} parts={parts_hash}");
    }
    assert_eq!(map["physics"]["sha256"], physics_hash);
    assert_eq!(map["partCatalog"]["sha256"], parts_hash);
}

#[test]
fn challenge_validates_with_carry_segments_and_burn_in() {
    let source = cogore_cli::source::Source::load(&root()).unwrap();
    let checked = cogore_cli::challenge::build_development(&source, ID, &["en"])
        .unwrap_or_else(|error| panic!("{error}"));
    let evidence = checked.evidence();
    assert_eq!(evidence.rejected_boards.len(), 3);
    for row in &evidence.rejected_boards {
        assert!(!row.report.as_ref().unwrap().report.pass, "{}", row.stage);
    }
    assert!(!evidence.carried.is_empty());
    for design in &evidence.carried {
        assert!(design.burn_in.report.pass, "{}", design.name);
    }
    assert_eq!(checked.built().stages.len(), 4);
    // The web runs the burn-in from its own checked Path pack: same reports.
    burn_in_pack::burn_in_pack_matches_the_challenge_check(ID, &checked);
}

#[test]
#[ignore = "author diagnosis"]
fn diagnose_stage_runs() {
    let source = cogore_cli::source::Source::load(&root()).unwrap();
    let extended = cogore_cli::challenge::generic::path_stage::source_for(&source, ID)
        .unwrap()
        .unwrap();
    let spec = extended.challenge_draft(ID).unwrap();
    for stage in &spec.stages {
        for kind in ["ref", "alt", "naive"] {
            let path = root()
                .join("packages/content/challenges")
                .join(format!("{ID}.{}.{kind}.json", stage.id));
            let board: cogore_content::BoardSnapshot =
                serde_json::from_slice(&fs::read(path).unwrap()).unwrap();
            let out = cogore_cli::challenge::generic::path_stage::run(
                &extended,
                &stage.level,
                board,
                None,
            )
            .unwrap();
            match out {
                Ok(out) => println!(
                    "{} {kind}: pass {} cost {} {:?} limits {:?}",
                    stage.id,
                    out.report.pass,
                    out.report.cost_usd_month,
                    out.report
                        .targets
                        .iter()
                        .map(|t| (t.metric, t.measured))
                        .collect::<Vec<_>>(),
                    out.report
                        .limits
                        .iter()
                        .filter(|l| !l.pass)
                        .map(|l| &l.text_key)
                        .collect::<Vec<_>>()
                ),
                Err(error) => println!("{} {kind}: error {error}", stage.id),
            }
        }
    }
}
