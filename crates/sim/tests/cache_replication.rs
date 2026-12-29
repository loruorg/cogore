use cogore_content::{Part, TrafficClass};
use cogore_sim::{cache::CacheState, replication::ReplicationState};
use proptest::prelude::*;
use serde_json::{Value, json};

fn part(kind: &str, props: Value) -> Part {
    serde_json::from_value(json!({"id":"node","type":kind,"props":props})).unwrap()
}
fn traffic() -> Vec<TrafficClass> {
    serde_json::from_value(json!([{
        "id":"requests","from":"client","rate":{"base":1000},
        "reqBytes":64,"respBytes":1000,"readRatio":0.9,"keys":{"count":1000,"zipf":1}
    }]))
    .unwrap()
}
fn cache(props: Value) -> CacheState {
    CacheState::new(&part("cache.redis", props), &traffic()).unwrap()
}
fn replica(props: Value) -> ReplicationState {
    let kind = if props.get("writeQuorum").is_some() || props.get("clockMode").is_some() {
        "db.kv"
    } else {
        "db.postgres"
    };
    ReplicationState::new(&part(kind, props), &traffic()).unwrap()
}

#[test]
fn cache_warm_start_is_useful_and_expiry_is_real() {
    let mut state = cache(json!({"sizeGb":0.01,"ttlS":60}));
    let first = state.tick(0.0, 0.1, &[900.0], &[0.0]).unwrap()[0].clone();
    assert!(first.hit_ratio > 0.9);
    state.expire(0).unwrap();
    let expired = state.tick(0.1, 0.1, &[900.0], &[0.0]).unwrap()[0].clone();
    assert_eq!(expired.hit_ratio, 0.0);
    assert_eq!(expired.forward_reads, 900.0);
    for tick in 2..100 {
        state
            .tick(tick as f64 * 0.1, 0.1, &[900.0], &[0.0])
            .unwrap();
    }
    assert!(state.tick(10.0, 0.1, &[900.0], &[0.0]).unwrap()[0].hit_ratio > 0.8);
}

#[test]
fn a_coalesced_hot_key_waits_for_one_fill() {
    let mut plain = cache(json!({"sizeGb":0.01,"ttlS":10,"coalescing":false}));
    let mut merged = cache(json!({"sizeGb":0.01,"ttlS":10,"coalescing":true}));
    for state in [&mut plain, &mut merged] {
        state.hot_key(0, 1.0).unwrap();
        state.expire(0).unwrap();
        state.set_origin(true, 0.2).unwrap();
    }
    let a = plain.tick(0.0, 0.1, &[1000.0], &[0.0]).unwrap()[0].clone();
    let b = merged.tick(0.0, 0.1, &[1000.0], &[0.0]).unwrap()[0].clone();
    assert_eq!(a.forward_reads, 1000.0);
    assert_eq!(b.forward_reads, 10.0);
    assert_eq!(b.hit_ratio, 0.0);
    assert_eq!(b.waiting_reads, 990.0);
    assert!(b.wait_ms >= 200.0);
    let during = merged.tick(0.1, 0.1, &[1000.0], &[0.0]).unwrap()[0].clone();
    assert_eq!(during.hit_ratio, 0.0);
    assert_eq!(during.forward_reads, 0.0);
    let filled = merged.tick(0.2, 0.1, &[1000.0], &[0.0]).unwrap()[0].clone();
    assert_eq!(filled.hit_ratio, 1.0);
    assert_eq!(filled.waiting_reads, 0.0);
}

#[test]
fn early_refresh_removes_the_hot_key_expiry_gap() {
    let mut plain = cache(json!({"ttlS":2,"coalescing":true}));
    let mut early = cache(json!({"ttlS":2,"coalescing":true,"earlyRefresh":true}));
    for state in [&mut plain, &mut early] {
        state.hot_key(0, 1.0).unwrap();
        state.set_origin(true, 0.3).unwrap();
    }
    let mut plain_wait = 0.0;
    let mut early_wait = 0.0;
    let mut background = 0.0;
    for tick in 0..30 {
        plain_wait += plain
            .tick(tick as f64 * 0.1, 0.1, &[1000.0], &[0.0])
            .unwrap()[0]
            .waiting_reads;
        let effect = &early
            .tick(tick as f64 * 0.1, 0.1, &[1000.0], &[0.0])
            .unwrap()[0];
        early_wait += effect.waiting_reads;
        background += effect.background_reads;
    }
    assert!(plain_wait > 0.0);
    assert_eq!(early_wait, 0.0);
    assert!(background > 0.0);
}

