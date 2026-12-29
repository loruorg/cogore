use crate::{
    Result,
    source::{LoadedLevel, Source, write_json},
    verify::{Evidence, validate_level_runs},
};
use cogore_content::*;
use std::{
    collections::{BTreeMap, BTreeSet},
    fs,
    path::Path,
};

pub fn build(
    source: &Source,
    levels: &[LoadedLevel],
    locales: &[&str],
    output: &Path,
    complete: bool,
) -> Result<PackManifest> {
    build_with_challenges(source, levels, locales, output, complete, &[])
}

pub fn build_with_challenges(
    source: &Source,
    levels: &[LoadedLevel],
    locales: &[&str],
    output: &Path,
    complete: bool,
    challenges: &[crate::challenge::ValidatedChallenge],
) -> Result<PackManifest> {
    build_with_content(source, levels, locales, output, complete, challenges, &[])
}

/// A partial development pack with levels, challenges and core bosses. Each input
/// passed its native checks before this call.
pub fn build_with_content(
    source: &Source,
    levels: &[LoadedLevel],
    locales: &[&str],
    output: &Path,
    complete: bool,
    challenges: &[crate::challenge::ValidatedChallenge],
    bosses: &[crate::core_boss::ValidatedBoss],
) -> Result<PackManifest> {
    if complete {
        crate::release::check_release(source)?;
        return Err("Complete release pack assembly still needs validated challenge stages, daily reserves, and concept boards. No release pack was written.".into());
    }
    for locale in locales {
        crate::translate::require_publication_proof(source, levels, locale)?;
    }
    let level_locales: BTreeSet<Locale> = locales
        .iter()
        .map(|locale| serde_json::from_value(serde_json::json!(locale)))
        .collect::<std::result::Result<_, _>>()?;
    let mut pack_locales = level_locales.clone();
    let mut challenge_specs = BTreeMap::new();
    let mut challenge_evidence = BTreeMap::new();
    for challenge in challenges {
        let id = &challenge.built().spec.id;
        if challenge_specs
            .insert(id.clone(), challenge.built().clone())
            .is_some()
        {
            return Err(format!("Duplicate challenge {id}.").into());
        }
        pack_locales.extend(challenge.texts().keys().copied());
        challenge_evidence.insert(id.clone(), challenge.evidence());
    }
    let mut boss_specs = BTreeMap::new();
    let mut boss_evidence = BTreeMap::new();
    for boss in bosses {
        let id = boss.built().spec.id.as_str().to_owned();
        if boss_specs
            .insert(id.clone(), boss.built().clone())
            .is_some()
        {
            return Err(format!("Duplicate core boss {id}.").into());
        }
        boss_evidence.insert(id, boss.evidence().summary());
    }
    let mut built = BTreeMap::new();
    let mut reserves = BTreeMap::new();
    let mut evidence: BTreeMap<String, Evidence> = BTreeMap::new();
    for level in levels {
        let proof = validate_level_runs(source, level)?;
        let mut boards = BTreeMap::new();
        if let Some(choose) = &level.spec.choose {
            for option in choose.simulate.values() {
                boards.insert(
                    option.board.board.clone(),
                    source.load_board(level, &option.board)?,
                );
            }
        }
        let destination = if source.is_reserve(level) {
            &mut reserves
        } else {
            &mut built
        };
        destination.insert(
            level.spec.id.clone(),
            BuiltLevel {
                spec: level.spec.clone(),
                par: proof.par.clone(),
                boards,
            },
        );
        let mut proof = proof;
        proof.drop_frames();
        evidence.insert(level.spec.id.clone(), proof);
    }
    // Each included level has passed the real design checks above. A partial
    // pack must not advertise pool levels absent from that pack.
    let duel_pool = source
        .duel_pool()?
        .into_iter()
        .filter(|id| built.contains_key(id))
        .collect();
    // Concept and comparison pages: each page passes its checks and its simulator runs
    // before it enters the pack; a failing draft page is left out with a warning. The
    // release check is strict. A page links only to levels the web finds.
    let (pages, _) = crate::concepts::development(source, locales)?;
    let mut core = CorePack {
        schema: 1,
        content_version: String::new(),
        sim_version: cogore_sim::SIM_VERSION.into(),
        catalog: source.catalog.clone(),
        work_queue_v2_catalog: None,
        protocols: source.protocols.clone(),
        network: source.network.clone(),
        prices: source.prices.clone(),
        levels: built,
        challenges: challenge_specs,
        bosses: (!boss_specs.is_empty()).then_some(boss_specs),
        concepts: pages.concepts.clone(),
        comparisons: pages.comparisons.clone(),
        daily_reserve: reserves,
        duel_pool,
    };
    select_queue_catalog(&mut core, challenges)?;
    cogore_sim::resources::Resources::validate_pack(&core)?;
    let mut packs = BTreeMap::new();
    for locale_enum in pack_locales {
        let locale_value = serde_json::to_value(locale_enum)?;
        let locale = locale_value.as_str().ok_or("Invalid locale")?;
        let mut texts = BTreeMap::new();
        let mut reserve_texts = BTreeMap::new();
        for level in levels
            .iter()
            .filter(|_| level_locales.contains(&locale_enum))
        {
            let destination = if source.is_reserve(level) {
                &mut reserve_texts
            } else {
                &mut texts
            };
            destination.insert(level.spec.id.clone(), source.text(level, locale)?);
        }
        let challenge_texts = challenges
            .iter()
            .filter_map(|entry| {
                entry
                    .texts()
                    .get(&locale_enum)
                    .map(|text| (entry.built().spec.id.clone(), text.clone()))
            })
            .collect();
        let boss_texts: BTreeMap<String, CoreBossText> = bosses
            .iter()
            .filter_map(|entry| {
                entry
                    .texts()
                    .get(&locale_enum)
                    .map(|text| (entry.built().spec.id.as_str().to_owned(), text.clone()))
            })
            .collect();
        let (concept_texts, comparison_texts) = crate::concepts::texts(source, &pages, locale)?;
        packs.insert(
            locale_enum,
            LocalePack {
                schema: 1,
                content_version: String::new(),
                locale: locale_enum,
                levels: texts,
                challenges: challenge_texts,
                bosses: (!boss_texts.is_empty()).then_some(boss_texts),
                concepts: concept_texts,
                comparisons: comparison_texts,
                daily_reserve: reserve_texts,
            },
        );
    }
    // Preserve V1 bytes. V2 binds every resource in its input hash, so integral
    // floats must survive the native and browser JSON readers without rounding.
    let exact_integers = has_work_queue_v2(&core);
    let mut digest = pack_bytes(&core, exact_integers)?;
    digest.extend_from_slice(&pack_bytes(&packs, exact_integers)?);
    let version = format!("dev-{}", &sha256(&digest)[..16]);
    core.content_version = version.clone();
    let folder = output.join(&version);
    fs::create_dir_all(&folder)?;
    let bytes = pack_bytes(&core, exact_integers)?;
    fs::write(folder.join("core.json"), &bytes)?;
    let core_asset = PackAsset {
        path: format!("{version}/core.json"),
        sha256: sha256(&bytes),
        bytes: bytes.len() as u64,
    };
    let mut assets = BTreeMap::new();
    for (locale, mut pack) in packs {
        pack.content_version = version.clone();
        let bytes = pack_bytes(&pack, exact_integers)?;
        let key = serde_json::to_value(locale)?
            .as_str()
            .ok_or("Invalid locale")?
            .to_owned();
        fs::write(folder.join(format!("{key}.json")), &bytes)?;
        assets.insert(
            locale,
            PackAsset {
                path: format!("{version}/{key}.json"),
                sha256: sha256(&bytes),
                bytes: bytes.len() as u64,
            },
        );
    }
    let manifest = PackManifest {
        schema: 1,
        content_version: version,
        sim_version: cogore_sim::SIM_VERSION.into(),
        core: core_asset,
        locales: assets,
        path: None,
    };
    write_json(&output.join("manifest.json"), &manifest)?;
    let report = source
        .root
        .join(".local/content-evidence")
        .join(format!("{}.json", manifest.content_version));
    let mut record = serde_json::json!({"complete":false,"scope":"partial development pack","levelCount":levels.len(),"expectedLevelCount":crate::expected::CAMPAIGN_LEVEL_COUNT,"evidence":evidence,"challenges":challenge_evidence,"bosses":boss_evidence});
    without_frames(&mut record);
    write_json(&report, &record)?;
    remove_stale_development_packs(output, &manifest.content_version)?;
    Ok(manifest)
}

