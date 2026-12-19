//! Grouped rows: a titled card of detail rows with hairlines between them,
//! as a task's properties, people and timeline read (SH-44, COD-42, COD-44,
//! COD-46, COD-47).
//!
//! # Anatomy
//!
//! A [`RowGroup`] is a column: an optional title (the group header), then
//! the card. The card is a plate of ink, so it sits on the opaque detail
//! pane and on the translucent sidebar alike, with the card radius; its
//! first and last rows take its corners. Between two rows lies a hairline,
//! inset by the rows' padding on both sides: the reference passes divider
//! flags and draws nothing (COD-37, COD-42), ours are drawn on purpose
//! (inventory README, "Better than the original" 89). An empty group shows
//! its empty text as a muted row, such as "Nobody has picked this up".
//!
//! A [`DetailRow`] (COD-47) is, left to right: an indent, an optional mark
//! (such as a task's status mark), a text column (the label, clamped to two
//! lines by default, then an optional one-line caption), and an optional
//! trailing value. Busy, the value gives way to a loader.
//!
//! # States
//!
//! A row with an action is a control; without one it is static text with no
//! fill and no focus.
//!
//! | State | Look |
//! | --- | --- |
//! | Rest | no fill over the card |
//! | Hover, pressed | the hover and pressed washes, fading |
//! | Selected | the selected wash, quieter in a background window |
//! | Focus visible | the focus ring, for keyboard focus only |
//! | Muted | the label in the secondary ink |
//! | Expanded | the label's clamp lifted, such as a note read in full (COD-46) |
//! | Disabled | the row at the disabled opacity, inert |
//! | Busy | a loader in place of the value, while a write is pending (COD-42, COD-48) |
//!
//! # Automation
//!
//! The group is a list named by its label. A row with an action is a row
//! node (label, value, caption as description, hovered, pressed, focused,
//! focus visible, selected, expanded, disabled, busy, command); a static row
//! is a text node with its value and description.
//!
//! # Tokens
//!
//! The reference's measures, from [`tokens::row_group`](crate::tokens::row_group):
//! a 9 px card radius, rows padded 13 px on the right with their parts 10 px
//! apart, a caption on a 20 px line, and the title 7 px above the card
//! (SH-44, COD-47).

use crate::automation::{Automation as _, Node, Role};
use crate::focus;
use crate::interaction::{Fill, Interaction, TrackInteraction as _, tracker};
use crate::list_row::{selection, tabular};
use crate::loader::Loader;
use crate::motion;
use crate::theme::ActiveTheme as _;
use crate::tokens::{self, ControlSize, glyph, radius, row_group, space, stroke, text};
use gpui_kit::base::Button as Control;
use gpui_kit::base::motion::transition;
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{
    AnyElement, App, ClickEvent, Div, ElementId, FontWeight, IntoElement, ParentElement as _,
    Pixels, RenderOnce, SharedString, Styled, Window, div,
};
use std::rc::Rc;

type ClickHandler = Rc<dyn Fn(&ClickEvent, &mut Window, &mut App)>;

/// How many lines a detail row's label wraps to by default (COD-47).
pub const DEFAULT_LINES: usize = 2;

/// Where a row sits in its card, which sets the corners it rounds.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum Place {
    /// Alone, or outside a card: every corner.
    #[default]
    Only,
    First,
    Middle,
    Last,
}

impl Place {
    /// The place of row `index` among `count`.
    pub fn of(index: usize, count: usize) -> Self {
        match (index, count) {
            (_, 0 | 1) => Self::Only,
            (0, _) => Self::First,
            (index, count) if index + 1 == count => Self::Last,
            _ => Self::Middle,
        }
    }

    /// Whether the row rounds its top corners, and its bottom ones.
    pub fn rounds(self) -> (bool, bool) {
        match self {
            Self::Only => (true, true),
            Self::First => (true, false),
            Self::Middle => (false, false),
            Self::Last => (false, true),
        }
    }
}

/// A row of a grouped card (COD-47). See the module documentation.
#[derive(IntoElement)]
pub struct DetailRow {
    id: SharedString,
    label: SharedString,
    caption: Option<SharedString>,
    value: Option<SharedString>,
    mark: Option<AnyElement>,
    indent: Pixels,
    lines: usize,
    muted: bool,
    selected: bool,
    disabled: bool,
    busy: bool,
    expanded: Option<bool>,
    place: Place,
    command: Option<SharedString>,
    preview: Option<Interaction>,
    preview_focus: bool,
    preview_background: bool,
    on_click: Option<ClickHandler>,
}