#[test]
fn stale_values_are_counted_and_the_stale_window_is_bounded() {
    let mut stale = cache(json!({"ttlS":2,"staleWhileRevalidateS":3,"writePolicy":"aside"}));
    let mut fresh = cache(json!({"ttlS":2,"writePolicy":"through"}));
    for state in [&mut stale, &mut fresh] {
        state.hot_key(0, 1.0).unwrap();
    }
    assert!(stale.tick(0.0, 0.1, &[100.0], &[10.0]).unwrap()[0].stale_reads > 0.0);
    assert_eq!(
        fresh.tick(0.0, 0.1, &[100.0], &[10.0]).unwrap()[0].stale_reads,
        0.0
    );
    stale.set_origin(false, 0.2).unwrap();
    assert_eq!(
        stale.tick(2.0, 0.1, &[100.0], &[0.0]).unwrap()[0].hit_ratio,
        1.0
    );
    assert_eq!(
        stale.tick(5.0, 0.1, &[100.0], &[0.0]).unwrap()[0].hit_ratio,
        0.0
    );
}

#[test]
fn write_back_loses_only_pending_writes_on_a_crash() {
    for (policy, expected) in [("back", 5.0), ("through", 0.0)] {
        let mut state = cache(json!({"ttlS":60,"writePolicy":policy}));
        state.set_origin(true, 1.0).unwrap();
        state.tick(0.0, 0.1, &[0.0], &[50.0]).unwrap();
        state.fail();
        let failed = state.tick(0.1, 0.1, &[0.0], &[0.0]).unwrap()[0].clone();
        assert_eq!(failed.lost_writes, expected);
        assert_eq!(
            state.tick(0.2, 0.1, &[0.0], &[0.0]).unwrap()[0].lost_writes,
            0.0
        );
    }
}

#[test]
fn invalidation_and_clock_changes_cannot_silently_keep_a_hot_value() {
    let mut state = cache(json!({"ttlS":10}));
    state.hot_key(0, 1.0).unwrap();
    assert_eq!(
        state.tick(0.0, 0.1, &[100.0], &[0.0]).unwrap()[0].hit_ratio,
        1.0
    );
    state.clock_skew(20_000.0).unwrap();
    assert_eq!(
        state.tick(0.1, 0.1, &[100.0], &[0.0]).unwrap()[0].hit_ratio,
        0.0
    );
    assert!(state.hot_key(2, 0.5).is_err());
    assert!(state.invalidate(0, f64::NAN).is_err());
    assert!(state.tick(0.0, 0.1, &[100.0], &[0.0]).is_err());
}

#[test]
fn asynchronous_failover_loses_the_real_unreplicated_prefix() {
    let mut state =
        replica(json!({"replicas":3,"replication":"async","replicaLagS":1,"writesPerVcpu":1000}));
    for tick in 0..20 {
        state
            .tick(tick as f64 * 0.1, 0.1, &[0.0], &[100.0])
            .unwrap();
    }
    state.fail_primary(2.0).unwrap();
    let effect = state.tick(2.0, 0.1, &[100.0], &[0.0]).unwrap()[0].clone();
    assert!((effect.lost_writes - 100.0).abs() < 1e-6);
    assert!(effect.read_available);
    assert_eq!(effect.live_replicas, 2);
    assert_eq!(
        state.tick(2.1, 0.1, &[100.0], &[0.0]).unwrap()[0].lost_writes,
        0.0
    );
}

#[test]
fn synchronous_replication_delays_acknowledgment_and_preserves_it_on_failure() {
    let mut state =
        replica(json!({"replicas":3,"replication":"sync","replicaLagS":1,"writesPerVcpu":1000}));
    let first = state.tick(0.0, 0.1, &[0.0], &[100.0]).unwrap()[0].clone();
    assert_eq!(first.accepted_writes, 100.0);
    assert_eq!(first.committed_writes, 0.0);
    assert_eq!(first.write_delay_ms, 1000.0);
    for tick in 1..20 {
        state
            .tick(tick as f64 * 0.1, 0.1, &[0.0], &[100.0])
            .unwrap();
    }
    state.fail_primary(2.0).unwrap();
    let effect = state.tick(2.0, 0.1, &[100.0], &[100.0]).unwrap()[0].clone();
    assert_eq!(effect.lost_writes, 0.0);
    assert!(effect.read_available);
    assert_eq!(effect.rejected_writes, 100.0);
}

