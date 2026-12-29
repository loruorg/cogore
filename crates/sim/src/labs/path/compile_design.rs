//! Private selected-design assembly. No runtime or public identity is issued here.
use super::{
    bind_board::{
        CheckedPathDesign, TrustedPathLevel, check_compiled_bindings, prepare_fixed_board,
    },
    compile_bulk::{CompiledBulkSets, compile_bulk},
    compile_frames::{CompiledFrameSets, compile_frames},
    compile_geometry::{CompiledGeometrySet, compile_geometry},
    compile_resources::{CompiledResources, compile_resources},
    controls, graph, workload,
};
use cogore_content::{BoardSnapshot, PhysicsCatalog, path::*};
use std::collections::BTreeMap;

#[derive(Debug)]
enum DesignInput {
    #[cfg(test)]
    #[allow(dead_code, reason = "Used by external Path source tests.")]
    Abstract {
        source: Box<PathSpec>,
        resolved: Box<PathSpec>,
    },
    FixedBoard(Box<CheckedPathDesign>),
}
impl DesignInput {
    fn source(&self) -> &PathSpec {
        match self {
            #[cfg(test)]
            Self::Abstract { source, .. } => source,
            Self::FixedBoard(checked) => checked.prepared().source(),
        }
    }
    fn resolved(&self) -> &PathSpec {
        match self {
            #[cfg(test)]
            Self::Abstract { resolved, .. } => resolved,
            Self::FixedBoard(checked) => checked.prepared().resolved(),
        }
    }
}

#[derive(Debug)]
pub(super) enum WorkPlan {
    Frames(CompiledFrameSets),
    Bulk(CompiledBulkSets),
}

/// Owns one complete static design. Fields cannot be filled from separate products.
#[derive(Debug)]
pub(super) struct CompiledDesign {
    input: DesignInput,
    selection: PathSelection,
    geometry: CompiledGeometrySet,
    resources: CompiledResources,
    work: WorkPlan,
    /// Round D1: the resolved spec before a training run kept only the slots
    /// of its workload. The scenario grade reads every collective slot here.
    #[allow(
        dead_code,
        reason = "Some source tests compile this file without the grade."
    )]
    scenario_view: Option<Box<PathSpec>>,
}
impl CompiledDesign {
    pub fn source(&self) -> &PathSpec {
        self.input.source()
    }
    pub fn resolved(&self) -> &PathSpec {
        self.input.resolved()
    }
    /// The resolved spec with all slot bindings (the same as `resolved` when
    /// no binding was removed).
    #[allow(
        dead_code,
        reason = "Some source tests compile this file without the grade."
    )]
    pub fn scenario_spec(&self) -> &PathSpec {
        self.scenario_view
            .as_deref()
            .unwrap_or_else(|| self.input.resolved())
    }
    pub fn selection(&self) -> &PathSelection {
        &self.selection
    }
    pub fn board(&self) -> Option<&BoardSnapshot> {
        match &self.input {
            #[cfg(test)]
            DesignInput::Abstract { .. } => None,
            DesignInput::FixedBoard(checked) => Some(checked.prepared().board()),
        }
    }
    pub fn board_binding(&self) -> Option<(&PhysicsVersion, &str, &str)> {
        match &self.input {
            #[cfg(test)]
            DesignInput::Abstract { .. } => None,
            DesignInput::FixedBoard(checked) => Some(checked.prepared().binding_identity()),
        }
    }
    pub fn geometry(&self) -> &CompiledGeometrySet {
        &self.geometry
    }
    pub fn resources(&self) -> &CompiledResources {
        &self.resources
    }
    pub fn work_plan(&self) -> &WorkPlan {
        &self.work
    }
}

fn validate(spec: &PathSpec, physics: &PhysicsCatalog) -> Result<(), PathError> {
    spec.validate_shape()?;
    graph::validate_graph(spec, physics)?;
    workload::validate_workload(spec, physics)?;
    controls::validate_controls(spec, physics)
}

#[cfg(test)]
#[allow(dead_code, reason = "Used by external Path source tests.")]
fn no_board_bindings(spec: &PathSpec) -> Result<(), PathError> {
    for (at, node) in spec.nodes.iter().enumerate() {
        if node.board_part_id.is_some() {
            return Err(PathError::at(
                format!("nodes[{at}].boardPartId"),
                "An abstract design cannot contain a board part binding.",
            ));
        }
    }
    for (at, segment) in spec.segments.iter().enumerate() {
        if matches!(
            segment,
            PathSegment::Wire {
                board_connection_id: Some(_),
                ..
            } | PathSegment::Bus {
                board_connection_id: Some(_),
                ..
            }
        ) {
            return Err(PathError::at(
                format!("segments[{at}].boardConnectionId"),
                "An abstract design cannot contain a board connection binding.",
            ));
        }
    }
    Ok(())
}

