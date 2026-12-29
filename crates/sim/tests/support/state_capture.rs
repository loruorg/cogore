//! Local diagnostic I/O only. This module is not part of the simulator library.
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::{
    collections::BTreeMap,
    fs::{self, File, OpenOptions},
    io::{self, Read, Write},
    path::{Path, PathBuf},
    sync::atomic::{AtomicU64, Ordering},
};

pub const MAX_STATE_BYTES: usize = 8_000_000;
const MAX_FRAME_BYTES: usize = 4_000_000;
const MAX_METADATA_BYTES: usize = 262_144;
const MAX_CHECKPOINTS: usize = 22;
static TEMP_ID: AtomicU64 = AtomicU64::new(0);

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Binding {
    pub format_version: u32,
    pub codec_version: u16,
    pub run: [u8; 32],
    pub input_sha256: String,
    pub prices_sha256: String,
    pub binary_sha256: String,
    pub sources: BTreeMap<String, String>,
    pub features: Vec<String>,
    pub horizon_ticks: u32,
    pub interval_ticks: u32,
    pub extra_ticks: Vec<u32>,
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Metadata {
    binding_sha256: String,
    next_tick: u32,
    completed_frame: Option<u32>,
    state_bytes: usize,
    state_sha256: String,
    frame_bytes: usize,
    frame_sha256: String,
}

pub struct Saved {
    pub next_tick: u32,
    pub state: Vec<u8>,
    pub frame: Vec<u8>,
}

pub struct Archive {
    root: PathBuf,
    binding: Binding,
    binding_hash: String,
    // The OS releases this lock after process exit, including a killed writer.
    // All writers must hold this lock from open through the final directory sync.
    _lock: File,
}

fn invalid(message: &str) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, message)
}

pub fn sha256(bytes: &[u8]) -> String {
    Sha256::digest(bytes)
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect()
}

pub fn file_sha256(path: &Path) -> io::Result<String> {
    let mut file = File::open(path)?;
    let mut hash = Sha256::new();
    let mut buffer = [0; 65536];
    loop {
        let count = file.read(&mut buffer)?;
        if count == 0 {
            break;
        }
        hash.update(&buffer[..count]);
    }
    Ok(hash
        .finalize()
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect())
}

fn read_bounded(path: &Path, maximum: usize) -> io::Result<Vec<u8>> {
    let metadata = fs::symlink_metadata(path)?;
    if !metadata.is_file() || metadata.len() > maximum as u64 {
        return Err(invalid("Capture file type or size is invalid"));
    }
    let mut bytes = Vec::new();
    File::open(path)?
        .take(maximum as u64 + 1)
        .read_to_end(&mut bytes)?;
    if bytes.len() > maximum {
        return Err(invalid("Capture file exceeds its byte limit"));
    }
    Ok(bytes)
}

fn write_new(path: &Path, bytes: &[u8]) -> io::Result<()> {
    let mut file = OpenOptions::new().write(true).create_new(true).open(path)?;
    file.write_all(bytes)?;
    file.sync_all()
}

impl Binding {
    fn validate(&self) -> io::Result<()> {
        let hash = |value: &str| {
            value.len() == 64
                && value
                    .bytes()
                    .all(|byte| byte.is_ascii_digit() || (b'a'..=b'f').contains(&byte))
        };
        if self.format_version != 1
            || self.codec_version
                != if cfg!(feature = "replay-compact") {
                    2
                } else {
                    1
                }
            || self.horizon_ticks == 0
            || self.horizon_ticks > 5000
            || self.interval_ticks == 0
            || !hash(&self.input_sha256)
            || !hash(&self.prices_sha256)
            || !hash(&self.binary_sha256)
            || self.sources.is_empty()
            || self.sources.len() > 1000
            || self
                .sources
                .iter()
                .any(|(path, digest)| path.is_empty() || !hash(digest))
            || self.features.is_empty()
            || self.features.len() > 16
            || self.extra_ticks.len() > MAX_CHECKPOINTS
            || self
                .extra_ticks
                .iter()
                .any(|tick| *tick > self.horizon_ticks)
        {
            return Err(invalid("Capture binding is invalid"));
        }
        if (0..=self.horizon_ticks)
            .filter(|tick| self.due(*tick))
            .count()
            > MAX_CHECKPOINTS
        {
            return Err(invalid("Capture plan exceeds 22 checkpoints"));
        }
        Ok(())
    }

