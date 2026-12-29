//! Read event fields once. Serialization and the public event schema stay derived.
use super::{DeployKind, Event, RolloutSpec};
use crate::{Properties, RegionId};
use serde::{
    Deserialize, Deserializer,
    de::{self, DeserializeSeed, MapAccess, SeqAccess, Visitor},
};
use std::fmt;

#[derive(Clone, Copy, Deserialize)]
#[serde(rename_all = "snake_case")]
enum Kind {
    Delete,
    DataLoss,
    Fail,
    Recover,
    Slow,
    Partition,
    Cut,
    Heal,
    LinkLatency,
    Loss,
    Spike,
    HotKey,
    GcPause,
    NoisyNeighbor,
    ClockSkew,
    Deploy,
    RegionOutage,
    PriceChange,
    ConfigChange,
    Corrupt,
    Compromise,
}
#[derive(Clone, Copy, Deserialize)]
#[serde(field_identifier, rename_all = "snake_case")]
enum Field {
    Kind,
    At,
    Part,
    Class,
    Fraction,
    Zone,
    Duration,
    Factor,
    A,
    B,
    Connection,
    Ms,
    P,
    Share,
    Host,
    Mode,
    ErrorRate,
    Region,
    Item,
    Props,
    LatencyFactor,
    Rollout,
    Rate,
}
impl Field {
    fn name(self) -> &'static str {
        match self {
            Self::Kind => "kind",
            Self::At => "at",
            Self::Part => "part",
            Self::Class => "class",
            Self::Fraction => "fraction",
            Self::Zone => "zone",
            Self::Duration => "duration",
            Self::Factor => "factor",
            Self::A => "a",
            Self::B => "b",
            Self::Connection => "connection",
            Self::Ms => "ms",
            Self::P => "p",
            Self::Share => "share",
            Self::Host => "host",
            Self::Mode => "mode",
            Self::ErrorRate => "error_rate",
            Self::Region => "region",
            Self::Item => "item",
            Self::Props => "props",
            Self::LatencyFactor => "latency_factor",
            Self::Rollout => "rollout",
            Self::Rate => "rate",
        }
    }
    fn bit(self) -> u32 {
        1 << self as u32
    }
}
#[derive(Deserialize)]
#[serde(transparent)]
struct CheckedProperties(
    #[serde(deserialize_with = "crate::link_physics::deserialize_properties")] Properties,
);

