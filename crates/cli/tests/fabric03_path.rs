mod support {
    pub mod fabric03;
}
use cogore_cli::path_pack::PathGrader;
use cogore_content::PlayerAnswer;
use serde_json::json;
use support::fabric03::Fixture;
#[test]
fn fabric_author_proof_runs_all_three_options_and_the_blank_answer() {
    let f = Fixture::load(false);
    let checked = f.check().unwrap();
    let evidence = &checked.evidence()["fabric-03"];
    assert!(evidence.reference().report().pass);
    assert_eq!(evidence.reference().report().stars, 3);
    assert!(!evidence.naive().report().pass);
    assert!(!evidence.blank().report().pass);
    assert_eq!(evidence.reference().report().p99_ms, 20.897859229);
    assert_eq!(evidence.choices()["pipeline"].report().p99_ms, 41.791545538);
    assert_eq!(
        evidence.choices()["offload"].report().p99_ms,
        1152.630938527
    );
    assert!(evidence.margins().iter().all(|m| m.pass));
    for id in ["pipeline", "offload"] {
        assert!(
            evidence.choices()[id]
                .report()
                .targets
                .iter()
                .any(|t| !t.pass)
        );
    }
    if let Some(out) = std::env::var_os("FABRIC03_AUTHOR_REPORT") {
        let choices: std::collections::BTreeMap<_, _> = evidence
            .choices()
            .iter()
            .map(|(key, grade)| (key, grade.report()))
            .collect();
        std::fs::write(out,serde_json::to_vec_pretty(&json!({"reference":evidence.reference().report(),"naive":evidence.naive().report(),"blank":evidence.blank().report(),"choices":choices,"margins":evidence.margins()})).unwrap()).unwrap();
    }
}
#[test]
fn each_player_choice_keeps_its_sealed_source_board_and_physics() {
    let f = Fixture::load(false);
    let checked = f.check().unwrap();
    let grader = PathGrader::new(checked.draft()).unwrap();
    for option in ["tensor", "pipeline", "offload"] {
        let answer = PlayerAnswer::Choose {
            option: option.into(),
        };
        let reference = &f.core.levels["fabric-03"]
            .spec
            .choose
            .as_ref()
            .unwrap()
            .simulate[option]
            .board
            .board;
        let request = &f.fixtures["fabric-03"].requests[reference];
        let grade = grader
            .grade_answer("fabric-03", request, Some(&answer))
            .unwrap();
        assert_eq!(grade.report().pass, option == "tensor");
        for key in [
            "source", "workload", "policy", "physics", "catalog", "prices", "par",
        ] {
            let mut raw: serde_json::Value = serde_json::from_slice(request).unwrap();
            raw[key] = json!({});
            assert!(
                grader
                    .grade_answer(
                        "fabric-03",
                        &serde_json::to_vec(&raw).unwrap(),
                        Some(&answer)
                    )
                    .is_err()
            );
        }
        assert_eq!(
            grader
                .grade_answer("fabric-03", request, Some(&answer))
                .unwrap()
                .to_json()
                .unwrap(),
            grade.to_json().unwrap()
        );
    }
}

#[test]
fn choice_playback_uses_each_sealed_source_and_keeps_state_after_bad_open() {
    use cogore_content::path::PhysicsHash;
    use cogore_sim::labs::path::PathDeployment;
    let f = Fixture::load(false);
    let checked = f.check().unwrap();
    let draft = checked.draft();
    let deployment = PathDeployment::from_build(
        PhysicsHash::new(cogore_content::sha256(draft.manifest_bytes())).unwrap(),
        f.modules.clone(),
    )
    .unwrap();
    let pack = deployment
        .load(draft.manifest_bytes(), |row, limit| {
            let bytes = draft
                .files()
                .get(&row.path)
                .or_else(|| f.files.get(&row.path))
                .unwrap();
            assert!(bytes.len() <= limit);
            Ok(bytes.clone())
        })
        .unwrap();
    let mut terminal = Vec::new();
    for option in ["tensor", "pipeline", "offload"] {
        let reference = &f.core.levels["fabric-03"]
            .spec
            .choose
            .as_ref()
            .unwrap()
            .simulate[option]
            .board
            .board;
        let request = std::str::from_utf8(&f.fixtures["fabric-03"].requests[reference]).unwrap();
        let raw = format!("{{\"request\":{request},\"choice\":\"{option}\"}}");
        let mut a = pack.session("fabric-03", 1).unwrap();
        let mut b = pack.session("fabric-03", 1).unwrap();
        let opened: serde_json::Value =
            serde_json::from_slice(&a.open_for_choice(raw.as_bytes(), "main").unwrap()).unwrap();
        let other = b.open_for_choice(raw.as_bytes(), "main").unwrap();
        assert_eq!(
            opened,
            serde_json::from_slice::<serde_json::Value>(&other).unwrap()
        );
        let id = opened["session"].as_str().unwrap();
        for bad in [
            "{}".to_owned(),
            format!("{{\"request\":{request},\"choice\":null}}"),
            format!("{{\"request\":{request},\"choice\":\"unknown\"}}"),
            format!("{{\"request\":{request},\"choice\":\"{option}\",\"source\":{{}}}}"),
            format!("{{\"request\":{request},\"choice\":\"{option}\",\"choice\":\"{option}\"}}"),
        ] {
            assert!(a.open_for_choice(bad.as_bytes(), "main").is_err());
        }
        assert!(a.open_for_choice(raw.as_bytes(), "foreign").is_err());
        for key in [
            "source", "workload", "policy", "physics", "catalog", "prices", "par",
        ] {
            let mut forged: serde_json::Value = serde_json::from_str(request).unwrap();
            forged[key] = json!({});
            let envelope = json!({"request":forged,"choice":option}).to_string();
            assert!(a.open_for_choice(envelope.as_bytes(), "main").is_err());
        }
        let mut changed: serde_json::Value = serde_json::from_str(request).unwrap();
        changed["board"]["parts"][0]["x"] =
            json!(changed["board"]["parts"][0]["x"].as_f64().unwrap() + 1.0);
        let changed = json!({"request":changed,"choice":option}).to_string();
        assert!(a.open_for_choice(changed.as_bytes(), "main").is_err());
        let oversized = vec![b' '; 2 * cogore_content::path::MAX_PATH_INPUT_BYTES + 65];
        assert!(a.open_for_choice(&oversized, "main").is_err());
        let step = json!({"kind":"step","session":id,"maxEvents":1}).to_string();
        assert_eq!(
            a.command(step.as_bytes()).unwrap(),
            b.command(step.as_bytes()).unwrap()
        );
        let drain = |session: &mut cogore_sim::labs::path::CheckedPathSession, count| {
            for _ in 0..10000 {
                let raw = json!({"kind":"step","session":id,"maxEvents":count}).to_string();
                let reply: serde_json::Value =
                    serde_json::from_slice(&session.command(raw.as_bytes()).unwrap()).unwrap();
                if reply["state"]["status"] == "allTerminal" {
                    return reply["state"].clone();
                }
            }
            panic!("The bounded choice must reach a terminal state");
        };
        let single = drain(&mut a, 1);
        assert_eq!(single, drain(&mut b, 256));
        let before = a
            .command(
                json!({"kind":"scrub","session":id,"cursor":0})
                    .to_string()
                    .as_bytes(),
            )
            .unwrap();
        assert!(!before.is_empty());
        terminal.push(single["timePs"].clone());
    }
    assert!(terminal.iter().all(|value| !value.is_null()));
    assert_ne!(terminal[0], terminal[1]);
    assert_ne!(terminal[1], terminal[2]);
}
