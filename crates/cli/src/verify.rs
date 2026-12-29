use crate::{
    Result,
    source::{ExpectedFailure, LoadedLevel, RunFixture, Source},
};
use cogore_content::*;
use cogore_sim::{SimInput, SimOptions, SimOutput, Simulator};
use serde::Serialize;
use std::collections::BTreeMap;

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Margin {
    pub metric: Metric,
    pub class: Option<String>,
    pub measured: f64,
    pub threshold: f64,
    pub fraction: Option<f64>,
    pub rule: &'static str,
    pub pass: bool,
}
#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Evidence {
    pub id: String,
    pub par: ParValues,
    pub margins: Vec<Margin>,
    pub reference: SimOutput,
    pub naive: SimOutput,
    pub blank: SimOutput,
    pub alternatives: Vec<SimOutput>,
    pub choices: BTreeMap<String, ChoiceEvidence>,
    pub intended_failure: ExpectedFailure,
}
/// Drops the per-tick frames of an author run. The report, hash and timeline IDs stay.
pub fn drop_frames(output: &mut SimOutput) {
    output.timeline.frames = Vec::new();
}
impl Evidence {
    /// A pack build keeps every proof in memory; with all frames that is many gigabytes.
    pub fn drop_frames(&mut self) {
        for output in [&mut self.reference, &mut self.naive, &mut self.blank]
            .into_iter()
            .chain(self.alternatives.iter_mut())
        {
            drop_frames(output);
        }
        for choice in self.choices.values_mut() {
            drop_frames(&mut choice.answer);
            drop_frames(&mut choice.physical);
        }
    }
}
#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ChoiceEvidence {
    pub answer: SimOutput,
    pub physical: SimOutput,
    pub tradeoff_reason: Option<String>,
}
fn bounded_fraction(metric: Metric) -> bool {
    matches!(
        metric,
        Metric::Availability
            | Metric::Durability
            | Metric::HitRatio
            | Metric::Recall
            | Metric::Precision
            | Metric::Accuracy
            | Metric::Quality
            | Metric::BlockRate
            | Metric::SecurityScore
            | Metric::SloTime
    )
}
pub fn target_margin(target: &cogore_sim::report::TargetResult) -> Margin {
    let (threshold, fraction, rule, pass) = if let Some(max) = target.max {
        if max == 0.0 {
            (max, None, "exact zero", target.measured == 0.0)
        } else {
            let fraction = (max - target.measured) / max;
            (
                max,
                Some(fraction),
                "(maximum - measured) / maximum",
                fraction + 1e-9 >= 0.1,
            )
        }
    } else if let Some(min) = target.min {
        if min == 1.0 && bounded_fraction(target.metric) {
            (min, None, "exact one", target.measured == 1.0)
        } else if min == 0.0 {
            (
                min,
                None,
                "nonnegative; margin does not apply",
                target.measured >= 0.0,
            )
        } else if bounded_fraction(target.metric) {
            let fraction = (target.measured - min) / (1.0 - min);
            (
                min,
                Some(fraction),
                "(measured - minimum) / (1 - minimum)",
                fraction + 1e-9 >= 0.1,
            )
        } else {
            let fraction = (target.measured - min) / min;
            (
                min,
                Some(fraction),
                "(measured - minimum) / minimum",
                fraction + 1e-9 >= 0.1,
            )
        }
    } else {
        (0.0, None, "missing bound", false)
    };
    Margin {
        metric: target.metric,
        class: target.class.clone(),
        measured: target.measured,
        threshold,
        fraction,
        rule,
        pass: pass && target.pass,
    }
}
fn answer(level: &LevelSpec, good: bool, alternate: bool) -> Option<PlayerAnswer> {
    if let Some(puzzle) = &level.estimate {
        return Some(PlayerAnswer::Estimate {
            value: if good {
                puzzle.answer
                    * if alternate {
                        1.0 + puzzle.bands[0] * 0.5
                    } else {
                        1.0
                    }
            } else {
                puzzle.answer * (2.0 + puzzle.bands[2])
            },
            unit: puzzle.unit.clone(),
        });
    }
    if let Some(puzzle) = &level.order_puzzle {
        let mut steps = puzzle.solution.clone();
        if !good {
            steps.rotate_left(1);
        }
        return Some(PlayerAnswer::Order { steps });
    }
    level.choose.as_ref().map(|puzzle| PlayerAnswer::Choose {
        option: if good {
            puzzle.correct.clone()
        } else {
            puzzle
                .options
                .iter()
                .find(|option| **option != puzzle.correct)
                .expect("choice validation")
                .clone()
        },
    })
}
fn input(
    level: &LevelSpec,
    board: BoardSnapshot,
    fixture: RunFixture,
    good: bool,
    alternate: bool,
    par: Option<ParValues>,
) -> SimInput {
    SimInput {
        level: level.clone(),
        board,
        seed: level.seed,
        answer: fixture.answer.or_else(|| answer(level, good, alternate)),
        checkpoints: fixture.checkpoints,
        lab: fixture.lab,
        par,
        options: SimOptions {
            edits: fixture.edits,
            visual: false,
            timeline: true,
            ..Default::default()
        },
    }
}
fn failure_matches(level: &LevelSpec, expected: &ExpectedFailure, output: &SimOutput) -> bool {
    let queue_model = match level.lab.as_ref() {
        Some(LabSpec::WorkQueue { .. }) => Some(1),
        Some(LabSpec::WorkQueueV2 { .. }) => Some(2),
        _ => None,
    };
    let queue_key = expected.text_key.as_deref().is_some_and(|key| {
        key.starts_with("lab.workQueue.") || key.starts_with("lab.workQueueV2.")
    });
    if queue_model.is_some() || queue_key {
        // A queue failure must name the law which the actual postmortem proves.
        // Keep metric, key, and optional actor matching exact below.
        let intended = match queue_model {
            Some(1) => matches!(
                (expected.concept.as_str(), expected.text_key.as_deref()),
                ("concurrency", Some("lab.workQueue.overlap"))
                    | ("idempotency", Some("lab.workQueue.terminalReopened"))
                    | (
                        "retries" | "deadlines",
                        Some("lab.workQueue.expectedOutcome")
                    )
                    | ("coordination", Some("lab.workQueue.staleWrite"))
                    | ("delivery", Some("lab.workQueue.lostJob"))
            ),
            Some(2) => matches!(
                (expected.concept.as_str(), expected.text_key.as_deref()),
                ("concurrency", Some("lab.workQueueV2.witness.overlap"))
                    | (
                        "idempotency",
                        Some("lab.workQueueV2.witness.terminalReopened")
                    )
                    | (
                        "retries" | "deadlines",
                        Some("lab.workQueueV2.witness.unrouted")
                    )
                    | ("coordination", Some("lab.workQueueV2.witness.staleWrite"))
                    | ("delivery", Some("lab.workQueueV2.witness.unrouted"))
            ),
            _ => false,
        };
        if expected.metric.as_deref() != Some("invariant_violation") || !intended {
            return false;
        }
    }
    !output.report.pass
        && output.postmortem.iter().any(|step| {
            expected
                .part
                .as_ref()
                .is_none_or(|part| step.part_id.as_ref() == Some(part))
                && expected
                    .metric
                    .as_ref()
                    .is_none_or(|metric| &step.metric == metric)
                && expected
                    .text_key
                    .as_ref()
                    .is_none_or(|key| &step.text_key == key)
        })
}
pub fn simulator(source: &Source, level: &LevelSpec) -> Result<Simulator> {
    let prices = source
        .prices
        .get(&level.price_table)
        .ok_or("Missing price table")?
        .clone();
    Ok(Simulator::new(
        source.catalog.clone(),
        source.protocols.clone(),
        source.network.clone(),
        prices,
    ))
}
pub fn validate_level_runs(source: &Source, level: &LoadedLevel) -> Result<Evidence> {
    source.check_level(&level.spec)?;
    let sim = simulator(source, &level.spec)?;
    let board = source.load_board(level, &level.spec.reference)?;
    let fixture = source.run_fixture(level, &level.spec.reference)?;
    let baseline = sim.run(&input(
        &level.spec,
        board.clone(),
        fixture.clone(),
        true,
        false,
        None,
    ))?;
    if !baseline.report.pass {
        return Err(format!(
            "{}: reference fails: {}",
            level.spec.id,
            serde_json::to_string(&baseline.report)?
        )
        .into());
    }
    let par = ParValues {
        cost_usd_month: baseline.report.cost_usd_month,
        p99_ms: baseline.report.p99_ms,
        parts: baseline.report.parts,
    };
    let reference = sim.run(&input(
        &level.spec,
        board,
        fixture,
        true,
        false,
        Some(par.clone()),
    ))?;
    if !reference.report.pass || reference.report.stars != 3 {
        return Err(format!(
            "{}: reference must earn three stars with measured par; got {} stars",
            level.spec.id, reference.report.stars
        )
        .into());
    }
    let margins: Vec<_> = reference.report.targets.iter().map(target_margin).collect();
    if margins.iter().any(|margin| !margin.pass) {
        return Err(format!(
            "{}: reference has less than 10 percent margin: {}",
            level.spec.id,
            serde_json::to_string(&margins)?
        )
        .into());
    }
    let mut fixture = source.run_fixture(level, &level.spec.naive)?;
    let expected = fixture.expected_failure.take().ok_or_else(|| {
        format!(
            "{}: naive board needs an expectedFailure in its .run.json sidecar",
            level.spec.id
        )
    })?;
    if !level.spec.concepts.contains(&expected.concept) {
        return Err(format!(
            "{}: expected failure concept is not on the level",
            level.spec.id
        )
        .into());
    }
    let naive = sim.run(&input(
        &level.spec,
        source.load_board(level, &level.spec.naive)?,
        fixture,
        false,
        false,
        Some(par.clone()),
    ))?;
    if !failure_matches(&level.spec, &expected, &naive) {
        return Err(format!(
            "{}: naive failure does not show the intended concept {}: {}",
            level.spec.id,
            expected.concept,
            serde_json::to_string(&naive.postmortem)?
        )
        .into());
    }
    let blank = sim.run(&SimInput {
        level: level.spec.clone(),
        board: level.spec.given.clone(),
        seed: level.spec.seed,
        answer: None,
        checkpoints: vec![],
        lab: None,
        par: Some(par.clone()),
        options: SimOptions {
            visual: false,
            timeline: true,
            ..Default::default()
        },
    })?;
    if blank.report.pass {
        return Err(format!("{}: the unedited board passes", level.spec.id).into());
    }
    let mut alternatives = vec![];
    if !matches!(level.spec.level_type, LevelType::Order | LevelType::Choose)
        && level.spec.alternatives.is_empty()
    {
        return Err(format!("{}: a second valid design is required", level.spec.id).into());
    }
    let reference_shape = run_design_signature(
        &source.load_board(level, &level.spec.reference)?,
        &source.run_fixture(level, &level.spec.reference)?,
    );
    for board in &level.spec.alternatives {
        let design = source.load_board(level, board)?;
        let fixture = source.run_fixture(level, board)?;
        if level.spec.level_type != LevelType::Estimate
            && run_design_signature(&design, &fixture) == reference_shape
        {
            return Err(format!(
                "{}: an alternative changes only board geometry",
                level.spec.id
            )
            .into());
        }
        let output = sim.run(&input(
            &level.spec,
            design,
            fixture,
            true,
            true,
            Some(par.clone()),
        ))?;
        if !output.report.pass {
            return Err(
                format!("{}: alternative board {} fails", level.spec.id, board.board).into(),
            );
        }
        alternatives.push(output);
    }
    let mut choices = BTreeMap::new();
    if let Some(puzzle) = &level.spec.choose {
        for (option, outcome) in &puzzle.simulate {
            let mut fixture = source.run_fixture(level, &outcome.board)?;
            let tradeoff_reason = fixture.physical_pass_reason.clone();
            fixture.answer = Some(PlayerAnswer::Choose {
                option: option.clone(),
            });
            let board = source.load_board(level, &outcome.board)?;
            let output = sim.run(&input(
                &level.spec,
                board.clone(),
                fixture.clone(),
                option == &puzzle.correct,
                false,
                Some(par.clone()),
            ))?;
            if output.report.pass != (option == &puzzle.correct) {
                return Err(format!(
                    "{}: choice {option} has an unexpected run result",
                    level.spec.id
                )
                .into());
            }
            fixture.answer = Some(PlayerAnswer::Choose {
                option: puzzle.correct.clone(),
            });
            let physical = if option == &puzzle.correct {
                output.clone()
            } else {
                sim.run(&input(
                    &level.spec,
                    board,
                    fixture,
                    true,
                    false,
                    Some(par.clone()),
                ))?
            };
            if option != &puzzle.correct && physical.report.pass {
                let texts = source.text(level, "en")?;
                if tradeoff_reason.as_ref() != Some(&outcome.reason_key)
                    || !texts
                        .worked
                        .get(&outcome.reason_key)
                        .is_some_and(|reason| !reason.is_empty())
                {
                    return Err(format!("{}: choice {option} passes physical targets; add an explicit physicalPassReason with the localized trade-off reason", level.spec.id).into());
                }
            }
            choices.insert(
                option.clone(),
                ChoiceEvidence {
                    answer: output,
                    physical,
                    tradeoff_reason,
                },
            );
        }
    }
    Ok(Evidence {
        id: level.spec.id.clone(),
        par,
        margins,
        reference,
        naive,
        blank,
        alternatives,
        choices,
        intended_failure: expected,
    })
}
fn run_design_signature(board: &BoardSnapshot, fixture: &RunFixture) -> String {
    serde_json::to_string(&(
        design_signature(board),
        fixture
            .checkpoints
            .iter()
            .map(|checkpoint| (checkpoint.tick, design_signature(&checkpoint.board)))
            .collect::<Vec<_>>(),
        &fixture.answer,
        &fixture.lab,
    ))
    .expect("valid run fixture")
}
fn design_signature(board: &BoardSnapshot) -> String {
    let mut value = board.clone();
    for part in &mut value.parts {
        part.x = 0.0;
        part.y = 0.0;
    }
    for zone in &mut value.zones {
        zone.x = 0.0;
        zone.y = 0.0;
        zone.w = 1.0;
        zone.h = 1.0;
    }
    value.parts.sort_by(|a, b| a.id.cmp(&b.id));
    value.connections.sort_by(|a, b| a.id.cmp(&b.id));
    value.zones.sort_by(|a, b| a.id.cmp(&b.id));
    serde_json::to_string(&value).expect("valid board")
}
pub fn report_summary(evidence: &Evidence) -> BTreeMap<&'static str, serde_json::Value> {
    BTreeMap::from([
        ("id", serde_json::json!(evidence.id)),
        ("par", serde_json::json!(evidence.par)),
        ("margins", serde_json::json!(evidence.margins)),
        (
            "referencePass",
            serde_json::json!(evidence.reference.report.pass),
        ),
        ("naivePass", serde_json::json!(evidence.naive.report.pass)),
        ("blankPass", serde_json::json!(evidence.blank.report.pass)),
        (
            "alternatePasses",
            serde_json::json!(evidence.alternatives.len()),
        ),
        (
            "intendedFailure",
            serde_json::json!(evidence.intended_failure),
        ),
        ("postmortem", serde_json::json!(evidence.naive.postmortem)),
        (
            "choicePasses",
            serde_json::json!(
                evidence
                    .choices
                    .iter()
                    .map(|(id, run)| (id, serde_json::json!({"answerPass":run.answer.report.pass,"physicalPass":run.physical.report.pass,"tradeoffReason":run.tradeoff_reason})))
                    .collect::<BTreeMap<_, _>>()
            ),
        ),
    ])
}