#[derive(Default)]
struct Fields {
    seen: u32,
    kind: Option<Kind>,
    at: Option<f64>,
    part: Option<Option<String>>,
    class: Option<String>,
    fraction: Option<f64>,
    zone: Option<Option<String>>,
    duration: Option<Option<f64>>,
    factor: Option<f64>,
    a: Option<String>,
    b: Option<String>,
    connection: Option<String>,
    ms: Option<f64>,
    p: Option<f64>,
    share: Option<f64>,
    host: Option<String>,
    mode: Option<DeployKind>,
    error_rate: Option<f64>,
    region: Option<RegionId>,
    item: Option<String>,
    props: Option<CheckedProperties>,
    latency_factor: Option<f64>,
    rollout: Option<RolloutSpec>,
    rate: Option<Option<f64>>,
}
fn required<T, E: de::Error>(value: Option<T>, field: &'static str) -> Result<T, E> {
    value.ok_or_else(|| E::missing_field(field))
}
impl Fields {
    fn finish<E: de::Error>(self) -> Result<Event, E> {
        let kind = required(self.kind, "kind")?;
        let allowed = kind
            .fields()
            .iter()
            .fold(Field::Kind.bit(), |mask, field| mask | field.bit());
        let unexpected = self.seen & !allowed;
        if unexpected != 0 {
            return Err(E::custom("Event contains a field for another event kind."));
        }
        let at = required(self.at, "at")?;
        Ok(match kind {
            Kind::Delete => Event::Delete {
                at,
                part: required(self.part.flatten(), "part")?,
                class: required(self.class, "class")?,
                fraction: required(self.fraction, "fraction")?,
            },
            Kind::DataLoss => Event::DataLoss {
                at,
                part: required(self.part.flatten(), "part")?,
            },
            Kind::Fail => Event::Fail {
                at,
                part: self.part.flatten(),
                zone: self.zone.flatten(),
                duration: self.duration.flatten(),
            },
            Kind::Recover => Event::Recover {
                at,
                part: self.part.flatten(),
                zone: self.zone.flatten(),
            },
            Kind::Slow => Event::Slow {
                at,
                part: required(self.part.flatten(), "part")?,
                factor: required(self.factor, "factor")?,
                duration: required(self.duration.flatten(), "duration")?,
            },
            Kind::Partition => Event::Partition {
                at,
                a: required(self.a, "a")?,
                b: required(self.b, "b")?,
                duration: required(self.duration.flatten(), "duration")?,
            },
            Kind::Cut => Event::Cut {
                at,
                connection: required(self.connection, "connection")?,
                duration: self.duration.flatten(),
            },
            Kind::Heal => Event::Heal {
                at,
                connection: required(self.connection, "connection")?,
            },
            Kind::LinkLatency => Event::LinkLatency {
                at,
                connection: required(self.connection, "connection")?,
                ms: required(self.ms, "ms")?,
                duration: self.duration.flatten(),
            },
            Kind::Loss => Event::Loss {
                at,
                connection: required(self.connection, "connection")?,
                p: required(self.p, "p")?,
                duration: required(self.duration.flatten(), "duration")?,
            },
            Kind::Spike => Event::Spike {
                at,
                class: required(self.class, "class")?,
                factor: required(self.factor, "factor")?,
                duration: required(self.duration.flatten(), "duration")?,
            },
            Kind::HotKey => Event::HotKey {
                at,
                class: required(self.class, "class")?,
                share: required(self.share, "share")?,
                duration: required(self.duration.flatten(), "duration")?,
            },
            Kind::GcPause => Event::GcPause {
                at,
                part: required(self.part.flatten(), "part")?,
                ms: required(self.ms, "ms")?,
            },
            Kind::NoisyNeighbor => Event::NoisyNeighbor {
                at,
                host: required(self.host, "host")?,
                factor: required(self.factor, "factor")?,
                duration: required(self.duration.flatten(), "duration")?,
            },
            Kind::ClockSkew => Event::ClockSkew {
                at,
                part: required(self.part.flatten(), "part")?,
                ms: required(self.ms, "ms")?,
            },
            Kind::Deploy => Event::Deploy {
                at,
                part: required(self.part.flatten(), "part")?,
                mode: required(self.mode, "mode")?,
                error_rate: self.error_rate.unwrap_or(0.0),
                latency_factor: self.latency_factor,
                rollout: self.rollout,
            },
            Kind::RegionOutage => Event::RegionOutage {
                at,
                region: required(self.region, "region")?,
                duration: self.duration.flatten(),
            },
            Kind::PriceChange => Event::PriceChange {
                at,
                item: required(self.item, "item")?,
                factor: required(self.factor, "factor")?,
            },
            Kind::ConfigChange => Event::ConfigChange {
                at,
                part: required(self.part.flatten(), "part")?,
                props: required(self.props, "props")?.0,
                rollout: self.rollout,
            },
            Kind::Corrupt => Event::Corrupt {
                at,
                part: required(self.part.flatten(), "part")?,
                share: required(self.share, "share")?,
            },
            Kind::Compromise => Event::Compromise {
                at,
                part: required(self.part.flatten(), "part")?,
                rate: self.rate.flatten(),
            },
        })
    }
}
impl<'de> Deserialize<'de> for Event {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        struct EventVisitor;
        impl<'de> Visitor<'de> for EventVisitor {
            type Value = Event;
            fn expecting(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
                formatter.write_str("an event object")
            }
            fn visit_seq<A: SeqAccess<'de>>(self, mut seq: A) -> Result<Event, A::Error> {
                let kind: Kind = required(seq.next_element()?, "kind")?;
                let mut fields = Fields {
                    kind: Some(kind),
                    ..Fields::default()
                };
                for &field in kind.fields() {
                    if seq
                        .next_element_seed(ReadField {
                            fields: &mut fields,
                            field,
                        })?
                        .is_none()
                    {
                        break;
                    }
                }
                if seq.next_element::<de::IgnoredAny>()?.is_some() {
                    return Err(de::Error::custom("Too many event fields."));
                }
                fields.finish()
            }
            fn visit_map<A: MapAccess<'de>>(self, mut map: A) -> Result<Event, A::Error> {
                let mut fields = Fields::default();
                while let Some(field) = map.next_key::<Field>()? {
                    if fields.seen & field.bit() != 0 {
                        return Err(de::Error::duplicate_field(field.name()));
                    }
                    map.next_value_seed(ReadField {
                        fields: &mut fields,
                        field,
                    })?;
                }
                fields.finish()
            }
        }
        deserializer.deserialize_any(EventVisitor)
    }
}