#[test]
fn quorum_intersection_and_primary_pinning_remove_stale_reads() {
    for (w, r, pin, want_stale) in [
        (1, 1, false, true),
        (2, 2, false, false),
        (1, 1, true, false),
    ] {
        let mut state = replica(
            json!({"replicas":3,"writeQuorum":w,"readQuorum":r,"readYourWrites":pin,"replicaLagS":1}),
        );
        let mut stale = 0.0;
        for tick in 0..30 {
            stale += state
                .tick(tick as f64 * 0.1, 0.1, &[500.0], &[100.0])
                .unwrap()[0]
                .stale_reads;
        }
        assert_eq!(
            stale > 0.0,
            want_stale,
            "W={w}, R={r}, pin={pin}, stale={stale}"
        );
    }
}

#[test]
fn fencing_and_quorums_stop_writes_on_the_minority_side() {
    let mut unsafe_state = replica(json!({"replicas":3,"writeQuorum":1}));
    unsafe_state.partition(2).unwrap();
    assert!(unsafe_state.tick(0.0, 0.1, &[0.0], &[100.0]).unwrap()[0].split_brain_writes > 0.0);
    let mut fenced = replica(json!({"replicas":3,"writeQuorum":1,"fencing":true}));
    fenced.partition(2).unwrap();
    assert_eq!(
        fenced.tick(0.0, 0.1, &[0.0], &[100.0]).unwrap()[0].split_brain_writes,
        0.0
    );
    let mut minority = replica(json!({"replicas":5,"writeQuorum":3,"fencing":true}));
    minority.partition(2).unwrap();
    let effect = &minority.tick(0.0, 0.1, &[0.0], &[100.0]).unwrap()[0];
    assert_eq!(effect.accepted_writes, 0.0);
    assert_eq!(effect.rejected_writes, 100.0);
}

#[test]
fn a_skewed_divergent_writer_cannot_erase_the_shared_prefix() {
    let mut state = replica(json!({"replicas":3,"replicaLagS":0,"writeQuorum":1}));
    state.tick(0.0, 1.0, &[0.0], &[1000.0]).unwrap();
    state.partition(2).unwrap();
    state.clock_skew(2, 1000.0).unwrap();
    state.tick(1.0, 1.0, &[0.0], &[100.0]).unwrap();
    state.heal();
    let loss = state.tick(2.0, 0.1, &[0.0], &[0.0]).unwrap()[0].lost_writes;
    assert!(
        loss > 0.0 && loss < 100.0,
        "Only divergent writes can be lost, got {loss}"
    );
}

#[test]
fn invalidation_cancels_an_old_hot_key_fill() {
    let mut state = cache(json!({"ttlS":10,"coalescing":true}));
    state.hot_key(0, 1.0).unwrap();
    state.expire(0).unwrap();
    state.set_origin(true, 0.2).unwrap();
    state.tick(0.0, 0.1, &[100.0], &[0.0]).unwrap();
    state.invalidate(0, 1.0).unwrap();
    state.tick(0.1, 0.1, &[100.0], &[0.0]).unwrap();
    assert_eq!(
        state.tick(0.2, 0.1, &[100.0], &[0.0]).unwrap()[0].hit_ratio,
        0.0
    );
    assert_eq!(
        state.tick(0.3, 0.1, &[100.0], &[0.0]).unwrap()[0].hit_ratio,
        1.0
    );
}

#[test]
fn a_clock_step_does_not_complete_a_pending_network_read() {
    let mut state = cache(json!({"ttlS":10,"coalescing":true}));
    state.hot_key(0, 1.0).unwrap();
    state.expire(0).unwrap();
    state.set_origin(true, 0.5).unwrap();
    state.tick(0.0, 0.1, &[100.0], &[0.0]).unwrap();
    state.clock_skew(100_000.0).unwrap();
    let waiting = state.tick(0.1, 0.1, &[100.0], &[0.0]).unwrap()[0].clone();
    assert_eq!(waiting.hit_ratio, 0.0);
    assert!(waiting.wait_ms >= 399.0);
    assert_eq!(
        state.tick(0.5, 0.1, &[100.0], &[0.0]).unwrap()[0].hit_ratio,
        1.0
    );
}

