use cogore_render::card::{CardFormat, CardInput, CardSize};
use std::{fs, io::Cursor, path::Path};

#[test]
fn both_sizes_and_themes_match_checked_golden_pngs_and_lossless_webp() {
    let output = std::env::temp_dir().join(format!("cogore-card-proof-{}", std::process::id()));
    let result = std::process::Command::new(env!("CARGO_BIN_EXE_card-proof"))
        .arg(&output)
        .env("FONTCONFIG_FILE", "/missing-host-fonts")
        .env("FONTCONFIG_PATH", "/missing-host-fonts")
        .status()
        .unwrap();
    assert!(result.success());
    let records: Vec<serde_json::Value> =
        serde_json::from_slice(&fs::read(output.join("proof.json")).unwrap()).unwrap();
    assert_eq!(records.len(), 10);
    // Profile cards are PNG/SVG only. Their layout and browser pixel proof are
    // separate from the eight existing size/theme PNG and lossless-WebP pairs.
    let (profiles, records): (Vec<_>, Vec<_>) = records
        .into_iter()
        .partition(|record| record["name"].as_str().unwrap().starts_with("profile-"));
    assert_eq!(records.len(), 8);
    assert_eq!(profiles.len(), 2);
    for (record, theme) in profiles.iter().zip(["oxblood", "white-mask"]) {
        let name = format!("profile-{theme}");
        assert_eq!(record["name"], name);
        let png = fs::read(output.join(format!("{name}.png"))).unwrap();
        assert_eq!(record["pngSha256"], cogore_content::sha256(&png));
        let image = resvg::tiny_skia::Pixmap::decode_png(&png).unwrap();
        assert_eq!((image.width(), image.height()), (1200, 630));
        assert!(record.get("webpSha256").is_none());
    }
    let goldens = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/goldens");
    if std::env::var("UPDATE_CARD_GOLDENS").as_deref() == Ok("1") {
        fs::create_dir_all(&goldens).unwrap();
    }
    for record in records {
        let name = record["name"].as_str().unwrap();
        let png = fs::read(output.join(format!("{name}.png"))).unwrap();
        let golden = goldens.join(format!("{name}.png"));
        if std::env::var("UPDATE_CARD_GOLDENS").as_deref() == Ok("1") {
            fs::write(&golden, &png).unwrap();
        }
        assert_eq!(
            png,
            fs::read(golden).expect("The checked PNG golden is required"),
            "{name}"
        );
        let image = resvg::tiny_skia::Pixmap::decode_png(&png).unwrap();
        assert_subtitle_contrast(&image, name.contains("white-mask"));
        let webp = fs::read(output.join(format!("{name}.webp"))).unwrap();
        let mut decoder = image_webp::WebPDecoder::new(Cursor::new(&webp)).unwrap();
        assert_eq!(
            decoder.dimensions(),
            (image.width(), image.height()),
            "{name}"
        );
        assert_eq!(u64::from(image.width()), record["size"][0]);
        assert_eq!(u64::from(image.height()), record["size"][1]);
        let mut decoded = vec![0; decoder.output_buffer_size().unwrap()];
        decoder.read_image(&mut decoded).unwrap();
        let rgba: Vec<u8> = image
            .pixels()
            .iter()
            .flat_map(|pixel| {
                let pixel = pixel.demultiply();
                [pixel.red(), pixel.green(), pixel.blue(), pixel.alpha()]
            })
            .collect();
        assert_eq!(decoded, rgba, "WebP must preserve every PNG pixel: {name}");
    }
    fs::remove_dir_all(output).unwrap();
}

