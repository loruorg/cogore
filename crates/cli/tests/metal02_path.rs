mod support {
    pub mod metal02;
}
use cogore_cli::path_pack::PathGrader;
use cogore_content::PlayerAnswer;
use serde_json::Value;
use support::metal02::{Fixture, ID, common_proof, common_text_rules};

#[test]
fn measured_order_matches_the_sealed_solution() {
    let f = Fixture::load();
    let checked = common_proof(&f);
    let evidence = &checked.evidence()[ID];
    let reply: Value = serde_json::from_slice(evidence.reference().native_reply()).unwrap();
    let mut times: Vec<u64> = reply["result"]["identity"]["messages"]
        .as_array()
        .unwrap()
        .iter()
        .map(|m| m["latencyPs"].as_str().unwrap().parse().unwrap())
        .collect();
    times.sort_unstable();
    // L1 1 ns, L2 4 ns, L3 15 ns, DRAM 90 ns, rack message, flash 75 us.
    assert_eq!(&times[..4], &[1_000, 4_000, 15_000, 90_000]);
    assert!(times[4] > 2_000_000 && times[4] < 3_000_000, "{times:?}");
    assert_eq!(times[5], 75_000_000);
}

#[test]
fn a_swapped_disk_and_rack_order_fails() {
    let f = Fixture::load();
    let checked = f.check().unwrap();
    let grader = PathGrader::new(checked.draft()).unwrap();
    let request = f.request(&f.spec().reference.board);
    let mut steps = f.spec().order_puzzle.as_ref().unwrap().solution.clone();
    let correct = PlayerAnswer::Order {
        steps: steps.clone(),
    };
    assert!(
        grader
            .grade_answer(ID, request, Some(&correct))
            .unwrap()
            .report()
            .pass
    );
    steps.swap(4, 5);
    let wrong = PlayerAnswer::Order { steps };
    assert!(
        !grader
            .grade_answer(ID, request, Some(&wrong))
            .unwrap()
            .report()
            .pass
    );
}

#[test]
fn english_text_follows_the_copy_rules() {
    common_text_rules(&Fixture::load());
}
