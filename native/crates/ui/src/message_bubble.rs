//! A message in the transcript (F-094, F-098: TRC-14, TRC-15, TRC-17,
//! TRP-07): the person's own, or text injected on their behalf.
//!
//! # Anatomy
//!
//! - The person's message ([`Side::Own`]) stands at the end of the column
//!   on the stage's bubble fill; text injected on their behalf
//!   ([`Side::Injected`]) stands at its start, outlined by a hairline with
//!   no fill, under a line naming its source in the small size and the
//!   tertiary ink, [`SOURCE_GAP`] above it (TRC-15).
//! - The plate: at most [`BUBBLE_MAX_WIDTH`] of the row, 12 by 8 of
//!   padding, radius 12 (our tokens, as the transcript always drew it).
//! - Inside, a quoted reply first, when there is one: one line ending in an
//!   ellipsis, [`QUOTE_INSET`] in from a [`QUOTE_RULE`] rule in the tertiary
//!   ink, at [`QUOTE_OPACITY`], [`QUOTE_GAP`] above the text (TRP-07).
//! - Then a row: the caller's text (a selectable view), and, for a long
//!   message, the disclosure mark in a [`BUBBLE_CHEVRON_BOX`] box,
//!   [`BUBBLE_CHEVRON_GAP`] after it, pointing right while collapsed and
//!   down while open (TRC-17; the one disclosure drawing, D-063).
//!
//! # States
//!
//! | State | Look |
//! | --- | --- |
//! | Rest | as above; no hover style (TRC-14) |
//! | Collapsed, expanded | the mark turned, the caller's text cut or whole |
//! | Focus visible | the focus ring, for keyboard focus of a long message |
//!
//! Pressed, selected, disabled, busy, loading, empty and error do not
//! apply: a sent message is read, its text selected inside it.
//!
//! # Keyboard and pointer
//!
//! A long message is a button for its collapse: a click anywhere on it
//! toggles, unless some text is selected, so selecting never folds it
//! (TRC-17). Tab reaches it; Enter and Space toggle, Right opens and Left
//! collapses. A short message takes no input of its own: its text is
//! selected as any text. A right click asks the owner for its menu, under
//! the pointer ([`MessageBubble::on_secondary_click`]).
//!
//! # Automation
//!
//! A message node with the caller's id, named by the whole text, described
//! by who wrote it, expanded or not when it is long, with its command, and
//! the focused and focus-visible states. The quote is the text node
//! `<id>.quote`, the source line `<id>.source`.

use crate::automation::{Automation as _, Node, Role};
use crate::disclosure::{DisclosureMark, ToggleHandler, arrow};
use crate::focus;
use crate::metrics::{
    BUBBLE_CHEVRON_BOX, BUBBLE_CHEVRON_GAP, BUBBLE_MAX_WIDTH, QUOTE_GAP, QUOTE_INSET,
    QUOTE_OPACITY, QUOTE_RULE, SOURCE_GAP,
};
use crate::theme::ActiveTheme as _;
use crate::tokens::{radius, space, stroke, text};
use gpui_kit::base::TextSelection;
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{
    AnyElement, App, ClickEvent, ElementId, InteractiveElement as _, IntoElement, KeyDownEvent,
    MouseButton, MouseDownEvent, ParentElement as _, Pixels, Point, RenderOnce, SharedString,
    StatefulInteractiveElement as _, Styled as _, Window, div, relative,
};
use std::rc::Rc;

/// Who the message stands for.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Side {
    /// The person's own message, at the column's end.
    Own,
    /// Text injected on the person's behalf, at the column's start, under
    /// the name of what injected it.
    Injected { source: SharedString },
}

/// A message bubble. See the module documentation.
#[derive(IntoElement)]
pub struct MessageBubble {
    id: SharedString,
    label: SharedString,
    description: Option<SharedString>,
    side: Side,
    quote: Option<SharedString>,
    content: AnyElement,
    /// `Some(expanded)` for a long message.
    collapse: Option<bool>,
    command: Option<SharedString>,
    on_toggle: Option<ToggleHandler>,
    on_secondary: Option<SecondaryHandler>,
}

/// Called with the pointer's place on a right click, for the owner's menu.
pub type SecondaryHandler = Rc<dyn Fn(Point<Pixels>, &mut Window, &mut App)>;

impl MessageBubble {
    /// `id` is the automation id; `label` the whole text, which names it;
    /// `content` draws the text.
    pub fn new(
        id: impl Into<SharedString>,
        label: impl Into<SharedString>,
        content: impl IntoElement,
    ) -> Self {
        Self {
            id: id.into(),
            label: label.into(),
            description: None,
            side: Side::Own,
            quote: None,
            content: content.into_any_element(),
            collapse: None,
            command: None,
            on_toggle: None,
            on_secondary: None,
        }
    }

    /// Who wrote it, such as "You".
    pub fn description(mut self, description: impl Into<SharedString>) -> Self {
        self.description = Some(description.into());
        self
    }

    pub fn side(mut self, side: Side) -> Self {
        self.side = side;
        self
    }

    /// A quoted reply, shown as one line over the text.
    pub fn quote(mut self, quote: Option<SharedString>) -> Self {
        self.quote = quote;
        self
    }

