use std::{
    fs,
    path::{Path, PathBuf},
    process::Command,
};

struct Scratch(PathBuf);
impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}
fn copy_tree(from: &Path, to: &Path) {
    fs::create_dir_all(to).unwrap();
    for entry in fs::read_dir(from).unwrap() {
        let entry = entry.unwrap();
        if entry.path().is_dir() {
            copy_tree(&entry.path(), &to.join(entry.file_name()));
        } else {
            fs::copy(entry.path(), to.join(entry.file_name())).unwrap();
        }
    }
}

#[test]
fn all_cli_reports_missing_campaign_data_and_complete_adds_the_release_gate() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..");
    let scratch = Scratch(std::env::temp_dir().join(format!(
        "cogore-selector-{}-{}", std::process::id(),
        std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos()
    )));
    let content = scratch.0.join("packages/content");
    for folder in ["catalog", "prices"] {
        copy_tree(
            &root.join("packages/content").join(folder),
            &content.join(folder),
        );
    }
    let destination = content.join("levels/signal");
    fs::create_dir_all(&destination).unwrap();
    for entry in fs::read_dir(root.join("packages/content/levels/signal")).unwrap() {
        let entry = entry.unwrap();
        if entry
            .file_name()
            .to_string_lossy()
            .starts_with("signal-01.")
        {
            fs::copy(entry.path(), destination.join(entry.file_name())).unwrap();
        }
    }
    let run = |extra: &[&str]| {
        Command::new(env!("CARGO_BIN_EXE_cogore"))
            .args(["content", "validate", "all", "--json", "--root"])
            .arg(&scratch.0)
            .args(extra)
            .output()
            .unwrap()
    };
    let campaign = run(&[]);
    assert!(!campaign.status.success());
    let error = String::from_utf8(campaign.stderr).unwrap();
    assert!(error.contains("signal-02"), "{error}");
    assert!(!error.contains("selector matches no"), "{error}");
    let release = run(&["--complete"]);
    assert!(!release.status.success());
    let error = String::from_utf8(release.stderr).unwrap();
    assert!(error.contains("Release is incomplete"), "{error}");
    assert!(error.contains("1/306 levels"), "{error}");
}
