use cogore_content::{LevelSpec, PlayerAnswer};
use cogore_sim::{SimInput, SimOptions, Simulator};
use std::path::Path;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let world = std::env::args().nth(1).unwrap_or_else(|| "signal".into());
    let root = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join(format!("../../packages/content/levels/{world}"));
    let simulator = Simulator::default();
    for number in 1..=if matches!(world.as_str(), "wire" | "store") {
        26
    } else {
        20
    } {
        let id = format!("{world}-{number:02}");
        if !root.join(format!("{id}.json")).exists() {
            continue;
        }
        let level: LevelSpec =
            serde_json::from_slice(&std::fs::read(root.join(format!("{id}.json")))?)?;
        for kind in ["ref", "naive", "alt"] {
            let path = root.join(format!("{id}.{kind}.json"));
            if !path.exists() {
                continue;
            }
            let sidecar = root.join(format!("{id}.{kind}.run.json"));
            let run: serde_json::Value = if sidecar.exists() {
                serde_json::from_slice(&std::fs::read(sidecar)?)?
            } else {
                serde_json::json!({})
            };
            let good = kind != "naive";
            let answer = if let Some(puzzle) = &level.estimate {
                Some(PlayerAnswer::Estimate {
                    value: if good {
                        puzzle.answer
                    } else {
                        puzzle.answer * 3.0
                    },
                    unit: puzzle.unit.clone(),
                })
            } else if let Some(puzzle) = &level.order_puzzle {
                Some(PlayerAnswer::Order {
                    steps: if good {
                        puzzle.solution.clone()
                    } else {
                        puzzle.steps.clone()
                    },
                })
            } else {
                level.choose.as_ref().map(|puzzle| PlayerAnswer::Choose {
                    option: if good {
                        puzzle.correct.clone()
                    } else {
                        puzzle
                            .options
                            .iter()
                            .find(|option| *option != &puzzle.correct)
                            .unwrap()
                            .clone()
                    },
                })
            };
            let input = SimInput {
                level: level.clone(),
                board: serde_json::from_slice(&std::fs::read(path)?)?,
                seed: level.seed,
                answer,
                checkpoints: serde_json::from_value(
                    run.get("checkpoints")
                        .cloned()
                        .unwrap_or_else(|| serde_json::json!([])),
                )?,
                lab: None,
                par: None,
                options: SimOptions {
                    timeline: false,
                    edits: run.get("edits").and_then(|x| x.as_u64()).map(|x| x as u32),
                    ..Default::default()
                },
            };
            match simulator.run(&input) {
                Ok(result) => println!(
                    "{id} {kind}: pass={} p99={} cost={} errors={:?} failed={:?} cause={:?}",
                    result.report.pass,
                    result.report.p99_ms,
                    result.report.cost_usd_month,
                    result
                        .report
                        .classes
                        .iter()
                        .map(|class| class.error_rate)
                        .collect::<Vec<_>>(),
                    result
                        .report
                        .targets
                        .iter()
                        .filter(|target| !target.pass)
                        .map(|target| (target.metric, target.measured))
                        .collect::<Vec<_>>(),
                    result
                        .postmortem
                        .iter()
                        .map(|cause| (
                            &cause.text_key,
                            &cause.part_id,
                            cause.value,
                            cause.threshold
                        ))
                        .collect::<Vec<_>>()
                ),
                Err(error) => println!("{id} {kind}: {error}"),
            }
        }
    }
    Ok(())
}
