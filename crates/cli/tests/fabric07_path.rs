mod support {
    pub mod fabric07;
}
use support::fabric07::{Fixture, ID, common_proof, common_text_rules};

#[test]
fn reference_and_alternative_pass_while_naive_and_blank_fail() {
    let f = Fixture::load();
    let checked = common_proof(&f);
    let evidence = &checked.evidence()[ID];
    assert!(!evidence.alternatives().is_empty());
    assert!(
        evidence
            .naive()
            .postmortem()
            .iter()
            .any(|c| c.text_key == "sim.path.target")
    );
}

#[test]
fn english_text_follows_the_copy_rules() {
    common_text_rules(&Fixture::load());
}
