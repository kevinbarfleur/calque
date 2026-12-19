//! Glyphs we draw ourselves, in place of the bundled file of the same name.
//!
//! The icon review (F-013) looked at every bundled glyph whose drawing
//! differs from the reference's at the sizes and lines we draw it. A glyph
//! is redrawn only when the bundled file does not read at its use; the
//! drawing keeps the set's 24 unit grid, 2 unit stroke and round caps and
//! joins, so the stroke pipeline rewrites it like any bundled file, and every
//! use of the name draws it. The review and the reasons for each drawing are
//! in `assets/icons/README.md`.

use super::Glyph;
use super::document::rewrite;
use gpui_kit::AssetSource as _;
use gpui_kit::assets::{AllAssets, IconName};
use std::sync::Arc;

/// Each redrawn glyph, with our source for it.
const DRAWINGS: [(IconName, &str); 1] = [(
    // The bundled tail drops 3 units below the body, under 2 px at the 13
    // and 14 px the Chat tab and its neighbours use, so it reads as a plain
    // box there. Ours keeps the set's joint and rounded tip and drops 4.5
    // units, from a body 18 by 14 that sits with the page glyphs.
    IconName::MessageSquare,
    include_str!("../../assets/icons/message-square.svg"),
)];

/// The glyphs drawn from our own files.
pub fn names() -> impl Iterator<Item = IconName> {
    DRAWINGS.iter().map(|(name, _)| *name)
}

/// Our source for `name`, when we redrew it.
pub fn source(name: IconName) -> Option<&'static str> {
    DRAWINGS
        .iter()
        .find(|(redrawn, _)| *redrawn == name)
        .map(|(_, source)| *source)
}

/// The bundled file of `name`, rewritten for `glyph` the way ours is: the
/// other half of the gallery's side-by-side and of the review's tests. It is
/// built on each call, since nothing in the window draws it.
pub fn bundled(name: IconName, glyph: Glyph) -> Option<Arc<[u8]>> {
    let source = AllAssets.load(&name.path()).ok().flatten()?;
    rewrite(std::str::from_utf8(&source).ok()?, glyph)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::icon::document::number;
    use crate::icon::{document, line_units};
    use crate::tokens::{glyph, stroke};

    #[test]
    fn a_redrawn_glyph_is_drawn_from_our_file_at_the_use_line() {
        let use_ = Glyph::new(glyph::SM, stroke::GLYPH);
        for name in names() {
            let ours = String::from_utf8(document(name, use_).unwrap().to_vec()).unwrap();
            let bundled = String::from_utf8(bundled(name, use_).unwrap().to_vec()).unwrap();
            assert_ne!(ours, bundled, "{name:?}");
            // The same root rewrite as a bundled glyph: the use's line at 13 px.
            let line = format!(" stroke-width=\"{}\"", number(line_units(use_)));
            for document in [&ours, &bundled] {
                assert!(
                    document.contains(" width=\"13\" height=\"13\""),
                    "{document}"
                );
                assert!(document.contains(&line), "{document}");
            }
            let path = source(name).unwrap();
            let drawing = &path[path.find("<path").unwrap()..];
            assert!(ours.contains(drawing), "{name:?}");
        }
    }

    #[test]
    fn our_files_keep_the_set_grid_and_stroke() {
        for name in names() {
            let source = source(name).unwrap();
            for attribute in [
                "viewBox=\"0 0 24 24\"",
                "fill=\"none\"",
                "stroke=\"currentColor\"",
                "stroke-width=\"2\"",
                "stroke-linecap=\"round\"",
                "stroke-linejoin=\"round\"",
            ] {
                assert!(source.contains(attribute), "{name:?} lacks {attribute}");
            }
            // One root, which the pipeline can rewrite.
            assert_eq!(source.matches("<svg").count(), 1, "{name:?}");
        }
    }

    #[test]
    fn other_glyphs_keep_the_bundled_file() {
        assert_eq!(source(IconName::Terminal), None);
        let use_ = Glyph::new(glyph::MD, stroke::GLYPH);
        assert_eq!(
            document(IconName::Terminal, use_).as_deref(),
            bundled(IconName::Terminal, use_).as_deref()
        );
    }
}