/// The author record keeps each run report and its timeline IDs, not the per-tick frames:
/// with every challenge stage the frames make the file many gigabytes.
fn without_frames(value: &mut serde_json::Value) {
    match value {
        serde_json::Value::Object(map) => {
            if let Some(serde_json::Value::Object(timeline)) = map.get_mut("timeline") {
                timeline.remove("frames");
            }
            map.values_mut().for_each(without_frames);
        }
        serde_json::Value::Array(items) => items.iter_mut().for_each(without_frames),
        _ => {}
    }
}

fn select_queue_catalog(
    core: &mut CorePack,
    challenges: &[crate::challenge::ValidatedChallenge],
) -> Result<()> {
    let mut selected: Option<PartCatalog> = None;
    for challenge in challenges {
        if !challenge
            .built()
            .stages
            .values()
            .any(|stage| matches!(stage.spec.lab, Some(LabSpec::WorkQueueV2 { .. })))
        {
            continue;
        }
        if !challenge.matches_pack_resources(core)? {
            return Err("The pack resources differ from the validated V2 challenge.".into());
        }
        let resource = challenge.resource_catalog();
        let mut roles = PartCatalog {
            version: resource.version.clone(),
            ..Default::default()
        };
        for (id, scope) in lab_scope::LAB_ONLY_PARTS {
            if scope == lab_scope::LabPartScope::WorkQueueV2 {
                let part = resource
                    .parts
                    .get(id)
                    .ok_or("A validated V2 role is missing.")?;
                roles.parts.insert(id.into(), part.clone());
            }
        }
        let mut fixed = resource.clone();
        fixed.version = "1".into();
        for id in roles.parts.keys() {
            fixed.parts.remove(id);
        }
        if serde_json::to_vec(&fixed)?
            != serde_json::to_vec(&cogore_sim::resources::Resources::builtin().catalog)?
        {
            return Err("The validated V2 source does not contain the exact fixed base.".into());
        }
        if let Some(previous) = &selected {
            if serde_json::to_vec(previous)? != serde_json::to_vec(&roles)? {
                return Err("Challenges select different V2 catalogs.".into());
            }
        } else {
            selected = Some(roles);
        }
    }
    if let Some(roles) = selected {
        // Explicit author V2 views also contain the fixed base. Normalize only
        // after the V2 source has supplied the complete validated role set.
        if core.catalog.version == roles.version {
            core.catalog.version = "1".into();
            for id in roles.parts.keys() {
                core.catalog.parts.remove(id);
            }
        }
        core.work_queue_v2_catalog = Some(roles);
    }
    Ok(())
}

