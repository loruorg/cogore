//! Bounded fluid routing. Mean service time is connection occupancy, not CPU capacity.
#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct ConnectionLoad {
    /// Connections already held by queued work or work from another input.
    pub active: f64,
    /// Mean time for one new call to hold this connection.
    pub seconds: f64,
    /// Health checks and geography decide eligibility before this law runs.
    pub eligible: bool,
}

/// Equalize the held connection count after the incoming fluid rate is routed.
/// A backend receiving rate r adds r * mean_seconds active calls (Little's law).
/// Existing queued calls stay in active. No request count is created or removed.
pub(crate) fn least_connections(rate: f64, loads: &[ConnectionLoad], out: &mut [f64]) {
    debug_assert_eq!(loads.len(), out.len());
    out.fill(0.0);
    if rate <= 0.0 {
        return;
    }
    let mut low = f64::MAX;
    let mut high: f64 = 0.0;
    for load in loads.iter().filter(|load| load.eligible) {
        low = low.min(load.active);
        high = high.max(load.active + rate * load.seconds.max(1e-9));
    }
    if low == f64::MAX {
        return;
    }
    // The upper bound can put the full offered rate on each eligible backend.
    // Forty-eight steps keep the rate error below 4e-15 of this finite interval.
    for _ in 0..48 {
        let level = low + (high - low) * 0.5;
        let assigned: f64 = loads
            .iter()
            .filter(|load| load.eligible)
            .map(|load| (level - load.active).max(0.0) / load.seconds.max(1e-9))
            .sum();
        if assigned < rate {
            low = level;
        } else {
            high = level;
        }
    }
    let mut assigned = 0.0;
    for (load, target) in loads.iter().zip(out.iter_mut()) {
        if load.eligible {
            *target = (high - load.active).max(0.0) / load.seconds.max(1e-9);
            assigned += *target;
        }
    }
    if assigned > 0.0 {
        for target in out {
            *target *= rate / assigned;
        }
    }
}
