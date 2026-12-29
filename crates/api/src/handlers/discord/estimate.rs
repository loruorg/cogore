use super::{
    db,
    interaction::{Call, button, private, private_with, row},
};
use cogore_common::discord::{self as server, Estimate, plain};
use serde_json::{Value, json};
use time::{Date, format_description::well_known::Iso8601};

/// Above every question ID, so the estimate of a day has its own points.
const CREDIT: u16 = 10_000;
const SITE: &str = "https://cogore.com/estimate";

fn parse(day: &str) -> Option<(Date, &'static Estimate)> {
    let day = Date::parse(day, &Iso8601::DATE).ok()?;
    Some((day, server::estimate(day)?))
}

/// Three significant digits, or the whole number with separators.
fn number(value: f64) -> String {
    if value >= 1000.0 {
        let digits = format!("{value:.0}");
        let mut out = String::new();
        for (i, digit) in digits.chars().enumerate() {
            if i > 0 && (digits.len() - i).is_multiple_of(3) {
                out.push(',');
            }
            out.push(digit);
        }
        return out;
    }
    if value <= 0.0 {
        return "0".into();
    }
    let decimals = (2 - value.log10().floor() as i32).max(0) as usize;
    let text = format!("{value:.decimals$}");
    if text.contains('.') {
        text.trim_end_matches('0').trim_end_matches('.').to_owned()
    } else {
        text
    }
}

fn measure(value: f64, unit: &str) -> String {
    match unit {
        "" => number(value),
        "%" => format!("{}%", number(value)),
        _ => format!("{} {}", number(value), plain(unit)),
    }
}

pub(super) fn ask(day: Date) -> Value {
    let Some(estimate) = server::estimate(day) else {
        return private(format!("Today's estimate is on the site: {SITE}"));
    };
    let mut text = format!("**{}**\n", plain(&estimate.prompt));
    for given in &estimate.given {
        text.push_str(&format!(
            "\n{}: {}",
            plain(&given.label),
            measure(given.value, &given.unit)
        ));
    }
    text.push_str(&format!("\n\n{}", plain(&estimate.assumption)));
    json!({"type": 4, "data": {
        "content": text, "allowed_mentions": {"parse": []},
        "components": [row(vec![button("Answer", &format!("e:{day}"))])],
    }})
}

pub(super) fn form(day: &str) -> Option<Value> {
    let (_, estimate) = parse(day)?;
    let label = if estimate.unit.is_empty() {
        "Your estimate".to_owned()
    } else {
        format!("Your estimate in {}", estimate.unit)
    };
    Some(json!({"type": 9, "data": {
        "custom_id": format!("e:{day}"), "title": "Today's estimate",
        "components": [row(vec![json!({
            "type": 4, "custom_id": "guess", "style": 1, "label": label,
            "placeholder": "For example 1200, 1.2k or 3e9", "min_length": 1, "max_length": 40,
        })])],
    }}))
}

/// A number with separators, an exponent, a scale (k, M, B or G, T) or the shown unit.
fn read(text: &str, unit: &str) -> Option<f64> {
    let mut text = text.trim().replace([',', ' ', '_'], "");
    let unit = unit.replace(' ', "");
    if !unit.is_empty() && text.to_lowercase().ends_with(&unit.to_lowercase()) {
        text.truncate(text.len() - unit.len());
    }
    let scale = match text.chars().last()? {
        'k' | 'K' => 1e3,
        'm' | 'M' => 1e6,
        'b' | 'B' | 'g' | 'G' => 1e9,
        't' | 'T' => 1e12,
        _ => 1.0,
    };
    if scale > 1.0 {
        text.pop();
    }
    if !text
        .bytes()
        .all(|b| b.is_ascii_digit() || b".eE+-".contains(&b))
    {
        return None;
    }
    let value = text.parse::<f64>().ok()? * scale;
    (value.is_finite() && value > 0.0).then_some(value)
}

fn near(guess: f64, answer: f64, tolerance: f64) -> bool {
    (guess - answer).abs() <= answer * tolerance * (1.0 + 1e-9)
}

