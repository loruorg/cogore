//! Internal exact replay bytes, linked only with the replay-state feature.
//! The state schema is local to one simulator build, not a public input format.
use std::fmt;

const HEADER: usize = 88;
const MAGIC: &[u8; 4] = b"CGRS";
const VERSION: u16 = if cfg!(feature = "replay-compact") {
    4
} else {
    3
};
#[cfg(any(not(target_arch = "wasm32"), feature = "replay-compact"))]
const MAX_SAFE_INTEGER: f64 = 9_007_199_254_740_991.0;
#[cfg(feature = "replay-compact")]
const MAX_ZIGZAG_INTEGER: u64 = 18_014_398_509_481_982;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CodecError {
    Capacity,
    Corrupt,
    Version,
    WrongRun,
    InvalidValue,
    TrailingBytes,
}
impl fmt::Display for CodecError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "Replay state: {self:?}")
    }
}
impl std::error::Error for CodecError {}
pub type Result<T> = std::result::Result<T, CodecError>;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Identity {
    pub run: [u8; 32],
    pub board_state: u32,
    /// The next tick to execute. Zero denotes the state before any work.
    pub tick: u32,
}

/// One fixed-capacity buffer. Encode never grows the allocation.
pub struct StateBuffer {
    bytes: Vec<u8>,
    limit: usize,
}
impl StateBuffer {
    pub fn new(limit: usize) -> Result<Self> {
        if !(HEADER..=u32::MAX as usize).contains(&limit) {
            return Err(CodecError::Capacity);
        }
        Ok(Self {
            bytes: Vec::with_capacity(limit),
            limit,
        })
    }
    pub fn capacity(&self) -> usize {
        self.bytes.capacity()
    }
    pub fn bytes(&self) -> &[u8] {
        &self.bytes
    }
    /// Reserve an initialized input range for a host copy. Validation occurs
    /// when StateView opens these bytes; no model state changes here.
    pub fn input(&mut self, length: usize) -> Result<&mut [u8]> {
        if !(HEADER..=self.limit).contains(&length) {
            return Err(CodecError::Capacity);
        }
        self.bytes.resize(length, 0);
        Ok(&mut self.bytes)
    }
    /// A failed encode invalidates this buffer. It never changes model state.
    pub fn encode(
        &mut self,
        identity: Identity,
        encode: impl FnOnce(&mut Writer<'_>) -> Result<()>,
    ) -> Result<()> {
        self.bytes.clear();
        self.bytes.resize(HEADER, 0);
        let result = encode(&mut Writer {
            bytes: &mut self.bytes,
            limit: self.limit,
            counting: None,
            #[cfg(not(target_arch = "wasm32"))]
            profiling: None,
        });
        if let Err(error) = result {
            self.bytes.clear();
            return Err(error);
        }
        self.bytes[..4].copy_from_slice(MAGIC);
        self.bytes[4..6].copy_from_slice(&VERSION.to_le_bytes());
        self.bytes[8..40].copy_from_slice(&identity.run);
        self.bytes[40..44].copy_from_slice(&identity.board_state.to_le_bytes());
        self.bytes[44..48].copy_from_slice(&identity.tick.to_le_bytes());
        let len = (self.bytes.len() - HEADER) as u32;
        self.bytes[48..52].copy_from_slice(&len.to_le_bytes());
        // Cover the identity and payload, including all reserved header bytes.
        let mut digest = blake3::Hasher::new();
        digest.update(&self.bytes[..56]);
        digest.update(&self.bytes[HEADER..]);
        self.bytes[56..HEADER].copy_from_slice(digest.finalize().as_bytes());
        Ok(())
    }
}

pub struct Writer<'a> {
    bytes: &'a mut Vec<u8>,
    limit: usize,
    counting: Option<usize>,
    #[cfg(not(target_arch = "wasm32"))]
    profiling: Option<EncodingProfile>,
}

