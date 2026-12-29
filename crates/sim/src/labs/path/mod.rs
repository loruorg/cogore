//! Checked Path sessions. Deployment records supply all source and module authority.
mod alpha_cost;
mod answer;
mod answer_measure;
mod bind_board;
mod build_choice;
mod cache_line;
mod choice_sources;
mod compile_bulk;
mod compile_design;
mod compile_frames;
mod compile_geometry;
mod compile_resources;
mod fork;
mod grade;
mod header;
pub use grade::PathGrade;
mod host;
mod identity;
mod input;
mod loader;
mod output;
mod part_map;
mod project_alpha;
mod project_frames;
mod request;
mod runtime_alpha;
mod runtime_frames;
mod scenario;
mod scenario_grade;
mod training;

use cogore_content::path::*;
use compile_geometry as geometry;

// Use the same private source checks as the isolated compiler tests.
#[path = "../../../../content/src/path/validate_controls.rs"]
mod controls;
#[path = "../../../../content/src/path/validate_graph.rs"]
mod graph;
#[path = "../../../../content/src/path/validate_workload.rs"]
mod workload;

mod native;
pub use native::{
    CheckedPathGradeHost, CheckedPathPack, CheckedPathSession, PathDeployment, PathRunDetail,
};
