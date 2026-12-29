use super::*;

fn original(buffer: &FlightBuffer, at: f64, end: f64, heartbeats: bool) -> FlightNumbers {
    FlightNumbers {
        leased: buffer
            .iter()
            .filter(|flight| !flight.redelivered)
            .map(|flight| flight.batch.count())
            .sum(),
        active: buffer.iter().map(|flight| flight.batch.count()).sum(),
        next: buffer
            .iter()
            .map(|flight| {
                if !flight.redelivered && !heartbeats {
                    flight.finish.min(flight.visible_until)
                } else {
                    flight.finish
                }
            })
            .filter(|time| *time > at + EPS)
            .fold(end, f64::min),
    }
}

fn bits(values: &FlightNumbers) -> [u64; 3] {
    [
        values.leased.to_bits(),
        values.active.to_bits(),
        values.next.to_bits(),
    ]
}

#[test]
fn single_lock_numeric_scan_keeps_original_sum_seeds_and_event_bits() {
    let pool = RangePool::with_flight_capacity(2, 1024).unwrap();
    let mut buffer = FlightBuffer::new(pool.clone());
    let empty = buffer.numbers(0.0, 1.0, false);
    assert_eq!(empty.leased.to_bits(), (-0.0_f64).to_bits());
    assert_eq!(empty.active.to_bits(), (-0.0_f64).to_bits());
    let values = [
        -0.0,
        0.0,
        f64::from_bits(1),
        1e-12,
        1.0 / 3.0,
        1.0,
        1e16,
        f64::MAX,
        f64::INFINITY,
        f64::NEG_INFINITY,
        f64::NAN,
        f64::from_bits(0x7ff8_0000_0000_1234),
    ];
    for index in 0..1024 {
        buffer
            .push_exact(Flight {
                batch: Batch {
                    lo: values[index % values.len()],
                    hi: values[(index * 7 + 1) % values.len()],
                    ..Batch::default()
                },
                finish: values[(index * 5 + 2) % values.len()],
                visible_until: values[(index * 3 + 4) % values.len()],
                redelivered: index % 3 == 0,
                ..Flight::default()
            })
            .unwrap();
    }
    for at in [-0.0, 0.0, 0.5, 1.0, 1e12] {
        for end in [at, at + EPS, at + 1.0, f64::MAX] {
            for heartbeats in [false, true] {
                assert_eq!(
                    bits(&buffer.numbers(at, end, heartbeats)),
                    bits(&original(&buffer, at, end, heartbeats))
                );
            }
        }
    }
    // Removing and reusing the first slot changes physical slot order, but
    // must not change the logical left fold or leak another queue's record.
    buffer.remove(buffer.head);
    let mut other = FlightBuffer::new(pool);
    other.push_exact(Flight::default()).unwrap();
    buffer.remove(buffer.head);
    buffer.push_exact(Flight::default()).unwrap();
    assert_eq!(
        bits(&buffer.numbers(0.0, 1.0, false)),
        bits(&original(&buffer, 0.0, 1.0, false))
    );
}

#[test]
fn index_and_cache_storage_bound_and_cold_copy_are_explicit() {
    assert_eq!(std::mem::size_of::<FlightSlot>(), 96 + 32);
    // Original FlightBuffer: two handles, usize count, and the graph pool.
    let original_header = 8 + std::mem::size_of::<usize>() + std::mem::size_of::<RangePool>();
    assert!(std::mem::size_of::<FlightBuffer>() - original_header <= 64);
    let added = 39_840 * 32 + 996 * (std::mem::size_of::<FlightBuffer>() - original_header);
    assert!(added <= 1_338_624);
    let pool = RangePool::with_flight_capacity(2, 8).unwrap();
    let mut buffer = FlightBuffer::new(pool.clone());
    buffer
        .push_exact(Flight {
            batch: Batch {
                lo: 0.0,
                hi: 0.25,
                ..Batch::default()
            },
            finish: 5.0,
            visible_until: 8.0,
            ..Flight::default()
        })
        .unwrap();
    let _ = buffer.numbers(1.0, 2.0, false);
    let mut copy = buffer.clone_into(&pool).unwrap();
    assert!(copy.cache.lookup(1.0, 2.0, false).is_none());
    for (at, end) in [
        (1.0, f64::INFINITY),
        (f64::INFINITY, f64::INFINITY),
        (f64::NAN, f64::NAN),
        (-1.0, 2.0),
        (0.0, -0.0),
        (3.0, 6.0),
    ] {
        assert_eq!(
            bits(&copy.numbers(at, end, false)),
            bits(&original(&copy, at, end, false))
        );
    }
    copy.clear();
    assert!(copy.cache.lookup(0.0, 1.0, false).is_none());
    assert_eq!(copy.root, NO_SLOT);
    assert_eq!(
        bits(&copy.numbers(0.0, 1.0, false)),
        bits(&original(&copy, 0.0, 1.0, false))
    );
    eprintln!(
        "flight index/cache: slot={}, ownerHeader={}, addedFullGraph={added}",
        std::mem::size_of::<FlightSlot>(),
        std::mem::size_of::<FlightBuffer>()
    );
}