#[cfg(test)]
mod tests {
    use super::*;
    fn target(
        metric: Metric,
        measured: f64,
        min: Option<f64>,
        max: Option<f64>,
    ) -> cogore_sim::report::TargetResult {
        cogore_sim::report::TargetResult {
            metric,
            class: None,
            measured,
            min,
            max,
            pass: true,
            first_failed_tick: None,
        }
    }
    #[test]
    fn margins_handle_correctness_and_bounded_fractions() {
        assert!(target_margin(&target(Metric::LostWrites, 0.0, None, Some(0.0))).pass);
        assert!(!target_margin(&target(Metric::LostWrites, 1.0, None, Some(0.0))).pass);
        assert!(target_margin(&target(Metric::Availability, 0.9999, Some(0.999), None)).pass);
        assert!(target_margin(&target(Metric::Availability, 1.0, Some(1.0), None)).pass);
        assert!(target_margin(&target(Metric::SecurityScore, 1.0, Some(1.0), None)).pass);
        assert!(!target_margin(&target(Metric::SecurityScore, 0.999, Some(1.0), None)).pass);
        assert!(!target_margin(&target(Metric::Availability, 0.999, Some(1.0), None)).pass);
        assert_eq!(
            target_margin(&target(Metric::Throughput, 1.0, Some(0.0), None)).fraction,
            None
        );
        assert!(target_margin(&target(Metric::P99, 180.0, None, Some(200.0))).pass);
        assert!(!target_margin(&target(Metric::P99, 181.0, None, Some(200.0))).pass);
    }
}

#[cfg(test)]
#[path = "verify_queue_tests.rs"]
mod queue_boundary_tests;
