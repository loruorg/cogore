use cogore_content::{BoardSnapshot, LevelSpec};
use cogore_sim::{SimInput, SimOptions, Simulator};

#[test]
fn fractional_webhook_rate_keeps_exact_retry_flights_and_the_reserve_passes() {
    let level: LevelSpec = serde_json::from_str(include_str!(
        "../../../packages/content/daily-reserve/reserve-12.json"
    ))
    .unwrap();
    let board: BoardSnapshot = serde_json::from_str(include_str!(
        "../../../packages/content/daily-reserve/reserve-12.alt.json"
    ))
    .unwrap();
    for rate in [95.5, 96.0, 96.5] {
        let mut level = level.clone();
        level.traffic.classes[0].rate.base = rate;
        let input = SimInput {
            seed: level.seed,
            level,
            board: board.clone(),
            options: SimOptions {
                timeline: false,
                ..Default::default()
            },
            answer: None,
            checkpoints: vec![],
            lab: None,
            par: None,
        };
        let output = Simulator::default().run(&input).unwrap();
        assert!(output.report.pass, "{:#?}", output.report);
        assert_eq!(output.report.correctness.lost_writes, 0.0);
        assert_eq!(output.report.correctness.duplicates, 0.0);
    }
}