#[test]
fn output_keys_bind_size_format_and_the_chip_ink_revision() {
    let card = CardInput {
        kind: "run".into(),
        board: Default::default(),
        catalog: Default::default(),
        title: "Stable OG".into(),
        result_line: "PASSED".into(),
        theme: "oxblood".into(),
        locale: cogore_content::Locale::En,
        part_labels: None,
    };
    let mut keys = std::collections::BTreeSet::new();
    for size in [CardSize::Og, CardSize::Square] {
        for format in [CardFormat::Png, CardFormat::WebP] {
            let key = card.key_for(size, format).unwrap();
            assert!(key.ends_with(format.extension()));
            assert!(keys.insert(key));
        }
    }
    assert_eq!(
        card.key().unwrap(),
        card.key_for(CardSize::Og, CardFormat::Png).unwrap()
    );
    // This old immutable key must remain separate from the corrected chip text.
    let input = card.clone().checked().unwrap();
    let mut hash = blake3::Hasher::new();
    hash.update(b"cogore-card-layout-outlines-v2\0");
    hash.update(include_bytes!("../../../packages/share/layouts/og.json"));
    hash.update(include_bytes!("../fonts/manifest.json"));
    hash.update(&serde_json::to_vec(&input).unwrap());
    assert_ne!(
        card.key().unwrap(),
        format!("og/run/{}.png", hash.finalize().to_hex())
    );
}

fn assert_subtitle_contrast(image: &resvg::tiny_skia::Pixmap, light: bool) {
    let body = if light { [253, 253, 254] } else { [20, 20, 22] };
    let mut bounds = [image.width(), image.height(), 0, 0];
    for y in 0..image.height() {
        for x in 0..image.width() {
            let pixel = image.pixel(x, y).unwrap();
            if [pixel.red(), pixel.green(), pixel.blue()] == body {
                bounds[0] = bounds[0].min(x);
                bounds[1] = bounds[1].min(y);
                bounds[2] = bounds[2].max(x);
                bounds[3] = bounds[3].max(y);
            }
        }
    }
    let [left, top, right, bottom] = bounds;
    assert!(right > left && bottom > top, "A real part body is required");
    let luminance = |rgb: [u8; 3]| {
        let linear = rgb.map(|value| {
            let value = f64::from(value) / 255.;
            if value <= 0.04045 {
                value / 12.92
            } else {
                ((value + 0.055) / 1.055).powf(2.4)
            }
        });
        linear[0] * 0.2126 + linear[1] * 0.7152 + linear[2] * 0.0722
    };
    let background = luminance(body);
    let mut readable = 0;
    // The family subtitle is below the part name and between its side pins.
    for y in top + (bottom - top) / 2..top + (bottom - top) * 3 / 4 {
        for x in left + (right - left) / 10..right - (right - left) / 10 {
            let pixel = image.pixel(x, y).unwrap();
            let text = luminance([pixel.red(), pixel.green(), pixel.blue()]);
            // Night parts carry light text; Day parts are white with dark text.
            if (text.max(background) + 0.05) / (text.min(background) + 0.05) >= 4.5 {
                readable += 1;
            }
        }
    }
    assert!(
        readable >= 20,
        "The family subtitle needs readable pixels at 4.5:1 contrast"
    );
}

#[test]
fn subtitle_pixel_gate_rejects_the_prior_white_mask_defect() {
    let old = resvg::tiny_skia::Pixmap::decode_png(include_bytes!(
        "fixtures/white-mask-low-contrast.png"
    ))
    .unwrap();
    assert!(std::panic::catch_unwind(|| assert_subtitle_contrast(&old, true)).is_err());
}

#[test]
fn webp_uses_straight_alpha_and_remains_deterministic() {
    let svg = r##"<svg xmlns="http://www.w3.org/2000/svg" width="3" height="2"><rect width="2" height="1" fill="#b8744c" opacity="0.5"/></svg>"##;
    let first = cogore_render::webp_for_locale(svg, cogore_content::Locale::En).unwrap();
    assert_eq!(
        first,
        cogore_render::webp_for_locale(svg, cogore_content::Locale::En).unwrap()
    );
    let mut decoder = image_webp::WebPDecoder::new(Cursor::new(first)).unwrap();
    let mut bytes = vec![0; decoder.output_buffer_size().unwrap()];
    decoder.read_image(&mut bytes).unwrap();
    assert_eq!(bytes[3], 128);
    assert!(bytes[0] > 170 && bytes[1] > 100 && bytes[2] > 65);
    assert_eq!(&bytes[8..12], &[0, 0, 0, 0]);
}
