use crate::Result;
use cogore_content::{LevelSpec, Operation, WorkedStep};

fn result(step: &WorkedStep) -> Result<f64> {
    let values = &step.operands;
    if values.is_empty() || values.iter().any(|value| !value.is_finite()) {
        return Err("Worked math needs finite operands".into());
    }
    let two = || -> Result<(f64, f64)> {
        if let [a, b] = values.as_slice() {
            Ok((*a, *b))
        } else {
            Err("This operation needs two operands".into())
        }
    };
    let one = || -> Result<f64> {
        if let [value] = values.as_slice() {
            Ok(*value)
        } else {
            Err("This operation needs one operand".into())
        }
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
            a.powf(b)
        }
        Operation::Log => {
            let (value, base) = two()?;
            value.log(base)
        }
        Operation::Ceiling => one()?.ceil(),
        Operation::Identity => one()?,
        Operation::Binomial => {
            let (n, k) = two()?;
            if n.fract() != 0.0 || k.fract() != 0.0 || k < 0.0 || n < k || n > 10_000.0 {
                return Err("Binomial operands must be integers with 0 <= k <= n <= 10000".into());
            }
            let k = k.min(n - k) as u32;
            (1..=k).fold(1.0, |product, index| {
                product * (n - f64::from(k) + f64::from(index)) / f64::from(index)
            })
        }
    };
    if !value.is_finite() {
        return Err("Worked math produced a non-finite result".into());
    }
    Ok(value)
}

fn same(a: f64, b: f64) -> bool {
    a.is_finite() && b.is_finite() && (a - b).abs() <= 1e-9 * a.abs().max(b.abs()).max(1.0)
}

pub fn validate(level: &LevelSpec) -> Result<()> {
    let steps = level
        .estimate
        .as_ref()
        .map(|puzzle| &puzzle.worked)
        .or_else(|| {
            level
                .order_puzzle
                .as_ref()
                .map(|puzzle| &puzzle.consequences)
        });
    if let Some(steps) = steps {
        for step in steps {
            let value =
                result(step).map_err(|error| format!("{}/{}: {error}", level.id, step.text_key))?;
            if !same(value, step.result) || step.unit.is_empty() {
                return Err(format!("{}/{}: worked result {} does not match calculated result {value}, or its unit is missing", level.id,step.text_key,step.result).into());
            }
        }
    }
    if let Some(puzzle) = &level.estimate
        && !puzzle
            .worked
            .iter()
            .any(|step| same(step.result, puzzle.answer) && step.unit == puzzle.unit)
    {
        return Err(format!(
            "{}: worked math must contain the estimate answer and its unit",
            level.id
        )
        .into());
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn invalid_worked_math_cannot_explain_an_answer() {
        let mut level: LevelSpec = serde_json::from_str(include_str!(
            "../../../packages/content/levels/signal/signal-05.json"
        ))
        .unwrap();
        validate(&level).unwrap();
        level.estimate.as_mut().unwrap().worked[0].result += 1.0;
        assert!(validate(&level).is_err());
        let mut step = level.estimate.as_ref().unwrap().worked[0].clone();
        step.operation = Operation::Divide;
        step.operands = vec![1.0, 0.0];
        assert!(result(&step).is_err());
    }
}
