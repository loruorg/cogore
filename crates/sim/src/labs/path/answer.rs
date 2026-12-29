//! Answer checks for a trusted Path header. No caller header is accepted.
use super::header::Header;
use cogore_content::{LevelType, Operation, PlayerAnswer, Unit, WorkedStep, path::PathError};
// Header steps have a fixed 64-row bound; choices have a four-row bound.
// Use those bounds for temporary-free exact membership checks.
fn distinct(rows: &[String]) -> bool {
    rows.iter()
        .enumerate()
        .all(|(index, row)| !row.is_empty() && !rows[..index].contains(row))
}
fn permutation(expected: &[String], actual: &[String]) -> bool {
    expected.len() == actual.len()
        && expected
            .iter()
            .all(|row| actual.iter().filter(|value| *value == row).count() == 1)
}

fn error(message: impl ToString) -> PathError {
    PathError::at("pathAnswer", message.to_string())
}
fn same(a: f64, b: f64) -> bool {
    a.is_finite() && b.is_finite() && (a - b).abs() <= 1e-9 * a.abs().max(b.abs()).max(1.0)
}
fn unit(name: &str) -> Option<Unit> {
    let name = match name {
        "µs" | "μs" => "us",
        _ => name,
    };
    serde_json::from_value(serde_json::Value::String(name.into())).ok()
}
fn convert(value: f64, from: &str, to: &str) -> Option<f64> {
    if !value.is_finite() || value < 0.0 {
        return None;
    }
    if from == to {
        return Some(value);
    }
    let (from, to) = (unit(from)?, unit(to)?);
    if from.family() != to.family() {
        return None;
    }
    let converted = value * (from.scale_to_base() as f64 / to.scale_to_base() as f64);
    converted.is_finite().then_some(converted)
}
// Engine admission checks structure only. Authored math is certified by the
// native author gate and by validate() before every grade execution.
fn worked_shape(step: &WorkedStep) -> Result<(), PathError> {
    let values = &step.operands;
    if values.is_empty()
        || values.len() > 64
        || values.iter().any(|v| !v.is_finite())
        || !step.result.is_finite()
        || step.unit.is_empty()
    {
        return Err(error(
            "Worked math needs bounded finite operands, a result and a unit.",
        ));
    }
    let expected = match step.operation {
        Operation::Add | Operation::Multiply => None,
        Operation::Ceiling | Operation::Identity => Some(1),
        _ => Some(2),
    };
    if expected.is_some_and(|count| values.len() != count) {
        return Err(error("The worked operation has the wrong operand count."));
    }
    if step.operation == Operation::Binomial {
        let (n, k) = (values[0], values[1]);
        if n.fract() != 0.0 || k.fract() != 0.0 || k < 0.0 || n < k || n > 10000.0 {
            return Err(error("Binomial operands need 0 <= k <= n <= 10000."));
        }
    }
    Ok(())
}
fn worked(step: &WorkedStep) -> Result<(), PathError> {
    worked_shape(step)?;
    let values = &step.operands;
    let one = || match values.as_slice() {
        [v] => Ok(*v),
        _ => Err(error("The operation needs one operand.")),
    };
    let two = || match values.as_slice() {
        [a, b] => Ok((*a, *b)),
        _ => Err(error("The operation needs two operands.")),
    };
    let value = match step.operation {
        Operation::Add => values.iter().sum(),
        Operation::Multiply => values.iter().product(),
        Operation::Subtract => {
            let (a, b) = two()?;
            a - b
        }
        Operation::Divide => {
            let (a, b) = two()?;
            a / b
        }
        Operation::Power => {
            let (a, b) = two()?;
            libm::pow(a, b)
        }
        Operation::Log => {
            let (a, b) = two()?;
            libm::log(a) / libm::log(b)
        }
        Operation::Ceiling => libm::ceil(one()?),
        Operation::Identity => one()?,
        Operation::Binomial => {
            let (n, k) = two()?;
            if n.fract() != 0.0 || k.fract() != 0.0 || k < 0.0 || n < k || n > 10000.0 {
                return Err(error("Binomial operands need 0 <= k <= n <= 10000."));
            }
            let k = k.min(n - k) as u32;
            (1..=k).fold(1.0, |product, index| {
                product * (n - f64::from(k) + f64::from(index)) / f64::from(index)
            })
        }
    };
    if !same(value, step.result) {
        return Err(error("The worked result differs from its calculation."));
    }
    Ok(())
}
fn worked_shapes(rows: &[WorkedStep]) -> Result<(), PathError> {
    if rows.is_empty() || rows.len() > 64 {
        return Err(error("A puzzle needs one to 64 worked steps."));
    }
    for row in rows {
        worked_shape(row)?;
    }
    Ok(())
}
pub(super) fn validate_structure(header: &Header) -> Result<(), PathError> {
    match header.level_type {
        // Fix and Survive reach this check only with a round C1 scenario.
        LevelType::Build | LevelType::Tune | LevelType::Fix | LevelType::Survive => {
            if header.estimate.is_some() || header.order_puzzle.is_some() || header.choose.is_some()
            {
                return Err(error("A board level cannot carry a puzzle answer."));
            }
        }
        LevelType::Estimate => {
            let puzzle = header
                .estimate
                .as_ref()
                .ok_or_else(|| error("The estimate is missing."))?;
            if header.order_puzzle.is_some()
                || header.choose.is_some()
                || !puzzle.answer.is_finite()
                || puzzle.answer <= 0.0
                || puzzle.unit.is_empty()
                || puzzle.bands != [0.1, 0.25, 0.5]
            {
                return Err(error(
                    "The estimate needs a positive finite answer, a unit and 10/25/50 percent bands.",
                ));
            }
            worked_shapes(&puzzle.worked)?;
            if !puzzle
                .worked
                .iter()
                .any(|row| same(row.result, puzzle.answer) && row.unit == puzzle.unit)
            {
                return Err(error(
                    "Worked math must contain the estimate answer and unit.",
                ));
            }
        }
        LevelType::Order => {
            let puzzle = header
                .order_puzzle
                .as_ref()
                .ok_or_else(|| error("The order puzzle is missing."))?;
            if header.estimate.is_some()
                || header.choose.is_some()
                || !(2..=64).contains(&puzzle.steps.len())
                || !distinct(&puzzle.steps)
                || puzzle.steps.iter().any(String::is_empty)
            {
                return Err(error("The order steps are invalid."));
            }
            for solution in std::iter::once(&puzzle.solution).chain(&puzzle.alternative_solutions) {
                if solution.len() != puzzle.steps.len() || !permutation(&puzzle.steps, solution) {
                    return Err(error("Every order solution must contain every step once."));
                }
            }
            worked_shapes(&puzzle.consequences)?;
        }
        LevelType::Choose => {
            let puzzle = header
                .choose
                .as_ref()
                .ok_or_else(|| error("The choice puzzle is missing."))?;
            let options = &puzzle.options;
            if header.estimate.is_some()
                || header.order_puzzle.is_some()
                || !(3..=4).contains(&puzzle.options.len())
                || !distinct(options)
                || !options.contains(&puzzle.correct)
                || puzzle.options.iter().any(String::is_empty)
                || (puzzle.simulate.len() != options.len()
                    || options.iter().any(|id| !puzzle.simulate.contains_key(id)))
            {
                return Err(error(
                    "A choice needs distinct options, one correct option and exact consequence boards.",
                ));
            }
            if puzzle.simulate.values().enumerate().any(|(index, row)| {
                row.reason_key.is_empty()
                    || puzzle
                        .simulate
                        .values()
                        .take(index)
                        .any(|other| row.reason_key == other.reason_key)
            }) {
                return Err(error("Each choice needs a distinct reason."));
            }
        }
    }
    Ok(())
}
pub(super) fn validate(header: &Header) -> Result<(), PathError> {
    validate_structure(header)?;
    let rows = match header.level_type {
        LevelType::Estimate => &header.estimate.as_ref().unwrap().worked,
        LevelType::Order => &header.order_puzzle.as_ref().unwrap().consequences,
        _ => return Ok(()),
    };
    for row in rows {
        worked(row)?;
    }
    Ok(())
}
pub(super) fn check_measured_estimate(
    header: &Header,
    value: cogore_content::Ps,
) -> Result<(), PathError> {
    let puzzle = header
        .estimate
        .as_ref()
        .ok_or_else(|| error("The Estimate answer is missing."))?;
    let expected = convert(puzzle.answer, &puzzle.unit, "ps")
        .ok_or_else(|| error("The Estimate answer needs a time unit."))?;
    if expected >= u64::MAX as f64 || (expected.round() as u64).abs_diff(value.get()) > 1 {
        return Err(error(
            "The sealed Estimate answer differs from the measured time.",
        ));
    }
    Ok(())
}