fn finish(
    input: DesignInput,
    selection: &PathSelection,
    geometry: CompiledGeometrySet,
    physics: &PhysicsCatalog,
    scenario_view: Option<Box<PathSpec>>,
) -> Result<CompiledDesign, PathError> {
    let spec = input.resolved();
    let resources = compile_resources(spec, physics)?;
    let work = match &spec.workload {
        PathWorkload::OneWay { .. } | PathWorkload::Rtt { .. } | PathWorkload::Burst { .. } => {
            WorkPlan::Frames(compile_frames(spec, &resources, &geometry)?)
        }
        PathWorkload::AllReduce { .. }
        | PathWorkload::AllGather { .. }
        | PathWorkload::ReduceScatter { .. }
        | PathWorkload::Pipeline { .. } => {
            WorkPlan::Bulk(compile_bulk(spec, physics, &resources, &geometry)?)
        }
    };
    // Publish one complete value only after every selected stage has succeeded.
    Ok(CompiledDesign {
        input,
        selection: selection.clone(),
        geometry,
        resources,
        work,
        scenario_view,
    })
}

/// Explicit abstract authority. A missing board/policy never selects this mode.
#[cfg(test)]
#[allow(dead_code, reason = "Used by external Path source tests.")]
pub(super) fn compile_abstract_design(
    source: &PathSpec,
    selection: &PathSelection,
    trusted_physics: &PhysicsCatalog,
) -> Result<CompiledDesign, PathError> {
    source.validate_shape()?;
    no_board_bindings(source)?;
    validate(source, trusted_physics)?;
    let resolved = controls::select_controls(source, selection, trusted_physics)?;
    validate(&resolved, trusted_physics)?;
    let geometry = compile_geometry(&resolved, trusted_physics, &BTreeMap::new())?;
    let input = DesignInput::Abstract {
        source: Box::new(source.clone()),
        resolved: Box::new(resolved),
    };
    finish(input, selection, geometry, trusted_physics, None)
}

/// Fixed authority owns its catalog. Callers cannot supply independent products.
pub(super) fn compile_fixed_board_design(
    level: &TrustedPathLevel,
    board: &BoardSnapshot,
    selection: &PathSelection,
) -> Result<CompiledDesign, PathError> {
    compile_fixed_board_design_with(level, board, selection, |_| Ok(()))
}

/// Round C1 scenario runs edit the selected spec (slot routes or the training
/// collective) before the same complete validation and compilation.
pub(super) fn compile_fixed_board_design_with(
    level: &TrustedPathLevel,
    board: &BoardSnapshot,
    selection: &PathSelection,
    edit: impl FnOnce(&mut PathSpec) -> Result<(), PathError>,
) -> Result<CompiledDesign, PathError> {
    let physics = level.physics();
    let mut prepared = prepare_fixed_board(level, board, selection)?;
    edit(prepared.resolved_mut())?;
    let scenario_view = keep_workload_slots(prepared.resolved_mut());
    validate(prepared.source(), physics)?;
    validate(prepared.resolved(), physics)?;
    let geometry = compile_geometry(prepared.resolved(), physics, &BTreeMap::new())?;
    let checked = check_compiled_bindings(prepared, &geometry)?;
    finish(
        DesignInput::FixedBoard(Box::new(checked)),
        selection,
        geometry,
        physics,
        scenario_view,
    )
}

/// Round D1: a training source can bind the slots of all its collectives. One
/// run binds only the slots of its own workload. Returns the full spec when a
/// binding was removed (no change and no copy for any other spec).
fn keep_workload_slots(spec: &mut PathSpec) -> Option<Box<PathSpec>> {
    spec.scenario.as_ref()?.training.as_ref()?;
    let used: std::collections::BTreeSet<PathId> = workload_slots(&spec.workload)
        .into_iter()
        .cloned()
        .collect();
    if spec
        .path_sets
        .iter()
        .flat_map(|set| &set.bindings)
        .all(|binding| used.contains(&binding.slot))
    {
        return None;
    }
    let full = Box::new(spec.clone());
    for set in &mut spec.path_sets {
        set.bindings.retain(|binding| used.contains(&binding.slot));
    }
    Some(full)
}
