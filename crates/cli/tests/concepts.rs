//! Concept pages (/learn) and comparison pages (/vs): every page in the source passes its
//! checks, every mini board shows its concept, and every comparison shows a difference.
use cogore_cli::{concepts, source::Source};
use std::path::Path;

#[test]
fn concept_and_comparison_pages_pass_their_checks_and_runs() {
    let source = Source::load(&Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")).unwrap();
    let (pages, summary) = concepts::validate(&source, &["en"]).unwrap();
    assert!(summary.errors.is_empty(), "{:?}", summary.errors);
    // The 40 taxonomy IDs each have a core page.
    for id in cogore_content::ConceptId::ALL {
        let page = &pages.concepts[id.as_str()];
        assert!(page.parent.is_none());
        let pair = page.measured.as_ref().unwrap();
        assert!(pair.b.pass && !pair.a.pass, "{}", page.id);
    }
    assert!(pages.comparisons.len() >= 10);
    for comparison in pages.comparisons.values() {
        assert!(comparison.cases.iter().any(|case| {
            let pair = case.measured.as_ref().unwrap();
            pair.a.pass != pair.b.pass
        }));
    }
}

#[test]
fn a_source_file_cannot_carry_measured_runs() {
    let source = Source::load(&Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")).unwrap();
    let mut pages = concepts::load(&source).unwrap();
    let ids = pages.concepts.keys().cloned().collect();
    let mut only = concepts::Pages::default();
    only.concepts
        .insert("caching".into(), pages.concepts["caching"].clone());
    let built = concepts::measure(&source, &only, &mut Default::default());
    let caching = pages.concepts.get_mut("caching").unwrap();
    caching.measured = built.concepts["caching"].measured.clone();
    let error =
        cogore_content::concept::validate_concept(caching, &ids, &pages.comparisons).unwrap_err();
    assert!(error.message.contains("measured runs come from the build"));
}
