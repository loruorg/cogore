//! Private, locked translation attempts. This is not a publication format.
use crate::{Result, expected, source::LOCALES};
use cogore_content::LevelText;
use cogore_llm::content_translation::{TranslationReview, VerifiedTranslation};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::{
    collections::BTreeMap,
    fs::{self, File, OpenOptions},
    io::{Read, Write},
    path::{Path, PathBuf},
    sync::atomic::{AtomicU64, Ordering},
};

const MAX_BYTES: usize = 64 * 1024 * 1024;
const MAX_RECORDS: usize = 10_000;
static TEMP: AtomicU64 = AtomicU64::new(0);

pub fn hash(value: &impl Serialize) -> Result<String> {
    Ok(cogore_content::sha256(&serde_json::to_vec(value)?))
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Binding {
    pub text_id: String,
    pub locale: String,
    pub source_hash: String,
    pub level_hash: String,
    pub task_hash: String,
    pub glossary_hash: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub page_challenges: Option<Vec<String>>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(tag = "state", rename_all = "camelCase", deny_unknown_fields)]
pub enum Phase<T = LevelText> {
    Ready,
    GenerationUnknown,
    Candidate { text: T },
    QaUnknown { text: T },
    Review { reason: String },
    Accepted { result: VerifiedTranslation<T> },
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Record<T = LevelText> {
    pub binding: Binding,
    pub consumed: u8,
    origin: Origin,
    pub phase: Phase<T>,
    publication_base: Publication,
    publication: Option<Publication>,
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
enum Origin {
    New,
    LegacyReview,
}

/// Exact per-ID old/new values make interrupted publication idempotent.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct Publication {
    old_text: Option<String>,
    old_proof: Option<String>,
    old_review: Option<String>,
}

#[derive(Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct Snapshot<T> {
    version: u32,
    source_root: PathBuf,
    sequence: u64,
    records: Vec<Record<T>>,
}

pub struct TypedStore<T> {
    root: PathBuf,
    folder: PathBuf,
    snapshot: Snapshot<T>,
    _lock: File,
    poisoned: bool,
    #[cfg(test)]
    fault: Option<&'static str>,
}

fn checked_file(path: &Path) -> Result<Option<Vec<u8>>> {
    let metadata = match fs::symlink_metadata(path) {
        Ok(value) => value,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(error) => return Err(error.into()),
    };
    if !metadata.is_file() || metadata.len() > MAX_BYTES as u64 {
        return Err("Translation store file type or size is invalid".into());
    }
    let mut bytes = Vec::new();
    File::open(path)?
        .take(MAX_BYTES as u64 + 1)
        .read_to_end(&mut bytes)?;
    if bytes.len() > MAX_BYTES {
        return Err("Translation store file is too large".into());
    }
    Ok(Some(bytes))
}

fn directory(path: &Path) -> Result<()> {
    if let Some(parent) = path.parent()
        && parent != path
    {
        directory(parent)?;
    }
    match fs::symlink_metadata(path) {
        Ok(meta) if meta.is_dir() => return Ok(()),
        Ok(_) => return Err("Translation directory is not a real directory".into()),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
        Err(error) => return Err(error.into()),
    }
    let mut builder = fs::DirBuilder::new();
    #[cfg(unix)]
    {
        use std::os::unix::fs::DirBuilderExt;
        builder.mode(0o700);
    }
    builder.create(path)?;
    if let Some(parent) = path.parent() {
        File::open(parent)?.sync_all()?;
    }
    Ok(())
}

fn private_file(path: &Path, create_new: bool) -> Result<File> {
    if let Ok(meta) = fs::symlink_metadata(path)
        && !meta.is_file()
    {
        return Err("Translation lock is not a regular file".into());
    }
    let mut options = OpenOptions::new();
    options.read(true).write(true);
    if create_new {
        options.create_new(true);
    } else {
        options.create(true);
    }
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        options.mode(0o600);
    }
    Ok(options.open(path)?)
}

