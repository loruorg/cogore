use crate::{
    Result,
    source::{LoadedLevel, Source},
};
use std::{
    fs,
    path::{Path, PathBuf},
};

pub fn render(source: &Source, level: &LoadedLevel, output: &Path) -> Result<Vec<PathBuf>> {
    let text = source.text(level, "en")?;
    fs::create_dir_all(output)?;
    let given = cogore_render::board_svg(&level.spec.given, &source.catalog, &text.title)?;
    let solution = source.load_board(level, &level.spec.reference)?;
    let reference = cogore_render::board_svg(&solution, &source.catalog, &text.title)?;
    let subtitle = format!(
        "{} · {:?} · {}",
        level.spec.id,
        level.spec.level_type,
        level.spec.concepts.join(" / ")
    );
    let card = cogore_render::og_svg(&level.spec.given, &source.catalog, &text.title, &subtitle)?;
    let files = [
        (format!("{}.svg", level.spec.id), given.into_bytes()),
        (format!("{}.ref.svg", level.spec.id), reference.into_bytes()),
        (
            format!("{}.og.svg", level.spec.id),
            card.as_bytes().to_vec(),
        ),
        (
            format!("{}.og.png", level.spec.id),
            cogore_render::png(&card)?,
        ),
    ];
    let mut paths = Vec::new();
    for (name, bytes) in files {
        let path = output.join(name);
        fs::write(&path, bytes)?;
        paths.push(path);
    }
    Ok(paths)
}
