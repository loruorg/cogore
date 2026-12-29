//! Small part scope table. Core validation does not need the lazy lab codec.
#[cfg(feature = "lab-codec")]
use crate::LabSpec;
use crate::{BoardSnapshot, LevelSpec, validate::ValidationError};
use schemars::JsonSchema;
use serde::Serialize;
use ts_rs::TS;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, JsonSchema, TS)]
#[serde(rename_all = "camelCase")]
pub enum LabPartScope {
    WorkQueueV1,
    WorkQueueV2,
    Path,
}

/// The generator uses this exact table for the browser add tray.
pub const LAB_ONLY_PARTS: [(&str, LabPartScope); 27] = [
    ("queue.work", LabPartScope::WorkQueueV1),
    ("queue.producer", LabPartScope::WorkQueueV2),
    ("queue.worker", LabPartScope::WorkQueueV2),
    ("queue.inbox", LabPartScope::WorkQueueV2),
    ("queue.dispatcher", LabPartScope::WorkQueueV2),
    ("queue.records", LabPartScope::WorkQueueV2),
    ("queue.timer", LabPartScope::WorkQueueV2),
    ("geo.city", LabPartScope::Path),
    ("geo.ground", LabPartScope::Path),
    ("geo.landing", LabPartScope::Path),
    ("geo.sat", LabPartScope::Path),
    ("geo.tower", LabPartScope::Path),
    ("hw.core", LabPartScope::Path),
    ("hw.dram", LabPartScope::Path),
    ("hw.gpu.h100", LabPartScope::Path),
    ("hw.l1", LabPartScope::Path),
    ("hw.l2", LabPartScope::Path),
    ("hw.l3", LabPartScope::Path),
    ("hw.nic", LabPartScope::Path),
    ("hw.numa", LabPartScope::Path),
    ("hw.nvme", LabPartScope::Path),
    ("hw.pcie", LabPartScope::Path),
    ("net.ib.ndr", LabPartScope::Path),
    ("net.nvswitch", LabPartScope::Path),
    ("net.switch.leaf", LabPartScope::Path),
    ("net.switch.spine", LabPartScope::Path),
    ("net.switch.tor", LabPartScope::Path),
];

pub fn lab_part_scope(part_type: &str) -> Option<LabPartScope> {
    LAB_ONLY_PARTS
        .iter()
        .find_map(|(id, scope)| (*id == part_type).then_some(*scope))
}

pub fn trusted_lab_part_scope(level: &LevelSpec) -> Option<LabPartScope> {
    match level.lab.as_ref() {
        #[cfg(feature = "lab-codec")]
        Some(LabSpec::WorkQueue { .. }) => Some(LabPartScope::WorkQueueV1),
        #[cfg(feature = "lab-codec")]
        Some(LabSpec::WorkQueueV2 { .. }) => Some(LabPartScope::WorkQueueV2),
        #[cfg(feature = "lab-codec")]
        Some(LabSpec::Path { .. }) => Some(LabPartScope::Path),
        _ => None,
    }
}

/// Call this before fluid execution, including free-board and imported boards.
/// Only the trusted level may select a lab scope. SimInput.lab is not used.
pub fn validate_lab_part_scope(
    level: &LevelSpec,
    board: &BoardSnapshot,
) -> Result<(), ValidationError> {
    let scope = trusted_lab_part_scope(level);
    for part in &board.parts {
        if let Some(required) = lab_part_scope(&part.part_type)
            && Some(required) != scope
        {
            return Err(ValidationError::at(
                "board.parts",
                &format!("{} requires its own lab source.", part.part_type),
            ));
        }
    }
    for zone in &board.zones {
        if zone.zone_type == crate::ZoneType::Host
            && zone
                .props
                .get("priceItem")
                .and_then(crate::PropertyValue::text)
                .is_some_and(|id| lab_part_scope(id) == Some(LabPartScope::Path))
        {
            return Err(ValidationError::at(
                "board.zones",
                "A Path part cannot be a host price item.",
            ));
        }
    }
    Ok(())
}

/// V2 endpoints are protected source anchors, not addable design parts.
pub fn lab_part_addable(scope: LabPartScope, part_type: &str) -> bool {
    match scope {
        LabPartScope::Path => false,
        LabPartScope::WorkQueueV1 => part_type == "queue.work",
        LabPartScope::WorkQueueV2 => matches!(
            part_type,
            "queue.dispatcher" | "queue.records" | "queue.timer"
        ),
    }
}
