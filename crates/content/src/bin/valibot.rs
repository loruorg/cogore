use serde_json::Value;
use std::{collections::BTreeMap, fs, path::Path};

fn quoted(value: &str) -> String {
    serde_json::to_string(value).expect("JSON string")
}
fn literal(value: &Value) -> String {
    serde_json::to_string(value).expect("JSON literal")
}
fn list(values: &[String]) -> String {
    format!("[{}]", values.join(", "))
}
fn union(values: Vec<String>) -> String {
    if values.len() == 1 {
        values[0].clone()
    } else {
        format!("v.union({})", list(&values))
    }
}
fn optional(schema: &Value, inner: String) -> String {
    if let Some(default) = schema.get("default") {
        format!("v.optional({inner}, () => ({}))", literal(default))
    } else {
        format!("v.optional({inner})")
    }
}

// Set identity is valid only for scalar items, including referenced enums.
fn primitive_items(
    schema: &Value,
    definitions: &BTreeMap<String, Value>,
    visiting: &mut std::collections::BTreeSet<String>,
) -> bool {
    if let Some(reference) = schema.get("$ref").and_then(Value::as_str) {
        let Some(name) = reference.strip_prefix("#/$defs/") else {
            return false;
        };
        if !visiting.insert(name.to_owned()) {
            return false;
        }
        return definitions
            .get(name)
            .is_some_and(|value| primitive_items(value, definitions, visiting));
    }
    matches!(
        schema.get("type").and_then(Value::as_str),
        Some("string" | "number" | "integer" | "boolean" | "null")
    )
}

fn expression(schema: &Value, definitions: &BTreeMap<String, Value>) -> Result<String, String> {
    let base = inner_expression(schema, definitions)?;
    let mut checks = Vec::new();
    if schema.get("x-rejectNegativeZero") == Some(&Value::Bool(true)) {
        checks.push(
            "v.check((value) => !Object.is(value, -0), 'Negative zero is not permitted')"
                .to_owned(),
        );
    }
    if let Some(field) = schema.get("x-uniqueBy") {
        let field = quoted(field.as_str().ok_or("x-uniqueBy needs a field name")?);
        checks.push(format!("v.check((values) => new Set(values.map((value) => (value as Record<string, unknown>)[{field}])).size === values.length, 'Duplicate array key')"));
    }
    if let Some(fields) = schema.get("x-fieldLte") {
        let fields = fields
            .as_array()
            .filter(|fields| fields.len() == 2)
            .ok_or("x-fieldLte needs two field names")?;
        let first = quoted(fields[0].as_str().ok_or("x-fieldLte needs field names")?);
        let second = quoted(fields[1].as_str().ok_or("x-fieldLte needs field names")?);
        checks.push(format!("v.check((value) => {{ const row = value as Record<string, unknown>; return typeof row[{first}] === 'number' && typeof row[{second}] === 'number' && row[{first}] <= row[{second}]; }}, 'Field relation is out of range')"));
    }
    Ok(if checks.is_empty() {
        base
    } else {
        format!("v.pipe({base}, {})", checks.join(", "))
    })
}