    pub fn due(&self, next_tick: u32) -> bool {
        next_tick <= self.horizon_ticks
            && (next_tick.is_multiple_of(self.interval_ticks)
                || next_tick == self.horizon_ticks
                || self.extra_ticks.contains(&next_tick))
    }

    pub fn verify_process(&self, input: &[u8], prices: &Path) -> io::Result<()> {
        self.validate()?;
        let mut features = vec!["replay-state".to_owned()];
        if cfg!(feature = "labs") {
            features.push("labs".into());
        }
        if cfg!(feature = "replay-compact") {
            features.push("replay-compact".into());
        }
        features.sort();
        if cfg!(feature = "queue-diagnostics")
            || self.features != features
            || self.run != *blake3::hash(input).as_bytes()
            || self.input_sha256 != sha256(input)
            || self.prices_sha256 != file_sha256(prices)?
            || self.binary_sha256 != file_sha256(&std::env::current_exe()?)?
        {
            return Err(invalid("Capture process does not match the frozen binding"));
        }
        Ok(())
    }
}

impl Archive {
    pub fn create(root: &Path, binding: Binding) -> io::Result<Self> {
        binding.validate()?;
        let bytes = serde_json::to_vec(&binding)?;
        if bytes.len() > MAX_METADATA_BYTES {
            return Err(invalid("Capture binding exceeds its byte limit"));
        }
        // create_dir, not create_dir_all: an existing or partial run is never replaced.
        fs::create_dir(root)?;
        let lock = OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(root.join("writer.lock"))?;
        lock.try_lock().map_err(io::Error::other)?;
        write_new(&root.join("binding.json"), &bytes)?;
        File::open(root)?.sync_all()?;
        if let Some(parent) = root.parent() {
            File::open(parent)?.sync_all()?;
        }
        Ok(Self {
            root: root.into(),
            binding,
            binding_hash: sha256(&bytes),
            _lock: lock,
        })
    }

    pub fn open(root: &Path, expected: &Binding) -> io::Result<Self> {
        expected.validate()?;
        if !fs::symlink_metadata(root)?.is_dir() {
            return Err(invalid("Capture root is not a directory"));
        }
        let lock_path = root.join("writer.lock");
        if !fs::symlink_metadata(&lock_path)?.is_file() {
            return Err(invalid("Capture lock is not a regular file"));
        }
        let lock = OpenOptions::new().write(true).open(lock_path)?;
        lock.try_lock().map_err(io::Error::other)?;
        let bytes = read_bounded(&root.join("binding.json"), MAX_METADATA_BYTES)?;
        let actual: Binding = serde_json::from_slice(&bytes)?;
        if &actual != expected || bytes != serde_json::to_vec(expected)? {
            return Err(invalid("Capture input, build or run binding differs"));
        }
        let archive = Self {
            root: root.into(),
            binding: actual,
            binding_hash: sha256(&bytes),
            _lock: lock,
        };
        archive.ticks()?;
        Ok(archive)
    }

    fn ticks(&self) -> io::Result<Vec<u32>> {
        let mut ticks = Vec::new();
        for entry in fs::read_dir(&self.root)? {
            let entry = entry?;
            let name = entry.file_name();
            let name = name.to_string_lossy();
            if let Some(suffix) = name.strip_prefix("next-") {
                let tick: u32 = suffix
                    .parse()
                    .map_err(|_| invalid("Invalid checkpoint name"))?;
                if name != format!("next-{tick:05}")
                    || !self.binding.due(tick)
                    || !entry.file_type()?.is_dir()
                    || ticks.len() == MAX_CHECKPOINTS
                {
                    return Err(invalid("Capture checkpoint count, type or tick is invalid"));
                }
                ticks.push(tick);
            }
        }
        ticks.sort_unstable();
        Ok(ticks)
    }

    pub fn latest(&self) -> io::Result<Option<Saved>> {
        self.ticks()?
            .last()
            .map(|tick| self.load(*tick))
            .transpose()
    }

