//! The existing run hash, without a full input clone or a JSON value tree.
//!
//! Input objects use sorted keys, as `serde_json::Value` does. Arrays stream in
//! their source order. Each object holds only the encoded bytes of its fields
//! until it can write them in key order. The report keeps its typed field order.
//! No rounding, Unicode conversion, event sorting, or field removal occurs here.

use std::{borrow::Cow, collections::BTreeMap, io::Write};

use cogore_content::{BoardSnapshot, Event};
use serde::{
    Serialize,
    ser::{self, SerializeMap, SerializeSeq, SerializeStruct},
};

use crate::{SimInput, TestReport, VisualBudget};

type Result<T> = std::result::Result<T, serde_json::Error>;

/// Catalog props added after the first release, with the default value that
/// keeps every old result. Canonical boards hold every catalog prop, so a
/// hashed board leaves out an added prop that has its default value.
const ADDED_PROPS: [(&str, Added); 4] = [
    ("groupCommitMs", Added::Number(0.0)),
    ("labelWaitDays", Added::Number(0.0)),
    ("idScheme", Added::Text("random")),
    ("tableFormat", Added::Text("none")),
];

#[derive(Clone, Copy)]
enum Added {
    Number(f64),
    Text(&'static str),
}

fn at_default(part: &cogore_content::Part, key: &str, default: Added) -> bool {
    part.props.get(key).is_some_and(|value| match default {
        Added::Number(number) => value.number() == Some(number),
        Added::Text(text) => value.text() == Some(text),
    })
}

/// The board in its hashed form: added props at their default are left out.
pub(crate) fn legacy_board(board: &BoardSnapshot) -> Cow<'_, BoardSnapshot> {
    let added = |part: &cogore_content::Part| {
        ADDED_PROPS
            .iter()
            .any(|(key, default)| at_default(part, key, *default))
    };
    if !board.parts.iter().any(added) {
        return Cow::Borrowed(board);
    }
    let mut legacy = board.clone();
    for part in &mut legacy.parts {
        for (key, default) in ADDED_PROPS {
            if at_default(part, key, default) {
                part.props.remove(key);
            }
        }
    }
    Cow::Owned(legacy)
}

pub(crate) fn hash(
    input: &SimInput,
    initial_board: &BoardSnapshot,
    injected_events: &[Event],
    report: &TestReport,
) -> [u8; 32] {
    let mut output = HashWriter(blake3::Hasher::new());
    let board = legacy_board(initial_board);
    let legacy_checkpoints = input
        .checkpoints
        .iter()
        .any(|checkpoint| matches!(legacy_board(&checkpoint.board), Cow::Owned(_)));
    let input = if legacy_checkpoints {
        let mut copy = input.clone();
        for checkpoint in &mut copy.checkpoints {
            checkpoint.board = legacy_board(&checkpoint.board).into_owned();
        }
        Cow::Owned(copy)
    } else {
        Cow::Borrowed(input)
    };
    write(&mut output, &input, &board, injected_events, report)
        .expect("finite validated simulation input and report");
    *output.0.finalize().as_bytes()
}

struct HashWriter(blake3::Hasher);
impl Write for HashWriter {
    fn write(&mut self, bytes: &[u8]) -> std::io::Result<usize> {
        self.0.update(bytes);
        Ok(bytes.len())
    }
    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}

