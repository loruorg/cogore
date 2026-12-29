//! The provider format is strict. Public content keeps its original schema.
use crate::Error;
use serde_json::{Map, Value, json};

pub struct StrictSchema {
    original: Value,
    wire: Value,
    validator: jsonschema::Validator,
    wire_validator: jsonschema::Validator,
}

impl StrictSchema {
    pub fn new(original: Value) -> Result<Self, Error> {
        local_only(&original)?;
        let validator = jsonschema::validator_for(&original).map_err(|_| Error::Schema)?;
        let wire = adapt(&original, 0)?;
        let wire_validator = jsonschema::validator_for(&wire).map_err(|_| Error::Schema)?;
        Ok(Self {
            original,
            wire,
            validator,
            wire_validator,
        })
    }

    pub fn wire(&self) -> &Value {
        &self.wire
    }

    /// Format trusted examples and local fixture replies using the provider schema.
    pub fn prepare(&self, value: Value) -> Result<Value, Error> {
        if !self.validator.is_valid(&value) {
            return Err(Error::Request);
        }
        let value = prepare(&self.original, value, &self.original, 0)?;
        if !self.wire_validator.is_valid(&value) {
            return Err(Error::Schema);
        }
        Ok(value)
    }

    pub fn restore(&self, value: Value) -> Result<Value, Error> {
        if !self.wire_validator.is_valid(&value) {
            return Err(Error::Response);
        }
        let value = restore(&self.original, value, &self.original, &self.wire, 0)?;
        if !self.validator.is_valid(&value) {
            return Err(Error::Response);
        }
        Ok(value)
    }
}

fn local_only(value: &Value) -> Result<(), Error> {
    match value {
        Value::Object(map) => {
            for (key, value) in map {
                if (matches!(key.as_str(), "$ref" | "$dynamicRef" | "$recursiveRef")
                    && !value.as_str().is_some_and(|v| v.starts_with('#')))
                    || key == "$id"
                {
                    return Err(Error::Schema);
                }
                local_only(value)?;
            }
        }
        Value::Array(values) => {
            for value in values {
                local_only(value)?;
            }
        }
        _ => {}
    }
    Ok(())
}

fn is_object(map: &Map<String, Value>) -> bool {
    map.get("type").is_some_and(|v| {
        v == "object"
            || v.as_array()
                .is_some_and(|types| types.iter().any(|t| t == "object"))
    }) || map.contains_key("properties")
        || map.contains_key("additionalProperties")
}

fn map_value(map: &Map<String, Value>) -> Option<Value> {
    if is_object(map)
        && map
            .get("properties")
            .is_none_or(|v| v.as_object().is_some_and(Map::is_empty))
        && map.get("additionalProperties") != Some(&Value::Bool(false))
    {
        Some(
            map.get("additionalProperties")
                .cloned()
                .unwrap_or(Value::Bool(true)),
        )
    } else {
        None
    }
}

fn mixed_fields(map: &Map<String, Value>) -> Option<&Map<String, Value>> {
    let fields = map.get("properties")?.as_object()?;
    (!fields.is_empty()
        && map
            .get("additionalProperties")
            .is_some_and(|value| value == &Value::Bool(true) || value.is_object()))
    .then_some(fields)
}

fn mixed_parts(map: &Map<String, Value>) -> (Value, Value) {
    (
        json!({"type":"object","properties":map["properties"],
            "required":map.get("required").cloned().unwrap_or_else(|| json!([])),
            "additionalProperties":false}),
        json!({"type":"object","additionalProperties":map["additionalProperties"]}),
    )
}

