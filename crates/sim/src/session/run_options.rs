//! The same flat control fields, read once without an intermediate tree.
use super::{RunOptions, SimOptions};
use serde::{
    Deserialize, Deserializer,
    de::{self, MapAccess, Visitor},
};
use std::fmt;

#[derive(Clone, Copy, Deserialize)]
#[serde(field_identifier, rename_all = "camelCase")]
enum Field {
    Seed,
    Answer,
    Checkpoints,
    Lab,
    Par,
    Sandbox,
    SamplesPerClass,
    Visual,
    VisualBudget,
    StopOnFail,
    Timeline,
    Edits,
    HintTier,
    #[serde(other)]
    Other,
}
impl Field {
    fn name(self) -> &'static str {
        match self {
            Self::Seed => "seed",
            Self::Answer => "answer",
            Self::Checkpoints => "checkpoints",
            Self::Lab => "lab",
            Self::Par => "par",
            Self::Sandbox => "sandbox",
            Self::SamplesPerClass => "samplesPerClass",
            Self::Visual => "visual",
            Self::VisualBudget => "visualBudget",
            Self::StopOnFail => "stopOnFail",
            Self::Timeline => "timeline",
            Self::Edits => "edits",
            Self::HintTier => "hintTier",
            Self::Other => "unknown",
        }
    }
}
impl<'de> Deserialize<'de> for RunOptions {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        struct OptionsVisitor;
        impl<'de> Visitor<'de> for OptionsVisitor {
            type Value = RunOptions;
            fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                f.write_str("a run options object")
            }
            fn visit_map<A: MapAccess<'de>>(self, mut map: A) -> Result<RunOptions, A::Error> {
                let mut result = RunOptions::default();
                let mut seen = 0u16;
                while let Some(field) = map.next_key::<Field>()? {
                    if matches!(field, Field::Other) {
                        let _: checked_ignored::CheckedIgnored = map.next_value()?;
                        continue;
                    }
                    let bit = 1 << field as u16;
                    if seen & bit != 0 {
                        return Err(de::Error::duplicate_field(field.name()));
                    }
                    seen |= bit;
                    // Adding an option requires this reader to account for its field.
                    let SimOptions {
                        sandbox,
                        samples_per_class,
                        visual,
                        visual_budget,
                        stop_on_fail,
                        timeline,
                        edits,
                        hint_tier,
                    } = &mut result.options;
                    match field {
                        Field::Seed => result.seed = map.next_value()?,
                        Field::Answer => result.answer = map.next_value()?,
                        Field::Checkpoints => result.checkpoints = map.next_value()?,
                        Field::Lab => result.lab = map.next_value()?,
                        Field::Par => result.par = map.next_value()?,
                        Field::Sandbox => *sandbox = map.next_value()?,
                        Field::SamplesPerClass => *samples_per_class = map.next_value()?,
                        Field::Visual => *visual = map.next_value()?,
                        Field::VisualBudget => {
                            *visual_budget = map.next_value::<visual_budget::CheckedBudget>()?.0
                        }
                        Field::StopOnFail => *stop_on_fail = map.next_value()?,
                        Field::Timeline => *timeline = map.next_value()?,
                        Field::Edits => *edits = map.next_value()?,
                        Field::HintTier => *hint_tier = map.next_value()?,
                        Field::Other => unreachable!(),
                    }
                }
                Ok(result)
            }
        }
        deserializer.deserialize_map(OptionsVisitor)
    }
}

#[cfg(test)]
#[path = "run_options_tests.rs"]
mod tests;

#[path = "checked_ignored.rs"]
mod checked_ignored;
#[path = "visual_budget.rs"]
mod visual_budget;
