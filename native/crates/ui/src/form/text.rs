//! The text of a settings page: its title, the prose and notes between and
//! inside sections, and copyable code (SET-26, SET-64).

use super::{IconTile, TileSize};
use crate::automation::{Automation as _, Node, Role};
use crate::fonts;
use crate::icon::Face;
use crate::theme::{ActiveTheme as _, Colors, Status};
use crate::tokens::form;
use gpui_kit::base::SelectableText;
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{
    App, ElementId, FontWeight, Hsla, IntoElement, ParentElement as _, RenderOnce, SharedString,
    Styled as _, Window, div,
};

/// A page's title (SET-26, SET-64: 22/28), with an optional tile before it
/// (11-gaps 2: a 26 px tile). The reference sets it at weight 700 with
/// -0.02 em of tracking; ours is the heaviest bundled weight, semibold, at
/// the face's own tracking.
#[derive(IntoElement)]
pub struct PageTitle {
    id: SharedString,
    title: SharedString,
    icon: Option<Face>,
}

impl PageTitle {
    /// `id` is the automation id, such as `settings.title`.
    pub fn new(id: impl Into<SharedString>, title: impl Into<SharedString>) -> Self {
        Self {
            id: id.into(),
            title: title.into(),
            icon: None,
        }
    }

    /// A tile carrying `face` before the title.
    pub fn icon(mut self, face: impl Into<Face>) -> Self {
        self.icon = Some(face.into());
        self
    }
}

impl RenderOnce for PageTitle {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let (size, line) = form::PAGE_TITLE;
        div()
            .flex()
            .items_center()
            .gap(form::PAGE_TITLE_GAP)
            .when_some(self.icon, |title, face| {
                title.child(IconTile::new(face).size(TileSize::Header))
            })
            .child(
                div()
                    .min_w_0()
                    .text_size(size)
                    .line_height(line)
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(cx.theme().colors.text)
                    .truncate()
                    .child(self.title.clone()),
            )
            .automation(Node::new(self.id, Role::Heading, self.title))
    }
}

/// What a line of a settings page's text is (SET-26).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TextStyle {
    /// An explanatory paragraph, in the primary ink.
    Prose,
    /// A loading or empty note, in the secondary ink.
    Note,
    /// An inline error, in the danger hue.
    Error,
    /// An inline notice that something worked, in the success hue.
    Success,
}

impl TextStyle {
    pub const ALL: [Self; 4] = [Self::Prose, Self::Note, Self::Error, Self::Success];

    pub fn ink(self, colors: &Colors) -> Hsla {
        match self {
            Self::Prose => colors.text,
            Self::Note => colors.text_secondary,
            Self::Error => colors.hue(Status::Danger).solid,
            Self::Success => colors.hue(Status::Success).solid,
        }
    }

    /// The node's role: prose is text; a note, an error and a notice say a
    /// state, as a list's status line does.
    pub fn role(self) -> Role {
        match self {
            Self::Prose => Role::Text,
            Self::Note | Self::Error | Self::Success => Role::Status,
        }
    }

    /// The state a status line names, as its node's value.
    pub fn key(self) -> Option<&'static str> {
        match self {
            Self::Prose => None,
            Self::Note => Some("muted"),
            Self::Error => Some("danger"),
            Self::Success => Some("success"),
        }
    }
}

/// A paragraph or a line of state on a settings page (SET-26: 13/18). It
/// wraps to its container's width.
#[derive(IntoElement)]
pub struct FormText {
    id: SharedString,
    text: SharedString,
    style: TextStyle,
}

impl FormText {
    pub fn new(
        id: impl Into<SharedString>,
        text: impl Into<SharedString>,
        style: TextStyle,
    ) -> Self {
        Self {
            id: id.into(),
            text: text.into(),
            style,
        }
    }

    pub fn prose(id: impl Into<SharedString>, text: impl Into<SharedString>) -> Self {
        Self::new(id, text, TextStyle::Prose)
    }

    pub fn note(id: impl Into<SharedString>, text: impl Into<SharedString>) -> Self {
        Self::new(id, text, TextStyle::Note)
    }

    pub fn error(id: impl Into<SharedString>, text: impl Into<SharedString>) -> Self {
        Self::new(id, text, TextStyle::Error)
    }

    pub fn success(id: impl Into<SharedString>, text: impl Into<SharedString>) -> Self {
        Self::new(id, text, TextStyle::Success)
    }
}

impl RenderOnce for FormText {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let (size, line) = form::PROSE;
        let mut node = Node::new(self.id, self.style.role(), self.text.clone());
        node.value = self.style.key().map(SharedString::from);
        div()
            .min_w_0()
            .text_size(size)
            .line_height(line)
            .text_color(self.style.ink(&cx.theme().colors))
            .child(self.text)
            .automation(node)
    }
}

/// A command or a fingerprint to copy, in the mono face (SET-26
/// `settingsCode`: 12/18): the pointer selects it and the clipboard keys copy
/// the selection.
#[derive(IntoElement)]
pub struct Code {
    id: SharedString,
    text: SharedString,
}

impl Code {
    pub fn new(id: impl Into<SharedString>, text: impl Into<SharedString>) -> Self {
        Self {
            id: id.into(),
            text: text.into(),
        }
    }
}

impl RenderOnce for Code {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let (size, line) = form::CODE;
        let text_id = ElementId::Name(format!("{}.text", self.id).into());
        div()
            .min_w_0()
            .font_family(fonts::MONO)
            .font_features(fonts::as_written())
            .text_size(size)
            .line_height(line)
            .text_color(cx.theme().colors.text)
            .child(SelectableText::new(text_id, self.text.clone()))
            .automation(Node::new(self.id, Role::Text, self.text))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_text_style_has_its_ink_role_and_key() {
        for colors in [Colors::dark(), Colors::light()] {
            assert_eq!(TextStyle::Prose.ink(&colors), colors.text);
            assert_eq!(TextStyle::Note.ink(&colors), colors.text_secondary);
            assert_eq!(TextStyle::Error.ink(&colors), colors.danger);
            assert_eq!(TextStyle::Success.ink(&colors), colors.success);
        }
        assert_eq!(TextStyle::Prose.role(), Role::Text);
        assert_eq!(TextStyle::Prose.key(), None);
        let keys: Vec<_> = TextStyle::ALL[1..]
            .iter()
            .map(|style| (style.role(), style.key()))
            .collect();
        assert_eq!(
            keys,
            [
                (Role::Status, Some("muted")),
                (Role::Status, Some("danger")),
                (Role::Status, Some("success"))
            ]
        );
    }
}
