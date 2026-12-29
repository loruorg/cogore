//! Static board previews and local PNG cards.

use cogore_content::{BoardSnapshot, PartCatalog, Side, canonicalize};
use std::{collections::BTreeMap, fmt::Write};

pub mod card;
pub mod duration;
mod fonts;
mod layout;
pub mod profile;

#[derive(Debug, thiserror::Error)]
pub enum RenderError {
    #[error("Invalid board: {0}")]
    Board(String),
    #[error("Invalid SVG: {0}")]
    Svg(String),
    #[error("Image dimensions must be between 1 and 4096 pixels")]
    Size,
    #[error("PNG encoding failed: {0}")]
    Png(String),
    #[error("WebP encoding failed: {0}")]
    WebP(String),
    #[error("The bundled font has no glyph for U+{0:04X}")]
    MissingGlyph(u32),
}

fn escape(value: &str) -> String {
    value
        .replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
        .replace('\'', "&apos;")
}

/// A true view of the given board. Part dimensions match the live board.
pub fn board_svg(
    board: &BoardSnapshot,
    catalog: &PartCatalog,
    title: &str,
) -> Result<String, RenderError> {
    board_svg_with_labels(board, catalog, title, None, cogore_content::Locale::En)
}

fn check_part_labels(
    board: &BoardSnapshot,
    catalog: &PartCatalog,
    labels: Option<&BTreeMap<String, String>>,
) -> Result<(), RenderError> {
    if let Some(labels) = labels
        && (labels.len() > 500
            || labels.iter().any(|(kind, label)| {
                // A label names a part type of the board, or a zone type of the board.
                let zone = board
                    .zones
                    .iter()
                    .any(|zone| zone.zone_type.as_str() == kind);
                (!zone
                    && (!catalog.parts.contains_key(kind)
                        || !board.parts.iter().any(|part| &part.part_type == kind)))
                    || label.trim().is_empty()
                    || label.trim() != label
                    || label.chars().count() > 80
                    || label.chars().any(card::forbidden_text_char)
            })
            || board
                .parts
                .iter()
                .any(|part| !labels.contains_key(&part.part_type)))
    {
        return Err(RenderError::Board("Invalid card part labels".into()));
    }
    Ok(())
}

