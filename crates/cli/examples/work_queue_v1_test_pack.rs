//! Fresh local V1 E2E packs use fixed authored inputs and the checked native builder.
use cogore_cli::{challenge, source};
use cogore_content::{CorePack, LabSpec};
use cogore_sim::resources::Resources;
use serde_json::json;
use std::{collections::BTreeMap, fs, path::Path};

#[path = "../tests/support/work_queue_v1_source.rs"]
mod fixed;

type Result<T> = std::result::Result<T, Box<dyn std::error::Error + Send + Sync>>;

fn main() -> Result<()> {
    let args: Vec<_> = std::env::args_os().skip(1).collect();
    if args.len() != 1 {
        return Err("Use: work_queue_v1_test_pack <new-local-output-directory>.".into());
    }
    let requested = Path::new(&args[0]);
    if requested.exists() {
        return Err("The V1 test output directory must not exist.".into());
    }
    let parent = requested
        .parent()
        .ok_or("Output parent is missing.")?
        .canonicalize()?;
    let name = requested.file_name().ok_or("Output name is missing.")?;
    let output = parent.join(name);
    let root = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .canonicalize()?;
    // This example serves the local runner only. It never writes public packs.
    let local = root.join(".local").canonicalize()?;
    if !output.starts_with(&local) {
        return Err("V1 E2E output must be inside the local task directory.".into());
    }
    let resource_fixture = root.join("crates/cli/tests/fixtures/work-queue-v1");
    let resource_manifest = resource_fixture.join("resources.json");
    let resource_root = resource_fixture.join("resources");
    let pinned: serde_json::Value = source::read_json(&resource_manifest)?;
    let files = pinned["files"]
        .as_object()
        .ok_or("Fixed resource pins are missing.")?;
    if pinned["schema"] != 1 || files.len() != 115 {
        return Err("Fixed resource pins are invalid.".into());
    }
    for (relative, expected) in files {
        if !relative.starts_with("packages/content/")
            || !Path::new(relative)
                .components()
                .all(|part| matches!(part, std::path::Component::Normal(_)))
        {
            return Err("A fixed resource path is invalid.".into());
        }
        let bytes = fs::read(resource_root.join(relative))?;
        if expected["bytes"].as_u64() != Some(bytes.len() as u64)
            || expected["sha256"].as_str() != Some(cogore_content::sha256(&bytes).as_str())
        {
            return Err(format!("A fixed V1 resource changed: {relative}.").into());
        }
    }
    let fixed_resources = source::Source::load(&resource_root)?;
    let mut source = source::Source::load(&root)?;
    source.catalog = fixed_resources.catalog;
    source.protocols = fixed_resources.protocols;
    source.network = fixed_resources.network;
    source.prices = fixed_resources.prices;
    if source.prices.len() != 1 {
        return Err("V1 test prices must have one fixed table.".into());
    }
    let mut author = fixed::source();
    author.catalog = source.catalog.clone();
    author.protocols = source.protocols.clone();
    author.network = source.network.clone();
    author.prices = source.prices.clone();
    let fixture_manifest = author.content.join("manifest.json");
    let fixture_bytes = fs::read(&fixture_manifest)?;
    let checked = challenge::build_development(&author, "work-queue", &source::LOCALES)?;
    if checked
        .built()
        .spec
        .stages
        .iter()
        .any(|stage| !matches!(stage.level.lab, Some(LabSpec::WorkQueue { .. })))
    {
        return Err("The fixed V1 challenge contains another model.".into());
    }
    // New core levels use the current development pack. This V1 test pack
    // keeps the original resource set and its 42 ordinary level scope.
    let levels = source.selected_levels(Some("signal,wire,queue-02,queue-03"))?;
    fs::create_dir(&output)?;
    let packs = output.join("packs");
    let manifest = cogore_cli::build::build_with_challenges(
        &source,
        &levels,
        &["en"],
        &packs,
        false,
        &[checked],
    )?;
    let built =
        cogore_common::content::load(&packs.join("manifest.json"), cogore_sim::SIM_VERSION)?;
    check_output(&built, &source)?;
    let inputs = BTreeMap::from([
        (
            resource_manifest.to_string_lossy().to_string(),
            cogore_content::sha256(&fs::read(&resource_manifest)?),
        ),
        (
            fixture_manifest.to_string_lossy().to_string(),
            cogore_content::sha256(&fixture_bytes),
        ),
        (
            resource_root
                .join("packages/content/prices/2026-10.json")
                .to_string_lossy()
                .to_string(),
            cogore_content::sha256(&fs::read(
                resource_root.join("packages/content/prices/2026-10.json"),
            )?),
        ),
    ]);
    source::write_json(
        &output.join("result.json"),
        &json!({
            "schema":1,"kind":"work-queue-v1-test-pack","modelVersion":"work-queue/1",
            "manifest":packs.join("manifest.json"),"manifestSha256":cogore_content::sha256(&fs::read(packs.join("manifest.json"))?),
            "contentVersion":manifest.content_version,"contentDirectory":author.content,
            "fixedAuthorInputs":inputs,"ordinaryLevels":built.levels.len(),"challengeLocales":manifest.locales.len(),
            "resourceDirectory":resource_root,
            "scope":"Fresh native V1 tests with 115 pinned historical resource files and 42 ordinary levels. Current new levels use a separate pack. This is not archived-engine history execution."
        }),
    )?;
    println!("{}", output.join("result.json").display());
    Ok(())
}

fn check_output(pack: &CorePack, source: &source::Source) -> Result<()> {
    if pack.work_queue_v2_catalog.is_some() || pack.catalog.version != "1" || pack.prices.len() != 1
    {
        return Err("The V1 test pack contains other resources.".into());
    }
    if serde_json::to_vec(&(&pack.catalog, &pack.protocols, &pack.network, &pack.prices))?
        != serde_json::to_vec(&(
            &source.catalog,
            &source.protocols,
            &source.network,
            &source.prices,
        ))?
    {
        return Err("The built V1 pack differs from its pinned historical resources.".into());
    }
    Resources::validate_pack(pack)?;
    let challenge = pack
        .challenges
        .get("work-queue")
        .ok_or("The V1 challenge is missing.")?;
    if challenge.stages.len() != 6
        || challenge
            .stages
            .values()
            .any(|stage| !matches!(stage.spec.lab, Some(LabSpec::WorkQueue { .. })))
    {
        return Err("The V1 test pack contains another model.".into());
    }
    for prerequisite in &challenge.spec.prerequisites {
        if !pack.levels.contains_key(prerequisite) {
            return Err("A V1 challenge prerequisite is missing.".into());
        }
    }
    Ok(())
}