    pub fn save(&self, next_tick: u32, state: &[u8], frame: &[u8]) -> io::Result<()> {
        self.save_staged(next_tick, state, frame, |_| Ok(()))
    }

    fn validate_state(&self, next_tick: u32, state: &[u8]) -> io::Result<()> {
        let view = crate::replay_codec::StateView::open(state, &self.binding.run, MAX_STATE_BYTES)
            .map_err(io::Error::other)?;
        if view.identity.tick != next_tick || !self.binding.due(next_tick) {
            return Err(invalid("Capture state tick differs from the checkpoint"));
        }
        Ok(())
    }

    fn save_staged(
        &self,
        next_tick: u32,
        state: &[u8],
        frame: &[u8],
        mut stage: impl FnMut(u8) -> io::Result<()>,
    ) -> io::Result<()> {
        self.validate_state(next_tick, state)?;
        if frame.is_empty()
            || frame.len() > MAX_FRAME_BYTES
            || self.ticks()?.len() >= MAX_CHECKPOINTS
        {
            return Err(invalid(
                "Capture frame or checkpoint count exceeds its bound",
            ));
        }
        let target = self.root.join(format!("next-{next_tick:05}"));
        if target.try_exists()? {
            return Err(io::Error::new(
                io::ErrorKind::AlreadyExists,
                "Checkpoint already exists",
            ));
        }
        let temporary = self.root.join(format!(
            ".partial-{}-{}",
            std::process::id(),
            TEMP_ID.fetch_add(1, Ordering::Relaxed)
        ));
        fs::create_dir(&temporary)?;
        stage(0)?;
        write_new(&temporary.join("state.bin"), state)?;
        stage(1)?;
        write_new(&temporary.join("frame.json"), frame)?;
        stage(2)?;
        let metadata = Metadata {
            binding_sha256: self.binding_hash.clone(),
            next_tick,
            completed_frame: next_tick.checked_sub(1),
            state_bytes: state.len(),
            state_sha256: sha256(state),
            frame_bytes: frame.len(),
            frame_sha256: sha256(frame),
        };
        write_new(
            &temporary.join("metadata.json"),
            &serde_json::to_vec(&metadata)?,
        )?;
        File::open(&temporary)?.sync_all()?;
        stage(3)?;
        // No other writer can pass open() while this Archive holds writer.lock.
        // A failure before rename leaves only .partial-*. A later failure can
        // leave a complete visible checkpoint; load() must accept that commit.
        // Neither path changes an earlier committed tick.
        fs::rename(&temporary, &target)?;
        stage(4)?;
        File::open(&self.root)?.sync_all()
    }

    pub fn load(&self, next_tick: u32) -> io::Result<Saved> {
        if !self.ticks()?.contains(&next_tick) {
            return Err(invalid("Capture checkpoint is not committed"));
        }
        let directory = self.root.join(format!("next-{next_tick:05}"));
        let metadata: Metadata = serde_json::from_slice(&read_bounded(
            &directory.join("metadata.json"),
            MAX_METADATA_BYTES,
        )?)?;
        if metadata.binding_sha256 != self.binding_hash
            || metadata.next_tick != next_tick
            || metadata.completed_frame != next_tick.checked_sub(1)
            || metadata.state_bytes > MAX_STATE_BYTES
            || metadata.frame_bytes > MAX_FRAME_BYTES
        {
            return Err(invalid("Capture checkpoint metadata differs"));
        }
        let state = read_bounded(&directory.join("state.bin"), MAX_STATE_BYTES)?;
        let frame = read_bounded(&directory.join("frame.json"), MAX_FRAME_BYTES)?;
        if state.len() != metadata.state_bytes
            || sha256(&state) != metadata.state_sha256
            || frame.len() != metadata.frame_bytes
            || sha256(&frame) != metadata.frame_sha256
        {
            return Err(invalid("Capture checkpoint bytes differ"));
        }
        self.validate_state(next_tick, &state)?;
        Ok(Saved {
            next_tick,
            state,
            frame,
        })
    }
}

#[cfg(test)]
#[path = "state_capture_tests.rs"]
mod tests;
