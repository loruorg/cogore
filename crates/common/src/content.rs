use cogore_content::{CorePack, PackManifest};
use std::{
    path::{Component, Path},
    sync::Arc,
};

/// Load a built pack once. Manifest hashes prevent partial or stale copies.
pub fn load(
    path: &Path,
    expected_sim_version: &str,
) -> Result<Arc<CorePack>, Box<dyn std::error::Error + Send + Sync>> {
    let bytes = std::fs::read(path)?;
    let pack: CorePack = if path.file_name().is_some_and(|name| name == "manifest.json") {
        let manifest: PackManifest = serde_json::from_slice(&bytes)?;
        let asset = Path::new(&manifest.core.path);
        if asset.is_absolute()
            || asset
                .components()
                .any(|part| !matches!(part, Component::Normal(_)))
        {
            return Err("Content path is invalid".into());
        }
        let bytes = std::fs::read(
            path.parent()
                .ok_or("Content directory is missing")?
                .join(asset),
        )?;
        let actual = cogore_content::sha256(&bytes);
        if bytes.len() as u64 != manifest.core.bytes || actual != manifest.core.sha256 {
            return Err("Content hash does not match the manifest".into());
        }
        serde_json::from_slice(&bytes)?
    } else {
        serde_json::from_slice(&bytes)?
    };
    if pack.schema != 1 || pack.sim_version != expected_sim_version {
        return Err("Content and simulator versions do not match".into());
    }
    Ok(Arc::new(pack))
}

pub fn load_texts(
    path: &Path,
) -> Result<
    std::collections::BTreeMap<cogore_content::Locale, cogore_content::LocalePack>,
    Box<dyn std::error::Error + Send + Sync>,
> {
    let mut packs = std::collections::BTreeMap::new();
    if !path.file_name().is_some_and(|name| name == "manifest.json") {
        return Ok(packs);
    }
    let manifest: PackManifest = serde_json::from_slice(&std::fs::read(path)?)?;
    for (locale, asset) in manifest.locales {
        let relative = Path::new(&asset.path);
        if relative.is_absolute()
            || relative
                .components()
                .any(|part| !matches!(part, Component::Normal(_)))
        {
            return Err("Locale path is invalid".into());
        }
        let bytes = std::fs::read(
            path.parent()
                .ok_or("Content directory is missing")?
                .join(relative),
        )?;
        if bytes.len() as u64 != asset.bytes || cogore_content::sha256(&bytes) != asset.sha256 {
            return Err("Locale hash does not match the manifest".into());
        }
        let pack: cogore_content::LocalePack = serde_json::from_slice(&bytes)?;
        if pack.schema != 1
            || pack.locale != locale
            || pack.content_version != manifest.content_version
        {
            return Err("Locale metadata does not match the manifest".into());
        }
        packs.insert(locale, pack);
    }
    Ok(packs)
}