#[test]
fn cached_numbers_keep_forward_query_and_tail_append_boundaries() {
    let pool = RangePool::with_flight_capacity(1, 4).unwrap();
    let mut buffer = FlightBuffer::new(pool);
    let flight = Flight {
        batch: Batch {
            lo: 0.0,
            hi: 0.25,
            ..Batch::default()
        },
        finish: 10.0,
        visible_until: 12.0,
        ..Flight::default()
    };
    buffer.push_exact(flight).unwrap();
    for at in [0.0, 1.0, 3.0] {
        assert_eq!(
            bits(&buffer.numbers(at, 20.0, false)),
            bits(&original(&buffer, at, 20.0, false))
        );
    }
    let threshold = 3.0 + EPS;
    buffer
        .push_exact(Flight {
            finish: threshold,
            ..flight
        })
        .unwrap();
    buffer
        .push_exact(Flight {
            finish: f64::from_bits(threshold.to_bits() + 1),
            ..flight
        })
        .unwrap();
    for at in [3.0, f64::from_bits(3.0_f64.to_bits() + 1), 4.0, 1.0] {
        for heartbeats in [false, true] {
            assert_eq!(
                bits(&buffer.numbers(at, 20.0, heartbeats)),
                bits(&original(&buffer, at, 20.0, heartbeats))
            );
        }
    }
    buffer.mark_redelivered(buffer.head);
    assert_eq!(
        bits(&buffer.numbers(4.0, 20.0, false)),
        bits(&original(&buffer, 4.0, 20.0, false))
    );
    buffer.remove(buffer.head);
    buffer.push_exact(flight).unwrap();
    assert_eq!(
        bits(&buffer.numbers(4.0, 20.0, false)),
        bits(&original(&buffer, 4.0, 20.0, false))
    );
}

fn policy() -> Policy {
    Policy {
        capacity: 10000.0,
        durable: true,
        delayed: true,
        max_deliveries: 3,
        visibility_s: 0.01,
        heartbeats: false,
        backoff_s: 0.025,
        max_backoff_s: 1.0,
        jitter: 0.3,
        dead_letters: true,
        idempotency: false,
    }
}

#[cfg(feature = "replay-state")]
fn encoded(queue: &Queue, buffer: &mut crate::replay_codec::StateBuffer) {
    use crate::replay_fields::State;
    buffer
        .encode(
            crate::replay_codec::Identity {
                run: [42; 32],
                board_state: 0,
                tick: 0,
            },
            |writer| queue.save(writer),
        )
        .unwrap();
}