fn row(path: &Path, id: &str) -> Result<Option<Value>> {
    let Some(bytes) = checked_file(path)? else {
        return Ok(None);
    };
    let value: BTreeMap<String, Value> = serde_json::from_slice(&bytes)?;
    Ok(value.get(id).cloned())
}

fn row_hash(value: &Option<Value>) -> Result<Option<String>> {
    value.as_ref().map(hash).transpose()
}

mod sealed {
    pub trait Sealed {}
    impl Sealed for cogore_content::LevelText {}
    impl Sealed for cogore_llm::content_translation::authored_page::AuthoredPage {}
}
pub trait AttemptText: sealed::Sealed + Clone + Serialize + serde::de::DeserializeOwned {
    const FOLDER: &'static str;
    fn text_path(root: &Path, binding: &Binding) -> Result<PathBuf>;
}
impl AttemptText for LevelText {
    const FOLDER: &'static str = "v1";
    fn text_path(root: &Path, b: &Binding) -> Result<PathBuf> {
        if b.page_challenges.is_some() {
            return Err("Level attempts cannot carry a page scope".into());
        }
        let path = root.join("packages/content/text").join(&b.locale);
        if let Some(n) = b
            .text_id
            .strip_prefix("reserve-")
            .and_then(|v| v.parse::<u8>().ok())
            && (1..=30).contains(&n)
            && b.text_id == format!("reserve-{n:02}")
        {
            return Ok(path
                .join("daily-reserve")
                .join(format!("{}.json", b.text_id)));
        }
        let row = expected::LEVELS
            .iter()
            .find(|r| r.id == b.text_id)
            .ok_or("Unknown translation text ID")?;
        Ok(path
            .join("levels")
            .join(row.world)
            .join(format!("{}.json", b.text_id)))
    }
}
impl AttemptText for cogore_llm::content_translation::authored_page::AuthoredPage {
    const FOLDER: &'static str = "v1-pages";
    fn text_path(root: &Path, binding: &Binding) -> Result<PathBuf> {
        let ids = binding
            .page_challenges
            .as_ref()
            .ok_or("Page attempts need an exact challenge set")?;
        if ids.is_empty()
            || ids.windows(2).any(|w| w[0] >= w[1])
            || ids.iter().any(|id| {
                !cogore_llm::content_translation::authored_page::valid_id(&format!(
                    "challenge:{id}"
                ))
            })
            || (binding.text_id != "challenge-index"
                && (ids.len() != 1 || binding.text_id != format!("challenge:{}", ids[0])))
        {
            return Err("Page attempt challenge scope is invalid".into());
        }
        if !cogore_llm::content_translation::authored_page::valid_id(&binding.text_id) {
            return Err("Unknown authored page ID".into());
        }
        Ok(root
            .join("packages/content/text")
            .join(&binding.locale)
            .join("pages")
            .join(format!("{}.json", binding.text_id.replace(':', "-"))))
    }
}
pub type Store = TypedStore<LevelText>;
pub type PageStore = TypedStore<cogore_llm::content_translation::authored_page::AuthoredPage>;

impl<T: AttemptText> TypedStore<T> {
    pub fn open(root: &Path) -> Result<Self> {
        let root = root.canonicalize()?;
        let folder = root
            .join(".local/content-translation-attempts")
            .join(T::FOLDER);
        // Check each component, including existing parents, before file access.
        for part in [
            root.join(".local"),
            root.join(".local/content-translation-attempts"),
            folder.clone(),
            root.join(".local/content-translation-attempts/v1"),
        ] {
            directory(&part)?;
        }
        let lock = private_file(
            &root.join(".local/content-translation-attempts/v1/lock"),
            false,
        )?;
        lock.try_lock()
            .map_err(|_| "Another process holds the translation attempt store")?;
        File::open(&folder)?.sync_all()?;
        let state = checked_file(&folder.join("state.json"))?;
        let snapshot = match state {
            Some(bytes) => serde_json::from_slice(&bytes)?,
            None => Snapshot {
                version: 1,
                source_root: root.clone(),
                sequence: 0,
                records: vec![],
            },
        };
        let value = Self {
            root,
            folder,
            snapshot,
            _lock: lock,
            poisoned: false,
            #[cfg(test)]
            fault: None,
        };
        value.validate(&value.snapshot)?;
        Ok(value)
    }