pub(super) struct AnswerCheck {
    pub pass: bool,
    pub relative_error: Option<f64>,
    pub maximum: Option<f64>,
    pub stars: Option<u8>,
}
pub(super) fn check(
    header: &Header,
    answer: Option<&PlayerAnswer>,
) -> Result<Option<AnswerCheck>, PathError> {
    validate(header)?;
    let result = match header.level_type {
        LevelType::Build | LevelType::Tune | LevelType::Fix | LevelType::Survive => {
            if answer.is_some() {
                return Err(error("This board does not accept a puzzle answer."));
            }
            return Ok(None);
        }
        LevelType::Estimate => {
            let puzzle = header.estimate.as_ref().unwrap();
            let relative_error = match answer {
                Some(PlayerAnswer::Estimate { value, unit }) => convert(*value, unit, &puzzle.unit)
                    .map(|value| (value - puzzle.answer).abs() / puzzle.answer)
                    .filter(|error| error.is_finite()),
                _ => None,
            };
            let stars = relative_error
                .map(|error| {
                    if error <= puzzle.bands[0] + 1e-12 {
                        3
                    } else if error <= puzzle.bands[1] + 1e-12 {
                        2
                    } else if error <= puzzle.bands[2] + 1e-12 {
                        1
                    } else {
                        0
                    }
                })
                .unwrap_or(0);
            AnswerCheck {
                pass: stars > 0,
                relative_error,
                maximum: Some(puzzle.bands[2]),
                stars: Some(stars),
            }
        }
        LevelType::Order => {
            let puzzle = header.order_puzzle.as_ref().unwrap();
            let pass = matches!(answer,Some(PlayerAnswer::Order{steps}) if steps==&puzzle.solution||puzzle.alternative_solutions.contains(steps));
            AnswerCheck {
                pass,
                relative_error: None,
                maximum: None,
                stars: None,
            }
        }
        LevelType::Choose => {
            let puzzle = header.choose.as_ref().unwrap();
            let pass =
                matches!(answer,Some(PlayerAnswer::Choose{option}) if option==&puzzle.correct);
            AnswerCheck {
                pass,
                relative_error: None,
                maximum: None,
                stars: None,
            }
        }
    };
    Ok(Some(result))
}