/// Kept visible inside the crate so tests can compare every byte, not only the
/// digest. Exhaustive input destructuring makes a new wire field a compile error.
pub(crate) fn write<W: Write>(
    output: &mut W,
    input: &SimInput,
    initial_board: &BoardSnapshot,
    injected_events: &[Event],
    report: &TestReport,
) -> Result<()> {
    let SimInput {
        level,
        board: _,
        seed,
        options,
        answer,
        checkpoints,
        lab,
        par,
    } = input;
    let mut options = options.clone();
    // This is the same display-only normalization used by the existing hash.
    // Exact old-hash tests cover the complete fixture set and both settings.
    options.visual = false;
    options.visual_budget = VisualBudget::default();

    raw(output, b"[{\"answer\":")?;
    canonical(output, answer)?;
    raw(output, b",\"board\":")?;
    canonical(output, initial_board)?;
    raw(output, b",\"checkpoints\":")?;
    canonical(output, checkpoints)?;
    raw(output, b",\"lab\":")?;
    canonical(output, lab)?;
    raw(output, b",\"level\":")?;
    level.serialize(Canonical {
        output,
        events: Some(EventChain {
            authored: &level.events,
            injected: injected_events,
        }),
    })?;
    raw(output, b",\"options\":")?;
    canonical(output, &options)?;
    raw(output, b",\"par\":")?;
    canonical(output, par)?;
    raw(output, b",\"seed\":")?;
    serde_json::to_writer(&mut *output, &seed.to_string())?;
    raw(output, b"},")?;
    serde_json::to_writer(&mut *output, report)?;
    raw(output, b"]")
}

fn raw<W: Write>(output: &mut W, bytes: &[u8]) -> Result<()> {
    output.write_all(bytes).map_err(serde_json::Error::io)
}

pub(crate) fn canonical<W: Write, T: Serialize + ?Sized>(output: &mut W, value: &T) -> Result<()> {
    value.serialize(Canonical {
        output,
        events: None,
    })
}

#[derive(Clone, Copy)]
struct EventChain<'a> {
    authored: &'a [Event],
    injected: &'a [Event],
}
impl Serialize for EventChain<'_> {
    fn serialize<S: ser::Serializer>(&self, serializer: S) -> std::result::Result<S::Ok, S::Error> {
        let mut seq = serializer.serialize_seq(Some(self.authored.len() + self.injected.len()))?;
        for event in self.authored.iter().chain(self.injected) {
            seq.serialize_element(event)?;
        }
        seq.end()
    }
}

struct Canonical<'a, W> {
    output: &'a mut W,
    events: Option<EventChain<'a>>,
}

macro_rules! scalar {
    ($($name:ident($ty:ty)),* $(,)?) => {$ (
        fn $name(self, value: $ty) -> Result<()> {
            serde_json::to_writer(self.output, &value)
        }
    )*};
}

impl<'a, W: Write> ser::Serializer for Canonical<'a, W> {
    type Ok = ();
    type Error = serde_json::Error;
    type SerializeSeq = Sequence<'a, W>;
    type SerializeTuple = Sequence<'a, W>;
    type SerializeTupleStruct = Sequence<'a, W>;
    type SerializeTupleVariant = Sequence<'a, W>;
    type SerializeMap = Object<'a, W>;
    type SerializeStruct = Object<'a, W>;
    type SerializeStructVariant = Object<'a, W>;

