//! Checked board links and authored fault waves for the Raft model.
use crate::{LabResult, SimError, SimInput, labs};
use cogore_content::{Direction, Event, LabSpec};
use std::collections::{BTreeMap, BTreeSet};

pub(crate) fn run(
    input: &SimInput,
    selected: &LabSpec,
) -> Result<(LabResult, Option<f64>), SimError> {
    let authored = input.level.lab.as_ref().expect("checked authored lab");
    let LabSpec::Raft { nodes, .. } = authored else {
        return Err(SimError::Invalid("Expected a Raft board".into()));
    };
    if !input.checkpoints.is_empty() {
        return Err(SimError::Unsupported(
            "Raft board checkpoints are not supported".into(),
        ));
    }
    let ids: BTreeSet<_> = nodes.iter().map(|node| node.id.as_str()).collect();
    if ids
        .iter()
        .any(|id| !input.board.parts.iter().any(|part| part.id == *id))
    {
        return Err(SimError::Invalid(
            "Every Raft node must be present on the board".into(),
        ));
    }
    let mut links = BTreeSet::new();
    let mut names = BTreeMap::new();
    // An authored cut still names its original pair if the player removed that link.
    for link in &input.level.given.connections {
        if ids.contains(link.from.node.as_str()) && ids.contains(link.to.node.as_str()) {
            names.insert(
                link.id.as_str(),
                labs::connection_id(&link.from.node, &link.to.node),
            );
        }
    }
    let mut events = Vec::new();
    for link in &input.board.connections {
        if !ids.contains(link.from.node.as_str()) || !ids.contains(link.to.node.as_str()) {
            continue;
        }
        // Raft request and response messages share a bidirectional peer link.
        // The current board default is Both. One-way and parallel links need a separate model.
        let pair = labs::connection_id(&link.from.node, &link.to.node);
        if link.from.node == link.to.node
            || link.dir != Direction::Both
            || !links.insert(pair.clone())
        {
            return Err(SimError::Unsupported(
                "Raft peers need one bidirectional link per pair".into(),
            ));
        }
        if names.get(link.id.as_str()).is_some_and(|old| old != &pair) {
            return Err(SimError::Invalid(
                "An authored Raft link changed its peer pair".into(),
            ));
        }
        names.insert(link.id.as_str(), pair.clone());
        if link.cut {
            events.push(Event::Cut {
                at: 0.0,
                connection: pair,
                duration: None,
            });
        }
    }
    events.extend(input.level.events.iter().cloned());
    let mut windows = Vec::new();
    if let Some(survive) = &input.level.survive {
        for wave in &survive.waves {
            if wave.rate_factor != 1.0 || wave.budget_grant != 0.0 || wave.build_seconds != 0.0 {
                return Err(SimError::Unsupported(
                    "Raft fault waves require fixed work and a fixed board".into(),
                ));
            }
            let end = wave.at + wave.duration;
            if !end.is_finite() || end > 300.0 {
                return Err(SimError::Invalid("Raft wave exceeds five minutes".into()));
            }
            let start_us = (wave.at * 1_000_000.0).round() as u64;
            let end_us = (end * 1_000_000.0).round() as u64;
            if end_us <= start_us {
                return Err(SimError::Invalid(
                    "Raft wave is shorter than one microsecond".into(),
                ));
            }
            windows.push((start_us, end_us));
            events.extend(
                wave.events
                    .iter()
                    .map(|event| crate::events::in_wave(event, wave.at)),
            );
        }
    }
    for event in &mut events {
        if let Event::Cut { connection, .. } | Event::Heal { connection, .. } = event
            && let Some(pair) = names.get(connection.as_str())
        {
            *connection = pair.clone();
        }
    }
    labs::raft::run_on_board(selected, authored, input.seed, &events, &links, &windows)
}

#[cfg(test)]
#[path = "raft_board_tests.rs"]
mod tests;
