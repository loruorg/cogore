//! Exact V2 native inputs and cursor bytes for the separate WASM check.
use cogore_content::{
    BoardReference, BoardSnapshot, BuiltLevel, CorePack, LabSpec, PartCatalog, PriceTable,
};
use cogore_sim::{Simulator, session::ControlSession};
use serde_json::{Value, json};
use std::{
    collections::BTreeMap,
    fs,
    path::{Component, Path, PathBuf},
};

type Result<T> = std::result::Result<T, Box<dyn std::error::Error + Send + Sync>>;

fn read(path: &Path, hashes: &mut BTreeMap<String, String>) -> Result<Vec<u8>> {
    let path = path.canonicalize()?;
    let bytes = fs::read(&path)?;
    hashes.insert(
        path.to_str().ok_or("Path is not UTF-8.")?.into(),
        cogore_content::sha256(&bytes),
    );
    Ok(bytes)
}

fn board(
    root: &Path,
    reference: &BoardReference,
    hashes: &mut BTreeMap<String, String>,
) -> Result<BoardSnapshot> {
    let name = reference
        .board
        .strip_prefix("./")
        .unwrap_or(&reference.board);
    let path = Path::new(name);
    if path.is_absolute()
        || !path
            .components()
            .all(|part| matches!(part, Component::Normal(_)))
    {
        return Err("Board reference leaves the checked content directory.".into());
    }
    Ok(serde_json::from_slice(&read(
        &root.join("challenges").join(path),
        hashes,
    )?)?)
}

fn fixture(
    name: String,
    pack: &CorePack,
    built: &BuiltLevel,
    board: BoardSnapshot,
    catalog: &PartCatalog,
    expected_pass: bool,
) -> Result<Value> {
    let level = &built.spec;
    let prices = &pack.prices[&level.price_table];
    let mut control = ControlSession::load_work_queue_v2(
        &serde_json::to_string(level)?,
        &serde_json::to_string(prices)?,
        &serde_json::to_string(catalog)?,
    )?;
    assert!(
        control.set_board(&serde_json::to_string(&board)?)?.valid,
        "{name}: board check"
    );
    let options =
        json!({"seed":level.seed.to_string(),"par":built.par,"timeline":false,"visual":false});
    let encoded = options.to_string();
    let input = control.input(&encoded)?;
    let resources = cogore_sim::resources::Resources::for_pack(pack, level)?;
    let simulator = Simulator::new(
        resources.catalog.clone(),
        resources.protocols.clone(),
        resources.network.clone(),
        resources.prices.clone(),
    );
    let output = simulator.run(&input)?;
    assert_eq!(output.report.pass, expected_pass, "{name}: native report");
    assert_eq!(
        control.run_lab(&encoded)?,
        output,
        "{name}: full native resources and V2 loader differ"
    );
    let summary = output.clone().into_summary();
    let mut queue = simulator.checked_work_queue(&input)?;
    assert!(matches!(
        queue,
        cogore_sim::labs::checked_queue::CheckedQueueSession::V2(_)
    ));
    assert_eq!(
        queue.input_hash(),
        control.checked_work_queue(&encoded)?.input_hash(),
        "{name}: native resource identity differs"
    );
    let hash = |queue: &cogore_sim::labs::checked_queue::CheckedQueueSession| -> Result<String> {
        Ok(cogore_content::sha256(
            queue.view()?.encode_json()?.as_bytes(),
        ))
    };
    let mut cursor_hashes = vec![hash(&queue)?];
    while queue.step(1)? != 0 {
        cursor_hashes.push(hash(&queue)?);
    }
    assert_eq!(cursor_hashes.len(), queue.cursor() as usize + 1);
    let final_view = queue.view()?;
    let value = serde_json::to_value(&final_view)?;
    assert_eq!(
        value["result"]["passed"], expected_pass,
        "{name}: queue result"
    );
    assert_eq!(value["result"]["modelVersion"], "work-queue/2");
    // A final no-event call can publish Exhausted or Horizon at the same cursor.
    // Keep this distinct from the last event's live view.
    let mut scrub_hashes = Vec::with_capacity(cursor_hashes.len());
    for cursor in 0..cursor_hashes.len() {
        scrub_hashes.push(cogore_content::sha256(
            queue.scrub(cursor as u32)?.encode_json()?.as_bytes(),
        ));
    }
    let mut chunk_hashes = BTreeMap::new();
    for count in [7, 256] {
        let mut chunked = simulator.checked_work_queue(&input)?;
        let mut calls = Vec::new();
        loop {
            let advanced = chunked.step(count)?;
            calls.push(json!({"cursor":chunked.cursor(),"sha256":hash(&chunked)?}));
            if advanced == 0 {
                break;
            }
        }
        assert_eq!(hash(&chunked)?, hash(&queue)?);
        chunk_hashes.insert(count.to_string(), calls);
    }
    let before = hash(&queue)?;
    queue.finish()?;
    assert_eq!(
        hash(&queue)?,
        before,
        "{name}: repeated finish changed state"
    );
    Ok(
        json!({"name":name,"input":input,"options":options,"output":output,"summary":summary,"finalView":final_view,"cursorHashes":cursor_hashes,"scrubHashes":scrub_hashes,"chunkHashes":chunk_hashes}),
    )
}

