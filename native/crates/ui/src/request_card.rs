//! The card of a request the agent waits on: a permission or a question
//! (F-110: TRP-29, TRP-30, TRP-31, TRP-32; 04-gaps 2).
//!
//! # Anatomy (TRP-30)
//!
//! A raised card with a hairline edge and the panel radius, 12 px inside at
//! the top and the start, 14 at the end and the bottom. A 20 px column holds
//! the kind's 16 px glyph: a shield in the waiting hue for a permission, a
//! question bubble in the secondary ink for a question. The body follows,
//! its parts 10 apart: the title (13.5/20, semibold, or a question's text at
//! 15/21 when it leads the card, D-056), the detail (12.5/17, secondary),
//! what the caller puts in it (a command box, options, fields, buttons),
//! then the status line.
//!
//! # Status (TRP-30, better than the original 49)
//!
//! One 12.5/17 line under the body says how the answer stands: "Sending
//! ..." in the secondary ink while it travels, the refusal in the danger
//! hue with the caller's Retry beside it, nothing otherwise. The failure
//! stays on its card, never in the chat's general error line.
//!
//! # The command box (TRP-31, D-029)
//!
//! The whole command, in the mono face at 12.5/17 on the text's ink at 7%,
//! radius 8, 8 by 10 inside, selectable, breaking anywhere. Past
//! [`request::CODE_MAX_HEIGHT`] it scrolls instead of growing, and nothing
//! is ever cut: a command is never approved unread.
//!
//! # Coming and going (TRP-29, better than the original 49)
//!
//! [`arrival`] draws a card that comes and goes. One that arrives while its
//! chat is shown fades in as it rises 6 px over 180 ms, as a transcript row
//! does ([`Appearance::row`]): it takes its room at once, so it can be
//! answered from its first frame. One that leaves fades out while its
//! height rides the layout spring down to nothing ([`crate::motion::reveal`]),
//! so the composer below glides into its place instead of jumping. A card
//! that leaves is drawn inert (`crate::automation::inert`): shown while it
//! goes, but no longer listed or answerable. A card already there when its
//! chat opens paints settled. Under reduced motion it does not rise, its
//! height lands at once, and the fades keep their timing.
//!
//! # Automation
//!
//! The card is a card node named by its title, described by the caller
//! (such as the command it asks for); the status line a status node,
//! `<id>.status`, whose value is the state (`sending`, `failed`); the
//! command box a text node, `<id>.command`, holding the whole command.

use crate::automation::{Automation as _, Node, Role};
use crate::fonts;
use crate::icon::{Glyph, IconName};
use crate::interaction::child_id;
use crate::motion::presence::PresenceState;
use crate::motion::{self, Appearance};
use crate::theme::{ActiveTheme as _, Colors, Status};
use crate::tokens::{radius, request};
use gpui_kit::base::SelectableText;
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{
    AnyElement, App, ElementId, FontWeight, InteractiveElement as _, IntoElement, KeyDownEvent,
    ParentElement as _, RenderOnce, SharedString, StatefulInteractiveElement as _, Styled as _,
    Window, div,
};
use std::rc::Rc;

/// What the agent asks for.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum RequestKind {
    Permission,
    Question,
}

impl RequestKind {
    /// Its glyph (TRP-31: `ShieldAlert`; TRP-32: `MessageCircleQuestion`).
    pub fn glyph(self) -> IconName {
        match self {
            Self::Permission => IconName::ShieldAlert,
            Self::Question => IconName::MessageCircleQuestionMark,
        }
    }

    /// Its glyph's ink: the waiting hue the sidebar gives "Needs approval"
    /// for a permission (TRP-31's orange), the secondary ink for a
    /// question (TRP-32's `color11`).
    pub fn ink(self, colors: &Colors) -> gpui_kit::Hsla {
        match self {
            Self::Permission => colors.waiting,
            Self::Question => colors.text_secondary,
        }
    }
}

/// How the answer to a request stands, as its status line says it.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub enum CardStatus {
    #[default]
    None,
    /// On its way: "Sending ...".
    Sending(SharedString),
    /// The server took it; the card waits for the request to leave.
    Sent(SharedString),
    /// Refused, with the reason.
    Failed(SharedString),
}

impl CardStatus {
    /// The state's key, the status node's value.
    pub fn key(&self) -> Option<&'static str> {
        match self {
            Self::None => None,
            Self::Sending(_) => Some("sending"),
            Self::Sent(_) => Some("sent"),
            Self::Failed(_) => Some("failed"),
        }
    }

    fn text(&self) -> Option<&SharedString> {
        match self {
            Self::None => None,
            Self::Sending(text) | Self::Sent(text) | Self::Failed(text) => Some(text),
        }
    }
}

