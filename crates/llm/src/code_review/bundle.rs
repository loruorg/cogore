//! The server filter for uploaded code. It keeps text source files only,
//! applies the size limits, and removes personal data before storage.
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;

/// Text in all uploaded files, before the filter.
pub const MAX_RAW_BYTES: usize = 200 * 1024;
/// Estimated tokens of the kept files.
pub const MAX_TOKENS: usize = 40_000;
pub const MAX_FILES: usize = 500;
pub const MAX_PATH: usize = 240;
pub const MAX_NOTES_CHARS: usize = 2_000;
/// Data files (JSON, YAML, XML and similar) above this size are fixtures, not design.
const MAX_DATA_BYTES: usize = 16 * 1024;
/// A line this long is minified or generated.
const MAX_LINE: usize = 1_000;
/// The PII filter reads at most 16 KiB at a time.
const CHUNK: usize = 12 * 1024;

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[schemars(rename = "CodeFile")]
pub struct SourceFile {
    pub path: String,
    pub content: String,
}

/// The stored upload: kept files in path order, after the filter.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Bundle {
    pub files: Vec<SourceFile>,
    pub notes: Option<String>,
    /// Files that the filter did not keep.
    pub skipped: u32,
    /// True when the filter removed personal data.
    pub redacted: bool,
    pub tokens: u32,
}

#[derive(Debug, PartialEq, Eq, thiserror::Error)]
pub enum BundleError {
    #[error("Send at least one source file.")]
    Empty,
    #[error("Send at most 500 files.")]
    TooManyFiles,
    #[error(
        "The files have more than 200 KB of text. Send only the code for this problem, without build output or dependencies."
    )]
    TooLarge,
    #[error(
        "The code is too long to review: about {0} tokens. The limit is 40000. Send only the code for this problem."
    )]
    TooManyTokens(usize),
    #[error("This file path is not valid: {0}")]
    Path(String),
    #[error("Two files have the same path: {0}")]
    Duplicate(String),
    #[error("The notes are longer than 2000 characters. Make them shorter.")]
    Notes,
    #[error(
        "No source files are left after the filter. Lockfiles, dependencies, build output, generated, minified and binary files are skipped."
    )]
    NothingKept,
}

/// Directories that hold dependencies, build output or tool state.
const SKIP_DIRS: &[&str] = &[
    "node_modules",
    "bower_components",
    "jspm_packages",
    "vendor",
    "vendors",
    "third_party",
    "third-party",
    "thirdparty",
    "external",
    "site-packages",
    "venv",
    "dist",
    "build",
    "out",
    "target",
    "coverage",
    "__pycache__",
    "__generated__",
    "generated",
    "pods",
    "deriveddata",
    "cmake-build-debug",
    "cmake-build-release",
];

const LOCKFILES: &[&str] = &[
    "package-lock.json",
    "npm-shrinkwrap.json",
    "pnpm-lock.yaml",
    "yarn.lock",
    "bun.lockb",
    "bun.lock",
    "cargo.lock",
    "gemfile.lock",
    "poetry.lock",
    "pipfile.lock",
    "uv.lock",
    "pdm.lock",
    "composer.lock",
    "go.sum",
    "go.work.sum",
    "mix.lock",
    "pubspec.lock",
    "packages.lock.json",
    "gradle.lockfile",
    "podfile.lock",
    "package.resolved",
    "flake.lock",
    "deno.lock",
    "paket.lock",
    "project.assets.json",
];

