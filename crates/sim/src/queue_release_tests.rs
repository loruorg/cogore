use super::*;

// The pre-search completion/lease loops are kept as an independent oracle.
#[cfg(feature = "replay-state")]
impl Queue {
    fn release_original(
        &mut self,
        now: f64,
        available: bool,
        result: &mut Effects,
    ) -> Result<(), SimError> {
        // Finish first at a shared time, so a valid final acknowledgment prevents
        // a redelivery whose visibility lease ends at that same instant.
        let mut handle = self.flights.head;
        while handle != NO_SLOT {
            let (flight, next) = self.flights.get(handle);
            if flight.finish > now + EPS {
                handle = next;
                continue;
            }
            self.flights.remove(handle);
            handle = next;
            let success = if available && !flight.batch.poison {
                flight.success
            } else {
                0.0
            };
            let effect_end = flight.batch.lo + flight.batch.count() * success;
            let unique_effects = self.applied.insert(flight.batch.lo, effect_end)?;
            let repeated = (effect_end - flight.batch.lo - unique_effects).max(0.0);
            if !self.policy.idempotency {
                self.duplicates += repeated;
                result.duplicates += repeated;
            }
            let acknowledged =
                flight.batch.lo + flight.batch.count() * success * (1.0 - flight.ack_loss);
            let completed = self.terminal.insert(flight.batch.lo, acknowledged)?;
            self.completed += completed;
            result.completed += completed;
            if completed > EPS {
                self.completion_at = self.completion_at.max(flight.finish);
            }
            if acknowledged < flight.batch.hi - EPS && !flight.redelivered {
                self.retry(
                    Batch {
                        lo: acknowledged,
                        ..flight.batch
                    },
                    now,
                    false,
                )?;
            }
        }
        let mut handle = self.flights.head;
        while handle != NO_SLOT {
            let (flight, next) = self.flights.get(handle);
            if !flight.redelivered
                && !self.policy.heartbeats
                && flight.visible_until <= now + EPS
                && flight.visible_until < flight.finish - EPS
            {
                self.flights.mark_redelivered(handle);
                self.retry(flight.batch, now, true)?;
            }
            handle = next;
        }
        let mut index = 0;
        while index < self.exhausted.len() {
            let batch = self.exhausted[index];
            let overlap = |other: &Batch| other.lo < batch.hi && other.hi > batch.lo;
            if self.flights.iter().any(|flight| overlap(&flight.batch))
                || self.ready.iter().any(overlap)
            {
                index += 1;
                continue;
            }
            self.exhausted.remove(index);
            let count = self.terminal.insert(batch.lo, batch.hi)?;
            if self.policy.dead_letters {
                self.dead_letters += count;
                result.dead_letters += count;
            } else {
                self.lost += count;
                result.lost += count;
            }
            if count > EPS {
                self.completion_at = self.completion_at.max(now);
            }
        }
        Ok(())
    }
}

// Preserve the old `continue` predicate for unordered floating-point values.
#[allow(clippy::needless_bool)]
fn original_find(
    buffer: &FlightBuffer,
    mut handle: u32,
    now: f64,
    lease: bool,
    heartbeats: bool,
) -> Option<(u32, Flight, u32)> {
    while handle != NO_SLOT {
        let (flight, next) = buffer.get(handle);
        let matches = if lease {
            !flight.redelivered
                && !heartbeats
                && flight.visible_until <= now + EPS
                && flight.visible_until < flight.finish - EPS
        } else if flight.finish > now + EPS {
            false
        } else {
            true
        };
        if matches {
            return Some((handle, flight, next));
        }
        handle = next;
    }
    None
}

fn record_bits(record: Option<(u32, Flight, u32)>) -> Option<(u32, [u64; 12], u32)> {
    record.map(|(handle, flight, next)| {
        (
            handle,
            [
                flight.batch.lo.to_bits(),
                flight.batch.hi.to_bits(),
                flight.batch.born.to_bits(),
                flight.batch.due.to_bits(),
                flight.batch.ready.to_bits(),
                u64::from(flight.batch.attempt),
                u64::from(flight.batch.poison),
                flight.finish.to_bits(),
                flight.visible_until.to_bits(),
                u64::from(flight.redelivered),
                flight.success.to_bits(),
                flight.ack_loss.to_bits(),
            ],
            next,
        )
    })
}

