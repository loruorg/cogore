//! Fixed per-replica apply delays in seconds. The primary applies locally.
use crate::{BoardSnapshot, LevelSpec, LevelType, PartCatalog, ValidationError};
use schemars::{JsonSchema, Schema, SchemaGenerator, json_schema};
#[cfg(feature = "ext")]
use serde::{Deserialize, Serialize};
use ts_rs::TS;

#[derive(Clone, Debug, PartialEq, JsonSchema, TS)]
#[cfg_attr(feature = "ext", derive(Serialize, Deserialize))]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ReplicaTiming {
    #[schemars(schema_with = "apply_delays_schema")]
    pub apply_delay_seconds: Vec<f64>,
}
fn apply_delays_schema(_: &mut SchemaGenerator) -> Schema {
    json_schema!({"type":"array", "minItems":1, "maxItems":100,
        "items":{"type":"number", "minimum":0, "maximum":3600}})
}
pub fn replication_timing_schema(generator: &mut SchemaGenerator) -> Schema {
    json_schema!({"type":"object", "maxProperties":500,
        "propertyNames":crate::board::board_id_schema(generator),
        "additionalProperties": generator.subschema_for::<ReplicaTiming>()})
}
pub fn validate_replication_timing(
    level: &LevelSpec,
    catalog: &PartCatalog,
) -> Result<(), ValidationError> {
    if level.replication_timing.is_empty() {
        return Ok(());
    }
    let invalid = |message| ValidationError::at("replicationTiming", message);
    if !matches!(
        level.level_type,
        LevelType::Build | LevelType::Fix | LevelType::Tune
    ) || level.lab.is_some()
    {
        return Err(invalid(
            "Replica timing requires a Build, Fix, or Tune level without a lab",
        ));
    }
    if level.replication_timing.len() > 500 {
        return Err(invalid("Too many replica timing entries"));
    }
    let given = crate::canonicalize(&level.given, catalog)?;
    for (id, timing) in &level.replication_timing {
        let Some(part) = given.parts.iter().find(|part| {
            part.id == *id
                && catalog.parts.get(&part.part_type).is_some_and(|spec| {
                    matches!(
                        spec.behaviour,
                        crate::BehaviourKind::SqlDb | crate::BehaviourKind::KvDb
                    )
                })
        }) else {
            return Err(invalid("Replica timing must name a given database group"));
        };
        let replicas = part
            .props
            .get("replicas")
            .and_then(crate::PropertyValue::number)
            .unwrap_or(1.0);
        if !crate::is_valid_board_id(id)
            || !(1..=100).contains(&timing.apply_delay_seconds.len())
            || timing.apply_delay_seconds.len() as f64 != replicas
            || timing
                .apply_delay_seconds
                .iter()
                .any(|delay| !delay.is_finite() || !(0.0..=3600.0).contains(delay))
        {
            return Err(invalid(
                "Use one finite delay from 0 to 3600 seconds for each given replica",
            ));
        }
    }
    Ok(())
}
/// The authored timing array belongs to this exact group and fixed population.
pub fn replication_timing_violations(
    level: &LevelSpec,
    given: &BoardSnapshot,
    board: &BoardSnapshot,
) -> Vec<String> {
    level
        .replication_timing
        .keys()
        .filter(|id| {
            let old = given.parts.iter().find(|part| part.id == **id);
            let new = board.parts.iter().find(|part| part.id == **id);
            !old.zip(new).is_some_and(|(old, new)| {
                old.part_type == new.part_type
                    && old.props.get("replicas") == new.props.get("replicas")
            })
        })
        .cloned()
        .collect()
}
#[cfg(not(feature = "ext"))]
crate::ext_only!(ReplicaTiming);
