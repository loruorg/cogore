//! Complete authored challenge-page inputs. This uses the existing translation proof.
use super::{attempts, glossary, locale_value, read_or_empty};
use crate::{
    Result,
    source::{Source, read_json},
};
use cogore_content::{
    ChallengeText, CorePack, LevelText, Locale, LocalePack, PackAsset, PackManifest, sha256,
};
use cogore_llm::content_translation::{
    self, TranslationProof,
    authored_page::{self, AuthoredPage, SeoText},
};
use serde::{Deserialize, Serialize};
use std::{
    collections::{BTreeMap, BTreeSet},
    fs,
    path::{Path, PathBuf},
};

pub mod qa;
pub mod release;

#[derive(Clone, Deserialize)]
#[serde(deny_unknown_fields)]
struct PageCopy {
    catalog: SeoText,
    challenges: BTreeMap<String, SeoText>,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Metadata {
    schema: u32,
    locales: BTreeMap<Locale, PageCopy>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct PathIndex {
    schema: u32,
    packs: Vec<PackAsset>,
}

pub struct Inputs {
    pub root: PathBuf,
    pub manifest: PackManifest,
    pub core: CorePack,
    pub metadata_hash: String,
    metadata: Metadata,
    locales: BTreeMap<Locale, LocalePack>,
    ui: BTreeMap<Locale, BTreeMap<String, String>>,
    pub ui_hashes: BTreeMap<Locale, String>,
    path_titles: BTreeMap<(Locale, String), String>,
}

pub fn locale_name(locale: Locale) -> Result<String> {
    serde_json::to_value(locale)?
        .as_str()
        .map(str::to_owned)
        .ok_or("Invalid locale".into())
}
pub fn digest(value: &str) -> bool {
    value.len() == 64
        && value
            .bytes()
            .all(|c| c.is_ascii_digit() || (b'a'..=b'f').contains(&c))
}
fn bounded_file(path: &Path) -> Result<Vec<u8>> {
    let meta = fs::symlink_metadata(path)?;
    if !meta.is_file() || meta.len() > 32 * 1024 * 1024 {
        return Err("Page source must be a bounded regular file".into());
    }
    Ok(fs::read(path)?)
}
fn asset(root: &Path, value: &PackAsset) -> Result<Vec<u8>> {
    if !digest(&value.sha256)
        || value.bytes == 0
        || value.bytes > 32 * 1024 * 1024
        || !value.path.split('/').all(|p| {
            !p.is_empty()
                && p != "."
                && p != ".."
                && p.bytes()
                    .all(|b| b.is_ascii_alphanumeric() || b"._-".contains(&b))
        })
    {
        return Err("Page source asset descriptor is invalid".into());
    }
    let file = root.join(&value.path);
    if !file.canonicalize()?.starts_with(root.canonicalize()?) {
        return Err("Page source asset is outside its pack".into());
    }
    let bytes = bounded_file(&file)?;
    if bytes.len() as u64 != value.bytes || sha256(&bytes) != value.sha256 {
        return Err("Page source asset hash or size does not match".into());
    }
    Ok(bytes)
}

/// Level titles from the Path packs of a pack folder (`path-builds.json`). A Path level, such
/// as a Path prerequisite of a challenge, has its text only in its own Path pack. The site
/// reads the title from the same file.
fn path_titles(pack: &Path) -> Result<BTreeMap<(Locale, String), String>> {
    let mut titles = BTreeMap::new();
    let index = pack.join("path-builds.json");
    if !index.exists() {
        return Ok(titles);
    }
    let index: PathIndex = serde_json::from_slice(&bounded_file(&index)?)?;
    if index.schema != 1 {
        return Err("Unsupported Path pack index".into());
    }
    for entry in &index.packs {
        let parts: Vec<_> = entry.path.split('/').collect();
        if parts.len() != 3 || parts[0] != "path" || parts[2] != "manifest.json" {
            return Err("Path pack manifest path is invalid".into());
        }
        let manifest: PackManifest = serde_json::from_slice(&asset(pack, entry)?)?;
        if manifest.schema != 1 || manifest.content_version != parts[1] || manifest.path.is_none() {
            return Err("Path pack identity is invalid".into());
        }
        let folder = pack.join("path").join(parts[1]);
        for (locale, descriptor) in &manifest.locales {
            let words: LocalePack = serde_json::from_slice(&asset(&folder, descriptor)?)?;
            if words.schema != 1
                || words.locale != *locale
                || words.content_version != manifest.content_version
            {
                return Err("Path pack locale identity is invalid".into());
            }
            for (id, text) in words.levels {
                if let Some(old) = titles.insert((*locale, id), text.title.clone())
                    && old != text.title
                {
                    return Err("A Path level has two different titles".into());
                }
            }
        }
    }
    Ok(titles)
}

/// UI key prefixes that no challenge page shows: the legal pages and code practice.
const OFF_PAGE_UI: [&str; 2] = ["legal.", "code."];

/// The UI catalog that a challenge page can show. It leaves out keys of other pages, so the
/// catalog page stays inside the page QA size limit.
fn page_ui(ui: &BTreeMap<String, String>) -> BTreeMap<String, String> {
    ui.iter()
        .filter(|(key, _)| !OFF_PAGE_UI.iter().any(|prefix| key.starts_with(prefix)))
        .map(|(key, value)| (key.clone(), value.clone()))
        .collect()
}

/// The text that the catalog page shows for one challenge: its title, focus and brief, and
/// the title of each stage. Each challenge page holds the full text. So the catalog page of
/// every challenge stays inside the page QA size limit.
fn catalog_text(words: &ChallengeText) -> ChallengeText {
    ChallengeText {
        title: words.title.clone(),
        brief: words.brief.clone(),
        focus: words.focus.clone(),
        stages: words
            .stages
            .iter()
            .map(|(id, stage)| {
                let text = LevelText {
                    title: stage.title.clone(),
                    brief: String::new(),
                    pager: None,
                    hints: Default::default(),
                    explanation: String::new(),
                    concept_card: String::new(),
                    options: None,
                    steps: None,
                    worked: BTreeMap::new(),
                };
                (id.clone(), text)
            })
            .collect(),
        burn_in: String::new(),
        attribution: String::new(),
    }
}

impl Inputs {
    pub fn load(root: &Path, pack: &Path) -> Result<Self> {
        let manifest: PackManifest =
            serde_json::from_slice(&bounded_file(&pack.join("manifest.json"))?)?;
        if manifest.schema != 1
            || manifest.content_version.is_empty()
            || !manifest.locales.contains_key(&Locale::En)
        {
            return Err("Page source manifest is incomplete".into());
        }
        let core: CorePack = serde_json::from_slice(&asset(pack, &manifest.core)?)?;
        if core.schema != 1
            || core.content_version != manifest.content_version
            || core.sim_version != manifest.sim_version
            || core.challenges.is_empty()
            || core.challenges.iter().any(|(id, c)| id != &c.spec.id)
        {
            return Err("Page source core identity is invalid".into());
        }
        let bytes = bounded_file(&root.join("apps/web/src/lib/challenge-pages.json"))?;
        let metadata: Metadata = serde_json::from_slice(&bytes)?;
        if metadata.schema != 1 {
            return Err("Unsupported challenge metadata schema".into());
        }
        let metadata_hash = sha256(&bytes);
        let mut locales = BTreeMap::new();
        let mut ui = BTreeMap::new();
        let mut ui_hashes = BTreeMap::new();
        for (locale, descriptor) in &manifest.locales {
            let pack: LocalePack = serde_json::from_slice(&asset(pack, descriptor)?)?;
            if pack.schema != 1
                || pack.locale != *locale
                || pack.content_version != manifest.content_version
            {
                return Err("Page source locale identity is invalid".into());
            }
            let bytes = bounded_file(
                &root
                    .join("packages/i18n/messages")
                    .join(format!("{}.json", locale_name(*locale)?)),
            )?;
            ui.insert(*locale, serde_json::from_slice(&bytes)?);
            ui_hashes.insert(*locale, sha256(&bytes));
            locales.insert(*locale, pack);
        }
        Ok(Self {
            root: root.to_path_buf(),
            manifest,
            core,
            metadata_hash,
            metadata,
            locales,
            ui,
            ui_hashes,
            path_titles: path_titles(pack)?,
        })
    }

    pub fn pages(&self, locale: Locale, ids: &[String]) -> Result<BTreeMap<String, AuthoredPage>> {
        let selected: BTreeSet<_> = ids.iter().collect();
        if ids.is_empty()
            || selected.len() != ids.len()
            || ids.iter().any(|id| !self.core.challenges.contains_key(id))
        {
            return Err("Page source has duplicate, absent or unknown challenge IDs".into());
        }
        let text = self
            .locales
            .get(&locale)
            .ok_or("Page locale is absent from the pack")?;
        let copy = self
            .metadata
            .locales
            .get(&locale)
            .ok_or("Page locale metadata is absent")?;
        let ui = &page_ui(self.ui.get(&locale).ok_or("Page UI locale is absent")?);
        if ui
            .get("challenge.world")
            .is_none_or(|value| value.trim().is_empty())
        {
            return Err("The challenge World label must be in the bound UI catalog".into());
        }
        let mut challenges = BTreeMap::new();
        for id in ids {
            let words = text
                .challenges
                .get(id)
                .ok_or("Complete challenge text is required; no English fallback")?;
            let spec = &self.core.challenges[id].spec;
            for stage in &spec.stages {
                let world = serde_json::to_value(stage.level.world)?;
                let key = format!("world.{}", world.as_str().ok_or("Invalid challenge world")?);
                if ui.get(&key).is_none_or(|value| value.trim().is_empty()) {
                    return Err("Every selected challenge world needs a bound UI name".into());
                }
            }
            if spec.stages.len() != words.stages.len()
                || spec
                    .stages
                    .iter()
                    .any(|s| !words.stages.contains_key(&s.id))
            {
                return Err("Challenge stage text does not match the exact content".into());
            }
            for stage in &spec.stages {
                cogore_content::validate::validate_level_text(
                    &stage.level,
                    &words.stages[&stage.id],
                )?;
            }
            challenges.insert(id.clone(), words.clone());
        }
        let mut pages = BTreeMap::new();
        let index = AuthoredPage {
            page_id: "challenge-index".into(),
            challenges: challenges
                .iter()
                .map(|(id, words)| (id.clone(), catalog_text(words)))
                .collect(),
            ui: ui.clone(),
            prerequisites: BTreeMap::new(),
            seo: copy.catalog.clone(),
        };
        pages.insert(index.page_id.clone(), index);
        for (id, words) in challenges {
            let page = AuthoredPage {
                page_id: format!("challenge:{id}"),
                challenges: [(id.clone(), words)].into(),
                ui: ui.clone(),
                prerequisites: self.core.challenges[&id]
                    .spec
                    .prerequisites
                    .iter()
                    .map(|level| {
                        // A Path level has its title in its own Path pack, in the same locale.
                        let title = text
                            .levels
                            .get(level)
                            .map(|words| words.title.clone())
                            .or_else(|| self.path_titles.get(&(locale, level.clone())).cloned())
                            .ok_or(
                                "A localized prerequisite title is required for page publication",
                            )?;
                        Ok((level.clone(), title))
                    })
                    .collect::<Result<_>>()?,
                seo: copy
                    .challenges
                    .get(&id)
                    .ok_or("Challenge metadata is missing")?
                    .clone(),
            };
            pages.insert(page.page_id.clone(), page);
        }
        if pages
            .values()
            .any(|page| !authored_page::valid_source(page).unwrap_or(false))
        {
            return Err("Authored page text or metadata is invalid".into());
        }
        Ok(pages)
    }

    pub fn binding(
        &self,
        english: &AuthoredPage,
        locale: Locale,
        terms: &BTreeMap<String, String>,
    ) -> Result<attempts::Binding> {
        let specs: BTreeMap<_, _> = english
            .challenges
            .keys()
            .map(|id| (id, &self.core.challenges[id].spec))
            .collect();
        Ok(attempts::Binding {
            text_id: english.page_id.clone(),
            locale: locale_name(locale)?,
            page_challenges: Some(english.challenges.keys().cloned().collect()),
            source_hash: authored_page::source_hash(english)?,
            level_hash: attempts::hash(&specs)?,
            task_hash: content_translation::task_hash()?,
            glossary_hash: attempts::hash(terms)?,
        })
    }

    pub fn proof(
        &self,
        locale: Locale,
        english: &AuthoredPage,
        translated: &AuthoredPage,
        terms: &BTreeMap<String, String>,
    ) -> Result<TranslationProof> {
        let proofs: BTreeMap<String, TranslationProof> = read_or_empty(
            &self
                .root
                .join("packages/content/text")
                .join(locale_name(locale)?)
                .join("_qa.json"),
        )?;
        let proof = proofs
            .get(&english.page_id)
            .ok_or("A current challenge-page translation_qa proof is required")?;
        if !authored_page::proof_matches(english, locale, terms, translated, proof)? {
            return Err(
                "Challenge-page translation_qa proof does not match the current full payload"
                    .into(),
            );
        }
        Ok(proof.clone())
    }
}

#[cfg(test)]
mod tests;
