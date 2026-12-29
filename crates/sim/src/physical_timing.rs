//! Pure timing arithmetic. This module has no queue, clock, or input decoder.
use cogore_content::{Medium, Ps};

const PS_PER_SECOND: u128 = 1_000_000_000_000;
const PPM: u128 = 1_000_000;

#[derive(Clone, Copy, Debug, PartialEq, Eq, thiserror::Error)]
pub enum TimingError {
    #[error("The {0} value is outside its bounds.")]
    Range(&'static str),
    #[error("Timing arithmetic exceeds its integer bound.")]
    Overflow,
    #[error("Timing subtraction would be negative.")]
    Underflow,
    #[error("The physical constants are invalid.")]
    Constants,
    #[error("The message does not match this framing mode.")]
    Framing,
    #[error("The physical leg passes through Earth.")]
    Obstructed,
    #[error("Tower IDs must be distinct valid board IDs.")]
    TowerId,
}

pub type TimingResult<T> = Result<T, TimingError>;

macro_rules! quantity {
    ($name:ident, $min:expr, $max:expr, $label:literal) => {
        #[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
        pub struct $name(u64);
        impl $name {
            pub fn new(value: u64) -> TimingResult<Self> {
                if ($min..=$max).contains(&value) {
                    Ok(Self(value))
                } else {
                    Err(TimingError::Range($label))
                }
            }
            pub const fn get(self) -> u64 {
                self.0
            }
        }
    };
}
quantity!(LengthUm, 0, 1_000_000_000_000_000, "length");
quantity!(Ppm, 1_000_000, 4_000_000, "ppm factor");
quantity!(BitRate, 1, 1_000_000_000_000_000, "bit rate");
quantity!(ByteRate, 1, 1_000_000_000_000_000, "byte rate");

impl LengthUm {
    pub const ZERO: Self = Self(0);
}

fn mul(a: u128, b: u128) -> TimingResult<u128> {
    a.checked_mul(b).ok_or(TimingError::Overflow)
}
fn gcd(mut a: u128, mut b: u128) -> u128 {
    while b != 0 {
        (a, b) = (b, a % b);
    }
    a
}

/// An exact nonnegative duration. It is not a JSON or report type.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RatioPs {
    numerator: u128,
    denominator: u128,
}

impl RatioPs {
    pub fn new(numerator: u128, denominator: u128) -> TimingResult<Self> {
        if denominator == 0 {
            return Err(TimingError::Range("denominator"));
        }
        let divisor = gcd(numerator, denominator);
        Ok(Self {
            numerator: numerator / divisor,
            denominator: denominator / divisor,
        })
    }
    pub const fn integer(value: Ps) -> Self {
        Self {
            numerator: value.get() as u128,
            denominator: 1,
        }
    }
    pub const fn numerator(self) -> u128 {
        self.numerator
    }
    pub const fn denominator(self) -> u128 {
        self.denominator
    }
    pub fn ceil(self) -> TimingResult<Ps> {
        let whole = self.numerator / self.denominator;
        let value = whole
            .checked_add(u128::from(!self.numerator.is_multiple_of(self.denominator)))
            .ok_or(TimingError::Overflow)?;
        Ok(Ps::new(
            u64::try_from(value).map_err(|_| TimingError::Overflow)?,
        ))
    }
    pub fn checked_add(self, other: Self) -> TimingResult<Self> {
        let common = gcd(self.denominator, other.denominator);
        let a = mul(self.numerator, other.denominator / common)?;
        let b = mul(other.numerator, self.denominator / common)?;
        Self::new(
            a.checked_add(b).ok_or(TimingError::Overflow)?,
            mul(self.denominator, other.denominator / common)?,
        )
    }
    pub fn checked_sub(self, other: Self) -> TimingResult<Self> {
        let common = gcd(self.denominator, other.denominator);
        let a = mul(self.numerator, other.denominator / common)?;
        let b = mul(other.numerator, self.denominator / common)?;
        Self::new(
            a.checked_sub(b).ok_or(TimingError::Underflow)?,
            mul(self.denominator, other.denominator / common)?,
        )
    }
    pub fn checked_mul(self, count: u64) -> TimingResult<Self> {
        let common = gcd(u128::from(count), self.denominator);
        Self::new(
            mul(self.numerator, u128::from(count) / common)?,
            self.denominator / common,
        )
    }
    pub fn checked_cmp(self, other: Self) -> TimingResult<std::cmp::Ordering> {
        let common = gcd(self.denominator, other.denominator);
        Ok(mul(self.numerator, other.denominator / common)?
            .cmp(&mul(other.numerator, self.denominator / common)?))
    }
    pub fn checked_max(self, other: Self) -> TimingResult<Self> {
        Ok(if self.checked_cmp(other)?.is_lt() {
            other
        } else {
            self
        })
    }
}

/// Byte counts copied from the validated catalog. No default is supplied here.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct EthernetLayout {
    pub preamble_sfd_bytes: u8,
    pub inter_frame_gap_bytes: u8,
    pub mac_header_bytes: u8,
    pub fcs_bytes: u8,
    pub minimum_frame_bytes: u8,
    pub default_mtu_payload_bytes: u16,
}

