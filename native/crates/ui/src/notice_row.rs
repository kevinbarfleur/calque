//! A session's event in the transcript (F-098: TRC-30, TRC-34), such as
//! "Context compacted" or "Ran cargo test", with its clock time.
//!
//! # Anatomy
//!
//! - A notice with a detail opens like a tool group: its header is an
//!   [`ActivityHeader`] with the disclosure mark in the lead, its label,
//!   then its clock time in the tertiary ink. Open, the detail stands in
//!   the [`ActivityDetails`] column under it: the small size in the
//!   secondary ink, its line breaks kept, 4 px above and under.
//! - A notice without one is read: the same row, 28 px at least, with a
//!   bell in the lead, or a square for something stopped ([`NoticeGlyph`]),
//!   in the tertiary ink, then its label in the secondary ink and its time.
//!
//! # States
//!
//! The header's are the activity header's: rest, hover and pressed
//! washes, focus visible, expanded. A cut detail (TRC-34) shows a pointer
//! and toggles between cut and whole on a click; it reports expanded once
//! whole. A read notice has no state: it is never acted on.
//!
//! # Keyboard and pointer
//!
//! As the activity header: Tab reaches it, a click, Enter and Space open
//! or close it, Right opens and Left closes. A right click on the detail
//! asks the owner for its menu, under the pointer (TRP-08).
//!
//! # Automation
//!
//! The header is a button with the caller's id, named by the label and
//! described by the time; a read notice is a notice node so named and
//! described. The detail is the text node `<id>.detail`, named by what it
//! shows, with its command while it can be cut or shown whole.

use crate::activity_row::{ActivityDetails, ActivityHeader};
use crate::automation::{Automation as _, Node, Role};
use crate::disclosure::ToggleHandler;
use crate::icon::{Glyph, IconName};
use crate::metrics::{ACTIVITY_LEAD, ACTIVITY_ROW, READING_TEXT};
use crate::theme::ActiveTheme as _;
use crate::tokens::{glyph, space, text};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{
    App, ClickEvent, InteractiveElement as _, IntoElement, MouseButton, MouseDownEvent,
    ParentElement as _, Pixels, Point, RenderOnce, SharedString, StatefulInteractiveElement as _,
    Styled as _, Window, div,
};
use std::rc::Rc;

/// The bell (TRC-30: 11.5 px).
const BELL: Glyph = Glyph::MENU;
/// The square of something stopped (TRC-30: 10.5 px).
const SQUARE: Glyph = Glyph::MENU.at(glyph::XXS);

/// What a notice that cannot open leads with.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum NoticeGlyph {
    #[default]
    Bell,
    Stopped,
}

type Handler = Rc<dyn Fn(&mut Window, &mut App)>;
type Secondary = Rc<dyn Fn(Point<Pixels>, &mut Window, &mut App)>;

/// What an open notice shows under its header.
pub struct NoticeDetail {
    /// The text as it shows now: cut, or whole.
    pub text: SharedString,
    /// Whether it can be cut: a click shows the rest or cuts it again.
    pub clamps: bool,
    /// Whether it shows whole.
    pub whole: bool,
}

/// A notice row. See the module documentation.
#[derive(IntoElement)]
pub struct NoticeRow {
    id: SharedString,
    label: SharedString,
    time: Option<SharedString>,
    glyph: NoticeGlyph,
    detail: Option<NoticeDetail>,
    expanded: bool,
    command: Option<SharedString>,
    detail_command: Option<SharedString>,
    on_toggle: Option<ToggleHandler>,
    on_detail: Option<Handler>,
    on_secondary: Option<Secondary>,
}

impl NoticeRow {
    /// `id` is the automation id; `label` names the event.
    pub fn new(id: impl Into<SharedString>, label: impl Into<SharedString>) -> Self {
        Self {
            id: id.into(),
            label: label.into(),
            time: None,
            glyph: NoticeGlyph::Bell,
            detail: None,
            expanded: false,
            command: None,
            detail_command: None,
            on_toggle: None,
            on_detail: None,
            on_secondary: None,
        }
    }

    /// The clock time it happened at, such as "3:42 PM".
    pub fn time(mut self, time: Option<SharedString>) -> Self {
        self.time = time;
        self
    }

