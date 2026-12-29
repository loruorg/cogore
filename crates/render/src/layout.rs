//! The server SVG and inline preview share one checked layout and fixed glyph paths.
use crate::{RenderError, board_svg_with_labels, card::CardSize, escape, fonts};
use cogore_content::{BoardSnapshot, Locale, PartCatalog};
use serde::Deserialize;
use std::{collections::BTreeMap, fmt::Write, sync::OnceLock};
// The word uses the bundled Geist 700 outlines. One em is 1000 units.
// Scale the bird and the gap in the same proportions as the site header.
pub(crate) const WORDMARK: &str = concat!(
    r#"<g transform="translate(0 -1030) scale(14.25)">"#,
    include_str!("jay.svg"),
    r#"</g><g transform="translate(1737 0)">"#,
    include_str!("cogore.svg"),
    "</g>"
);

pub(crate) fn wordmark(x: f64, y: f64, size: f64, ink: &str, muted: &str) -> String {
    let scale = size / 1000.;
    let paths = WORDMARK.replace("#a3a3a3", muted);
    format!(r#"<g transform="translate({x} {y}) scale({scale})" fill="{ink}">{paths}</g>"#)
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Layout {
    width: f64,
    height: f64,
    panel: Panel,
    board: BoxArea,
    text: BTreeMap<String, Slot>,
}
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Panel {
    x: f64,
    y: f64,
    width: f64,
    height: f64,
    chamfer: f64,
}
#[derive(Deserialize)]
struct BoxArea {
    x: f64,
    y: f64,
    width: f64,
    height: f64,
}
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Slot {
    x: f64,
    y: f64,
    max_width: f64,
    size: f64,
    weight: u16,
    tracking: f64,
    fill: String,
    max_lines: usize,
}
fn layout(size: CardSize) -> &'static Layout {
    static OG: OnceLock<Layout> = OnceLock::new();
    static SQUARE: OnceLock<Layout> = OnceLock::new();
    let slot = match size {
        CardSize::Og => &OG,
        CardSize::Square => &SQUARE,
    };
    slot.get_or_init(|| serde_json::from_str(size.layout()).expect("checked card layout"))
}
fn tree(svg: &str, locale: Locale) -> Result<resvg::usvg::Tree, RenderError> {
    fonts::validate(svg, locale)?;
    let mut options = fonts::options(locale);
    options.image_href_resolver.resolve_string = Box::new(|_, _| None);
    resvg::usvg::Tree::from_str(svg, &options).map_err(|e| RenderError::Svg(e.to_string()))
}
fn width(text: &str, size: f64, slot: &Slot, locale: Locale) -> Result<f64, RenderError> {
    if text.is_empty() {
        return Ok(0.);
    }
    let svg = format!(
        r#"<svg xmlns="http://www.w3.org/2000/svg" width="4096" height="256"><text id="line" x="0" y="100" font-family="sans-serif" font-size="{size}" font-weight="{}" letter-spacing="{}">{}</text></svg>"#,
        slot.weight,
        slot.tracking * size,
        escape(text)
    );
    Ok(tree(&svg, locale)?
        .node_by_id("line")
        .map_or(0., |node| f64::from(node.abs_bounding_box().width())))
}
fn lines(text: &str, slot: &Slot, locale: Locale) -> Result<(f64, Vec<String>), RenderError> {
    let natural = width(text, slot.size, slot, locale)?;
    let size = if natural <= slot.max_width {
        slot.size
    } else {
        (slot.size * slot.max_width / natural).max(slot.size * 0.8)
    };
    let mut remaining = text.to_owned();
    let mut lines = Vec::new();
    for line in 0..slot.max_lines {
        if width(&remaining, size, slot, locale)? <= slot.max_width {
            lines.push(remaining);
            break;
        }
        let chars: Vec<_> = remaining.chars().collect();
        let mut lo = 0;
        let mut hi = chars.len();
        let final_line = line + 1 == slot.max_lines;
        while lo < hi {
            let mid = (lo + hi).div_ceil(2);
            let candidate =
                chars[..mid].iter().collect::<String>() + if final_line { "…" } else { "" };
            if width(&candidate, size, slot, locale)? <= slot.max_width {
                lo = mid;
            } else {
                hi = mid - 1;
            }
        }
        let mut end = lo;
        if !final_line
            && let Some(at) = chars[..end].iter().rposition(|c| c.is_whitespace())
            && at > 0
        {
            end = at;
        }
        let mut value = chars[..end].iter().collect::<String>();
        if final_line {
            value.push('…');
        }
        lines.push(value);
        remaining = chars[end..].iter().collect::<String>().trim_start().into();
    }
    Ok((size, lines))
}
pub(crate) fn part_label(
    text: &str,
    x: f64,
    y: f64,
    locale: Locale,
) -> Result<String, RenderError> {
    let slot = Slot {
        x,
        y,
        max_width: 120.0,
        size: 15.0,
        weight: 400,
        tracking: 0.0,
        fill: "silk".into(),
        max_lines: 2,
    };
    let (size, fitted) = lines(text, &slot, locale)?;
    let mut svg = String::new();
    for (index, line) in fitted.iter().enumerate() {
        let _ = write!(
            svg,
            r##"<text x="{x}" y="{}" fill="#f5f5f5" font-size="{size}">{}</text>"##,
            y + index as f64 * size * 1.15,
            escape(line)
        );
    }
    Ok(svg)
}

pub fn card_svg(
    board: &BoardSnapshot,
    catalog: &PartCatalog,
    title: &str,
    result: &str,
    locale: Locale,
) -> Result<String, RenderError> {
    card_svg_for(board, catalog, title, result, locale, CardSize::Og, None)
}
pub fn card_svg_for(
    board: &BoardSnapshot,
    catalog: &PartCatalog,
    title: &str,
    result: &str,
    locale: Locale,
    size: CardSize,
    part_labels: Option<&BTreeMap<String, String>>,
) -> Result<String, RenderError> {
    let l = layout(size);
    let p = &l.panel;
    let x = p.x;
    let y = p.y;
    let right = x + p.width;
    let bottom = y + p.height;
    let c = p.chamfer;
    let mut svg = format!(
        r##"<svg xmlns="http://www.w3.org/2000/svg" width="{}" height="{}" viewBox="0 0 {} {}"><rect width="100%" height="100%" fill="#050505"/><rect x="{x}" y="{y}" width="{}" height="{}" rx="{}" fill="#111111" stroke="#3d3d3d"/>"##,
        l.width,
        l.height,
        l.width,
        l.height,
        right - x,
        bottom - y,
        c * 1.5
    );
    let inner = board_svg_with_labels(board, catalog, "Given board", part_labels, locale)?;
    let start = inner.find("viewBox=").expect("board viewbox");
    let end = inner.find('>').expect("board element");
    let viewbox = inner[start..end]
        .split(" width=")
        .next()
        .expect("board viewbox");
    let body = &inner[end + 1..inner.len() - 6];
    let b = &l.board;
    let _ = write!(
        svg,
        r#"<svg x="{}" y="{}" width="{}" height="{}" {viewbox} preserveAspectRatio="xMidYMid meet">{body}</svg>"#,
        b.x, b.y, b.width, b.height
    );
    let brand = &l.text["wordmark"];
    svg.push_str(&wordmark(
        brand.x, brand.y, brand.size, "#f2f2f2", "#a3a3a3",
    ));
    for (name, text) in [
        ("title", title),
        ("result", result),
        ("revision", ""),
        ("url", "cogore.com"),
    ] {
        let slot = &l.text[name];
        let (size, lines) = lines(text, slot, locale)?;
        let color = match slot.fill.as_str() {
            "silk-muted" => "#a3a3a3",
            "pad" => "#e5e5e5",
            _ => "#f2f2f2",
        };
        for (line, value) in lines.iter().enumerate() {
            let _ = write!(
                svg,
                r#"<text x="{}" y="{}" font-family="sans-serif" font-size="{size}" font-weight="{}" letter-spacing="{}" fill="{color}">{}</text>"#,
                slot.x,
                slot.y + line as f64 * size * 1.15,
                slot.weight,
                slot.tracking * size,
                escape(value)
            );
        }
    }
    svg.push_str("</svg>");
    Ok(svg)
}
/// Serialize paths with fixed embedded fonts. Output has no text or external resources.
pub fn outlines(svg: &str, locale: Locale) -> Result<String, RenderError> {
    let tree = tree(svg, locale)?;
    let output = tree.to_string(&resvg::usvg::WriteOptions::default());
    Ok(output.replacen(
        "<svg ",
        &format!(
            "<svg viewBox=\"0 0 {} {}\" ",
            tree.size().width(),
            tree.size().height()
        ),
        1,
    ))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn latin_cyrillic_and_cjk_slots_fit_and_export_only_fixed_paths() {
        for (locale, text) in [
            (Locale::De, "Vierzig Zeichen für eine schnelle Prüfung"),
            (Locale::Ja, "毎日の設計で安全な共有結果を確認するシステム"),
            (Locale::Zh, "每日系统设计结果与安全共享预览"),
            (Locale::Ko, "매일 시스템 설계와 안전한 공유 결과"),
            (Locale::Ru, "Проверенный результат системы"),
        ] {
            for slot in [CardSize::Og, CardSize::Square]
                .into_iter()
                .flat_map(|size| layout(size).text.values())
            {
                let (size, fitted) = lines(text, slot, locale).unwrap();
                assert!(size >= slot.size * 0.8 && size <= slot.size);
                assert!(fitted.len() <= slot.max_lines);
                for line in fitted {
                    assert!(width(&line, size, slot, locale).unwrap() <= slot.max_width + 0.01);
                }
            }
            let svg = card_svg(
                &BoardSnapshot::default(),
                &PartCatalog::default(),
                text,
                "PASSED · p99 84 ms · 38 USD/mo",
                locale,
            )
            .unwrap();
            assert!(svg.contains("<rect"));
            let fixed = outlines(&svg, locale).unwrap();
            for forbidden in [
                "<text",
                "font-family",
                "<script",
                "<image",
                "foreignObject",
                "href=",
                "onload=",
            ] {
                assert!(!fixed.contains(forbidden), "{forbidden}");
            }
            assert!(fixed.contains("<path"));
            assert!(fixed.contains("width=\"1200\""));
        }
    }
    #[test]
    fn unsupported_rtl_glyphs_and_bidi_control_text_do_not_silently_render() {
        let make = |title: &str| crate::card::CardInput {
            kind: "run".into(),
            board: Default::default(),
            catalog: Default::default(),
            title: title.into(),
            result_line: String::new(),
            theme: "oxblood".into(),
            locale: Locale::En,
            part_labels: None,
        };
        assert!(make("مرحبا").svg().is_err());
        assert!(make("שלום").svg().is_err());
        assert!(make("abc\u{202e}def").svg().is_err());
    }
}
