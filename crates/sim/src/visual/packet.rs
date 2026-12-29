//! Versioned display bytes. See docs/visual-stream.md for offsets and units.
use crate::{FrameSnapshot, SimError, VisualStream};

pub const MAGIC: u32 = 0x3147_5643;
pub const VERSION: u16 = 2;
pub const HEADER_BYTES: usize = 64;
pub const DIRECTORY_BYTES: usize = 16;
pub const SECTION_COUNT: usize = 9;
pub const PULSE_BYTES: usize = 16;
pub const MAX_PULSES: usize = 4096;
pub const MAX_DENSITIES: usize = 16_384;
pub const MAX_PACKET_BYTES: usize = 1024 * 1024;
pub const STRIDES: [usize; SECTION_COUNT] = [8, 8, 40, 16, 8, 12, 16, 16, 16];

#[derive(Clone, Copy, Debug, Default)]
pub struct PacketMeta {
    pub epoch: u32,
    pub sequence: u32,
    pub layout_revision: u32,
    pub first_tick: u32,
    pub simulation_time: f64,
    pub complete: bool,
    pub overflow: bool,
}

/// Allocate once at live-run start. Writing a frame does not allocate.
pub struct PacketWriter {
    bytes: Vec<u8>,
    len: usize,
}
impl Default for PacketWriter {
    fn default() -> Self {
        Self::new()
    }
}
impl PacketWriter {
    pub fn new() -> Self {
        Self {
            bytes: vec![0; MAX_PACKET_BYTES],
            len: 0,
        }
    }
    pub fn bytes(&self) -> &[u8] {
        &self.bytes[..self.len]
    }
    pub fn write(
        &mut self,
        meta: PacketMeta,
        frame: &FrameSnapshot,
        visual: &VisualStream,
    ) -> Result<&[u8], SimError> {
        if !meta.simulation_time.is_finite()
            || visual.pulses.len() > MAX_PULSES
            || visual.densities.len() > MAX_DENSITIES
        {
            return Err(SimError::Invalid("Visual frame exceeds its bound".into()));
        }
        let timing_count = visual
            .pulses
            .iter()
            .map(|p| usize::from(p.relaunch_at.is_some()) + usize::from(p.replica_lag_ms.is_some()))
            .sum();
        let counts = [
            frame.parts.len(),
            frame.connections.len(),
            frame.classes.len(),
            frame.targets.len(),
            9,
            frame.classes.len(),
            visual.pulses.len(),
            timing_count,
            visual.densities.len(),
        ];
        let mut offsets = [0; SECTION_COUNT];
        let mut end = HEADER_BYTES + DIRECTORY_BYTES * SECTION_COUNT;
        for section in 0..SECTION_COUNT {
            end = (end + 7) & !7;
            offsets[section] = end;
            end = counts[section]
                .checked_mul(STRIDES[section])
                .and_then(|n| end.checked_add(n))
                .filter(|n| *n <= MAX_PACKET_BYTES)
                .ok_or_else(|| SimError::Invalid("Visual packet is too large".into()))?;
        }
        self.len = end;
        self.bytes[..end].fill(0);
        // A nearby f64 origin retains short visual intervals in long runs.
        let origin = meta.simulation_time;
        self.u32(0, MAGIC);
        self.u16(4, VERSION);
        self.u16(6, HEADER_BYTES as u16);
        self.u32(8, end as u32);
        self.u32(12, meta.epoch);
        self.u32(16, meta.sequence);
        self.u32(20, meta.layout_revision);
        self.u32(24, meta.first_tick);
        self.u32(28, frame.tick);
        self.f64(32, origin);
        self.f64(40, meta.simulation_time);
        self.f64(48, frame.cost_usd_month);
        self.u32(
            56,
            u32::from(meta.complete) | (u32::from(meta.overflow) << 1),
        );
        self.u16(60, SECTION_COUNT as u16);
        for section in 0..SECTION_COUNT {
            let d = HEADER_BYTES + section * DIRECTORY_BYTES;
            self.u16(d, section as u16 + 1);
            self.u16(d + 2, STRIDES[section] as u16);
            self.u32(d + 4, counts[section] as u32);
            self.u32(d + 8, offsets[section] as u32);
            self.u32(d + 12, (counts[section] * STRIDES[section]) as u32);
        }
        for (i, part) in frame.parts.iter().enumerate() {
            let at = offsets[0] + i * 8;
            self.bytes[at..at + 4].copy_from_slice(&[part.cpu, part.ram, part.disk, part.err]);
            self.u16(at + 4, part.queue);
            self.bytes[at + 6] = part.state as u8;
        }
        for (i, link) in frame.connections.iter().enumerate() {
            let at = offsets[1] + i * 8;
            self.bytes[at] = link.util;
            self.bytes[at + 1] = u8::from(link.cut);
            self.u16(at + 2, link.latency_log2);
            self.u16(at + 4, link.queue);
        }
        for (i, class) in frame.classes.iter().enumerate() {
            for (j, value) in [
                class.rate,
                class.served_rate,
                class.error_rate,
                class.p50_ms,
                class.p99_ms,
            ]
            .into_iter()
            .enumerate()
            {
                self.f64(offsets[2] + i * 40 + j * 8, value);
            }
        }
        for (i, target) in frame.targets.iter().enumerate() {
            let at = offsets[3] + i * 16;
            self.f64(at, target.measured);
            self.u32(at + 8, target.first_failed_tick.unwrap_or(u32::MAX));
            self.bytes[at + 12] = u8::from(target.pass);
        }
        let c = &frame.correctness;
        for (i, value) in [
            c.lost_writes,
            c.stale_reads,
            c.read_your_writes_violations,
            c.duplicates,
            c.double_spends,
            c.double_bookings,
            c.out_of_order,
            c.late_events_dropped,
            c.split_brain_writes,
        ]
        .into_iter()
        .enumerate()
        {
            self.f64(offsets[4] + i * 8, value);
        }
        let mut pulse = 0;
        let mut timing = 0;
        for class in 0..frame.classes.len() {
            let group = offsets[5] + class * 12;
            self.u32(group, class as u32);
            self.u32(group + 4, pulse as u32);
            let first = pulse;
            for p in visual
                .pulses
                .iter()
                .filter(|p| usize::from(p.class) == class)
            {
                if usize::from(p.connection) >= frame.connections.len()
                    || p.flags & !7 != 0
                    || !p.t0.is_finite()
                    || !p.speed.is_finite()
                    || p.speed <= 0.0
                {
                    return Err(SimError::Invalid("Invalid visual pulse".into()));
                }
                let at = offsets[6] + pulse * PULSE_BYTES;
                self.u16(at, p.connection);
                self.bytes[at + 2] = p.kind as u8;
                self.bytes[at + 3] = p.outcome as u8;
                self.f32(at + 4, p.t0 - origin)?;
                self.f32(at + 8, p.speed)?;
                self.bytes[at + 12..at + 16].copy_from_slice(&[
                    p.turn,
                    p.size,
                    p.dir as u8,
                    p.flags,
                ]);
                for (kind, value) in [
                    (0, p.relaunch_at.map(|t| t - origin)),
                    (1, p.replica_lag_ms),
                ] {
                    if let Some(value) = value {
                        if !value.is_finite() || (kind == 1 && value < 0.0) {
                            return Err(SimError::Invalid("Invalid visual timing".into()));
                        }
                        let at = offsets[7] + timing * 16;
                        self.u32(at, pulse as u32);
                        self.u32(at + 4, kind);
                        self.f64(at + 8, value);
                        timing += 1;
                    }
                }
                pulse += 1;
            }
            self.u32(group + 8, (pulse - first) as u32);
        }
        if pulse != visual.pulses.len() {
            return Err(SimError::Invalid("Invalid pulse class".into()));
        }
        for (i, d) in visual.densities.iter().enumerate() {
            if usize::from(d.connection) >= frame.connections.len()
                || usize::from(d.class) >= frame.classes.len()
                || d.flags & !7 != 0
                || d.rate < 0.0
            {
                return Err(SimError::Invalid("Invalid visual density".into()));
            }
            let at = offsets[8] + i * 16;
            self.u16(at, d.connection);
            self.bytes[at + 2] = d.kind as u8;
            self.bytes[at + 3] = d.outcome as u8;
            self.u32(at + 4, u32::from(d.class));
            self.f32(at + 8, d.rate)?;
            self.bytes[at + 12..at + 15].copy_from_slice(&[d.density, d.dir as u8, d.flags]);
        }
        Ok(self.bytes())
    }
    fn u16(&mut self, at: usize, value: u16) {
        self.bytes[at..at + 2].copy_from_slice(&value.to_le_bytes());
    }
    fn u32(&mut self, at: usize, value: u32) {
        self.bytes[at..at + 4].copy_from_slice(&value.to_le_bytes());
    }
    fn f64(&mut self, at: usize, value: f64) {
        self.bytes[at..at + 8].copy_from_slice(&value.to_le_bytes());
    }
    fn f32(&mut self, at: usize, value: f64) -> Result<(), SimError> {
        let visual = value as f32;
        if !visual.is_finite() {
            return Err(SimError::Invalid("Visual number is too large".into()));
        }
        self.bytes[at..at + 4].copy_from_slice(&visual.to_le_bytes());
        Ok(())
    }
}