fn adapt(schema: &Value, depth: usize) -> Result<Value, Error> {
    if depth > 128 {
        return Err(Error::Schema);
    }
    if schema == &Value::Bool(true) || schema.as_object().is_some_and(Map::is_empty) {
        return Ok(
            json!({"type":"string","description":"A complete JSON value encoded as a string."}),
        );
    }
    let original = schema.as_object().ok_or(Error::Schema)?;
    if [
        "patternProperties",
        "unevaluatedProperties",
        "allOf",
        "not",
        "if",
        "then",
        "else",
        "$dynamicRef",
        "$recursiveRef",
        "prefixItems",
    ]
    .iter()
    .any(|k| original.contains_key(*k))
    {
        return Err(Error::Schema);
    }
    let mut out = original.clone();
    for key in [
        "$schema",
        "format",
        "default",
        "title",
        "examples",
        "deprecated",
        "readOnly",
        "writeOnly",
    ] {
        out.remove(key);
    }
    for key in ["$defs", "definitions"] {
        if let Some(defs) = out.get_mut(key) {
            for value in defs.as_object_mut().ok_or(Error::Schema)?.values_mut() {
                *value = adapt(value, depth + 1)?;
            }
        }
    }
    for key in ["anyOf", "oneOf"] {
        if let Some(choices) = out.remove(key) {
            let choices = choices
                .as_array()
                .ok_or(Error::Schema)?
                .iter()
                .map(|value| adapt(value, depth + 1))
                .collect::<Result<Vec<_>, _>>()?;
            out.insert("anyOf".into(), json!(choices));
        }
    }
    if let Some(item) = out.get_mut("items") {
        *item = adapt(item, depth + 1)?;
    }
    if mixed_fields(original).is_some() {
        let (fields, entries) = mixed_parts(original);
        let mut grouped = json!({"type":"object","properties":{
            "fields":adapt(&fields,depth+1)?,
            "entries":adapt(&entries,depth+1)?
        },"required":["fields","entries"],"additionalProperties":false});
        if original
            .get("type")
            .and_then(Value::as_array)
            .is_some_and(|types| types.iter().any(|value| value == "null"))
        {
            grouped = json!({"anyOf":[grouped,{"type":"null"}]});
        }
        for key in ["$defs", "definitions"] {
            if let Some(defs) = out.remove(key) {
                grouped[key] = defs;
            }
        }
        return Ok(grouped);
    }
    if let Some(value) = map_value(original) {
        let item = json!({"type":"object","properties":{"key":{"type":"string"},"value":adapt(&value,depth+1)?},"required":["key","value"],"additionalProperties":false});
        let mut entries = json!({"type":"array","description":"Map entries. Each key must be unique.","items":item});
        for (source, target) in [("minProperties", "minItems"), ("maxProperties", "maxItems")] {
            if let Some(value) = original.get(source) {
                entries[target] = value.clone();
            }
        }
        if original
            .get("type")
            .and_then(Value::as_array)
            .is_some_and(|types| types.iter().any(|v| v == "null"))
        {
            entries = json!({"anyOf":[entries,{"type":"null"}]});
        }
        for key in ["$defs", "definitions"] {
            if let Some(defs) = out.remove(key) {
                entries[key] = defs;
            }
        }
        return Ok(entries);
    }
    if is_object(original) {
        let required = original.get("required").and_then(Value::as_array);
        let mut properties = original
            .get("properties")
            .and_then(Value::as_object)
            .cloned()
            .unwrap_or_default();
        for (name, value) in &mut properties {
            let adapted = adapt(value, depth + 1)?;
            *value =
                if required.is_some_and(|keys| keys.iter().any(|key| key.as_str() == Some(name))) {
                    adapted
                } else {
                    json!({"anyOf":[adapted,{"type":"null"}]})
                };
        }
        out.insert(
            "required".into(),
            json!(properties.keys().collect::<Vec<_>>()),
        );
        out.insert("properties".into(), Value::Object(properties));
        out.insert("additionalProperties".into(), Value::Bool(false));
    }
    Ok(Value::Object(out))
}

fn branch_matches(branch: &Value, value: &Value, wire: &Value) -> Result<bool, Error> {
    let mut adapted = adapt(branch, 0)?;
    for key in ["$defs", "definitions"] {
        if let Some(defs) = wire.get(key) {
            adapted[key] = defs.clone();
        }
    }
    Ok(jsonschema::validator_for(&adapted)
        .map_err(|_| Error::Schema)?
        .is_valid(value))
}

