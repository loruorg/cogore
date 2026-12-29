//! Exact native queue inputs and outputs for the separate WASM proof.
use cogore_content::{
    BoardReference, BoardSnapshot, ChallengeSpec, LevelSpec, PartCatalog, PartSpec, PriceTable,
};
use cogore_sim::{Simulator, resources::Resources, session::ControlSession};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::{collections::BTreeMap, fs, path::Path};

type Result<T> = std::result::Result<T, Box<dyn std::error::Error>>;

fn sha256(bytes: &[u8]) -> String {
    const HEX: &[u8; 16] = b"0123456789abcdef";
    let mut encoded = String::with_capacity(64);
    for byte in Sha256::digest(bytes).iter().copied() {
        encoded.push(HEX[(byte >> 4) as usize] as char);
        encoded.push(HEX[(byte & 15) as usize] as char);
    }
    encoded
}

fn read<T: serde::de::DeserializeOwned>(
    root: &Path,
    path: &str,
    hashes: &mut BTreeMap<String, String>,
) -> Result<T> {
    let bytes = fs::read(root.join(path))?;
    hashes.insert(path.into(), sha256(&bytes));
    // Decode the original file bytes. A Value would lose queue number tokens.
    Ok(serde_json::from_slice(&bytes)?)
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
    read(
        root,
        &format!("crates/cli/tests/fixtures/work-queue-v1/challenges/{name}"),
        hashes,
    )
}

fn fixture(
    name: String,
    level: &LevelSpec,
    board: &BoardSnapshot,
    prices: &PriceTable,
    catalog_version: &str,
    seed: u64,
    expected_pass: bool,
) -> Result<Value> {
    let mut control = ControlSession::load(
        &serde_json::to_string(level)?,
        &serde_json::to_string(prices)?,
        catalog_version,
    )?;
    assert!(control.set_board(&serde_json::to_string(board)?)?.valid);
    let options = json!({"seed":seed.to_string()});
    let encoded_options = options.to_string();
    let input = control.input(&encoded_options)?;
    let output = control.run_lab(&encoded_options)?;
    assert_eq!(output.report.pass, expected_pass, "{name}");
    assert_eq!(
        Simulator::with_prices(prices.clone()).run(&input)?,
        output,
        "{name}: native report entry points differ"
    );
    let summary = output.clone().into_summary();
    let mut queue = control.work_queue(&encoded_options)?;
    let hash_view = |queue: &cogore_sim::labs::work_queue::WorkQueueSession| -> Result<String> {
        Ok(sha256(queue.view().encode_json()?.as_bytes()))
    };
    let mut cursor_hashes = vec![hash_view(&queue)?];
    while queue.step(1)? != 0 {
        cursor_hashes.push(hash_view(&queue)?);
    }
    assert_eq!(cursor_hashes.len(), queue.cursor() as usize + 1);
    let final_view = queue.view();
    assert_eq!(
        final_view.result.pass, expected_pass,
        "{name}: queue result"
    );
    assert_eq!(
        cursor_hashes.last().unwrap(),
        &hash_view(&queue)?,
        "{name}: finish changed state without an event"
    );
    for (cursor, expected) in cursor_hashes.iter().enumerate() {
        let actual = queue.scrub(cursor as u32)?.encode_json()?;
        assert_eq!(
            &sha256(actual.as_bytes()),
            expected,
            "{name}: native cursor {cursor}"
        );
    }
    Ok(json!({
        "name":name,
        "input":input,
        "options":options,
        "output":output,
        "summary":summary,
        "finalView":final_view,
        "cursorHashes":cursor_hashes,
    }))
}

fn main() -> Result<()> {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let mut source_hashes = BTreeMap::new();
    let challenge: ChallengeSpec = read(
        &root,
        "crates/cli/tests/fixtures/work-queue-v1/challenges/work-queue.json",
        &mut source_hashes,
    )?;
    assert_eq!(challenge.id, "work-queue");
    assert_eq!(challenge.stages.len(), 6);
    let prices: PriceTable = read(
        &root,
        "packages/content/prices/2026-10.json",
        &mut source_hashes,
    )?;
    let resources = Resources::builtin();
    let mut catalog = PartCatalog {
        version: "1".into(),
        ..Default::default()
    };
    let mut part_paths = fs::read_dir(root.join("packages/content/catalog/parts"))?
        .map(|entry| entry.map(|entry| entry.path()))
        .collect::<std::result::Result<Vec<_>, _>>()?;
    part_paths.sort();
    for path in part_paths {
        if path
            .extension()
            .is_some_and(|extension| extension == "json")
        {
            if path
                .file_stem()
                .and_then(|name| name.to_str())
                .is_some_and(|id| {
                    cogore_content::lab_scope::lab_part_scope(id)
                        == Some(cogore_content::lab_scope::LabPartScope::WorkQueueV2)
                })
            {
                continue;
            }
            let relative = path
                .strip_prefix(&root)?
                .to_str()
                .ok_or("Catalog path is not UTF-8.")?;
            let part: PartSpec = read(&root, relative, &mut source_hashes)?;
            assert!(catalog.parts.insert(part.id.clone(), part).is_none());
        }
    }
    assert_eq!(
        serde_json::to_value(&catalog)?,
        serde_json::to_value(&resources.catalog)?,
        "Native catalog differs from the current source files"
    );
    let catalog_version = &catalog.version;
    let mut fixtures = Vec::new();
    for stage in &challenge.stages {
        let level = &stage.level;
        assert_eq!(level.sim_version, cogore_sim::SIM_VERSION);
        for (kind, reference) in [
            ("reference", &level.reference),
            ("alternative", &level.alternatives[0]),
            ("naive", &level.naive),
        ] {
            let board = board(&root, reference, &mut source_hashes)?;
            fixtures.push(fixture(
                format!("{}-{kind}", level.id),
                level,
                &board,
                &prices,
                catalog_version,
                level.seed,
                kind != "naive",
            )?);
        }
    }
    let last = &challenge.stages.last().unwrap().level;
    let mut burn_in = last.clone();
    burn_in.seed = challenge.burn_in.seed;
    burn_in.events.extend(challenge.burn_in.events.clone());
    for (kind, reference) in [
        ("reference", &last.reference),
        ("alternative", &last.alternatives[0]),
    ] {
        let board = board(&root, reference, &mut source_hashes)?;
        fixtures.push(fixture(
            format!("work-queue-burn-in-{kind}"),
            &burn_in,
            &board,
            &prices,
            catalog_version,
            burn_in.seed,
            true,
        )?);
    }
    let first = &challenge.stages[0].level;
    let reference = board(&root, &first.reference, &mut source_hashes)?;
    for (name, seed) in [("seed-one", 1), ("seed-u64-max", u64::MAX)] {
        fixtures.push(fixture(
            format!("work-queue-{name}"),
            first,
            &reference,
            &prices,
            catalog_version,
            seed,
            true,
        )?);
    }
    assert_eq!(fixtures.len(), 22);
    println!(
        "{}",
        json!({
            "schema":1,
            "simVersion":cogore_sim::SIM_VERSION,
            "catalogVersion":catalog_version,
            "prices":prices,
            "sourceHashes":source_hashes,
            "fixtures":fixtures,
        })
    );
    Ok(())
}
