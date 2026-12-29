//! Local card format proof. Inputs contain only a public catalog entry and given board.
use cogore_content::{BoardSnapshot, Locale, PartCatalog, PartSpec};
use cogore_render::card::{CardFormat, CardInput, CardSize};
use std::{fs, path::PathBuf};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let output = PathBuf::from(
        std::env::args()
            .nth(1)
            .ok_or("An output folder is required")?,
    );
    fs::create_dir_all(&output)?;
    let part: PartSpec = serde_json::from_str(include_str!(
        "../../../../packages/content/catalog/parts/db.postgres.json"
    ))?;
    let catalog = PartCatalog {
        version: "1".into(),
        parts: [(part.id.clone(), part)].into(),
    };
    let board: BoardSnapshot = serde_json::from_value(serde_json::json!({
        "parts":[{"id":"private_entity","type":"db.postgres","x":96,"y":48,"parent":"host","props":{}}],
        "zones":[{"id":"host","type":"zone.host","x":0,"y":0,"w":384,"h":216,"props":{}}]
    }))?;
    let mut records = Vec::new();
    for (locale_id, locale, title, chars) in [
        (
            "de",
            Locale::De,
            "Vierzig Zeichen für eine sichere Prüfung",
            40,
        ),
        (
            "ja",
            Locale::Ja,
            "安全設計で毎日の共有結果を確認する仕組み",
            20,
        ),
    ] {
        assert_eq!(title.chars().count(), chars);
        for theme in ["oxblood", "white-mask"] {
            let card = CardInput {
                kind: "run".into(),
                board: board.clone(),
                catalog: catalog.clone(),
                title: title.into(),
                result_line: "PASSED · p99 84 ms · 38 USD/mo · ★★★".into(),
                theme: theme.into(),
                locale,
                part_labels: None,
            };
            for (size_id, size) in [("og", CardSize::Og), ("square", CardSize::Square)] {
                let name = format!("{size_id}-{locale_id}-{theme}");
                let svg = card.svg_for(size)?;
                assert!(!svg.contains("private_entity"));
                fs::write(output.join(format!("{name}.svg")), svg)?;
                let png = card.render(size, CardFormat::Png)?;
                let webp = card.render(size, CardFormat::WebP)?;
                fs::write(output.join(format!("{name}.png")), &png)?;
                fs::write(output.join(format!("{name}.webp")), &webp)?;
                records.push(serde_json::json!({"name":name,"size":size.dimensions(),
                    "pngSha256":cogore_content::sha256(&png),"webpSha256":cogore_content::sha256(&webp),
                    "pngKey":card.key_for(size,CardFormat::Png)?,"webpKey":card.key_for(size,CardFormat::WebP)?}));
            }
        }
    }
    for theme in ["oxblood", "white-mask"] {
        let card = cogore_render::profile::ProfileCard {
            subject_id: "00000000-0000-0000-0000-000000000001".into(),
            handle: "public_profile_01".into(),
            rev: "C".into(),
            concepts: (0..251).map(|index| index % 3 == 0).collect(),
            levels: 42,
            stars: 117,
            daily: 30,
            theme: theme.into(),
        };
        let name = format!("profile-{theme}");
        let svg = card.svg()?;
        assert!(!svg.contains(&card.subject_id));
        let png = card.png()?;
        fs::write(output.join(format!("{name}.svg")), svg)?;
        fs::write(output.join(format!("{name}.png")), &png)?;
        records.push(serde_json::json!({"name":name,"size":[1200,630],"pngSha256":cogore_content::sha256(&png),"version":card.version()?}));
    }
    fs::write(
        output.join("proof.json"),
        serde_json::to_vec_pretty(&records)?,
    )?;
    println!("Eight card layouts have PNG/WebP output; two checked profile cards have PNG output.");
    Ok(())
}