fn restore(
    schema: &Value,
    value: Value,
    original: &Value,
    wire: &Value,
    depth: usize,
) -> Result<Value, Error> {
    if depth > 128 {
        return Err(Error::Response);
    }
    if schema == &Value::Bool(true) || schema.as_object().is_some_and(Map::is_empty) {
        return serde_json::from_str(value.as_str().ok_or(Error::Response)?)
            .map_err(|_| Error::Response);
    }
    let map = schema.as_object().ok_or(Error::Schema)?;
    if let Some(reference) = map.get("$ref").and_then(Value::as_str) {
        let schema = original
            .pointer(reference.strip_prefix('#').ok_or(Error::Schema)?)
            .ok_or(Error::Schema)?;
        return restore(schema, value, original, wire, depth + 1);
    }
    for key in ["anyOf", "oneOf"] {
        if let Some(branches) = map.get(key).and_then(Value::as_array) {
            for branch in branches {
                if branch_matches(branch, &value, wire)? {
                    return restore(branch, value, original, wire, depth + 1);
                }
            }
            return Err(Error::Response);
        }
    }
    if value.is_null() {
        return Ok(value);
    }
    if let Some(fields) = mixed_fields(map) {
        let (field_schema, entry_schema) = mixed_parts(map);
        let mut grouped = value.as_object().ok_or(Error::Response)?.clone();
        let fixed = restore(
            &field_schema,
            grouped.remove("fields").ok_or(Error::Response)?,
            original,
            wire,
            depth + 1,
        )?;
        let extra = restore(
            &entry_schema,
            grouped.remove("entries").ok_or(Error::Response)?,
            original,
            wire,
            depth + 1,
        )?;
        if !grouped.is_empty() {
            return Err(Error::Response);
        }
        let mut result = fixed.as_object().ok_or(Error::Response)?.clone();
        for (key, value) in extra.as_object().ok_or(Error::Response)? {
            if fields.contains_key(key) || result.insert(key.clone(), value.clone()).is_some() {
                return Err(Error::Response);
            }
        }
        return Ok(Value::Object(result));
    }
    if let Some(item_schema) = map_value(map) {
        let mut restored = Map::new();
        for mut entry in value.as_array().ok_or(Error::Response)?.clone() {
            let key = entry["key"].as_str().ok_or(Error::Response)?.to_owned();
            let value = restore(
                &item_schema,
                entry["value"].take(),
                original,
                wire,
                depth + 1,
            )?;
            if restored.insert(key, value).is_some() {
                return Err(Error::Response);
            }
        }
        return Ok(Value::Object(restored));
    }
    match value {
        Value::Object(mut values) if is_object(map) => {
            let required = map.get("required").and_then(Value::as_array);
            if let Some(properties) = map.get("properties").and_then(Value::as_object) {
                for (key, schema) in properties {
                    if let Some(value) = values.remove(key) {
                        if value.is_null()
                            && !required.is_some_and(|keys| keys.iter().any(|k| k == key))
                            && !branch_matches(schema, &value, wire)?
                        {
                            continue;
                        }
                        values.insert(
                            key.clone(),
                            restore(schema, value, original, wire, depth + 1)?,
                        );
                    }
                }
            }
            Ok(Value::Object(values))
        }
        Value::Array(values) if map.contains_key("items") => Ok(Value::Array(
            values
                .into_iter()
                .map(|v| restore(&map["items"], v, original, wire, depth + 1))
                .collect::<Result<_, _>>()?,
        )),
        value => Ok(value),
    }
}