#[test]
fn a_durable_single_replica_recovers_its_log_after_downtime() {
    let mut state = replica(json!({"replicas":1,"wal":true}));
    state.tick(0.0, 1.0, &[0.0], &[100.0]).unwrap();
    let failed = state.primary_index().unwrap();
    state.fail_primary(1.0).unwrap();
    assert_eq!(state.live_replicas(), 0);
    assert_eq!(state.primary_index(), None);
    let down = state.tick(1.0, 1.0, &[100.0], &[100.0]).unwrap()[0].clone();
    assert!(!down.read_available);
    assert_eq!(down.rejected_writes, 100.0);
    assert_eq!(down.lost_writes, 0.0);
    state.recover_replica(failed).unwrap();
    assert_eq!(state.live_replicas(), 1);
    assert!(state.tick(2.0, 1.0, &[100.0], &[0.0]).unwrap()[0].read_available);
    assert_eq!(state.progress(0).unwrap().committed, 100.0);
}

#[test]
fn an_old_class_backlog_drains_while_another_class_writes() {
    let mut classes = traffic();
    let mut second = classes[0].clone();
    second.id = "second".into();
    classes.push(second);
    let mut state = ReplicationState::new(
        &part(
            "db.postgres",
            json!({"replicas":3,"replicaLagS":0,"writesPerVcpu":100}),
        ),
        &classes,
    )
    .unwrap();
    state.tick(0.0, 1.0, &[0.0, 0.0], &[1000.0, 0.0]).unwrap();
    let old = state.progress(0).unwrap().applied[1];
    state.tick(1.0, 1.0, &[0.0, 0.0], &[0.0, 100.0]).unwrap();
    let first = state.progress(0).unwrap().applied[1];
    let second = state.progress(1).unwrap().applied[1];
    assert!(first > old, "Old queued work must get CPU time");
    assert!(second > 0.0, "The new class must also get CPU time");
    assert!((first - old + second - 100.0).abs() < 1e-6);
}

#[test]
fn vector_reconciliation_retains_both_branches_in_the_log() {
    let mut state =
        replica(json!({"replicas":3,"replicaLagS":0,"writeQuorum":1,"clockMode":"vector"}));
    state.tick(0.0, 1.0, &[0.0], &[1000.0]).unwrap();
    state.partition(2).unwrap();
    state.clock_skew(2, 1000.0).unwrap();
    state.tick(1.0, 1.0, &[0.0], &[300.0]).unwrap();
    assert!((state.progress(0).unwrap().divergent_writes - 100.0).abs() < 1e-6);
    state.heal();
    let merged = state.progress(0).unwrap();
    assert!((merged.committed - 1300.0).abs() < 1e-6);
    assert_eq!(merged.divergent_writes, 0.0);
    let effect = state.tick(2.0, 1.0, &[100.0], &[50.0]).unwrap()[0].clone();
    assert_eq!(effect.lost_writes, 0.0);
    assert!((state.progress(0).unwrap().committed - 1350.0).abs() < 1e-6);
    assert!(
        state
            .progress(0)
            .unwrap()
            .applied
            .iter()
            .all(|value| (*value - 1350.0).abs() < 1e-6)
    );
}

#[test]
fn a_single_writable_partition_does_not_report_split_brain() {
    let mut state = replica(json!({"replicas":5,"replicaLagS":0,"writeQuorum":3}));
    state.partition(2).unwrap();
    let effect = state.tick(0.0, 1.0, &[0.0], &[100.0]).unwrap()[0].clone();
    assert_eq!(effect.accepted_writes, 60.0);
    assert_eq!(effect.split_brain_writes, 0.0);
}