fn board_svg_with_labels(
    board: &BoardSnapshot,
    catalog: &PartCatalog,
    title: &str,
    labels: Option<&BTreeMap<String, String>>,
    locale: cogore_content::Locale,
) -> Result<String, RenderError> {
    check_part_labels(board, catalog, labels)?;
    let board =
        canonicalize(board, catalog).map_err(|error| RenderError::Board(error.to_string()))?;
    let mut left = 0.0_f64;
    let mut top = 0.0_f64;
    let mut right = 320.0_f64;
    let mut bottom = 180.0_f64;
    for part in &board.parts {
        left = left.min(part.x);
        top = top.min(part.y);
        right = right.max(part.x + 144.0);
        bottom = bottom.max(part.y + 88.0);
    }
    for zone in &board.zones {
        left = left.min(zone.x);
        top = top.min(zone.y);
        right = right.max(zone.x + zone.w);
        bottom = bottom.max(zone.y + zone.h);
    }
    let width = right - left + 64.0;
    let height = bottom - top + 64.0;
    let mut svg = format!(
        r##"<svg xmlns="http://www.w3.org/2000/svg" role="img" aria-labelledby="title" viewBox="{} {} {width} {height}" width="{width}" height="{height}"><title id="title">{}</title><rect x="{}" y="{}" width="{width}" height="{height}" fill="#050505"/><g font-family="sans-serif">"##,
        left - 32.0,
        top - 32.0,
        escape(title),
        left - 32.0,
        top - 32.0
    );
    for (index, zone) in board.zones.iter().enumerate() {
        // A zone without a label shows its type, as before labels named zones.
        let name = labels
            .and_then(|map| map.get(zone.zone_type.as_str()))
            .map_or_else(|| zone.zone_type.as_str().to_owned(), |label| escape(label));
        let _ = write!(
            svg,
            r##"<g data-zone-id="zone-{}"><rect x="{}" y="{}" width="{}" height="{}" rx="12" fill="#111111" stroke="#3d3d3d" stroke-dasharray="6 6"/><text x="{}" y="{}" fill="#a3a3a3" font-size="13" letter-spacing="1">{}</text></g>"##,
            index,
            zone.x,
            zone.y,
            zone.w,
            zone.h,
            zone.x + 16.0,
            zone.y + 26.0,
            name
        );
    }
    let parts: BTreeMap<_, _> = board
        .parts
        .iter()
        .map(|part| (part.id.as_str(), part))
        .collect();
    let port = |node: &str, name: &str, output: bool| {
        let part = parts.get(node)?;
        let side = catalog
            .parts
            .get(&part.part_type)?
            .ports
            .iter()
            .find(|port| port.id == name)
            .map(|port| port.default_side)
            .unwrap_or(if output { Side::Right } else { Side::Left });
        Some(match side {
            Side::Top => (part.x + 72.0, part.y),
            Side::Right => (part.x + 144.0, part.y + 44.0),
            Side::Bottom => (part.x + 72.0, part.y + 88.0),
            Side::Left => (part.x, part.y + 44.0),
        })
    };
    for (index, link) in board.connections.iter().enumerate() {
        let Some((x1, y1)) = port(&link.from.node, &link.from.port, true) else {
            continue;
        };
        let Some((x2, y2)) = port(&link.to.node, &link.to.port, false) else {
            continue;
        };
        let middle = (x1 + x2) / 2.0;
        let label_y = if (x2 - x1).abs() < 80.0 {
            y1.min(y2) - 52.0
        } else {
            (y1 + y2) / 2.0 - 8.0
        };
        let protocol = serde_json::to_value(link.protocol)
            .expect("protocol")
            .as_str()
            .expect("protocol name")
            .to_uppercase();
        let dash = if link.cut { "8 8" } else { "none" };
        let color = if link.cut { "#8a8a8a" } else { "#7a7a7a" };
        let _ = write!(
            svg,
            r##"<g data-link-id="link-{}"><path d="M{x1} {y1} H{middle} V{y2} H{x2}" fill="none" stroke="{color}" stroke-width="2" stroke-dasharray="{dash}"/><text x="{}" y="{label_y}" text-anchor="middle" font-size="10" fill="#a3a3a3">{}</text></g>"##,
            index,
            middle,
            if link.cut { "CUT" } else { &protocol }
        );
    }
    for (index, part) in board.parts.iter().enumerate() {
        let entry = &catalog.parts[&part.part_type];
        let label = labels.and_then(|map| map.get(&part.part_type));
        if let Some(label) = label {
            let _ = write!(
                svg,
                r##"<g data-part-id="part-{}"><rect x="{}" y="{}" width="144" height="88" rx="10" fill="#141416" stroke="#3d3d3d"/><path d="M{} {} h12" stroke="#e5e5e5" stroke-width="2" stroke-linecap="round"/>"##,
                index,
                part.x,
                part.y,
                part.x + 10.0,
                part.y + 12.0
            );
            svg.push_str(&layout::part_label(
                label,
                part.x + 12.0,
                part.y + 39.0,
                locale,
            )?);
        } else {
            let _ = write!(
                svg,
                r##"<g data-part-id="part-{}"><rect x="{}" y="{}" width="144" height="88" rx="10" fill="#141416" stroke="#3d3d3d"/><path d="M{} {} h12" stroke="#e5e5e5" stroke-width="2" stroke-linecap="round"/><text x="{}" y="{}" fill="#f5f5f5" font-size="15" font-weight="600">{}</text><text x="{}" y="{}" fill="#f5f5f5" font-size="10">{}</text>"##,
                index,
                part.x,
                part.y,
                part.x + 10.0,
                part.y + 12.0,
                part.x + 12.0,
                part.y + 39.0,
                escape(&entry.id),
                part.x + 12.0,
                part.y + 59.0,
                escape(&entry.family)
            );
        }
        for side in [0.0, 144.0] {
            let _ = write!(
                svg,
                r##"<circle cx="{}" cy="{}" r="3" fill="#e5e5e5"/>"##,
                part.x + side,
                part.y + 44.0
            );
        }
        svg.push_str("</g>");
    }
    svg.push_str("</g></svg>");
    Ok(svg)
}

/// A 1200 by 630 card. The title and board come from authored content.
pub fn og_svg(
    board: &BoardSnapshot,
    catalog: &PartCatalog,
    title: &str,
    subtitle: &str,
) -> Result<String, RenderError> {
    layout::card_svg(board, catalog, title, subtitle, cogore_content::Locale::En)
}

/// The same layout with the selected bundled language face.
pub fn og_svg_for_locale(
    board: &BoardSnapshot,
    catalog: &PartCatalog,
    title: &str,
    subtitle: &str,
    locale: cogore_content::Locale,
) -> Result<String, RenderError> {
    layout::card_svg(board, catalog, title, subtitle, locale)
}

/// Rasterize local generated SVG. No remote resource is loaded.
pub fn png(svg: &str) -> Result<Vec<u8>, RenderError> {
    png_for_locale(svg, cogore_content::Locale::En)
}

/// Use the locale's bundled font. Missing glyphs are errors, not blank text.
pub fn png_for_locale(svg: &str, locale: cogore_content::Locale) -> Result<Vec<u8>, RenderError> {
    rasterize(svg, locale)?
        .encode_png()
        .map_err(|error| RenderError::Png(error.to_string()))
}