impl DetailRow {
    /// `id` is the automation id, a dotted path derived from data, such as
    /// `task.people.<session>`. `label` is drawn and names the row.
    pub fn new(id: impl Into<SharedString>, label: impl Into<SharedString>) -> Self {
        Self {
            id: id.into(),
            label: label.into(),
            caption: None,
            value: None,
            mark: None,
            indent: Pixels::ZERO,
            lines: DEFAULT_LINES,
            muted: false,
            selected: false,
            disabled: false,
            busy: false,
            expanded: None,
            place: Place::Only,
            command: None,
            preview: None,
            preview_focus: false,
            preview_background: false,
            on_click: None,
        }
    }

    /// A quiet line under the label, such as "Filed it, 2h".
    pub fn caption(mut self, caption: impl Into<SharedString>) -> Self {
        self.caption = Some(caption.into());
        self
    }

    /// A short value at the row's end, such as a relative time.
    pub fn value(mut self, value: impl Into<SharedString>) -> Self {
        self.value = Some(value.into());
        self
    }

    /// A mark leading the row, such as a task's status mark.
    pub fn mark(mut self, mark: impl IntoElement) -> Self {
        self.mark = Some(mark.into_any_element());
        self
    }

    /// Space added before the content, for a row nested under another.
    pub fn indent(mut self, indent: Pixels) -> Self {
        self.indent = indent;
        self
    }

    /// How many lines the label wraps to before it ends in an ellipsis.
    pub fn lines(mut self, lines: usize) -> Self {
        self.lines = lines.max(1);
        self
    }

    /// Draws the label in the secondary ink: a placeholder or an empty seat.
    pub fn muted(mut self, muted: bool) -> Self {
        self.muted = muted;
        self
    }

    pub fn selected(mut self, selected: bool) -> Self {
        self.selected = selected;
        self
    }

    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    /// Reports a pending write: a loader takes the value's place.
    pub fn busy(mut self, busy: bool) -> Self {
        self.busy = busy;
        self
    }

    /// Makes the row unfold its label: clamped while folded, whole when
    /// `expanded`, with the expanded state (COD-46).
    pub fn expanded(mut self, expanded: bool) -> Self {
        self.expanded = Some(expanded);
        self
    }

    /// The id of the command the row runs, from the application's command table.
    pub fn command(mut self, command: impl Into<SharedString>) -> Self {
        self.command = Some(command.into());
        self
    }

    /// Makes the row a control that runs `handler`.
    pub fn on_click(
        mut self,
        handler: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_click = Some(Rc::new(handler));
        self
    }

    /// Where the row sits in its card. A [`RowGroup`] sets it.
    pub fn place(mut self, place: Place) -> Self {
        self.place = place;
        self
    }

    /// Draws the row as a control in a pointer state, for the gallery.
    pub fn preview(mut self, interaction: Interaction) -> Self {
        self.preview = Some(interaction);
        self
    }

    /// Draws the row as a control with keyboard focus, for the gallery.
    pub fn preview_focus(mut self) -> Self {
        self.preview_focus = true;
        self
    }

    /// Draws the row as in a window in the background, for the gallery.
    pub fn preview_background(mut self) -> Self {
        self.preview_background = true;
        self
    }

    /// Whether the row's label is clamped, and to how many lines.
    pub fn clamp(&self) -> Option<usize> {
        (self.expanded != Some(true)).then_some(self.lines)
    }
}

