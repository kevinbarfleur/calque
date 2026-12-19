//! The SVG document a glyph is rasterised from, for one use.
//!
//! The bundled files write a 2 unit stroke on their root element. The toolkit
//! turns a document into a tinted alpha mask, so the line is settled when the
//! document is parsed: a use's line is reached by rewriting that root before
//! the toolkit sees it. Documents are built once per glyph and use.

use super::Glyph;
use gpui_kit::AssetSource as _;
use gpui_kit::assets::{AllAssets, IconName};
use std::cell::RefCell;
use std::collections::HashMap;
use std::sync::Arc;

/// The grid every bundled glyph is drawn on, in units.
pub const GRID: f32 = 24.;

/// The stroke, in grid units, that draws a line of `glyph.line` pixels when
/// the glyph is `glyph.size` pixels wide.
pub fn line_units(glyph: Glyph) -> f32 {
    glyph.line.as_f32() * GRID / glyph.size.as_f32()
}

type Key = (IconName, u32, u32);

thread_local! {
    /// Documents already built; the uses are few, so the map stays small.
    static DOCUMENTS: RefCell<HashMap<Key, Option<Arc<[u8]>>>> = RefCell::default();
}

/// The bundled glyph `name`, rewritten to be drawn `glyph.size` wide with a
/// line of `glyph.line`. `None` when the file is missing or has no root
/// element to rewrite.
pub fn document(name: IconName, glyph: Glyph) -> Option<Arc<[u8]>> {
    let key = (
        name,
        glyph.size.as_f32().to_bits(),
        glyph.line.as_f32().to_bits(),
    );
    DOCUMENTS.with(|documents| {
        documents
            .borrow_mut()
            .entry(key)
            .or_insert_with(|| build(name, glyph))
            .clone()
    })
}

fn build(name: IconName, glyph: Glyph) -> Option<Arc<[u8]>> {
    // A glyph we redrew is drawn from our own file (see `redrawn`).
    if let Some(source) = super::redrawn::source(name) {
        return rewrite(source, glyph);
    }
    let source = AllAssets.load(&name.path()).ok().flatten()?;
    rewrite(std::str::from_utf8(&source).ok()?, glyph)
}

/// `text`, a glyph's SVG, rewritten to be drawn `glyph.size` wide with a
/// line of `glyph.line`.
pub(crate) fn rewrite(text: &str, glyph: Glyph) -> Option<Arc<[u8]>> {
    let size = number(glyph.size.as_f32());
    let line = number(line_units(glyph));
    let document = set_root_attributes(
        text,
        &[("width", &size), ("height", &size), ("stroke-width", &line)],
    )?;
    Some(Arc::from(document.into_bytes()))
}

/// A number as SVG writes it: at most four decimals, no trailing zeros.
pub(crate) fn number(value: f32) -> String {
    let text = format!("{value:.4}");
    let text = text.trim_end_matches('0').trim_end_matches('.');
    if text == "-0" { "0" } else { text }.to_string()
}

/// `svg` with the given attributes of its root element set, replacing the
/// values it already has and keeping every other attribute and child.
pub(crate) fn set_root_attributes(svg: &str, attributes: &[(&str, &str)]) -> Option<String> {
    let open = svg.find("<svg")?;
    let close = open + svg[open..].find('>')?;
    // A root that closes itself keeps its slash after the attributes.
    let end = if svg[..close].ends_with('/') {
        close - 1
    } else {
        close
    };
    let mut kept = parse_attributes(&svg[open + "<svg".len()..end])?;
    for &(name, value) in attributes {
        match kept.iter_mut().find(|(existing, _)| *existing == name) {
            Some(existing) => existing.1 = value,
            None => kept.push((name, value)),
        }
    }
    let mut out = String::with_capacity(svg.len() + 32);
    out.push_str(&svg[..open]);
    out.push_str("<svg");
    for (name, value) in kept {
        out.push_str(&format!(" {name}=\"{value}\""));
    }
    out.push_str(&svg[end..]);
    Some(out)
}