    fn validate(&self, snapshot: &Snapshot<T>) -> Result<()> {
        if snapshot.version != 1
            || snapshot.source_root != self.root
            || snapshot.records.len() > MAX_RECORDS
        {
            return Err("Translation attempt store version, root or count is invalid".into());
        }
        let mut seen = std::collections::BTreeSet::new();
        for record in &snapshot.records {
            let b = &record.binding;
            let digest = |v: &str| {
                v.len() == 64
                    && v.bytes()
                        .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
            };
            if !LOCALES.contains(&b.locale.as_str())
                || b.locale == "en"
                || ![
                    &b.source_hash,
                    &b.level_hash,
                    &b.task_hash,
                    &b.glossary_hash,
                ]
                .iter()
                .all(|v| digest(v))
                || record.consumed > 2
                || !seen.insert((&b.locale, &b.text_id, &b.source_hash))
            {
                return Err("Translation attempt identity or count is invalid".into());
            }
            self.text_path(b)?;
            let ready = matches!(record.phase, Phase::Ready);
            if ready != (record.consumed == 0) || (ready && !matches!(record.origin, Origin::New)) {
                return Err("Translation attempt phase is invalid".into());
            }
            if matches!(record.origin, Origin::LegacyReview)
                && record.consumed == 1
                && !matches!(record.phase, Phase::Review { .. })
            {
                return Err(
                    "An imported first review cannot contain a dispatched candidate".into(),
                );
            }
            match &record.phase {
                Phase::Review { reason } if reason.is_empty() || reason.len() > 16_384 => {
                    return Err("Translation review is invalid".into());
                }
                Phase::Accepted { result } => {
                    let proof = &result.proof;
                    if proof.level_id != b.text_id
                        || serde_json::to_value(proof.locale)? != b.locale
                        || proof.source_hash != b.source_hash
                        || proof.task_hash != b.task_hash
                        || proof.glossary_hash != b.glossary_hash
                        || proof.text_hash != hash(&result.text)?
                        || cogore_llm::jev::gate("translation_qa", &proof.decisions)
                            != cogore_llm::jev::Gate::Pass
                    {
                        return Err("Saved translation proof is invalid".into());
                    }
                }
                _ => {}
            }
            if [
                &record.publication_base.old_text,
                &record.publication_base.old_proof,
                &record.publication_base.old_review,
            ]
            .iter()
            .any(|v| v.as_ref().is_some_and(|v| !digest(v)))
            {
                return Err("Translation publication base is invalid".into());
            }
            if let Some(p) = &record.publication
                && (p != &record.publication_base
                    || !matches!(record.phase, Phase::Accepted { .. } | Phase::Review { .. })
                    || [&p.old_text, &p.old_proof, &p.old_review]
                        .iter()
                        .any(|v| v.as_ref().is_some_and(|v| !digest(v))))
            {
                return Err("Translation publication receipt is invalid".into());
            }
            if serde_json::to_vec(&record.phase)?.len()
                > 2 * cogore_llm::content_translation::authored_page::MAX_PAGE_BYTES
            {
                return Err("Translation phase is too large".into());
            }
        }
        Ok(())
    }

    fn check(&self) -> Result<()> {
        if self.poisoned {
            Err("Translation store stopped after an I/O failure".into())
        } else {
            Ok(())
        }
    }

    fn atomic(&mut self, path: &Path, bytes: &[u8]) -> Result<()> {
        self.check()?;
        let result = (|| -> Result<()> {
            if bytes.len() > MAX_BYTES {
                return Err("Translation state exceeds its byte limit".into());
            }
            let parent = path.parent().ok_or("Missing translation parent")?;
            directory(parent)?;
            checked_file(path)?;
            let temporary = parent.join(format!(
                ".translation-{}-{}.tmp",
                std::process::id(),
                TEMP.fetch_add(1, Ordering::Relaxed)
            ));
            let mut file = private_file(&temporary, true)?;
            file.write_all(bytes)?;
            #[cfg(test)]
            if self.fault == Some("before-file-sync") {
                return Err("injected before file sync".into());
            }
            file.sync_all()?;
            #[cfg(test)]
            if self.fault == Some("before-rename") {
                return Err("injected before rename".into());
            }
            fs::rename(&temporary, path)?;
            #[cfg(test)]
            if self.fault == Some("after-rename") {
                return Err("injected after rename".into());
            }
            File::open(parent)?.sync_all()?;
            Ok(())
        })();
        if result.is_err() {
            self.poisoned = true;
        }
        result
    }