#[test]
fn synchronous_write_delay_includes_the_apply_queue() {
    let mut state =
        replica(json!({"replicas":3,"replication":"sync","replicaLagS":0.1,"writesPerVcpu":100}));
    let mut delay = 0.0;
    for tick in 0..100 {
        delay = state
            .tick(tick as f64 * 0.1, 0.1, &[0.0], &[1000.0])
            .unwrap()[0]
            .write_delay_ms;
    }
    assert!(
        delay >= 90_000.0,
        "The pending apply work needs at least 90 seconds, got {delay} ms"
    );
    state.tick(10.0, 100.0, &[0.0], &[0.0]).unwrap();
    assert!(state.progress(0).unwrap().pending_writes < 1e-6);
    assert_eq!(
        state.tick(110.0, 0.1, &[0.0], &[0.0]).unwrap()[0].write_delay_ms,
        100.0
    );
}

#[test]
fn normalized_keys_reuse_the_same_value_instead_of_tracking_variants() {
    let mut classes = traffic();
    let keys = classes[0].keys.as_mut().unwrap();
    keys.count = 1_000_000;
    keys.zipf = 0.0;
    keys.variants_per_key = 100;
    classes[0].rate.base = 5000.0;
    let make = |normalized| {
        CacheState::new(
            &part(
                "cache.redis",
                json!({"sizeGb":0.035,"ttlS":3600,"normalizeKeys":normalized}),
            ),
            &classes,
        )
        .unwrap()
    };
    let mut raw = make(false);
    let mut normalized = make(true);
    let raw_hit = raw.tick(0.0, 0.1, &[5000.0], &[0.0]).unwrap()[0].hit_ratio;
    let normalized_hit = normalized.tick(0.0, 0.1, &[5000.0], &[0.0]).unwrap()[0].hit_ratio;
    assert!(raw_hit < 0.04);
    assert!(normalized_hit > 0.99);
}

#[test]
fn negative_entries_and_bloom_filters_save_different_source_work() {
    let mut classes = traffic();
    classes[0].keys.as_mut().unwrap().missing_ratio = 0.99;
    let make = |props| CacheState::new(&part("cache.redis", props), &classes).unwrap();
    let mut plain = make(json!({"sizeGb":1,"ttlS":600}));
    let mut negative = make(json!({"sizeGb":1,"ttlS":600,"negativeCaching":true}));
    let mut bloom = make(json!({"sizeGb":1,"ttlS":600,"bloomFilter":true,"bloomBitsPerItem":10}));
    let plain = plain.tick(0.0, 0.1, &[1000.0], &[0.0]).unwrap()[0].clone();
    let negative = negative.tick(0.0, 0.1, &[1000.0], &[0.0]).unwrap()[0].clone();
    let bloom = bloom.tick(0.0, 0.1, &[1000.0], &[0.0]).unwrap()[0].clone();
    assert!(plain.forward_reads >= 990.0);
    assert!(negative.hit_ratio > 0.99);
    assert!(negative.forward_reads < 10.0);
    assert!(bloom.filtered_reads > 980.0);
    assert!(
        bloom.hit_ratio < 0.02,
        "A filter rejection is not a cache hit"
    );
    assert!(
        bloom.forward_reads > 0.0 && bloom.forward_reads < 10.0,
        "False positives must still read the source"
    );
}

#[test]
fn a_larger_bloom_filter_uses_ram_to_reduce_false_positives() {
    let mut classes = traffic();
    classes[0].keys.as_mut().unwrap().count = 1_000_000;
    classes[0].keys.as_mut().unwrap().missing_ratio = 1.0;
    let make = |bits| {
        CacheState::new(
            &part(
                "cache.redis",
                json!({"bloomFilter":true,"bloomBitsPerItem":bits}),
            ),
            &classes,
        )
        .unwrap()
    };
    let mut small = make(4);
    let mut large = make(16);
    assert_eq!(large.filter_memory_mb(), 4.0 * small.filter_memory_mb());
    assert_eq!(large.filter_memory_mb(), 2.0);
    let small_reads = small.tick(0.0, 0.1, &[1000.0], &[0.0]).unwrap()[0].forward_reads;
    let large_reads = large.tick(0.0, 0.1, &[1000.0], &[0.0]).unwrap()[0].forward_reads;
    assert!(small_reads > 100.0);
    assert!(large_reads < 1.0);
}

