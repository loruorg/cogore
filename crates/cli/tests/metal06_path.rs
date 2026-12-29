mod support {
    pub mod metal06;
}
use support::metal06::{Fixture, ID, common_proof, common_text_rules};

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

#[test]
fn lifting_only_the_nic_meets_the_drive_ceiling() {
    let f = Fixture::load();
    let checked = f.check().unwrap();
    let grader = cogore_cli::path_pack::PathGrader::new(checked.draft()).unwrap();
    let mut board = f.spec().given.clone();
    for part in &mut board.parts {
        if part.id == "metalNicS006" {
            part.props.insert(
                "configuration".into(),
                cogore_content::PropertyValue::Text("100g".into()),
            );
        }
    }
    let request = serde_json::to_vec(&serde_json::json!({ "board": board })).unwrap();
    let grade = grader.grade(ID, &request).unwrap();
    assert!(!grade.report().pass);
    let time = grade.report().targets[0].measured;
    assert!(time > 1.1 && time < 1.3, "{time}");
}

#[test]
fn every_part_at_its_top_setting_breaks_the_budget() {
    let f = Fixture::load();
    let checked = f.check().unwrap();
    let grader = cogore_cli::path_pack::PathGrader::new(checked.draft()).unwrap();
    let mut board = f.spec().given.clone();
    for part in &mut board.parts {
        let value = match part.id.as_str() {
            "metalNicS006" => "400g",
            "metalNvme006" => "gen5",
            _ => continue,
        };
        part.props.insert(
            "configuration".into(),
            cogore_content::PropertyValue::Text(value.into()),
        );
    }
    let request = serde_json::to_vec(&serde_json::json!({ "board": board })).unwrap();
    let grade = grader.grade(ID, &request).unwrap();
    // The time passes, but the 400 Gbit/s NIC and the Gen5 drive cost 148 USD/mo.
    assert!(grade.report().targets.iter().all(|t| t.pass));
    assert!((grade.report().cost_usd_month - 148.0).abs() < 1e-9);
    assert!(!grade.report().pass);
    assert!(
        grade
            .report()
            .limits
            .iter()
            .any(|row| row.text_key == "sim.limit.budget" && !row.pass)
    );
}
