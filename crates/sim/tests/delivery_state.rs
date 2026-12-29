#[allow(dead_code)]
#[path = "../src/delivery.rs"]
mod delivery;
#[allow(dead_code)]
#[path = "../src/rng.rs"]
mod rng;
use delivery::{RetryPolicy, RetryWheel, SubscriberDelivery};

fn wheel(jitter: f64) -> RetryWheel {
    RetryWheel::new(
        RetryPolicy {
            retries: 4,
            base_ms: 1000.0,
            maximum_ms: 8000.0,
            kind: cogore_content::BackoffKind::Exponential,
            jitter,
            dt: 0.1,
        },
        77,
        "sender",
    )
    .unwrap()
}

#[test]
fn retries_conserve_original_messages_and_jitter_spreads_the_wave() {
    let mut fixed = wheel(0.0);
    let mut spread = wheel(1.0);
    fixed.originals(160.0);
    spread.originals(160.0);
    fixed.finish_with_latency(0.0, 0.0);
    spread.finish_with_latency(0.0, 0.0);
    let mut fixed_peak: f64 = 0.0;
    let mut spread_peak: f64 = 0.0;
    for _ in 0..200 {
        fixed_peak = fixed_peak.max(fixed.begin());
        spread_peak = spread_peak.max(spread.begin());
        fixed.finish_with_latency(1.0, 0.0);
        spread.finish_with_latency(1.0, 0.0);
    }
    assert_eq!(fixed.completed, 160.0);
    assert_eq!(spread.completed, 160.0);
    assert_eq!(fixed.pending(), 0.0);
    assert_eq!(spread.pending(), 0.0);
    assert!(spread_peak < fixed_peak);
}

#[test]
fn exhausted_retries_are_separate_from_messages_still_in_the_queue() {
    let mut retry = wheel(0.0);
    retry.originals(100.0);
    retry.finish_with_latency(0.8, 0.0);
    for _ in 0..200 {
        retry.begin();
        retry.finish_with_latency(0.8, 0.0);
    }
    assert!((retry.completed + retry.exhausted - 100.0).abs() < 1e-10);
    assert!((retry.exhausted - 100.0 * 0.2f64.powi(5)).abs() < 1e-10);
    assert!(retry.attempts > 20.0);
}

#[test]
fn a_new_offline_subscriber_gets_the_retained_state_on_reconnect() {
    let mut retained = SubscriberDelivery::new(200_000.0, 0.05, 10.0, 1, true);
    let mut unretained = SubscriberDelivery::new(200_000.0, 0.05, 10.0, 1, false);
    retained.tick(0.0, 1.0, 0.0, true, f64::MAX);
    unretained.tick(0.0, 1.0, 0.0, true, f64::MAX);
    assert_eq!(retained.delivered, 190_000.0);
    assert_eq!(retained.pending(), 10_000.0);
    retained.tick(9.9, 0.0, 0.0, true, f64::MAX);
    assert_eq!(retained.delivered, 190_000.0);
    retained.tick(10.0, 0.0, 0.0, true, f64::MAX);
    unretained.tick(10.0, 0.0, 0.0, true, f64::MAX);
    assert_eq!(retained.delivered, 200_000.0);
    assert_eq!(retained.final_missing(), 0.0);
    assert_eq!(unretained.final_missing(), 10_000.0);
}

#[test]
fn qos_zero_can_deliver_retained_state_but_cannot_recover_a_lost_delivery() {
    let mut zero = SubscriberDelivery::new(100.0, 0.0, 0.0, 0, true);
    let mut one = SubscriberDelivery::new(100.0, 0.0, 0.0, 1, true);
    zero.tick(0.0, 1.0, 0.1, true, f64::MAX);
    one.tick(0.0, 1.0, 0.1, true, f64::MAX);
    zero.tick(0.1, 0.0, 0.0, true, f64::MAX);
    one.tick(0.1, 0.0, 0.0, true, f64::MAX);
    assert_eq!(zero.final_missing(), 10.0);
    assert_eq!(one.final_missing(), 0.0);
    let mut healthy = SubscriberDelivery::new(100.0, 1.0, 1.0, 0, true);
    healthy.tick(0.0, 1.0, 0.0, true, f64::MAX);
    healthy.tick(1.0, 0.0, 0.0, true, f64::MAX);
    assert_eq!(healthy.delivered, 100.0);
}
#[cfg(feature = "replay-state")]
use cogore_sim::replay_codec;
#[cfg(feature = "replay-state")]
#[allow(dead_code, unused_imports, unused_macros)]
#[path = "../src/replay_fields.rs"]
mod replay_fields;
