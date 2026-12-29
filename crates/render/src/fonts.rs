//! Fixed font bytes. Host font paths and environment variables are not used.
use cogore_content::Locale;
use resvg::usvg::{FontResolver, fontdb};
use skrifa::{FontRef, MetadataProvider};
use std::{
    collections::BTreeSet,
    sync::{Arc, OnceLock},
};

use crate::RenderError;

struct Fonts {
    db: Arc<fontdb::Database>,
    regular: fontdb::ID,
    bold: fontdb::ID,
    cjk: [fontdb::ID; 3],
    symbols: [fontdb::ID; 2],
    coverage: Vec<(fontdb::ID, BTreeSet<u32>)>,
}

fn fonts() -> &'static Fonts {
    static FONTS: OnceLock<Fonts> = OnceLock::new();
    FONTS.get_or_init(|| {
        let mut db = fontdb::Database::new();
        for bytes in [
            include_bytes!("../fonts/NotoSans-Regular.ttf").as_slice(),
            include_bytes!("../fonts/NotoSans-Bold.ttf").as_slice(),
            include_bytes!("../fonts/CogoreCardMath-Regular.ttf").as_slice(),
            include_bytes!("../fonts/CogoreCardSymbols-Regular.ttf").as_slice(),
            include_bytes!("../fonts/CogoreCardSC-Regular.otf").as_slice(),
            include_bytes!("../fonts/CogoreCardJP-Regular.otf").as_slice(),
            include_bytes!("../fonts/CogoreCardKR-Regular.otf").as_slice(),
        ] {
            db.load_font_data(bytes.to_vec());
        }
        db.set_sans_serif_family("Noto Sans");
        let find = |family, weight| {
            db.query(&fontdb::Query {
                families: &[fontdb::Family::Name(family)],
                weight: fontdb::Weight(weight),
                ..Default::default()
            })
            .expect("Required bundled font is missing")
        };
        let regular = find("Noto Sans", 400);
        let bold = find("Noto Sans", 700);
        let cjk = [
            find("Cogore Card SC", 400),
            find("Cogore Card JP", 400),
            find("Cogore Card KR", 400),
        ];
        let symbols = [
            find("Cogore Card Math", 400),
            find("Cogore Card Symbols", 400),
        ];
        let coverage = db
            .faces()
            .map(|face| {
                let chars = db
                    .with_face_data(face.id, |data, _| {
                        FontRef::new(data)
                            .expect("Bundled font is invalid")
                            .charmap()
                            .mappings()
                            .map(|(code, _)| code)
                            .collect()
                    })
                    .expect("Bundled font data is missing");
                (face.id, chars)
            })
            .collect();
        Fonts {
            db: Arc::new(db),
            regular,
            bold,
            cjk,
            symbols,
            coverage,
        }
    })
}

impl Fonts {
    fn cjk(&self, locale: Locale) -> Option<fontdb::ID> {
        match locale {
            Locale::Zh => Some(self.cjk[0]),
            Locale::Ja => Some(self.cjk[1]),
            Locale::Ko => Some(self.cjk[2]),
            _ => None,
        }
    }
    fn supports(&self, id: fontdb::ID, ch: char) -> bool {
        self.coverage
            .iter()
            .any(|(font, chars)| *font == id && chars.contains(&u32::from(ch)))
    }
}

pub(crate) fn options(locale: Locale) -> resvg::usvg::Options<'static> {
    let fonts = fonts();
    let primary = fonts.cjk(locale);
    resvg::usvg::Options {
        font_family: "Noto Sans".into(),
        fontdb: fonts.db.clone(),
        font_resolver: FontResolver {
            select_font: Box::new(move |font, _| {
                Some(primary.unwrap_or(if font.weight() >= 600 {
                    fonts.bold
                } else {
                    fonts.regular
                }))
            }),
            select_fallback: Box::new(move |ch, excluded, _| {
                [
                    primary,
                    Some(fonts.regular),
                    Some(fonts.bold),
                    Some(fonts.symbols[0]),
                    Some(fonts.symbols[1]),
                ]
                .into_iter()
                .flatten()
                .find(|id| !excluded.contains(id) && fonts.supports(*id, ch))
            }),
        },
        ..Default::default()
    }
}

pub(crate) fn validate(svg: &str, locale: Locale) -> Result<(), RenderError> {
    let document = resvg::usvg::roxmltree::Document::parse(svg)
        .map_err(|error| RenderError::Svg(error.to_string()))?;
    let fonts = fonts();
    for node in document.descendants().filter(|node| node.is_text()) {
        if !node.ancestors().any(|parent| parent.has_tag_name("text")) {
            continue;
        }
        for ch in node
            .text()
            .unwrap_or_default()
            .chars()
            .filter(|ch| !ch.is_whitespace())
        {
            if !fonts.supports(fonts.regular, ch)
                && !fonts.supports(fonts.bold, ch)
                && !fonts.symbols.iter().any(|id| fonts.supports(*id, ch))
                && !fonts.cjk(locale).is_some_and(|id| fonts.supports(id, ch))
            {
                return Err(RenderError::MissingGlyph(u32::from(ch)));
            }
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn database_is_shared_and_locale_faces_are_distinct() {
        let first = options(Locale::En);
        let second = options(Locale::Ja);
        assert!(Arc::ptr_eq(&first.fontdb, &second.fontdb));
        assert_eq!(first.fontdb.faces().count(), 7);
        let db = fonts();
        assert_ne!(db.cjk(Locale::Zh), db.cjk(Locale::Ja));
        assert_ne!(db.cjk(Locale::Ja), db.cjk(Locale::Ko));
        assert!(db.cjk(Locale::En).is_none());
    }
}
