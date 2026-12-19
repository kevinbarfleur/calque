//! The stop square (ICO-23): a filled rounded square in the colour of the
//! disc's ink. Filled, because an outline square in a disc reads as an
//! empty checkbox (D-066); a quad, so its edges land on device pixels.

use crate::tokens::{glyph, mark};
use gpui_kit::{Div, Hsla, ParentElement as _, Pixels, Styled as _, div};

/// Its side ([`mark::STOP`]).
pub fn side() -> Pixels {
    mark::STOP
}

/// Its corner ([`mark::STOP_CORNER`]).
pub const CORNER: Pixels = mark::STOP_CORNER;

/// The stop square in `color`, centred in a box the size of a control glyph
/// so it takes a glyph's place without moving its neighbours.
pub fn stop_mark(color: Hsla) -> Div {
    div()
        .size(glyph::LG)
        .flex_none()
        .flex()
        .items_center()
        .justify_center()
        .child(div().size(side()).rounded(CORNER).bg(color))
}

#[cfg(test)]
mod tests {
    use super::*;
    use gpui_kit::px;

    #[test]
    fn the_square_has_the_reference_metrics() {
        assert_eq!((side(), CORNER), (px(10.), px(2.)));
    }
}