    pub fn glyph(mut self, glyph: NoticeGlyph) -> Self {
        self.glyph = glyph;
        self
    }

    /// A detail makes the notice open; the caller keeps whether it is.
    pub fn detail(mut self, detail: Option<NoticeDetail>) -> Self {
        self.detail = detail;
        self
    }

    pub fn expanded(mut self, expanded: bool) -> Self {
        self.expanded = expanded;
        self
    }

    /// The command the header runs.
    pub fn command(mut self, command: impl Into<SharedString>) -> Self {
        self.command = Some(command.into());
        self
    }

    /// The command a click on a cut detail runs.
    pub fn detail_command(mut self, command: impl Into<SharedString>) -> Self {
        self.detail_command = Some(command.into());
        self
    }

    /// Called with the expanded state the person asks for.
    pub fn on_toggle(mut self, handler: impl Fn(bool, &mut Window, &mut App) + 'static) -> Self {
        self.on_toggle = Some(Rc::new(handler));
        self
    }

    /// Called when a click on a cut detail asks for the rest, or to cut it
    /// again.
    pub fn on_detail(mut self, handler: impl Fn(&mut Window, &mut App) + 'static) -> Self {
        self.on_detail = Some(Rc::new(handler));
        self
    }

    /// Called on a right click on the detail, with the pointer's place.
    pub fn on_secondary_click(
        mut self,
        handler: impl Fn(Point<Pixels>, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_secondary = Some(Rc::new(handler));
        self
    }
}

impl RenderOnce for NoticeRow {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let colors = cx.theme().colors;
        let Some(detail) = self.detail else {
            // A notice that cannot open is read.
            let (glyph, name) = match self.glyph {
                NoticeGlyph::Bell => (BELL, IconName::Bell),
                NoticeGlyph::Stopped => (SQUARE, IconName::Square),
            };
            let mut node = Node::new(self.id, Role::Notice, self.label.clone());
            node.description = self.time.clone();
            return div()
                .flex()
                .items_center()
                .min_h(ACTIVITY_ROW)
                .gap(space::SM)
                .text_size(READING_TEXT.0)
                .line_height(READING_TEXT.1)
                .child(
                    div()
                        .flex_none()
                        .size(ACTIVITY_LEAD)
                        .flex()
                        .items_center()
                        .justify_center()
                        .child(glyph.icon(name, colors.text_tertiary)),
                )
                .child(
                    div()
                        .min_w_0()
                        .truncate()
                        .text_color(colors.text_secondary)
                        .child(self.label),
                )
                .when_some(self.time, |row, time| {
                    row.child(
                        div()
                            .flex_none()
                            .text_color(colors.text_tertiary)
                            .child(time),
                    )
                })
                .automation(node)
                .into_any_element();
        };

        let mut header = ActivityHeader::new(self.id.clone(), self.label.clone())
            .summary(self.time.clone())
            .description(self.time.clone())
            .expanded(self.expanded);
        if let Some(command) = self.command {
            header = header.command(command);
        }
        if let Some(toggle) = self.on_toggle {
            header = header.on_toggle(move |open, window, cx| toggle(open, window, cx));
        }

        let detail_id = format!("{}.detail", self.id);
        let mut node = Node::new(detail_id.clone(), Role::Text, detail.text.clone());
        if detail.clamps {
            node = node.expanded(detail.whole);
            node.command = self.detail_command;
        }
        let more = self
            .on_detail
            .filter(|_| detail.clamps)
            .map(|more| move |_: &ClickEvent, window: &mut Window, cx: &mut App| more(window, cx));
        let secondary = self.on_secondary.map(|open| {
            move |event: &MouseDownEvent, window: &mut Window, cx: &mut App| {
                open(event.position, window, cx)
            }
        });
        let body = div()
            .id(detail_id)
            .py(space::XS)
            .text_size(text::SMALL.0)
            .line_height(text::SMALL.1)
            .text_color(colors.text_secondary)
            .child(detail.text)
            .when_some(more, |body, more| body.cursor_pointer().on_click(more))
            .when_some(secondary, |body, open| {
                body.on_mouse_down(MouseButton::Right, open)
            })
            .automation(node);

        div()
            .flex()
            .flex_col()
            .child(header)
            .when(self.expanded, |row| {
                row.child(ActivityDetails::new().child(body))
            })
            .into_any_element()
    }
}