    scalar! {
        serialize_bool(bool), serialize_i8(i8), serialize_i16(i16),
        serialize_i32(i32), serialize_i64(i64), serialize_u8(u8),
        serialize_u16(u16), serialize_u32(u32), serialize_u64(u64),
        serialize_char(char), serialize_str(&str),
    }
    fn serialize_i128(self, value: i128) -> Result<()> {
        // to_value rejects integers outside its signed/unsigned 64-bit range.
        canonical_number(self.output, serde_json::to_value(value)?)
    }
    fn serialize_u128(self, value: u128) -> Result<()> {
        canonical_number(self.output, serde_json::to_value(value)?)
    }
    fn serialize_f32(self, value: f32) -> Result<()> {
        // Value promotes f32 to f64 before it writes the number.
        self.serialize_f64(f64::from(value))
    }
    fn serialize_f64(self, value: f64) -> Result<()> {
        serde_json::to_writer(self.output, &value)
    }
    fn serialize_bytes(self, value: &[u8]) -> Result<()> {
        serde_json::to_writer(self.output, value)
    }
    fn serialize_none(self) -> Result<()> {
        raw(self.output, b"null")
    }
    fn serialize_some<T: Serialize + ?Sized>(self, value: &T) -> Result<()> {
        value.serialize(self)
    }
    fn serialize_unit(self) -> Result<()> {
        raw(self.output, b"null")
    }
    fn serialize_unit_struct(self, _: &'static str) -> Result<()> {
        self.serialize_unit()
    }
    fn serialize_unit_variant(self, _: &'static str, _: u32, variant: &'static str) -> Result<()> {
        self.serialize_str(variant)
    }
    fn serialize_newtype_struct<T: Serialize + ?Sized>(
        self,
        _: &'static str,
        value: &T,
    ) -> Result<()> {
        value.serialize(self)
    }
    fn serialize_newtype_variant<T: Serialize + ?Sized>(
        self,
        _: &'static str,
        _: u32,
        variant: &'static str,
        value: &T,
    ) -> Result<()> {
        raw(self.output, b"{")?;
        serde_json::to_writer(&mut *self.output, variant)?;
        raw(self.output, b":")?;
        canonical(self.output, value)?;
        raw(self.output, b"}")
    }
    fn serialize_seq(self, _: Option<usize>) -> Result<Self::SerializeSeq> {
        raw(self.output, b"[")?;
        Ok(Sequence {
            output: self.output,
            first: true,
            variant: false,
        })
    }
    fn serialize_tuple(self, length: usize) -> Result<Self::SerializeTuple> {
        self.serialize_seq(Some(length))
    }
    fn serialize_tuple_struct(
        self,
        _: &'static str,
        length: usize,
    ) -> Result<Self::SerializeTupleStruct> {
        self.serialize_seq(Some(length))
    }
    fn serialize_tuple_variant(
        self,
        _: &'static str,
        _: u32,
        variant: &'static str,
        _: usize,
    ) -> Result<Self::SerializeTupleVariant> {
        raw(self.output, b"{")?;
        serde_json::to_writer(&mut *self.output, variant)?;
        raw(self.output, b":[")?;
        Ok(Sequence {
            output: self.output,
            first: true,
            variant: true,
        })
    }
    fn serialize_map(self, _: Option<usize>) -> Result<Self::SerializeMap> {
        Ok(Object::new(self.output, None, false))
    }
    fn serialize_struct(self, name: &'static str, _: usize) -> Result<Self::SerializeStruct> {
        if self.events.is_some() && name != "LevelSpec" {
            return Err(ser::Error::custom(
                "hash event overlay must serialize a LevelSpec",
            ));
        }
        Ok(Object::new(self.output, self.events, false))
    }
    fn serialize_struct_variant(
        self,
        _: &'static str,
        _: u32,
        variant: &'static str,
        _: usize,
    ) -> Result<Self::SerializeStructVariant> {
        raw(self.output, b"{")?;
        serde_json::to_writer(&mut *self.output, variant)?;
        raw(self.output, b":")?;
        Ok(Object::new(self.output, None, true))
    }
}

fn canonical_number<W: Write>(output: &mut W, value: serde_json::Value) -> Result<()> {
    serde_json::to_writer(output, &value)
}

struct Sequence<'a, W> {
    output: &'a mut W,
    first: bool,
    variant: bool,
}
impl<W: Write> Sequence<'_, W> {
    fn item<T: Serialize + ?Sized>(&mut self, value: &T) -> Result<()> {
        if !self.first {
            raw(self.output, b",")?;
        }
        self.first = false;
        canonical(self.output, value)
    }
    fn finish(self) -> Result<()> {
        raw(self.output, if self.variant { b"]}" } else { b"]" })
    }
}
macro_rules! sequence_impl {
    ($trait_name:ident, $method:ident) => {
        impl<W: Write> ser::$trait_name for Sequence<'_, W> {
            type Ok = ();
            type Error = serde_json::Error;
            fn $method<T: Serialize + ?Sized>(&mut self, value: &T) -> Result<()> {
                self.item(value)
            }
            fn end(self) -> Result<()> {
                self.finish()
            }
        }
    };
}
sequence_impl!(SerializeSeq, serialize_element);
sequence_impl!(SerializeTuple, serialize_element);
sequence_impl!(SerializeTupleStruct, serialize_field);
sequence_impl!(SerializeTupleVariant, serialize_field);

