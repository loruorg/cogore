use cogore_content::{Part, TrafficClass};
use cogore_sim::retention::RetentionState;

fn state(total: f64, raw: f64, after: f64, interval: f64, streams: u64) -> RetentionState {
    let part: Part = serde_json::from_value(serde_json::json!({
        "id":"series", "type":"db.timeseries",
        "props":{"downsampleAfterS":after,"downsampleIntervalS":interval}
    }))
    .unwrap();
    let traffic: Vec<TrafficClass> = serde_json::from_value(serde_json::json!([{
        "id":"points","from":"users","rate":{"base":1,"curve":"flat"},
        "reqBytes":16,"respBytes":16,"readRatio":0,
        "keys":{"count":streams,"zipf":0},
        "retention":{"totalSeconds":total,"rawSeconds":raw,"aggregateSeconds":raw.min(60.0)}
    }]))
    .unwrap();
    RetentionState::new(&part, &traffic).unwrap()
}

#[test]
fn a_year_has_exact_raw_and_aggregate_bytes_with_metadata() {
    let mut compact = state(365.0 * 86400.0, 7.0 * 86400.0, 7.0 * 86400.0, 60.0, 200_000);
    let mut raw = state(365.0 * 86400.0, 7.0 * 86400.0, 0.0, 60.0, 200_000);
    for day in 0..365 {
        let now = f64::from(day) * 86400.0;
        compact.set_conversion_budget(1e15, 1e18).unwrap();
        compact.tick(now, 86400.0, &[200_000.0]).unwrap();
        raw.tick(now, 86400.0, &[200_000.0]).unwrap();
    }
    let c = compact.effects()[0];
    assert!((c.raw_points - 200_000.0 * 7.0 * 86400.0).abs() < 1e-3);
    assert!((c.aggregate_points - 200_000.0 * 358.0 * 86400.0 / 60.0).abs() < 1e-4);
    assert!((c.stored_bytes / 1e9 - 7170.048).abs() < 1e-9);
    assert_eq!(c.boundary_error_bytes, 0.0);
    assert_eq!(raw.effects()[0].stored_bytes / 1e9, 201_830.4);
    assert_eq!(
        raw.effects()[0].retained_source_points,
        c.retained_source_points
    );
}

#[test]
fn short_piecewise_history_expires_old_points_and_keeps_exact_windows() {
    let mut s = state(100.0, 10.0, 10.0, 10.0, 4);
    assert!(s.valid());
    for tick in 0..200 {
        s.set_conversion_budget(1e15, 1e18).unwrap();
        s.tick(f64::from(tick), 1.0, &[if tick < 100 { 4.0 } else { 2.0 }])
            .unwrap();
    }
    let effect = s.effects()[0];
    assert!((effect.retained_source_points - 200.0).abs() < 1e-9);
    assert!((effect.raw_points - 20.0).abs() < 1e-9);
    assert!((effect.aggregate_points - 36.0).abs() < 1e-9);
    assert!((effect.stored_bytes - 1792.0).abs() < 1e-8);
    assert_eq!(effect.boundary_error_bytes, 0.0);
}

#[test]
fn early_and_coarse_aggregation_cannot_meet_the_fixed_rule() {
    assert!(!state(1000.0, 100.0, 99.0, 60.0, 4).valid());
    assert!(!state(1000.0, 100.0, 100.0, 61.0, 4).valid());
    let valid = state(1000.0, 100.0, 100.0, 60.0, 4);
    assert!(valid.valid());
    assert!(valid.violations().is_empty());
    // Disabling aggregation retains more detail, even if an unused control is coarse.
    assert!(state(1000.0, 100.0, 0.0, 600.0, 4).valid());
}

fn dense_bytes(rates: &[f64], total: f64, raw: f64, interval: f64, streams: f64) -> f64 {
    let now = rates.len() as f64;
    let overlap =
        |start: f64, end: f64, lower: f64, upper: f64| (end.min(upper) - start.max(lower)).max(0.0);
    rates
        .iter()
        .enumerate()
        .map(|(index, rate)| {
            let start = index as f64;
            let end = start + 1.0;
            32.0 * (rate * overlap(start, end, now - raw, now)
                + rate.min(streams / interval) * overlap(start, end, now - total, now - raw))
        })
        .sum()
}

