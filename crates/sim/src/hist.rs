#[cfg(feature = "replay-state")]
#[path = "replay_state/hist.rs"]
mod replay_state;

/// Fixed memory. Each power of two has 64 buckets, with less than 1.6 percent error.
#[derive(Debug, Clone)]
pub struct Histogram {
    bins: Vec<f64>,
    count: f64,
    first: usize,
    last: usize,
}

impl Default for Histogram {
    fn default() -> Self {
        Self {
            bins: vec![0.0; 4096],
            count: 0.0,
            first: 4096,
            last: 0,
        }
    }
}

impl Histogram {
    pub fn clear(&mut self) {
        if self.count > 0.0 {
            self.bins[self.first..=self.last].fill(0.0);
        }
        self.count = 0.0;
        self.first = 4096;
        self.last = 0;
    }
    pub fn record(&mut self, value: f64) {
        self.record_weighted(value, 1.0);
    }
    pub fn record_weighted(&mut self, value: f64, weight: f64) {
        if weight <= 0.0 || !weight.is_finite() {
            return;
        }
        let bits = value.max(0.000_001).to_bits();
        let exponent = ((bits >> 52) & 0x7ff) as i32 - 1023;
        let mantissa = ((bits >> 46) & 63) as i32;
        let index = ((exponent + 20) * 64 + mantissa).clamp(0, 4095) as usize;
        self.bins[index] += weight;
        self.count += weight;
        self.first = self.first.min(index);
        self.last = self.last.max(index);
    }
    pub fn percentile(&self, fraction: f64) -> f64 {
        if self.count <= 0.0 {
            return 0.0;
        }
        let rank = self.count * fraction.clamp(0.0, 1.0);
        let mut total = 0.0;
        for index in self.first..=self.last {
            total += self.bins[index];
            if total >= rank {
                let exponent = index as i32 / 64 - 20 + 1023;
                let next = (index % 64 + 1) as u64;
                return f64::from_bits(((exponent as u64) << 52) + (next << 46));
            }
        }
        0.0
    }
}
