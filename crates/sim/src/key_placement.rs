//! Fixed cache-key ownership before and after a board membership change.
//! Membership uses part IDs, not connection IDs, array positions or geometry.
use crate::{SimError, SimInput, board_check};
use cogore_content::{BehaviourKind, BoardSnapshot, Metric, PartCatalog};
use std::collections::BTreeSet;

// This is an exact finite population, not a random sample. Bound author work
// before iterating: each key visits each old and new owner at most once.
const MAX_OWNER_CHECKS: u64 = 4_000_000;

#[derive(Clone, Copy)]
enum Algorithm {
    Rendezvous,
    Modulo,
}
struct Member<'a> {
    id: &'a str,
    kind: &'a str,
    hash: u64,
}
struct Group<'a> {
    router: &'a str,
    algorithm: Algorithm,
    members: Vec<Member<'a>>,
}
pub(crate) struct Placement {
    classes: Vec<Option<(u64, u64)>>,
}

fn error(message: &str) -> SimError {
    SimError::Invalid(format!("Key placement: {message}"))
}
fn mix(mut x: u64) -> u64 {
    x = (x ^ (x >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
    x = (x ^ (x >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
    x ^ (x >> 31)
}
fn identity(value: &str) -> u64 {
    value.bytes().fold(0xcbf2_9ce4_8422_2325, |hash, byte| {
        (hash ^ u64::from(byte)).wrapping_mul(0x100_0000_01b3)
    })
}
impl Group<'_> {
    fn owner(&self, key: u64) -> &Member<'_> {
        match self.algorithm {
            Algorithm::Modulo => &self.members[(key % self.members.len() as u64) as usize],
            Algorithm::Rendezvous => self
                .members
                .iter()
                .max_by_key(|member| (mix(key ^ member.hash), member.id))
                .expect("A checked group has a member."),
        }
    }
}

fn group<'a>(
    board: &'a BoardSnapshot,
    source: &str,
    catalog: &PartCatalog,
) -> Result<Group<'a>, SimError> {
    let mut reachable = BTreeSet::from([source]);
    loop {
        let before = reachable.len();
        for link in &board.connections {
            if reachable.contains(link.from.node.as_str()) {
                reachable.insert(link.to.node.as_str());
            }
        }
        if before == reachable.len() {
            break;
        }
    }
    let routers: Vec<_> = board
        .parts
        .iter()
        .filter(|part| {
            reachable.contains(part.id.as_str())
                && catalog
                    .parts
                    .get(&part.part_type)
                    .is_some_and(|spec| spec.behaviour == BehaviourKind::Lb)
        })
        .collect();
    if routers.len() != 1 {
        return Err(error(
            "each measured class needs one reachable cache router.",
        ));
    }
    let router = routers[0];
    let algorithm = match board_check::text(&router.props, "algorithm", "round_robin") {
        "consistent_hash" => Algorithm::Rendezvous,
        "modulo_hash" => Algorithm::Modulo,
        _ => return Err(error("the router needs a fixed key ownership algorithm.")),
    };
    let ids: BTreeSet<_> = board
        .connections
        .iter()
        .filter(|link| link.from.node == router.id)
        .map(|link| link.to.node.as_str())
        .collect();
    if ids.is_empty() {
        return Err(error("the router has no cache members."));
    }
    let mut members = Vec::with_capacity(ids.len());
    for id in ids {
        let part = board
            .parts
            .iter()
            .find(|part| part.id == id)
            .ok_or_else(|| error("a cache member does not exist."))?;
        if !catalog
            .parts
            .get(&part.part_type)
            .is_some_and(|spec| spec.behaviour == BehaviourKind::Cache)
        {
            return Err(error("every router member must be a cache."));
        }
        members.push(Member {
            id: &part.id,
            kind: &part.part_type,
            hash: identity(&part.id),
        });
    }
    Ok(Group {
        router: &router.id,
        algorithm,
        members,
    })
}