/// Source and short text extensions. Anything else is skipped.
const SOURCE_EXTENSIONS: &[&str] = &[
    "rs", "py", "pyi", "java", "kt", "kts", "scala", "sc", "groovy", "go", "ts", "tsx", "mts",
    "cts", "js", "jsx", "mjs", "cjs", "c", "h", "cc", "cpp", "cxx", "hpp", "hh", "hxx", "ipp",
    "cs", "fs", "fsx", "vb", "swift", "m", "mm", "rb", "php", "ex", "exs", "erl", "hrl", "gleam",
    "hs", "ml", "mli", "clj", "cljs", "cljc", "dart", "lua", "r", "jl", "zig", "nim", "v", "d",
    "pl", "pm", "sql", "sh", "bash", "zsh", "fish", "ps1", "psm1", "cr", "elm", "purs", "vue",
    "svelte", "sol", "proto", "graphql", "gql", "gradle", "cmake", "md", "markdown", "txt", "rst",
    "adoc",
];
/// Data formats. They are kept only when they are small.
const DATA_EXTENSIONS: &[&str] = &[
    "json",
    "jsonc",
    "json5",
    "yaml",
    "yml",
    "toml",
    "xml",
    "ini",
    "cfg",
    "conf",
    "properties",
    "csproj",
    "fsproj",
    "sln",
    "mod",
];
const SOURCE_NAMES: &[&str] = &[
    "makefile",
    "gnumakefile",
    "dockerfile",
    "containerfile",
    "justfile",
    "rakefile",
    "gemfile",
    "podfile",
    "readme",
    "build",
    "workspace",
];
/// Name endings of generated or minified files.
const GENERATED_SUFFIXES: &[&str] = &[
    ".min.js",
    ".min.mjs",
    ".min.css",
    ".bundle.js",
    ".pb.go",
    ".pb.cc",
    ".pb.h",
    "_pb2.py",
    "_pb2_grpc.py",
    "_pb2.pyi",
    ".g.dart",
    ".freezed.dart",
    ".designer.cs",
    ".generated.cs",
    ".g.cs",
    "_generated.go",
    ".gen.go",
    "_gen.go",
    ".generated.ts",
];
/// Words in the first lines that mark a generated file. Lowercase.
const GENERATED_MARKERS: &[&str] = &[
    "@generated",
    "do not edit",
    "code generated by",
    "auto-generated",
    "autogenerated",
    "this file was generated",
    "this file is generated",
    "generated by protoc",
];
/// Key and certificate files. They are skipped, never read.
const SECRET_EXTENSIONS: &[&str] = &[
    "pem", "key", "p12", "pfx", "jks", "keystore", "crt", "cer", "der", "gpg", "asc",
];

/// Filter one upload. `identity` holds the owner's own handle, display name
/// and email; whole word matches are removed with the other personal data.
pub fn filter(
    files: Vec<SourceFile>,
    notes: Option<String>,
    identity: &[&str],
) -> Result<Bundle, BundleError> {
    if files.is_empty() {
        return Err(BundleError::Empty);
    }
    if files.len() > MAX_FILES {
        return Err(BundleError::TooManyFiles);
    }
    if files
        .iter()
        .map(|file| file.content.len() + file.path.len())
        .sum::<usize>()
        > MAX_RAW_BYTES
    {
        return Err(BundleError::TooLarge);
    }
    let notes = match notes.as_deref().map(str::trim) {
        None | Some("") => None,
        Some(text) if text.chars().count() > MAX_NOTES_CHARS => return Err(BundleError::Notes),
        Some(text) => Some(text.to_owned()),
    };
    let mut seen = BTreeSet::new();
    let mut kept = Vec::new();
    let mut skipped = 0_u32;
    let mut redacted = false;
    for file in files {
        let path = normal_path(&file.path)?;
        if !seen.insert(path.to_ascii_lowercase()) {
            return Err(BundleError::Duplicate(short(&path)));
        }
        let content = file
            .content
            .trim_start_matches('\u{feff}')
            .replace("\r\n", "\n");
        if !keep(&path, &content) {
            skipped += 1;
            continue;
        }
        let (content, changed) = scrub_text(&content, identity);
        redacted |= changed;
        kept.push(SourceFile { path, content });
    }
    if kept.is_empty() {
        return Err(BundleError::NothingKept);
    }
    kept.sort_by(|a, b| a.path.cmp(&b.path));
    let notes = notes.map(|text| {
        let (text, changed) = scrub_text(&text, identity);
        redacted |= changed;
        text
    });
    let tokens = estimate_tokens(&kept, notes.as_deref());
    if tokens > MAX_TOKENS {
        return Err(BundleError::TooManyTokens(tokens));
    }
    Ok(Bundle {
        files: kept,
        notes,
        skipped,
        redacted,
        tokens: tokens as u32,
    })
}

