//! Local cross-renderer fixtures. No provider, storage service, or host font is used.
use cogore_content::Locale;
use cogore_render::card::CardInput;
fn main() -> Result<(), Box<dyn std::error::Error>> {
    let path = std::path::PathBuf::from(
        std::env::args()
            .nth(1)
            .ok_or("An output directory is required")?,
    );
    std::fs::create_dir_all(&path)?;
    for (id, locale, title) in [
        ("en", Locale::En, "A checked system"),
        (
            "de",
            Locale::De,
            "Vierzig Zeichen für eine schnelle Prüfung",
        ),
        (
            "ja",
            Locale::Ja,
            "毎日の設計で安全な共有結果を確認するシステム",
        ),
        ("zh", Locale::Zh, "每日系统设计结果与安全共享预览"),
        ("ko", Locale::Ko, "매일 시스템 설계와 안전한 공유 결과"),
        ("ru", Locale::Ru, "Проверенный результат системы"),
    ] {
        for theme in ["oxblood", "white-mask"] {
            let card = CardInput {
                kind: "run".into(),
                board: Default::default(),
                catalog: Default::default(),
                title: title.into(),
                result_line: "PASSED · p99 84 ms · 38 USD/mo · ★★★".into(),
                theme: theme.into(),
                locale,
                part_labels: None,
            };
            std::fs::write(path.join(format!("{id}-{theme}.svg")), card.svg()?)?;
            std::fs::write(path.join(format!("{id}-{theme}.png")), card.png()?)?;
        }
    }
    Ok(())
}
