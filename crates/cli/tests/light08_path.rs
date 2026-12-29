mod support {
    pub mod light08;
}
use support::light08::{Fixture, ID, common_proof, common_text_rules};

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

/// A board with two stations, their three drawn links and a bulk route policy.
fn design(stations: &[&str], links: &[&str], bulk: &str) -> cogore_cli::path_pack::PathGrade {
    let f = Fixture::load();
    let checked = f.check().unwrap();
    let grader = cogore_cli::path_pack::PathGrader::new(checked.draft()).unwrap();
    let policies: serde_json::Value = serde_json::from_slice(&f.policies).unwrap();
    let candidates = policies[ID]["build"]["candidateConnections"]
        .as_array()
        .unwrap()
        .clone();
    let mut board = serde_json::to_value(&f.spec().given).unwrap();
    board["parts"].as_array_mut().unwrap().retain(|part| {
        part["type"] == "geo.city" || stations.contains(&part["id"].as_str().unwrap())
    });
    for link in links {
        let row = candidates
            .iter()
            .find(|row| row["segmentId"] == *link)
            .unwrap();
        board["connections"]
            .as_array_mut()
            .unwrap()
            .push(row["connection"].clone());
    }
    board["zones"][0]["props"]["bulkRoute"] = serde_json::json!(bulk);
    let request = serde_json::to_vec(&serde_json::json!({ "board": board })).unwrap();
    grader.grade(ID, &request).unwrap()
}

#[test]
fn far_ground_stations_lose_the_gain_to_backhaul_glass() {
    // Cornwall and Nova Scotia shorten the laser arc, but add 1,346 km of glass.
    let far = design(
        &["lightGsCrn08", "lightGsNvs08"],
        &["bhL2", "spL2N2", "bhN2"],
        "fiber",
    );
    let p50 = far.report().targets[0].measured;
    assert!(p50 > 28.5, "{p50}");
    assert!(!far.report().pass);
    // Four stations break the budget.
    let all = design(
        &[
            "lightGsLon08",
            "lightGsCrn08",
            "lightGsLis08",
            "lightGsNvs08",
        ],
        &["bhL1", "spL1N1", "bhN1"],
        "fiber",
    );
    assert!(
        all.report()
            .limits
            .iter()
            .any(|row| row.text_key == "sim.limit.budget" && !row.pass)
    );
}
