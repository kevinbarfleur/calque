//! The slash command list inside the composer card (CMP-23, F-087): the
//! agent's commands that match what follows the `/`, above the text.
//!
//! # Anatomy
//!
//! A column in the card's strip above the text ([`crate::ComposerCard::above`]),
//! 6 in from the card at the top and the sides ([`metrics::SLASH_INSET`]),
//! at most [`metrics::SLASH_MAX_HEIGHT`] tall (four rows and a half, so the
//! half row says the list scrolls), then scrolling with no bar. A row
//! ([`SlashRow`]) is 40 high and rounded 10, its text 10 in from its edge,
//! so the `/` lines up with the message box's text: the name, `/` and the
//! command's name, 15/20 in the text colour, which never shrinks; then the
//! description, when there is one, 8 after it, in the secondary colour,
//! ending in an ellipsis.
//!
//! In place of the rows, one status line of the same height can say what
//! the list cannot show ([`SlashList::status`]): the commands still loading,
//! none matching, or a read that failed (in the danger ink).
//!
//! # States
//!
//! - Selected: the row the keys act on, on the ghost hover wash; the others
//!   are clear. It is the list's keyboard focus indicator: no ring is drawn,
//!   and the keyboard stays in the message box.
//! - Hover moves the selection ([`SlashList::follow_pointer`]), and the owner
//!   brings a row the keys selected into view
//!   ([`SlashListState::reveal`]): both better than the reference, where
//!   hovering did nothing and a selection past the fourth row could hide.
//! - Pressed: the row at 60 % ([`metrics::SLASH_PRESSED_OPACITY`]).
//!
//! The list appears, leaves and changes at once, and the card takes its
//! new height at once, as the reference's does.
//!
//! # Automation
//!
//! - The list: `list` node `<id>`, "Commands", its value the selected
//!   row's name (none while a status line shows).
//! - A row: `row` node `<id>.item.<name>`, named `/<name>`, described by
//!   the command's description, selected (and focus-visible) when it is the
//!   selected one, hovered and pressed, with the owner's command.
//! - The status line: `status` node `<id>.status`, its value `muted` or
//!   `danger`.
//!
//! # Files
//!
//! The same list offers the files `@` completes (F-088): named "Files"
//! ([`SlashList::named`]), each row showing a file's name with no sigil and
//! its folder as the description, keyed and labelled by its path
//! ([`SlashRow::keyed`], [`SlashRow::sigil`]).

use crate::automation::{Automation as _, Node, Role};
use crate::interaction::{OnHover, TrackInteraction as _, tracker};
use crate::list_text::StatusTone;
use crate::metrics::{
    SLASH_INSET, SLASH_MAX_HEIGHT, SLASH_PRESSED_OPACITY, SLASH_ROW, SLASH_ROW_GAP,
    SLASH_ROW_PADDING_X, SLASH_ROW_RADIUS, SLASH_TEXT,
};
use crate::theme::ActiveTheme as _;
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{
    AnyElement, App, Div, ElementId, Hsla, InteractiveElement as _, IntoElement,
    ParentElement as _, RenderOnce, ScrollHandle, SharedString, StatefulInteractiveElement as _,
    Styled as _, Window, div,
};
use std::rc::Rc;

/// One command of the list.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SlashRow {
    /// The command's name, without its `/`.
    pub name: SharedString,
    pub description: Option<SharedString>,
    /// What names the row in its id and its label when the name shown is
    /// not unique, such as a file's path (`@` references, F-088).
    pub key: Option<SharedString>,
    /// What comes before the name: `/` for a command, nothing for a file.
    pub sigil: &'static str,
}

impl SlashRow {
    pub fn new(name: impl Into<SharedString>, description: Option<SharedString>) -> Self {
        Self {
            name: name.into(),
            description,
            key: None,
            sigil: "/",
        }
    }

    /// A row named by `key` in its id and label, showing `name`.
    pub fn keyed(mut self, key: impl Into<SharedString>) -> Self {
        self.key = Some(key.into());
        self
    }

    /// What comes before the name shown and the label.
    pub fn sigil(mut self, sigil: &'static str) -> Self {
        self.sigil = sigil;
        self
    }

    /// What names the row in its id.
    pub fn id_key(&self) -> &SharedString {
        self.key.as_ref().unwrap_or(&self.name)
    }

    /// What the row is named: `/` and the command's name, or its key.
    pub fn label(&self) -> SharedString {
        format!("{}{}", self.sigil, self.id_key()).into()
    }

    /// What the row shows first: `/` and the command's name.
    pub fn shown(&self) -> SharedString {
        format!("{}{}", self.sigil, self.name).into()
    }
}

/// What the list keeps between frames: its scroll. The owner keeps one and
/// hands it to [`SlashList::new`] on every frame; clones share it.
#[derive(Clone, Default)]
pub struct SlashListState {
    scroll: ScrollHandle,
}

impl SlashListState {
    pub fn new() -> Self {
        Self::default()
    }

    /// Brings row `index` into view, scrolling as little as it takes, once
    /// the list is next laid out.
    pub fn reveal(&self, index: usize) {
        self.scroll.scroll_to_item(index);
    }

    /// The list's scroll, for a test that reads where it stands.
    pub fn scroll(&self) -> &ScrollHandle {
        &self.scroll
    }
}

type IndexHandler = Rc<dyn Fn(usize, &mut Window, &mut App)>;

