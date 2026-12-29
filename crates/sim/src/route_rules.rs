//! Balancer route rules from the `weights` list prop.
//!
//! An entry is `target=weight`, `match -> target` or `match -> target=weight`.
//! A match is a class ID, an HTTP path prefix that starts with "/", or "*".
//! The weight is a share of traffic (default 1). An empty list keeps every
//! existing result: this module then makes no table at all.
use cogore_content::{BoardSnapshot, Part, TrafficClass};

use crate::{SimError, board_check};

#[derive(Clone, Debug, PartialEq)]
enum Match {
    Default,
    Class(String),
    Path(String),
}

#[derive(Clone, Debug)]
struct Rule {
    matcher: Match,
    target: String,
    weight: f64,
}

fn parse(entry: &str, classes: &[TrafficClass]) -> Result<Rule, SimError> {
    let invalid = || SimError::Invalid(format!("Route rule \"{entry}\" is invalid."));
    let (matcher, right) = match entry.split_once("->") {
        Some((left, right)) => {
            let left = left.trim();
            let matcher = if left == "*" {
                Match::Default
            } else if left.starts_with('/') {
                Match::Path(left.into())
            } else if classes.iter().any(|class| class.id == left) {
                Match::Class(left.into())
            } else {
                return Err(SimError::Invalid(format!(
                    "Route rule \"{entry}\" names no traffic class."
                )));
            };
            (matcher, right.trim())
        }
        None => (Match::Default, entry.trim()),
    };
    let (target, weight) = match right.split_once('=') {
        Some((target, weight)) => (
            target.trim(),
            weight.trim().parse::<f64>().map_err(|_| invalid())?,
        ),
        None => (right, 1.0),
    };
    if target.is_empty() || !weight.is_finite() || !(0.0..=1e6).contains(&weight) {
        return Err(invalid());
    }
    Ok(Rule {
        matcher,
        target: target.into(),
        weight,
    })
}

/// An L7 balancer reads the HTTP path only when it ends TLS.
pub(crate) fn reads_path(part: &Part) -> bool {
    matches!(part.part_type.as_str(), "net.lb.l7" | "net.gateway")
        && board_check::flag(&part.props, "terminateTls", true)
}

fn rules(part: &Part) -> &[String] {
    match part.props.get("weights") {
        Some(cogore_content::PropertyValue::TextList(list)) => list,
        _ => &[],
    }
}

/// One weight row for each class over the outgoing links, in link order.
/// None means the part has no rules and keeps the old equal split.
pub(crate) fn table(
    board: &BoardSnapshot,
    part: usize,
    outgoing: &[usize],
    classes: &[TrafficClass],
) -> Result<Option<Vec<f64>>, SimError> {
    let entries = rules(&board.parts[part]);
    if entries.is_empty() {
        return Ok(None);
    }
    if entries.len() > 64 {
        return Err(SimError::Invalid("Use at most 64 route rules.".into()));
    }
    let parsed = entries
        .iter()
        .map(|entry| parse(entry, classes))
        .collect::<Result<Vec<_>, _>>()?;
    let path = reads_path(&board.parts[part]);
    let targets: Vec<&str> = outgoing
        .iter()
        .map(|edge| board.connections[*edge].to.node.as_str())
        .collect();
    let mut weights = vec![0.0; classes.len() * outgoing.len()];
    for (index, class) in classes.iter().enumerate() {
        let by_class: Vec<&Rule> = parsed
            .iter()
            .filter(|rule| rule.matcher == Match::Class(class.id.clone()))
            .collect();
        let selected = if !by_class.is_empty() {
            by_class
        } else {
            let longest = class.path.as_deref().filter(|_| path).and_then(|request| {
                parsed
                    .iter()
                    .filter_map(|rule| match &rule.matcher {
                        Match::Path(prefix) if request.starts_with(prefix.as_str()) => {
                            Some(prefix.len())
                        }
                        _ => None,
                    })
                    .max()
            });
            match longest {
                Some(length) => parsed
                    .iter()
                    .filter(|rule| {
                        matches!(&rule.matcher, Match::Path(prefix) if prefix.len() == length
                            && class.path.as_deref().is_some_and(|request| request.starts_with(prefix.as_str())))
                    })
                    .collect(),
                None => parsed
                    .iter()
                    .filter(|rule| rule.matcher == Match::Default)
                    .collect(),
            }
        };
        let row = &mut weights[index * outgoing.len()..(index + 1) * outgoing.len()];
        if selected.is_empty() {
            row.fill(1.0);
            continue;
        }
        for (position, target) in targets.iter().enumerate() {
            row[position] = selected
                .iter()
                .filter(|rule| rule.target == *target)
                .map(|rule| rule.weight)
                .sum();
        }
    }
    Ok(Some(weights))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn class(id: &str, path: Option<&str>) -> TrafficClass {
        serde_json::from_value(serde_json::json!({
            "id": id, "from": "users", "rate": {"base": 1}, "reqBytes": 1, "respBytes": 1,
            "readRatio": 1, "path": path
        }))
        .unwrap()
    }

    #[test]
    fn entries_parse_with_match_target_and_weight() {
        let classes = [class("scan", None)];
        let rule = parse(" scan -> db = 2.5 ", &classes).unwrap();
        assert_eq!(rule.matcher, Match::Class("scan".into()));
        assert_eq!((rule.target.as_str(), rule.weight), ("db", 2.5));
        let rule = parse("/img -> images", &classes).unwrap();
        assert_eq!(rule.matcher, Match::Path("/img".into()));
        assert_eq!(rule.weight, 1.0);
        let rule = parse("api-v2=5", &classes).unwrap();
        assert_eq!(rule.matcher, Match::Default);
        assert!(parse("other -> db", &classes).is_err());
        assert!(parse("db=-1", &classes).is_err());
        assert!(parse("db=x", &classes).is_err());
        assert!(parse(" -> ", &classes).is_err());
    }
}