/// Encode lossless WebP from the same pixels as PNG, without image metadata.
pub fn webp_for_locale(svg: &str, locale: cogore_content::Locale) -> Result<Vec<u8>, RenderError> {
    let image = rasterize(svg, locale)?;
    // Tiny-skia stores premultiplied pixels; WebP requires straight RGBA.
    let mut rgba = Vec::with_capacity(image.data().len());
    for pixel in image.pixels() {
        let pixel = pixel.demultiply();
        rgba.extend_from_slice(&[pixel.red(), pixel.green(), pixel.blue(), pixel.alpha()]);
    }
    let mut output = Vec::new();
    image_webp::WebPEncoder::new(&mut output)
        .encode(
            &rgba,
            image.width(),
            image.height(),
            image_webp::ColorType::Rgba8,
        )
        .map_err(|error| RenderError::WebP(error.to_string()))?;
    Ok(output)
}

fn rasterize(
    svg: &str,
    locale: cogore_content::Locale,
) -> Result<resvg::tiny_skia::Pixmap, RenderError> {
    fonts::validate(svg, locale)?;
    let mut options = fonts::options(locale);
    options.image_href_resolver.resolve_string = Box::new(|_, _| None);
    let tree = resvg::usvg::Tree::from_str(svg, &options)
        .map_err(|error| RenderError::Svg(error.to_string()))?;
    let size = tree.size().to_int_size();
    if size.width() > 4096 || size.height() > 4096 {
        return Err(RenderError::Size);
    }
    let mut image =
        resvg::tiny_skia::Pixmap::new(size.width(), size.height()).ok_or(RenderError::Size)?;
    resvg::render(
        &tree,
        resvg::tiny_skia::Transform::identity(),
        &mut image.as_mut(),
    );
    Ok(image)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn board_cards_use_catalog_labels_and_never_player_entity_ids() {
        let part: cogore_content::PartSpec = serde_json::from_str(include_str!(
            "../../../packages/content/catalog/parts/db.postgres.json"
        ))
        .unwrap();
        let catalog = PartCatalog {
            version: "1".into(),
            parts: [(part.id.clone(), part)].into(),
        };
        let board: BoardSnapshot = serde_json::from_value(serde_json::json!({
            "schema":1,"catalogVersion":"1","priceTable":"2026-10",
            "parts":[{"id":"SPAM_PLAYER_PART","type":"db.postgres","x":0,"y":0,"parent":"SPAM_PLAYER_ZONE","props":{}}],
            "connections":[],"zones":[{"id":"SPAM_PLAYER_ZONE","type":"zone.host","x":0,"y":0,"w":320,"h":180,"props":{}}]
        })).unwrap();
        let svg = board_svg(&board, &catalog, "A safe authored title").unwrap();
        assert!(!svg.contains("SPAM_PLAYER_PART"));
        assert!(!svg.contains("SPAM_PLAYER_ZONE"));
        assert!(svg.contains(">db.postgres</text>"));
        assert!(svg.contains(">zone.host</text>"));
        let bytes = png(&svg).unwrap();
        assert_eq!(&bytes[..8], b"\x89PNG\r\n\x1a\n");
    }
    #[test]
    fn a_label_can_name_a_zone_type_of_the_board() {
        let part: cogore_content::PartSpec = serde_json::from_str(include_str!(
            "../../../packages/content/catalog/parts/db.postgres.json"
        ))
        .unwrap();
        let catalog = PartCatalog {
            version: "1".into(),
            parts: [(part.id.clone(), part)].into(),
        };
        let board: BoardSnapshot = serde_json::from_value(serde_json::json!({
            "schema":1,"catalogVersion":"1","priceTable":"2026-10",
            "parts":[{"id":"p","type":"db.postgres","x":0,"y":0,"parent":"z","props":{}}],
            "connections":[],"zones":[{"id":"z","type":"zone.host","x":0,"y":0,"w":320,"h":180,"props":{}}]
        })).unwrap();
        let labels = |zone: &str| {
            BTreeMap::from([
                ("db.postgres".to_owned(), "Records".to_owned()),
                (zone.to_owned(), "Host <1>".to_owned()),
            ])
        };
        let svg = board_svg_with_labels(
            &board,
            &catalog,
            "Title",
            Some(&labels("zone.host")),
            cogore_content::Locale::En,
        )
        .unwrap();
        assert!(svg.contains(">Host &lt;1&gt;</text>"));
        assert!(!svg.contains(">zone.host</text>"));
        // A zone type that is not on the board cannot have a label.
        assert!(
            board_svg_with_labels(
                &board,
                &catalog,
                "Title",
                Some(&labels("zone.region")),
                cogore_content::Locale::En,
            )
            .is_err()
        );
    }
    #[test]
    fn card_escapes_user_text_and_has_real_png_dimensions() {
        let svg = og_svg(
            &BoardSnapshot::default(),
            &PartCatalog::default(),
            "<script>&",
            "A \"quote\"",
        )
        .unwrap();
        assert!(!svg.contains("<script>"));
        assert!(svg.contains("&lt;script&gt;&amp;"));
        let png = png(&svg).unwrap();
        assert_eq!(&png[..8], b"\x89PNG\r\n\x1a\n");
        assert_eq!(u32::from_be_bytes(png[16..20].try_into().unwrap()), 1200);
        assert_eq!(u32::from_be_bytes(png[20..24].try_into().unwrap()), 630);
    }
}