fn inner_expression(
    schema: &Value,
    definitions: &BTreeMap<String, Value>,
) -> Result<String, String> {
    if schema == &Value::Bool(true) {
        return Ok("v.unknown()".into());
    }
    if schema == &Value::Bool(false) {
        return Ok("v.never()".into());
    }
    if let Some(reference) = schema.get("$ref").and_then(Value::as_str) {
        let name = reference
            .strip_prefix("#/$defs/")
            .ok_or_else(|| format!("unsupported schema reference: {reference}"))?;
        return Ok(format!("v.lazy(() => {name}Schema)"));
    }
    if let Some(value) = schema.get("const") {
        return Ok(format!("v.literal({})", literal(value)));
    }
    if let Some(values) = schema.get("enum").and_then(Value::as_array) {
        return Ok(union(
            values
                .iter()
                .map(|value| format!("v.literal({})", literal(value)))
                .collect(),
        ));
    }
    for key in ["anyOf", "oneOf"] {
        if let Some(values) = schema.get(key).and_then(Value::as_array) {
            return Ok(union(
                values
                    .iter()
                    .map(|value| expression(value, definitions))
                    .collect::<Result<_, _>>()?,
            ));
        }
    }
    if let Some(values) = schema.get("allOf").and_then(Value::as_array) {
        return Ok(format!(
            "v.intersect({})",
            list(
                &values
                    .iter()
                    .map(|value| expression(value, definitions))
                    .collect::<Result<Vec<_>, _>>()?
            )
        ));
    }
    if let Some(types) = schema.get("type").and_then(Value::as_array) {
        let mut variants = vec![];
        for kind in types {
            let mut item = schema.clone();
            item["type"] = kind.clone();
            variants.push(expression(&item, definitions)?);
        }
        return Ok(union(variants));
    }
    let kind = schema
        .get("type")
        .and_then(Value::as_str)
        .unwrap_or("unknown");
    let mut actions = vec![];
    let base = match kind {
        "null" => "v.null()".into(),
        "boolean" => "v.boolean()".into(),
        "string" => {
            for (key, name) in [("minLength", "minLength"), ("maxLength", "maxLength")] {
                if let Some(n) = schema.get(key) {
                    actions.push(format!("v.{name}({n})"));
                }
            }
            if let Some(pattern) = schema.get("pattern").and_then(Value::as_str) {
                actions.push(format!("v.regex(new RegExp({}))", quoted(pattern)));
            }
            if schema.get("format").and_then(Value::as_str) == Some("uint64-decimal") {
                actions.push("v.check((value) => /^(0|[1-9][0-9]{0,19})$/.test(value) && BigInt(value) <= 18446744073709551615n, 'Invalid unsigned 64-bit integer')".into());
            }
            "v.string()".into()
        }
        "number" | "integer" => {
            actions.push("v.finite()".into());
            if schema.get("format").and_then(Value::as_str) == Some("micrometer-length") {
                actions.push("v.check((value) => value === Math.floor(value * 1000000 + 0.5) / 1000000, 'Length needs micrometer resolution')".into());
            }
            if kind == "integer" {
                actions.push("v.safeInteger()".into());
            }
            for (key, name) in [("minimum", "minValue"), ("maximum", "maxValue")] {
                if let Some(n) = schema.get(key) {
                    actions.push(format!("v.{name}({n})"));
                }
            }
            if let Some(n) = schema.get("exclusiveMinimum") {
                actions.push(format!("v.check((value) => value > {n})"));
            }
            if let Some(n) = schema.get("exclusiveMaximum") {
                actions.push(format!("v.check((value) => value < {n})"));
            }
            "v.number()".into()
        }
        "array" => {
            if schema.get("uniqueItems") == Some(&Value::Bool(true)) {
                let items = schema.get("items").unwrap_or(&Value::Bool(true));
                if primitive_items(items, definitions, &mut std::collections::BTreeSet::new()) {
                    actions.push("v.check((values) => new Set(values).size === values.length, 'Duplicate array item')".into());
                } else if schema.get("x-uniqueBy").and_then(Value::as_str).is_none() {
                    return Err("uniqueItems requires supported primitive items".into());
                }
            }
            for (key, name) in [("minItems", "minLength"), ("maxItems", "maxLength")] {
                if let Some(n) = schema.get(key) {
                    actions.push(format!("v.{name}({n})"));
                }
            }
            if let Some(items) = schema.get("prefixItems").and_then(Value::as_array) {
                format!(
                    "v.tuple({})",
                    list(
                        &items
                            .iter()
                            .map(|value| expression(value, definitions))
                            .collect::<Result<Vec<_>, _>>()?
                    )
                )
            } else {
                format!(
                    "v.array({})",
                    expression(
                        schema.get("items").unwrap_or(&Value::Bool(true)),
                        definitions
                    )?
                )
            }
        }
        "object" => {
            for (key, comparison) in [("minProperties", ">="), ("maxProperties", "<=")] {
                if let Some(n) = schema.get(key) {
                    actions.push(format!("v.check((value) => Object.keys(value).length {comparison} {n}, 'Object size is out of range')"));
                }
            }
            let required = schema.get("required").and_then(Value::as_array);
            let mut properties = vec![];
            if let Some(props) = schema.get("properties").and_then(Value::as_object) {
                for (key, value) in props {
                    let field = expression(value, definitions)?;
                    let is_required = required
                        .is_some_and(|keys| keys.iter().any(|item| item.as_str() == Some(key)));
                    properties.push(format!(
                        "{}: {}",
                        quoted(key),
                        if is_required {
                            field
                        } else {
                            optional(value, field)
                        }
                    ));
                }
            }
            let props = format!("{{ {} }}", properties.join(", "));
            match schema.get("additionalProperties") {
                Some(Value::Bool(false)) => format!("v.strictObject({props})"),
                Some(value) if value.is_object() => {
                    let value = expression(value, definitions)?;
                    if properties.is_empty() {
                        format!(
                            "v.record({}, {value})",
                            schema
                                .get("propertyNames")
                                .map(|value| expression(value, definitions))
                                .transpose()?
                                .unwrap_or_else(|| "v.string()".into())
                        )
                    } else {
                        format!("v.objectWithRest({props}, {value})")
                    }
                }
                _ => format!("v.looseObject({props})"),
            }
        }
        "unknown" => "v.unknown()".into(),
        other => return Err(format!("unsupported schema type: {other}")),
    };
    Ok(if actions.is_empty() {
        base
    } else {
        format!("v.pipe({base}, {})", actions.join(", "))
    })
}

