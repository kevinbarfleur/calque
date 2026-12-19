//! The line above the first row of a day in a transcript (F-097: TRC-31,
//! TRP-20).
//!
//! # Anatomy
//!
//! The day and the time, such as "Dec 9, 3:42 PM" (the caller's words,
//! `time::day_line`), centred as the reference draws it on Windows and
//! Linux, in the small size at weight 600 in the tertiary ink, with
//! [`DAY_LINE_TOP`] above, [`DAY_LINE_BOTTOM`] under and [`DAY_LINE_INSET`]
//! at each side. No pill and no band: every row carries its own time
//! (TRP-20).
//!
//! # States
//!
//! None: the line is read, never acted on. It appears with its row, at
//! once (TRC-31: no motion).
//!
//! # Automation
//!
//! A heading node with the caller's id, named by its text.

use crate::automation::{Automation as _, Node, Role};
use crate::metrics::{DAY_LINE_BOTTOM, DAY_LINE_INSET, DAY_LINE_TOP};
use crate::theme::ActiveTheme as _;
use crate::tokens::text;
use gpui_kit::{
    App, FontWeight, IntoElement, ParentElement as _, RenderOnce, SharedString, Styled as _,
    Window, div,
};

/// A day line. See the module documentation.
#[derive(IntoElement)]
pub struct DayLine {
    id: SharedString,
    text: SharedString,
}

impl DayLine {
    /// `id` is the automation id; `text` the day and time it says.
    pub fn new(id: impl Into<SharedString>, text: impl Into<SharedString>) -> Self {
        Self {
            id: id.into(),
            text: text.into(),
        }
    }
}

impl RenderOnce for DayLine {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        div()
            .flex()
            .justify_center()
            .pt(DAY_LINE_TOP)
            .pb(DAY_LINE_BOTTOM)
            .px(DAY_LINE_INSET)
            .child(
                div()
                    .truncate()
                    .text_size(text::SMALL.0)
                    .line_height(text::SMALL.1)
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(cx.theme().colors.text_tertiary)
                    .child(self.text.clone())
                    .automation(Node::new(self.id, Role::Heading, self.text)),
            )
    }
}
