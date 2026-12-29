//! Explicit Path author files. Native pack preparation still checks the map.
use super::{Result, json_files};
use cogore_content::{
    BehaviourKind, PartCatalog, PartSpec, PhysicsCatalog, PriceTable, PriceUnit,
    lab_scope::{LAB_ONLY_PARTS, LabPartScope},
    path::PhysicsVersion,
};
use serde::Deserialize;
use std::{collections::BTreeSet, fs, io::Read, path::Path};

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct AuthorSource {
    schema: u8,
    version: PhysicsVersion,
    effective_catalog_version: PhysicsVersion,
    price_table: PhysicsVersion,
}

/// These are author inputs. Only the native pack loader can grant run authority.
pub struct PathAuthorResources {
    pub catalog_version: PhysicsVersion,
    pub extension: PartCatalog,
    pub prices: PriceTable,
    pub physics: Vec<u8>,
    pub parts_extension: Vec<u8>,
    pub part_map: Vec<u8>,
}

fn bounded(path: &Path, maximum: u64) -> Result<Vec<u8>> {
    let mut bytes = Vec::new();
    fs::File::open(path)?
        .take(maximum + 1)
        .read_to_end(&mut bytes)?;
    if bytes.is_empty() || bytes.len() as u64 > maximum {
        return Err(format!("{} is empty or exceeds its byte limit.", path.display()).into());
    }
    Ok(bytes)
}

impl PathAuthorResources {
    pub fn load(directory: &Path, base: &PartCatalog) -> Result<Self> {
        let source: AuthorSource =
            serde_json::from_slice(&bounded(&directory.join("source.json"), 65536)?)?;
        if source.schema != 1 {
            return Err("Unknown Path author source schema.".into());
        }
        let parts_extension = bounded(&directory.join("extension.json"), 2 * 1024 * 1024)?;
        let extension: PartCatalog = serde_json::from_slice(&parts_extension)?;
        if extension.version != source.version.as_str() {
            return Err("The Path extension version differs from its author source.".into());
        }
        let expected: BTreeSet<_> = LAB_ONLY_PARTS
            .iter()
            .filter_map(|(id, scope)| (*scope == LabPartScope::Path).then_some(*id))
            .collect();
        let actual: BTreeSet<_> = extension.parts.keys().map(String::as_str).collect();
        if expected != actual || extension.parts.keys().any(|id| base.parts.contains_key(id)) {
            return Err("The Path extension must contain the separate 20 reserved parts.".into());
        }
        let files = json_files(&directory.join("parts"))?;
        if files.len() != expected.len() {
            return Err("The Path part file set differs from its extension.".into());
        }
        for path in files {
            let part: PartSpec = serde_json::from_slice(&bounded(&path, 65536)?)?;
            if path.file_stem().and_then(|stem| stem.to_str()) != Some(&part.id)
                || part.behaviour != BehaviourKind::Path
                || !expected.contains(part.id.as_str())
            {
                return Err("A Path part file has an invalid ID or behavior.".into());
            }
            let mut defaults = Default::default();
            part.fill_and_validate(&mut defaults)?;
            if serde_json::to_vec(&part)? != serde_json::to_vec(&extension.parts[&part.id])? {
                return Err("A Path part file differs from its extension.".into());
            }
        }
        let physics = bounded(&directory.join("physics.json"), 2 * 1024 * 1024)?;
        let checked_physics = PhysicsCatalog::parse_json(std::str::from_utf8(&physics)?)?;
        if checked_physics.version != source.version.as_str() {
            return Err("The Path physics version differs from its author source.".into());
        }
        let prices: PriceTable = serde_json::from_slice(&bounded(
            &directory
                .join("prices")
                .join(format!("{}.json", source.price_table.as_str())),
            2 * 1024 * 1024,
        )?)?;
        if prices.version != source.price_table.as_str()
            || prices.currency != "USD"
            || prices
                .items
                .values()
                .any(|item| !item.usd.is_finite() || item.usd < 0.0)
            || extension.parts.values().any(|part| {
                prices
                    .items
                    .get(&part.price_item)
                    .is_none_or(|price| price.unit != PriceUnit::Month)
            })
        {
            return Err("The Path price table or a required monthly item is invalid.".into());
        }
        // Keep raw map bytes. The sealed pack constructor must validate every
        // mapping and digest with these exact resources before any execution.
        let part_map = bounded(&directory.join("part-map.json"), 2 * 1024 * 1024)?;
        Ok(Self {
            catalog_version: source.effective_catalog_version,
            extension,
            prices,
            physics,
            parts_extension,
            part_map,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::source::{Source, read_json};

    #[test]
    fn path_author_loader_keeps_the_normal_catalog_and_prices_unchanged() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        let source = Source::load(&root).unwrap();
        let before = (
            serde_json::to_vec(&source.catalog).unwrap(),
            serde_json::to_vec(&source.prices).unwrap(),
        );
        let path = source.load_path_author_resources().unwrap();
        assert_eq!(path.extension.parts.len(), 20);
        assert_eq!(path.catalog_version.as_str(), "1-2026-10-path-1");
        assert!(!source.prices.contains_key("2026-10-path-1"));
        assert_eq!(before.0, serde_json::to_vec(&source.catalog).unwrap());
        assert_eq!(before.1, serde_json::to_vec(&source.prices).unwrap());
        let fixed: PriceTable =
            read_json(&root.join("packages/content/prices/2026-10.json")).unwrap();
        for (id, item) in fixed.items {
            assert_eq!(
                serde_json::to_vec(&item).unwrap(),
                serde_json::to_vec(&path.prices.items[&id]).unwrap()
            );
        }
    }
}