#[test]
fn release_search_keeps_the_first_record_and_exact_comparisons() {
    let pool = RangePool::with_flight_capacity(2, 256).unwrap();
    let mut buffer = FlightBuffer::new(pool.clone());
    assert!(buffer.next_finished(NO_SLOT, 0.0).is_none());
    assert!(buffer.next_expired_lease(NO_SLOT, 0.0, false).is_none());
    let values = [
        -0.0,
        0.0,
        f64::from_bits(1),
        EPS,
        1.0 - EPS,
        1.0,
        1.0 + EPS,
        1.0 + 2.0 * EPS,
        f64::MAX,
        f64::INFINITY,
        f64::NEG_INFINITY,
        f64::from_bits(0x7ff8_0000_0000_1234),
    ];
    for index in 0..256 {
        buffer
            .push_exact(Flight {
                batch: Batch {
                    lo: index as f64,
                    hi: index as f64 + 0.5,
                    ready: values[index % values.len()],
                    ..Batch::default()
                },
                finish: values[(index * 5) % values.len()],
                visible_until: values[(index * 7 + 2) % values.len()],
                redelivered: index % 3 == 0,
                ..Flight::default()
            })
            .unwrap();
    }
    // A different queue reuses removed slots. Physical and logical order differ.
    let mut other = FlightBuffer::new(pool);
    for _ in 0..13 {
        buffer.remove(buffer.head);
        other.push_exact(Flight::default()).unwrap();
    }
    for now in values {
        for heartbeats in [false, true] {
            let mut start = buffer.head;
            while start != NO_SLOT {
                assert_eq!(
                    record_bits(buffer.next_finished(start, now)),
                    record_bits(original_find(&buffer, start, now, false, heartbeats))
                );
                assert_eq!(
                    record_bits(buffer.next_expired_lease(start, now, heartbeats)),
                    record_bits(original_find(&buffer, start, now, true, heartbeats))
                );
                start = buffer.get(start).1;
            }
        }
    }
}

#[cfg(feature = "replay-state")]
fn policy() -> Policy {
    Policy {
        capacity: 100_000.0,
        durable: true,
        delayed: true,
        max_deliveries: 3,
        visibility_s: 0.1,
        heartbeats: false,
        backoff_s: 0.01,
        max_backoff_s: 1.0,
        jitter: 0.3,
        dead_letters: true,
        idempotency: false,
    }
}
#[cfg(feature = "replay-state")]
fn queue(count: usize) -> Queue {
    let mut q = Queue::new_shared(
        policy(),
        Workload::default(),
        41,
        "release",
        RangePool::with_flight_capacity(1, count).unwrap(),
    )
    .unwrap();
    q.admit(0.0, count as f64).unwrap();
    q.ready.clear();
    q
}
#[cfg(feature = "replay-state")]
fn flight(index: usize) -> Flight {
    Flight {
        batch: Batch {
            lo: index as f64,
            hi: index as f64 + 1.0,
            attempt: 1,
            ..Batch::default()
        },
        finish: 1.0,
        visible_until: 1.0,
        redelivered: false,
        success: 1.0,
        ack_loss: 0.0,
    }
}
#[cfg(feature = "replay-state")]
fn effects_bits(e: Effects) -> [u64; 8] {
    [
        e.attempts.to_bits(),
        e.retries.to_bits(),
        e.one_off_attempts.to_bits(),
        e.completed.to_bits(),
        e.duplicates.to_bits(),
        e.lost.to_bits(),
        e.dead_letters.to_bits(),
        e.early.to_bits(),
    ]
}

#[cfg(feature = "replay-state")]
fn state(queue: &Queue, buffer: &mut crate::replay_codec::StateBuffer) {
    use crate::replay_fields::State;
    buffer
        .encode(
            crate::replay_codec::Identity {
                run: [37; 32],
                board_state: 0,
                tick: 0,
            },
            |writer| queue.save(writer),
        )
        .unwrap();
}
#[cfg(feature = "replay-state")]
fn check_release(before: &mut Queue, after: &mut Queue, now: f64, available: bool) -> bool {
    let _ = after
        .flights
        .numbers(now, now + 1.0, after.policy.heartbeats);
    let mut left_effect = Effects::default();
    let mut right_effect = Effects::default();
    let left_result = before.release_original(now, available, &mut left_effect);
    let right_result = after.release(now, available, &mut right_effect);
    assert_eq!(
        left_result.as_ref().map_err(ToString::to_string),
        right_result.as_ref().map_err(ToString::to_string)
    );
    assert_eq!(effects_bits(left_effect), effects_bits(right_effect));
    let old_numbers = before
        .flights
        .numbers_uncached(now, now + 1.0, before.policy.heartbeats);
    let new_numbers = after
        .flights
        .numbers(now, now + 1.0, after.policy.heartbeats);
    assert_eq!(
        [
            old_numbers.active.to_bits(),
            old_numbers.leased.to_bits(),
            old_numbers.next.to_bits()
        ],
        [
            new_numbers.active.to_bits(),
            new_numbers.leased.to_bits(),
            new_numbers.next.to_bits()
        ],
        "derived cache after release success or error"
    );
    let mut left = crate::replay_codec::StateBuffer::new(1_000_000).unwrap();
    let mut right = crate::replay_codec::StateBuffer::new(1_000_000).unwrap();
    state(before, &mut left);
    state(after, &mut right);
    assert_eq!(left.bytes(), right.bytes(), "release at {now}");
    assert_eq!(
        before.range_pool().flight_usage(),
        after.range_pool().flight_usage()
    );
    left_result.is_ok()
}

