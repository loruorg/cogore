use cogore_content::Locale;
use cogore_render::{RenderError, png_for_locale};

#[test]
fn all_required_scripts_have_actual_title_pixels() {
    let output = std::env::temp_dir().join(format!("cogore-font-proof-{}", std::process::id()));
    let result = std::process::Command::new(env!("CARGO_BIN_EXE_font-proof"))
        .arg(&output)
        .env("FONTCONFIG_FILE", "/missing-host-fonts")
        .env("FONTCONFIG_PATH", "/missing-host-fonts")
        .status()
        .unwrap();
    assert!(result.success());
    let proof: serde_json::Value =
        serde_json::from_slice(&std::fs::read(output.join("proof.json")).unwrap()).unwrap();
    assert_eq!(proof.as_array().unwrap().len(), 5);
    std::fs::remove_dir_all(output).unwrap();
}

#[test]
fn missing_glyphs_fail_and_cjk_never_falls_back_to_another_locale() {
    let svg = |text| {
        format!(
            r#"<svg xmlns="http://www.w3.org/2000/svg" width="200" height="80"><text x="10" y="60" font-size="40">{text}</text></svg>"#
        )
    };
    assert!(matches!(
        png_for_locale(&svg("\u{10ffff}"), Locale::En),
        Err(RenderError::MissingGlyph(0x10ffff))
    ));
    assert!(matches!(
        png_for_locale(&svg("骨"), Locale::En),
        Err(RenderError::MissingGlyph(_))
    ));
    let bytes: Vec<_> = [Locale::Zh, Locale::Ja, Locale::Ko]
        .into_iter()
        .map(|locale| cogore_content::sha256(&png_for_locale(&svg("骨直令乳"), locale).unwrap()))
        .collect();
    assert_ne!(bytes[0], bytes[1]);
    assert_ne!(bytes[0], bytes[2]);
    assert_ne!(bytes[1], bytes[2]);
}
