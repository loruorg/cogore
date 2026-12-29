//! Preserve the prior flattened option validation before discarding extra fields.
use super::checked_ignored::CheckedIgnored;
use crate::VisualBudget;
use serde::{
    Deserialize, Deserializer,
    de::{self, MapAccess, SeqAccess, Visitor},
};
use std::fmt;
#[derive(Deserialize)]
#[serde(field_identifier, rename_all = "camelCase")]
enum Field {
    PerConnectionPerSecond,
    GlobalPerSecond,
    #[serde(other)]
    Other,
}
pub(super) struct CheckedBudget(pub VisualBudget);
impl<'de> Deserialize<'de> for CheckedBudget {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        struct BudgetVisitor;
        impl<'de> Visitor<'de> for BudgetVisitor {
            type Value = CheckedBudget;
            fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                f.write_str("a visual budget")
            }
            fn visit_map<A: MapAccess<'de>>(self, mut map: A) -> Result<Self::Value, A::Error> {
                let mut budget = VisualBudget::default();
                let mut seen = 0u8;
                while let Some(field) = map.next_key::<Field>()? {
                    let (bit, name) = match field {
                        Field::PerConnectionPerSecond => (1, "perConnectionPerSecond"),
                        Field::GlobalPerSecond => (2, "globalPerSecond"),
                        Field::Other => {
                            let _: CheckedIgnored = map.next_value()?;
                            continue;
                        }
                    };
                    if seen & bit != 0 {
                        return Err(de::Error::duplicate_field(name));
                    }
                    seen |= bit;
                    let VisualBudget {
                        per_connection_per_second,
                        global_per_second,
                    } = &mut budget;
                    match field {
                        Field::PerConnectionPerSecond => {
                            *per_connection_per_second = map.next_value()?
                        }
                        Field::GlobalPerSecond => *global_per_second = map.next_value()?,
                        Field::Other => unreachable!(),
                    }
                }
                Ok(CheckedBudget(budget))
            }
            fn visit_seq<A: SeqAccess<'de>>(self, mut seq: A) -> Result<Self::Value, A::Error> {
                let defaults = VisualBudget::default();
                let budget = VisualBudget {
                    per_connection_per_second: seq
                        .next_element()?
                        .unwrap_or(defaults.per_connection_per_second),
                    global_per_second: seq.next_element()?.unwrap_or(defaults.global_per_second),
                };
                if seq.next_element::<CheckedIgnored>()?.is_some() {
                    return Err(de::Error::custom("Too many visual budget fields."));
                }
                Ok(CheckedBudget(budget))
            }
        }
        d.deserialize_struct(
            "VisualBudget",
            &["perConnectionPerSecond", "globalPerSecond"],
            BudgetVisitor,
        )
    }
}
