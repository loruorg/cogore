//! Build static page PNGs with the same bundled fonts and layout as share cards.
use cogore_render::card::CardInput;
use serde::{Deserialize, Serialize};
use std::{collections::BTreeMap, path::PathBuf};

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Input {
    cards: BTreeMap<String, CardInput>,
}
#[derive(Serialize)]
struct Image {
    path: String,
    width: u32,
    height: u32,
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut args = std::env::args().skip(1);
    let input = PathBuf::from(args.next().ok_or("An input JSON file is required")?);
    let output = PathBuf::from(args.next().ok_or("An output directory is required")?);
    if args.next().is_some() {
        return Err("Unexpected argument".into());
    }
    let input: Input = serde_json::from_slice(&std::fs::read(input)?)?;
    if input.cards.is_empty() || input.cards.len() > 100 {
        return Err("Expected 1 to 100 page cards".into());
    }
    let mut images = BTreeMap::new();
    for (id, card) in input.cards {
        let card = card.checked()?;
        let key = card.key()?;
        let bytes = card.png()?;
        let file = output.join(&key);
        if file.exists() {
            if std::fs::read(&file)? != bytes {
                return Err(format!("Immutable page image bytes changed: {key}").into());
            }
        } else {
            std::fs::create_dir_all(file.parent().ok_or("Image path has no parent")?)?;
            std::fs::write(file, bytes)?;
        }
        images.insert(
            id,
            Image {
                path: format!("/{key}"),
                width: 1200,
                height: 630,
            },
        );
    }
    println!("{}", serde_json::to_string(&images)?);
    Ok(())
}
