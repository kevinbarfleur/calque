//! A count badge (ICO-26), such as the number of changed files on the
//! Changes tab: a capsule at least as wide as it is tall, with tabular
//! digits, capped at "99+".
//!
//! The reference's badge is a red alert; a count of changes is not an alarm,
//! so ours is a quiet plate of the ink, or a status hue when the caller says
//! the count is one. The tab or row around it says the count in words.

use crate::theme::{ActiveTheme as _, Status};
use crate::tokens::{mark, radius, space, text};
use gpui_kit::{
    App, FontFeatures, FontWeight, IntoElement, ParentElement as _, Pixels, RenderOnce,
    SharedString, Styled as _, Window, div,
};
use std::sync::Arc;

/// The badge's height, and its narrowest width ([`mark::BADGE`]).
pub fn height() -> Pixels {
    mark::BADGE
}
/// The largest count written out; anything above reads "99+".
pub const MAX: usize = 99;

/// What the badge shows for `count`: nothing for zero.
pub fn count_text(count: usize) -> Option<SharedString> {
    match count {
        0 => None,
        1..=MAX => Some(count.to_string().into()),
        _ => Some(format!("{MAX}+").into()),
    }
}

#[derive(IntoElement)]
pub struct CountBadge {
    count: usize,
    tone: Option<Status>,
}

impl CountBadge {
    pub fn new(count: usize) -> Self {
        Self { count, tone: None }
    }

    /// Paints the badge in a status hue, for a count that means that status.
    pub fn tone(mut self, status: Status) -> Self {
        self.tone = Some(status);
        self
    }
}

impl RenderOnce for CountBadge {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let colors = cx.theme().colors;
        let Some(label) = count_text(self.count) else {
            // Zero draws nothing and takes no room.
            return div();
        };
        let (plate, ink) = match self.tone {
            Some(status) => {
                let hue = colors.hue(status);
                (hue.tint, hue.strong)
            }
            None => (colors.wash(colors.state.track), colors.text_secondary),
        };
        let (size, line) = text::MICRO;
        div()
            .h(height())
            .min_w(height())
            .flex_none()
            .flex()
            .items_center()
            .justify_center()
            .px(space::XS)
            .rounded(radius::PILL)
            .bg(plate)
            .text_size(size)
            .line_height(line)
            .font_weight(FontWeight::SEMIBOLD)
            // Tabular digits, so a count that changes does not change width.
            .font_features(FontFeatures(Arc::new(vec![("tnum".into(), 1)])))
            .text_color(ink)
            .child(label)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_badge_has_the_reference_height() {
        assert_eq!(height(), gpui_kit::px(18.));
    }

    #[test]
    fn counts_are_capped_and_zero_is_hidden() {
        assert_eq!(count_text(0), None);
        assert_eq!(count_text(1).as_deref(), Some("1"));
        assert_eq!(count_text(99).as_deref(), Some("99"));
        assert_eq!(count_text(100).as_deref(), Some("99+"));
        assert_eq!(count_text(12_345).as_deref(), Some("99+"));
    }
}