/// A small trusted projection. A core build does not see catalog/profile codecs.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PhysicsScalars {
    light_speed_mps: u32,
    sphere_radius_m: u32,
    group_indices: [u32; 6],
    ethernet: EthernetLayout,
}
impl PhysicsScalars {
    /// For generated, trusted build data only. This does not accept a player catalog.
    /// The index order is Medium::ALL. All values are supplied; none are inferred.
    pub fn from_compiled(
        light_speed_mps: u32,
        sphere_radius_m: u32,
        group_indices: [u32; 6],
        ethernet: EthernetLayout,
    ) -> TimingResult<Self> {
        if light_speed_mps == 0
            || sphere_radius_m == 0
            || group_indices
                .iter()
                .any(|n| !(1_000_000..=4_000_000).contains(n))
            || ethernet.preamble_sfd_bytes == 0
            || ethernet.inter_frame_gap_bytes == 0
            || ethernet.mac_header_bytes == 0
            || ethernet.fcs_bytes == 0
            || u16::from(ethernet.minimum_frame_bytes)
                < u16::from(ethernet.mac_header_bytes) + u16::from(ethernet.fcs_bytes)
            || !(46..=9000).contains(&ethernet.default_mtu_payload_bytes)
        {
            return Err(TimingError::Constants);
        }
        Ok(Self {
            light_speed_mps,
            sphere_radius_m,
            group_indices,
            ethernet,
        })
    }
    #[cfg(feature = "labs")]
    pub fn from_catalog(catalog: &cogore_content::PhysicsCatalog) -> TimingResult<Self> {
        catalog.validate().map_err(|_| TimingError::Constants)?;
        let mut indices = [0; 6];
        for (slot, medium) in Medium::ALL.iter().enumerate() {
            indices[slot] = catalog
                .media
                .iter()
                .find(|row| row.medium == *medium)
                .ok_or(TimingError::Constants)?
                .group_index_ppm;
        }
        let e = &catalog.ethernet;
        Self::from_compiled(
            catalog.light_speed_mps,
            catalog.sphere_radius_m,
            indices,
            EthernetLayout {
                preamble_sfd_bytes: e.preamble_sfd_bytes,
                inter_frame_gap_bytes: e.inter_frame_gap_bytes,
                mac_header_bytes: e.mac_header_bytes,
                fcs_bytes: e.fcs_bytes,
                minimum_frame_bytes: e.minimum_frame_bytes,
                default_mtu_payload_bytes: e.default_mtu_payload_bytes,
            },
        )
    }
    pub const fn sphere_radius_m(self) -> u32 {
        self.sphere_radius_m
    }
    pub const fn light_speed_mps(self) -> u32 {
        self.light_speed_mps
    }
    pub const fn ethernet(self) -> EthernetLayout {
        self.ethernet
    }
    pub fn group_index_ppm(self, medium: Medium) -> u32 {
        let index = match medium {
            Medium::Dac => 0,
            Medium::Smf => 1,
            Medium::Mmf => 2,
            Medium::Hcf => 3,
            Medium::Air => 4,
            Medium::Vacuum => 5,
        };
        self.group_indices[index]
    }
    pub fn propagation(self, length: LengthUm, medium: Medium) -> TimingResult<Ps> {
        self.propagation_legs(&[length], medium)
    }
    /// One homogeneous action: round lengths per leg, then use one Ps ceiling.
    /// Separate wire actions call propagation separately at their own boundaries.
    pub fn propagation_legs(self, legs: &[LengthUm], medium: Medium) -> TimingResult<Ps> {
        let total = legs.iter().try_fold(0u128, |sum, leg| {
            sum.checked_add(u128::from(leg.get()))
                .ok_or(TimingError::Overflow)
        })?;
        RatioPs::new(
            mul(total, u128::from(self.group_index_ppm(medium)))?,
            u128::from(self.light_speed_mps),
        )?
        .ceil()
    }
    pub fn ethernet_payload(
        self,
        payload: u64,
        mtu: u16,
        allow_empty_response: bool,
    ) -> TimingResult<EthernetFrame> {
        if !(46..=9000).contains(&mtu)
            || payload > u64::from(mtu)
            || (payload == 0 && !allow_empty_response)
        {
            return Err(TimingError::Framing);
        }
        let frame = payload
            .checked_add(u64::from(self.ethernet.mac_header_bytes))
            .and_then(|n| n.checked_add(u64::from(self.ethernet.fcs_bytes)))
            .ok_or(TimingError::Overflow)?
            .max(u64::from(self.ethernet.minimum_frame_bytes));
        self.ethernet_frame(frame, mtu)
    }
    pub fn ethernet_frame(self, frame_bytes: u64, mtu: u16) -> TimingResult<EthernetFrame> {
        let maximum = u64::from(mtu)
            + u64::from(self.ethernet.mac_header_bytes)
            + u64::from(self.ethernet.fcs_bytes);
        if !(46..=9000).contains(&mtu)
            || frame_bytes < u64::from(self.ethernet.minimum_frame_bytes)
            || frame_bytes > maximum
        {
            return Err(TimingError::Framing);
        }
        Ok(EthernetFrame {
            frame_bytes,
            layout: self.ethernet,
        })
    }
}