impl Kind {
    // Exact declaration order for the legacy positional representation.
    // The same list rejects fields that belong to another event kind.
    fn fields(self) -> &'static [Field] {
        use Field::*;
        match self {
            Self::Delete => &[At, Part, Class, Fraction],
            Self::DataLoss => &[At, Part],
            Self::Fail => &[At, Part, Zone, Duration],
            Self::Recover => &[At, Part, Zone],
            Self::Slow => &[At, Part, Factor, Duration],
            Self::Partition => &[At, A, B, Duration],
            Self::Cut => &[At, Connection, Duration],
            Self::Heal => &[At, Connection],
            Self::LinkLatency => &[At, Connection, Ms, Duration],
            Self::Loss => &[At, Connection, P, Duration],
            Self::Spike => &[At, Class, Factor, Duration],
            Self::HotKey => &[At, Class, Share, Duration],
            Self::GcPause => &[At, Part, Ms],
            Self::NoisyNeighbor => &[At, Host, Factor, Duration],
            Self::ClockSkew => &[At, Part, Ms],
            Self::Deploy => &[At, Part, Mode, ErrorRate, LatencyFactor, Rollout],
            Self::RegionOutage => &[At, Region, Duration],
            Self::PriceChange => &[At, Item, Factor],
            Self::ConfigChange => &[At, Part, Props, Rollout],
            Self::Corrupt => &[At, Part, Share],
            Self::Compromise => &[At, Part, Rate],
        }
    }
}
struct ReadField<'a> {
    fields: &'a mut Fields,
    field: Field,
}
impl<'de> DeserializeSeed<'de> for ReadField<'_> {
    type Value = ();
    fn deserialize<D: Deserializer<'de>>(self, d: D) -> Result<(), D::Error> {
        self.fields.seen |= self.field.bit();
        match self.field {
            Field::Kind => self.fields.kind = Some(Deserialize::deserialize(d)?),
            Field::At => self.fields.at = Some(Deserialize::deserialize(d)?),
            Field::Part => self.fields.part = Some(Deserialize::deserialize(d)?),
            Field::Class => self.fields.class = Some(Deserialize::deserialize(d)?),
            Field::Fraction => self.fields.fraction = Some(Deserialize::deserialize(d)?),
            Field::Zone => self.fields.zone = Some(Deserialize::deserialize(d)?),
            Field::Duration => self.fields.duration = Some(Deserialize::deserialize(d)?),
            Field::Factor => self.fields.factor = Some(Deserialize::deserialize(d)?),
            Field::A => self.fields.a = Some(Deserialize::deserialize(d)?),
            Field::B => self.fields.b = Some(Deserialize::deserialize(d)?),
            Field::Connection => self.fields.connection = Some(Deserialize::deserialize(d)?),
            Field::Ms => self.fields.ms = Some(Deserialize::deserialize(d)?),
            Field::P => self.fields.p = Some(Deserialize::deserialize(d)?),
            Field::Share => self.fields.share = Some(Deserialize::deserialize(d)?),
            Field::Host => self.fields.host = Some(Deserialize::deserialize(d)?),
            Field::Mode => self.fields.mode = Some(Deserialize::deserialize(d)?),
            Field::ErrorRate => self.fields.error_rate = Some(Deserialize::deserialize(d)?),
            Field::Region => self.fields.region = Some(Deserialize::deserialize(d)?),
            Field::Item => self.fields.item = Some(Deserialize::deserialize(d)?),
            Field::Props => self.fields.props = Some(Deserialize::deserialize(d)?),
            Field::LatencyFactor => self.fields.latency_factor = Some(Deserialize::deserialize(d)?),
            Field::Rollout => self.fields.rollout = Some(Deserialize::deserialize(d)?),
            Field::Rate => self.fields.rate = Some(Deserialize::deserialize(d)?),
        }
        Ok(())
    }
}