/// Three bytes per token. Code tokenizes at about four, so this is a safe bound.
fn estimate_tokens(files: &[SourceFile], notes: Option<&str>) -> usize {
    let bytes = files
        .iter()
        .map(|file| file.path.len() + file.content.len() + 24)
        .sum::<usize>()
        + notes.map_or(0, str::len);
    bytes.div_ceil(3)
}

fn short(path: &str) -> String {
    path.chars().take(80).collect()
}

fn normal_path(raw: &str) -> Result<String, BundleError> {
    let path = raw.trim().replace('\\', "/");
    let path = path.trim_start_matches("./");
    let bad = path.is_empty()
        || path.len() > MAX_PATH
        || path.starts_with('/')
        || path.contains(':')
        || path.chars().any(char::is_control)
        || path
            .split('/')
            .any(|part| part.is_empty() || part == "." || part == "..");
    if bad {
        Err(BundleError::Path(short(raw)))
    } else {
        Ok(path.to_owned())
    }
}

fn keep(path: &str, content: &str) -> bool {
    let lower = path.to_ascii_lowercase();
    let mut parts: Vec<&str> = lower.split('/').collect();
    let name = parts.pop().unwrap_or_default();
    if parts
        .iter()
        .any(|dir| dir.starts_with('.') || SKIP_DIRS.contains(dir))
        || name.starts_with('.')
        || LOCKFILES.contains(&name)
        || name.ends_with(".lock")
        || GENERATED_SUFFIXES.iter().any(|end| name.ends_with(end))
        || name.ends_with(".map")
    {
        return false;
    }
    let extension = name.rsplit_once('.').map(|(_, ext)| ext);
    let data = extension.is_some_and(|ext| DATA_EXTENSIONS.contains(&ext));
    let source = match extension {
        Some(ext) if SECRET_EXTENSIONS.contains(&ext) => return false,
        Some(ext) => SOURCE_EXTENSIONS.contains(&ext) || data,
        None => SOURCE_NAMES.contains(&name),
    } || matches!(name, "cmakelists.txt" | "go.mod" | "build.gradle.kts");
    if !source || content.trim().is_empty() || (data && content.len() > MAX_DATA_BYTES) {
        return false;
    }
    // Binary or terminal control data.
    if content
        .chars()
        .any(|c| c.is_control() && !c.is_whitespace())
    {
        return false;
    }
    if content.lines().any(|line| line.len() > MAX_LINE)
        || (content.len() > 3_000 && content.len() / content.lines().count().max(1) > 300)
    {
        return false;
    }
    let head: String = content
        .lines()
        .take(12)
        .collect::<Vec<_>>()
        .join("\n")
        .to_lowercase();
    !GENERATED_MARKERS.iter().any(|marker| head.contains(marker))
}

/// Remove personal data from player text: the shared PII filter in code mode,
/// then whole word matches of the owner's own identity values.
pub fn scrub_text(text: &str, identity: &[&str]) -> (String, bool) {
    let mut out = String::with_capacity(text.len());
    let mut redacted = false;
    let mut rest = text;
    while !rest.is_empty() {
        let mut end = rest.len().min(CHUNK);
        while !rest.is_char_boundary(end) {
            end -= 1;
        }
        if end < rest.len() {
            // Cut after a line end so that a word is never split.
            end = rest[..end].rfind('\n').map_or(end, |at| at + 1);
        }
        let (chunk, next) = rest.split_at(end);
        match crate::pii::scrub_code(chunk) {
            Ok(result) => {
                redacted |= result.redacted;
                out.push_str(&result.text);
            }
            // The filter cannot read this part. Never send it.
            Err(_) => {
                redacted = true;
                out.push_str("[removed]\n");
            }
        }
        rest = next;
    }
    for value in identity {
        let value = value.trim();
        if value.chars().count() < 3 {
            continue;
        }
        let (next, changed) = remove_word(&out, value);
        redacted |= changed;
        out = next;
    }
    (out, redacted)
}

