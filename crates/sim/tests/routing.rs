#[path = "../src/routing.rs"]
mod routing;
use routing::{ConnectionLoad, least_connections};
fn load(active: f64, seconds: f64) -> ConnectionLoad {
    ConnectionLoad {
        active,
        seconds,
        eligible: true,
    }
}
#[test]
fn equal_backends_split_the_offered_work() {
    let mut rates = [0.0; 3];
    least_connections(300.0, &[load(0.0, 0.01); 3], &mut rates);
    assert!(rates.iter().all(|rate| (*rate - 100.0).abs() < 1e-12));
    assert!((rates.iter().sum::<f64>() - 300.0).abs() < 1e-12);
}
#[test]
fn long_calls_hold_connections_and_reduce_the_new_rate() {
    let mut rates = [0.0; 2];
    least_connections(300.0, &[load(0.0, 0.001), load(0.0, 0.05)], &mut rates);
    assert!((rates[0] + rates[1] - 300.0).abs() < 1e-12);
    assert!((rates[0] / rates[1] - 50.0).abs() < 1e-10);
    assert!((rates[0] * 0.001 - rates[1] * 0.05).abs() < 1e-12);
}
#[test]
fn existing_queued_work_blocks_new_assignments_until_other_backends_catch_up() {
    let mut rates = [0.0; 2];
    least_connections(100.0, &[load(5.0, 0.01), load(0.0, 0.01)], &mut rates);
    assert_eq!(rates, [0.0, 100.0]);
    least_connections(1000.0, &[load(5.0, 0.01), load(0.0, 0.01)], &mut rates);
    assert!((5.0 + rates[0] * 0.01 - rates[1] * 0.01).abs() < 1e-10);
}
#[test]
fn health_gates_exclude_a_fast_failed_backend_without_losing_traffic() {
    let mut failed = load(0.0, 0.001);
    failed.eligible = false;
    let mut rates = [0.0; 2];
    least_connections(300.0, &[failed, load(0.0, 0.05)], &mut rates);
    assert_eq!(rates, [0.0, 300.0]);
    failed.eligible = true;
    least_connections(300.0, &[failed, load(0.0, 0.05)], &mut rates);
    assert!(rates[0] > rates[1] * 49.0);
    least_connections(0.0, &[failed, load(0.0, 0.05)], &mut rates);
    assert_eq!(rates, [0.0, 0.0]);
}