    fn commit(&mut self, mut snapshot: Snapshot<T>) -> Result<()> {
        self.check()?;
        snapshot.sequence = self
            .snapshot
            .sequence
            .checked_add(1)
            .ok_or("Translation sequence overflow")?;
        snapshot.records.sort_by(|a, b| {
            (
                &a.binding.locale,
                &a.binding.text_id,
                &a.binding.source_hash,
            )
                .cmp(&(
                    &b.binding.locale,
                    &b.binding.text_id,
                    &b.binding.source_hash,
                ))
        });
        self.validate(&snapshot)?;
        self.atomic(
            &self.folder.join("state.json"),
            &serde_json::to_vec_pretty(&snapshot)?,
        )?;
        self.snapshot = snapshot;
        Ok(())
    }

    fn index(&self, binding: &Binding) -> Result<usize> {
        self.snapshot
            .records
            .iter()
            .position(|r| &r.binding == binding)
            .ok_or_else(|| "Translation record is missing or changed".into())
    }

    pub fn bindings(&self) -> Vec<Binding> {
        self.snapshot
            .records
            .iter()
            .map(|r| r.binding.clone())
            .collect()
    }

    pub fn record(&self, binding: &Binding) -> Result<&Record<T>> {
        Ok(&self.snapshot.records[self.index(binding)?])
    }

    pub fn ensure(&mut self, binding: Binding, legacy: Option<&TranslationReview>) -> Result<()> {
        self.check()?;
        if let Some(record) =
            self.snapshot.records.iter().find(|r| {
                r.binding.locale == binding.locale && r.binding.text_id == binding.text_id
            })
        {
            if record.binding.source_hash != binding.source_hash {
                return Err(format!(
                    "Source version changed for {}: {} -> {}; attempts were kept",
                    binding.text_id, record.binding.source_hash, binding.source_hash
                )
                .into());
            }
            if record.binding != binding {
                return Err(
                    "Translation spec, task or glossary version changed; attempts were kept".into(),
                );
            }
            return Ok(());
        }
        let (consumed, origin, phase) = if let Some(old) = legacy {
            if old.source_hash != binding.source_hash {
                return Err(format!(
                    "Source version changed for {}: {} -> {}; attempts were kept",
                    binding.text_id, old.source_hash, binding.source_hash
                )
                .into());
            }
            if !(1..=2).contains(&old.attempts) {
                return Err("Legacy translation review has invalid attempts".into());
            }
            (
                old.attempts,
                Origin::LegacyReview,
                Phase::Review {
                    reason: old.reason.clone(),
                },
            )
        } else {
            (0, Origin::New, Phase::Ready)
        };
        let mut next = self.snapshot.clone();
        let publication_base = self.base(&binding)?;
        next.records.push(Record {
            binding,
            consumed,
            origin,
            phase,
            publication_base,
            publication: None,
        });
        self.commit(next)
    }

    pub fn consume(&mut self, bindings: &[Binding]) -> Result<()> {
        if !(1..=20).contains(&bindings.len()) {
            return Err("Invalid translation batch size".into());
        }
        if self
            .snapshot
            .records
            .iter()
            .any(|r| r.publication.is_some())
        {
            return Err("Translation publication must finish before dispatch".into());
        }
        let mut next = self.snapshot.clone();
        let mut seen = std::collections::BTreeSet::new();
        for binding in bindings {
            let index = self.index(binding)?;
            if !seen.insert(index) {
                return Err("Duplicate translation attempt".into());
            }
            let r = &mut next.records[index];
            if self.base(binding)? != r.publication_base {
                return Err("Translation source publication changed outside this store".into());
            }
            if r.publication.is_some()
                || r.consumed >= 2
                || (r.consumed == 1 && bindings.len() != 1)
                || !matches!(r.phase, Phase::Ready | Phase::Review { .. })
            {
                return Err("Translation attempt is exhausted or not ready".into());
            }
            r.consumed += 1;
            r.phase = Phase::GenerationUnknown;
        }
        self.commit(next)
    }