/// Scale a compiled distance with exact half-up micrometer rounding.
pub fn surface_length(distance: LengthUm, factor: Ppm) -> TimingResult<LengthUm> {
    let scaled = mul(u128::from(distance.get()), u128::from(factor.get()))?;
    let rounded = scaled.checked_add(PPM / 2).ok_or(TimingError::Overflow)? / PPM;
    LengthUm::new(u64::try_from(rounded).map_err(|_| TimingError::Overflow)?)
}

pub fn bit_service(bits: u64, rate: BitRate) -> TimingResult<RatioPs> {
    RatioPs::new(
        mul(u128::from(bits), PS_PER_SECOND)?,
        u128::from(rate.get()),
    )
}
pub fn raw_service(bytes: u64, rate: BitRate) -> TimingResult<RatioPs> {
    if bytes == 0 {
        return Err(TimingError::Framing);
    }
    RatioPs::new(
        mul(mul(u128::from(bytes), 8)?, PS_PER_SECOND)?,
        u128::from(rate.get()),
    )
}
pub fn byte_service(bytes: u64, rate: ByteRate) -> TimingResult<RatioPs> {
    if bytes == 0 {
        return Err(TimingError::Framing);
    }
    RatioPs::new(
        mul(u128::from(bytes), PS_PER_SECOND)?,
        u128::from(rate.get()),
    )
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct EthernetFrame {
    frame_bytes: u64,
    layout: EthernetLayout,
}
impl EthernetFrame {
    pub const fn reservation_bytes(self) -> u64 {
        self.frame_bytes
    }
    pub fn tail_bytes(self) -> u64 {
        self.frame_bytes + u64::from(self.layout.preamble_sfd_bytes)
    }
    pub fn occupancy_bytes(self) -> u64 {
        self.tail_bytes() + u64::from(self.layout.inter_frame_gap_bytes)
    }
    pub fn service(self, rate: BitRate, header_read_bytes: u8) -> TimingResult<FrameService> {
        if !(14..=64).contains(&header_read_bytes)
            || u64::from(header_read_bytes) > self.frame_bytes
        {
            return Err(TimingError::Framing);
        }
        Ok(FrameService {
            header: raw_service(
                u64::from(self.layout.preamble_sfd_bytes) + u64::from(header_read_bytes),
                rate,
            )?,
            tail: raw_service(self.tail_bytes(), rate)?,
            occupancy: raw_service(self.occupancy_bytes(), rate)?,
        })
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct FrameService {
    pub header: RatioPs,
    pub tail: RatioPs,
    pub occupancy: RatioPs,
}

/// Relative service starts. The caller owns the queue and rounds event boundaries.
pub fn source_eligible(release: RatioPs, fixed: Ps) -> TimingResult<RatioPs> {
    release.checked_add(RatioPs::integer(fixed))
}
pub fn store_eligible(input_tail: RatioPs, fixed: Ps) -> TimingResult<RatioPs> {
    input_tail.checked_add(RatioPs::integer(fixed))
}
pub fn cut_through_eligible(
    input_header: RatioPs,
    input_tail: RatioPs,
    output_tail_duration: RatioPs,
    fixed: Ps,
) -> TimingResult<RatioPs> {
    let header = input_header.checked_add(RatioPs::integer(fixed))?;
    let tail = if input_tail.checked_cmp(output_tail_duration)?.is_lt() {
        RatioPs::integer(Ps::new(0))
    } else {
        input_tail.checked_sub(output_tail_duration)?
    };
    header.checked_max(tail)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TimingTerms {
    pub propagation_ps: Ps,
    pub serialization_ps: Ps,
    pub switching_ps: Ps,
    pub stack_ps: Ps,
    pub queue_ps: Ps,
    pub device_ps: Ps,
    pub compute_ps: Ps,
}
impl TimingTerms {
    pub const ZERO: Self = Self {
        propagation_ps: Ps::new(0),
        serialization_ps: Ps::new(0),
        switching_ps: Ps::new(0),
        stack_ps: Ps::new(0),
        queue_ps: Ps::new(0),
        device_ps: Ps::new(0),
        compute_ps: Ps::new(0),
    };
    pub fn total(self) -> TimingResult<Ps> {
        let sum = [
            self.propagation_ps,
            self.serialization_ps,
            self.switching_ps,
            self.stack_ps,
            self.queue_ps,
            self.device_ps,
            self.compute_ps,
        ]
        .iter()
        .try_fold(0u64, |sum, value| {
            sum.checked_add(value.get()).ok_or(TimingError::Overflow)
        })?;
        Ok(Ps::new(sum))
    }
}
