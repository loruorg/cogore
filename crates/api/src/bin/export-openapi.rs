fn main() -> Result<(), Box<dyn std::error::Error>> {
    let output = std::env::args()
        .nth(1)
        .unwrap_or_else(|| "openapi.json".into());
    let document = cogore_api::openapi::document();
    std::fs::write(
        &output,
        format!("{}\n", serde_json::to_string_pretty(&document)?),
    )?;
    println!("Wrote {output}");
    Ok(())
}
