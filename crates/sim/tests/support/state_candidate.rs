//! Read-only use of a frozen control archive by a different test binary.
//! The candidate identity is separate; it never replaces the control binding.
use super::state_capture::{Archive, Binding, Saved, file_sha256, sha256};
use serde::Deserialize;
use std::{collections::BTreeMap, fs, io, path::Path};

#[derive(Clone)]
pub struct Checkpoint {
    pub tick: u32,
    pub metadata: String,
    pub state: String,
    pub frame: String,
}
pub struct Expected {
    pub manifest: String,
    pub start: Checkpoint,
    pub end: Checkpoint,
}
pub struct Window {
    pub binding: Binding,
    pub input: Vec<u8>,
    pub start: Saved,
    pub end: Saved,
}

#[derive(Deserialize)]
struct Manifest {
    files: BTreeMap<String, String>,
}

fn invalid(message: &str) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, message)
}
fn read(path: &Path, limit: u64) -> io::Result<Vec<u8>> {
    use std::io::Read;
    let meta = fs::symlink_metadata(path)?;
    if !meta.is_file() || meta.len() > limit {
        return Err(invalid("Candidate input file type or size differs"));
    }
    let mut bytes = Vec::new();
    fs::File::open(path)?
        .take(limit + 1)
        .read_to_end(&mut bytes)?;
    if bytes.len() as u64 > limit {
        return Err(invalid("Candidate input exceeds its byte limit"));
    }
    Ok(bytes)
}
fn check_file(path: &Path, expected: &str) -> io::Result<()> {
    if !fs::symlink_metadata(path)?.is_file() || file_sha256(path)? != expected {
        return Err(invalid("Frozen control file hash differs"));
    }
    Ok(())
}
fn features() -> Vec<String> {
    let mut result = vec!["replay-state".to_owned()];
    if cfg!(feature = "labs") {
        result.push("labs".into());
    }
    if cfg!(feature = "replay-compact") {
        result.push("replay-compact".into());
    }
    result.sort();
    result
}
fn checkpoint(archive: &Archive, root: &Path, expected: &Checkpoint) -> io::Result<Saved> {
    let directory = root
        .join("history")
        .join(format!("next-{:05}", expected.tick));
    for (name, hash) in [
        ("metadata.json", &expected.metadata),
        ("state.bin", &expected.state),
        ("frame.json", &expected.frame),
    ] {
        check_file(&directory.join(name), hash)?;
    }
    // Archive::load also checks metadata fields, exact sizes, codec version,
    // run identity, tick, and state/frame digests before it returns bytes.
    archive.load(expected.tick)
}

pub fn load(root: &Path, expected: &Expected) -> io::Result<Window> {
    if !fs::symlink_metadata(root)?.is_dir() || expected.start.tick >= expected.end.tick {
        return Err(invalid("Candidate control window is invalid"));
    }
    let manifest_bytes = read(&root.join("manifest.json"), 262_144)?;
    if sha256(&manifest_bytes) != expected.manifest {
        return Err(invalid("Frozen manifest hash differs"));
    }
    let manifest: Manifest = serde_json::from_slice(&manifest_bytes)?;
    let names = [
        "control",
        "input.json",
        "prices.json",
        "reference.json",
        "capture_control.py",
        "sources.json",
        "binding.json",
    ];
    if manifest.files.len() != names.len()
        || names.iter().any(|name| !manifest.files.contains_key(*name))
    {
        return Err(invalid("Frozen manifest file set differs"));
    }
    for name in names {
        check_file(&root.join(name), &manifest.files[name])?;
    }
    let binding: Binding = serde_json::from_slice(&read(&root.join("binding.json"), 262_144)?)?;
    let sources: BTreeMap<String, String> =
        serde_json::from_slice(&read(&root.join("sources.json"), 262_144)?)?;
    let input = read(&root.join("input.json"), 8_000_000)?;
    if cfg!(feature = "queue-diagnostics")
        || binding.features != features()
        || binding.sources != sources
        || binding.input_sha256 != sha256(&input)
        || binding.run != *blake3::hash(&input).as_bytes()
        || binding.binary_sha256 != manifest.files["control"]
        || binding.prices_sha256 != manifest.files["prices.json"]
        || expected.end.tick > binding.horizon_ticks
    {
        return Err(invalid(
            "Frozen input, source, feature or control identity differs",
        ));
    }
    // This opens the existing lock but writes no file or binding.
    let archive = Archive::open(&root.join("history"), &binding)?;
    let start = checkpoint(&archive, root, &expected.start)?;
    let end = checkpoint(&archive, root, &expected.end)?;
    Ok(Window {
        binding,
        input,
        start,
        end,
    })
}

pub fn require_exact(saved: &Saved, state: &[u8], frame: &[u8]) -> io::Result<()> {
    if state != saved.state || frame != saved.frame {
        return Err(invalid(
            "Candidate state or frame differs from the frozen checkpoint",
        ));
    }
    Ok(())
}

#[cfg(test)]
#[path = "state_candidate_tests.rs"]
mod tests;