/// Scalar counts from the real state encoder. Candidate byte totals retain the
/// existing envelope and all unlisted fields. They are estimates, not a codec.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, serde::Serialize)]
#[cfg(not(target_arch = "wasm32"))]
pub struct EncodingProfile {
    pub original_bytes: usize,
    pub u32_values: usize,
    pub u32_varint_bytes: usize,
    /// Lengths are a subset of the u32 counts; do not add them a second time.
    pub length_values: usize,
    pub length_varint_bytes: usize,
    pub f64_values: usize,
    pub positive_zero: usize,
    pub negative_zero: usize,
    pub safe_integer: usize,
    pub raw_f64: usize,
    pub f64_tagged_bytes: usize,
    /// These are opaque bits or integers, separate from typed f64 values.
    /// Candidate forms keep them at eight bytes.
    pub raw_u64_values: usize,
    pub estimated_u32_varint_bytes: usize,
    pub estimated_combined_bytes: usize,
}

/// Run the same typed writer without a state allocation. The unsigned u32
/// estimate uses LEB128. The f64 estimate uses a one-byte tag for each signed
/// zero, tag plus ZigZag LEB128 for exact safe integers, or tag plus eight raw
/// bytes. An integer is used only if its bit round trip is exact and its tagged
/// size is no larger than the nine-byte raw form. No encoded bytes change.
#[cfg(not(target_arch = "wasm32"))]
pub fn profile(encode: impl FnOnce(&mut Writer<'_>) -> Result<()>) -> Result<EncodingProfile> {
    let mut empty = Vec::new();
    let mut writer = Writer {
        bytes: &mut empty,
        limit: u32::MAX as usize,
        counting: Some(HEADER),
        profiling: Some(EncodingProfile::default()),
    };
    encode(&mut writer)?;
    let mut result = writer.profiling.unwrap();
    result.original_bytes = writer.counting.unwrap();
    let fixed_u32_bytes = result
        .u32_values
        .checked_mul(4)
        .ok_or(CodecError::Capacity)?;
    let fixed_f64_bytes = result
        .f64_values
        .checked_mul(8)
        .ok_or(CodecError::Capacity)?;
    result.estimated_u32_varint_bytes = result
        .original_bytes
        .checked_sub(fixed_u32_bytes)
        .and_then(|size| size.checked_add(result.u32_varint_bytes))
        .ok_or(CodecError::Capacity)?;
    result.estimated_combined_bytes = result
        .estimated_u32_varint_bytes
        .checked_sub(fixed_f64_bytes)
        .and_then(|size| size.checked_add(result.f64_tagged_bytes))
        .ok_or(CodecError::Capacity)?;
    Ok(result)
}

#[cfg(not(target_arch = "wasm32"))]
fn add_count(count: &mut usize, amount: usize) -> Result<()> {
    *count = count.checked_add(amount).ok_or(CodecError::Capacity)?;
    Ok(())
}

#[cfg(any(not(target_arch = "wasm32"), feature = "replay-compact"))]
fn varint_bytes(mut value: u64) -> usize {
    let mut bytes = 1;
    while value >= 128 {
        value >>= 7;
        bytes += 1;
    }
    bytes
}

#[cfg(any(not(target_arch = "wasm32"), feature = "replay-compact"))]
fn tagged_integer(value: f64) -> Option<u64> {
    if !value.is_finite() || value.abs() > MAX_SAFE_INTEGER {
        return None;
    }
    let integer = value as i64;
    if (integer as f64).to_bits() != value.to_bits() {
        return None;
    }
    let zigzag = ((integer as u64) << 1) ^ ((integer >> 63) as u64);
    (varint_bytes(zigzag) <= 8).then_some(zigzag)
}
#[cfg(not(target_arch = "wasm32"))]
fn tagged_integer_bytes(value: f64) -> Option<usize> {
    tagged_integer(value).map(|zigzag| 1 + varint_bytes(zigzag))
}
/// Count exact envelope and payload bytes without allocating a byte buffer.
/// The same typed encoder runs in both paths; no second size schema exists.
pub fn encoded_size(encode: impl FnOnce(&mut Writer<'_>) -> Result<()>) -> Result<usize> {
    let mut empty = Vec::new();
    let mut writer = Writer {
        bytes: &mut empty,
        limit: u32::MAX as usize,
        counting: Some(HEADER),
        #[cfg(not(target_arch = "wasm32"))]
        profiling: None,
    };
    encode(&mut writer)?;
    Ok(writer.counting.unwrap())
}
impl Writer<'_> {
    #[cfg(feature = "replay-compact")]
    fn varint(&mut self, mut value: u64) -> Result<()> {
        let mut bytes = [0u8; 10];
        let mut len = 0;
        loop {
            let byte = (value & 127) as u8;
            value >>= 7;
            bytes[len] = byte | if value == 0 { 0 } else { 128 };
            len += 1;
            if value == 0 {
                return self.raw(&bytes[..len]);
            }
        }
    }
    pub fn u8(&mut self, value: u8) -> Result<()> {
        self.raw(&[value])
    }
    pub fn u16(&mut self, value: u16) -> Result<()> {
        self.raw(&value.to_le_bytes())
    }
    pub fn raw(&mut self, bytes: &[u8]) -> Result<()> {
        if let Some(count) = &mut self.counting {
            *count = count.checked_add(bytes.len()).ok_or(CodecError::Capacity)?;
            if *count > self.limit {
                return Err(CodecError::Capacity);
            }
            return Ok(());
        }
        if bytes.len() > self.limit - self.bytes.len() {
            return Err(CodecError::Capacity);
        }
        self.bytes.extend_from_slice(bytes);
        Ok(())
    }
    pub fn u64(&mut self, value: u64) -> Result<()> {
        self.raw(&value.to_le_bytes())?;
        #[cfg(not(target_arch = "wasm32"))]
        if let Some(profile) = &mut self.profiling {
            add_count(&mut profile.raw_u64_values, 1)?;
        }
        Ok(())
    }
    pub fn u32(&mut self, value: u32) -> Result<()> {
        #[cfg(not(target_arch = "wasm32"))]
        if self.profiling.is_some() {
            self.raw(&value.to_le_bytes())?;
            let profile = self.profiling.as_mut().unwrap();
            add_count(&mut profile.u32_values, 1)?;
            add_count(&mut profile.u32_varint_bytes, varint_bytes(value.into()))?;
            return Ok(());
        }
        #[cfg(feature = "replay-compact")]
        {
            self.varint(value.into())
        }
        #[cfg(not(feature = "replay-compact"))]
        {
            self.raw(&value.to_le_bytes())
        }
    }
    pub fn i64(&mut self, value: i64) -> Result<()> {
        self.raw(&value.to_le_bytes())
    }
    pub fn f64(&mut self, value: f64) -> Result<()> {
        #[cfg(not(target_arch = "wasm32"))]
        if self.profiling.is_some() {
            self.raw(&value.to_bits().to_le_bytes())?;
            let profile = self.profiling.as_mut().unwrap();
            add_count(&mut profile.f64_values, 1)?;
            let bytes = if value.to_bits() == 0 {
                add_count(&mut profile.positive_zero, 1)?;
                1
            } else if value.to_bits() == (-0.0_f64).to_bits() {
                add_count(&mut profile.negative_zero, 1)?;
                1
            } else if let Some(bytes) = tagged_integer_bytes(value) {
                add_count(&mut profile.safe_integer, 1)?;
                bytes
            } else {
                add_count(&mut profile.raw_f64, 1)?;
                9
            };
            add_count(&mut profile.f64_tagged_bytes, bytes)?;
            return Ok(());
        }
        #[cfg(feature = "replay-compact")]
        {
            match value.to_bits() {
                0 => self.u8(0),
                0x8000_0000_0000_0000 => self.u8(1),
                _ => {
                    if let Some(integer) = tagged_integer(value) {
                        self.u8(2)?;
                        self.varint(integer)
                    } else {
                        self.u8(3)?;
                        self.raw(&value.to_bits().to_le_bytes())
                    }
                }
            }
        }
        #[cfg(not(feature = "replay-compact"))]
        {
            self.raw(&value.to_bits().to_le_bytes())
        }
    }
    pub fn boolean(&mut self, value: bool) -> Result<()> {
        self.raw(&[u8::from(value)])
    }
    pub fn length(&mut self, value: usize, maximum: usize) -> Result<()> {
        if value > maximum {
            return Err(CodecError::InvalidValue);
        }
        let value = u32::try_from(value).map_err(|_| CodecError::Capacity)?;
        self.u32(value)?;
        #[cfg(not(target_arch = "wasm32"))]
        if let Some(profile) = &mut self.profiling {
            add_count(&mut profile.length_values, 1)?;
            add_count(&mut profile.length_varint_bytes, varint_bytes(value.into()))?;
        }
        Ok(())
    }
}

/// Validated envelope. The caller must validate the complete typed payload
/// before it changes live state, then restore with a fresh Reader.
pub struct StateView<'a> {
    pub identity: Identity,
    payload: &'a [u8],
}
impl<'a> StateView<'a> {
    pub fn open(bytes: &'a [u8], run: &[u8; 32], maximum: usize) -> Result<Self> {
        if bytes.len() < HEADER || bytes.len() > maximum || &bytes[..4] != MAGIC {
            return Err(CodecError::Corrupt);
        }
        if u16::from_le_bytes(bytes[4..6].try_into().unwrap()) != VERSION {
            return Err(CodecError::Version);
        }
        if bytes[6..8] != [0; 2] || bytes[52..56] != [0; 4] {
            return Err(CodecError::Corrupt);
        }
        if &bytes[8..40] != run {
            return Err(CodecError::WrongRun);
        }
        if u32::from_le_bytes(bytes[48..52].try_into().unwrap()) as usize != bytes.len() - HEADER {
            return Err(CodecError::Corrupt);
        }
        let mut digest = blake3::Hasher::new();
        digest.update(&bytes[..56]);
        digest.update(&bytes[HEADER..]);
        if digest.finalize().as_bytes() != &bytes[56..HEADER] {
            return Err(CodecError::Corrupt);
        }
        Ok(Self {
            identity: Identity {
                run: *run,
                board_state: u32::from_le_bytes(bytes[40..44].try_into().unwrap()),
                tick: u32::from_le_bytes(bytes[44..48].try_into().unwrap()),
            },
            payload: &bytes[HEADER..],
        })
    }
    pub fn reader(&self) -> Reader<'a> {
        Reader {
            bytes: self.payload,
            queue_pool: None,
        }
    }
}

