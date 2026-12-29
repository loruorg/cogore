//! Exact field codecs for the internal, feature-gated replay state.
//!
//! A model validates its complete state with a copied Reader before mutation.
//! These helpers also validate their own input before they change a collection.
//! Limits come from the compiled graph, never from the stored state.
use crate::replay_codec::{CodecError, Reader, Result, Writer};
use std::collections::VecDeque;

/// Three passes have separate purposes. Validation reads the full typed state
/// without mutation. Apply then uses the same immutable bytes and graph shape.
/// Call `restore` at the root; a child apply call needs prior root validation.
pub trait State {
    fn save(&self, out: &mut Writer<'_>) -> Result<()>;
    fn validate(&self, input: &mut Reader<'_>) -> Result<()>;
    /// Runs only after every field and aggregate pool claim was validated.
    /// Release graph-owned borrows here; this pass must not allocate or fail.
    fn prepare(&mut self) {}
    fn apply(&mut self, input: &mut Reader<'_>) -> Result<()>;
}

pub fn restore<T: State>(target: &mut T, input: Reader<'_>) -> Result<()> {
    let mut checked = input.clone();
    target.validate(&mut checked)?;
    checked.finish()?;
    target.prepare();
    let mut input = input;
    target.apply(&mut input)?;
    input.finish()
}

/// Each field must be named, including fixed fields. A new model field then
/// causes a compile error until its replay role is decided.
macro_rules! state_fields {
    ($name:ty { state: [$($field:ident),* $(,)?], $(bounded: [$($sequence:ident),* $(,)?],)? fixed: [$($fixed:ident),* $(,)?] $(,)? }, |$this:ident, $input:ident| $check:block) => {
        impl $crate::replay_fields::State for $name {
            fn save(&self, out: &mut $crate::replay_codec::Writer<'_>) -> $crate::replay_codec::Result<()> {
                let Self { $($field,)* $($($sequence,)*)? $($fixed: _,)* } = self;
                $($crate::replay_fields::State::save($field, out)?;)*
                $($( $crate::replay_fields::write_values($sequence, $sequence.capacity(), out)?; )*)?
                Ok(())
            }
            fn validate(&self, input: &mut $crate::replay_codec::Reader<'_>) -> $crate::replay_codec::Result<()> {
                let $this = self;
                let $input = input;
                $check
            }
            fn apply(&mut self, input: &mut $crate::replay_codec::Reader<'_>) -> $crate::replay_codec::Result<()> {
                let Self { $($field,)* $($($sequence,)*)? $($fixed: _,)* } = self;
                $($crate::replay_fields::State::apply($field, input)?;)*
                $($( let capacity = $sequence.capacity(); $crate::replay_fields::restore_values($sequence, capacity, input)?; )*)?
                Ok(())
            }
            fn prepare(&mut self) {
                let Self { $($field,)* $($($sequence,)*)? $($fixed: _,)* } = self;
                $($crate::replay_fields::State::prepare($field);)*
                $($( let _ = $sequence; )*)?
            }
        }
    };
    ($name:ty { state: [$($field:ident),* $(,)?], bounded: [$($sequence:ident),* $(,)?], fixed: [$($fixed:ident),* $(,)?] $(,)? }) => {
        impl $crate::replay_fields::State for $name {
            fn save(&self, out: &mut $crate::replay_codec::Writer<'_>) -> $crate::replay_codec::Result<()> {
                let Self { $($field,)* $($sequence,)* $($fixed: _,)* } = self;
                $($crate::replay_fields::State::save($field, out)?;)*
                $($crate::replay_fields::write_values($sequence, $sequence.capacity(), out)?;)*
                Ok(())
            }
            fn validate(&self, input: &mut $crate::replay_codec::Reader<'_>) -> $crate::replay_codec::Result<()> {
                let Self { $($field,)* $($sequence,)* $($fixed: _,)* } = self;
                $($crate::replay_fields::State::validate($field, input)?;)*
                $($crate::replay_fields::validate_vec($sequence, input)?;)*
                Ok(())
            }
            fn prepare(&mut self) {
                let Self { $($field,)* $($sequence: _,)* $($fixed: _,)* } = self;
                $($crate::replay_fields::State::prepare($field);)*
            }
            fn apply(&mut self, input: &mut $crate::replay_codec::Reader<'_>) -> $crate::replay_codec::Result<()> {
                let Self { $($field,)* $($sequence,)* $($fixed: _,)* } = self;
                $($crate::replay_fields::State::apply($field, input)?;)*
                $(let capacity = $sequence.capacity();
                  $crate::replay_fields::restore_values($sequence, capacity, input)?;)*
                Ok(())
            }
        }
    };
    ($name:ty { state: [$($field:ident),* $(,)?], fixed: [$($fixed:ident),* $(,)?] $(,)? }) => {
        impl $crate::replay_fields::State for $name {
            fn save(&self, out: &mut $crate::replay_codec::Writer<'_>) -> $crate::replay_codec::Result<()> {
                let Self { $($field,)* $($fixed: _,)* } = self;
                $($crate::replay_fields::State::save($field, out)?;)*
                Ok(())
            }
            fn validate(&self, input: &mut $crate::replay_codec::Reader<'_>) -> $crate::replay_codec::Result<()> {
                let Self { $($field,)* $($fixed: _,)* } = self;
                $($crate::replay_fields::State::validate($field, input)?;)*
                Ok(())
            }
            fn apply(&mut self, input: &mut $crate::replay_codec::Reader<'_>) -> $crate::replay_codec::Result<()> {
                let Self { $($field,)* $($fixed: _,)* } = self;
                $($crate::replay_fields::State::apply($field, input)?;)*
                Ok(())
            }
            fn prepare(&mut self) {
                let Self { $($field,)* $($fixed: _,)* } = self;
                $($crate::replay_fields::State::prepare($field);)*
            }
        }
    };
}
pub(crate) use state_fields;

macro_rules! record_fields {
    ($name:ty { $($field:ident),* $(,)? }) => {
        impl $crate::replay_fields::Value for $name {
            fn write(self, out: &mut $crate::replay_codec::Writer<'_>) -> $crate::replay_codec::Result<()> {
                let Self { $($field,)* } = self;
                $($crate::replay_fields::Value::write($field, out)?;)*
                Ok(())
            }
            fn read(input: &mut $crate::replay_codec::Reader<'_>) -> $crate::replay_codec::Result<Self> {
                Ok(Self { $($field: $crate::replay_fields::Value::read(input)?,)* })
            }
        }
        $crate::replay_fields::state_fields!($name { state: [$($field,)*], fixed: [] });
    };
}
pub(crate) use record_fields;

/// Complex optional state has fixed presence in one compiled board. Its
/// constructor owns the full capacity; restore must not create a new model.
macro_rules! option_state {
    ($name:ty) => {
        impl $crate::replay_fields::State for Option<$name> {
            fn save(
                &self,
                out: &mut $crate::replay_codec::Writer<'_>,
            ) -> $crate::replay_codec::Result<()> {
                out.boolean(self.is_some())?;
                if let Some(value) = self {
                    $crate::replay_fields::State::save(value, out)?;
                }
                Ok(())
            }
            fn validate(
                &self,
                input: &mut $crate::replay_codec::Reader<'_>,
            ) -> $crate::replay_codec::Result<()> {
                if input.boolean()? != self.is_some() {
                    return Err($crate::replay_codec::CodecError::InvalidValue);
                }
                if let Some(value) = self {
                    $crate::replay_fields::State::validate(value, input)?;
                }
                Ok(())
            }
            fn prepare(&mut self) {
                if let Some(value) = self {
                    $crate::replay_fields::State::prepare(value);
                }
            }
            fn apply(
                &mut self,
                input: &mut $crate::replay_codec::Reader<'_>,
            ) -> $crate::replay_codec::Result<()> {
                if input.boolean()? != self.is_some() {
                    return Err($crate::replay_codec::CodecError::InvalidValue);
                }
                if let Some(value) = self {
                    $crate::replay_fields::State::apply(value, input)?;
                }
                Ok(())
            }
        }
    };
}
pub(crate) use option_state;

/// A fixed-size value that can be decoded without an allocation. Composite
/// records implement this trait by listing each field in a fixed order.
pub trait Value: Copy {
    fn write(self, out: &mut Writer<'_>) -> Result<()>;
    fn read(input: &mut Reader<'_>) -> Result<Self>;
}

macro_rules! scalar {
    ($ty:ty, $method:ident) => {
        impl Value for $ty {
            fn write(self, out: &mut Writer<'_>) -> Result<()> {
                out.$method(self)
            }
            fn read(input: &mut Reader<'_>) -> Result<Self> {
                input.$method()
            }
        }
        impl State for $ty {
            fn save(&self, out: &mut Writer<'_>) -> Result<()> {
                Value::write(*self, out)
            }
            fn validate(&self, input: &mut Reader<'_>) -> Result<()> {
                <$ty as Value>::read(input).map(|_| ())
            }
            fn apply(&mut self, input: &mut Reader<'_>) -> Result<()> {
                *self = <$ty as Value>::read(input)?;
                Ok(())
            }
        }
    };
}
scalar!(u8, u8);
scalar!(u16, u16);
scalar!(u32, u32);
scalar!(u64, u64);
scalar!(i64, i64);
scalar!(f64, f64);
scalar!(bool, boolean);

impl State for usize {
    fn save(&self, out: &mut Writer<'_>) -> Result<()> {
        out.u32(u32::try_from(*self).map_err(|_| CodecError::InvalidValue)?)
    }
    fn validate(&self, input: &mut Reader<'_>) -> Result<()> {
        input.u32().map(|_| ())
    }
    fn apply(&mut self, input: &mut Reader<'_>) -> Result<()> {
        *self = input.u32()? as usize;
        Ok(())
    }
}
impl Value for usize {
    fn write(self, out: &mut Writer<'_>) -> Result<()> {
        out.u32(u32::try_from(self).map_err(|_| CodecError::InvalidValue)?)
    }
    fn read(input: &mut Reader<'_>) -> Result<Self> {
        Ok(input.u32()? as usize)
    }
}

impl<T: Value> State for Option<T> {
    fn save(&self, out: &mut Writer<'_>) -> Result<()> {
        self.write(out)
    }
    fn validate(&self, input: &mut Reader<'_>) -> Result<()> {
        Self::read(input).map(|_| ())
    }
    fn apply(&mut self, input: &mut Reader<'_>) -> Result<()> {
        *self = Self::read(input)?;
        Ok(())
    }
}

/// Vec here means a fixed compiled layout, such as one entry per class. A
/// changing record count must use the bounded sequence helpers below.
impl<T: State> State for Vec<T> {
    fn save(&self, out: &mut Writer<'_>) -> Result<()> {
        out.length(self.len(), self.len())?;
        for value in self {
            value.save(out)?;
        }
        Ok(())
    }
    fn validate(&self, input: &mut Reader<'_>) -> Result<()> {
        if input.length(self.len())? != self.len() {
            return Err(CodecError::InvalidValue);
        }
        for value in self {
            value.validate(input)?;
        }
        Ok(())
    }
    fn apply(&mut self, input: &mut Reader<'_>) -> Result<()> {
        if input.length(self.len())? != self.len() {
            return Err(CodecError::InvalidValue);
        }
        for value in self {
            value.apply(input)?;
        }
        Ok(())
    }
    fn prepare(&mut self) {
        for value in self {
            value.prepare();
        }
    }
}

impl<T: State, const N: usize> State for [T; N] {
    fn save(&self, out: &mut Writer<'_>) -> Result<()> {
        for value in self {
            value.save(out)?;
        }
        Ok(())
    }
    fn validate(&self, input: &mut Reader<'_>) -> Result<()> {
        for value in self {
            value.validate(input)?;
        }
        Ok(())
    }
    fn apply(&mut self, input: &mut Reader<'_>) -> Result<()> {
        for value in self {
            value.apply(input)?;
        }
        Ok(())
    }
    fn prepare(&mut self) {
        for value in self {
            value.prepare();
        }
    }
}

impl<T: Value> Value for Option<T> {
    fn write(self, out: &mut Writer<'_>) -> Result<()> {
        out.boolean(self.is_some())?;
        if let Some(value) = self {
            value.write(out)?;
        }
        Ok(())
    }
    fn read(input: &mut Reader<'_>) -> Result<Self> {
        if input.boolean()? {
            Ok(Some(T::read(input)?))
        } else {
            Ok(None)
        }
    }
}

impl<A: Value, B: Value> Value for (A, B) {
    fn write(self, out: &mut Writer<'_>) -> Result<()> {
        self.0.write(out)?;
        self.1.write(out)
    }
    fn read(input: &mut Reader<'_>) -> Result<Self> {
        Ok((A::read(input)?, B::read(input)?))
    }
}

pub fn write_values<T: Value>(values: &[T], maximum: usize, out: &mut Writer<'_>) -> Result<()> {
    out.length(values.len(), maximum)?;
    for value in values {
        value.write(out)?;
    }
    Ok(())
}

/// Check every value and the graph bound without changing the live buffer.
pub fn validate_values<T: Value>(input: &mut Reader<'_>, maximum: usize) -> Result<usize> {
    let count = input.length(maximum)?;
    for _ in 0..count {
        T::read(input)?;
    }
    Ok(count)
}

pub fn validate_vec<T: Value>(values: &Vec<T>, input: &mut Reader<'_>) -> Result<()> {
    validate_values::<T>(input, values.capacity()).map(|_| ())
}

pub fn nonnegative(input: &mut Reader<'_>) -> Result<f64> {
    let value = input.f64()?;
    if value.is_finite() && value >= 0.0 {
        Ok(value)
    } else {
        Err(CodecError::InvalidValue)
    }
}

pub fn nonnegative_fixed(input: &mut Reader<'_>, length: usize) -> Result<()> {
    if input.length(length)? != length {
        return Err(CodecError::InvalidValue);
    }
    for _ in 0..length {
        nonnegative(input)?;
    }
    Ok(())
}

/// Restore a dynamic sequence into reserved storage. A damaged length or value
/// leaves both the destination and the reader unchanged. No capacity grows.
pub fn restore_values<T: Value>(
    values: &mut Vec<T>,
    maximum: usize,
    input: &mut Reader<'_>,
) -> Result<()> {
    let mut checked = input.clone();
    let count = validate_values::<T>(&mut checked, maximum)?;
    if count > values.capacity() {
        return Err(CodecError::Capacity);
    }
    input.length(maximum)?;
    values.clear();
    for _ in 0..count {
        values.push(T::read(input)?);
    }
    Ok(())
}

pub fn write_deque<T: Value>(
    values: &VecDeque<T>,
    maximum: usize,
    out: &mut Writer<'_>,
) -> Result<()> {
    out.length(values.len(), maximum)?;
    for value in values {
        value.write(out)?;
    }
    Ok(())
}

/// The logical order is exact, even if the old ring crossed its storage edge.
/// The target keeps the constructor's full capacity for subsequent ticks.
pub fn restore_deque<T: Value>(
    values: &mut VecDeque<T>,
    maximum: usize,
    input: &mut Reader<'_>,
) -> Result<()> {
    let mut checked = input.clone();
    let count = validate_values::<T>(&mut checked, maximum)?;
    if count > values.capacity() {
        return Err(CodecError::Capacity);
    }
    input.length(maximum)?;
    values.clear();
    for _ in 0..count {
        values.push_back(T::read(input)?);
    }
    Ok(())
}

/// Restore a fixed compiled layout. Stored lengths cannot change the number
/// of classes, parts, links, replicas, or fixed bins.
pub fn restore_fixed<T: Value>(values: &mut [T], input: &mut Reader<'_>) -> Result<()> {
    let mut checked = input.clone();
    let count = validate_values::<T>(&mut checked, values.len())?;
    if count != values.len() {
        return Err(CodecError::InvalidValue);
    }
    input.length(values.len())?;
    for value in values {
        *value = T::read(input)?;
    }
    Ok(())
}

/// Exact sparse storage for fixed retry wheels. Negative zero is a stored
/// value. Dense storage is selected when index bytes would make sparse larger.
pub fn save_sparse_f64(values: &[f64], out: &mut Writer<'_>) -> Result<()> {
    out.length(values.len(), values.len())?;
    let used = values.iter().filter(|value| value.to_bits() != 0).count();
    let sparse = used.saturating_mul(12).saturating_add(4) < values.len().saturating_mul(8);
    out.boolean(sparse)?;
    if sparse {
        out.length(used, values.len())?;
        for (index, value) in values.iter().enumerate() {
            if value.to_bits() != 0 {
                out.u32(index as u32)?;
                out.f64(*value)?;
            }
        }
    } else {
        for value in values {
            out.f64(*value)?;
        }
    }
    Ok(())
}

pub fn validate_sparse_f64(length: usize, input: &mut Reader<'_>) -> Result<()> {
    validate_sparse_f64_checked(length, input, |reader| reader.f64().map(|_| ()))
}

pub fn validate_sparse_f64_checked(
    length: usize,
    input: &mut Reader<'_>,
    check: impl Fn(&mut Reader<'_>) -> Result<()>,
) -> Result<()> {
    if input.length(length)? != length {
        return Err(CodecError::InvalidValue);
    }
    if input.boolean()? {
        let count = input.length(length)?;
        let mut previous = None;
        for _ in 0..count {
            let index = read_index(input, length)?;
            if previous.is_some_and(|old| old >= index) {
                return Err(CodecError::InvalidValue);
            }
            previous = Some(index);
            check(input)?;
        }
    } else {
        for _ in 0..length {
            check(input)?;
        }
    }
    Ok(())
}

pub fn restore_sparse_f64(values: &mut [f64], input: &mut Reader<'_>) -> Result<()> {
    validate_sparse_f64(values.len(), &mut input.clone())?;
    input.length(values.len())?;
    if input.boolean()? {
        let count = input.length(values.len())?;
        values.fill(0.0);
        for _ in 0..count {
            let index = read_index(input, values.len())?;
            values[index] = input.f64()?;
        }
    } else {
        for value in values {
            *value = input.f64()?;
        }
    }
    Ok(())
}

/// Indices use a fixed width across native and WASM. The caller supplies the
/// matching compiled pool size. A stored index can never enlarge a pool.
pub fn write_index(index: usize, pool_size: usize, out: &mut Writer<'_>) -> Result<()> {
    if index >= pool_size {
        return Err(CodecError::InvalidValue);
    }
    out.u32(u32::try_from(index).map_err(|_| CodecError::InvalidValue)?)
}

pub fn read_index(input: &mut Reader<'_>, pool_size: usize) -> Result<usize> {
    let index = input.u32()? as usize;
    if index >= pool_size {
        return Err(CodecError::InvalidValue);
    }
    Ok(index)
}
