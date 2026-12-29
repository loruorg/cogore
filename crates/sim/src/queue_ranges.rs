//! Exact coverage of finite, sorted, disjoint source ranges.
//! The search removes zero terms only. It keeps the original order of every
//! positive term and uses the old fold at exceptional numeric boundaries.

fn fold(items: &[(f64, f64)], lo: f64, hi: f64) -> f64 {
    items
        .iter()
        .map(|(start, end)| (hi.min(*end) - lo.max(*start)).max(0.0))
        .sum()
}

pub(crate) fn covered(items: &[(f64, f64)], floor: f64, lo: f64, hi: f64) -> f64 {
    let prefix = (hi.min(floor) - lo).max(0.0);
    // The old min/max fold has defined NaN and signed-zero behavior. Keep it
    // for these queries, including an empty list's negative-zero sum seed.
    if !lo.is_finite() || !hi.is_finite() || hi <= lo || lo == 0.0 || items.is_empty() {
        return prefix + fold(items, lo, hi);
    }
    let first = items.partition_point(|(_, end)| *end <= lo);
    let end = first + items[first..].partition_point(|(start, _)| *start < hi);
    let overlap = if first == end {
        // The original nonempty fold contains only positive-zero terms at
        // this boundary. lo != 0 rules out a signed-zero endpoint difference.
        0.0
    } else {
        fold(&items[first..end], lo, hi)
    };
    prefix + overlap
}

#[cfg(test)]
mod tests {
    use super::*;

    fn oracle(items: &[(f64, f64)], floor: f64, lo: f64, hi: f64) -> f64 {
        (hi.min(floor) - lo).max(0.0)
            + items
                .iter()
                .map(|(start, end)| (hi.min(*end) - lo.max(*start)).max(0.0))
                .sum::<f64>()
    }

    fn check(items: &[(f64, f64)], floor: f64, lo: f64, hi: f64) {
        assert_eq!(
            covered(items, floor, lo, hi).to_bits(),
            oracle(items, floor, lo, hi).to_bits(),
            "floor={floor:?} lo={lo:?} hi={hi:?} items={items:?}"
        );
    }

    #[test]
    fn numeric_boundaries_keep_every_result_bit() {
        let tiny = f64::from_bits(1);
        let bounds = [
            f64::NEG_INFINITY,
            -f64::MAX,
            -1.0,
            -tiny,
            -0.0,
            0.0,
            tiny,
            1.0,
            f64::from_bits(1.0_f64.to_bits() + 1),
            10.0,
            f64::MAX,
            f64::INFINITY,
            f64::NAN,
            f64::from_bits(0x7ff8_0000_0000_4321),
        ];
        for ranges in [
            &[][..],
            &[(-1.0, -0.0)][..],
            &[(0.0, 1.0)][..],
            &[(-1.0, -tiny), (-0.0, tiny), (1.0, 10.0)][..],
            &[
                (-f64::MAX, -1.0),
                (-tiny, -0.0),
                (tiny, 1.0),
                (10.0, f64::MAX),
            ][..],
        ] {
            for floor in bounds {
                for lo in bounds {
                    for hi in bounds {
                        check(ranges, floor, lo, hi);
                    }
                }
            }
        }
    }

    #[test]
    fn full_capacity_queries_keep_the_ordered_fold() {
        let ranges: Vec<_> = (0..4096)
            .map(|index| (index as f64 * 4.0 + 1.0, index as f64 * 4.0 + 3.0))
            .collect();
        let mut seed = 87_u64;
        for _ in 0..20_000 {
            seed ^= seed << 13;
            seed ^= seed >> 7;
            seed ^= seed << 17;
            let lo = ((seed >> 16) % 20_000) as f64 - 2.0;
            let hi = lo + (seed % 4098) as f64;
            check(&ranges, 0.0, lo, hi);
        }
        for (lo, hi) in ranges.iter().copied() {
            check(&ranges, 0.0, lo, hi);
            check(&ranges, 0.0, hi, hi + 1.0);
        }
    }

    #[test]
    fn mixed_magnitudes_keep_rounding_and_touching_boundaries() {
        let mut ranges = Vec::new();
        for exponent in -1000..1000 {
            let lo = 2.0_f64.powi(exponent);
            let hi = f64::from_bits(lo.to_bits() + 3);
            ranges.push((lo, hi));
        }
        for start in (0..ranges.len()).step_by(7) {
            for width in [1, 2, 31, 250, 1500] {
                let end = (start + width).min(ranges.len()) - 1;
                check(&ranges, 0.0, ranges[start].0, ranges[end].1);
                check(&ranges, 0.0, ranges[start].1, ranges[end].0);
            }
        }
    }
}