#[derive(Clone)]
pub struct Reader<'a> {
    bytes: &'a [u8],
    queue_pool: Option<QueueBudget>,
}
#[derive(Clone, Copy)]
struct QueueBudget {
    identity: usize,
    capacity: [usize; 2],
    used: [usize; 2],
    incoming: [usize; 2],
    released: [usize; 2],
}
impl<'a> Reader<'a> {
    /// Bytes left in the validated envelope. This does not advance the reader.
    pub fn remaining(&self) -> usize {
        self.bytes.len()
    }
    /// Reject overflow and overlong forms as well as truncated input. The
    /// caller validates a copied Reader before any live state is changed.
    #[cfg(feature = "replay-compact")]
    fn varint(&mut self, maximum: u64) -> Result<u64> {
        let mut value = 0u64;
        for index in 0..10 {
            let byte = self.u8()?;
            let part = u64::from(byte & 127);
            let shift = index * 7;
            if part > (maximum >> shift) {
                return Err(CodecError::InvalidValue);
            }
            value |= part << shift;
            if value > maximum {
                return Err(CodecError::InvalidValue);
            }
            if byte & 128 == 0 {
                if index > 0 && part == 0 {
                    return Err(CodecError::InvalidValue);
                }
                return Ok(value);
            }
        }
        Err(CodecError::InvalidValue)
    }
    /// Validation-only accounting. The identity is the current graph's local
    /// pool address; it is never stored in a snapshot. All queue validators
    /// share this counter in the same Reader before any live storage is freed.
    /// Each pair is [flight slots, borrowed range buffers]. `finish` also
    /// requires this root to release every current claim in the shared pool.
    pub fn reserve_queue(
        &mut self,
        identity: usize,
        capacity: [usize; 2],
        used: [usize; 2],
        incoming: [usize; 2],
        released: [usize; 2],
    ) -> Result<()> {
        let budget = self.queue_pool.get_or_insert(QueueBudget {
            identity,
            capacity,
            used,
            incoming: [0; 2],
            released: [0; 2],
        });
        if budget.identity != identity || budget.capacity != capacity || budget.used != used {
            return Err(CodecError::InvalidValue);
        }
        let mut next_incoming = budget.incoming;
        let mut next_released = budget.released;
        for index in 0..2 {
            next_incoming[index] = next_incoming[index]
                .checked_add(incoming[index])
                .ok_or(CodecError::Capacity)?;
            next_released[index] = next_released[index]
                .checked_add(released[index])
                .ok_or(CodecError::Capacity)?;
            if used[index] > capacity[index]
                || next_incoming[index] > capacity[index]
                || next_released[index] > used[index]
            {
                return Err(CodecError::Capacity);
            }
        }
        budget.incoming = next_incoming;
        budget.released = next_released;
        Ok(())
    }
    pub fn u8(&mut self) -> Result<u8> {
        Ok(self.raw(1)?[0])
    }
    pub fn u16(&mut self) -> Result<u16> {
        Ok(u16::from_le_bytes(self.raw(2)?.try_into().unwrap()))
    }
    pub fn raw(&mut self, len: usize) -> Result<&'a [u8]> {
        if len > self.bytes.len() {
            return Err(CodecError::Corrupt);
        }
        let (value, rest) = self.bytes.split_at(len);
        self.bytes = rest;
        Ok(value)
    }
    pub fn u64(&mut self) -> Result<u64> {
        Ok(u64::from_le_bytes(self.raw(8)?.try_into().unwrap()))
    }
    pub fn u32(&mut self) -> Result<u32> {
        #[cfg(feature = "replay-compact")]
        {
            Ok(self.varint(u32::MAX.into())? as u32)
        }
        #[cfg(not(feature = "replay-compact"))]
        {
            Ok(u32::from_le_bytes(self.raw(4)?.try_into().unwrap()))
        }
    }
    pub fn i64(&mut self) -> Result<i64> {
        Ok(i64::from_le_bytes(self.raw(8)?.try_into().unwrap()))
    }
    pub fn f64(&mut self) -> Result<f64> {
        #[cfg(feature = "replay-compact")]
        {
            match self.u8()? {
                0 => Ok(0.0),
                1 => Ok(-0.0),
                2 => {
                    let value = self.varint(MAX_ZIGZAG_INTEGER)?;
                    if value == 0 {
                        return Err(CodecError::InvalidValue);
                    }
                    let integer = ((value >> 1) as i64) ^ -((value & 1) as i64);
                    Ok(integer as f64)
                }
                3 => {
                    let value = f64::from_bits(self.u64()?);
                    if value == 0.0 || tagged_integer(value).is_some() {
                        return Err(CodecError::InvalidValue);
                    }
                    Ok(value)
                }
                _ => Err(CodecError::InvalidValue),
            }
        }
        #[cfg(not(feature = "replay-compact"))]
        {
            Ok(f64::from_bits(self.u64()?))
        }
    }
    pub fn boolean(&mut self) -> Result<bool> {
        match self.raw(1)?[0] {
            0 => Ok(false),
            1 => Ok(true),
            _ => Err(CodecError::InvalidValue),
        }
    }
    pub fn length(&mut self, maximum: usize) -> Result<usize> {
        let value = self.u32()? as usize;
        if value > maximum {
            return Err(CodecError::InvalidValue);
        }
        Ok(value)
    }
    pub fn finish(self) -> Result<()> {
        if !self.bytes.is_empty() {
            return Err(CodecError::TrailingBytes);
        }
        if self
            .queue_pool
            .is_some_and(|budget| budget.used != budget.released)
        {
            return Err(CodecError::InvalidValue);
        }
        Ok(())
    }
}
