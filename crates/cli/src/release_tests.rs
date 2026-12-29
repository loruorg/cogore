use super::load_release_concepts;
use serde_json::{Value, json};
use std::{
    fs,
    path::PathBuf,
    sync::atomic::{AtomicU64, Ordering},
};

const TAXONOMY: &str = include_str!("../../../packages/content/concepts/taxonomy.json");
static NEXT: AtomicU64 = AtomicU64::new(0);

struct Fixture(PathBuf);

impl Fixture {
    fn new() -> Self {
        let folder = std::env::temp_dir().join(format!(
            "cogore-release-concepts-{}-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos(),
            NEXT.fetch_add(1, Ordering::Relaxed),
        ));
        fs::create_dir(&folder).unwrap();
        fs::write(folder.join("taxonomy.json"), TAXONOMY).unwrap();
        Self(folder)
    }

    fn page(&self, number: usize, id: &str) {
        let level: Value = serde_json::from_str(include_str!(
            "../../../packages/content/levels/signal/signal-01.json"
        ))
        .unwrap();
        let page = json!({
            "id": id, "world": "signal", "related": [], "levels": ["signal-01"],
            "comparisons": [], "numbers": [],
            "miniBoard": {"spec": level, "interactive": {"kind": "toggle", "target": "api"}}
        });
        fs::write(
            self.0.join(format!("page-{number:03}.json")),
            serde_json::to_vec(&page).unwrap(),
        )
        .unwrap();
    }

    fn pages(&self, count: usize) {
        for number in 0..count {
            self.page(number, &format!("concept-{number:03}"));
        }
    }
}

impl Drop for Fixture {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

#[test]
fn taxonomy_is_validated_but_never_counted_as_a_concept_page() {
    let fixture = Fixture::new();
    fixture.pages(159);
    let error = load_release_concepts(&fixture.0).unwrap_err().to_string();
    assert_eq!(
        error,
        "Release has 159 concept pages; at least 160 are required"
    );
    fixture.page(159, "concept-159");
    let pages = load_release_concepts(&fixture.0).unwrap();
    assert_eq!(pages.len(), 160);
    assert!(pages.contains_key("concept-000"));
    assert!(pages.contains_key("concept-159"));
    assert!(!pages.contains_key("latency"));
}

#[test]
fn malformed_missing_and_semantically_invalid_taxonomy_stop_loading() {
    let fixture = Fixture::new();
    fixture.pages(160);
    for bytes in ["{", r#"{"version":1,"concepts":[]}"#] {
        fs::write(fixture.0.join("taxonomy.json"), bytes).unwrap();
        let error = load_release_concepts(&fixture.0).unwrap_err().to_string();
        assert!(error.contains("taxonomy.json"), "{error}");
    }
    let original: Value = serde_json::from_str(TAXONOMY).unwrap();
    for mutation in 0..4 {
        let mut taxonomy = original.clone();
        match mutation {
            0 => taxonomy["concepts"][0]["id"] = json!("made-up"),
            1 => taxonomy["concepts"][0] = taxonomy["concepts"][1].clone(),
            2 => taxonomy["concepts"][0]["summaryKey"] = json!("concept.capacity.summary"),
            _ => taxonomy["version"] = json!(2),
        }
        fs::write(
            fixture.0.join("taxonomy.json"),
            serde_json::to_vec(&taxonomy).unwrap(),
        )
        .unwrap();
        let error = load_release_concepts(&fixture.0).unwrap_err().to_string();
        assert!(error.contains("taxonomy.json"), "{error}");
    }
    fs::remove_file(fixture.0.join("taxonomy.json")).unwrap();
    assert!(load_release_concepts(&fixture.0).is_err());
}

#[test]
fn only_the_exact_taxonomy_filename_is_excluded_from_page_decoding() {
    let fixture = Fixture::new();
    fixture.pages(160);
    fs::write(fixture.0.join("taxonomy-copy.json"), TAXONOMY).unwrap();
    let error = load_release_concepts(&fixture.0).unwrap_err().to_string();
    assert!(error.contains("taxonomy-copy.json"), "{error}");
    fs::remove_file(fixture.0.join("taxonomy-copy.json")).unwrap();
    fixture.page(160, "taxonomy");
    assert_eq!(load_release_concepts(&fixture.0).unwrap().len(), 161);
}

#[test]
fn concept_pages_still_reject_duplicate_ids() {
    let fixture = Fixture::new();
    fixture.pages(160);
    fixture.page(160, "concept-000");
    assert_eq!(
        load_release_concepts(&fixture.0).unwrap_err().to_string(),
        "Duplicate concept id"
    );
}