#[test]
fn shared_cache_eviction_resists_a_scan_only_with_frequency_admission() {
    let mut classes = traffic();
    classes[0].rate.base = 5000.0;
    classes[0].read_ratio = 1.0;
    classes[0].keys.as_mut().unwrap().zipf = 0.0;
    let mut scan = classes[0].clone();
    scan.id = "scan".into();
    scan.keys.as_mut().unwrap().count = 1_000_000;
    scan.rate.base = 0.0;
    classes.push(scan);
    let make = |policy| {
        CacheState::new(
            &part(
                "cache.redis",
                json!({"sizeGb":0.002,"ttlS":120,"eviction":policy}),
            ),
            &classes,
        )
        .unwrap()
    };
    let mut recent = make("lru");
    let mut frequent = make("lfu");
    for state in [&mut recent, &mut frequent] {
        state.tick(0.0, 0.1, &[5000.0, 0.0], &[0.0, 0.0]).unwrap();
    }
    let recent_hit = recent
        .tick(0.1, 0.1, &[5000.0, 50000.0], &[0.0, 0.0])
        .unwrap()[0]
        .hit_ratio;
    let frequent_hit = frequent
        .tick(0.1, 0.1, &[5000.0, 50000.0], &[0.0, 0.0])
        .unwrap()[0]
        .hit_ratio;
    assert!(recent_hit < 0.2);
    assert!(frequent_hit > 0.99);
}

#[test]
fn remote_writes_remain_stale_until_the_control_message_arrives() {
    let mut state = cache(json!({"ttlS":60,"invalidateOnWrite":true}));
    state.hot_key(0, 1.0).unwrap();
    state.tick(0.0, 0.1, &[100.0], &[0.0]).unwrap();
    state.observe_origin_writes(0, 1.0).unwrap();
    let stale = state.tick(0.1, 0.1, &[100.0], &[0.0]).unwrap()[0].clone();
    assert_eq!(stale.stale_reads, 10.0);
    state.invalidate_keys(0, 1.0).unwrap();
    let invalidated = state.tick(0.2, 0.1, &[100.0], &[0.0]).unwrap()[0].clone();
    assert_eq!(invalidated.hit_ratio, 0.0);
    assert_eq!(invalidated.stale_reads, 0.0);
    assert!(state.observe_origin_writes(0, -1.0).is_err());
    assert!(state.invalidate_keys(0, f64::INFINITY).is_err());
}

#[test]
fn write_through_does_not_refresh_unrelated_remote_changes() {
    let mut state = cache(json!({"ttlS":60,"writePolicy":"through"}));
    state.tick(0.0, 0.1, &[100.0], &[0.0]).unwrap();
    state.observe_origin_writes(0, 100.0).unwrap();
    let old = state.tick(0.1, 0.1, &[100.0], &[0.0]).unwrap()[0].clone();
    assert!(old.stale_reads > 0.0);
    assert_eq!(old.stale_age_ms, 0.0);
    let waiting = state.tick(0.2, 0.1, &[100.0], &[0.0]).unwrap()[0].clone();
    assert!(waiting.stale_reads > 0.0);
    assert!((waiting.stale_age_ms - 100.0).abs() < 1e-6);
    state.invalidate_keys(0, 100.0).unwrap();
    let fresh = state.tick(0.3, 0.1, &[100.0], &[0.0]).unwrap()[0].clone();
    assert!(fresh.stale_reads < 1e-9);
}

#[test]
fn a_shield_combines_fills_across_real_edge_locations() {
    let make = |shield| {
        CacheState::new(
            &part(
                "edge.cdn",
                json!({"ttlS":60,"edgeLocations":40,"coalescing":true,"originShield":shield}),
            ),
            &traffic(),
        )
        .unwrap()
    };
    let mut separate = make(false);
    let mut shield = make(true);
    for state in [&mut separate, &mut shield] {
        state.hot_key(0, 1.0).unwrap();
        state.expire(0).unwrap();
        state.set_origin(true, 0.2).unwrap();
    }
    let many = separate.tick(0.0, 0.1, &[10000.0], &[0.0]).unwrap()[0].clone();
    let one = shield.tick(0.0, 0.1, &[10000.0], &[0.0]).unwrap()[0].clone();
    assert_eq!(many.forward_reads, 400.0);
    assert_eq!(one.forward_reads, 10.0);
    assert_eq!(many.hit_ratio, 0.0);
    assert_eq!(one.hit_ratio, 0.0);
    assert!(one.wait_ms >= 200.0);
    assert_eq!(
        shield.tick(0.2, 0.1, &[10000.0], &[0.0]).unwrap()[0].hit_ratio,
        1.0
    );
}

