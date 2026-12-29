//! Immutable card inputs. Private player designs must never enter a run card.
use crate::{RenderError, layout, png_for_locale, webp_for_locale};
use cogore_content::{BoardSnapshot, Locale, PartCatalog, canonicalize};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// Trusted output settings. They do not change the checked card contents.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CardSize {
    Og,
    Square,
}
impl CardSize {
    pub fn dimensions(self) -> (u32, u32) {
        match self {
            Self::Og => (1200, 630),
            Self::Square => (1080, 1080),
        }
    }
    pub(crate) fn layout(self) -> &'static str {
        match self {
            Self::Og => include_str!("../../../packages/share/layouts/og.json"),
            Self::Square => include_str!("../../../packages/share/layouts/square.json"),
        }
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CardFormat {
    Png,
    WebP,
}
impl CardFormat {
    pub fn extension(self) -> &'static str {
        match self {
            Self::Png => "png",
            Self::WebP => "webp",
        }
    }
    pub fn content_type(self) -> &'static str {
        match self {
            Self::Png => "image/png",
            Self::WebP => "image/webp",
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct CardInput {
    pub kind: String,
    pub board: BoardSnapshot,
    pub catalog: PartCatalog,
    pub title: String,
    pub result_line: String,
    pub theme: String,
    pub locale: Locale,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub part_labels: Option<BTreeMap<String, String>>,
}
/// Reject invisible direction controls as well as control characters.
pub fn forbidden_text_char(ch: char) -> bool {
    ch.is_control()
        || matches!(ch, '\u{061c}' | '\u{200e}' | '\u{200f}' | '\u{202a}'..='\u{202e}' | '\u{2066}'..='\u{2069}')
}
impl CardInput {
    pub fn checked(mut self) -> Result<Self, RenderError> {
        if !["level", "run", "daily", "board", "profile"].contains(&self.kind.as_str())
            || !["oxblood", "white-mask"].contains(&self.theme.as_str())
            || self.title.chars().count() > 60
            || self.result_line.chars().count() > 200
            || self
                .title
                .chars()
                .chain(self.result_line.chars())
                .any(forbidden_text_char)
            || self.board.parts.len() > 500
            || self.board.zones.len() > 500
            || self.board.connections.len() > 1500
        {
            return Err(RenderError::Board("Invalid card input".into()));
        }
        crate::check_part_labels(&self.board, &self.catalog, self.part_labels.as_ref())?;
        self.board = canonicalize(&self.board, &self.catalog)
            .map_err(|error| RenderError::Board(error.to_string()))?;
        self.catalog
            .parts
            .retain(|kind, _| self.board.parts.iter().any(|part| part.part_type == *kind));
        Ok(self)
    }
    /// Keys depend on checked inputs and render resources, never output bytes.
    pub fn key(&self) -> Result<String, RenderError> {
        self.key_for(CardSize::Og, CardFormat::Png)
    }
    pub fn key_for(&self, size: CardSize, format: CardFormat) -> Result<String, RenderError> {
        let input = self.clone().checked()?;
        let mut hash = blake3::Hasher::new();
        hash.update(b"cogore-card-layout-outlines-v4-mono\0");
        hash.update(layout::WORDMARK.as_bytes());
        hash.update(size.layout().as_bytes());
        hash.update(include_bytes!("../fonts/manifest.json"));
        hash.update(
            &serde_json::to_vec(&input).map_err(|error| RenderError::Board(error.to_string()))?,
        );
        Ok(format!(
            "og/{}/{}.{}",
            input.kind,
            hash.finalize().to_hex(),
            format.extension()
        ))
    }
    pub fn svg(&self) -> Result<String, RenderError> {
        self.svg_for(CardSize::Og)
    }
    pub fn svg_for(&self, size: CardSize) -> Result<String, RenderError> {
        let input = self.clone().checked()?;
        let mut svg = layout::card_svg_for(
            &input.board,
            &input.catalog,
            &input.title,
            &input.result_line,
            input.locale,
            size,
            input.part_labels.as_ref(),
        )?;
        if input.theme == "white-mask" {
            for (dark, light) in [
                ("#050505", "#fafafa"),
                ("#111111", "#ffffff"),
                ("#f2f2f2", "#0a0a0a"),
                ("#a3a3a3", "#5c5c5c"),
                ("#7a7a7a", "#8f8f8f"),
                ("#e5e5e5", "#171717"),
                ("#141416", "#fdfdfe"),
                ("#f5f5f5", "#0b0b0b"),
                ("#8a8a8a", "#8e8e8e"),
                ("#3d3d3d", "#1f1f1f"),
            ] {
                svg = svg.replace(dark, light);
            }
        }
        layout::outlines(&svg, input.locale)
    }
    pub fn png(&self) -> Result<Vec<u8>, RenderError> {
        self.render(CardSize::Og, CardFormat::Png)
    }
    pub fn render(&self, size: CardSize, format: CardFormat) -> Result<Vec<u8>, RenderError> {
        let svg = self.svg_for(size)?;
        match format {
            CardFormat::Png => png_for_locale(&svg, self.locale),
            CardFormat::WebP => webp_for_locale(&svg, self.locale),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn key_binds_inputs_and_themes_render_different_pixels() {
        let mut card = CardInput {
            kind: "run".into(),
            board: BoardSnapshot::default(),
            catalog: PartCatalog::default(),
            title: "Daily #142".into(),
            result_line: "p99 184 ms".into(),
            theme: "oxblood".into(),
            locale: Locale::En,
            part_labels: None,
        };
        let key = card.key().unwrap();
        assert_eq!(key, card.key().unwrap());
        let dark = card.png().unwrap();
        card.theme = "white-mask".into();
        assert_ne!(key, card.key().unwrap());
        assert_ne!(dark, card.png().unwrap());
        let light_key = card.key().unwrap();
        card.title.push('!');
        assert_ne!(light_key, card.key().unwrap());
        card.kind = "../private".into();
        assert!(card.key().is_err());
    }

    fn labelled_card() -> CardInput {
        let part: cogore_content::PartSpec = serde_json::from_str(include_str!(
            "../../../packages/content/catalog/parts/db.postgres.json"
        ))
        .unwrap();
        CardInput {
            kind: "board".into(),
            board: serde_json::from_value(serde_json::json!({
                "parts":[{"id":"private_entity","type":"db.postgres","x":96,"y":48,"parent":"host","props":{}}],
                "zones":[{"id":"host","type":"zone.host","x":0,"y":0,"w":384,"h":216,"props":{}}]
            })).unwrap(),
            catalog: PartCatalog { version: "1".into(), parts: [(part.id.clone(), part)].into() },
            title: "安全な設計".into(),
            result_line: "確認".into(),
            theme: "oxblood".into(),
            locale: Locale::Ja,
            part_labels: Some([("db.postgres".into(), "記録 <保存> &".into())].into()),
        }
    }

    #[test]
    fn authored_labels_are_escaped_rendered_and_bound_to_the_key() {
        let mut card = labelled_card();
        let svg = crate::board_svg_with_labels(
            &card.board,
            &card.catalog,
            &card.title,
            card.part_labels.as_ref(),
            card.locale,
        )
        .unwrap();
        assert!(svg.contains("&lt;保存&gt;") && svg.contains("&amp;"));
        assert!(!svg.contains("db.postgres"));
        assert!(!svg.contains(&format!(">{}<", card.catalog.parts["db.postgres"].family)));
        assert!(!svg.contains("private_entity"));
        let key = card.key().unwrap();
        let png = card.png().unwrap();
        let pixels = resvg::tiny_skia::Pixmap::decode_png(&png).unwrap();
        assert_eq!((pixels.width(), pixels.height()), (1200, 630));
        card.part_labels
            .as_mut()
            .unwrap()
            .insert("db.postgres".into(), "記録".into());
        assert_ne!(key, card.key().unwrap());
        assert_ne!(png, card.png().unwrap());
    }

    #[test]
    fn invalid_or_missing_authored_labels_fail_closed() {
        let card = labelled_card();
        for value in ["", "  ", " label", "line\ntext", "hidden\u{202e}"] {
            let mut changed = card.clone();
            changed
                .part_labels
                .as_mut()
                .unwrap()
                .insert("db.postgres".into(), value.into());
            assert!(changed.checked().is_err(), "{value:?}");
        }
        let mut changed = card.clone();
        changed.part_labels = Some(BTreeMap::new());
        assert!(changed.checked().is_err());
        let mut changed = card.clone();
        changed
            .part_labels
            .as_mut()
            .unwrap()
            .insert("private_entity".into(), "Record".into());
        assert!(changed.checked().is_err());
        let mut changed = card;
        changed
            .part_labels
            .as_mut()
            .unwrap()
            .insert("db.postgres".into(), "x".repeat(81));
        assert!(changed.checked().is_err());
    }

    #[test]
    fn absent_labels_keep_the_exact_old_serialized_input_and_key() {
        #[derive(Serialize)]
        #[serde(rename_all = "camelCase")]
        struct OldInput<'a> {
            kind: &'a String,
            board: &'a BoardSnapshot,
            catalog: &'a PartCatalog,
            title: &'a String,
            result_line: &'a String,
            theme: &'a String,
            locale: Locale,
        }
        let mut card = labelled_card();
        card.part_labels = None;
        let card = card.checked().unwrap();
        let old = OldInput {
            kind: &card.kind,
            board: &card.board,
            catalog: &card.catalog,
            title: &card.title,
            result_line: &card.result_line,
            theme: &card.theme,
            locale: card.locale,
        };
        let bytes = serde_json::to_vec(&old).unwrap();
        assert_eq!(bytes, serde_json::to_vec(&card).unwrap());
        let decoded: CardInput = serde_json::from_slice(&bytes).unwrap();
        assert!(decoded.part_labels.is_none());
        let mut hash = blake3::Hasher::new();
        hash.update(b"cogore-card-layout-outlines-v4-mono\0");
        hash.update(layout::WORDMARK.as_bytes());
        hash.update(CardSize::Og.layout().as_bytes());
        hash.update(include_bytes!("../fonts/manifest.json"));
        hash.update(&bytes);
        assert_eq!(
            card.key().unwrap(),
            format!("og/board/{}.png", hash.finalize().to_hex())
        );
        assert_eq!(
            crate::board_svg(&card.board, &card.catalog, &card.title).unwrap(),
            crate::board_svg_with_labels(
                &card.board,
                &card.catalog,
                &card.title,
                None,
                card.locale
            )
            .unwrap()
        );
    }
}