pub fn generate(root: &Path) -> Result<(), Box<dyn std::error::Error>> {
    let mut definitions = BTreeMap::new();
    for folder in [
        "packages/schema/generated",
        "packages/content/catalog/schema",
    ] {
        for entry in fs::read_dir(root.join(folder))? {
            let path = entry?.path();
            if !path
                .file_name()
                .is_some_and(|name| name.to_string_lossy().ends_with(".schema.json"))
            {
                continue;
            }
            let mut schema: Value = serde_json::from_slice(&fs::read(&path)?)?;
            if let Some(defs) = schema
                .as_object_mut()
                .and_then(|object| object.remove("$defs"))
                .and_then(|value| value.as_object().cloned())
            {
                for (name, definition) in defs {
                    if let Some(old) = definitions.insert(name.clone(), definition.clone())
                        && old != definition
                    {
                        return Err(format!("conflicting schema definition: {name}").into());
                    }
                }
            }
            let name = schema["title"]
                .as_str()
                .ok_or("schema needs a title")?
                .to_owned();
            schema
                .as_object_mut()
                .expect("schema object")
                .remove("$schema");
            schema
                .as_object_mut()
                .expect("schema object")
                .remove("title");
            if let Some(old) = definitions.insert(name.clone(), schema.clone())
                && old != schema
            {
                return Err(format!("conflicting root schema: {name}").into());
            }
        }
    }
    let mut source = String::from(
        "// Generated from Rust JSON Schemas. Run pnpm schema:generate.\nimport * as v from 'valibot';\n\n",
    );
    for (name, schema) in &definitions {
        // Schema creation has no observable effect until the exported value is used.
        // Wrap the whole expression so unused nested factory calls can also be removed.
        source.push_str(&format!(
            "export const {name}Schema: v.GenericSchema = /* @__PURE__ */ (() => ({}))();\n\n",
            expression(schema, &definitions)?
        ));
    }
    fs::write(
        root.join("packages/schema/generated/validators.ts"),
        format!("{}\n", source.trim_end()),
    )?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn unique_referenced_enums_keep_lazy_validation_and_duplicate_check() {
        let definitions = BTreeMap::from([(
            "Id".to_owned(),
            json!({"type":"string","enum":["one","two"]}),
        )]);
        let array = json!({"type":"array","uniqueItems":true,"items":{"$ref":"#/$defs/Id"}});
        let generated = expression(&array, &definitions).unwrap();
        assert!(generated.contains("v.array(v.lazy(() => IdSchema))"));
        assert!(generated.contains("new Set(values).size === values.length"));
    }

    #[test]
    fn unique_objects_missing_references_and_reference_cycles_fail_generation() {
        for value in [
            json!({"type":"object"}),
            json!({"$ref":"#/$defs/Id"}),
            json!({"$ref":"#/$defs/Absent"}),
        ] {
            let definitions = BTreeMap::from([("Id".to_owned(), value)]);
            let array = json!({"type":"array","uniqueItems":true,"items":{"$ref":"#/$defs/Id"}});
            assert!(expression(&array, &definitions).is_err());
        }
    }

    #[test]
    fn physics_extensions_retain_checks_on_union_members_and_arrays() {
        let definitions = BTreeMap::new();
        let schema = json!({"type":"array", "uniqueItems":true, "x-uniqueBy":"id",
            "items":{"type":"object", "properties":{"id":{"type":"string"}}}});
        let generated = expression(&schema, &definitions).unwrap();
        assert!(generated.contains("new Set(values.map"));
        assert!(generated.contains("[\"id\"]"));
        let schema = json!({"oneOf":[{"type":"object", "x-fieldLte":["a","b"],
            "properties":{"a":{"type":"integer","x-rejectNegativeZero":true},"b":{"type":"integer"}}}]});
        let generated = expression(&schema, &definitions).unwrap();
        assert!(generated.contains("!Object.is(value, -0)"));
        assert!(generated.contains("row[\"a\"] <= row[\"b\"]"));
    }

    fn native_schema<T: schemars::JsonSchema>() -> (Value, BTreeMap<String, Value>) {
        let mut schema = serde_json::to_value(schemars::schema_for!(T)).unwrap();
        let definitions = schema
            .as_object_mut()
            .unwrap()
            .remove("$defs")
            .and_then(|defs| defs.as_object().cloned())
            .unwrap_or_default()
            .into_iter()
            .collect();
        (schema, definitions)
    }

    #[test]
    fn native_queue_schema_union_keeps_both_exact_source_versions() {
        let (schema, definitions) = native_schema::<cogore_content::LabSpec>();
        let generated = expression(&schema, &definitions).unwrap();
        assert!(generated.contains("WorkQueueSpecSchema"));
        assert!(generated.contains("WorkQueueSpecV2Schema"));
        assert!(generated.contains("v.strictObject"));
        for (name, version) in [("WorkQueueSpec", 1), ("WorkQueueSpecV2", 2)] {
            let value = &definitions[name]["properties"]["schema"];
            let code = expression(value, &definitions).unwrap();
            assert!(code.contains("v.safeInteger()"));
            assert!(code.contains(&format!("v.minValue({version})")));
            assert!(code.contains(&format!("v.maxValue({version})")));
            assert!(code.contains("!Object.is(value, -0)"));
        }
    }

    #[test]
    fn native_v2_source_and_selection_keep_closed_bounds_and_unique_ids() {
        let (source, definitions) =
            native_schema::<cogore_content::work_queue_v2::WorkQueueSpecV2>();
        let code = expression(&source, &definitions).unwrap();
        assert!(code.contains("v.strictObject"));
        assert!(code.contains("v.maxLength(4096)"));
        assert!(code.contains("v.maxLength(256)"));
        assert!(code.contains("new Set(values.map"));
        let (selected, definitions) =
            native_schema::<cogore_content::work_queue_v2::WorkQueueSelectionV2>();
        let code = expression(&selected, &definitions).unwrap();
        assert!(code.contains("v.maxLength(24)"));
        assert!(code.contains("v.maxLength(64)"));
        assert!(code.contains("new Set(values.map"));
        let (_source, definitions) =
            native_schema::<cogore_content::work_queue_v2::WorkQueueSpecV2>();
        let code = expression(&definitions["WorkQueueActorRoleV2"], &definitions).unwrap();
        for role in [
            "producer",
            "worker",
            "inbox",
            "dispatcher",
            "store",
            "timer",
        ] {
            assert!(code.contains(&format!("v.literal(\"{role}\")")));
        }
    }
}
