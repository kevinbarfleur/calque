//! The parts of a tool call's detail (F-095: FEE-34, TRC-25, TRC-34), drawn
//! in a dialog's body by the desktop: its meta chips and its sections.
//!
//! # Anatomy
//!
//! - [`DetailChips`]: a wrapping row of capsules [`detail::GAP`] apart,
//!   such as the tool, the status and how long the call ran. Each is
//!   [`detail::CHIP_TEXT`] at weight 600, padded [`detail::CHIP_PADDING_Y`]
//!   by [`detail::CHIP_PADDING_X`], in the secondary ink on the plate wash;
//!   a failure takes the danger hue's tint and strong ink (FEE-34).
//! - [`DetailSection`]: its label, [`detail::LABEL`] at weight 600 in the
//!   tertiary ink, then [`detail::GAP`] under it its block: the text in the
//!   mono face at [`detail::CODE`], its line breaks kept, selectable (but
//!   for a cut text, which a click opens), on the
//!   stage's code plate with radius [`detail::BLOCK_RADIUS`], padded
//!   [`detail::BLOCK_PADDING_Y`] by [`detail::BLOCK_PADDING_X`]. An error
//!   section's text is in the danger hue. A section may hold another
//!   element in place of its text, such as a diff.
//!
//! # States
//!
//! A section whose text is cut (TRC-34: the last space before 280
//! characters, with "…") shows a pointer and toggles between cut and whole
//! on a click; its text node reports expanded once whole. There is no
//! "more" label (TRC-34). Chips and other sections are read, never acted
//! on: hover, pressed, focus, selected, disabled and loading do not apply.
//!
//! # Automation
//!
//! The chips are the list `<id>`, each chip the text node `<id>.<key>`
//! named by its label, valued `danger` when it is a failure. A section is
//! the region `<id>` named by its label; its text is `<id>.text`, named by
//! what it shows, with the command it runs while it can be cut or shown
//! whole.

use crate::automation::{Automation as _, Node, Role};
use crate::fonts;
use crate::theme::{ActiveTheme as _, Status};
use crate::tokens::{detail, radius};
use gpui_kit::base::SelectableText;
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{
    AnyElement, App, ClickEvent, ElementId, FontWeight, InteractiveElement as _, IntoElement,
    ParentElement as _, RenderOnce, SharedString, StatefulInteractiveElement as _, Styled as _,
    Window, div,
};
use std::rc::Rc;

/// One meta chip: its key in the automation id, its label, and whether it
/// says a failure.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MetaChip {
    pub key: SharedString,
    pub label: SharedString,
    pub danger: bool,
}

impl MetaChip {
    pub fn new(key: impl Into<SharedString>, label: impl Into<SharedString>) -> Self {
        Self {
            key: key.into(),
            label: label.into(),
            danger: false,
        }
    }

    pub fn danger(mut self, danger: bool) -> Self {
        self.danger = danger;
        self
    }
}

/// The meta chips of a detail. See the module documentation.
#[derive(IntoElement)]
pub struct DetailChips {
    id: SharedString,
    chips: Vec<MetaChip>,
}

impl DetailChips {
    pub fn new(id: impl Into<SharedString>, chips: Vec<MetaChip>) -> Self {
        Self {
            id: id.into(),
            chips,
        }
    }
}

impl RenderOnce for DetailChips {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let colors = cx.theme().colors;
        let danger = colors.hue(Status::Danger);
        let chips = self.chips.into_iter().map(|chip| {
            let (fill, ink) = if chip.danger {
                (danger.tint, danger.strong)
            } else {
                (colors.wash(colors.state.plate), colors.text_secondary)
            };
            let mut node = Node::new(
                format!("{}.{}", self.id, chip.key),
                Role::Text,
                chip.label.clone(),
            );
            if chip.danger {
                node.value = Some("danger".into());
            }
            div()
                .flex_none()
                .px(detail::CHIP_PADDING_X)
                .py(detail::CHIP_PADDING_Y)
                .rounded(radius::PILL)
                .bg(fill)
                .text_size(detail::CHIP_TEXT.0)
                .line_height(detail::CHIP_TEXT.1)
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(ink)
                .child(chip.label)
                .automation(node)
        });
        div()
            .flex()
            .flex_wrap()
            .gap(detail::GAP)
            .children(chips)
            .automation(Node::new(self.id, Role::List, "Details"))
    }
}