    /// A long message: whether it shows whole. The caller keeps the state
    /// and changes it from [`Self::on_toggle`].
    pub fn collapsible(mut self, expanded: bool) -> Self {
        self.collapse = Some(expanded);
        self
    }

    /// The id of the command a long message's toggle runs.
    pub fn command(mut self, command: impl Into<SharedString>) -> Self {
        self.command = Some(command.into());
        self
    }

    /// Called on a right click with the pointer's place, to open the
    /// owner's context menu there (TRP-08).
    pub fn on_secondary_click(
        mut self,
        handler: impl Fn(Point<Pixels>, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_secondary = Some(Rc::new(handler));
        self
    }

    /// Called with the expanded state the person asks for.
    pub fn on_toggle(mut self, handler: impl Fn(bool, &mut Window, &mut App) + 'static) -> Self {
        self.on_toggle = Some(Rc::new(handler));
        self
    }
}

impl RenderOnce for MessageBubble {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let colors = cx.theme().colors;
        let id = ElementId::Name(self.id.clone());
        let own = self.side == Side::Own;

        let mut node = Node::new(self.id.clone(), Role::Message, self.label.clone());
        node.description = self.description.clone();
        node.command = self.command.clone();

        let quote = self.quote.map(|quote| {
            div()
                .mb(QUOTE_GAP)
                .pl(QUOTE_INSET)
                .border_l(QUOTE_RULE)
                .border_color(colors.text_tertiary)
                .opacity(QUOTE_OPACITY)
                .truncate()
                .child(quote.clone())
                .automation(Node::new(format!("{}.quote", self.id), Role::Text, quote))
        });
        let mark = self.collapse.map(|expanded| {
            div()
                .flex_none()
                .size(BUBBLE_CHEVRON_BOX)
                .flex()
                .items_center()
                .justify_center()
                .child(DisclosureMark::new("mark", expanded))
        });
        let body = div()
            .flex()
            .items_center()
            .gap(BUBBLE_CHEVRON_GAP)
            .child(div().flex_1().min_w_0().child(self.content))
            .children(mark);

        let secondary = self.on_secondary.map(|open| {
            move |event: &MouseDownEvent, window: &mut Window, cx: &mut App| {
                open(event.position, window, cx)
            }
        });
        if let Some(expanded) = self.collapse {
            node = node.expanded(expanded);
        }
        // A long message is a button for its collapse.
        let toggle = self.collapse.zip(self.on_toggle).map(|(expanded, toggle)| {
            let handle = focus::handle(&id, window, cx);
            let ring_visible = focus::is_visible(&handle, window);
            node = node
                .clone()
                .focusable(&handle)
                .focused(handle.is_focused(window))
                .focus_visible(ring_visible);
            let ring = focus::ring(&id, ring_visible, radius::OVERLAY, window, cx);
            let keys = {
                let toggle = toggle.clone();
                let handle = handle.clone();
                move |event: &KeyDownEvent, window: &mut Window, cx: &mut App| {
                    if !handle.is_focused(window) {
                        return;
                    }
                    // Enter and Space click it, as any focused control.
                    if let Some(open) = arrow(&event.keystroke.key, expanded) {
                        cx.stop_propagation();
                        toggle(open, window, cx);
                    }
                }
            };
            let click = move |event: &ClickEvent, window: &mut Window, cx: &mut App| {
                // Selecting text inside never folds it (TRC-17).
                let keyboard = matches!(event, ClickEvent::Keyboard(_));
                if keyboard || TextSelection::selected_text(window, cx).is_empty() {
                    toggle(!expanded, window, cx);
                }
            };
            (handle.tab_stop(true), ring, keys, click)
        });

        let plate = div()
            .id(id.clone())
            .relative()
            .max_w(relative(BUBBLE_MAX_WIDTH))
            .px(space::LG)
            .py(space::MD)
            .rounded(radius::OVERLAY)
            .map(|plate| {
                if own {
                    plate.bg(colors.stage.bubble)
                } else {
                    plate
                        .border(stroke::HAIRLINE)
                        .border_color(colors.hairline())
                }
            })
            .children(quote)
            .child(body)
            .when_some(toggle, |plate, (handle, ring, keys, click)| {
                plate
                    .track_focus(&handle)
                    .on_click(click)
                    .on_key_down(keys)
                    .child(ring)
            })
            .when_some(secondary, |plate, open| {
                plate.on_mouse_down(MouseButton::Right, open)
            })
            .automation(node);

        let source = match &self.side {
            Side::Own => None,
            Side::Injected { source } => Some(
                div()
                    .mb(SOURCE_GAP)
                    .text_size(text::SMALL.0)
                    .line_height(text::SMALL.1)
                    .text_color(colors.text_tertiary)
                    .truncate()
                    .child(source.clone())
                    .automation(Node::new(
                        format!("{}.source", self.id),
                        Role::Text,
                        source.clone(),
                    )),
            ),
        };
        div()
            .flex()
            .flex_col()
            .when(own, |row| row.items_end())
            .when(!own, |row| row.items_start())
            .children(source)
            .child(plate)
    }
}
