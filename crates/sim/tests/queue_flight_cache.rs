const EPS: f64 = 1e-8;
#[path = "../src/queue_flight_cache.rs"]
mod cache;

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
            ALLOCATIONS.with(|count| count.set(count.get() + 1));
        }
        unsafe { System.alloc(layout) }
    }
    unsafe fn dealloc(&self, pointer: *mut u8, layout: Layout) {
        unsafe { System.dealloc(pointer, layout) };
    }
}
#[global_allocator]
static ALLOCATOR: Measured = Measured;

#[test]
fn first_rebuild_and_every_cache_operation_allocate_nothing() {
    let mut cache = cache::FlightCache::default();
    ALLOCATIONS.with(|count| count.set(0));
    COUNTING.with(|active| active.set(true));
    for round in 0..1000 {
        let at = f64::from(round);
        cache.rebuild(at, false);
        for index in 0..64 {
            cache.append(f64::from(index) / 7.0, index % 3 == 0, at + 2.0, at + 1.0);
        }
        std::hint::black_box(cache.lookup(at, at + 4.0, false));
        std::hint::black_box(cache.lookup(at + 0.5, at + 4.0, false));
        cache.invalidate_redelivery();
        std::hint::black_box(cache.lookup(at, at + 4.0, false));
        cache.invalidate_remove();
        cache.reset();
        cache.install_rebuilt(
            at,
            false,
            cache::FlightValues {
                active: 3.0,
                leased: 2.0,
                next: at + 2.0,
            },
            true,
        );
        std::hint::black_box(cache.lookup(at, at + 4.0, false));
    }
    COUNTING.with(|active| active.set(false));
    assert_eq!(ALLOCATIONS.with(Cell::get), 0);
}
