use cogore_content::{LevelType, PlayerAnswer};

use crate::{
    SimInput,
    report::{LimitKind, LimitResult},
};

/// Answer checks are part of the native report and its hash.
pub(crate) fn check(input: &SimInput) -> Option<LimitResult> {
    let (pass, measured, maximum) = match input.level.level_type {
        LevelType::Estimate => {
            let puzzle = input.level.estimate.as_ref()?;
            let error = match &input.answer {
                Some(PlayerAnswer::Estimate { value, unit })
                    if value.is_finite() && unit == &puzzle.unit =>
                {
                    Some((value - puzzle.answer).abs() / puzzle.answer.abs().max(1e-12))
                }
                _ => None,
            };
            let maximum = puzzle.bands[2];
            (
                error.is_some_and(|error| error <= maximum + 1e-12),
                error,
                Some(maximum),
            )
        }
        LevelType::Order => {
            let puzzle = input.level.order_puzzle.as_ref()?;
            let pass = matches!(&input.answer, Some(PlayerAnswer::Order { steps }) if steps == &puzzle.solution || puzzle.alternative_solutions.contains(steps));
            (pass, None, None)
        }
        LevelType::Choose => {
            let puzzle = input.level.choose.as_ref()?;
            let pass = matches!(&input.answer, Some(PlayerAnswer::Choose { option }) if option == &puzzle.correct);
            (pass, None, None)
        }
        _ => return None,
    };
    Some(LimitResult {
        kind: LimitKind::BoardIntegrity,
        pass,
        measured,
        maximum,
        part_ids: vec![],
        text_key: "sim.answer.incorrect".into(),
    })
}
