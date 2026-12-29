use super::*;
use crate::replay_codec::{Identity, StateBuffer};
use std::path::PathBuf;

struct Fixture {
    root: PathBuf,
    expected: Expected,
}
impl Drop for Fixture {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.root);
    }
}
fn fixture() -> Fixture {
    let root = std::env::temp_dir().join(format!(
        "cogore-candidate-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    fs::create_dir(&root).unwrap();
    let input = b"fixed candidate fixture input";
    let sources = BTreeMap::from([("one.rs".to_owned(), sha256(b"frozen source"))]);
    let binding = Binding {
        format_version: 1,
        codec_version: if cfg!(feature = "replay-compact") {
            2
        } else {
            1
        },
        run: *blake3::hash(input).as_bytes(),
        input_sha256: sha256(input),
        prices_sha256: sha256(b"prices"),
        binary_sha256: sha256(b"frozen control"),
        sources: sources.clone(),
        features: features(),
        horizon_ticks: 2,
        interval_ticks: 1,
        extra_ticks: vec![],
    };
    for (name, bytes) in [
        ("control", b"frozen control".as_slice()),
        ("input.json", input.as_slice()),
        ("prices.json", b"prices".as_slice()),
        ("reference.json", b"reference".as_slice()),
        ("capture_control.py", b"wrapper".as_slice()),
    ] {
        fs::write(root.join(name), bytes).unwrap();
    }
    fs::write(
        root.join("binding.json"),
        serde_json::to_vec(&binding).unwrap(),
    )
    .unwrap();
    fs::write(
        root.join("sources.json"),
        serde_json::to_vec(&sources).unwrap(),
    )
    .unwrap();
    let archive = Archive::create(&root.join("history"), binding.clone()).unwrap();
    let mut state = StateBuffer::new(1024).unwrap();
    for tick in [1, 2] {
        state
            .encode(
                Identity {
                    run: binding.run,
                    board_state: 0,
                    tick,
                },
                |out| out.u32(tick),
            )
            .unwrap();
        archive
            .save(tick, state.bytes(), format!("frame {tick}").as_bytes())
            .unwrap();
    }
    drop(archive);
    let manifest = rewrite_manifest(&root);
    let expected = Expected {
        manifest,
        start: pin(&root, 1),
        end: pin(&root, 2),
    };
    Fixture { root, expected }
}
fn rewrite_manifest(root: &Path) -> String {
    let files: BTreeMap<_, _> = [
        "control",
        "input.json",
        "prices.json",
        "reference.json",
        "capture_control.py",
        "sources.json",
        "binding.json",
    ]
    .into_iter()
    .map(|name| (name, file_sha256(&root.join(name)).unwrap()))
    .collect();
    let bytes = serde_json::to_vec(&serde_json::json!({"files":files})).unwrap();
    fs::write(root.join("manifest.json"), &bytes).unwrap();
    sha256(&bytes)
}
fn pin(root: &Path, tick: u32) -> Checkpoint {
    let path = root.join("history").join(format!("next-{tick:05}"));
    Checkpoint {
        tick,
        metadata: file_sha256(&path.join("metadata.json")).unwrap(),
        state: file_sha256(&path.join("state.bin")).unwrap(),
        frame: file_sha256(&path.join("frame.json")).unwrap(),
    }
}

#[test]
fn candidate_reader_keeps_control_binding_and_checks_exact_start_and_end() {
    let f = fixture();
    let before = fs::read(f.root.join("history/binding.json")).unwrap();
    let window = load(&f.root, &f.expected).unwrap();
    assert_eq!(window.start.next_tick, 1);
    assert_eq!(window.end.next_tick, 2);
    assert_eq!(window.binding.binary_sha256, sha256(b"frozen control"));
    assert_eq!(window.input, b"fixed candidate fixture input");
    for saved in [&window.start, &window.end] {
        require_exact(saved, &saved.state, &saved.frame).unwrap();
        let mut bad = saved.state.clone();
        bad[0] ^= 1;
        assert!(require_exact(saved, &bad, &saved.frame).is_err());
        let mut bad = saved.frame.clone();
        bad[0] ^= 1;
        assert!(require_exact(saved, &saved.state, &bad).is_err());
    }
    assert_eq!(
        fs::read(f.root.join("history/binding.json")).unwrap(),
        before
    );
}

#[test]
fn candidate_reader_rejects_changed_archive_input_and_codec() {
    for name in [
        "input.json",
        "sources.json",
        "control",
        "history/binding.json",
    ] {
        let f = fixture();
        fs::write(f.root.join(name), b"changed").unwrap();
        assert!(load(&f.root, &f.expected).is_err(), "{name}");
    }
    let mut f = fixture();
    f.expected.manifest = sha256(b"wrong manifest");
    assert!(load(&f.root, &f.expected).is_err());
    let mut f = fixture();
    let mut binding: Binding =
        serde_json::from_slice(&fs::read(f.root.join("binding.json")).unwrap()).unwrap();
    binding.codec_version = 99;
    fs::write(
        f.root.join("binding.json"),
        serde_json::to_vec(&binding).unwrap(),
    )
    .unwrap();
    f.expected.manifest = rewrite_manifest(&f.root);
    let error = match load(&f.root, &f.expected) {
        Ok(_) => panic!("accepted codec 99"),
        Err(error) => error,
    };
    assert_eq!(error.to_string(), "Capture binding is invalid");
}

#[test]
fn candidate_reader_rejects_changed_start_or_final_checkpoint() {
    for tick in [1, 2] {
        for name in ["metadata.json", "state.bin", "frame.json"] {
            let f = fixture();
            fs::write(
                f.root
                    .join("history")
                    .join(format!("next-{tick:05}"))
                    .join(name),
                b"changed",
            )
            .unwrap();
            assert!(load(&f.root, &f.expected).is_err(), "{tick}/{name}");
        }
    }
}
