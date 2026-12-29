//! A derived input for indexable challenge pages. Dates and QA must come from source records.
use super::*;

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct DatedSource {
    pub schema: u32,
    pub content_version: String,
    pub last_modified: String,
    pub core_sha256: String,
    pub metadata_sha256: String,
    pub locales: BTreeMap<Locale, DatedLocale>,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct DatedLocale {
    pub locale_sha256: String,
    pub ui_sha256: String,
    pub challenges: Vec<String>,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ReleaseInput {
    pub schema: u32,
    pub content_version: String,
    pub last_modified: String,
    pub core: PackAsset,
    pub metadata_sha256: String,
    pub locales: BTreeMap<Locale, ReleasedLocale>,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ReleasedLocale {
    pub asset: PackAsset,
    pub ui_sha256: String,
    pub page_ids: Vec<String>,
    pub page_hashes: BTreeMap<String, String>,
    pub qa_hashes: BTreeMap<String, String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub qa_source_sha256: Option<String>,
}

fn date(value: &str) -> bool {
    let parts: Vec<_> = value.split('-').collect();
    if parts.len() != 3
        || parts[0].len() != 4
        || parts[1].len() != 2
        || parts[2].len() != 2
        || !parts.iter().all(|v| v.bytes().all(|b| b.is_ascii_digit()))
    {
        return false;
    }
    let (Ok(year), Ok(month), Ok(day)) = (
        parts[0].parse::<u32>(),
        parts[1].parse::<u32>(),
        parts[2].parse::<u32>(),
    ) else {
        return false;
    };
    let leap = year.is_multiple_of(4) && (!year.is_multiple_of(100) || year.is_multiple_of(400));
    let limit = match month {
        1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
        4 | 6 | 9 | 11 => 30,
        2 if leap => 29,
        2 => 28,
        _ => 0,
    };
    year >= 2000 && day > 0 && day <= limit
}

pub fn derive(source: &Source, inputs: &Inputs, dated: &DatedSource) -> Result<ReleaseInput> {
    if dated.schema != 1
        || dated.content_version != inputs.manifest.content_version
        || !date(&dated.last_modified)
        || !digest(&dated.core_sha256)
        || !digest(&dated.metadata_sha256)
        || dated.core_sha256 != inputs.manifest.core.sha256
        || dated.metadata_sha256 != inputs.metadata_hash
        || !dated.locales.contains_key(&Locale::En)
    {
        return Err("A matching dated challenge content source record is required".into());
    }
    let english_ids = &dated.locales[&Locale::En].challenges;
    let mut locales = BTreeMap::new();
    for (locale, record) in &dated.locales {
        let descriptor = inputs
            .manifest
            .locales
            .get(locale)
            .ok_or("Dated locale has no current asset")?;
        if !digest(&record.locale_sha256)
            || !digest(&record.ui_sha256)
            || record.locale_sha256 != descriptor.sha256
            || inputs.ui_hashes.get(locale) != Some(&record.ui_sha256)
            || record.challenges.iter().any(|id| !english_ids.contains(id))
        {
            return Err("Dated challenge locale resources do not match".into());
        }
        let english = inputs.pages(Locale::En, &record.challenges)?;
        let local = inputs.pages(*locale, &record.challenges)?;
        let mut page_hashes = BTreeMap::new();
        let mut qa_hashes = BTreeMap::new();
        let terms = if *locale == Locale::En {
            BTreeMap::new()
        } else {
            glossary(source, &locale_name(*locale)?)?
        };
        for (id, translated) in &local {
            if *locale != Locale::En {
                let proof = inputs.proof(*locale, &english[id], translated, &terms)?;
                qa_hashes.insert(id.clone(), attempts::hash(&proof)?);
            }
            page_hashes.insert(id.clone(), authored_page::source_hash(translated)?);
        }
        locales.insert(
            *locale,
            ReleasedLocale {
                asset: descriptor.clone(),
                ui_sha256: record.ui_sha256.clone(),
                page_ids: local.keys().cloned().collect(),
                page_hashes,
                qa_hashes,
                qa_source_sha256: if *locale == Locale::En {
                    None
                } else {
                    Some(sha256(&bounded_file(
                        &inputs
                            .root
                            .join("packages/content/text")
                            .join(locale_name(*locale)?)
                            .join("_qa.json"),
                    )?))
                },
            },
        );
    }
    Ok(ReleaseInput {
        schema: 1,
        content_version: inputs.manifest.content_version.clone(),
        last_modified: dated.last_modified.clone(),
        core: inputs.manifest.core.clone(),
        metadata_sha256: inputs.metadata_hash.clone(),
        locales,
    })
}

/// Both the CLI writer and a release validator use the same Rust derivation.
/// A manually changed derived input cannot bypass its current QA/source records.
pub fn verify(
    source: &Source,
    inputs: &Inputs,
    dated: &DatedSource,
    output: &ReleaseInput,
) -> Result<()> {
    let checked = derive(source, inputs, dated)?;
    if serde_json::to_vec(&checked)? != serde_json::to_vec(output)? {
        return Err("Challenge release input differs from its current checked source".into());
    }
    Ok(())
}

pub fn write(source: &Source, pack: &Path, dated_path: &Path, output: &Path) -> Result<()> {
    let inputs = Inputs::load(&source.root, pack)?;
    let dated: DatedSource = read_json(dated_path)?;
    let input = derive(source, &inputs, &dated)?;
    crate::source::write_json(output, &input)
}
