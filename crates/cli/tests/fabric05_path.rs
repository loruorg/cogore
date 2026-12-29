mod support {
    pub mod fabric05;
}
use support::fabric05::{Fixture, ID, common_proof, common_text_rules};

#[test]
fn reference_and_alternative_pass_while_naive_and_blank_fail() {
    let f = Fixture::load();
    let checked = common_proof(&f);
    assert!(!checked.evidence()[ID].alternatives().is_empty());
}

#[test]
fn english_text_follows_the_copy_rules() {
    common_text_rules(&Fixture::load());
}

fn grade(microbatches: u64) -> cogore_cli::path_pack::PathGrade {
    let f = Fixture::load();
    let checked = f.check().unwrap();
    let grader = cogore_cli::path_pack::PathGrader::new(checked.draft()).unwrap();
    let request = serde_json::to_vec(&serde_json::json!({
        "board": f.spec().given,
        "selection": {"controls": [{"kind": "microbatches", "controlId": "microbatches",
            "value": microbatches}]}
    }))
    .unwrap();
    grader.grade(ID, &request).unwrap()
}

#[test]
fn more_micro_batches_fill_the_pipeline_until_memory_runs_out() {
    let done = |g: &cogore_cli::path_pack::PathGrade| {
        g.report()
            .targets
            .iter()
            .find(|t| t.metric == cogore_content::Metric::CompletionTime)
            .unwrap()
            .measured
    };
    // The idle share falls with more micro-batches: the run ends sooner.
    let (m4, m11, m12, m32) = (grade(4), grade(11), grade(12), grade(32));
    assert!(done(&m4) > done(&m11) && done(&m11) > done(&m12) && done(&m12) > done(&m32));
    assert!(!m11.report().pass && m12.report().pass);
    // Fill and drain keeps every micro-batch: 48 do not fit in 80 GB.
    let m48 = grade(48);
    assert!(!m48.report().pass);
    assert!(
        m48.report()
            .limits
            .iter()
            .any(|row| row.text_key == "sim.path.memoryFit" && !row.pass)
    );
}