fn prepare(schema: &Value, value: Value, root: &Value, depth: usize) -> Result<Value, Error> {
    if depth > 128 {
        return Err(Error::Request);
    }
    if schema == &Value::Bool(true) || schema.as_object().is_some_and(Map::is_empty) {
        return Ok(Value::String(value.to_string()));
    }
    let map = schema.as_object().ok_or(Error::Schema)?;
    if let Some(reference) = map.get("$ref").and_then(Value::as_str) {
        return prepare(
            root.pointer(reference.strip_prefix('#').ok_or(Error::Schema)?)
                .ok_or(Error::Schema)?,
            value,
            root,
            depth + 1,
        );
    }
    for key in ["anyOf", "oneOf"] {
        if let Some(branches) = map.get(key).and_then(Value::as_array) {
            for branch in branches {
                let mut resolved = branch.clone();
                for key in ["$defs", "definitions"] {
                    if let Some(defs) = root.get(key) {
                        resolved[key] = defs.clone();
                    }
                }
                if jsonschema::validator_for(&resolved)
                    .map_err(|_| Error::Schema)?
                    .is_valid(&value)
                {
                    return prepare(branch, value, root, depth + 1);
                }
            }
            return Err(Error::Request);
        }
    }
    if value.is_null() {
        return Ok(value);
    }
    if let Some(fields) = mixed_fields(map) {
        let (field_schema, entry_schema) = mixed_parts(map);
        let mut fixed = Map::new();
        let mut extra = Map::new();
        for (key, value) in value.as_object().ok_or(Error::Request)? {
            if fields.contains_key(key) {
                fixed.insert(key.clone(), value.clone());
            } else {
                extra.insert(key.clone(), value.clone());
            }
        }
        return Ok(json!({
            "fields":prepare(&field_schema,Value::Object(fixed),root,depth+1)?,
            "entries":prepare(&entry_schema,Value::Object(extra),root,depth+1)?
        }));
    }
    if let Some(item) = map_value(map) {
        let entries = value
            .as_object()
            .ok_or(Error::Request)?
            .iter()
            .map(|(key, value)| {
                Ok(json!({"key":key,"value":prepare(&item,value.clone(),root,depth+1)?}))
            })
            .collect::<Result<Vec<_>, Error>>()?;
        return Ok(Value::Array(entries));
    }
    match value {
        Value::Object(mut values) if is_object(map) => {
            if let Some(properties) = map.get("properties").and_then(Value::as_object) {
                for (key, schema) in properties {
                    let value = match values.remove(key) {
                        Some(value) => prepare(schema, value, root, depth + 1)?,
                        None => Value::Null,
                    };
                    values.insert(key.clone(), value);
                }
            }
            Ok(Value::Object(values))
        }
        Value::Array(values) if map.contains_key("items") => Ok(Value::Array(
            values
                .into_iter()
                .map(|v| prepare(&map["items"], v, root, depth + 1))
                .collect::<Result<_, _>>()?,
        )),
        value => Ok(value),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn check(value: &Value) {
        if let Some(map) = value.as_object() {
            assert!(!map.contains_key("format") && !map.contains_key("default"));
            if is_object(map) {
                assert_eq!(map["additionalProperties"], false);
                let properties = map["properties"].as_object().unwrap();
                let required = map["required"].as_array().unwrap();
                assert_eq!(required.len(), properties.len());
                assert!(properties.keys().all(|k| required.contains(&json!(k))));
            }
            for child in map.values() {
                check(child);
            }
        } else if let Some(values) = value.as_array() {
            for child in values {
                check(child);
            }
        }
    }

    #[test]
    fn current_content_schemas_have_closed_required_objects() {
        for source in [
            include_str!("../../../packages/schema/generated/level.schema.json"),
            include_str!("../../../packages/schema/generated/board.schema.json"),
        ] {
            let schema = StrictSchema::new(serde_json::from_str(source).unwrap()).unwrap();
            check(schema.wire());
        }
    }

    #[test]
    fn optional_values_maps_and_local_references_restore_without_data_loss() {
        let schema = StrictSchema::new(json!({"type":"object","properties":{"name":{"type":"string","default":"default"},"labels":{"type":"object","additionalProperties":{"$ref":"#/$defs/label"}},"value":{"oneOf":[{"type":"string"},{"type":"number","format":"double"}]}},"required":["labels","value"],"additionalProperties":false,"$defs":{"label":{"type":"string","minLength":1}}})).unwrap();
        check(schema.wire());
        let value = json!({"labels":{"en":"Cache","ja":"キャッシュ"},"value":3});
        assert_eq!(
            schema
                .restore(schema.prepare(value.clone()).unwrap())
                .unwrap(),
            value
        );
        assert_eq!(schema.restore(json!({"name":null,"labels":[{"key":"en","value":"Cache"},{"key":"ja","value":"キャッシュ"}],"value":3})).unwrap(), json!({"labels":{"en":"Cache","ja":"キャッシュ"},"value":3}));
        for value in [
            json!({"name":null,"labels":[{"key":"a","value":"x"},{"key":"a","value":"y"}],"value":3}),
            json!({"name":null,"labels":[{"key":"a","value":""}],"value":3}),
            json!({"labels":[],"value":3}),
            json!({"name":null,"labels":[],"value":3,"extra":true}),
        ] {
            assert!(schema.restore(value).is_err());
        }
    }

    #[test]
    fn mixed_objects_keep_fixed_rules_and_dynamic_keys() {
        let schema = StrictSchema::new(json!({
            "type":"object",
            "properties":{"region":{"$ref":"#/$defs/region"},"memo":{"type":["string","null"]}},
            "required":["region","memo"],"minProperties":3,"maxProperties":4,
            "additionalProperties":{"type":"number"},
            "$defs":{"region":{"type":"string","enum":["east","west"]}}
        }))
        .unwrap();
        check(schema.wire());
        let original = json!({"region":"east","memo":null,"fields":3,"requests":2});
        let wire = schema.prepare(original.clone()).unwrap();
        assert_eq!(wire["fields"], json!({"region":"east","memo":null}));
        assert_eq!(wire["entries"].as_array().unwrap().len(), 2);
        assert_eq!(schema.restore(wire.clone()).unwrap(), original);
        assert!(
            schema
                .prepare(json!({"region":"other","memo":null,"requests":2}))
                .is_err()
        );
        assert!(
            schema
                .prepare(json!({"region":"east","memo":null}))
                .is_err()
        );
        for mode in 0..6 {
            let mut invalid = wire.clone();
            match mode {
                0 => invalid["fields"]["region"] = json!("other"),
                1 => {
                    invalid["fields"].as_object_mut().unwrap().remove("region");
                }
                2 => invalid["entries"] = json!([{"key":"region","value":3}]),
                3 => {
                    invalid["entries"] =
                        json!([{"key":"requests","value":1},{"key":"requests","value":2}])
                }
                4 => invalid["entries"] = json!([]),
                _ => {
                    invalid["entries"] =
                        json!([{"key":"a","value":1},{"key":"b","value":2},{"key":"c","value":3}])
                }
            }
            assert!(schema.restore(invalid).is_err(), "case {mode}");
        }
    }

    #[test]
    fn mixed_objects_keep_null_and_untyped_json_values() {
        let schema = StrictSchema::new(json!({
            "type":["object","null"],
            "properties":{"region":{"type":"string","enum":["east"]}},
            "additionalProperties":true
        }))
        .unwrap();
        check(schema.wire());
        for original in [
            Value::Null,
            json!({}),
            json!({"region":"east","entries":{"items":[null,3,true]},"fields":"text"}),
        ] {
            let wire = schema.prepare(original.clone()).unwrap();
            assert_eq!(schema.restore(wire).unwrap(), original);
        }
    }

    #[test]
    fn real_board_schema_preserves_region_and_dynamic_part_settings() {
        let schema = StrictSchema::new(
            serde_json::from_str(include_str!(
                "../../../packages/schema/generated/board.schema.json"
            ))
            .unwrap(),
        )
        .unwrap();
        let original = json!({"schema":1,"catalogVersion":"1","priceTable":"test",
            "parts":[{"id":"cache-a","type":"cache.redis","x":2,"y":3,
                "props":{"region":"eu-central","replicas":2,"enabled":true}}],
            "connections":[],"zones":[]});
        let wire = schema.prepare(original.clone()).unwrap();
        let restored = schema.restore(wire).unwrap();
        assert_eq!(restored["parts"][0]["props"], original["parts"][0]["props"]);
        let mut invalid = original;
        invalid["parts"][0]["props"]["region"] = json!("unknown-region");
        assert!(schema.prepare(invalid).is_err());
    }

    #[test]
    fn schemas_cannot_read_files_or_network() {
        for value in [
            json!({"$ref":"file:///etc/passwd"}),
            json!({"items":{"$ref":"https://example.test/schema"}}),
            json!({"$id":"https://example.test/schema","type":"string"}),
        ] {
            assert!(StrictSchema::new(value).is_err());
        }
    }
}
