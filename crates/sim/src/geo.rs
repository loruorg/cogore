//! Static spherical geometry with pinned libm operations and integer leg output.
use crate::physical_timing::{
    LengthUm, PhysicsScalars, Ppm, TimingError, TimingResult, TimingTerms,
};
use cogore_content::{Medium, Ps};

const MICRODEGREES: f64 = 1_000_000.0;
const UM_PER_METER: f64 = 1_000_000.0;
const MAX_LEGS: usize = 127;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Position {
    latitude_microdegrees: i32,
    longitude_microdegrees: i32,
    altitude_mm: u64,
}
impl Position {
    pub fn new(
        latitude_microdegrees: i32,
        longitude_microdegrees: i32,
        altitude_mm: u64,
    ) -> TimingResult<Self> {
        if !(-90_000_000..=90_000_000).contains(&latitude_microdegrees)
            || !(-180_000_000..=180_000_000).contains(&longitude_microdegrees)
            || altitude_mm > 1_000_000_000_000
        {
            return Err(TimingError::Range("position"));
        }
        Ok(Self {
            latitude_microdegrees,
            longitude_microdegrees: if longitude_microdegrees == 180_000_000 {
                -180_000_000
            } else {
                longitude_microdegrees
            },
            altitude_mm,
        })
    }
    /// Apply C-11 canonicalization first, including its negative-half rule.
    /// This returns compiled coordinates; it does not replace source hash bytes.
    pub fn from_board_coordinates(
        latitude: f64,
        longitude: f64,
        altitude_mm: u64,
    ) -> TimingResult<Self> {
        if !latitude.is_finite()
            || !longitude.is_finite()
            || !(-90.0..=90.0).contains(&latitude)
            || !(-180.0..=180.0).contains(&longitude)
        {
            return Err(TimingError::Range("coordinates"));
        }
        let lat = cogore_content::canonical_float(latitude)
            .map_err(|_| TimingError::Range("latitude"))?;
        let lon = cogore_content::canonical_float(longitude)
            .map_err(|_| TimingError::Range("longitude"))?;
        Self::new(
            libm::floor(lat * MICRODEGREES + 0.5) as i32,
            libm::floor(lon * MICRODEGREES + 0.5) as i32,
            altitude_mm,
        )
    }
    pub const fn latitude_microdegrees(self) -> i32 {
        self.latitude_microdegrees
    }
    pub const fn longitude_microdegrees(self) -> i32 {
        self.longitude_microdegrees
    }
    pub const fn altitude_mm(self) -> u64 {
        self.altitude_mm
    }
}

fn radians(microdegrees: i32) -> f64 {
    (f64::from(microdegrees) / MICRODEGREES) * (std::f64::consts::PI / 180.0)
}
fn central_angle(a: Position, b: Position) -> f64 {
    // All longitudes at one pole name the same physical point.
    if a.latitude_microdegrees == b.latitude_microdegrees
        && (a.longitude_microdegrees == b.longitude_microdegrees
            || a.latitude_microdegrees.unsigned_abs() == 90_000_000)
    {
        return 0.0;
    }
    let lat_a = radians(a.latitude_microdegrees);
    let lat_b = radians(b.latitude_microdegrees);
    let dlat = (lat_b - lat_a) / 2.0;
    let dlon = (radians(b.longitude_microdegrees) - radians(a.longitude_microdegrees)) / 2.0;
    let s_lat = libm::sin(dlat);
    let s_lon = libm::sin(dlon);
    let h =
        (s_lat * s_lat + (libm::cos(lat_a) * libm::cos(lat_b)) * (s_lon * s_lon)).clamp(0.0, 1.0);
    // Valid coordinates bound h mathematically. Clamp only libm roundoff.
    // Near the antipode, evaluate 1-h directly to retain its small value.
    if h > 0.5 {
        let sum_lat = libm::sin((lat_a + lat_b) / 2.0);
        let cos_lon = libm::cos(dlon);
        let complement = (sum_lat * sum_lat
            + (libm::cos(lat_a) * libm::cos(lat_b)) * (cos_lon * cos_lon))
            .clamp(0.0, 1.0);
        std::f64::consts::PI
            - 2.0 * libm::atan2(libm::sqrt(complement), libm::sqrt(1.0 - complement))
    } else {
        2.0 * libm::atan2(libm::sqrt(h), libm::sqrt(1.0 - h))
    }
}
fn round_length(meters: f64) -> TimingResult<LengthUm> {
    if !meters.is_finite() || !(0.0..=1_000_000_000.0).contains(&meters) {
        return Err(TimingError::Range("compiled leg"));
    }
    LengthUm::new(libm::floor(meters * UM_PER_METER + 0.5) as u64)
}