fn explain(estimate: &Estimate) -> String {
    let steps: Vec<_> = estimate
        .steps
        .iter()
        .enumerate()
        .map(|(i, step)| format!("{}. {}", i + 1, plain(step)))
        .collect();
    format!(
        "The answer is **{}**.\n{}\n\n{}\n\nRead more: https://cogore.com/lessons/{}",
        measure(estimate.answer, &estimate.unit),
        steps.join("\n"),
        plain(&estimate.why),
        estimate.lesson
    )
}

pub(super) fn solution(day: &str) -> Option<Value> {
    Some(private(explain(parse(day)?.1)))
}

pub(super) async fn submit(call: &Call<'_>, data: &Value) -> db::Result<Value> {
    let action = data["custom_id"].as_str().unwrap_or_default();
    let day = action.strip_prefix("e:").unwrap_or_default();
    let Some((date, estimate)) = parse(day) else {
        return Ok(private(format!("Today's estimate is on the site: {SITE}")));
    };
    let again = || {
        json!([row(vec![
            button("Try again", &format!("e:{day}")),
            button("Show the answer", &format!("s:{day}")),
        ])])
    };
    let text = data["components"][0]["components"][0]["value"]
        .as_str()
        .unwrap_or_default();
    let Some(guess) = read(text, &estimate.unit) else {
        return Ok(private_with(
            "Write one positive number, for example 1200, 1.2k or 3e9.",
            again(),
        ));
    };
    let hit = near(guess, estimate.answer, 0.2);
    let earned =
        date == call.day && db::credit(call.pool, call.member, call.day, CREDIT, hit).await?;
    if hit {
        let result = if near(guess, estimate.answer, 0.05) {
            "Within 5%."
        } else {
            "Within 20%, and that counts."
        };
        let points = if earned { " You get 10 XP." } else { "" };
        return Ok(private(format!("{result}{points} {}", explain(estimate))));
    }
    let side = if guess > estimate.answer {
        "high"
    } else {
        "low"
    };
    let factor = (guess / estimate.answer).max(estimate.answer / guess);
    let distance = [2, 5, 10]
        .into_iter()
        .find(|limit| factor <= f64::from(*limit))
        .map_or_else(
            || "by more than a factor of 10".to_owned(),
            |limit| format!("by a factor of {limit} at most"),
        );
    Ok(private_with(
        format!(
            "{} is too {side}, {distance}.",
            measure(guess, &estimate.unit)
        ),
        again(),
    ))
}

#[cfg(test)]
mod tests {
    use super::*;
    use time::macros::date;

    #[test]
    fn reads_what_people_type() {
        for (text, unit, value) in [
            ("1,200", "GB", Some(1200.0)),
            ("1.2k", "", Some(1200.0)),
            ("30 s", "s", Some(30.0)),
            ("33%", "%", Some(33.0)),
            ("3e9", "tokens", Some(3e9)),
            ("7B", "parameters", Some(7e9)),
            ("5 gb", "GB", Some(5.0)),
            ("-4", "", None),
            ("inf", "", None),
            ("about 3", "", None),
            ("", "", None),
            ("µs", "µs", None),
        ] {
            assert_eq!(read(text, unit), value, "{text}");
        }
    }

    #[test]
    fn writes_numbers_that_people_can_read() {
        assert_eq!(number(1_234_567.0), "1,234,567");
        assert_eq!(number(32.6315), "32.6");
        assert_eq!(number(0.012_34), "0.0123");
        assert_eq!(number(30.0), "30");
    }

    #[test]
    fn every_estimate_fits_in_a_message() {
        let mut day = date!(2026 - 12 - 29);
        while let Some(estimate) = server::estimate(day) {
            let question = ask(day)["data"]["content"].as_str().unwrap().to_owned();
            assert!(question.chars().count() <= 2000);
            assert!(explain(estimate).chars().count() <= 1900);
            let form = form(&day.to_string()).unwrap();
            let label = form["data"]["components"][0]["components"][0]["label"].clone();
            assert!(label.as_str().unwrap().chars().count() <= 45);
            day = day.next_day().unwrap();
        }
    }
}