#[cfg(feature = "replay-state")]
#[test]
fn release_search_keeps_complete_before_lease_ties_and_retry_order() {
    for heartbeats in [false, true] {
        for idempotency in [false, true] {
            for available in [false, true] {
                let mut before = queue(48);
                before.policy.heartbeats = heartbeats;
                before.policy.idempotency = idempotency;
                for index in 0..48 {
                    let mut f = flight(index);
                    f.finish = 0.1 + (index % 4) as f64 * EPS * 0.5;
                    f.visible_until = 0.1;
                    f.success = if index % 3 == 0 { 0.75 } else { 1.0 };
                    f.ack_loss = if index % 4 == 0 { 0.25 } else { 0.0 };
                    f.redelivered = index % 7 == 0;
                    f.batch.poison = index % 11 == 0;
                    before.flights.push_exact(f).unwrap();
                }
                let mut after = before.clone();
                for now in [0.05, 0.1 - EPS, 0.1, 0.1 + EPS, 0.2] {
                    if !check_release(&mut before, &mut after, now, available) {
                        break;
                    }
                }
            }
        }
    }
}

#[cfg(feature = "replay-state")]
#[test]
fn release_search_keeps_full_arena_order_and_reuse() {
    let mut before = queue(4096);
    before.policy.heartbeats = true;
    for index in 0..4096 {
        let mut f = flight(index);
        f.finish = (index / 64) as f64 * 0.001;
        before.flights.push_exact(f).unwrap();
    }
    let mut after = before.clone();
    for step in 0..64 {
        assert!(check_release(
            &mut before,
            &mut after,
            step as f64 * 0.001,
            true
        ));
    }
    assert!(before.complete());
    for q in [&mut before, &mut after] {
        q.admit(1.0, 64.0).unwrap();
        q.ready.clear();
        for index in 4096..4160 {
            q.flights.push_exact(flight(index)).unwrap();
        }
    }
    assert!(check_release(&mut before, &mut after, 1.0, true));
    assert!(before.complete());
}

#[cfg(feature = "replay-state")]
#[test]
fn release_search_keeps_error_mutations_and_callback_order() {
    for lease_error in [false, true] {
        let mut before = queue(3);
        before.policy.max_deliveries = 1;
        before.exhausted.extend((0..BATCHES).map(|index| Batch {
            lo: 10.0 + index as f64,
            hi: 11.0 + index as f64,
            attempt: 1,
            ..Batch::default()
        }));
        let mut first = flight(0);
        first.finish = if lease_error { 2.0 } else { 1.0 };
        first.visible_until = 1.0;
        first.ack_loss = 1.0;
        before.flights.push_exact(first).unwrap();
        before.flights.push_exact(flight(1)).unwrap();
        let mut after = before.clone();
        assert!(!check_release(&mut before, &mut after, 1.0, true));
        if lease_error {
            assert_eq!(after.completed, 1.0); // completion pass precedes the lease error
            assert!(after.flights.get(after.flights.head).0.redelivered);
        } else {
            assert_eq!(after.completed, 0.0); // error prevents the second completion
        }
    }
    // The first completed effect exhausts its exact range capacity. No later
    // acknowledgment or completion may run after that error.
    let mut before = queue(2);
    for index in 0..RANGES {
        before
            .applied
            .insert(10.0 + 2.0 * index as f64, 11.0 + 2.0 * index as f64)
            .unwrap();
    }
    before.flights.push_exact(flight(0)).unwrap();
    before.flights.push_exact(flight(1)).unwrap();
    let mut after = before.clone();
    assert!(!check_release(&mut before, &mut after, 1.0, true));
    assert_eq!(after.flights.count, 1);
    assert_eq!(after.completed, 0.0);
}

#[cfg(feature = "replay-state")]
#[test]
#[ignore = "local timing diagnostic; use --release --ignored --nocapture --test-threads=1"]
fn release_search_before_after_native_timing() {
    use std::{hint::black_box, time::Instant};
    let mut old_times = Vec::with_capacity(9);
    let mut new_times = Vec::with_capacity(9);
    for round in 0..9 {
        for search in if round % 2 == 0 {
            [false, true]
        } else {
            [true, false]
        } {
            let mut queue = queue(4096);
            queue.policy.heartbeats = true;
            for index in 0..4096 {
                let mut f = flight(index);
                f.finish = (index / 64) as f64 * 0.001;
                queue.flights.push_exact(f).unwrap();
            }
            let mut effect = Effects::default();
            let started = Instant::now();
            for step in 0..64 {
                let now = step as f64 * 0.001;
                if search {
                    queue.release(now, true, &mut effect).unwrap();
                } else {
                    queue.release_original(now, true, &mut effect).unwrap();
                }
            }
            black_box(effect);
            let elapsed = started.elapsed().as_secs_f64() * 1000.0;
            assert_eq!(queue.completed, 4096.0);
            if search {
                new_times.push(elapsed);
            } else {
                old_times.push(elapsed);
            }
        }
    }
    old_times.sort_by(f64::total_cmp);
    new_times.sort_by(f64::total_cmp);
    println!(
        "release search: 4096 exact flights, 64 finish groups; old median {:.6} ms; new median {:.6} ms; old {:?}; new {:?}",
        old_times[4], new_times[4], old_times, new_times
    );
}
