mod support {
    pub mod fabric10;
}
use support::fabric10::{Fixture, ID, common_proof, common_text_rules};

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
            .any(|c| c.text_key == "sim.limit.surviveSlo")
    );
}

#[test]
fn english_text_follows_the_copy_rules() {
    common_text_rules(&Fixture::load());
}

fn grade_with(plan: &str, pool: &str) -> cogore_cli::path_pack::PathGrade {
    let f = Fixture::load();
    let checked = f.check().unwrap();
    let grader = cogore_cli::path_pack::PathGrader::new(checked.draft()).unwrap();
    let mut board = serde_json::to_value(&f.spec().given).unwrap();
    for zone in board["zones"].as_array_mut().unwrap() {
        if zone["props"].get("checkpoint").is_some() {
            zone["props"]["checkpoint"] = serde_json::json!(plan);
        }
        if zone["props"].get("pool").is_some() {
            zone["props"]["pool"] = serde_json::json!(pool);
        }
    }
    let request = serde_json::to_vec(&serde_json::json!({ "board": board })).unwrap();
    grader.grade(ID, &request).unwrap()
}

#[test]
fn spares_alone_are_not_enough() {
    // Synchronous saves every 250 steps stop 16 GPUs for 18 s each time.
    let sync = grade_with("sync-every-250", "hot-spare");
    assert!(!sync.report().pass);
    assert!(
        sync.report()
            .limits
            .iter()
            .any(|row| row.text_key == "sim.limit.surviveSlo" && !row.pass)
    );
    // Rare checkpoints lose hours of work in a failure.
    let rare = grade_with("sync-every-2000", "hot-spare");
    let rpo = rare
        .report()
        .targets
        .iter()
        .find(|t| t.metric == cogore_content::Metric::Rpo)
        .unwrap();
    assert!(!rpo.pass, "{}", rpo.measured);
}