fn main() -> Result<()> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.len() != 3 {
        return Err(
            "Use: work_queue_v2_fixture <manifest.json> <manifest-sha256> <content-directory>."
                .into(),
        );
    }
    let manifest_path = PathBuf::from(&args[0]).canonicalize()?;
    let content = PathBuf::from(&args[2]).canonicalize()?;
    let mut source_hashes = BTreeMap::new();
    let manifest_bytes = read(&manifest_path, &mut source_hashes)?;
    assert_eq!(
        cogore_content::sha256(&manifest_bytes),
        args[1],
        "Manifest pin changed."
    );
    assert_eq!(
        manifest_path.file_name().and_then(|name| name.to_str()),
        Some("manifest.json")
    );
    let manifest: cogore_content::PackManifest = serde_json::from_slice(&manifest_bytes)?;
    let pack = cogore_common::content::load(&manifest_path, cogore_sim::SIM_VERSION)?;
    assert_eq!(manifest.content_version, pack.content_version);
    assert_eq!(manifest.sim_version, pack.sim_version);
    let _ = read(
        &manifest_path.parent().unwrap().join(&manifest.core.path),
        &mut source_hashes,
    )?;
    cogore_sim::resources::Resources::validate_pack(&pack)?;
    let catalog = pack
        .work_queue_v2_catalog
        .clone()
        .ok_or("The V2 role catalog is absent.")?;
    let challenge = pack
        .challenges
        .get("work-queue")
        .ok_or("The queue challenge is absent.")?;
    assert_eq!(challenge.spec.stages.len(), 6);
    let mut fixtures = Vec::new();
    let mut prices: Option<PriceTable> = None;
    for stage in &challenge.spec.stages {
        let built = &challenge.stages[&stage.id];
        assert!(matches!(built.spec.lab, Some(LabSpec::WorkQueueV2 { .. })));
        assert_eq!(
            serde_json::to_value(&built.spec)?,
            serde_json::to_value(&stage.level)?
        );
        let price = pack.prices[&built.spec.price_table].clone();
        if let Some(previous) = &prices {
            assert_eq!(
                serde_json::to_value(previous)?,
                serde_json::to_value(&price)?
            );
        }
        prices = Some(price);
        for (kind, reference) in [
            ("reference", &built.spec.reference),
            ("alternative", &built.spec.alternatives[0]),
            ("naive", &built.spec.naive),
        ] {
            fixtures.push(fixture(
                format!("work-queue-{}-{kind}", stage.id),
                &pack,
                built,
                board(&content, reference, &mut source_hashes)?,
                &catalog,
                kind != "naive",
            )?);
        }
    }
    let last = challenge.spec.stages.last().unwrap();
    let mut burn = challenge.stages[&last.id].clone();
    burn.spec.seed = challenge.spec.burn_in.seed;
    burn.spec
        .events
        .extend(challenge.spec.burn_in.events.clone());
    for (kind, reference) in [
        ("reference", &burn.spec.reference),
        ("alternative", &burn.spec.alternatives[0]),
    ] {
        fixtures.push(fixture(
            format!("work-queue-burn-in-{kind}"),
            &pack,
            &burn,
            board(&content, reference, &mut source_hashes)?,
            &catalog,
            true,
        )?);
    }
    let mut first = challenge.stages[&challenge.spec.stages[0].id].clone();
    for (name, seed) in [("seed-one", 1), ("seed-u64-max", u64::MAX)] {
        // These are explicit trusted fixture variants. Runtime seed overrides remain invalid.
        first.spec.seed = seed;
        fixtures.push(fixture(
            format!("work-queue-{name}"),
            &pack,
            &first,
            board(&content, &first.spec.reference, &mut source_hashes)?,
            &catalog,
            true,
        )?);
    }
    assert_eq!(fixtures.len(), 22);
    println!(
        "{}",
        json!({"schema":2,"modelVersion":"work-queue/2","simVersion":cogore_sim::SIM_VERSION,"contentVersion":pack.content_version,"catalogVersion":catalog.version,"catalog":catalog,"prices":prices.unwrap(),"sourceHashes":source_hashes,"fixtures":fixtures})
    );
    Ok(())
}