/// The list. See the module documentation.
#[derive(IntoElement)]
pub struct SlashList {
    id: SharedString,
    /// The list's accessible name.
    name: SharedString,
    state: SlashListState,
    rows: Vec<SlashRow>,
    selected: Option<usize>,
    status: Option<(SharedString, StatusTone)>,
    command: Option<SharedString>,
    pointer: Option<IndexHandler>,
    on_pick: Option<IndexHandler>,
}

impl SlashList {
    pub fn new(id: impl Into<SharedString>, state: &SlashListState) -> Self {
        Self {
            id: id.into(),
            name: "Commands".into(),
            state: state.clone(),
            rows: Vec::new(),
            selected: None,
            status: None,
            command: None,
            pointer: None,
            on_pick: None,
        }
    }

    /// The list's accessible name, "Commands" unless it lists other things.
    pub fn named(mut self, name: impl Into<SharedString>) -> Self {
        self.name = name.into();
        self
    }

    /// The rows, in order, and the selected one.
    pub fn rows(mut self, rows: Vec<SlashRow>, selected: usize) -> Self {
        self.selected = (!rows.is_empty()).then(|| selected.min(rows.len() - 1));
        self.rows = rows;
        self
    }

    /// A line in place of the rows: the commands loading, none matching
    /// (both muted), or a failed read (danger).
    pub fn status(mut self, text: impl Into<SharedString>, tone: StatusTone) -> Self {
        self.status = Some((text.into(), tone));
        self
    }

    /// The command a row runs, from the application's command table.
    pub fn command(mut self, command: impl Into<SharedString>) -> Self {
        self.command = Some(command.into());
        self
    }

    /// The pointer came over row `index`: the selection follows it.
    pub fn follow_pointer(
        mut self,
        handler: impl Fn(usize, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.pointer = Some(Rc::new(handler));
        self
    }

    /// A click on row `index`.
    pub fn on_pick(mut self, handler: impl Fn(usize, &mut Window, &mut App) + 'static) -> Self {
        self.on_pick = Some(Rc::new(handler));
        self
    }
}

/// A run of the row's text at 15/20.
fn text(content: impl Into<SharedString>, color: Hsla) -> Div {
    let (size, line) = SLASH_TEXT;
    div()
        .text_size(size)
        .line_height(line)
        .text_color(color)
        .child(content.into())
}

impl SlashList {
    fn row(&self, index: usize, row: &SlashRow, window: &mut Window, cx: &mut App) -> AnyElement {
        let colors = cx.theme().colors;
        let row_id: SharedString = format!("{}.item.{}", self.id, row.id_key()).into();
        let element_id = ElementId::Name(row_id.clone());
        let pointer = tracker(&element_id, window, cx);
        let interaction = *pointer.read(cx);
        let selected = self.selected == Some(index);
        let mut node = Node::new(row_id, Role::Row, row.label())
            .selected(selected)
            .focus_visible(selected)
            .hovered(interaction.hovered)
            .pressed(interaction.is_pressed());
        node.description = row.description.clone();
        node.command = self.command.clone();
        let hover: Option<OnHover> = self.pointer.clone().map(|handler| {
            Rc::new(move |hovered: bool, window: &mut Window, cx: &mut App| {
                if hovered {
                    handler(index, window, cx);
                }
            }) as OnHover
        });
        let pick = self.on_pick.clone();
        div()
            .id(element_id)
            .flex_none()
            .h(SLASH_ROW)
            .flex()
            .items_center()
            .gap(SLASH_ROW_GAP)
            .px(SLASH_ROW_PADDING_X)
            .rounded(SLASH_ROW_RADIUS)
            .when(selected, |line| line.bg(colors.wash(colors.state.hover)))
            .when(interaction.is_pressed(), |line| {
                line.opacity(SLASH_PRESSED_OPACITY)
            })
            .cursor_pointer()
            .track_interaction_and(&pointer, hover)
            .when_some(pick, |line, pick| {
                line.on_click(move |_, window, cx| pick(index, window, cx))
            })
            .child(text(row.shown(), colors.text).flex_none())
            .when_some(row.description.clone(), |line, description| {
                line.child(
                    text(description, colors.text_secondary)
                        .flex_1()
                        .min_w_0()
                        .truncate(),
                )
            })
            .automation(node)
            .into_any_element()
    }

    fn status_line(&self, text_and_tone: &(SharedString, StatusTone), cx: &App) -> AnyElement {
        let colors = cx.theme().colors;
        let (words, tone) = text_and_tone;
        div()
            .flex_none()
            .h(SLASH_ROW)
            .flex()
            .items_center()
            .px(SLASH_ROW_PADDING_X)
            .child(text(words.clone(), tone.ink(&colors)).min_w_0().truncate())
            .automation(
                Node::new(format!("{}.status", self.id), Role::Status, words.clone())
                    .value(tone.key()),
            )
            .into_any_element()
    }
}

impl RenderOnce for SlashList {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let content: Vec<AnyElement> = match &self.status {
            Some(status) => vec![self.status_line(status, cx)],
            None => self
                .rows
                .iter()
                .enumerate()
                .map(|(index, row)| self.row(index, row, window, cx))
                .collect(),
        };
        let selected = self
            .selected
            .filter(|_| self.status.is_none())
            .and_then(|index| self.rows.get(index))
            .map(|row| row.id_key().clone());
        let mut node = Node::new(self.id.clone(), Role::List, self.name.clone());
        node.value = selected;
        div()
            .id(ElementId::Name(self.id.clone()))
            .relative()
            .flex()
            .flex_col()
            .pt(SLASH_INSET)
            .px(SLASH_INSET)
            .max_h(SLASH_MAX_HEIGHT)
            .overflow_y_scroll()
            .track_scroll(&self.state.scroll)
            .children(content)
            .automation(node)
    }
}