/// The `name="value"` pairs of a start tag, in order. `None` for anything
/// else, so a document this cannot read is left to the bundled file.
fn parse_attributes(mut rest: &str) -> Option<Vec<(&str, &str)>> {
    let mut attributes = Vec::new();
    loop {
        rest = rest.trim_start();
        if rest.is_empty() {
            return Some(attributes);
        }
        let equals = rest.find('=')?;
        let name = rest[..equals].trim_end();
        if name.is_empty() || name.contains(|c: char| c.is_whitespace() || c == '"') {
            return None;
        }
        let quoted = rest[equals + 1..].trim_start();
        let quote = quoted.chars().next().filter(|c| matches!(c, '"' | '\''))?;
        let length = quoted[1..].find(quote)?;
        attributes.push((name, &quoted[1..1 + length]));
        rest = &quoted[1 + length + 1..];
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tokens::{glyph, stroke};

    #[test]
    fn the_units_keep_the_line_in_pixels() {
        // The reference's strokes, back from the pixel lines F-011 adopted.
        let close = |a: f32, b: f32| (a - b).abs() < 0.001;
        assert!(close(line_units(Glyph::new(glyph::LG, stroke::GLYPH)), 2.));
        assert!(close(
            line_units(Glyph::new(glyph::LG, stroke::COMPOSER_GLYPH)),
            1.5
        ));
        assert!(close(
            line_units(Glyph::new(glyph::MD, stroke::CHIP_GLYPH)),
            2.1
        ));
        // A chip glyph drawn at 12 keeps its line: 2.45 units (ICO-05).
        assert!(close(
            line_units(Glyph::new(glyph::XS, stroke::CHIP_GLYPH)),
            2.45
        ));
        assert!(close(line_units(Glyph::new(glyph::XS, stroke::CHECK)), 3.));
    }

    #[test]
    fn numbers_are_written_short() {
        assert_eq!(number(2.), "2");
        assert_eq!(number(2.45), "2.45");
        assert_eq!(number(8. / 3.), "2.6667");
        assert_eq!(number(-0.00001), "0");
    }

    #[test]
    fn the_root_attributes_are_replaced_in_place() {
        let svg = "<svg\n  xmlns=\"http://www.w3.org/2000/svg\"\n  width=\"24\"\n  height=\"24\"\n  \
                   stroke-width=\"2\"\n>\n  <path d=\"M5 12h14\" stroke-width=\"2\" />\n</svg>\n";
        let out = set_root_attributes(svg, &[("width", "16"), ("stroke-width", "1.5")]).unwrap();
        assert_eq!(
            out,
            "<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"16\" height=\"24\" \
             stroke-width=\"1.5\">\n  <path d=\"M5 12h14\" stroke-width=\"2\" />\n</svg>\n"
        );
    }

    #[test]
    fn missing_attributes_are_added_and_odd_roots_refused() {
        let out = set_root_attributes("<?xml?><svg viewBox='0 0 24 24'/>", &[("width", "12")]);
        assert_eq!(
            out.as_deref(),
            Some("<?xml?><svg viewBox=\"0 0 24 24\" width=\"12\"/>")
        );
        assert_eq!(set_root_attributes("<path d=\"\"/>", &[]), None);
        assert_eq!(set_root_attributes("<svg hidden>", &[]), None);
        assert_eq!(set_root_attributes("<svg width=24>", &[]), None);
    }

    #[test]
    fn every_bundled_glyph_can_be_rewritten() {
        let use_ = Glyph::new(glyph::SM, stroke::COMPOSER_GLYPH);
        let unreadable: Vec<IconName> = IconName::ALL
            .iter()
            .copied()
            .filter(|name| build(*name, use_).is_none())
            .collect();
        assert!(unreadable.is_empty(), "{unreadable:?}");
        let check = String::from_utf8(build(IconName::Check, use_).unwrap().to_vec()).unwrap();
        assert!(check.contains(" width=\"13\" height=\"13\""), "{check}");
        assert!(check.contains(" stroke-width=\"1.8462\""), "{check}");
        assert!(check.contains("<path d=\"M20 6 9 17l-5-5\" />"), "{check}");
    }

    #[test]
    fn a_document_is_built_once_per_use() {
        let use_ = Glyph::new(glyph::MD, stroke::CHIP_GLYPH);
        let first = document(IconName::Funnel, use_).unwrap();
        let again = document(IconName::Funnel, use_).unwrap();
        assert!(Arc::ptr_eq(&first, &again));
        let other = document(IconName::Funnel, Glyph::new(glyph::XS, stroke::CHIP_GLYPH));
        assert!(!Arc::ptr_eq(&first, &other.unwrap()));
    }
}