pub fn great_circle(physics: PhysicsScalars, a: Position, b: Position) -> TimingResult<LengthUm> {
    round_length(f64::from(physics.sphere_radius_m()) * central_angle(a, b))
}

/// A range/elevation model with a sea-level ground station, not a satellite position.
pub fn slant(
    physics: PhysicsScalars,
    ground: Position,
    altitude_mm: u64,
    elevation_microdegrees: u32,
) -> TimingResult<LengthUm> {
    if ground.altitude_mm != 0
        || altitude_mm == 0
        || altitude_mm > 1_000_000_000_000
        || !(1..=90_000_000).contains(&elevation_microdegrees)
    {
        return Err(TimingError::Range("slant geometry"));
    }
    let radius = f64::from(physics.sphere_radius_m());
    let height = altitude_mm as f64 / 1000.0;
    let elevation =
        (f64::from(elevation_microdegrees) / MICRODEGREES) * (std::f64::consts::PI / 180.0);
    let shell = radius + height;
    let cross = radius * libm::cos(elevation);
    round_length(libm::sqrt(shell * shell - cross * cross) - radius * libm::sin(elevation))
}

fn horizon(radius: f64, altitude_mm: u64) -> f64 {
    let h = altitude_mm as f64 / 1000.0;
    libm::atan2(libm::sqrt(h * (2.0 * radius + h)), radius)
}
fn cartesian(radius: f64, position: Position) -> [f64; 3] {
    let r = radius + position.altitude_mm as f64 / 1000.0;
    let lat = radians(position.latitude_microdegrees);
    let lon = radians(position.longitude_microdegrees);
    // Exact poles prevent an arbitrary longitude from adding a false offset.
    if position.latitude_microdegrees == 90_000_000 {
        return [0.0, 0.0, r];
    }
    if position.latitude_microdegrees == -90_000_000 {
        return [0.0, 0.0, -r];
    }
    let xy = r * libm::cos(lat);
    [xy * libm::cos(lon), xy * libm::sin(lon), r * libm::sin(lat)]
}

pub fn chord(physics: PhysicsScalars, a: Position, b: Position) -> TimingResult<LengthUm> {
    let radius = f64::from(physics.sphere_radius_m());
    // For two exterior points, this is the exact spherical line-of-sight law.
    // Use no clearance epsilon and no invented satellite motion.
    if central_angle(a, b) > horizon(radius, a.altitude_mm) + horizon(radius, b.altitude_mm) {
        return Err(TimingError::Obstructed);
    }
    let first = cartesian(radius, a);
    let second = cartesian(radius, b);
    let x = second[0] - first[0];
    let y = second[1] - first[1];
    let z = second[2] - first[2];
    round_length(libm::sqrt((x * x + y * y) + z * z))
}

