//! C-14 input types. These types do not enable a Path simulation session.
pub(crate) mod codec;
mod model;
mod number_token;
mod scenario;
pub(crate) mod wire;

pub use codec::{
    MAX_PATH_ARRAY_ITEMS, MAX_PATH_INPUT_BYTES, MAX_PATH_JSON_DEPTH, MAX_PATH_OBJECT_FIELDS,
    decode_path_integer_json,
};
pub use model::*;
pub use scenario::*;
pub use wire::{Count64, PathId, PhysicsHash, PhysicsVersion, ProfileId};

#[derive(Clone, Debug, PartialEq, Eq, thiserror::Error)]
#[error("{path}: {message}")]
pub struct PathError {
    pub path: String,
    pub message: String,
}

impl PathError {
    pub fn at(path: impl Into<String>, message: impl Into<String>) -> Self {
        Self {
            path: path.into(),
            message: message.into(),
        }
    }
}

impl PathSpec {
    /// Recheck field bounds for values built in Rust, before graph compilation.
    /// Graph, workload, controls and selected physics need their own checks.
    pub fn validate_shape(&self) -> Result<(), PathError> {
        // Bytes, not a JSON value: the Path modules already hold this writer
        // and this reader, so the check adds no second decoder.
        let bytes =
            serde_json::to_vec(self).map_err(|error| PathError::at("path", error.to_string()))?;
        serde_json::from_slice::<Self>(&bytes)
            .map(|_| ())
            .map_err(|error| PathError::at("path", error.to_string()))?;
        match &self.scenario {
            Some(scenario) => scenario.validate(self),
            None => Ok(()),
        }
    }
}

/// The catalog hash preserves authored array order and uses one NUL domain byte.
pub fn physics_catalog_hash(catalog: &crate::PhysicsCatalog) -> Result<String, PathError> {
    use sha2::{Digest, Sha256};
    catalog
        .validate()
        .map_err(|error| PathError::at(error.path, error.message))?;
    let bytes = physics_catalog_bytes(catalog)?;
    let mut hash = Sha256::new();
    hash.update(b"cogore/physics/catalog/v1\0");
    hash.update(bytes);
    Ok(hash
        .finalize()
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect())
}

/// Canonical bytes are independent of serde_json's optional map-order feature.
pub fn physics_catalog_bytes(catalog: &crate::PhysicsCatalog) -> Result<Vec<u8>, PathError> {
    catalog
        .validate()
        .map_err(|error| PathError::at(error.path, error.message))?;
    let value = serde_json::to_value(catalog)
        .map_err(|error| PathError::at("physics", error.to_string()))?;
    fn write(value: &serde_json::Value, out: &mut Vec<u8>) -> serde_json::Result<()> {
        match value {
            serde_json::Value::Object(map) => {
                out.push(b'{');
                let mut fields: Vec<_> = map.iter().collect();
                fields.sort_unstable_by(|a, b| a.0.as_bytes().cmp(b.0.as_bytes()));
                for (index, (key, value)) in fields.into_iter().enumerate() {
                    if index > 0 {
                        out.push(b',');
                    }
                    serde_json::to_writer(&mut *out, key)?;
                    out.push(b':');
                    write(value, out)?;
                }
                out.push(b'}');
            }
            serde_json::Value::Array(values) => {
                out.push(b'[');
                for (index, value) in values.iter().enumerate() {
                    if index > 0 {
                        out.push(b',');
                    }
                    write(value, out)?;
                }
                out.push(b']');
            }
            _ => serde_json::to_writer(&mut *out, value)?,
        }
        Ok(())
    }
    let mut bytes = Vec::new();
    write(&value, &mut bytes).map_err(|error| PathError::at("physics", error.to_string()))?;
    Ok(bytes)
}