type KeyHandler = Rc<dyn Fn(&KeyDownEvent, &mut Window, &mut App)>;

/// The card of one request. See the module documentation.
#[derive(IntoElement)]
pub struct RequestCard {
    id: SharedString,
    kind: RequestKind,
    title: SharedString,
    leads: bool,
    detail: Option<SharedString>,
    description: Option<SharedString>,
    body: Vec<AnyElement>,
    status: CardStatus,
    retry: Option<AnyElement>,
    on_key: Option<KeyHandler>,
}

impl RequestCard {
    pub fn new(
        id: impl Into<SharedString>,
        kind: RequestKind,
        title: impl Into<SharedString>,
    ) -> Self {
        Self {
            id: id.into(),
            kind,
            title: title.into(),
            leads: false,
            detail: None,
            description: None,
            body: Vec::new(),
            status: CardStatus::None,
            retry: None,
            on_key: None,
        }
    }

    /// The title is the question itself, drawn at the question's size.
    pub fn leading_question(mut self) -> Self {
        self.leads = true;
        self
    }

    pub fn detail(mut self, detail: Option<impl Into<SharedString>>) -> Self {
        self.detail = detail
            .map(Into::into)
            .filter(|detail| !detail.trim().is_empty());
        self
    }

    /// The card node's description.
    pub fn description(mut self, description: impl Into<SharedString>) -> Self {
        self.description = Some(description.into());
        self
    }

    pub fn child(mut self, element: impl IntoElement) -> Self {
        self.body.push(element.into_any_element());
        self
    }

    pub fn status(mut self, status: CardStatus) -> Self {
        self.status = status;
        self
    }

    /// The control beside a failure, such as Retry.
    pub fn retry(mut self, retry: Option<impl IntoElement>) -> Self {
        self.retry = retry.map(IntoElement::into_any_element);
        self
    }

    /// Keys pressed while the keyboard is in the card, such as the number
    /// that picks an option.
    pub fn on_key(
        mut self,
        handler: impl Fn(&KeyDownEvent, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_key = Some(Rc::new(handler));
        self
    }
}

impl RenderOnce for RequestCard {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let colors = cx.theme().colors;
        let (title_size, title_line) = if self.leads {
            request::QUESTION
        } else {
            request::TITLE
        };
        let (detail_size, detail_line) = request::DETAIL;
        let title = div()
            .text_size(title_size)
            .line_height(title_line)
            .font_weight(FontWeight::SEMIBOLD)
            .text_color(colors.text)
            .child(SelectableText::new(
                child_id(&ElementId::Name(self.id.clone()), "title"),
                self.title.clone(),
            ));
        let detail = self.detail.clone().map(|detail| {
            div()
                .text_size(detail_size)
                .line_height(detail_line)
                .text_color(colors.text_secondary)
                .child(detail)
        });
        let status = self.status.text().cloned().map(|text| {
            let ink = match self.status {
                CardStatus::Failed(_) => colors.hue(Status::Danger).strong,
                _ => colors.text_secondary,
            };
            let mut node = Node::new(format!("{}.status", self.id), Role::Status, text.clone());
            node.value = self.status.key().map(SharedString::from);
            div()
                .flex()
                .items_center()
                .gap(request::BUTTON_GAP)
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .text_size(detail_size)
                        .line_height(detail_line)
                        .text_color(ink)
                        .child(text)
                        .automation(node),
                )
                .children(self.retry)
        });
        let mut node = Node::new(self.id.clone(), Role::Card, self.title.clone());
        node.description = self.description.or(self.detail);
        let on_key = self.on_key;
        div()
            .id(ElementId::Name(self.id.clone()))
            .w_full()
            .flex()
            .items_start()
            .gap(request::GAP)
            .pt(request::PADDING_START)
            .pl(request::PADDING_START)
            .pr(request::PADDING_END)
            .pb(request::PADDING_END)
            .rounded(radius::OVERLAY)
            .bg(colors.raised)
            .border_1()
            .border_color(colors.hairline())
            .when_some(on_key, |card, on_key| {
                card.on_key_down(move |event, window, cx| on_key(event, window, cx))
            })
            .child(
                div()
                    .size(request::GLYPH_COLUMN)
                    .flex_none()
                    .flex()
                    .items_center()
                    .justify_center()
                    .child(Glyph::CONTROL.icon(self.kind.glyph(), self.kind.ink(&colors))),
            )
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .flex()
                    .flex_col()
                    .gap(request::GAP)
                    .child(title)
                    .children(detail)
                    .children(self.body)
                    .children(status),
            )
            .automation(node)
    }
}