/// Fixed bounded leg storage. Every entry has already had its one um rounding.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ChainGeometry {
    legs: [LengthUm; MAX_LEGS],
    len: usize,
    medium: Medium,
    forwarding_ps: Ps,
}
impl ChainGeometry {
    fn empty(medium: Medium, forwarding_ps: Ps) -> Self {
        Self {
            legs: [LengthUm::ZERO; MAX_LEGS],
            len: 0,
            medium,
            forwarding_ps,
        }
    }
    fn push(&mut self, length: LengthUm) -> TimingResult<()> {
        let slot = self
            .legs
            .get_mut(self.len)
            .ok_or(TimingError::Range("chain legs"))?;
        *slot = length;
        self.len += 1;
        Ok(())
    }
    pub fn legs(&self) -> &[LengthUm] {
        &self.legs[..self.len]
    }
    pub const fn medium(&self) -> Medium {
        self.medium
    }
    pub const fn forwarding_ps(&self) -> Ps {
        self.forwarding_ps
    }
    pub fn timing(&self, physics: PhysicsScalars) -> TimingResult<TimingTerms> {
        let terms = TimingTerms {
            propagation_ps: physics.propagation_legs(self.legs(), self.medium)?,
            switching_ps: self.forwarding_ps,
            ..TimingTerms::ZERO
        };
        terms.total()?;
        Ok(terms)
    }
}

/// Two overhead ground legs and k equal angular chords. Forward count is k+1.
pub fn satellite_chain(
    physics: PhysicsScalars,
    distance: LengthUm,
    altitude_mm: u64,
    links: u8,
    zigzag: Ppm,
    forward_per_satellite: Ps,
) -> TimingResult<ChainGeometry> {
    if altitude_mm == 0 || altitude_mm > 1_000_000_000_000 || !(1..=64).contains(&links) {
        return Err(TimingError::Range("satellite chain"));
    }
    let radius = f64::from(physics.sphere_radius_m());
    let maximum = round_length(std::f64::consts::PI * radius)?;
    if distance > maximum {
        return Err(TimingError::Range("central angle"));
    }
    // The terminal um bin represents the antipode. This is a quantization
    // boundary, not an Earth-clearance allowance.
    let angle = if distance == maximum {
        std::f64::consts::PI
    } else {
        (distance.get() as f64 / UM_PER_METER) / radius
    };
    let per_link = ((angle * zigzag.get() as f64) / 1_000_000.0) / f64::from(links);
    if per_link > std::f64::consts::PI || per_link > 2.0 * horizon(radius, altitude_mm) {
        return Err(TimingError::Obstructed);
    }
    let height = altitude_mm as f64 / 1000.0;
    let space = round_length((2.0 * (radius + height)) * libm::sin(per_link / 2.0))?;
    let ground = LengthUm::new(altitude_mm.checked_mul(1000).ok_or(TimingError::Overflow)?)?;
    let forwarding = forward_per_satellite
        .get()
        .checked_mul(u64::from(links) + 1)
        .ok_or(TimingError::Overflow)?;
    let mut result = ChainGeometry::empty(Medium::Vacuum, Ps::new(forwarding));
    result.push(ground)?;
    for _ in 0..links {
        result.push(space)?;
    }
    result.push(ground)?;
    Ok(result)
}

#[derive(Clone, Copy, Debug)]
pub struct TowerPoint<'a> {
    pub id: &'a str,
    pub position: Position,
}

pub fn tower_chain(
    physics: PhysicsScalars,
    towers: &[TowerPoint<'_>],
    forward_per_tower: Ps,
) -> TimingResult<ChainGeometry> {
    if !(2..=128).contains(&towers.len()) {
        return Err(TimingError::Range("tower count"));
    }
    for (index, tower) in towers.iter().enumerate() {
        if !cogore_content::is_valid_board_id(tower.id)
            || towers[..index].iter().any(|old| old.id == tower.id)
        {
            return Err(TimingError::TowerId);
        }
    }
    let forwarding = forward_per_tower
        .get()
        .checked_mul((towers.len() - 2) as u64)
        .ok_or(TimingError::Overflow)?;
    let mut result = ChainGeometry::empty(Medium::Air, Ps::new(forwarding));
    for pair in towers.windows(2) {
        result.push(chord(physics, pair[0].position, pair[1].position)?)?;
    }
    Ok(result)
}
