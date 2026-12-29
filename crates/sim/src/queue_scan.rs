//! A local cache for the exact left folds during tail-only queue dispatch.
//! It is not retained across ticks and does not replace any physical record.
#[derive(Default)]
pub(crate) struct MassCache {
    at: f64,
    leased: f64,
    active: f64,
    valid: bool,
}
impl MassCache {
    pub fn get(&self, at: f64) -> Option<(f64, f64)> {
        (self.valid && self.at.to_bits() == at.to_bits()).then_some((self.leased, self.active))
    }
    pub fn set(&mut self, at: f64, leased: f64, active: f64) {
        self.valid = at.is_finite()
            && leased.is_finite()
            && active.is_finite()
            && at >= 0.0
            && leased >= 0.0
            && active >= 0.0;
        self.at = at;
        self.leased = leased;
        self.active = active;
    }
    pub fn invalidate(&mut self) {
        self.valid = false;
    }
    /// The caller supplies the exact stored hi-lo mass. Appending at the tail
    /// performs the same final addition as the original iterator left fold.
    pub fn append(&mut self, count: f64) {
        if !count.is_finite() || count < 0.0 {
            self.invalidate();
            return;
        }
        self.leased += count;
        self.active += count;
        self.valid &= self.leased.is_finite() && self.active.is_finite();
    }
}