fn has_work_queue_v2(core: &CorePack) -> bool {
    core.challenges.values().any(|challenge| {
        challenge
            .stages
            .values()
            .any(|stage| matches!(stage.spec.lab, Some(LabSpec::WorkQueueV2 { .. })))
    })
}

fn pack_bytes(value: &impl serde::Serialize, exact_integers: bool) -> Result<Vec<u8>> {
    if !exact_integers {
        return Ok(serde_json::to_vec(value)?);
    }
    fn exact(value: &mut serde_json::Value) {
        match value {
            serde_json::Value::Number(number) if number.is_f64() => {
                let n = number.as_f64().expect("JSON number is finite");
                if n.fract() == 0.0
                    && n.abs() <= 9_007_199_254_740_991.0
                    && !(n == 0.0 && n.is_sign_negative())
                {
                    *number = serde_json::Number::from(n as i64);
                }
            }
            serde_json::Value::Array(items) => items.iter_mut().for_each(exact),
            serde_json::Value::Object(fields) => fields.values_mut().for_each(exact),
            _ => {}
        }
    }
    let mut value = serde_json::to_value(value)?;
    exact(&mut value);
    Ok(serde_json::to_vec(&value)?)
}

fn remove_stale_development_packs(output: &Path, current: &str) -> Result<()> {
    if !current.starts_with("dev-") {
        return Ok(());
    }
    for entry in fs::read_dir(output)? {
        let entry = entry?;
        let name = entry.file_name();
        let Some(name) = name.to_str() else { continue };
        let version = name.strip_prefix("dev-");
        if name != current
            && version.is_some_and(|hash| {
                hash.len() == 16 && hash.bytes().all(|byte| byte.is_ascii_hexdigit())
            })
            && entry.file_type()?.is_dir()
        {
            fs::remove_dir_all(entry.path())?;
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn cleanup_keeps_the_current_pack_and_all_release_history() {
        let folder = std::env::temp_dir().join(format!(
            "cogore-packs-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        for name in [
            "dev-1111111111111111",
            "dev-2222222222222222",
            "release-2026-10",
            "dev-notes",
        ] {
            fs::create_dir_all(folder.join(name)).unwrap();
        }
        remove_stale_development_packs(&folder, "dev-2222222222222222").unwrap();
        assert!(!folder.join("dev-1111111111111111").exists());
        for name in ["dev-2222222222222222", "release-2026-10", "dev-notes"] {
            assert!(folder.join(name).is_dir());
        }
        remove_stale_development_packs(&folder, "release-2026-10").unwrap();
        assert!(folder.join("dev-2222222222222222").is_dir());
        fs::remove_dir_all(folder).unwrap();
    }

    #[test]
    fn author_record_drops_only_the_timeline_frames() {
        let mut record = serde_json::json!({"a": [{"report": {"pass": true}, "timeline": {
            "tickSeconds": 1.0, "partIds": ["api"], "frames": [{"tick": 0}], "keyframeTicks": [0]
        }}], "frames": [1]});
        without_frames(&mut record);
        assert_eq!(
            record,
            serde_json::json!({"a": [{"report": {"pass": true}, "timeline": {
                "tickSeconds": 1.0, "partIds": ["api"], "keyframeTicks": [0]
            }}], "frames": [1]})
        );
    }
}

#[cfg(test)]
mod v2_pack_tests {
    use super::*;
    use crate::v1_fixture;

    #[test]
    fn v2_integer_tokens_preserve_the_exact_js_bound_and_other_numbers() {
        let values: [f64; 6] = [
            9_007_199_254_740_991.0,
            -9_007_199_254_740_991.0,
            -0.0,
            0.0,
            1.25,
            9_007_199_254_740_992.0,
        ];
        let bytes = pack_bytes(&values, true).unwrap();
        let encoded = std::str::from_utf8(&bytes).unwrap();
        assert_eq!(
            encoded,
            "[9007199254740991,-9007199254740991,-0.0,0,1.25,9007199254740992.0]"
        );
        let loaded: Vec<f64> = serde_json::from_slice(&bytes).unwrap();
        for (a, b) in values.into_iter().zip(loaded) {
            assert_eq!(a.to_bits(), b.to_bits());
        }
    }

    fn source_core() -> CorePack {
        let source = Source::load(&Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")).unwrap();
        CorePack {
            schema: 1,
            content_version: String::new(),
            sim_version: cogore_sim::SIM_VERSION.into(),
            catalog: source.catalog,
            work_queue_v2_catalog: None,
            protocols: source.protocols,
            network: source.network,
            prices: source.prices,
            levels: BTreeMap::new(),
            challenges: BTreeMap::new(),
            bosses: None,
            concepts: BTreeMap::new(),
            comparisons: BTreeMap::new(),
            daily_reserve: BTreeMap::new(),
            duel_pool: vec![],
        }
    }

    #[test]
    fn v2_emitted_core_keeps_the_exact_native_source_catalog() {
        let core = source_core();
        let bytes = pack_bytes(&core, true).unwrap();
        let loaded: CorePack = serde_json::from_slice(&bytes).unwrap();
        assert_eq!(
            serde_json::to_value(&loaded.catalog).unwrap(),
            serde_json::to_value(&core.catalog).unwrap()
        );
        assert_eq!(
            serde_json::to_value(&loaded.protocols).unwrap(),
            serde_json::to_value(&core.protocols).unwrap()
        );
        assert_eq!(
            serde_json::to_value(&loaded.network).unwrap(),
            serde_json::to_value(&core.network).unwrap()
        );
        assert_eq!(
            serde_json::to_value(&loaded.prices).unwrap(),
            serde_json::to_value(&core.prices).unwrap()
        );
    }

    #[test]
    fn v1_pack_bytes_and_digest_input_keep_the_previous_encoder() {
        let mut core = source_core();
        let source = v1_fixture::source();
        let challenge =
            crate::challenge::build_development(&source, "work-queue", &["en"]).unwrap();
        core.challenges
            .insert("work-queue".into(), challenge.built().clone());
        assert!(
            core.challenges["work-queue"]
                .stages
                .values()
                .all(|stage| matches!(stage.spec.lab, Some(LabSpec::WorkQueue { .. })))
        );
        assert!(!has_work_queue_v2(&core));
        assert_eq!(
            pack_bytes(&core, has_work_queue_v2(&core)).unwrap(),
            serde_json::to_vec(&core).unwrap()
        );
        let mut digest = pack_bytes(&core, false).unwrap();
        let locales = BTreeMap::from([("en", serde_json::json!({"title":"Queue","value":7.0}))]);
        digest.extend(pack_bytes(&locales, false).unwrap());
        let mut original = serde_json::to_vec(&core).unwrap();
        original.extend(serde_json::to_vec(&locales).unwrap());
        assert_eq!(digest, original);
    }
}
