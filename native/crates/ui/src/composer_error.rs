//! The composer's error line: why the last request of a chat failed, in the
//! card's trailing cluster before Retry (CMP-19, F-077).
//!
//! # Anatomy
//!
//! One line of 12/18 text at weight 500 in the danger hue's strong step
//! (CMP-19: `--red10`, which reads at 4.5:1 on every ground), at most
//! [`COMPOSER_ERROR_WIDTH`] (220 px) wide, never wrapping. Its whole text
//! is its tooltip (better than the reference, whose line is cut with no
//! way to read the rest).
//!
//! # A cut line stays whole for selection
//!
//! The text can be selected with the pointer and copied with the clipboard
//! keys, all of it. The reference ends a cut line with an ellipsis; an
//! ellipsis replaces the hidden text in the laid out line, so a selection
//! would only reach what shows (the toolkit refuses a double or triple
//! click on such a line: `gpui-base` `text_selection.rs`,
//! `carets_for_multi_click`). Ours lays the whole text out, clips it at
//! the line's width and fades its cut end into the card
//! ([`COMPOSER_EDGE_FADE`](crate::metrics::COMPOSER_EDGE_FADE)), as the
//! card's own tools fade where more lie out of view; a drag past the end
//! or a triple click selects the rest.
//!
//! # In a narrow pane
//!
//! The card's trailing cluster never shrinks (CMP-04), so the line takes
//! only what the row leaves it ([`ComposerError::room`], read from the
//! card's last frame by `ComposerCardState::error_room`): the model chip
//! drops to its mark first, then the line narrows, cut and faded as above.
//! Retry, stop and send keep their place inside the card down to the
//! narrowest pane.
//!
//! # States
//!
//! None of its own: it takes no focus and runs nothing. The pointer over
//! it shows the tooltip; a press starts a selection.
//!
//! # Automation
//!
//! A status node under the caller's id, named by the whole text, with the
//! tooltip's text as its description and `whole` or `cut` as its value.

use crate::automation::{Automation as _, Node, Role};
use crate::composer_card::edge_fade;
use crate::fonts;
use crate::interaction::child_id;
use crate::metrics::{COMPOSER_ERROR_TEXT, COMPOSER_ERROR_WIDTH};
use crate::theme::{ActiveTheme as _, Elevation, Status};
use crate::tooltip::tooltip;
use gpui_kit::base::SelectableText;
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{
    App, ElementId, Font, FontWeight, Hsla, InteractiveElement as _, IntoElement,
    ParentElement as _, Pixels, RenderOnce, SharedString, StatefulInteractiveElement as _,
    Styled as _, TextRun, Window, div, font,
};

/// The error line of a composer's control row.
#[derive(IntoElement)]
pub struct ComposerError {
    id: SharedString,
    text: SharedString,
    room: Option<Pixels>,
}

impl ComposerError {
    /// `id` is the automation id, such as `pane.1.error`; `text` the whole
    /// sentence.
    pub fn new(id: impl Into<SharedString>, text: impl Into<SharedString>) -> Self {
        Self {
            id: id.into(),
            text: text.into(),
            room: None,
        }
    }

    /// What the card's row leaves the line, when narrower than its width
    /// (`ComposerCardState::error_room`): the model chip gives way first,
    /// then the line.
    pub fn room(mut self, room: Option<Pixels>) -> Self {
        self.room = room;
        self
    }

    /// How wide the line may be.
    fn width(&self) -> Pixels {
        self.room
            .map_or(COMPOSER_ERROR_WIDTH, |room| room.min(COMPOSER_ERROR_WIDTH))
    }

    /// What its tooltip says: the whole text, however much of it shows.
    pub fn tooltip_text(&self) -> SharedString {
        self.text.clone()
    }
}

/// Whether a line laid out `width` wide is cut at `room`.
pub fn is_cut(width: Pixels, room: Pixels) -> bool {
    width > room
}

/// The width `text` takes on one line, in the error line's face.
fn measure(text: &SharedString, window: &mut Window) -> Pixels {
    let run = TextRun {
        len: text.len(),
        font: Font {
            weight: FontWeight::MEDIUM,
            ..font(fonts::SANS)
        },
        color: Hsla::default(),
        background_color: None,
        underline: None,
        strikethrough: None,
    };
    window
        .text_system()
        .shape_line(text.clone(), COMPOSER_ERROR_TEXT.0, &[run], None)
        .width
}

impl RenderOnce for ComposerError {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let colors = cx.theme().colors;
        let (size, line) = COMPOSER_ERROR_TEXT;
        let room = self.width();
        let cut = is_cut(measure(&self.text, window), room);
        let id = ElementId::Name(self.id.clone());
        let fill = colors.elevated_fill(Elevation::Composer);
        let node = Node::new(self.id.clone(), Role::Status, self.text.clone())
            .value(if cut { "cut" } else { "whole" })
            .description(self.tooltip_text());
        div()
            .id(id.clone())
            .relative()
            .flex_none()
            .max_w(room)
            .overflow_hidden()
            .whitespace_nowrap()
            .font_family(fonts::SANS)
            .text_size(size)
            .line_height(line)
            .font_weight(FontWeight::MEDIUM)
            .text_color(colors.hue(Status::Danger).strong)
            .tooltip(tooltip(self.tooltip_text()))
            .child(SelectableText::new(child_id(&id, "text"), self.text))
            .when(cut, |line| line.child(edge_fade(fill, false, 1.)))
            .automation(node)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use gpui_kit::px;

    #[test]
    fn a_line_is_cut_past_its_room_only() {
        assert!(!is_cut(px(0.), COMPOSER_ERROR_WIDTH));
        assert!(!is_cut(COMPOSER_ERROR_WIDTH, COMPOSER_ERROR_WIDTH));
        assert!(is_cut(COMPOSER_ERROR_WIDTH + px(0.5), COMPOSER_ERROR_WIDTH));
        // The row's room caps the line's width, never widens it.
        let line = |room| ComposerError::new("e", "x").room(room).width();
        assert_eq!(line(None), COMPOSER_ERROR_WIDTH);
        assert_eq!(line(Some(px(120.))), px(120.));
        assert_eq!(line(Some(px(400.))), COMPOSER_ERROR_WIDTH);
    }

    #[test]
    fn the_chip_gives_way_before_the_line() {
        use crate::composer_card::error_room;
        use crate::metrics::{COMPOSER_CONTROL, COMPOSER_CONTROL_GAP, COMPOSER_TOOLBAR_INSET};
        // A row of 428 inside its insets: the rest of the cluster (the
        // line of 200 drawn, a gap, Retry 70, a gap, send 28) is 314 wide.
        let row = px(428.) + COMPOSER_TOOLBAR_INSET * 2.;
        let rest = px(314.);
        let room = error_room(row, rest, px(200.), px(40.), false);
        assert_eq!(room, px(428. - 114. - 40.) - COMPOSER_CONTROL_GAP);
        // The leading group keeps one control.
        assert_eq!(
            error_room(row, rest, px(200.), px(40.), true),
            room - COMPOSER_CONTROL - COMPOSER_CONTROL_GAP
        );
        // Never below nothing.
        assert_eq!(error_room(px(100.), rest, px(0.), px(40.), true), px(0.));
    }

    #[test]
    fn the_tooltip_says_the_whole_text() {
        let text = "The message was not sent: OpenCode answered with an error.";
        assert_eq!(
            ComposerError::new("pane.1.error", text).tooltip_text(),
            text
        );
    }
}
