//! The text parts of a list: the label over a section of rows, the line that
//! says a list is empty, and the status line that says why it is empty,
//! loading or failed.
//!
//! # Anatomy
//!
//! All three share the list's text edge: 16 px from the list's side, where a
//! row's title starts (SH-43).
//!
//! | Part | Type | Ink | Padding |
//! | --- | --- | --- | --- |
//! | [`SectionLabel`] (SH-43) | micro on 15, semibold | secondary | 12 above, 4 below, 16 each side |
//! | [`EmptyText`] (SH-43) | body | secondary | 12 above and below, 16 each side |
//! | [`StatusLine`] (COD-13) | lead | secondary, or the danger hue | 13 above and below, 16 each side |
//!
//! A section label holds an optional trailing slot pushed to the right, such
//! as a count or a small action. None of the three takes input: a control in
//! the trailing slot is its own.
//!
//! # Automation
//!
//! A section label is a heading, the empty text a text node, and a status
//! line a status node whose value says its tone (`muted` or `danger`), each
//! under the caller's id.
//!
//! # Tokens
//!
//! The section label's line and the status line's padding are the
//! reference's, from [`tokens::row`](crate::tokens::row).

use crate::automation::{Automation as _, Node, Role};
use crate::theme::{ActiveTheme as _, Colors, Status};
use crate::tokens::{row, space, text};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{
    AnyElement, App, FontWeight, Hsla, IntoElement, ParentElement as _, RenderOnce, SharedString,
    Styled as _, Window, div,
};

/// The label over a section of rows (SH-43), with an optional trailing slot.
#[derive(IntoElement)]
pub struct SectionLabel {
    id: SharedString,
    title: SharedString,
    trailing: Option<AnyElement>,
}

impl SectionLabel {
    /// `id` is the automation id, such as `sidebar.section.machines`.
    pub fn new(id: impl Into<SharedString>, title: impl Into<SharedString>) -> Self {
        Self {
            id: id.into(),
            title: title.into(),
            trailing: None,
        }
    }

    /// Content pushed to the label's right end, such as a count or an action.
    pub fn trailing(mut self, element: impl IntoElement) -> Self {
        self.trailing = Some(element.into_any_element());
        self
    }
}

impl RenderOnce for SectionLabel {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let colors = cx.theme().colors;
        let (size, line) = (text::MICRO.0, row::SECTION_LINE);
        div()
            .flex()
            .items_center()
            .gap(space::MD)
            .px(space::XL)
            .pt(space::LG)
            .pb(space::XS)
            .text_size(size)
            .line_height(line)
            .font_weight(FontWeight::SEMIBOLD)
            .text_color(colors.text_secondary)
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .truncate()
                    .child(self.title.clone()),
            )
            .when_some(self.trailing, |label, trailing| {
                label.child(div().flex_none().flex().items_center().child(trailing))
            })
            .automation(Node::new(self.id, Role::Heading, self.title))
    }
}

/// The line that says a list is empty (SH-43), such as "No chats yet".
#[derive(IntoElement)]
pub struct EmptyText {
    id: SharedString,
    text: SharedString,
}

impl EmptyText {
    pub fn new(id: impl Into<SharedString>, text: impl Into<SharedString>) -> Self {
        Self {
            id: id.into(),
            text: text.into(),
        }
    }
}

impl RenderOnce for EmptyText {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let (size, line) = text::BODY;
        div()
            .px(space::XL)
            .py(space::LG)
            .text_size(size)
            .line_height(line)
            .text_color(cx.theme().colors.text_secondary)
            .child(self.text.clone())
            .automation(Node::new(self.id, Role::Text, self.text))
    }
}

/// What a status line says about its list.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum StatusTone {
    /// Loading, or a reason the list is empty, such as "Connect to load
    /// remote history".
    #[default]
    Muted,
    /// A failure, such as "Could not load changes".
    Danger,
}

impl StatusTone {
    pub const ALL: [Self; 2] = [Self::Muted, Self::Danger];

    /// A stable key, the node's value.
    pub fn key(self) -> &'static str {
        match self {
            Self::Muted => "muted",
            Self::Danger => "danger",
        }
    }

    /// The line's ink: secondary, or the danger hue's strong step, which
    /// reads at 4.5:1 on every ground (COD-13: `--color10` or `--red10`).
    pub fn ink(self, colors: &Colors) -> Hsla {
        match self {
            Self::Muted => colors.text_secondary,
            Self::Danger => colors.hue(Status::Danger).strong,
        }
    }
}

/// A line of state inside a list (COD-13), such as "Loading changes" or an
/// error.
#[derive(IntoElement)]
pub struct StatusLine {
    id: SharedString,
    text: SharedString,
    tone: StatusTone,
}

impl StatusLine {
    pub fn new(id: impl Into<SharedString>, text: impl Into<SharedString>) -> Self {
        Self {
            id: id.into(),
            text: text.into(),
            tone: StatusTone::Muted,
        }
    }

    pub fn tone(mut self, tone: StatusTone) -> Self {
        self.tone = tone;
        self
    }
}

impl RenderOnce for StatusLine {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let (size, line) = text::LEAD;
        div()
            .px(space::XL)
            .py(row::STATUS_PADDING)
            .text_size(size)
            .line_height(line)
            .text_color(self.tone.ink(&cx.theme().colors))
            .child(self.text.clone())
            .automation(Node::new(self.id, Role::Status, self.text).value(self.tone.key()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_tone_has_its_key_and_ink() {
        for colors in [Colors::dark(), Colors::light()] {
            assert_eq!(StatusTone::Muted.ink(&colors), colors.text_secondary);
            assert_eq!(
                StatusTone::Danger.ink(&colors),
                colors.hue(Status::Danger).strong
            );
        }
        assert_eq!(StatusTone::Muted.key(), "muted");
        assert_eq!(StatusTone::Danger.key(), "danger");
        assert_eq!(StatusTone::default(), StatusTone::Muted);
    }
}
