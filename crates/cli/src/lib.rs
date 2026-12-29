pub mod build;
pub mod challenge;
pub mod code;
pub mod concepts;
pub mod core_boss;
pub mod expected;
pub mod lint_curriculum;
pub mod math;
pub mod path_pack;
pub mod preview;
pub mod release;
pub mod source;
pub mod text;
pub mod translate;
pub mod verify;

#[cfg(test)]
#[path = "../tests/support/work_queue_v1_source.rs"]
mod v1_fixture;

pub type Result<T> = std::result::Result<T, Box<dyn std::error::Error + Send + Sync>>;
