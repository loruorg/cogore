use rand_core::{Rng, SeedableRng};
use rand_xoshiro::Xoshiro256PlusPlus;

#[cfg(feature = "replay-state")]
#[path = "replay_state/rng.rs"]
mod replay_state;

#[derive(Clone, Debug)]
pub struct Stream(Xoshiro256PlusPlus);

impl Stream {
    pub fn new(seed: u64, id: &str, purpose: &str) -> Self {
        let mut hash = blake3::Hasher::new();
        hash.update(&seed.to_le_bytes());
        hash.update(&(id.len() as u64).to_le_bytes());
        hash.update(id.as_bytes());
        hash.update(purpose.as_bytes());
        let digest = hash.finalize();
        let derived = u64::from_le_bytes(digest.as_bytes()[..8].try_into().expect("seed bytes"));
        // rand_xoshiro uses SplitMix64 for seed_from_u64.
        Self(Xoshiro256PlusPlus::seed_from_u64(derived))
    }

    pub fn uniform(&mut self) -> f64 {
        // The open interval prevents ln(0), including on wasm32.
        ((self.0.next_u64() >> 12) as f64 + 0.5) / 4_503_599_627_370_496.0
    }

    pub fn exponential(&mut self, mean: f64) -> f64 {
        -libm::log(self.uniform()) * mean
    }

    pub fn lognormal(&mut self, median: f64, sigma: f64) -> f64 {
        if sigma <= 0.0 {
            return median;
        }
        let z = libm::sqrt(-2.0 * libm::log(self.uniform()))
            * libm::cos(core::f64::consts::TAU * self.uniform());
        median * libm::exp(sigma * z)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn streams_do_not_change_when_another_part_is_added() {
        let mut first = Stream::new(9, "database", "latency");
        let mut unrelated = Stream::new(9, "aaa", "latency");
        for _ in 0..100 {
            unrelated.uniform();
        }
        let mut second = Stream::new(9, "database", "latency");
        for _ in 0..100 {
            assert_eq!(first.uniform().to_bits(), second.uniform().to_bits());
        }
    }
}
