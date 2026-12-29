//! Fixed authored V1 inputs. These tests do not read the current queue challenge.
use crate::source::Source;
use serde::Deserialize;
use std::{collections::BTreeMap, fs, path::Path};

#[derive(Deserialize)]
struct File {
    sha256: String,
    bytes: u64,
}
#[derive(Deserialize)]
struct Manifest {
    schema: u32,
    files: BTreeMap<String, File>,
}
pub fn source() -> Source {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let content = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/work-queue-v1");
    let manifest: Manifest =
        serde_json::from_slice(&fs::read(content.join("manifest.json")).unwrap()).unwrap();
    assert_eq!(manifest.schema, 1);
    assert_eq!(manifest.files.len(), 26);
    for (relative, expected) in manifest.files {
        assert!(
            relative
                .split('/')
                .all(|part| !part.is_empty() && part != "." && part != "..")
        );
        let bytes = fs::read(content.join(relative)).unwrap();
        assert_eq!(bytes.len() as u64, expected.bytes);
        assert_eq!(cogore_content::sha256(&bytes), expected.sha256);
    }
    let mut source = Source::load(&root).unwrap();
    source.content = content;
    source
}
