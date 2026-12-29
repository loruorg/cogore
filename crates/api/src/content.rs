pub use cogore_common::content::load_texts;
use std::{path::Path, sync::Arc};
mod path;
pub use path::PathContent;
pub type PathContents = std::collections::BTreeMap<String, Arc<PathContent>>;
pub type LoadedContent = (Arc<cogore_content::CorePack>, PathContents);

pub fn load_bundle(path: &Path) -> Result<LoadedContent, Box<dyn std::error::Error + Send + Sync>> {
    if path.file_name().is_some_and(|name| name == "manifest.json") {
        use std::io::Read;
        let mut bytes = Vec::new();
        std::fs::File::open(path)?
            .take(64 * 1024 + 1)
            .read_to_end(&mut bytes)?;
        if bytes.len() > 64 * 1024 {
            return Err("The content manifest exceeds its limit.".into());
        }
        let manifest: cogore_content::PackManifest = serde_json::from_slice(&bytes)?;
        if manifest.path.is_some() {
            let (core, checked) = path::load(path, &bytes, &manifest)?;
            let mut paths = PathContents::new();
            path::add_levels(&mut paths, checked, None)?;
            path::load_index(path, &core, &mut paths)?;
            return Ok((core, paths));
        }
    }
    let pack = cogore_common::content::load(path, cogore_sim::SIM_VERSION)?;
    cogore_sim::resources::Resources::validate_pack(&pack)?;
    let is_path = |level: &cogore_content::BuiltLevel| {
        matches!(level.spec.lab, Some(cogore_content::LabSpec::Path { .. }))
    };
    if pack
        .levels
        .values()
        .chain(pack.daily_reserve.values())
        .any(is_path)
    {
        return Err("Path levels require a checked deployment manifest.".into());
    }
    let mut paths = PathContents::new();
    path::load_index(path, &pack, &mut paths)?;
    // A Path challenge stage runs only from its own checked Path pack in the build index
    // (level id `<challenge>-<stage>`, tools/path-content-dev.mjs).
    for (challenge, built) in &pack.challenges {
        for (stage, level) in &built.stages {
            if is_path(level) && !paths.contains_key(&format!("{challenge}-{stage}")) {
                return Err("A Path challenge stage has no checked Path pack.".into());
            }
        }
    }
    Ok((pack, paths))
}
pub fn load(
    path: &Path,
) -> Result<Arc<cogore_content::CorePack>, Box<dyn std::error::Error + Send + Sync>> {
    load_bundle(path).map(|(pack, _)| pack)
}