#[cfg(feature = "replay-state")]
#[test]
fn numeric_scan_matches_cached_queue_at_every_tick_and_error() {
    use crate::replay_codec::StateBuffer;
    for seed in 0..12 {
        for visibility in [1e-10, 0.01, 0.1, 1.0] {
            let mut policy = policy();
            policy.visibility_s = visibility;
            policy.heartbeats = seed % 3 == 0;
            policy.idempotency = seed % 2 == 1;
            let mut before = Queue::new_shared(
                policy,
                Workload {
                    duration_s: if seed % 2 == 0 { 0.01 } else { 0.1 },
                    delay_s: 0.1,
                    poison_ratio: if seed % 2 == 0 { 0.02 } else { 0.0 },
                },
                seed,
                "numbers",
                RangePool::with_flight_capacity(1, 1024).unwrap(),
            )
            .unwrap();
            let mut after = before.clone();
            before.flights.index_enabled = false;
            let mut left = StateBuffer::new(200_000).unwrap();
            let mut right = StateBuffer::new(200_000).unwrap();
            for tick in 0..100 {
                let now = f64::from(tick) * 0.01;
                if tick % 5 == 0 {
                    before.admit(now, 1.0 / 3.0).unwrap();
                    after.admit(now, 1.0 / 3.0).unwrap();
                }
                let success = if (30..40).contains(&tick) { 0.0 } else { 0.9 };
                let available = !(60..65).contains(&tick);
                let old = before.tick_mode(
                    now, 0.01, 100.0, 64.0, 0.001, success, 0.05, available, true, false,
                );
                let new = after.tick_mode(
                    now, 0.01, 100.0, 64.0, 0.001, success, 0.05, available, true, true,
                );
                assert_eq!(
                    old.as_ref()
                        .map(|e| format!("{e:?}"))
                        .map_err(ToString::to_string),
                    new.as_ref()
                        .map(|e| format!("{e:?}"))
                        .map_err(ToString::to_string),
                    "seed{seed} visibility{visibility} tick{tick}"
                );
                encoded(&before, &mut left);
                encoded(&after, &mut right);
                assert_eq!(
                    left.bytes(),
                    right.bytes(),
                    "seed{seed} visibility{visibility} tick{tick}"
                );
                if old.is_err() {
                    break;
                }
            }
        }
    }
}

fn timing_queue() -> Queue {
    let mut policy = policy();
    policy.heartbeats = true;
    let mut queue = Queue::new_shared(
        policy,
        Workload::default(),
        7,
        "timing",
        RangePool::with_flight_capacity(1, 4096).unwrap(),
    )
    .unwrap();
    queue.admit(0.0, 512.0).unwrap();
    queue.ready.clear();
    for index in 0..4096 {
        queue
            .flights
            .push_exact(Flight {
                batch: Batch {
                    lo: f64::from(index) / 8.0,
                    hi: f64::from(index + 1) / 8.0,
                    born: 0.0,
                    due: 0.0,
                    ready: 0.0,
                    attempt: 1,
                    poison: false,
                },
                finish: 0.001 + f64::from(index / 64) * 0.001,
                visible_until: 1.0,
                redelivered: false,
                success: 1.0,
                ack_loss: 0.0,
            })
            .unwrap();
    }
    queue
}

#[cfg(feature = "replay-state")]
#[test]
fn full_arena_release_keeps_the_same_state_with_both_scan_paths() {
    let mut before = timing_queue();
    let mut after = before.clone();
    before.flights.index_enabled = false;
    before
        .tick_mode(0.0, 0.1, 10000.0, 10000.0, 0.0, 1.0, 0.0, true, true, false)
        .unwrap();
    after
        .tick_mode(0.0, 0.1, 10000.0, 10000.0, 0.0, 1.0, 0.0, true, true, true)
        .unwrap();
    assert_eq!(before.completed, 512.0);
    assert!(before.complete());
    let mut left = crate::replay_codec::StateBuffer::new(500_000).unwrap();
    let mut right = crate::replay_codec::StateBuffer::new(500_000).unwrap();
    encoded(&before, &mut left);
    encoded(&after, &mut right);
    assert_eq!(left.bytes(), right.bytes());
}

#[test]
#[ignore = "local timing diagnostic; use --release --ignored --nocapture --test-threads=1"]
fn numeric_scan_before_after_native_timing() {
    use std::{hint::black_box, time::Instant};
    let mut old_times = Vec::with_capacity(9);
    let mut new_times = Vec::with_capacity(9);
    for round in 0..9 {
        for numeric_scan in if round % 2 == 0 {
            [false, true]
        } else {
            [true, false]
        } {
            let mut queue = timing_queue();
            let started = Instant::now();
            let result = queue
                .tick_mode(
                    0.0,
                    0.1,
                    10000.0,
                    10000.0,
                    0.0,
                    1.0,
                    0.0,
                    true,
                    true,
                    numeric_scan,
                )
                .unwrap();
            black_box(result);
            let elapsed = started.elapsed().as_secs_f64() * 1000.0;
            assert_eq!(queue.completed, 512.0);
            if numeric_scan {
                new_times.push(elapsed);
            } else {
                old_times.push(elapsed);
            }
        }
    }
    old_times.sort_by(f64::total_cmp);
    new_times.sort_by(f64::total_cmp);
    println!(
        "numeric scan: 4096 exact flights, 64 finish groups, one 0.1 s tick; old median {:.6} ms; new median {:.6} ms; old {:?}; new {:?}",
        old_times[4], new_times[4], old_times, new_times
    );
}
