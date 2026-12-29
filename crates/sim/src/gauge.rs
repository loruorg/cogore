//! Display latency only. Decoded values must not enter physical calculations.
use crate::SimError;

/// Encode finite, nonnegative nanoseconds in the C-12 log word.
pub fn encode_latency_ns(ns: f64) -> Result<u16, SimError> {
    if !ns.is_finite() || ns < 0.0 {
        return Err(SimError::Invalid("Invalid display latency".into()));
    }
    Ok(libm::floor(256.0 * libm::log2(1.0 + ns) + 0.5).clamp(0.0, u16::MAX as f64) as u16)
}

fn scaled(value: f64, ns_per_unit: f64) -> Result<u16, SimError> {
    if !value.is_finite() || value < 0.0 {
        return Err(SimError::Invalid("Invalid display latency".into()));
    }
    // A finite source can exceed the display range before unit conversion.
    // Saturate that value without creating an infinite intermediate.
    if value > f64::MAX / ns_per_unit {
        return Ok(u16::MAX);
    }
    encode_latency_ns(value * ns_per_unit)
}

pub fn encode_latency_ms(ms: f64) -> Result<u16, SimError> {
    scaled(ms, 1e6)
}

pub fn encode_latency_seconds(seconds: f64) -> Result<u16, SimError> {
    scaled(seconds, 1e9)
}

/// Decode a display word to approximate nanoseconds.
pub fn decode_latency_ns(word: u16) -> f64 {
    libm::exp2(f64::from(word) / 256.0) - 1.0
}