    pub fn generated(
        &mut self,
        candidates: &BTreeMap<String, T>,
        reviews: &BTreeMap<String, String>,
        bindings: &[Binding],
    ) -> Result<()> {
        let mut next = self.snapshot.clone();
        if candidates.len() + reviews.len() != bindings.len() {
            return Err("Generation result IDs differ".into());
        }
        for b in bindings {
            let i = self.index(b)?;
            if !matches!(next.records[i].phase, Phase::GenerationUnknown) {
                return Err("Generation was not consumed".into());
            }
            next.records[i].phase = match (candidates.get(&b.text_id), reviews.get(&b.text_id)) {
                (Some(text), None) => Phase::Candidate { text: text.clone() },
                (None, Some(reason)) => Phase::Review {
                    reason: reason.clone(),
                },
                _ => return Err("Generation result IDs differ".into()),
            };
            if matches!(next.records[i].phase, Phase::Review { .. }) {
                next.records[i].publication = Some(next.records[i].publication_base.clone());
            }
        }
        self.commit(next)?;
        self.finish_publications()
    }

    pub fn judging(&mut self, binding: &Binding) -> Result<T> {
        if self
            .snapshot
            .records
            .iter()
            .any(|r| r.publication.is_some())
        {
            return Err("Translation publication must finish before QA dispatch".into());
        }
        let i = self.index(binding)?;
        let Phase::Candidate { text } = &self.snapshot.records[i].phase else {
            return Err("QA candidate is not ready".into());
        };
        let text = text.clone();
        let mut next = self.snapshot.clone();
        next.records[i].phase = Phase::QaUnknown { text: text.clone() };
        self.commit(next)?;
        Ok(text)
    }

    pub fn reviewed(&mut self, binding: &Binding, reason: String) -> Result<()> {
        let i = self.index(binding)?;
        if !matches!(
            self.snapshot.records[i].phase,
            Phase::GenerationUnknown | Phase::QaUnknown { .. }
        ) {
            return Err("No unknown translation request to review".into());
        }
        let mut next = self.snapshot.clone();
        next.records[i].phase = Phase::Review { reason };
        next.records[i].publication = Some(next.records[i].publication_base.clone());
        self.commit(next)?;
        self.finish_publications()
    }

    pub fn accepted(&mut self, binding: &Binding, result: VerifiedTranslation<T>) -> Result<()> {
        let i = self.index(binding)?;
        let Phase::QaUnknown { text } = &self.snapshot.records[i].phase else {
            return Err("No consumed QA request".into());
        };
        if hash(text)? != hash(&result.text)? {
            return Err("QA result changed its candidate".into());
        }
        let mut next = self.snapshot.clone();
        next.records[i].phase = Phase::Accepted { result };
        next.records[i].publication = Some(next.records[i].publication_base.clone());
        self.commit(next)?;
        self.finish_publications()
    }

    pub fn recover(&mut self, binding: &Binding) -> Result<()> {
        self.finish_publications()?;
        if matches!(
            self.record(binding)?.phase,
            Phase::GenerationUnknown | Phase::QaUnknown { .. }
        ) {
            self.reviewed(binding,"The previous request was interrupted. Its result is unknown; the attempt remains used.".into())?;
        }
        Ok(())
    }

    fn locale_path(&self, b: &Binding) -> PathBuf {
        self.root.join("packages/content/text").join(&b.locale)
    }

    fn text_path(&self, b: &Binding) -> Result<PathBuf> {
        T::text_path(&self.root, b)
    }

