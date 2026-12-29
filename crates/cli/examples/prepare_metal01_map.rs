#[path = "../tests/support/metal01.rs"]
mod metal01;
fn main() {
    let fixture = metal01::Fixture::load(true);
    let destination =
        std::env::var_os("METAL01_MAP_OUTPUT").expect("Set a private map output path");
    std::fs::write(destination, &fixture.map).unwrap();
    if let Some(destination) = std::env::var_os("METAL01_BOARDS_OUTPUT") {
        let extension: cogore_content::PartCatalog =
            serde_json::from_slice(&fixture.extension).unwrap();
        let mut catalog = cogore_sim::resources::Resources::builtin().catalog.clone();
        catalog.version = "1-2026-10-path-1".into();
        catalog.parts.extend(extension.parts);
        let built = &fixture.core.levels["metal-01"];
        let given = cogore_content::canonicalize(&built.spec.given, &catalog).unwrap();
        let boards: std::collections::BTreeMap<_, _> = built
            .boards
            .iter()
            .map(|(path, board)| {
                (
                    path.clone(),
                    cogore_content::canonicalize(board, &catalog).unwrap(),
                )
            })
            .collect();
        std::fs::write(
            destination,
            serde_json::to_vec_pretty(&serde_json::json!({"given":given,"boards":boards})).unwrap(),
        )
        .unwrap();
    }
    println!("{}", env!("CARGO_MANIFEST_DIR"));
}
