//! The selection disc of a multiple choice (ICO-27): a ring when the option
//! is not picked, a filled disc with a check when it is.
//!
//! The reference fills it with the system blue; ours takes the primary pair,
//! as every chosen state of our monochrome palette does. The ring is drawn at
//! the check line, so the empty and the picked states weigh the same. A
//! single choice shows a bare check at [`Glyph::CHECK`] instead.

use crate::icon::{Glyph, IconName};
use crate::theme::ActiveTheme as _;
use crate::tokens::{mark, radius, stroke};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{
    App, IntoElement, ParentElement as _, Pixels, RenderOnce, Styled as _, Window, div,
};

/// The disc's diameter ([`mark::CHECK_DISC`]).
pub fn disc() -> Pixels {
    mark::CHECK_DISC
}

#[derive(IntoElement)]
pub struct CheckDisc {
    checked: bool,
}

impl CheckDisc {
    pub fn new(checked: bool) -> Self {
        Self { checked }
    }
}

impl RenderOnce for CheckDisc {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let colors = cx.theme().colors;
        let edge = if self.checked {
            colors.primary
        } else {
            // The off track of a switch: an edge that stays visible on any ground.
            colors.wash(colors.state.track)
        };
        div()
            .size(disc())
            .flex_none()
            .flex()
            .items_center()
            .justify_center()
            .rounded(radius::PILL)
            .border(stroke::CHECK)
            .border_color(edge)
            .when(self.checked, |disc| {
                disc.bg(colors.primary)
                    .child(Glyph::DISC_CHECK.icon(IconName::Check, colors.primary_ink))
            })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tokens::glyph;
    use gpui_kit::px;

    #[test]
    fn the_check_fits_inside_the_ring() {
        assert_eq!(disc(), px(20.));
        assert!(Glyph::DISC_CHECK.size + stroke::CHECK * 2. <= disc());
        assert_eq!(Glyph::DISC_CHECK.size, glyph::XS);
    }
}
