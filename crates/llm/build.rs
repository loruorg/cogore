//! Embeds the code practice problems from `packages/content/code/*.json`.
use std::{env, fs, path::PathBuf};

fn main() {
    let manifest = PathBuf::from(env::var("CARGO_MANIFEST_DIR").expect("Cargo sets the manifest"));
    let source = manifest.join("../../packages/content/code");
    println!("cargo::rerun-if-changed={}", source.display());
    let mut files: Vec<PathBuf> = fs::read_dir(&source)
        .map(|entries| {
            entries
                .filter_map(Result::ok)
                .map(|entry| entry.path())
                .filter(|path| path.extension().is_some_and(|ext| ext == "json"))
                .collect()
        })
        .unwrap_or_default();
    files.sort();
    let mut out = String::from("pub(crate) const SOURCES: &[(&str, &str)] = &[\n");
    for path in files {
        let slug = path
            .file_stem()
            .and_then(|stem| stem.to_str())
            .expect("problem file names are UTF-8");
        let absolute = fs::canonicalize(&path).expect("problem file exists");
        out.push_str(&format!(
            "    ({slug:?}, include_str!({:?})),\n",
            absolute.display().to_string()
        ));
    }
    out.push_str("];\n");
    let target =
        PathBuf::from(env::var("OUT_DIR").expect("Cargo sets OUT_DIR")).join("code_problems.rs");
    fs::write(target, out).expect("OUT_DIR is writable");
}
