//! Exact scalar crossing and bounded open-batch selection.
use sqlx::Error;
use uuid::Uuid;

fn invalid() -> Error {
    Error::Protocol("Notice batch evidence is invalid".into())
}

/// Fixed order: cost, p99, parts. Missing evidence stays missing.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Metrics(pub [Option<f64>; 3]);
impl Metrics {
    fn valid(self) -> bool {
        self.0
            .into_iter()
            .all(|value| value.is_none_or(|n| n.is_finite() && n >= 0.0))
            && self.0[2].is_none_or(|parts| parts.fract() == 0.0 && parts <= u32::MAX as f64)
    }
}

/// A strict crossing requires a prior source bound and an earlier target pass.
/// A first source pass, a tie, or an improvement while already ahead is not one.
pub fn crossing(previous: Metrics, current: Metrics, target: Metrics) -> Result<u8, Error> {
    if !previous.valid() || !current.valid() || !target.valid() {
        return Err(invalid());
    }
    let mut mask = 0;
    for metric in 0..3 {
        if let (Some(old), Some(new), Some(best)) =
            (previous.0[metric], current.0[metric], target.0[metric])
            && new < old
            && new < best
            && old >= best
        {
            mask |= 1 << metric;
        }
    }
    Ok(mask)
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Candidate {
    pub revision: i64,
    pub source: Uuid,
    pub peer: Uuid,
    pub level: String,
    pub metrics: u8,
}
impl Candidate {
    fn valid(&self) -> bool {
        self.revision > 0
            && !self.level.is_empty()
            && self.level.len() <= 512
            && (1..=7).contains(&self.metrics)
    }
    fn source_order(&self) -> (i64, Uuid) {
        (self.revision, self.source)
    }
}

/// Call only under the open batch's lock. An earlier arrival can replace a full
/// last slot. Sealed batches never call this function. No omitted-peer count is
/// retained. One peer/level keeps only its earliest whole representative.
pub fn merge(existing: &[Candidate], incoming: Candidate) -> Result<Vec<Candidate>, Error> {
    if existing.len() > 3 || !incoming.valid() || existing.iter().any(|item| !item.valid()) {
        return Err(invalid());
    }
    for (index, a) in existing.iter().enumerate() {
        if existing[index + 1..]
            .iter()
            .any(|b| (a.peer, &a.level) == (b.peer, &b.level))
        {
            return Err(invalid());
        }
    }
    let mut next = existing.to_vec();
    if let Some(prior) = next
        .iter_mut()
        .find(|item| item.peer == incoming.peer && item.level == incoming.level)
    {
        match incoming.source_order().cmp(&prior.source_order()) {
            std::cmp::Ordering::Less => *prior = incoming,
            std::cmp::Ordering::Equal if incoming != *prior => return Err(invalid()),
            _ => {}
        }
    } else {
        next.push(incoming);
    }
    next.sort_by(|a, b| {
        (a.revision, a.source, a.peer, &a.level).cmp(&(b.revision, b.source, b.peer, &b.level))
    });
    next.truncate(3);
    Ok(next)
}

#[cfg(test)]
mod tests {
    use super::*;
    fn candidate(revision: i64, peer: u128, metrics: u8) -> Candidate {
        Candidate {
            revision,
            source: Uuid::from_u128(revision as u128),
            peer: Uuid::from_u128(peer),
            level: "signal-01".into(),
            metrics,
        }
    }
    #[test]
    fn strict_crossings_preserve_missing_tie_and_already_ahead_cases() {
        assert_eq!(
            crossing(
                Metrics([Some(60.0); 3]),
                Metrics([Some(40.0); 3]),
                Metrics([Some(50.0); 3])
            )
            .unwrap(),
            7
        );
        assert_eq!(
            crossing(
                Metrics([None; 3]),
                Metrics([Some(40.0); 3]),
                Metrics([Some(50.0); 3])
            )
            .unwrap(),
            0
        );
        assert_eq!(
            crossing(
                Metrics([Some(60.0); 3]),
                Metrics([Some(50.0); 3]),
                Metrics([Some(50.0); 3])
            )
            .unwrap(),
            0
        );
        assert_eq!(
            crossing(
                Metrics([Some(45.0); 3]),
                Metrics([Some(40.0); 3]),
                Metrics([Some(50.0); 3])
            )
            .unwrap(),
            0
        );
        assert_eq!(
            crossing(
                Metrics([Some(60.0), None, Some(60.0)]),
                Metrics([Some(40.0); 3]),
                Metrics([Some(50.0); 3])
            )
            .unwrap(),
            5
        );
    }
    #[test]
    fn nonfinite_negative_and_fractional_part_evidence_rejects() {
        for bad in [f64::NAN, f64::INFINITY, f64::NEG_INFINITY, -1.0] {
            assert!(
                crossing(
                    Metrics([Some(bad); 3]),
                    Metrics([Some(1.0); 3]),
                    Metrics([Some(2.0); 3])
                )
                .is_err()
            );
        }
        assert!(
            crossing(
                Metrics([Some(3.5); 3]),
                Metrics([Some(1.0); 3]),
                Metrics([Some(2.0); 3])
            )
            .is_err()
        );
    }
    #[test]
    fn reverse_arrival_keeps_exact_first_three_in_source_order() {
        let mut batch = vec![];
        for revision in [30, 20, 40, 10] {
            batch = merge(&batch, candidate(revision, revision as u128, 1)).unwrap();
        }
        assert_eq!(
            batch.iter().map(|item| item.revision).collect::<Vec<_>>(),
            [10, 20, 30]
        );
        let copy = batch.clone();
        batch = merge(&batch, candidate(20, 20, 1)).unwrap();
        assert_eq!(batch, copy);
    }
    #[test]
    fn earlier_group_replaces_its_whole_metrics_without_merging_later_bits() {
        let later = candidate(20, 7, 6);
        let earlier = candidate(10, 7, 1);
        let batch = merge(&[later], earlier.clone()).unwrap();
        assert_eq!(batch, [earlier]);
        assert_eq!(merge(&batch, candidate(30, 7, 4)).unwrap(), batch);
        assert!(merge(&batch, candidate(10, 7, 2)).is_err());
    }
    #[test]
    fn all_permutations_produce_the_same_three_groups() {
        let values = [
            candidate(10, 1, 1),
            candidate(20, 2, 2),
            candidate(30, 3, 4),
            candidate(40, 4, 7),
        ];
        for a in 0..4 {
            for b in 0..4 {
                for c in 0..4 {
                    for d in 0..4 {
                        let order = [a, b, c, d];
                        if order
                            .iter()
                            .collect::<std::collections::BTreeSet<_>>()
                            .len()
                            != 4
                        {
                            continue;
                        }
                        let mut batch = vec![];
                        for i in order {
                            batch = merge(&batch, values[i].clone()).unwrap();
                        }
                        assert_eq!(batch, values[..3]);
                    }
                }
            }
        }
    }
}
