use cogore_cli::{math, source::Source, verify};
use cogore_content::PlayerAnswer;
use cogore_sim::{SimInput, SimOptions};
use std::path::PathBuf;

#[test]
fn code_redemption_and_payment_effects_follow_their_stated_prerequisites() {
    let source = Source::load(&PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..")).unwrap();
    for id in ["lock-03", "chain-03"] {
        let level = source.load_level(id).unwrap();
        let text = source.text(&level, "en").unwrap();
        math::validate(&level.spec).unwrap();
        let proof = verify::validate_level_runs(&source, &level).unwrap();
        assert_eq!(proof.reference.report.stars, 3, "{id}");
        assert!(proof.margins.iter().all(|margin| margin.pass), "{id}");
        assert!(!proof.naive.report.pass && !proof.blank.report.pass, "{id}");
        let solution = &level.spec.order_puzzle.as_ref().unwrap().solution;
        assert_eq!(text.steps.as_ref().unwrap().len(), solution.len());
        assert_eq!(text.worked.len(), solution.len());
        let sim = verify::simulator(&source, &level.spec).unwrap();
        let mut wrong_orders = Vec::new();
        for index in 0..solution.len() - 1 {
            let mut steps = solution.clone();
            steps.swap(index, index + 1);
            wrong_orders.push(steps);
        }
        wrong_orders.push(solution[1..].to_vec());
        let mut duplicate = solution.clone();
        duplicate[1] = duplicate[0].clone();
        wrong_orders.push(duplicate);
        for steps in wrong_orders {
            let output = sim
                .run(&SimInput {
                    level: level.spec.clone(),
                    board: level.spec.given.clone(),
                    seed: level.spec.seed,
                    options: SimOptions::default(),
                    answer: Some(PlayerAnswer::Order { steps }),
                    checkpoints: vec![],
                    lab: None,
                    par: None,
                })
                .unwrap();
            assert!(!output.report.pass, "{id}");
            assert!(output.report.targets.iter().all(|target| target.pass));
        }
    }
}
