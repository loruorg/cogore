//! Keep the closed answer variants without an intermediate content tree.
use crate::PlayerAnswer;
use serde::{
    Deserialize, Deserializer,
    de::{self, MapAccess, SeqAccess, Visitor},
};
use std::fmt;

#[derive(Deserialize)]
#[serde(rename_all = "lowercase")]
enum Kind {
    Estimate,
    Order,
    Choose,
}
#[derive(Clone, Copy, Deserialize)]
#[serde(field_identifier, rename_all = "lowercase")]
enum Field {
    Type,
    Value,
    Unit,
    Steps,
    Option,
}
impl Field {
    fn name(self) -> &'static str {
        match self {
            Self::Type => "type",
            Self::Value => "value",
            Self::Unit => "unit",
            Self::Steps => "steps",
            Self::Option => "option",
        }
    }
}
fn required<T, E: de::Error>(value: Option<T>, name: &'static str) -> Result<T, E> {
    value.ok_or_else(|| E::missing_field(name))
}
impl<'de> Deserialize<'de> for PlayerAnswer {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        struct AnswerVisitor;
        impl<'de> Visitor<'de> for AnswerVisitor {
            type Value = PlayerAnswer;
            fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                f.write_str("a player answer")
            }
            fn visit_map<A: MapAccess<'de>>(self, mut map: A) -> Result<Self::Value, A::Error> {
                let (mut kind, mut value, mut unit, mut steps, mut option) =
                    (None, None, None, None, None);
                let mut seen = 0u8;
                while let Some(field) = map.next_key::<Field>()? {
                    let bit = 1 << field as u8;
                    if seen & bit != 0 {
                        return Err(de::Error::duplicate_field(field.name()));
                    }
                    seen |= bit;
                    match field {
                        Field::Type => kind = Some(map.next_value::<Kind>()?),
                        Field::Value => value = Some(map.next_value()?),
                        Field::Unit => unit = Some(map.next_value()?),
                        Field::Steps => steps = Some(map.next_value()?),
                        Field::Option => option = Some(map.next_value()?),
                    }
                }
                let kind = required(kind, "type")?;
                let allowed = match kind {
                    Kind::Estimate => 0b00111,
                    Kind::Order => 0b01001,
                    Kind::Choose => 0b10001,
                };
                if seen & !allowed != 0 {
                    return Err(de::Error::custom(
                        "Answer contains a field for another answer type.",
                    ));
                }
                Ok(match kind {
                    Kind::Estimate => PlayerAnswer::Estimate {
                        value: required(value, "value")?,
                        unit: required(unit, "unit")?,
                    },
                    Kind::Order => PlayerAnswer::Order {
                        steps: required(steps, "steps")?,
                    },
                    Kind::Choose => PlayerAnswer::Choose {
                        option: required(option, "option")?,
                    },
                })
            }
            fn visit_seq<A: SeqAccess<'de>>(self, mut seq: A) -> Result<Self::Value, A::Error> {
                let kind: Kind = required(seq.next_element()?, "type")?;
                let answer = match kind {
                    Kind::Estimate => PlayerAnswer::Estimate {
                        value: required(seq.next_element()?, "value")?,
                        unit: required(seq.next_element()?, "unit")?,
                    },
                    Kind::Order => PlayerAnswer::Order {
                        steps: required(seq.next_element()?, "steps")?,
                    },
                    Kind::Choose => PlayerAnswer::Choose {
                        option: required(seq.next_element()?, "option")?,
                    },
                };
                if seq.next_element::<de::IgnoredAny>()?.is_some() {
                    return Err(de::Error::custom("Too many answer fields."));
                }
                Ok(answer)
            }
        }
        deserializer.deserialize_any(AnswerVisitor)
    }
}
