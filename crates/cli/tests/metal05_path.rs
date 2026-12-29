mod support {
    pub mod metal05;
}
use support::metal05::{Fixture, ID, common_proof, common_text_rules};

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

fn completion(layout: &str) -> f64 {
    let f = Fixture::load();
    let checked = f.check().unwrap();
    let grader = cogore_cli::path_pack::PathGrader::new(checked.draft()).unwrap();
    let mut board = serde_json::to_value(&f.spec().given).unwrap();
    board["zones"][0]["props"]["counters"] = serde_json::json!(layout);
    let request = serde_json::to_vec(&serde_json::json!({ "board": board })).unwrap();
    let grade = grader.grade(ID, &request).unwrap();
    grade
        .report()
        .targets
        .iter()
        .find(|t| t.metric == cogore_content::Metric::CompletionTime)
        .unwrap()
        .measured
}

#[test]
fn a_shared_line_moves_on_every_write() {
    // 2M writes, each moves the 64-byte line: 2M x 61 ns.
    let packed = completion("packed");
    assert!((packed - 122.0).abs() < 0.5, "{packed}");
    // 32-byte padding keeps both counters in one line.
    assert!((completion("pad-32") - packed).abs() < 0.5);
    // One line per counter: 1M writes of 1 ns on each core.
    assert!(completion("pad-64") < 1.1);
    // One core for both counters: no moves, but no parallel work.
    let one = completion("one-thread");
    assert!(one > 1.5 && one < 2.1, "{one}");
}
