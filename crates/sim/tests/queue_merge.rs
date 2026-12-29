#[path = "../src/queue_merge.rs"]
mod search;
use std::alloc::{GlobalAlloc, Layout, System};
use std::cell::Cell;

struct Measured;
thread_local! {
    static COUNTING: Cell<bool> = const { Cell::new(false) };
    static ALLOCATIONS: Cell<usize> = const { Cell::new(0) };
}
unsafe impl GlobalAlloc for Measured {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        if COUNTING.try_with(Cell::get).unwrap_or(false) {
            ALLOCATIONS.with(|n| n.set(n.get() + 1));
        }
        unsafe { System.alloc(layout) }
    }
    unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout) {
        unsafe { System.dealloc(ptr, layout) };
    }
}
#[global_allocator]
static ALLOCATOR: Measured = Measured;

fn oracle(times: &[f64], compatible: impl Fn(usize, usize) -> bool) -> Option<(usize, usize, f64)> {
    let mut best = None;
    for a in 0..times.len() {
        for b in a + 1..times.len() {
            if compatible(a, b) {
                let delay = (times[a] - times[b]).abs();
                if best.is_none_or(|(_, _, old)| delay < old) {
                    best = Some((a, b, delay));
                }
            }
        }
    }
    best
}
fn bits(value: Option<(usize, usize, f64)>) -> Option<(usize, usize, u64)> {
    value.map(|(a, b, delay)| (a, b, delay.to_bits()))
}

#[test]
fn every_small_time_order_and_compatibility_graph_matches_the_nested_scan() {
    // All 4^4 time assignments and all 2^6 pair masks include non-transitive
    // compatibility, equal times, and pairs far apart in the ready-time order.
    for pattern in 0..256 {
        let times = std::array::from_fn::<_, 4, _>(|index| ((pattern >> (index * 2)) & 3) as f64);
        for mask in 0..64 {
            let compatible = |a: usize, b: usize| {
                let pair = match (a, b) {
                    (0, 1) => 0,
                    (0, 2) => 1,
                    (0, 3) => 2,
                    (1, 2) => 3,
                    (1, 3) => 4,
                    (2, 3) => 5,
                    _ => unreachable!(),
                };
                mask & (1 << pair) != 0
            };
            assert_eq!(
                bits(search::choose(4, |i| times[i], compatible)),
                bits(oracle(&times, compatible)),
                "pattern={pattern}, mask={mask}"
            );
        }
    }
}

#[test]
fn signed_zero_extreme_values_and_nonfinite_fallback_keep_exact_ties() {
    for times in [
        [0.0, -0.0, 0.0, -0.0, 1.0],
        [f64::MAX, -f64::MAX, 0.0, f64::MIN_POSITIVE, -0.0],
        [f64::NAN, 1.0, 2.0, 3.0, 4.0],
        [f64::INFINITY, f64::INFINITY, f64::NEG_INFINITY, 0.0, -0.0],
    ] {
        for excluded in 0..5 {
            let compatible = |a, b| a != excluded && b != excluded;
            assert_eq!(
                bits(search::choose(5, |i| times[i], compatible)),
                bits(oracle(&times, compatible))
            );
        }
    }
}

#[test]
fn rounded_equal_differences_keep_lexical_order_across_hidden_row_entries() {
    let large = 2.0_f64.powi(60);
    let times = [128.0, large + 768.0, large + 512.0, large + 1024.0, 0.0];
    assert_eq!(
        (times[0] - times[1]).abs().to_bits(),
        (times[0] - times[2]).abs().to_bits()
    );
    let compatible = |a, b| a == 0 && (b == 1 || b == 2);
    assert_eq!(
        bits(search::choose(5, |i| times[i], compatible)),
        bits(oracle(&times, compatible))
    );
}

#[test]
fn full_capacity_random_masks_keep_the_exact_original_pair() {
    let mut state = 0x1234_5678_9abc_def0u64;
    let mut times = [0.0; search::LIMIT];
    for case in 0..64 {
        for value in &mut times {
            state = state.wrapping_mul(6364136223846793005).wrapping_add(1);
            *value = ((state >> 32) % 10000) as f64 / 13.0;
        }
        let compatible = |a: usize, b: usize| (a * 7919 + b * 104729 + case).is_multiple_of(101);
        assert_eq!(
            bits(search::choose(search::LIMIT, |i| times[i], compatible)),
            bits(oracle(&times, compatible))
        );
    }
}

#[test]
fn common_full_queue_uses_one_compatibility_check_and_no_heap_allocation() {
    let mut times = [0.0; search::LIMIT];
    for (i, time) in times.iter_mut().enumerate() {
        *time = i as f64 / 7.0;
    }
    let expected = bits(oracle(&times, |_, _| true));
    let comparisons = Cell::new(0);
    ALLOCATIONS.set(0);
    COUNTING.set(true);
    let result = search::choose(
        search::LIMIT,
        |i| times[i],
        |_, _| {
            comparisons.set(comparisons.get() + 1);
            true
        },
    );
    COUNTING.set(false);
    assert_eq!(bits(result), expected);
    assert_eq!(comparisons.get(), 1);
    assert_eq!(ALLOCATIONS.get(), 0);
    assert_eq!(search::workspace_bytes(), 1_672);
}

#[test]
fn no_compatible_pair_keeps_the_existing_refusal_and_empty_inputs_are_safe() {
    let times = [0.0; search::LIMIT];
    assert!(search::choose(search::LIMIT, |i| times[i], |_, _| false).is_none());
    assert!(search::choose(0, |_| unreachable!(), |_, _| unreachable!()).is_none());
    assert!(search::choose(1, |_| 0.0, |_, _| unreachable!()).is_none());
}
