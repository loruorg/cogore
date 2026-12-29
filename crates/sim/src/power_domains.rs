//! Rack power is supplied by overlays, independently of containment failures.
//! The mutable arrays are scratch derived from the processed event prefix.
use cogore_content::{BoardSnapshot, Event, PropertyValue, ZoneType};
use std::collections::BTreeMap;

pub(crate) struct PowerDomains {
    feeds: BTreeMap<String, usize>,
    feed_until: Vec<f64>,
    rack_feeds: Vec<Vec<usize>>,
    part_racks: Vec<Vec<usize>>,
    pub(crate) newly_failed: Vec<bool>,
}

impl PowerDomains {
    /// Board structure and feed IDs have already passed canonical validation.
    pub(crate) fn new(board: &BoardSnapshot) -> Option<Self> {
        let overlays: Vec<_> = board
            .zones
            .iter()
            .filter(|zone| zone.zone_type == ZoneType::Power)
            .collect();
        if overlays.is_empty() {
            return None;
        }
        let racks: BTreeMap<_, _> = board
            .zones
            .iter()
            .filter(|zone| zone.zone_type == ZoneType::Rack)
            .enumerate()
            .map(|(index, zone)| (zone.id.as_str(), index))
            .collect();
        let mut rack_feeds = vec![Vec::new(); racks.len()];
        for (index, overlay) in overlays.iter().enumerate() {
            let Some(PropertyValue::TextList(targets)) = overlay.props.get("feeds") else {
                unreachable!("validated power feed list");
            };
            for target in targets {
                rack_feeds[*racks.get(target.as_str()).expect("validated rack")].push(index);
            }
        }
        let parents: BTreeMap<_, _> = board
            .zones
            .iter()
            .map(|zone| (zone.id.as_str(), zone.parent.as_deref()))
            .collect();
        let part_racks = board
            .parts
            .iter()
            .map(|part| {
                let mut found = Vec::new();
                let mut parent = part.parent.as_deref();
                for _ in 0..board.zones.len() {
                    let Some(id) = parent else { break };
                    if let Some(index) = racks.get(id) {
                        found.push(*index);
                    }
                    parent = parents.get(id).copied().flatten();
                }
                found
            })
            .collect();
        Some(Self {
            feeds: overlays
                .iter()
                .enumerate()
                .map(|(index, zone)| (zone.id.clone(), index))
                .collect(),
            feed_until: vec![0.0; overlays.len()],
            rack_feeds,
            part_racks,
            newly_failed: vec![false; board.parts.len()],
        })
    }

    pub(crate) fn refresh(&mut self, processed: &[Event], tick_seconds: f64) {
        self.feed_until.fill(0.0);
        for event in processed {
            match event {
                Event::Fail {
                    at,
                    zone: Some(zone),
                    duration,
                    ..
                } => {
                    if let Some(index) = self.feeds.get(zone) {
                        // Match the fluid engine's existing tick admission rule.
                        let applied_at =
                            libm::ceil((at - 1e-9).max(0.0) / tick_seconds) * tick_seconds;
                        let until = applied_at + duration.unwrap_or(f64::MAX / 4.0);
                        self.feed_until[*index] = self.feed_until[*index].max(until);
                    }
                }
                Event::Recover {
                    zone: Some(zone), ..
                } => {
                    if let Some(index) = self.feeds.get(zone) {
                        self.feed_until[*index] = 0.0;
                    }
                }
                _ => {}
            }
        }
    }

    pub(crate) fn unavailable_until(&self, part: usize, now: f64) -> f64 {
        self.part_racks[part].iter().fold(0.0, |until, rack| {
            let feeds = &self.rack_feeds[*rack];
            if feeds.is_empty() || feeds.iter().any(|feed| self.feed_until[*feed] <= now) {
                return until;
            }
            // Any one live feed powers this rack. All ancestor racks must be up.
            until.max(
                feeds
                    .iter()
                    .map(|feed| self.feed_until[*feed])
                    .fold(f64::MAX, f64::min),
            )
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    #[test]
    fn feeds_apply_only_to_listed_racks_and_all_ancestor_racks_must_have_power() {
        let board: BoardSnapshot = serde_json::from_value(json!({
            "parts": [
                {"id":"a","type":"svc.api.fast","parent":"rack-a"},
                {"id":"b","type":"svc.api.fast","parent":"rack-b"},
                {"id":"c","type":"svc.api.fast","parent":"rack-c"},
                {"id":"d","type":"svc.api.fast","parent":"inner"},
                {"id":"e","type":"svc.api.fast"}
            ], "connections": [], "zones": [
                {"id":"rack-a","type":"zone.rack","w":100,"h":100},
                {"id":"rack-b","type":"zone.rack","w":100,"h":100},
                {"id":"rack-c","type":"zone.rack","w":100,"h":100},
                {"id":"inner","type":"zone.rack","parent":"rack-a","w":50,"h":50},
                {"id":"feed-a","type":"zone.power","w":100,"h":100,"props":{"feeds":["rack-a","rack-b"]}},
                {"id":"feed-b","type":"zone.power","w":100,"h":100,"props":{"feeds":["rack-b","rack-c","inner"]}}
            ]
        })).unwrap();
        let mut domains = PowerDomains::new(&board).unwrap();
        let a = Event::Fail {
            at: 1.0,
            part: None,
            zone: Some("feed-a".into()),
            duration: Some(4.0),
        };
        let b = Event::Fail {
            at: 2.0,
            part: None,
            zone: Some("feed-b".into()),
            duration: Some(5.0),
        };
        domains.refresh(std::slice::from_ref(&a), 0.1);
        assert_eq!(
            (0..5)
                .map(|i| domains.unavailable_until(i, 1.0))
                .collect::<Vec<_>>(),
            [5.0, 0.0, 0.0, 5.0, 0.0]
        );
        domains.refresh(&[a, b], 0.1);
        assert_eq!(
            (0..5)
                .map(|i| domains.unavailable_until(i, 2.0))
                .collect::<Vec<_>>(),
            [5.0, 5.0, 7.0, 7.0, 0.0]
        );
        assert_eq!(domains.unavailable_until(1, 5.0), 0.0);
        assert_eq!(domains.unavailable_until(3, 5.0), 7.0);
    }
}