type Toggle = Rc<dyn Fn(&ClickEvent, &mut Window, &mut App)>;

/// What a section holds under its label.
enum Body {
    Text(SharedString),
    Element(AnyElement),
}

/// One section of a detail. See the module documentation.
#[derive(IntoElement)]
pub struct DetailSection {
    id: SharedString,
    label: SharedString,
    body: Body,
    danger: bool,
    /// The text can be cut: whether it shows whole now.
    clamp: Option<bool>,
    command: Option<SharedString>,
    on_toggle: Option<Toggle>,
}

impl DetailSection {
    /// A section that shows `text` in its block.
    pub fn text(
        id: impl Into<SharedString>,
        label: impl Into<SharedString>,
        text: impl Into<SharedString>,
    ) -> Self {
        Self::with(id, label, Body::Text(text.into()))
    }

    /// A section that holds `element` under its label, such as a diff.
    pub fn element(
        id: impl Into<SharedString>,
        label: impl Into<SharedString>,
        element: impl IntoElement,
    ) -> Self {
        Self::with(id, label, Body::Element(element.into_any_element()))
    }

    fn with(id: impl Into<SharedString>, label: impl Into<SharedString>, body: Body) -> Self {
        Self {
            id: id.into(),
            label: label.into(),
            body,
            danger: false,
            clamp: None,
            command: None,
            on_toggle: None,
        }
    }

    /// Its text says a failure: the danger hue.
    pub fn danger(mut self, danger: bool) -> Self {
        self.danger = danger;
        self
    }

    /// Its text can be cut (TRC-34); `whole` says whether it shows whole
    /// now. A click asks [`Self::on_toggle`] for the other.
    pub fn clamped(mut self, whole: bool) -> Self {
        self.clamp = Some(whole);
        self
    }

    /// The command a click on a text that can be cut runs.
    pub fn command(mut self, command: impl Into<SharedString>) -> Self {
        self.command = Some(command.into());
        self
    }

    pub fn on_toggle(
        mut self,
        handler: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_toggle = Some(Rc::new(handler));
        self
    }
}

impl RenderOnce for DetailSection {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let colors = cx.theme().colors;
        let label = div()
            .text_size(detail::LABEL.0)
            .line_height(detail::LABEL.1)
            .font_weight(FontWeight::SEMIBOLD)
            .text_color(colors.text_tertiary)
            .child(self.label.clone());
        let body = match self.body {
            Body::Element(element) => element,
            Body::Text(text) => {
                let text_id = format!("{}.text", self.id);
                let mut node = Node::new(text_id.clone(), Role::Text, text.clone());
                let toggle = self
                    .on_toggle
                    .filter(|_| self.clamp.is_some())
                    .map(|toggle| {
                        move |event: &ClickEvent, window: &mut Window, cx: &mut App| {
                            toggle(event, window, cx)
                        }
                    });
                if let Some(whole) = self.clamp {
                    node = node.expanded(whole);
                    node.command = self.command;
                }
                let ink = if self.danger {
                    colors.danger
                } else {
                    colors.text
                };
                let block = div()
                    .id(ElementId::Name(text_id.clone().into()))
                    .min_w_0()
                    .px(detail::BLOCK_PADDING_X)
                    .py(detail::BLOCK_PADDING_Y)
                    .rounded(detail::BLOCK_RADIUS)
                    .bg(colors.stage.code_plate)
                    .font_family(fonts::MONO)
                    .font_features(fonts::as_written())
                    .text_size(detail::CODE.0)
                    .line_height(detail::CODE.1)
                    .text_color(ink)
                    // A click shows the rest or cuts it again, so the text
                    // is not selected by the pointer (TRC-34).
                    .child(match &toggle {
                        Some(_) => text.into_any_element(),
                        None => SelectableText::new(
                            ElementId::Name(format!("{text_id}.selection").into()),
                            text,
                        )
                        .into_any_element(),
                    })
                    .when_some(toggle, |el, on| el.cursor_pointer().on_click(on))
                    .automation(node);
                block.into_any_element()
            }
        };
        div()
            .flex()
            .flex_col()
            .gap(detail::GAP)
            .child(label)
            .child(body)
            .automation(Node::new(self.id, Role::Region, self.label))
    }
}