impl Placement {
    pub(crate) fn new(input: &SimInput, catalog: &PartCatalog) -> Result<Option<Self>, SimError> {
        let selectors: Vec<_> = input
            .level
            .targets
            .iter()
            .filter(|target| target.metric == Metric::RemappedKeys)
            .map(|target| target.class.as_deref())
            .chain(
                (input.level.stars.third.metric == Metric::RemappedKeys)
                    .then_some(input.level.stars.third.class.as_deref()),
            )
            .collect();
        if selectors.is_empty() {
            return Ok(None);
        }
        if selectors.iter().any(|selector| {
            selector.is_some_and(|id| {
                id != "*"
                    && !input
                        .level
                        .traffic
                        .classes
                        .iter()
                        .any(|class| class.id == id)
            })
        }) {
            return Err(error("a measured traffic class does not exist."));
        }
        if !input.checkpoints.is_empty() || input.level.survive.is_some() {
            return Err(error("key remapping requires a fixed submitted board."));
        }
        let mut classes = Vec::with_capacity(input.level.traffic.classes.len());
        let mut work = 0_u64;
        for class in &input.level.traffic.classes {
            let selected = selectors
                .iter()
                .any(|selector| selector.is_none_or(|id| id == "*" || id == class.id));
            if !selected {
                classes.push(None);
                continue;
            }
            let keys = class
                .keys
                .as_ref()
                .ok_or_else(|| error("a fixed key count is required."))?;
            if keys.count == 0 {
                return Err(error("the key count must be positive."));
            }
            let old = group(&input.level.given, &class.from, catalog)?;
            let new = group(&input.board, &class.from, catalog)?;
            if old.router != new.router {
                return Err(error("the submitted board must keep its cache router."));
            }
            work = keys
                .count
                .checked_mul((old.members.len() + new.members.len()) as u64)
                .and_then(|count| work.checked_add(count))
                .filter(|count| *count <= MAX_OWNER_CHECKS)
                .ok_or_else(|| error("the exact ownership workload exceeds its bound."))?;
            let namespace = identity(class.dataset.as_deref().unwrap_or(&class.id));
            let mut moved = 0_u64;
            for rank in 0..keys.count {
                let key = mix(namespace ^ mix(rank));
                let before = old.owner(key);
                let after = new.owner(key);
                moved += u64::from(before.id != after.id || before.kind != after.kind);
            }
            classes.push(Some((moved, keys.count)));
        }
        if classes.iter().all(Option::is_none) {
            return Err(error("no measured traffic class exists."));
        }
        Ok(Some(Self { classes }))
    }

    pub(crate) fn fraction(&self, input: &SimInput, selected: Option<&str>) -> f64 {
        let (moved, count) = self
            .classes
            .iter()
            .zip(&input.level.traffic.classes)
            .filter(|(_, class)| selected.is_none_or(|id| id == "*" || id == class.id))
            .filter_map(|(counts, _)| *counts)
            .fold((0_u64, 0_u64), |(moved, count), (m, n)| {
                (moved + m, count + n)
            });
        // Admission verifies every selected class; no absent placement becomes 0.
        assert!(count > 0);
        moved as f64 / count as f64
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn members(ids: &[&'static str]) -> Vec<Member<'static>> {
        ids.iter()
            .map(|id| Member {
                id,
                kind: "cache.redis",
                hash: identity(id),
            })
            .collect()
    }

    #[test]
    fn rendezvous_addition_never_moves_a_key_between_old_members() {
        let old = Group {
            router: "router",
            algorithm: Algorithm::Rendezvous,
            members: members(&["cacheNode001", "cacheNode002", "cacheNode003"]),
        };
        let new = Group {
            router: "router",
            algorithm: Algorithm::Rendezvous,
            members: members(&[
                "cacheNode001",
                "cacheNode002",
                "cacheNode003",
                "cacheNode004",
            ]),
        };
        let mut moved = 0;
        for key in 0..12_000 {
            if old.owner(key).id != new.owner(key).id {
                assert_eq!(new.owner(key).id, "cacheNode004");
                moved += 1;
            }
        }
        assert!((2_400..3_600).contains(&moved));
    }

    #[test]
    fn modulo_addition_moves_keys_between_old_members() {
        let old = Group {
            router: "router",
            algorithm: Algorithm::Modulo,
            members: members(&["a", "b", "c"]),
        };
        let new = Group {
            router: "router",
            algorithm: Algorithm::Modulo,
            members: members(&["a", "b", "c", "d"]),
        };
        let mut moved = 0;
        let mut moved_between_old = 0;
        for key in 0..12 {
            if old.owner(key).id != new.owner(key).id {
                moved += 1;
                moved_between_old += usize::from(new.owner(key).id != "d");
            }
        }
        assert_eq!((moved, moved_between_old), (9, 6));
    }
}
