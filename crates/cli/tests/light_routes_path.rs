mod support {
    pub mod light_routes;
}
use cogore_content::{LevelText, PlayerAnswer};
use serde_json::{Value, json};
use support::light_routes::{Fixture, root};
#[test]
fn light_route_text_math_concepts_and_requests_are_complete() {
    for id in ["light-02", "light-07"] {
        let f = Fixture::load(id);
        let level = &f.core.levels[id].spec;
        cogore_cli::math::validate(level).unwrap();
        let text: LevelText = serde_json::from_slice(
            &std::fs::read(root().join(format!("packages/content/text/en/levels/light/{id}.json")))
                .unwrap(),
        )
        .unwrap();
        cogore_content::validate::validate_level_text(level, &text).unwrap();
        for board in f.core.levels[id].boards.values() {
            for p in &board.parts {
                assert_eq!(p.id.len(), 12);
                assert!(p.id.bytes().all(|b| b.is_ascii_alphanumeric()));
            }
        }
        if id == "light-02" {
            assert!(
                text.steps
                    .unwrap()
                    .values()
                    .all(|s| !s.chars().any(|c| c.is_ascii_digit()))
            );
        }
    }
}
#[test]
fn order_reference_is_physical_and_naive_and_blank_fail() {
    let f = Fixture::load("light-02");
    let checked = f.check().unwrap();
    let evidence = &checked.evidence()["light-02"];
    assert_eq!(evidence.reference().report().stars, 3);
    assert!(!evidence.naive().report().pass && !evidence.blank().report().pass);
    assert!(evidence.margins().iter().all(|m| m.pass));
    let grader = cogore_cli::path_pack::PathGrader::new(checked.draft()).unwrap();
    let request = &f.fixtures["light-02"].requests["./light-02.ref.json"];
    let mut order = f.core.levels["light-02"]
        .spec
        .order_puzzle
        .as_ref()
        .unwrap()
        .solution
        .clone();
    order.swap(3, 4);
    let answer = PlayerAnswer::Order { steps: order };
    assert!(
        !grader
            .grade_answer("light-02", request, Some(&answer))
            .unwrap()
            .report()
            .pass
    );
    let mut f = f;
    f.core
        .levels
        .get_mut("light-02")
        .unwrap()
        .spec
        .order_puzzle
        .as_mut()
        .unwrap()
        .solution
        .swap(3, 4);
    assert!(f.check().is_err());
}
#[test]
fn tune_reference_and_alternative_pass_while_naive_and_blank_fail() {
    let f = Fixture::load("light-07");
    let checked = f.check().unwrap();
    let e = &checked.evidence()["light-07"];
    assert_eq!(e.reference().report().stars, 3);
    assert!(e.alternatives()[0].report().pass);
    assert!(!e.naive().report().pass && !e.blank().report().pass);
    assert!(
        e.naive()
            .postmortem()
            .iter()
            .any(|c| c.metric == "latencyComparison" && c.text_key == "sim.path.latencyComparison")
    );
    assert!(e.margins().iter().all(|m| m.pass));
    assert_ne!(
        e.reference().report().p99_ms,
        e.alternatives()[0].report().p99_ms
    );
    if let Some(path) = std::env::var_os("LIGHT07_AUTHOR_REPORT") {
        std::fs::write(path,serde_json::to_vec_pretty(&json!({"reference":e.reference().report(),"alternative":e.alternatives()[0].report(),"naive":e.naive().report(),"blank":e.blank().report(),"par":e.par(),"margins":e.margins()})).unwrap()).unwrap();
    }
}
#[test]
fn global_extension_map_and_physics_stay_exact() {
    for (path, hash) in [
        (
            "packages/content/catalog/path/extension.json",
            "9659d818d551d95f5eadbdb678557481d1ae7ea65e2918081acf88e99f9e4f1b",
        ),
        (
            "packages/content/catalog/path/part-map.json",
            "4f09fcffb9b94a66b059286c844a1ac307acb8c18dfe3653736fff0344f34581",
        ),
        (
            "packages/content/catalog/path/physics.json",
            "55dbd33ed00bbd70241bd6c85992ba9db9e721a319b7bdfb74487814d0619dc4",
        ),
    ] {
        assert_eq!(
            cogore_content::sha256(&std::fs::read(root().join(path)).unwrap()),
            hash
        );
    }
    let original: Value = serde_json::from_slice(
        &std::fs::read(root().join("packages/content/catalog/path/extension.json")).unwrap(),
    )
    .unwrap();
    assert_eq!(
        original["parts"]["geo.sat"]["props"]["altitudeMm"]["max"],
        550000000
    );
    let mut local: Value = serde_json::from_slice(
        &std::fs::read(root().join("packages/content/path/light-02/extension.json")).unwrap(),
    )
    .unwrap();
    for field in ["default", "min", "max"] {
        assert_eq!(
            local["parts"]["geo.sat"]["props"]["altitudeMm"][field],
            35786000000u64
        );
    }
    local["parts"]["geo.sat"]["props"]["altitudeMm"] =
        original["parts"]["geo.sat"]["props"]["altitudeMm"].clone();
    assert_eq!(local, original);
}