#[test]
fn local_edge_coalescing_preserves_one_fill_per_location() {
    let make = |coalescing| {
        CacheState::new(
            &part(
                "edge.cdn",
                json!({"ttlS":60,"edgeLocations":40,"coalescing":coalescing,"originShield":false}),
            ),
            &traffic(),
        )
        .unwrap()
    };
    let mut plain = make(false);
    let mut local = make(true);
    for state in [&mut plain, &mut local] {
        state.hot_key(0, 1.0).unwrap();
        state.expire(0).unwrap();
        state.set_origin(true, 0.2).unwrap();
    }
    let plain = plain.tick(0.0, 0.1, &[10000.0], &[0.0]).unwrap()[0].clone();
    let local = local.tick(0.0, 0.1, &[10000.0], &[0.0]).unwrap()[0].clone();
    assert_eq!(plain.forward_reads, 10000.0);
    assert_eq!(local.forward_reads, 400.0);
    assert_eq!(local.waiting_reads, 9600.0);
    assert_eq!(local.hit_ratio, 0.0);
}

#[test]
fn bounded_logs_preserve_work_after_more_than_512_rate_changes() {
    let mut db = replica(json!({"replicas":3,"replicaLagS":1000,"writesPerVcpu":1000000}));
    let mut cache = cache(json!({"ttlS":60,"writePolicy":"back"}));
    cache.set_origin(false, 1000.0).unwrap();
    let mut total = 0.0;
    for tick in 0..1024 {
        let rate = if tick % 2 == 0 { 100.0 } else { 200.0 };
        total += rate * 0.1;
        db.tick(tick as f64 * 0.1, 0.1, &[0.0], &[rate]).unwrap();
        cache.tick(tick as f64 * 0.1, 0.1, &[0.0], &[rate]).unwrap();
    }
    db.fail_primary(102.4).unwrap();
    cache.fail();
    let db_loss = db.tick(102.4, 0.1, &[0.0], &[0.0]).unwrap()[0].lost_writes;
    let cache_loss = cache.tick(102.4, 0.1, &[0.0], &[0.0]).unwrap()[0].lost_writes;
    assert!((db_loss - total).abs() < 1e-6);
    assert!((cache_loss - total).abs() < 1e-6);
}

#[test]
fn bounded_logs_can_release_all_work_without_a_failure() {
    let mut db = replica(json!({"replicas":3,"replicaLagS":1000,"writesPerVcpu":1000000}));
    let mut cache = cache(json!({"ttlS":60,"writePolicy":"back"}));
    cache.set_origin(false, 1000.0).unwrap();
    let mut total = 0.0;
    for tick in 0..1024 {
        let rate = if tick % 2 == 0 { 100.0 } else { 200.0 };
        total += rate * 0.1;
        db.tick(tick as f64 * 0.1, 0.1, &[0.0], &[rate]).unwrap();
        cache.tick(tick as f64 * 0.1, 0.1, &[0.0], &[rate]).unwrap();
    }
    cache.set_origin(true, 1000.0).unwrap();
    let flushed = cache.tick(1200.0, 1.0, &[0.0], &[0.0]).unwrap()[0].clone();
    db.tick(1200.0, 1.0, &[0.0], &[0.0]).unwrap();
    assert!((flushed.forward_writes - total).abs() < 1e-6);
    assert!(flushed.pending_writes < 1e-6);
    assert!(db.progress(0).unwrap().pending_writes < 1e-6);
    db.fail_primary(1201.0).unwrap();
    assert_eq!(
        db.tick(1201.0, 1.0, &[0.0], &[0.0]).unwrap()[0].lost_writes,
        0.0
    );
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(32))]
    #[test]
    fn async_loss_matches_the_pending_write_window(rate in 1.0f64..1000.0, lag in 0.1f64..2.0) {
        let mut state=replica(json!({"replicas":3,"replication":"async","replicaLagS":lag,"writesPerVcpu":100000}));
        for tick in 0..100 {state.tick(tick as f64*0.1,0.1,&[0.0],&[rate]).unwrap();}
        state.fail_primary(10.0).unwrap();
        let loss=state.tick(10.0,0.1,&[0.0],&[0.0]).unwrap()[0].lost_writes;
        prop_assert!((loss-rate*lag).abs()<1e-6*rate.max(1.0));
    }
}
