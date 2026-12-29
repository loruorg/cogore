//! Measured attempts/s. Pulse samples never enter this accumulator.
use cogore_sim_core::StreamDensity;

#[derive(Default)]
pub(crate) struct DensityWindow {
    pub densities: Vec<StreamDensity>,
    pub first_tick: u32,
    pub simulation_time: f64,
    state: usize,
    seconds: f64,
    pub valid: bool,
}

impl DensityWindow {
    pub fn reset(&mut self) {
        self.densities.clear();
        self.seconds = 0.0;
        self.valid = false;
        self.first_tick = 0;
        self.simulation_time = 0.0;
    }

    /// A checkpoint starts a new window. Stable keys are in native link/class order.
    pub fn add(&mut self, values: &[StreamDensity], tick: u32, state: usize, dt: f64) -> bool {
        let changed = self.valid && self.state != state;
        if !self.valid || changed {
            self.densities.clear();
            self.seconds = 0.0;
            self.first_tick = tick;
            self.state = state;
            self.valid = true;
            self.densities.extend_from_slice(values);
            for density in &mut self.densities {
                density.rate *= dt;
            }
        } else {
            assert_eq!(
                self.densities.len(),
                values.len(),
                "Stable board density keys"
            );
            for (total, value) in self.densities.iter_mut().zip(values) {
                debug_assert_eq!(
                    (total.connection, total.class, total.kind),
                    (value.connection, value.class, value.kind)
                );
                total.rate += value.rate * dt;
                total.tick = value.tick;
                total.outcome = value.outcome;
                total.density = value.density;
            }
        }
        self.seconds += dt;
        self.simulation_time = (tick + 1) as f64 * dt;
        changed
    }

    /// Keep the exact running sums while a batch crosses a stored keyframe.
    /// Divide only the display copy, so continuation has no float round trip.
    pub fn write_means(&self, output: &mut Vec<StreamDensity>) {
        output.clone_from(&self.densities);
        if self.seconds > 0.0 {
            for density in output {
                density.rate /= self.seconds;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use cogore_sim_core::{PulseDirection, PulseKind, PulseOutcome};

    fn value(tick: u32, rate: f64) -> StreamDensity {
        StreamDensity {
            tick,
            connection: 0,
            class: 0,
            density: 0,
            outcome: PulseOutcome::Ok,
            kind: PulseKind::Read,
            dir: PulseDirection::Request,
            rate,
            flags: 0,
        }
    }
    #[test]
    fn weighted_means_include_idle_windows_and_keep_final_status() {
        let mut window = DensityWindow::default();
        window.add(&[value(0, 100.0)], 0, 0, 0.1);
        window.add(&[value(1, 200.0)], 1, 0, 0.3);
        let mut idle = value(2, 0.0);
        idle.outcome = PulseOutcome::Dropped;
        window.add(&[idle], 2, 0, 0.6);
        let mut means = Vec::new();
        window.write_means(&mut means);
        assert!((means[0].rate - 70.0).abs() < 1e-12);
        assert_eq!(window.densities[0].outcome, PulseOutcome::Dropped);
        assert_eq!(window.first_tick, 0);
    }
    #[test]
    fn checkpoint_replaces_old_protocol_keys_and_window() {
        let mut window = DensityWindow::default();
        window.add(&[value(0, 500.0)], 0, 0, 0.1);
        let mut next = value(1, 0.0);
        next.connection = 37; // Stable union layout, not the current-board index.
        next.kind = PulseKind::Event;
        assert!(window.add(&[next], 1, 1, 0.1));
        let mut means = Vec::new();
        window.write_means(&mut means);
        assert_eq!(window.densities.len(), 1);
        assert_eq!(window.densities[0].rate, 0.0);
        assert_eq!(window.densities[0].connection, 37);
        assert_eq!(window.first_tick, 1);
        assert_eq!(window.simulation_time, 0.2);
    }
}