/// The whole command a permission asks for, in a box that scrolls past
/// [`request::CODE_MAX_HEIGHT`] (TRP-31, D-029).
#[derive(IntoElement)]
pub struct CommandBox {
    id: SharedString,
    text: SharedString,
}

impl CommandBox {
    pub fn new(id: impl Into<SharedString>, text: impl Into<SharedString>) -> Self {
        Self {
            id: id.into(),
            text: text.into(),
        }
    }
}

impl RenderOnce for CommandBox {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let colors = cx.theme().colors;
        let (size, line) = request::DETAIL;
        let element = ElementId::Name(self.id.clone());
        div()
            .id(element.clone())
            .w_full()
            .max_h(request::CODE_MAX_HEIGHT)
            .overflow_y_scroll()
            .py(request::CODE_PADDING_Y)
            .px(request::CODE_PADDING_X)
            .rounded(request::CODE_RADIUS)
            .bg(colors.wash(request::CODE_FILL))
            .font_family(fonts::MONO)
            .font_features(fonts::as_written())
            .text_size(size)
            .line_height(line)
            .text_color(colors.text)
            .child(SelectableText::new(
                child_id(&element, "text"),
                self.text.clone(),
            ))
            .automation(Node::new(self.id, Role::Text, self.text))
    }
}

/// A short line of the card in the secondary ink, such as the patterns
/// "Always allow" would save.
#[derive(IntoElement)]
pub struct CardNote {
    id: SharedString,
    text: SharedString,
}

impl CardNote {
    pub fn new(id: impl Into<SharedString>, text: impl Into<SharedString>) -> Self {
        Self {
            id: id.into(),
            text: text.into(),
        }
    }
}

impl RenderOnce for CardNote {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let (size, line) = request::DETAIL;
        div()
            .text_size(size)
            .line_height(line)
            .text_color(cx.theme().colors.text_secondary)
            .child(self.text.clone())
            .automation(Node::new(self.id, Role::Text, self.text))
    }
}

/// A card that comes and goes (see the module documentation). `present`:
/// the request still waits; `enters`: it arrived while its chat was shown,
/// so it fades in rather than painting settled. `content` builds the card,
/// only while it is drawn; a card that leaves is drawn inert. `None` once a
/// card that left is gone: its owner may forget it then.
pub fn arrival(
    id: impl Into<ElementId>,
    present: bool,
    enters: bool,
    window: &mut Window,
    cx: &mut App,
    content: impl FnOnce(&mut Window, &mut App) -> AnyElement,
) -> Option<AnyElement> {
    let id = id.into();
    let now = cx.background_executor().now();
    let reduced = motion::reduced(cx);
    let state = window.use_keyed_state(child_id(&id, "arrival"), cx, |_, _| {
        if enters {
            PresenceState::absent(now)
        } else {
            PresenceState::present(now)
        }
    });
    let frame = state.update(cx, |fade, _| {
        fade.update(present, &Appearance::row(), reduced, now)
    });
    if frame.is_moving() {
        window.request_animation_frame();
    }
    let body = motion::reveal(
        child_id(&id, "height"),
        present,
        window,
        cx,
        move |window, cx| {
            let card = content(window, cx);
            if present {
                card
            } else {
                crate::automation::inert(card).into_any_element()
            }
        },
    )?;
    Some(
        div()
            .w_full()
            .flex_none()
            .relative()
            .top(frame.offset.y)
            .opacity(frame.opacity)
            .child(body)
            .into_any_element(),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_kind_has_its_glyph_and_ink() {
        for colors in [Colors::dark(), Colors::light()] {
            assert_eq!(RequestKind::Permission.ink(&colors), colors.waiting);
            assert_eq!(RequestKind::Question.ink(&colors), colors.text_secondary);
        }
        assert_eq!(RequestKind::Permission.glyph(), IconName::ShieldAlert);
        assert_eq!(
            RequestKind::Question.glyph(),
            IconName::MessageCircleQuestionMark
        );
    }

    #[test]
    fn a_status_names_its_state() {
        assert_eq!(CardStatus::None.key(), None);
        assert_eq!(CardStatus::Sending("s".into()).key(), Some("sending"));
        assert_eq!(CardStatus::Sent("s".into()).key(), Some("sent"));
        assert_eq!(CardStatus::Failed("f".into()).key(), Some("failed"));
    }
}
