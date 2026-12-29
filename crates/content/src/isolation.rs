//! Fixed traffic obligations for separate Service worker pools.
use crate::{LevelSpec, LevelType, ValidationError};
use schemars::{JsonSchema, Schema, SchemaGenerator, json_schema};
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;
use ts_rs::TS;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema, TS)]
#[serde(rename_all = "camelCase")]
pub enum IsolationResource {
    ServiceWorkerPool,
}

#[derive(Clone, Debug, PartialEq, Eq, JsonSchema, TS)]
#[cfg_attr(feature = "ext", derive(Serialize, Deserialize))]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct IsolationRule {
    #[schemars(schema_with = "class_pair_schema")]
    pub classes: [String; 2],
    pub resource: IsolationResource,
}

fn class_pair_schema(_: &mut SchemaGenerator) -> Schema {
    json_schema!({"type":"array", "minItems":2, "maxItems":2, "uniqueItems":true,
        "items":{"type":"string", "minLength":1, "maxLength":64,
            "pattern":"^[a-z0-9](?:[a-z0-9-]*[a-z0-9])?$(?![\\s\\S])"}})
}

pub fn validate_isolation_rules(level: &LevelSpec) -> Result<(), ValidationError> {
    if level.isolation_rules.is_empty() {
        return Ok(());
    }
    let invalid = |message| ValidationError::at("isolationRules", message);
    if !matches!(
        level.level_type,
        LevelType::Build | LevelType::Fix | LevelType::Tune | LevelType::Survive
    ) || level.lab.is_some()
    {
        return Err(invalid(
            "Worker isolation requires Build, Fix, Tune, or Survive without a lab",
        ));
    }
    if level.isolation_rules.len() > 6 {
        return Err(invalid("Use at most six worker isolation rules"));
    }
    let mut pairs = BTreeSet::new();
    for rule in &level.isolation_rules {
        for id in &rule.classes {
            if id.is_empty()
                || id.len() > 64
                || id.starts_with('-')
                || id.ends_with('-')
                || !id
                    .bytes()
                    .all(|byte| byte.is_ascii_lowercase() || byte.is_ascii_digit() || byte == b'-')
                || !level.traffic.classes.iter().any(|class| class.id == *id)
            {
                return Err(invalid(
                    "Worker isolation must name existing class IDs of 1 to 64 characters",
                ));
            }
        }
        let mut pair = [rule.classes[0].as_str(), rule.classes[1].as_str()];
        pair.sort_unstable();
        if pair[0] == pair[1] || !pairs.insert(pair) {
            return Err(invalid(
                "Use different classes and unique unordered isolation pairs",
            ));
        }
    }
    Ok(())
}
#[cfg(not(feature = "ext"))]
crate::ext_only!(IsolationRule);
