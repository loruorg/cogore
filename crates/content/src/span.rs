use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use ts_rs::TS;

/// The physical range used by a level's board, units and traffic display.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize, JsonSchema, TS)]
#[serde(rename_all = "lowercase")]
pub enum Span {
    Chip,
    Node,
    Rack,
    Datacenter,
    #[default]
    Region,
    Planet,
}

impl Span {
    /// Omit the legacy default from serialized levels to keep existing hashes.
    pub fn is_region(&self) -> bool {
        *self == Self::Region
    }

    /// The fixed reference time, in integer nanoseconds.
    pub const fn reference_nanoseconds(self) -> u64 {
        match self {
            Self::Chip => 1,
            Self::Node => 100,
            Self::Rack | Self::Datacenter => 1_000,
            Self::Region | Self::Planet => 1_000_000,
        }
    }
}