/// The parts every detail row draws, interactive or not.
fn content(row: &mut DetailRow, cx: &App) -> Vec<AnyElement> {
    let colors = cx.theme().colors;
    let (label_size, label_line) = text::LEAD;
    let (small, small_line) = text::BODY;
    let clamp = row.clamp();
    let label = div()
        .text_size(label_size)
        .line_height(label_line)
        .text_color(if row.muted {
            colors.text_secondary
        } else {
            colors.text
        })
        .map(|label| match clamp {
            Some(lines) => label.overflow_hidden().text_ellipsis().line_clamp(lines),
            None => label,
        })
        .child(row.label.clone());
    let column = div()
        .flex_1()
        .min_w_0()
        .flex()
        .flex_col()
        .child(label)
        .when_some(row.caption.clone(), |column, caption| {
            column.child(
                div()
                    .text_size(small)
                    .line_height(row_group::CAPTION_LINE)
                    .text_color(colors.text_secondary)
                    .truncate()
                    .child(caption),
            )
        });
    let trailing: Option<AnyElement> = if row.busy {
        Some(
            Loader::new(format!("{}.loader", row.id))
                .size(glyph::MD)
                .into_any_element(),
        )
    } else {
        row.value.clone().map(|value| {
            div()
                .flex_none()
                .text_size(small)
                .line_height(small_line)
                .font_features(tabular())
                .text_color(colors.text_secondary)
                .child(value)
                .into_any_element()
        })
    };
    let mut parts = Vec::with_capacity(3);
    if let Some(mark) = row.mark.take() {
        parts.push(div().flex_none().child(mark).into_any_element());
    }
    parts.push(column.into_any_element());
    if let Some(trailing) = trailing {
        parts.push(trailing);
    }
    parts
}

/// The frame both kinds of row share: padding, gap and the place's corners.
fn frame<E: Styled + IntoElement>(element: E, indent: Pixels, place: Place) -> E {
    let (top, bottom) = place.rounds();
    element
        .flex()
        .items_center()
        .justify_start()
        .gap(row_group::ROW_GAP)
        .pl(space::LG + indent)
        .pr(row_group::ROW_RIGHT)
        // 10 px above and below (COD-47), a medium control's padding.
        .py(ControlSize::Medium.padding())
        .when(top, |element| element.rounded_t(row_group::RADIUS))
        .when(bottom, |element| element.rounded_b(row_group::RADIUS))
}

impl RenderOnce for DetailRow {
    fn render(mut self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let parts = content(&mut self, cx);
        let expanded = self.expanded.unwrap_or(false);
        // A row with an action is a control; a preview draws one for the gallery.
        let handler = self.on_click.take();
        if handler.is_none() && self.preview.is_none() && !self.preview_focus {
            let mut node = Node::new(self.id, Role::Text, self.label)
                .expanded(expanded)
                .busy(self.busy);
            node.value = self.value;
            node.description = self.caption;
            return frame(div().w_full(), self.indent, self.place)
                .children(parts)
                .automation(node)
                .into_any_element();
        }

        let colors = cx.theme().colors;
        let id = ElementId::Name(self.id.clone());
        let state = tracker(&id, window, cx);
        let interaction = self.preview.unwrap_or(*state.read(cx));
        let enabled = !self.disabled;
        let window_active = window.is_window_active() && !self.preview_background;
        let fill = if self.selected {
            Fill::fixed(selection(&colors, window_active))
        } else {
            Fill::ghost(cx)
        };
        let alpha = fill.sample(&id, interaction, enabled, window, cx);
        let opacity = transition(
            (id.clone(), "opacity"),
            if enabled {
                1.
            } else {
                tokens::DISABLED_OPACITY
            },
            motion::state_color(),
            window,
            cx,
        );
        let focus_handle = focus::handle(&id, window, cx);
        let ring_visible = self.preview_focus || focus::is_visible(&focus_handle, window);
        let ring = focus::ring(&id, ring_visible, radius::CONTROL, window, cx);
        let mut node = Node::new(self.id, Role::Row, self.label.clone())
            .hovered(enabled && interaction.hovered)
            .pressed(enabled && interaction.is_pressed())
            .focused(self.preview_focus || focus_handle.is_focused(window))
            .focus_visible(ring_visible)
            .focusable(&focus_handle)
            .selected(self.selected)
            .expanded(expanded)
            .disabled(self.disabled)
            .busy(self.busy);
        node.value = self.value;
        node.description = self.caption;
        node.command = self.command;

        frame(Control::new(id), self.indent, self.place)
            .relative()
            .w_full()
            .flex_none()
            .bg(colors.wash(alpha))
            .opacity(opacity)
            .accessibility_label(self.label)
            .selected(self.selected)
            .disabled(self.disabled)
            .track_focus(&focus_handle)
            .when(enabled, |control| {
                control.cursor_pointer().track_interaction(&state)
            })
            .when_some(handler, |control, handler| {
                control.on_click(move |event, window, cx| handler(event, window, cx))
            })
            .children(parts)
            .child(ring)
            .automation(node)
            .into_any_element()
    }
}