#[test]
fn more_than_sixty_four_rate_changes_have_a_measured_boundary_error() {
    let mut s = state(150.0, 70.0, 70.0, 60.0, 4);
    let mut rates = vec![];
    let mut peak_error: f64 = 0.0;
    let mut peak_fraction: f64 = 0.0;
    let mut peak_bound: f64 = 0.0;
    for tick in 0..400 {
        let rate = if tick % 2 == 0 { 100.0 } else { 1.0 };
        rates.push(rate);
        s.set_conversion_budget(1e15, 1e18).unwrap();
        let actual = s.tick(f64::from(tick), 1.0, &[rate]).unwrap();
        let expected = dense_bytes(&rates, 150.0, 70.0, 60.0, 4.0);
        let error = (actual - expected).abs();
        let bound = s.effects()[0].boundary_error_bytes;
        assert!(error <= bound + 1e-7, "tick{tick}: {error} > {bound}");
        peak_error = peak_error.max(error);
        peak_bound = peak_bound.max(bound);
        peak_fraction = peak_fraction.max(error / expected.max(1.0));
    }
    assert!(peak_error > 0.0);
    assert!(peak_bound > 0.0);
    eprintln!(
        "retention boundary: peak error {peak_error:.6}B, relative {peak_fraction:.6}, reported bound {peak_bound:.6}B"
    );
}

#[test]
fn complete_spans_keep_exact_counts_after_many_rate_changes() {
    let mut s = state(10000.0, 10000.0, 0.0, 60.0, 4);
    let mut points = 0.0;
    for tick in 0..1000 {
        let rate = f64::from((tick * 37) % 1000);
        points += rate;
        s.tick(f64::from(tick), 1.0, &[rate]).unwrap();
    }
    let e = s.effects()[0];
    assert_eq!(e.input_points, points);
    assert_eq!(e.retained_source_points, points);
    assert_eq!(e.stored_bytes, points * 32.0);
    assert_eq!(e.boundary_error_bytes, 0.0);
}

proptest::proptest! {
    #![proptest_config(proptest::test_runner::Config::with_cases(32))]
    #[test]
    fn reported_edge_bound_contains_a_dense_oracle(
        rates in proptest::collection::vec(0_u16..1000,65..240),
    ) {
        let mut s=state(120.0,60.0,60.0,60.0,4);
        let mut dense=vec![];
        for (tick,rate) in rates.iter().enumerate() {
            dense.push(f64::from(*rate));
            s.set_conversion_budget(1e15,1e18).unwrap();
            let actual=s.tick(tick as f64,1.0,&[f64::from(*rate)]).unwrap();
            let expected=dense_bytes(&dense,120.0,60.0,60.0,4.0);
            proptest::prop_assert!((actual-expected).abs() <= s.effects()[0].boundary_error_bytes+1e-6);
        }
    }
}

#[test]
fn aggregation_waits_for_real_read_write_cpu_and_disk_work() {
    let mut s = state(100.0, 10.0, 10.0, 10.0, 1);
    for tick in 0..20 {
        s.tick(f64::from(tick), 1.0, &[10.0]).unwrap();
    }
    assert_eq!(s.effects()[0].stored_bytes, 6400.0);
    assert_eq!(s.effects()[0].pending_points, 100.0);
    s.set_conversion_budget(1e15, 1616.0).unwrap();
    s.tick(20.0, 1.0, &[0.0]).unwrap();
    let e = s.effects()[0];
    assert!((e.background_reads - 50.0).abs() < 1e-9);
    assert!((e.background_writes - 0.5).abs() < 1e-9);
    assert!((e.stored_bytes - 4816.0).abs() < 1e-8);
    assert!((e.pending_points - 60.0).abs() < 1e-8);
    // A previous tick's unused CPU does not pay for a later tick.
    s.tick(21.0, 1.0, &[0.0]).unwrap();
    assert_eq!(s.effects()[0].background_reads, 0.0);
    assert!((s.effects()[0].stored_bytes - 4816.0).abs() < 1e-8);
    let cpu = 25.0 / 30000.0 + 0.25 / 10000.0;
    s.set_conversion_budget(cpu, 1e15).unwrap();
    s.tick(22.0, 1.0, &[0.0]).unwrap();
    let e = s.effects()[0];
    assert!((e.background_reads - 25.0).abs() < 1e-9);
    assert!((e.background_writes - 0.25).abs() < 1e-9);
    assert!((e.stored_bytes - 4024.0).abs() < 1e-8);
}

#[test]
fn bounded_history_cannot_convert_data_without_a_work_budget() {
    let mut s = state(10000.0, 60.0, 60.0, 60.0, 4);
    let mut points = 0.0;
    for tick in 0..400 {
        let rate = f64::from((tick * 37) % 1000);
        points += rate;
        s.tick(f64::from(tick), 1.0, &[rate]).unwrap();
        assert_eq!(s.effects()[0].aggregate_points, 0.0);
        assert_eq!(s.effects()[0].stored_bytes, points * 32.0);
    }
    assert!(s.effects()[0].pending_points > 0.0);
}