struct Object<'a, W> {
    output: &'a mut W,
    fields: BTreeMap<String, Vec<u8>>,
    next_key: Option<String>,
    events: Option<EventChain<'a>>,
    variant: bool,
}

struct MapKey<'a, T: ?Sized>(&'a T);
impl<T: Serialize + ?Sized> Serialize for MapKey<'_, T> {
    fn serialize<S: ser::Serializer>(&self, serializer: S) -> std::result::Result<S::Ok, S::Error> {
        let mut map = serializer.serialize_map(Some(1))?;
        map.serialize_entry(self.0, &())?;
        map.end()
    }
}
impl<'a, W: Write> Object<'a, W> {
    fn new(output: &'a mut W, events: Option<EventChain<'a>>, variant: bool) -> Self {
        Self {
            output,
            fields: BTreeMap::new(),
            next_key: None,
            events,
            variant,
        }
    }
    fn field<T: Serialize + ?Sized>(&mut self, key: String, value: &T) -> Result<()> {
        let mut bytes = Vec::new();
        canonical(&mut bytes, value)?;
        // Value maps use the final value when a serializer repeats a key.
        self.fields.insert(key, bytes);
        Ok(())
    }
    fn finish(self) -> Result<()> {
        raw(self.output, b"{")?;
        let mut first = true;
        for (key, bytes) in self.fields {
            if !first {
                raw(self.output, b",")?;
            }
            first = false;
            serde_json::to_writer(&mut *self.output, &key)?;
            raw(self.output, b":")?;
            raw(self.output, &bytes)?;
        }
        raw(self.output, if self.variant { b"}}" } else { b"}" })
    }
}
impl<W: Write> SerializeMap for Object<'_, W> {
    type Ok = ();
    type Error = serde_json::Error;
    fn serialize_key<T: Serialize + ?Sized>(&mut self, key: &T) -> Result<()> {
        // Delegate the exact JSON map-key rules, including f32 formatting and
        // rejection of null/compound keys, to serde_json. This is one null entry,
        // not a value tree for the actual field or object.
        let serde_json::Value::Object(key_map) = serde_json::to_value(MapKey(key))? else {
            unreachable!("MapKey serializes an object");
        };
        self.next_key = key_map.into_iter().next().map(|(key, _)| key);
        Ok(())
    }
    fn serialize_value<T: Serialize + ?Sized>(&mut self, value: &T) -> Result<()> {
        let key = self
            .next_key
            .take()
            .ok_or_else(|| <serde_json::Error as ser::Error>::custom("map value has no key"))?;
        self.field(key, value)
    }
    fn end(self) -> Result<()> {
        self.finish()
    }
}
impl<W: Write> SerializeStruct for Object<'_, W> {
    type Ok = ();
    type Error = serde_json::Error;
    fn serialize_field<T: Serialize + ?Sized>(
        &mut self,
        key: &'static str,
        value: &T,
    ) -> Result<()> {
        if key == "events"
            && let Some(events) = self.events
        {
            self.field(key.into(), &events)
        } else {
            self.field(key.into(), value)
        }
    }
    fn end(self) -> Result<()> {
        self.finish()
    }
}
impl<W: Write> ser::SerializeStructVariant for Object<'_, W> {
    type Ok = ();
    type Error = serde_json::Error;
    fn serialize_field<T: Serialize + ?Sized>(
        &mut self,
        key: &'static str,
        value: &T,
    ) -> Result<()> {
        self.field(key.into(), value)
    }
    fn end(self) -> Result<()> {
        self.finish()
    }
}
