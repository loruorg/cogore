//! A separate directed graph for explicit cache invalidation messages.
use cogore_content::{BehaviourKind, BoardSnapshot};

use crate::{SimError, resources::Resources};

pub(crate) struct Graph {
    pub outgoing: Vec<Vec<usize>>,
    pub order: Vec<usize>,
    pub buses: Vec<bool>,
    pub origin_caches: Vec<Vec<usize>>,
}

pub(crate) fn is_control(link: &cogore_content::Connection) -> bool {
    link.from.port == "changes" || matches!(link.to.port.as_str(), "invalidate" | "apply")
}

impl Graph {
    pub fn new(board: &BoardSnapshot, data: &Resources) -> Result<Self, SimError> {
        let count = board.parts.len();
        let node = |id: &str| {
            board
                .parts
                .binary_search_by(|part| part.id.as_str().cmp(id))
                .expect("validated endpoint")
        };
        let mut outgoing = vec![vec![]; count];
        let mut requests = vec![vec![]; count];
        let mut indegree = vec![0; count];
        let mut buses = vec![false; count];
        for (index, link) in board.connections.iter().enumerate() {
            let from = node(&link.from.node);
            let to = node(&link.to.node);
            if is_control(link) {
                outgoing[from].push(index);
                indegree[to] += 1;
                for endpoint in [from, to] {
                    buses[endpoint] = matches!(
                        data.catalog.parts[&board.parts[endpoint].part_type].behaviour,
                        BehaviourKind::Queue | BehaviourKind::Log | BehaviourKind::StreamProc
                    );
                }
            } else {
                requests[from].push(to);
            }
        }
        let mut ready = std::collections::BinaryHeap::new();
        for (index, degree) in indegree.iter().enumerate() {
            if *degree == 0 {
                ready.push(std::cmp::Reverse(index));
            }
        }
        let mut order = Vec::with_capacity(count);
        while let Some(std::cmp::Reverse(next)) = ready.pop() {
            order.push(next);
            for edge in &outgoing[next] {
                let target = node(&board.connections[*edge].to.node);
                indegree[target] -= 1;
                if indegree[target] == 0 {
                    ready.push(std::cmp::Reverse(target));
                }
            }
        }
        if order.len() != count {
            return Err(SimError::Invalid(
                "Invalidation messages cannot have a routing cycle.".into(),
            ));
        }
        let mut origin_caches = vec![vec![]; count];
        let mut seen = vec![false; count];
        let mut pending = Vec::with_capacity(count);
        for cache in 0..count {
            if !matches!(
                data.catalog.parts[&board.parts[cache].part_type].behaviour,
                BehaviourKind::Cache | BehaviourKind::Cdn
            ) {
                continue;
            }
            seen.fill(false);
            pending.clear();
            pending.push(cache);
            seen[cache] = true;
            while let Some(next) = pending.pop() {
                if matches!(
                    data.catalog.parts[&board.parts[next].part_type].behaviour,
                    BehaviourKind::SqlDb | BehaviourKind::KvDb
                ) {
                    origin_caches[next].push(cache);
                }
                for target in &requests[next] {
                    if !seen[*target] {
                        seen[*target] = true;
                        pending.push(*target);
                    }
                }
            }
        }
        Ok(Self {
            outgoing,
            order,
            buses,
            origin_caches,
        })
    }
}