    fn base(&self, b: &Binding) -> Result<Publication> {
        let path = self.locale_path(b);
        Ok(Publication {
            old_text: checked_file(&self.text_path(b)?)?.map(|v| cogore_content::sha256(&v)),
            old_proof: row_hash(&row(&path.join("_qa.json"), &b.text_id)?)?,
            old_review: row_hash(&row(&path.join("_review.json"), &b.text_id)?)?,
        })
    }

    fn publish_row(
        &mut self,
        path: &Path,
        id: &str,
        old: &Option<String>,
        new: Option<Value>,
    ) -> Result<()> {
        let mut rows: BTreeMap<String, Value> = checked_file(path)?
            .map(|v| serde_json::from_slice(&v))
            .transpose()?
            .unwrap_or_default();
        let current = row_hash(&rows.get(id).cloned())?;
        if current == row_hash(&new)? {
            return Ok(());
        }
        if &current != old {
            return Err("Translation publication found an unrelated row edit".into());
        }
        if let Some(value) = new {
            rows.insert(id.into(), value);
        } else {
            rows.remove(id);
        }
        self.atomic(path, &serde_json::to_vec_pretty(&rows)?)
    }

    pub fn finish_publications(&mut self) -> Result<()> {
        self.check()?;
        let pending: Vec<_> = self
            .snapshot
            .records
            .iter()
            .filter(|r| r.publication.is_some())
            .cloned()
            .collect();
        for record in pending {
            #[cfg(test)]
            if self.fault == Some("before-publication") {
                return Err("injected before publication".into());
            }
            let b = &record.binding;
            let p = record.publication.as_ref().unwrap();
            let locale = self.locale_path(b);
            match &record.phase {
                Phase::Accepted { result } => {
                    let bytes = serde_json::to_vec_pretty(&result.text)?;
                    let path = self.text_path(b)?;
                    let current = checked_file(&path)?.map(|v| cogore_content::sha256(&v));
                    if current != Some(cogore_content::sha256(&bytes)) {
                        if current != p.old_text {
                            return Err(
                                "Translation publication found an unrelated text edit".into()
                            );
                        }
                        self.atomic(&path, &bytes)?;
                    }
                    #[cfg(test)]
                    if self.fault == Some("after-text") {
                        return Err("injected after text".into());
                    }
                    self.publish_row(
                        &locale.join("_qa.json"),
                        &b.text_id,
                        &p.old_proof,
                        Some(serde_json::to_value(&result.proof)?),
                    )?;
                    #[cfg(test)]
                    if self.fault == Some("after-proof") {
                        return Err("injected after proof".into());
                    }
                    self.publish_row(
                        &locale.join("_review.json"),
                        &b.text_id,
                        &p.old_review,
                        None,
                    )?;
                }
                Phase::Review { reason } => {
                    let review = TranslationReview {
                        source_hash: b.source_hash.clone(),
                        attempts: record.consumed,
                        reason: reason.clone(),
                    };
                    self.publish_row(
                        &locale.join("_review.json"),
                        &b.text_id,
                        &p.old_review,
                        Some(serde_json::to_value(review)?),
                    )?;
                }
                _ => return Err("Invalid pending publication phase".into()),
            }
            let mut next = self.snapshot.clone();
            let i = self.index(b)?;
            let mut new_base = record.publication_base.clone();
            match &record.phase {
                Phase::Accepted { result } => {
                    new_base.old_text = Some(cogore_content::sha256(&serde_json::to_vec_pretty(
                        &result.text,
                    )?));
                    new_base.old_proof = Some(hash(&serde_json::to_value(&result.proof)?)?);
                    new_base.old_review = None;
                }
                Phase::Review { reason } => {
                    new_base.old_review = Some(hash(&serde_json::to_value(TranslationReview {
                        source_hash: b.source_hash.clone(),
                        attempts: record.consumed,
                        reason: reason.clone(),
                    })?)?);
                }
                _ => unreachable!(),
            }
            next.records[i].publication_base = new_base;
            next.records[i].publication = None;
            self.commit(next)?;
        }
        Ok(())
    }
}

#[cfg(test)]
#[path = "attempts_tests.rs"]
mod tests;