/// A titled card of detail rows. See the module documentation.
#[derive(IntoElement)]
pub struct RowGroup {
    id: SharedString,
    label: SharedString,
    title: Option<SharedString>,
    rows: Vec<DetailRow>,
    empty: Option<SharedString>,
}

impl RowGroup {
    /// `id` is the automation id, such as `task.people`; `label` names the
    /// group to automation, and is drawn when [`Self::title`] is not given.
    pub fn new(id: impl Into<SharedString>, label: impl Into<SharedString>) -> Self {
        Self {
            id: id.into(),
            label: label.into(),
            title: None,
            rows: Vec::new(),
            empty: None,
        }
    }

    /// Draws the label as the group's header, such as "People".
    pub fn titled(mut self) -> Self {
        self.title = Some(self.label.clone());
        self
    }

    /// A header other than the label.
    pub fn title(mut self, title: impl Into<SharedString>) -> Self {
        self.title = Some(title.into());
        self
    }

    pub fn row(mut self, row: DetailRow) -> Self {
        self.rows.push(row);
        self
    }

    pub fn rows(mut self, rows: impl IntoIterator<Item = DetailRow>) -> Self {
        self.rows.extend(rows);
        self
    }

    /// What the card says when it has no row.
    pub fn empty(mut self, text: impl Into<SharedString>) -> Self {
        self.empty = Some(text.into());
        self
    }
}

/// The hairline between two rows of a card, inset by the rows' padding.
fn divider(cx: &App) -> Div {
    div()
        .flex_none()
        .h(stroke::HAIRLINE)
        .ml(space::LG)
        .mr(row_group::ROW_RIGHT)
        .bg(cx.theme().colors.hairline())
}

impl RenderOnce for RowGroup {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let colors = cx.theme().colors;
        let (size, line) = text::BODY;
        let mut rows = self.rows;
        if rows.is_empty()
            && let Some(empty) = self.empty
        {
            rows.push(DetailRow::new(format!("{}.empty", self.id), empty).muted(true));
        }
        let count = rows.len();
        let mut card = div()
            .flex()
            .flex_col()
            .rounded(row_group::RADIUS)
            .bg(colors.wash(colors.state.plate));
        for (index, row) in rows.into_iter().enumerate() {
            if index > 0 {
                card = card.child(divider(cx));
            }
            card = card.child(row.place(Place::of(index, count)));
        }
        div()
            .flex()
            .flex_col()
            .gap(row_group::TITLE_GAP)
            .when_some(self.title, |group, title| {
                group.child(
                    div()
                        .text_size(size)
                        .line_height(line)
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(colors.text_secondary)
                        .child(title),
                )
            })
            .child(card)
            .automation(Node::new(self.id, Role::List, self.label))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rows_know_their_place_in_the_card() {
        assert_eq!(Place::of(0, 1), Place::Only);
        assert_eq!(Place::of(0, 0), Place::Only);
        assert_eq!(Place::of(0, 3), Place::First);
        assert_eq!(Place::of(1, 3), Place::Middle);
        assert_eq!(Place::of(2, 3), Place::Last);
        assert_eq!(Place::of(1, 2), Place::Last);
    }

    #[test]
    fn only_the_ends_round_their_outer_corners() {
        assert_eq!(Place::Only.rounds(), (true, true));
        assert_eq!(Place::First.rounds(), (true, false));
        assert_eq!(Place::Middle.rounds(), (false, false));
        assert_eq!(Place::Last.rounds(), (false, true));
    }

    #[test]
    fn a_label_is_clamped_until_expanded() {
        let row = DetailRow::new("note", "A long note");
        assert_eq!(row.clamp(), Some(DEFAULT_LINES));
        assert_eq!(DetailRow::new("note", "N").lines(4).clamp(), Some(4));
        assert_eq!(
            DetailRow::new("note", "N").lines(4).expanded(false).clamp(),
            Some(4)
        );
        assert_eq!(DetailRow::new("note", "N").expanded(true).clamp(), None);
        assert_eq!(DetailRow::new("note", "N").lines(0).clamp(), Some(1));
    }
}
