//! Offline production-image proof. No config, database, provider, or host font is used.
use cogore_content::{BoardSnapshot, Locale, PartCatalog};
use cogore_render::{og_svg_for_locale, png_for_locale};
use std::{fs, path::PathBuf};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let output = PathBuf::from(
        std::env::args()
            .nth(1)
            .ok_or("An output folder is required")?,
    );
    fs::create_dir_all(&output)?;
    for symbol in include_str!("../../fonts/required-glyphs.txt")
        .chars()
        .filter(|ch| !ch.is_whitespace())
    {
        let svg = format!(
            r#"<svg xmlns="http://www.w3.org/2000/svg" width="80" height="80"><text x="5" y="60" font-size="40">{symbol}</text></svg>"#
        );
        let bytes = png_for_locale(&svg, Locale::En)?;
        let image = resvg::tiny_skia::Pixmap::decode_png(&bytes)?;
        if image
            .pixels()
            .iter()
            .filter(|pixel| pixel.alpha() > 0)
            .count()
            < 10
        {
            return Err(format!(
                "The U+{:04X} symbol has no visible pixels",
                u32::from(symbol)
            )
            .into());
        }
    }
    let mut records = Vec::new();
    for (id, locale, title) in [
        ("en", Locale::En, "Daily #142"),
        ("ru", Locale::Ru, "Задание #142"),
        ("zh", Locale::Zh, "每日挑战 #142"),
        ("ja", Locale::Ja, "毎日の課題 #142"),
        ("ko", Locale::Ko, "매일 과제 #142"),
    ] {
        let svg = og_svg_for_locale(
            &BoardSnapshot::default(),
            &PartCatalog::default(),
            title,
            "p99 184 ms · 38 USD/mo · ★ ☆ ▰ ▱ ← ↑ ↓ → ↗",
            locale,
        )?;
        let bytes = png_for_locale(&svg, locale)?;
        let image = resvg::tiny_skia::Pixmap::decode_png(&bytes)?;
        let mut text_pixels = 0;
        for y in 82..132 {
            for x in 48..1136 {
                let pixel = image.pixel(x, y).ok_or("Title box is outside the image")?;
                if pixel.red() > 120 && pixel.green() > 120 && pixel.blue() > 120 {
                    text_pixels += 1;
                }
            }
        }
        if text_pixels < 100 {
            return Err(format!("The {id} title has no readable text pixels").into());
        }
        if bytes != png_for_locale(&svg, locale)? {
            return Err("Rendering is not deterministic".into());
        }
        fs::write(output.join(format!("{id}.png")), &bytes)?;
        records.push(serde_json::json!({"locale":id,"titlePixels":text_pixels,"sha256":cogore_content::sha256(&bytes)}));
    }
    fs::write(
        output.join("proof.json"),
        serde_json::to_vec_pretty(&records)?,
    )?;
    println!("Five card titles have text pixels and stable image bytes.");
    Ok(())
}