/// Case-insensitive whole word replacement. Word characters are letters,
/// digits and `_`.
fn remove_word(text: &str, value: &str) -> (String, bool) {
    let lower = text.to_lowercase();
    let needle = value.to_lowercase();
    // Lowercase can change byte lengths. Then compare per character instead.
    if lower.len() != text.len() || needle.len() != value.len() {
        return remove_word_slow(text, &needle);
    }
    let word = |c: Option<char>| c.is_some_and(|c| c.is_alphanumeric() || c == '_');
    let mut out = String::with_capacity(text.len());
    let mut position = 0;
    let mut changed = false;
    let mut from = 0;
    while let Some(found) = lower[from..].find(&needle) {
        let start = from + found;
        let end = start + needle.len();
        if !word(text[..start].chars().next_back()) && !word(text[end..].chars().next()) {
            out.push_str(&text[position..start]);
            out.push_str("[personal data removed]");
            position = end;
            changed = true;
        }
        from = end;
    }
    out.push_str(&text[position..]);
    (out, changed)
}

fn remove_word_slow(text: &str, needle: &str) -> (String, bool) {
    let chars: Vec<char> = text.chars().collect();
    let target: Vec<char> = needle.chars().collect();
    let word = |c: Option<&char>| c.is_some_and(|c| c.is_alphanumeric() || *c == '_');
    let mut out = String::with_capacity(text.len());
    let mut changed = false;
    let mut at = 0;
    while at < chars.len() {
        let end = at + target.len();
        let hit = end <= chars.len()
            && chars[at..end]
                .iter()
                .zip(&target)
                .all(|(a, b)| a.to_lowercase().eq(b.to_lowercase()))
            && !word(at.checked_sub(1).and_then(|i| chars.get(i)))
            && !word(chars.get(end));
        if hit {
            out.push_str("[personal data removed]");
            changed = true;
            at = end;
        } else {
            out.push(chars[at]);
            at += 1;
        }
    }
    (out, changed)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn file(path: &str, content: &str) -> SourceFile {
        SourceFile {
            path: path.into(),
            content: content.into(),
        }
    }

    #[test]
    fn keeps_source_and_skips_locks_vendored_generated_minified_and_binary() {
        let bundle = filter(
            vec![
                file("src/main.rs", "fn main() {}\n"),
                file(".\\src\\Locker.java", "class Locker {}\r\n"),
                file("README.md", "# Notes\n"),
                file("Cargo.lock", "[[package]]\n"),
                file("web/package-lock.json", "{}"),
                file("node_modules/x/index.js", "module.exports = 1;\n"),
                file("vendor/lib.go", "package lib\n"),
                file("target/debug/out.rs", "fn x() {}\n"),
                file(".git/config", "[core]\n"),
                file(".env", "KEY=1\n"),
                file("app.min.js", "var a=1;\n"),
                file("api.pb.go", "package api\n"),
                file("gen.ts", "// @generated by a tool\nexport const x = 1;\n"),
                file("bundle.js", &format!("var a={};\n", "1".repeat(2_000))),
                file("logo.png", "PNG"),
                file("blob.rs", "fn a() {}\u{0}"),
                file("server.key", "secret"),
                file("fixtures/big.json", &format!("[{}]", "1,".repeat(10_000))),
                file("empty.py", "  \n"),
            ],
            Some("  I used one lock per locker.  ".into()),
            &[],
        )
        .unwrap();
        let paths: Vec<&str> = bundle.files.iter().map(|f| f.path.as_str()).collect();
        assert_eq!(paths, ["README.md", "src/Locker.java", "src/main.rs"]);
        assert_eq!(bundle.skipped, 16);
        assert_eq!(bundle.files[1].content, "class Locker {}\n");
        assert_eq!(bundle.notes.as_deref(), Some("I used one lock per locker."));
        assert!(!bundle.redacted);
    }

    #[test]
    fn caps_reject_with_a_clear_error() {
        assert_eq!(filter(vec![], None, &[]), Err(BundleError::Empty));
        let many = (0..=MAX_FILES)
            .map(|i| file(&format!("f{i}.rs"), "x"))
            .collect();
        assert_eq!(filter(many, None, &[]), Err(BundleError::TooManyFiles));
        let large = vec![file("a.rs", &"a\n".repeat(MAX_RAW_BYTES / 2 + 1))];
        assert_eq!(filter(large, None, &[]), Err(BundleError::TooLarge));
        // Under the raw cap, but over the token estimate.
        let lines = "let value = compute(1);\n".repeat(MAX_RAW_BYTES / 25);
        let tokens = filter(
            vec![
                file("a.rs", &lines[..lines.len() / 2]),
                file("b.rs", &lines[..lines.len() / 2]),
            ],
            None,
            &[],
        );
        assert!(matches!(tokens, Err(BundleError::TooManyTokens(n)) if n > MAX_TOKENS));
        assert!(
            BundleError::TooManyTokens(41_000)
                .to_string()
                .contains("about 41000 tokens")
        );
        assert_eq!(
            filter(vec![file("a.rs", "x"), file("A.rs", "y")], None, &[]),
            Err(BundleError::Duplicate("A.rs".into()))
        );
        for bad in ["/etc/passwd", "../a.rs", "a//b.rs", "C:/a.rs", ""] {
            assert!(matches!(
                filter(vec![file(bad, "x")], None, &[]),
                Err(BundleError::Path(_))
            ));
        }
        assert_eq!(
            filter(
                vec![file("a.rs", "x")],
                Some("n".repeat(MAX_NOTES_CHARS + 1)),
                &[]
            ),
            Err(BundleError::Notes)
        );
        assert_eq!(
            filter(vec![file("a.png", "x")], None, &[]),
            Err(BundleError::NothingKept)
        );
        for error in [
            BundleError::TooLarge,
            BundleError::NothingKept,
            BundleError::Notes,
        ] {
            assert!(!error.to_string().contains('\u{2014}'));
        }
    }

    #[test]
    fn personal_data_and_the_owner_identity_are_removed() {
        let bundle = filter(
            vec![file(
                "src/Owner.java",
                "// Author: Ana Lima (ana@example.test)\n@Override\nString ana_lima() { return \"call +1 415 555 1234\"; }\nint analysis = 1;\n",
            )],
            Some("Ask ana about it.".into()),
            &["ana", "Ana Lima", "ana@example.test", "x"],
        )
        .unwrap();
        let text = &bundle.files[0].content;
        assert!(bundle.redacted);
        assert!(!text.contains("ana@example.test"));
        assert!(!text.contains("Ana Lima"));
        assert!(!text.contains("555 1234"));
        assert!(text.contains("@Override"));
        // Whole words only: identifiers that contain the handle stay.
        assert!(text.contains("ana_lima()"));
        assert!(text.contains("analysis"));
        assert_eq!(
            bundle.notes.as_deref(),
            Some("Ask [personal data removed] about it.")
        );
    }

    #[test]
    fn long_files_are_filtered_in_parts() {
        let mut content = String::new();
        for i in 0..2_000 {
            content.push_str(&format!("fn f{i}() {{ /* ana@example.test */ }}\n"));
        }
        let (text, redacted) = scrub_text(&content, &[]);
        assert!(redacted);
        assert!(!text.contains('@'));
        assert_eq!(text.lines().count(), 2_000);
        let (text, _) = scrub_text("Ärger ÄRGER ärger", &["ärger"]);
        assert_eq!(text.matches("[personal data removed]").count(), 3);
    }
}
