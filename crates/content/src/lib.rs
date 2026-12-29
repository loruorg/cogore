//! Shared content contracts. Rust is the source of truth for generated schemas.

/// The error for a level block that only the extended simulator module reads.
pub const EXT_MODULE_ERROR: &str = "This level needs the extended simulator module.";

/// Without the `ext` feature, a rarely used level block has no codec. Reading
/// it fails, so the core module never runs a level that it cannot simulate.
#[cfg(not(feature = "ext"))]
#[doc(hidden)]
#[macro_export]
macro_rules! ext_only {
    ($name:ident) => {
        impl serde::Serialize for $name {
            fn serialize<S: serde::Serializer>(&self, _: S) -> Result<S::Ok, S::Error> {
                Err(serde::ser::Error::custom($crate::EXT_MODULE_ERROR))
            }
        }
        impl<'de> serde::Deserialize<'de> for $name {
            fn deserialize<D: serde::Deserializer<'de>>(_: D) -> Result<Self, D::Error> {
                Err(serde::de::Error::custom($crate::EXT_MODULE_ERROR))
            }
        }
    };
}
pub mod board;
pub mod catalog;
pub mod code;
pub mod concept;
pub mod core_boss;
pub mod curriculum;
pub mod curriculum_lint;
pub mod expected;
pub mod isolation;
#[cfg(feature = "lab-codec")]
mod lab_codec;
pub mod lab_scope;
pub mod link_physics;
pub mod pack;
#[cfg(feature = "lab-codec")]
pub mod path;
#[cfg(feature = "lab-codec")]
pub mod path_pack;
pub mod physics;
pub mod placement;
pub mod replica_timing;
pub mod seed;
pub mod span;
pub mod spec;
pub mod tune_controls;
pub mod units;
pub mod validate;
#[cfg(feature = "lab-codec")]
pub mod work_queue;
#[cfg(feature = "lab-codec")]
mod work_queue_fault;
#[cfg(feature = "lab-codec")]
pub mod work_queue_v2;

pub use board::*;
pub use catalog::*;
pub use code::*;
pub use concept::{BoardPair, BoardRun, RunTarget};
pub use core_boss::*;
pub use curriculum::*;
pub use isolation::*;
pub use pack::*;
#[cfg(feature = "lab-codec")]
pub use path_pack::*;
pub use physics::*;
pub use placement::*;
pub use replica_timing::*;
pub use span::*;
pub use spec::*;
pub use tune_controls::*;
pub use units::*;
pub use validate::{ValidationError, validate_level, validate_sandbox};

mod answer_decode;
mod scalar_decode;

mod metric_encode;

mod metric_decode;
