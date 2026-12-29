use super::*;
use crate::replay_codec::{Identity, StateBuffer};

pub struct TempRoot(pub PathBuf);
impl TempRoot {
    pub fn new() -> Self {
        Self(std::env::temp_dir().join(format!(
            "cogore-state-capture-{}-{}",
            std::process::id(),
            TEMP_ID.fetch_add(1, Ordering::Relaxed)
        )))
    }
}
impl Drop for TempRoot {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn binding() -> Binding {
    Binding {
        format_version: 1,
        codec_version: if cfg!(feature = "replay-compact") {
            2
        } else {
            1
        },
        run: [3; 32],
        input_sha256: sha256(b"input"),
        prices_sha256: sha256(b"prices"),
        binary_sha256: sha256(b"binary"),
        sources: BTreeMap::from([("test.rs".into(), sha256(b"source"))]),
        features: vec!["replay-state".into()],
        horizon_ticks: 20,
        interval_ticks: 5,
        extra_ticks: vec![19],
    }
}

fn state(tick: u32) -> StateBuffer {
    let mut state = StateBuffer::new(1024).unwrap();
    state
        .encode(
            Identity {
                run: [3; 32],
                board_state: 0,
                tick,
            },
            |out| {
                out.u32(tick)?;
                out.f64(-0.0)?;
                out.f64(f64::from_bits(0x7ff8_0000_0000_0001))
            },
        )
        .unwrap();
    state
}

#[test]
fn interrupted_writes_never_replace_the_last_committed_checkpoint() {
    for stop in 0..4 {
        let root = TempRoot::new();
        let archive = Archive::create(&root.0, binding()).unwrap();
        let initial = state(0);
        archive.save(0, initial.bytes(), b"{}").unwrap();
        let result = archive.save_staged(5, state(5).bytes(), b"{\"tick\":4}", |stage| {
            if stage == stop {
                Err(io::Error::other("simulated interrupted write"))
            } else {
                Ok(())
            }
        });
        assert!(result.is_err());
        assert_eq!(archive.latest().unwrap().unwrap().state, initial.bytes());
        assert!(!root.0.join("next-00005").exists());
        drop(archive);
        // A prior process may have stopped during a write. The temporary area
        // stays on disk, but only the atomic directory commit is resumable.
        let archive = Archive::open(&root.0, &binding()).unwrap();
        assert_eq!(archive.latest().unwrap().unwrap().next_tick, 0);
        archive.save(5, state(5).bytes(), b"{\"tick\":4}").unwrap();
        assert_eq!(archive.latest().unwrap().unwrap().next_tick, 5);
        assert_eq!(
            fs::read_dir(&root.0)
                .unwrap()
                .filter(|entry| entry
                    .as_ref()
                    .unwrap()
                    .file_name()
                    .to_string_lossy()
                    .starts_with(".partial-"))
                .count(),
            1
        );
    }
}

#[test]
fn an_interruption_after_rename_keeps_a_visible_complete_checkpoint() {
    let root = TempRoot::new();
    let archive = Archive::create(&root.0, binding()).unwrap();
    archive.save(0, state(0).bytes(), b"{}").unwrap();
    let result = archive.save_staged(5, state(5).bytes(), b"{\"tick\":4}", |stage| {
        if stage == 4 {
            Err(io::Error::other("interrupted before parent sync"))
        } else {
            Ok(())
        }
    });
    assert!(result.is_err());
    drop(archive);
    let archive = Archive::open(&root.0, &binding()).unwrap();
    let saved = archive.latest().unwrap().unwrap();
    assert_eq!(saved.next_tick, 5);
    assert_eq!(saved.state, state(5).bytes());
    assert_eq!(saved.frame, b"{\"tick\":4}");
    assert!(archive.save(5, saved.state.as_slice(), b"changed").is_err());
}

#[test]
fn no_overwrite_and_one_writer_preserve_all_committed_bytes() {
    let root = TempRoot::new();
    let archive = Archive::create(&root.0, binding()).unwrap();
    assert!(Archive::create(&root.0, binding()).is_err());
    assert!(Archive::open(&root.0, &binding()).is_err());
    let original = state(5);
    archive.save(5, original.bytes(), b"{\"tick\":4}").unwrap();
    assert_eq!(
        archive
            .save(5, original.bytes(), b"changed")
            .unwrap_err()
            .kind(),
        io::ErrorKind::AlreadyExists
    );
    assert_eq!(archive.load(5).unwrap().state, original.bytes());
    assert_eq!(archive.load(5).unwrap().frame, b"{\"tick\":4}");
    drop(archive);
    assert!(Archive::open(&root.0, &binding()).is_ok());
}

#[test]
fn changed_input_source_binary_features_or_codec_never_resume() {
    let root = TempRoot::new();
    drop(Archive::create(&root.0, binding()).unwrap());
    for index in 0..8 {
        let mut changed = binding();
        match index {
            0 => changed.input_sha256 = sha256(b"other input"),
            1 => changed.prices_sha256 = sha256(b"other prices"),
            2 => changed.binary_sha256 = sha256(b"other binary"),
            3 => {
                changed
                    .sources
                    .insert("test.rs".into(), sha256(b"other source"));
            }
            4 => changed.features.push("other".into()),
            5 => changed.codec_version += 1,
            6 => changed.run[0] += 1,
            _ => changed.horizon_ticks += 1,
        }
        assert!(Archive::open(&root.0, &changed).is_err(), "change {index}");
    }
    assert!(Archive::open(&root.0, &binding()).is_ok());
}

#[test]
fn process_binding_checks_the_real_binary_input_prices_and_features() {
    let root = TempRoot::new();
    fs::create_dir(&root.0).unwrap();
    let prices = root.0.join("prices.json");
    fs::write(&prices, b"fixed prices").unwrap();
    let input = b"fixed input";
    let mut expected = binding();
    expected.run = *blake3::hash(input).as_bytes();
    expected.input_sha256 = sha256(input);
    expected.prices_sha256 = sha256(b"fixed prices");
    expected.binary_sha256 = file_sha256(&std::env::current_exe().unwrap()).unwrap();
    expected.features = vec!["replay-state".into()];
    if cfg!(feature = "labs") {
        expected.features.push("labs".into());
    }
    if cfg!(feature = "replay-compact") {
        expected.features.push("replay-compact".into());
    }
    expected.features.sort();
    assert!(expected.verify_process(input, &prices).is_ok());
    assert!(expected.verify_process(b"changed input", &prices).is_err());
    fs::write(&prices, b"changed prices").unwrap();
    assert!(expected.verify_process(input, &prices).is_err());
    fs::write(&prices, b"fixed prices").unwrap();
    expected.binary_sha256 = sha256(b"other binary");
    assert!(expected.verify_process(input, &prices).is_err());
    expected.binary_sha256 = file_sha256(&std::env::current_exe().unwrap()).unwrap();
    expected.features.push("extra".into());
    assert!(expected.verify_process(input, &prices).is_err());
}

#[test]
fn corrupt_late_metadata_state_and_frame_fail_without_an_older_fallback() {
    for file in ["metadata.json", "state.bin", "frame.json"] {
        let root = TempRoot::new();
        let archive = Archive::create(&root.0, binding()).unwrap();
        archive.save(0, state(0).bytes(), b"{}").unwrap();
        archive.save(5, state(5).bytes(), b"{\"tick\":4}").unwrap();
        let prior = fs::read(root.0.join("next-00000/state.bin")).unwrap();
        fs::write(root.0.join("next-00005").join(file), b"changed").unwrap();
        assert!(archive.latest().is_err(), "{file}");
        assert_eq!(archive.load(0).unwrap().state, prior);
    }
}

#[test]
fn byte_count_tick_identity_and_checkpoint_plan_are_bounded() {
    let root = TempRoot::new();
    let archive = Archive::create(&root.0, binding()).unwrap();
    assert!(archive.save(5, state(10).bytes(), b"{}").is_err());
    assert!(archive.save(1, state(1).bytes(), b"{}").is_err());
    assert!(archive.save(0, state(0).bytes(), b"").is_err());
    assert!(
        archive
            .save(0, &vec![0; MAX_STATE_BYTES + 1], b"{}")
            .is_err()
    );
    assert!(
        archive
            .save(0, state(0).bytes(), &vec![0; MAX_FRAME_BYTES + 1])
            .is_err()
    );
    let mut wrong_run = state(0).bytes().to_vec();
    wrong_run[8] ^= 1;
    assert!(archive.save(0, &wrong_run, b"{}").is_err());
    let mut full = binding();
    full.horizon_ticks = 5000;
    full.interval_ticks = 250;
    full.extra_ticks = vec![4951];
    assert!(full.validate().is_ok());
    assert_eq!((0..=5000).filter(|tick| full.due(*tick)).count(), 22);
    full.extra_ticks.push(4999);
    assert!(full.validate().is_err());
    archive.save(0, state(0).bytes(), b"{}").unwrap();
    let path = root.0.join("next-00000/metadata.json");
    let mut metadata: Metadata = serde_json::from_slice(&fs::read(&path).unwrap()).unwrap();
    metadata.state_bytes = MAX_STATE_BYTES + 1;
    fs::write(path, serde_json::to_vec(&metadata).unwrap()).unwrap();
    assert!(archive.load(0).is_err());
}

#[cfg(unix)]
#[test]
fn a_link_cannot_replace_a_saved_state_or_checkpoint_directory() {
    use std::os::unix::fs::symlink;
    let root = TempRoot::new();
    let archive = Archive::create(&root.0, binding()).unwrap();
    archive.save(0, state(0).bytes(), b"{}").unwrap();
    let file = root.0.join("next-00000/state.bin");
    fs::rename(&file, root.0.join("old-state")).unwrap();
    symlink(root.0.join("old-state"), file).unwrap();
    assert!(archive.load(0).is_err());
    symlink(root.0.join("next-00000"), root.0.join("next-00005")).unwrap();
    assert!(archive.latest().is_err());
}
