//! Profile images contain checked public data only. The HTTP owner must check privacy on every read.
use crate::{RenderError, escape, layout, png_for_locale};
use cogore_content::Locale;
use serde::{Deserialize, Serialize};
use std::fmt::Write;

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ProfileCard {
    /// Stable account identity binds the version; it is never drawn.
    pub subject_id: String,
    pub handle: String,
    pub rev: String,
    pub concepts: Vec<bool>,
    pub levels: u32,
    pub stars: u32,
    pub daily: u32,
    pub theme: String,
}
impl ProfileCard {
    fn validate(&self) -> Result<(), RenderError> {
        if self.subject_id.len() != 36
            || !self
                .subject_id
                .bytes()
                .all(|b| b.is_ascii_hexdigit() || b == b'-')
            || self.handle.is_empty()
            || self.handle.len() > 32
            || !self
                .handle
                .bytes()
                .all(|ch| ch.is_ascii_alphanumeric() || ch == b'-' || ch == b'_')
            || self.rev.is_empty()
            || self.rev.len() > 16
            || !self
                .rev
                .bytes()
                .all(|ch| ch.is_ascii_alphanumeric() || ch == b'+' || ch == b'-' || ch == b'.')
            || self.concepts.len() > 1000
            || !["oxblood", "white-mask"].contains(&self.theme.as_str())
        {
            return Err(RenderError::Board("Invalid public profile card".into()));
        }
        Ok(())
    }
    pub fn version(&self) -> Result<String, RenderError> {
        self.validate()?;
        let mut hash = blake3::Hasher::new();
        hash.update(b"cogore-public-profile-v2-mono\0");
        hash.update(layout::WORDMARK.as_bytes());
        hash.update(include_bytes!("../fonts/manifest.json"));
        hash.update(
            &serde_json::to_vec(self).map_err(|error| RenderError::Svg(error.to_string()))?,
        );
        Ok(hash.finalize().to_hex().to_string())
    }
    pub fn svg(&self) -> Result<String, RenderError> {
        self.validate()?;
        let light = self.theme == "white-mask";
        let (mask, panel, ink, muted, copper, chip, chip_ink, pad) = if light {
            (
                "#fafafa", "#ffffff", "#0a0a0a", "#5c5c5c", "#0a0a0a", "#ffffff", "#0a0a0a",
                "#171717",
            )
        } else {
            (
                "#050505", "#111111", "#f2f2f2", "#a3a3a3", "#f2f2f2", "#141414", "#f5f5f5",
                "#e5e5e5",
            )
        };
        let brand = layout::wordmark(64., 77., 22., ink, muted);
        let mut svg = format!(
            r##"<svg xmlns="http://www.w3.org/2000/svg" width="1200" height="630" viewBox="0 0 1200 630"><rect width="1200" height="630" fill="{mask}"/><rect x="24" y="24" width="1152" height="582" rx="28" fill="{panel}"/><g font-family="sans-serif">{brand}<text x="200" y="77" font-size="18" letter-spacing="3" fill="{muted}">PUBLIC PROFILE</text><text x="64" y="145" font-size="36" font-weight="600" fill="{ink}">{}</text><text x="1040" y="80" font-size="16" fill="{muted}">REV</text><text x="1030" y="153" font-size="72" font-weight="600" fill="{copper}">{}</text>"##,
            escape(&self.handle),
            escape(&self.rev)
        );
        // Every concept has one footprint. Dense profiles use smaller chips, never omitted concepts.
        let count = self.concepts.len().max(1);
        let cols = ((count as f64 * 1040. / 264.).sqrt().ceil() as usize).clamp(8, 64);
        let rows = count.div_ceil(cols);
        let width = 1040. / cols as f64;
        let height = (264. / rows as f64).min(52.);
        for (index, mastered) in self.concepts.iter().enumerate() {
            let x = 64. + (index % cols) as f64 * width;
            let y = 198. + (index / cols) as f64 * height;
            let w = (width - 8.).max(4.);
            let h = (height - 8.).max(4.);
            let fill = if *mastered { chip } else { panel };
            let stroke = if *mastered { copper } else { muted };
            let _ = write!(
                svg,
                r##"<rect x="{x}" y="{y}" width="{w}" height="{h}" rx="2" fill="{fill}" stroke="{stroke}" stroke-width="1.5"/>"##
            );
            if *mastered {
                let _ = write!(
                    svg,
                    r##"<path d="M{} {}h{}" stroke="{pad}" stroke-width="2"/><path d="M{} {}h{}" stroke="{chip_ink}" stroke-width="1"/>"##,
                    x + 3.,
                    y + 3.,
                    (w / 3.).max(1.),
                    x + w / 3.,
                    y + h / 2.,
                    (w / 3.).max(1.)
                );
            }
        }
        let mastered = self.concepts.iter().filter(|value| **value).count();
        let _ = write!(
            svg,
            r##"<text x="64" y="496" font-size="18" fill="{muted}">{mastered} / {} concepts mastered</text><path d="M64 516H1136" stroke="{copper}"/><text x="64" y="562" font-size="25" fill="{ink}">{} levels</text><text x="432" y="562" font-size="25" fill="{ink}">{} stars</text><text x="800" y="562" font-size="25" fill="{ink}">{} daily passes</text></g></svg>"##,
            self.concepts.len(),
            self.levels,
            self.stars,
            self.daily
        );
        layout::outlines(&svg, Locale::En)
    }
    pub fn png(&self) -> Result<Vec<u8>, RenderError> {
        png_for_locale(&self.svg()?, Locale::En)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn exact_public_profile_image_has_safe_outlines_and_all_concepts() {
        let card = ProfileCard {
            subject_id: "00000000-0000-0000-0000-000000000001".into(),
            handle: "test-handle_01".into(),
            rev: "B".into(),
            concepts: (0..251).map(|i| i % 2 == 0).collect(),
            levels: 71,
            stars: 193,
            daily: 12,
            theme: "oxblood".into(),
        };
        let svg = card.svg().unwrap();
        assert!(!svg.contains("<text"));
        assert!(!svg.contains("href="));
        assert!(!svg.contains("<script"));
        let png = card.png().unwrap();
        assert_eq!(&png[16..24], &[0, 0, 4, 176, 0, 0, 2, 118]);
        let mut light = card.clone();
        light.theme = "white-mask".into();
        assert_ne!(card.version().unwrap(), light.version().unwrap());
        assert_ne!(png, light.png().unwrap());
        let mut reused = card.clone();
        reused.subject_id = "00000000-0000-0000-0000-000000000002".into();
        assert_ne!(card.version().unwrap(), reused.version().unwrap());
        assert_eq!(card.svg().unwrap(), reused.svg().unwrap());
        let mut bad = card;
        bad.handle = "<script>".into();
        assert!(bad.svg().is_err());
    }
}
