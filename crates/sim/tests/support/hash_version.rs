use cogore_sim::{SimInput, SimOutput, VisualBudget, resources::Resources};

/// These digests were recorded with report version 1.0.0. Keep those bytes
/// fixed while also checking that the current digest binds its actual version.
pub fn physical_hash_at_recorded_version(input: &SimInput, output: &SimOutput) -> [u8; 32] {
    let mut canonical = input.clone();
    canonical.board =
        cogore_content::canonicalize(&input.board, &Resources::builtin().catalog).unwrap();
    // Catalog props added after these digests stay out at their default value.
    for part in &mut canonical.board.parts {
        for key in ["groupCommitMs", "labelWaitDays"] {
            if part.props.get(key).and_then(|value| value.number()) == Some(0.0) {
                part.props.remove(key);
            }
        }
        for (key, default) in [("idScheme", "random"), ("tableFormat", "none")] {
            if part.props.get(key).and_then(|value| value.text()) == Some(default) {
                part.props.remove(key);
            }
        }
    }
    canonical.options.visual = false;
    canonical.options.visual_budget = VisualBudget::default();
    let canonical = serde_json::to_value(canonical).unwrap();
    let digest = |report: &cogore_sim::TestReport| {
        *blake3::hash(&serde_json::to_vec(&(&canonical, report)).unwrap()).as_bytes()
    };
    assert_eq!(
        digest(&output.report),
        output.hash,
        "The current hash must bind the complete current report."
    );
    let mut recorded_report = output.report.clone();
    recorded_report.sim_version = "1.0.0".into();
    digest(&recorded_report)
}
