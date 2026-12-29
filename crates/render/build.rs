use sha2::{Digest, Sha256};
use skrifa::{FontRef, MetadataProvider};
use std::{
    collections::{BTreeMap, BTreeSet},
    fs,
    path::Path,
};

fn strings(value: &serde_json::Value, result: &mut BTreeSet<char>) {
    match value {
        serde_json::Value::String(text) => {
            result.extend(text.chars().filter(|ch| !ch.is_whitespace()))
        }
        serde_json::Value::Array(values) => values.iter().for_each(|value| strings(value, result)),
        serde_json::Value::Object(values) => {
            values.values().for_each(|value| strings(value, result))
        }
        _ => {}
    }
}
fn read_texts(path: &Path, chars: &mut BTreeSet<char>) {
    println!("cargo:rerun-if-changed={}", path.display());
    if path.is_dir() {
        for entry in fs::read_dir(path).expect("Read locale folder") {
            read_texts(&entry.expect("Read locale entry").path(), chars);
        }
    } else if path.extension().is_some_and(|ext| ext == "json") {
        strings(
            &serde_json::from_slice(&fs::read(path).expect("Read locale text"))
                .expect("Parse locale text"),
            chars,
        );
    }
}
fn main() {
    for (name, width, height) in [("og", 1200, 630), ("square", 1080, 1080)] {
        let path = Path::new("../../packages/share/layouts").join(format!("{name}.json"));
        println!("cargo:rerun-if-changed={}", path.display());
        let layout: serde_json::Value =
            serde_json::from_slice(&fs::read(path).expect("Card layout is required"))
                .expect("Card layout must be valid JSON");
        assert_eq!(layout["id"], name);
        assert_eq!(layout["version"], 1);
        assert_eq!(layout["width"], width);
        assert_eq!(layout["height"], height);
        for slot in ["title", "result", "revision", "wordmark", "url"] {
            let slot = &layout["text"][slot];
            let x = slot["x"].as_f64().expect("Text x");
            let y = slot["y"].as_f64().expect("Text y");
            let max_width = slot["maxWidth"].as_f64().expect("Text width");
            let size = slot["size"].as_f64().expect("Text size");
            let lines = slot["maxLines"].as_u64().expect("Text line count");
            assert!(x >= 0. && max_width > 0. && x + max_width <= f64::from(width));
            assert!((1..=2).contains(&lines) && size > 0. && y >= size);
            assert!(y + (lines - 1) as f64 * size * 1.15 + size * 0.3 <= f64::from(height));
        }
    }
    let fonts = Path::new("fonts");
    println!("cargo:rerun-if-changed=fonts/manifest.json");
    let manifest: serde_json::Value = serde_json::from_slice(
        &fs::read(fonts.join("manifest.json")).expect("Font manifest is required"),
    )
    .expect("Font manifest is valid JSON");
    let mut maps: BTreeMap<String, BTreeSet<u32>> = BTreeMap::new();
    let mut total = 0;
    for entry in manifest["fonts"].as_array().expect("Font entries") {
        let path = fonts.join(entry["file"].as_str().expect("Font file"));
        println!("cargo:rerun-if-changed={}", path.display());
        let bytes = fs::read(path).expect("Required bundled font is missing");
        let hash: String = Sha256::digest(&bytes)
            .iter()
            .map(|byte| format!("{byte:02x}"))
            .collect();
        assert_eq!(
            entry["sha256"].as_str(),
            Some(hash.as_str()),
            "Bundled font hash does not match the checked manifest"
        );
        total += bytes.len();
        let font = FontRef::new(&bytes).expect("Bundled font is invalid");
        maps.entry(entry["locale"].as_str().expect("Font locale").into())
            .or_default()
            .extend(font.charmap().mappings().map(|(code, _)| code));
    }
    assert!(total <= 5_710_000, "Bundled fonts exceed 5.71 MB");
    for locale in [
        "en", "ru", "de", "es", "fr", "pt", "it", "tr", "zh", "ja", "ko",
    ] {
        println!("cargo:rerun-if-changed=fonts/required-glyphs.txt");
        let mut chars: BTreeSet<char> = fs::read_to_string(fonts.join("required-glyphs.txt"))
            .expect("Required glyph set is missing")
            .chars()
            .filter(|ch| !ch.is_whitespace())
            .collect();
        read_texts(
            &Path::new("../../packages/i18n/messages").join(format!("{locale}.json")),
            &mut chars,
        );
        read_texts(
            &Path::new("../../packages/content/text").join(locale),
            &mut chars,
        );
        for ch in chars {
            assert!(
                maps["all"].contains(&u32::from(ch))
                    || maps
                        .get(locale)
                        .is_some_and(|map| map.contains(&u32::from(ch))),
                "Bundled font is missing {locale} glyph U+{:04X}. Rebuild the checked subsets.",
                u32::from(ch)
            );
        }
    }
}
