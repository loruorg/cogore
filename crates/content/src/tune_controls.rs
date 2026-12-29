//! Authored Tune controls. Unlisted simulation settings keep their given values.
use crate::{BoardSnapshot, Connection, LevelSpec, LevelType, PartCatalog, ValidationError};
use schemars::{JsonSchema, Schema, SchemaGenerator, json_schema};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};
use ts_rs::TS;

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize, JsonSchema, TS)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct TuneControls {
    #[serde(default)]
    #[schemars(schema_with = "part_controls_schema")]
    pub parts: BTreeMap<String, Vec<String>>,
    #[serde(default)]
    #[schemars(schema_with = "connection_controls_schema")]
    pub connections: BTreeMap<String, Vec<TuneConnectionField>>,
}

#[derive(
    Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize, JsonSchema, TS,
)]
pub enum TuneConnectionField {
    #[serde(rename = "tls")]
    Tls,
    #[serde(rename = "timeoutMs")]
    TimeoutMs,
    #[serde(rename = "retries")]
    Retries,
    #[serde(rename = "backoff.kind")]
    BackoffKind,
    #[serde(rename = "backoff.baseMs")]
    BackoffBaseMs,
    #[serde(rename = "backoff.maxMs")]
    BackoffMaxMs,
    #[serde(rename = "jitter")]
    Jitter,
    #[serde(rename = "pool.maxConnections")]
    PoolMaxConnections,
    #[serde(rename = "pool.idleTimeoutMs")]
    PoolIdleTimeoutMs,
    #[serde(rename = "pool.keepAlive")]
    PoolKeepAlive,
    #[serde(rename = "cut")]
    Cut,
}
fn part_controls_schema(generator: &mut SchemaGenerator) -> Schema {
    json_schema!({"type":"object", "maxProperties":500,
        "propertyNames":crate::board::board_id_schema(generator),
        "additionalProperties":{"type":"array", "minItems":1, "maxItems":64,
            "uniqueItems":true, "items":{"type":"string", "minLength":1, "maxLength":64}}})
}
fn connection_controls_schema(generator: &mut SchemaGenerator) -> Schema {
    json_schema!({"type":"object", "maxProperties":1500,
        "propertyNames":crate::board::board_id_schema(generator),
        "additionalProperties":{"type":"array", "minItems":1, "maxItems":11,
            "uniqueItems":true, "items":{"type":"string", "enum":["tls","timeoutMs","retries",
                "backoff.kind","backoff.baseMs","backoff.maxMs","jitter",
                "pool.maxConnections","pool.idleTimeoutMs","pool.keepAlive","cut"]}}})
}

pub fn validate_tune_controls(
    level: &LevelSpec,
    catalog: &PartCatalog,
) -> Result<(), ValidationError> {
    let Some(policy) = &level.tune_controls else {
        return Ok(());
    };
    let invalid = |message| ValidationError::at("tuneControls", message);
    if level.level_type != LevelType::Tune || level.lab.is_some() {
        return Err(invalid("Tune controls require a Tune level without a lab"));
    }
    if policy.parts.len() > 500 || policy.connections.len() > 1500 {
        return Err(invalid("Too many Tune control entries"));
    }
    for (id, fields) in &policy.parts {
        let Some(part) = level.given.parts.iter().find(|part| part.id == *id) else {
            return Err(invalid("Part controls must name a given part"));
        };
        if !crate::is_valid_board_id(id)
            || fields.is_empty()
            || fields.len() > 64
            || fields.iter().collect::<BTreeSet<_>>().len() != fields.len()
            || fields.iter().any(|key| {
                key.is_empty()
                    || key.len() > 64
                    || !catalog
                        .parts
                        .get(&part.part_type)
                        .and_then(|spec| spec.props.get(key))
                        .is_some_and(|property| property.editable())
            })
        {
            return Err(invalid(
                "Part controls must list distinct editable catalog properties",
            ));
        }
    }
    for (id, fields) in &policy.connections {
        if !crate::is_valid_board_id(id)
            || !level.given.connections.iter().any(|link| link.id == *id)
            || fields.is_empty()
            || fields.len() > 11
            || fields.iter().collect::<BTreeSet<_>>().len() != fields.len()
        {
            return Err(invalid(
                "Connection controls must list distinct fields on a given connection",
            ));
        }
    }
    Ok(())
}

fn restore_field(next: &mut Connection, old: &Connection, field: TuneConnectionField) {
    match field {
        TuneConnectionField::Tls => next.tls = old.tls,
        TuneConnectionField::TimeoutMs => next.timeout_ms = old.timeout_ms,
        TuneConnectionField::Retries => next.retries = old.retries,
        TuneConnectionField::BackoffKind => next.backoff.kind = old.backoff.kind,
        TuneConnectionField::BackoffBaseMs => next.backoff.base_ms = old.backoff.base_ms,
        TuneConnectionField::BackoffMaxMs => next.backoff.max_ms = old.backoff.max_ms,
        TuneConnectionField::Jitter => next.jitter = old.jitter,
        TuneConnectionField::PoolMaxConnections => {
            next.pool.max_connections = old.pool.max_connections
        }
        TuneConnectionField::PoolIdleTimeoutMs => {
            next.pool.idle_timeout_ms = old.pool.idle_timeout_ms
        }
        TuneConnectionField::PoolKeepAlive => next.pool.keep_alive = old.pool.keep_alive,
        TuneConnectionField::Cut => next.cut = old.cut,
    }
}

/// Inputs must be canonical, with catalog defaults filled. IDs identify every
/// changed entity. Geometry is not a simulation setting; topology has its own check.
pub fn tune_control_violations(
    policy: &TuneControls,
    given: &BoardSnapshot,
    board: &BoardSnapshot,
) -> Vec<String> {
    let mut changed = BTreeSet::new();
    for old in &given.parts {
        let valid = board
            .parts
            .iter()
            .find(|part| part.id == old.id)
            .is_some_and(|part| {
                let allowed = policy.parts.get(&old.id);
                old.props.keys().chain(part.props.keys()).all(|key| {
                    allowed.is_some_and(|fields| fields.contains(key))
                        || old.props.get(key) == part.props.get(key)
                })
            });
        if !valid {
            changed.insert(old.id.clone());
        }
    }
    for old in &given.zones {
        if !board
            .zones
            .iter()
            .any(|zone| zone.id == old.id && zone.props == old.props)
        {
            changed.insert(old.id.clone());
        }
    }
    for old in &given.connections {
        let valid = board
            .connections
            .iter()
            .find(|link| link.id == old.id)
            .is_some_and(|link| {
                let mut next = link.clone();
                for field in policy.connections.get(&old.id).into_iter().flatten() {
                    restore_field(&mut next, old, *field);
                }
                next == *old
            });
        if !valid {
            changed.insert(old.id.clone());
        }
    }
    changed.into_iter().collect()
}
