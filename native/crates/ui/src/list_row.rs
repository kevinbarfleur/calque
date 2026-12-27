//! A row of a list: a sidebar destination, an entry of a content list, or an
//! item that folds others under it.
//!
//! # Anatomy
//!
//! One line or two, left to right (SH-43, DSH-03, COD-08):
//!
//! - an indent ([`ListRow::indent`]), added to the left padding;
//! - a disclosure chevron, for a row that folds others ([`ListRow::disclosure`]),
//!   or in the left padding for a row whose title keeps its edge
//!   ([`ListRow::disclosure_in_lead`]);
//! - a leading slot, at least a glyph wide, so titles line up whether a row
//!   leads with an icon, a status dot or a working mark ([`ListRow::leading`],
//!   [`ListRow::icon`]);
//! - the text column: the title, then an optional second line
//!   ([`ListRow::subtitle`], [`ListRow::second_line`]); the title holds one
//!   line, or as many as [`ListRow::lines`] allows;
//! - the trailing group, centred on the whole row: a short value in tabular
//!   figures, such as an age or a count ([`ListRow::trailing`],
//!   [`ListRow::count`]), then any accessory ([`ListRow::accessory`]);
//! - actions ([`ListRow::actions`]), which take the trailing group's place
//!   while the pointer is over the row or the keyboard is in it.
//!
//! The size sets the least height ([`row_height`]), the gap between the
//! parts ([`row_gap`]) and the type ([`RowType::of`]):
//!
//! | Size | Use | Height | Title | Second line and value |
//! | --- | --- | --- | --- | --- |
//! | Small | compact sidebar and menu rows | 24 | body on 17, regular | micro, tertiary |
//! | Medium | sidebar rows (SH-43) | 30 | body on 17, regular | micro, tertiary |
//! | Large | content lists, such as files and commits (COD-08) | 34, parts 7 apart | lead, medium | body, secondary |
//! | XLarge | the two-line chat row of the sidebar (ROW-02) | 38 | body on 17, regular | micro, tertiary |
//!
//! A row of two lines has 5 px above and below them (SH-43).
//!
//! # States
//!
//! | State | Look |
//! | --- | --- |
//! | Rest | no fill |
//! | Hover | the hover wash; a one-line sidebar title and the icon move from the secondary to the primary ink |
//! | Pressed | the pressed wash, at once |
//! | Selected | the selected wash in every pointer state, so a selected row does not look selectable again; the value turns secondary |
//! | Selected, window in the background | the quieter selected wash |
//! | Beside | a weaker selected wash, in the share a background window gives the selection: the item is shown beside the selected one, such as the chat of the split view's other pane (LST-20) |
//! | Focus visible | the focus ring, for keyboard focus only |
//! | Emphasized | a semibold title at full ink, such as an unread chat |
//! | Quiet | an item under a heading ([`ListRow::quiet`]): the secondary ink at rest, and medium instead of semibold when unread |
//! | Dimmed | the whole row at [`DIMMED_OPACITY`], still clickable; full again while selected (ROW-08) |
//! | Disabled | the whole row at the disabled opacity, inert and skipped by Tab |
//! | Expanded | the chevron turned down |
//! | Chevron under the pointer | the hover wash under its glyph, the pressed wash at once, as a quiet control's |
//! | Busy | no look of its own: the caller draws the work, usually a working mark in the leading slot |
//!
//! Every fill, ink and opacity change fades, where the reference swaps them
//! at once (inventory README, "Better than the original" 1). The chevron is
//! the one [`DisclosureMark`], which turns instead of swapping glyphs: on
//! the list's fold ([`motion::fold`]), in step with the rows it folds, and
//! at once under reduced motion.
//!
//! # Keyboard and pointer
//!
//! Tab reaches the row, unless its list keeps one row as its tab stop
//! ([`ListRow::tab_stop`]); Enter and Space run it. A row can run on the
//! primary button's press instead of its release ([`ListRow::on_press`],
//! ROW-35): the press runs it at once, without taking the keyboard from what
//! it opened, and the release that follows runs nothing more; a press with
//! a modifier held, Enter and Space still run [`ListRow::on_click`]. The
//! pointer entering and leaving the row can be followed
//! ([`ListRow::on_hover`]). A row that folds others
//! opens with Right and closes with Left while it has the focus, and its
//! chevron folds it under the pointer without running the row (ROW-11).
//! Actions are their own targets: pressing one never runs the row, and Tab
//! reaches them from the focused row.
//!
//! # Automation
//!
//! The row records its role (a row unless told otherwise), its label, its
//! value (the trailing value), its description (the subtitle), the hovered,
//! pressed, focused, focus-visible, selected, beside, expanded, disabled,
//! busy and unread states, and its command. A chevron that folds the row is
//! `<id>.disclosure`, a button named "Expand <label>" or "Collapse <label>"
//! with the expanded state, and its turn in degrees as its value (0 folded,
//! 90 open, in between while it turns). Revealed actions sit in `<id>.actions`, a region
//! holding the caller's controls.
//!
//! The platform's accessibility layer (UI Automation on Windows) hears the
//! same name: the label, or the announcement that replaces it
//! ([`ListRow::announce`]). A row of the default role is a list item there,
//! with its selected state, and its expanded state only when it folds
//! something ([`ListRow::disclosure`], [`ListRow::expanded`]).
//!
//! # Tokens
//!
//! The row's measures are [`tokens::row`](crate::tokens::row); the dimmed
//! opacity sits beside the disabled one in [`tokens`].

use crate::automation::{Automation as _, Node, Role};
use crate::disclosure::{self, DisclosureMark};
use crate::focus;
use crate::icon::{Face, Glyph};
use crate::interaction::{Fill, Interaction, TrackInteraction as _, child_id, tracker};
use crate::motion;
use crate::theme::{ActiveTheme as _, Colors, mix};
use crate::tokens::{self, ControlSize, dot, glyph, radius, row, space, text};
use gpui_kit::base::Button as Control;
use gpui_kit::base::motion::transition;
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{
    AnyElement, App, ClickEvent, ElementId, FontFeatures, FontWeight, Hsla,
    InteractiveElement as _, IntoElement, KeyDownEvent, MouseButton, MouseDownEvent,
    ParentElement as _, Pixels, RenderOnce, SharedString, StatefulInteractiveElement as _,
    Styled as _, Window, accesskit, div,
};
use std::rc::Rc;
use std::sync::Arc;

type ClickHandler = Rc<dyn Fn(&ClickEvent, &mut Window, &mut App)>;

/// Called with the press of the primary button, which carries its click
/// count: 2 for the second press of a double click.
pub type PressHandler = Rc<dyn Fn(&MouseDownEvent, &mut Window, &mut App)>;

/// Called when the pointer enters the row (`true`) and leaves it (`false`).
pub type HoverHandler = Rc<dyn Fn(bool, &mut Window, &mut App)>;

/// Called with the expanded state a row asks for.
pub type ToggleHandler = Rc<dyn Fn(bool, &mut Window, &mut App)>;

/// The opacity of a dimmed row: a closed chat or an offline machine, still
/// clickable (SH-43, DSH-03, ROW-08: 0.55).
pub use crate::tokens::DIMMED_OPACITY;

/// The type of a row's lines.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RowType {
    /// The title's size and line height.
    pub title: (Pixels, Pixels),
    pub title_weight: FontWeight,
    /// The second line's and the trailing value's size and line height.
    pub second: (Pixels, Pixels),
}

impl RowType {
    /// The type of a row of `size`: a content list's row (COD-08) reads at
    /// the lead size, every other row at the chrome's body size (SH-43).
    pub fn of(size: ControlSize) -> Self {
        match size {
            ControlSize::Large => Self {
                title: text::LEAD,
                title_weight: FontWeight::MEDIUM,
                second: text::BODY,
            },
            ControlSize::Small | ControlSize::Medium | ControlSize::XLarge => Self {
                title: (text::BODY.0, row::TITLE_LINE),
                title_weight: FontWeight::NORMAL,
                second: text::MICRO,
            },
        }
    }
}

/// The least height of a row of `size`: 30 for a sidebar row (SH-43), 34 for
/// a content list's row (COD-08); the compact and the two-line rows keep the
/// control heights.
pub fn row_height(size: ControlSize) -> Pixels {
    match size {
        ControlSize::Medium => row::HEIGHT,
        ControlSize::Large => row::CONTENT_HEIGHT,
        ControlSize::Small | ControlSize::XLarge => size.height(),
    }
}

/// The space between a row's parts: 7 in a content list (COD-08), 8 in the
/// sidebar.
pub fn row_gap(size: ControlSize) -> Pixels {
    match size {
        ControlSize::Large => row::CONTENT_GAP,
        ControlSize::Small | ControlSize::Medium | ControlSize::XLarge => space::MD,
    }
}

/// Whether a row's title rests in the secondary ink and brightens when lit,
/// as a one-line sidebar row does. A two-line row reads as a title over a
/// caption, and a content list's title is the content: both stay at full ink.
pub fn title_rests_quiet(size: ControlSize, two_lines: bool) -> bool {
    !two_lines && size != ControlSize::Large
}

/// How a row lays out its lines: its least height, the air around two
/// lines, its padding, the gap between its parts, the gap between its lines
/// and their type. Every size has its own ([`RowMetrics::of`]); a row of
/// another anatomy, such as a chat's ([`crate::session_row`]), gives its own
/// ([`ListRow::metrics`]).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RowMetrics {
    pub min_height: Pixels,
    /// Above and below a row of two lines, or a title that wraps.
    pub padding_y: Pixels,
    /// Before the content, an indent added to it.
    pub padding_left: Pixels,
    pub padding_right: Pixels,
    /// Between the row's parts: the leading slot, the text, the trailing group.
    pub gap: Pixels,
    /// Between the title and the second line.
    pub line_gap: Pixels,
    pub kind: RowType,
}

impl RowMetrics {
    /// The metrics of a row of `size`; see the module documentation.
    pub fn of(size: ControlSize) -> Self {
        Self {
            min_height: row_height(size),
            padding_y: row::TWO_LINE_PADDING,
            padding_left: row_padding(size),
            padding_right: row_padding(size),
            gap: row_gap(size),
            line_gap: space::ROW_GAP,
            kind: RowType::of(size),
        }
    }
}

/// The opacity of a whole row. A selected row is never dimmed (ROW-08).
pub fn row_opacity(disabled: bool, dimmed: bool, selected: bool) -> f32 {
    if disabled {
        tokens::DISABLED_OPACITY
    } else if dimmed && !selected {
        DIMMED_OPACITY
    } else {
        1.
    }
}

/// The selected wash: quieter while the window is in the background, so the
/// window in front is the one that reads as active.
pub fn selection(colors: &Colors, window_active: bool) -> f32 {
    if window_active {
        colors.state.selected
    } else {
        colors.state.selected_inactive
    }
}

/// The wash of a row shown beside the selected one (LST-20): the selection
/// in the share of its strength a background window keeps, so it reads as
/// marked and as second.
pub fn beside_selection(colors: &Colors, window_active: bool) -> f32 {
    let state = colors.state;
    selection(colors, window_active) * state.selected_inactive / state.selected
}

/// The ink of a short trailing value: tertiary, secondary on a selected row
/// (SH-43, DSH-03).
pub fn value_ink(colors: &Colors, selected: bool) -> Hsla {
    if selected {
        colors.text_secondary
    } else {
        colors.text_tertiary
    }
}

/// The ink of a row's second line: tertiary in the sidebar, secondary under
/// a content list's title (COD-08).
pub fn second_ink(colors: &Colors, size: ControlSize) -> Hsla {
    if size == ControlSize::Large {
        colors.text_secondary
    } else {
        colors.text_tertiary
    }
}

/// The horizontal padding of a row: 10 px (SH-43, COD-08), less on a small row.
pub fn row_padding(size: ControlSize) -> Pixels {
    match size {
        ControlSize::Small => ControlSize::Small.padding(),
        ControlSize::Medium | ControlSize::Large | ControlSize::XLarge => {
            ControlSize::Medium.padding()
        }
    }
}

/// Where a row draws its chevron.
#[derive(Clone, Copy, Debug, PartialEq)]
enum ChevronPlace {
    /// Before the content, in the row's flow.
    Flow,
    /// In the row's left padding, `left` from its edge, in a column `width`
    /// wide and as tall as the row (its target), so it takes no room from
    /// the content. The glyph sits in a box the title line's height, level
    /// with the title: `line_top` from the row's top, or centred.
    Lead {
        left: Pixels,
        width: Pixels,
        line: Pixels,
        line_top: Option<Pixels>,
    },
}

/// The chevron of a row that folds others. With a toggle it is a target of
/// its own, `<row>.disclosure`: folding is not opening, so its press stops
/// there and never runs the row (ROW-11). It reports the pointer over it and
/// its press, as every control does, and takes the ghost washes under its
/// glyph (02-gaps, "Better than the original": the reference's chevron has
/// no hover or pressed style).
#[allow(clippy::too_many_arguments)]
fn disclosure(
    row: &SharedString,
    label: &SharedString,
    expanded: bool,
    mark: DisclosureMark,
    toggle: Option<ToggleHandler>,
    place: ChevronPlace,
    window: &mut Window,
    cx: &mut App,
) -> AnyElement {
    let id: SharedString = format!("{row}.disclosure").into();
    let element = ElementId::Name(id.clone());
    // The row keeps the turn, so its chevron can report it. It rides the
    // list's fold, so it turns in step with the rows it folds.
    let angle = motion::fold::turning(
        child_id(&element, "turn"),
        expanded,
        motion::fold::Moves::Always,
        window,
        cx,
    );
    let mark = mark.turned(angle);
    let wash = match &toggle {
        Some(_) => {
            let interaction = *tracker(&element, window, cx).read(cx);
            Fill::ghost(cx).sample(&element, interaction, true, window, cx)
        }
        None => 0.,
    };
    let (glyph_width, glyph_height) = match place {
        ChevronPlace::Flow => (disclosure::MARK.size, disclosure::MARK.size),
        ChevronPlace::Lead { width, line, .. } => (width, line),
    };
    let glyph = div()
        .flex_none()
        .w(glyph_width)
        .h(glyph_height)
        .flex()
        .items_center()
        .justify_center()
        .rounded(radius::CONTROL)
        .bg(cx.theme().colors.wash(wash))
        .child(mark);
    let slot = match place {
        ChevronPlace::Flow => div()
            .flex_none()
            .w(disclosure::MARK.size)
            .flex()
            .items_center()
            .justify_center()
            .child(glyph),
        ChevronPlace::Lead {
            left,
            width,
            line_top,
            ..
        } => div()
            .absolute()
            .top_0()
            .bottom_0()
            .left(left)
            .w(width)
            .flex()
            .flex_col()
            .items_center()
            .map(|slot| match line_top {
                Some(top) => slot.pt(top),
                None => slot.justify_center(),
            })
            .child(glyph),
    };
    let Some(toggle) = toggle else {
        return slot.into_any_element();
    };
    let action = if expanded { "Collapse" } else { "Expand" };
    let pointer = tracker(&element, window, cx);
    let interaction = *pointer.read(cx);
    // The last listener added hears the press first: the tracker records it
    // before the toggle keeps it from the row.
    slot.id(element)
        .cursor_pointer()
        .on_mouse_down(MouseButton::Left, move |_, window, cx| {
            cx.stop_propagation();
            toggle(!expanded, window, cx);
        })
        .track_interaction(&pointer)
        .automation(
            Node::new(id, Role::Button, format!("{action} {label}"))
                .value(format!("{:.0}", angle.to_degrees()))
                .expanded(expanded)
                .hovered(interaction.hovered)
                .pressed(interaction.is_pressed()),
        )
        .into_any_element()
}

/// Whether a click is the release of a press that [`ListRow::on_press`]
/// ran: the primary button's, with no modifier held when it went down.
fn runs_on_press(event: &ClickEvent) -> bool {
    match event {
        ClickEvent::Mouse(click) => {
            click.down.button == MouseButton::Left && !click.down.modifiers.modified()
        }
        ClickEvent::Keyboard(_) | ClickEvent::Touch(_) => false,
    }
}

/// Tabular figures, so a value that changes keeps its width.
pub(crate) fn tabular() -> FontFeatures {
    FontFeatures(Arc::new(vec![("tnum".into(), 1)]))
}

/// A value fading toward `lit`: quick in, slower out.
pub(crate) fn emphasis(
    id: &ElementId,
    part: &'static str,
    lit: bool,
    window: &mut Window,
    cx: &mut App,
) -> f32 {
    transition(
        (id.clone(), part),
        if lit { 1. } else { 0. },
        if lit {
            motion::hover_in()
        } else {
            motion::hover_out()
        },
        window,
        cx,
    )
}

#[derive(IntoElement)]
pub struct ListRow {
    id: SharedString,
    label: SharedString,
    announcement: Option<SharedString>,
    role: Role,
    size: ControlSize,
    lines: usize,
    trailing: Option<SharedString>,
    value: Option<SharedString>,
    metrics: Option<RowMetrics>,
    subtitle: Option<SharedString>,
    description: Option<SharedString>,
    second_line: Option<AnyElement>,
    indicator: Option<Hsla>,
    leading: Option<AnyElement>,
    icon: Option<Face>,
    accessory: Option<AnyElement>,
    actions: Option<AnyElement>,
    indent: Pixels,
    disclosure: Option<bool>,
    disclosure_lead: Option<(Pixels, Pixels)>,
    on_toggle: Option<ToggleHandler>,
    emphasized: bool,
    quiet: bool,
    unread: bool,
    selected: bool,
    /// Ticked, for a choice (F-111): the caller draws the mark.
    checked: bool,
    beside: bool,
    disabled: bool,
    dimmed: bool,
    expanded: Option<bool>,
    busy: bool,
    command: Option<SharedString>,
    preview: Option<Interaction>,
    preview_focus: bool,
    preview_background: bool,
    tab_stop: bool,
    on_click: Option<ClickHandler>,
    on_press: Option<PressHandler>,
    on_hover: Option<HoverHandler>,
}

impl ListRow {
    /// `id` is the automation id, a dotted path derived from the row's data,
    /// never its position. `label` is drawn and names the row.
    pub fn new(id: impl Into<SharedString>, label: impl Into<SharedString>) -> Self {
        Self {
            id: id.into(),
            label: label.into(),
            announcement: None,
            role: Role::Row,
            size: ControlSize::Medium,
            lines: 1,
            trailing: None,
            value: None,
            metrics: None,
            subtitle: None,
            description: None,
            second_line: None,
            indicator: None,
            leading: None,
            icon: None,
            accessory: None,
            actions: None,
            indent: Pixels::ZERO,
            disclosure: None,
            disclosure_lead: None,
            on_toggle: None,
            emphasized: false,
            quiet: false,
            unread: false,
            selected: false,
            checked: false,
            beside: false,
            disabled: false,
            dimmed: false,
            expanded: None,
            busy: false,
            command: None,
            preview: None,
            preview_focus: false,
            preview_background: false,
            tab_stop: true,
            on_click: None,
            on_press: None,
            on_hover: None,
        }
    }

    /// What the row is to automation and assistive technology, such as a menu
    /// item. A list row by default.
    pub fn role(mut self, role: Role) -> Self {
        self.role = role;
        self
    }

    /// The row's accessible name when its drawn label alone says too little,
    /// such as a chat's row, named by its project, title, state, age and
    /// model (ROW-55). It is the node's label and what a screen reader hears;
    /// the chevron and the actions still name the row by its drawn label.
    pub fn announce(mut self, announcement: impl Into<SharedString>) -> Self {
        self.announcement = Some(announcement.into());
        self
    }

    /// The row's least height and type; see the module documentation.
    /// Medium, a sidebar row, by default.
    pub fn size(mut self, size: ControlSize) -> Self {
        self.size = size;
        self
    }

    /// How many lines the title may wrap to before it ends in an ellipsis,
    /// such as two for a commit's subject (COD-11). One by default.
    pub fn lines(mut self, lines: usize) -> Self {
        self.lines = lines.max(1);
        self
    }

    /// A short value at the end of the row, such as an age, in tabular figures.
    pub fn trailing(mut self, text: impl Into<SharedString>) -> Self {
        self.trailing = Some(text.into());
        self
    }

    /// The row's value to automation, without drawing it, such as an age
    /// the caller draws in its second line. A trailing value takes its place.
    pub fn value(mut self, value: impl Into<SharedString>) -> Self {
        self.value = Some(value.into());
        self
    }

    /// Lays the row out with `metrics` instead of its size's, for a row of
    /// another anatomy (see [`RowMetrics`]).
    pub fn metrics(mut self, metrics: RowMetrics) -> Self {
        self.metrics = Some(metrics);
        self
    }

    /// A count at the end of the row (SH-43, DSH-04).
    pub fn count(self, count: usize) -> Self {
        self.trailing(count.to_string())
    }

    /// A second, quieter line under the title. The row grows to hold it.
    pub fn subtitle(mut self, text: impl Into<SharedString>) -> Self {
        self.subtitle = Some(text.into());
        self
    }

    /// A second line built by the caller, such as a status dot, an age and
    /// an activity, drawn in the second line's type and ink. It takes the
    /// place of [`Self::subtitle`]'s drawing; the subtitle still describes
    /// the row to automation.
    pub fn second_line(mut self, line: impl IntoElement) -> Self {
        self.second_line = Some(line.into_any_element());
        self
    }

    /// Draws the title alone: the second line goes, and the subtitle only
    /// describes the row to automation, as a row of one line that still
    /// says its state (ROW-09). Call it once the second line is set.
    pub fn one_line(mut self) -> Self {
        self.second_line = None;
        if let Some(subtitle) = self.subtitle.take() {
            self.description = Some(subtitle);
        }
        self
    }

    /// A small dot before the subtitle that carries a state, such as working.
    pub fn indicator(mut self, color: Hsla) -> Self {
        self.indicator = Some(color);
        self
    }

    /// What leads the row: a status dot, a working mark, a logo. Display
    /// only: a control belongs in [`Self::actions`].
    pub fn leading(mut self, element: impl IntoElement) -> Self {
        self.leading = Some(element.into_any_element());
        self
    }

    /// A glyph leading the row, in the secondary ink and the primary while
    /// the row is lit (SH-43). [`Self::leading`] takes precedence.
    pub fn icon(mut self, face: impl Into<Face>) -> Self {
        self.icon = Some(face.into());
        self
    }

    /// Content after the trailing value, such as a badge or a short hash.
    pub fn accessory(mut self, element: impl IntoElement) -> Self {
        self.accessory = Some(element.into_any_element());
        self
    }

    /// Controls shown in place of the trailing group while the pointer is over
    /// the row or the keyboard is in it, such as icon buttons. Each is its
    /// own target: pressing one does not run the row.
    pub fn actions(mut self, actions: impl IntoElement) -> Self {
        self.actions = Some(actions.into_any_element());
        self
    }

    /// Space added before the row's content, for a row nested under another.
    pub fn indent(mut self, indent: Pixels) -> Self {
        self.indent = indent;
        self
    }

    /// Makes the row fold others under it: a chevron, turned down when
    /// `expanded`, and the expanded state. With [`Self::on_toggle`], the
    /// chevron and the Right and Left keys fold it.
    pub fn disclosure(mut self, expanded: bool) -> Self {
        self.disclosure = Some(expanded);
        self
    }

    /// Draws the chevron in the row's left padding instead of before its
    /// content: `lead` past the indent, in a column `width` wide that takes
    /// the row's height as its target, so the title keeps its edge whether
    /// the row folds others or not (ROW-01, ROW-11).
    pub fn disclosure_in_lead(mut self, lead: Pixels, width: Pixels) -> Self {
        self.disclosure_lead = Some((lead, width));
        self
    }

    /// Called with the expanded state the person asks for, from the chevron
    /// or the Right and Left keys.
    pub fn on_toggle(mut self, handler: impl Fn(bool, &mut Window, &mut App) + 'static) -> Self {
        self.on_toggle = Some(Rc::new(handler));
        self
    }

    /// Draws the title heavier and at full ink, for a row that asks for
    /// attention, such as an unread chat.
    pub fn emphasized(mut self, emphasized: bool) -> Self {
        self.emphasized = emphasized;
        self
    }

    /// Reports that the row holds something the person has not seen, and
    /// draws it emphasized: weight marks unread, selection is the fill alone.
    pub fn unread(mut self, unread: bool) -> Self {
        self.unread = unread;
        self
    }

    /// An item under its folder's heading: its title rests in the secondary
    /// ink whatever its metrics, and an unread one is medium at full ink, so
    /// the semibold stays the heading's.
    pub fn quiet(mut self, quiet: bool) -> Self {
        self.quiet = quiet;
        self
    }

    pub fn selected(mut self, selected: bool) -> Self {
        self.selected = selected;
        self
    }

    /// Marks the row as a ticked choice, such as a question's picked
    /// option: its node reads checked; the caller draws the check.
    pub fn checked(mut self, checked: bool) -> Self {
        self.checked = checked;
        self
    }

    /// Marks the row as shown beside the selected one, such as the chat of
    /// the split view's other pane: a weaker selected wash
    /// ([`beside_selection`]) and the `beside` state. A selected row is
    /// selected only.
    pub fn beside(mut self, beside: bool) -> Self {
        self.beside = beside;
        self
    }

    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    /// Whether Tab stops on the row; it still takes the keyboard when given
    /// it. A list that is one tab stop gives it to one row (a roving stop,
    /// ROW-36) and moves the keyboard between rows itself.
    pub fn tab_stop(mut self, tab_stop: bool) -> Self {
        self.tab_stop = tab_stop;
        self
    }

    /// Fades the row, which stays clickable: a closed or offline item.
    pub fn dimmed(mut self, dimmed: bool) -> Self {
        self.dimmed = dimmed;
        self
    }

    /// Reports that what the row unfolds is shown, such as the rest of a
    /// list, without a chevron. [`Self::disclosure`] draws one.
    pub fn expanded(mut self, expanded: bool) -> Self {
        self.expanded = Some(expanded);
        self
    }

    /// Reports that what the row stands for is working. The look is the
    /// caller's, usually a working mark in the leading slot.
    pub fn busy(mut self, busy: bool) -> Self {
        self.busy = busy;
        self
    }

    /// The id of the command the row runs, from the application's command table.
    pub fn command(mut self, command: impl Into<SharedString>) -> Self {
        self.command = Some(command.into());
        self
    }

    pub fn on_click(
        mut self,
        handler: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_click = Some(Rc::new(handler));
        self
    }

    /// Runs `handler` on the primary button's press, without a modifier
    /// held, instead of [`Self::on_click`] on its release (ROW-35, SH-40):
    /// what the row opens shows at once. The press does not give the row
    /// the keyboard, so what the handler focused keeps it; the click that
    /// the release completes runs nothing. Enter, Space and a press with a
    /// modifier held still run [`Self::on_click`].
    pub fn on_press(
        mut self,
        handler: impl Fn(&MouseDownEvent, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_press = Some(Rc::new(handler));
        self
    }

    /// Runs `handler` when the pointer enters the row and when it leaves it,
    /// such as to warm what the row opens (SH-40).
    pub fn on_hover(mut self, handler: impl Fn(bool, &mut Window, &mut App) + 'static) -> Self {
        self.on_hover = Some(Rc::new(handler));
        self
    }

    /// Draws the row in a pointer state, for the gallery.
    pub fn preview(mut self, interaction: Interaction) -> Self {
        self.preview = Some(interaction);
        self
    }

    /// Draws the row with keyboard focus, for the gallery.
    pub fn preview_focus(mut self) -> Self {
        self.preview_focus = true;
        self
    }

    /// Draws the row as in a window in the background, for the gallery.
    pub fn preview_background(mut self) -> Self {
        self.preview_background = true;
        self
    }
}

impl RenderOnce for ListRow {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let colors = cx.theme().colors;
        let id = ElementId::Name(self.id.clone());
        let state = tracker(&id, window, cx);
        let interaction = self.preview.unwrap_or(*state.read(cx));
        let enabled = !self.disabled;
        let hovered = enabled && interaction.hovered;
        let window_active = window.is_window_active() && !self.preview_background;

        // Selection is the fill alone, and it does not answer the pointer: a
        // selected row must not look like it can be selected again.
        let fill = if self.selected {
            Fill::fixed(selection(&colors, window_active))
        } else if self.beside {
            Fill::fixed(beside_selection(&colors, window_active))
        } else {
            Fill::ghost(cx)
        };
        let alpha = fill.sample(&id, interaction, enabled, window, cx);
        let lit = self.selected || hovered;
        let emphasized = self.emphasized || self.unread;
        let two_lines = self.subtitle.is_some() || self.second_line.is_some();
        let metrics = self.metrics.unwrap_or_else(|| RowMetrics::of(self.size));
        let kind = metrics.kind;
        // A row of another anatomy, such as a chat's, reads at full ink.
        let title_ink =
            if self.quiet || self.metrics.is_none() && title_rests_quiet(self.size, two_lines) {
                let amount = emphasis(&id, "label", lit || emphasized, window, cx);
                mix(colors.text_secondary, colors.text, amount)
            } else {
                colors.text
            };
        let icon_amount = emphasis(&id, "icon", lit, window, cx);
        let icon_ink = mix(colors.text_secondary, colors.text, icon_amount);
        let value_ink = transition(
            (id.clone(), "value"),
            value_ink(&colors, self.selected),
            motion::state_color(),
            window,
            cx,
        );
        let opacity = transition(
            (id.clone(), "opacity"),
            row_opacity(self.disabled, self.dimmed, self.selected),
            motion::state_color(),
            window,
            cx,
        );

        let focus_handle = focus::handle(&id, window, cx);
        let focused = self.preview_focus || focus_handle.is_focused(window);
        let ring_visible = self.preview_focus || focus::is_visible(&focus_handle, window);
        let ring = focus::ring(&id, ring_visible, radius::TRACK, window, cx);
        // The actions show for the pointer over the row, and for the keyboard
        // on the row or on one of them, so Tab can reach them.
        let keyboard_within =
            window.last_input_was_keyboard() && focus_handle.contains_focused(window, cx);
        let revealed =
            self.actions.is_some() && enabled && (hovered || keyboard_within || self.preview_focus);
        let reveal = emphasis(&id, "actions", revealed, window, cx);
        let show_actions = self.actions.is_some() && (revealed || reveal > 0.);

        // Whether the row folds something, and if so whether it is open: a
        // row that folds nothing has no expanded state at all for a screen
        // reader, not a closed one.
        let folds = self.disclosure.or(self.expanded);
        let expanded = folds.unwrap_or(false);
        let name = self.announcement.unwrap_or_else(|| self.label.clone());
        let mut node = Node::new(self.id.clone(), self.role, name.clone())
            .hovered(hovered)
            .pressed(enabled && interaction.is_pressed())
            .focused(focused)
            .focus_visible(ring_visible)
            .focusable(&focus_handle)
            .selected(self.selected)
            .checked(self.checked)
            .beside(self.beside && !self.selected)
            .expanded(expanded)
            .disabled(self.disabled)
            .busy(self.busy)
            .unread(self.unread);
        node.value = self.trailing.clone().or(self.value);
        node.description = self.subtitle.clone().or(self.description);
        node.command = self.command;

        let chevron = self.disclosure.map(|expanded| {
            let mark = DisclosureMark::new("disclosure", expanded).color(colors.text_secondary);
            let toggle = self.on_toggle.clone().filter(|_| enabled);
            let place = match self.disclosure_lead {
                None => ChevronPlace::Flow,
                Some((lead, width)) => ChevronPlace::Lead {
                    left: self.indent + lead,
                    width,
                    line: kind.title.1,
                    line_top: two_lines.then_some(metrics.padding_y),
                },
            };
            disclosure(
                &self.id,
                &self.label,
                expanded,
                mark,
                toggle,
                place,
                window,
                cx,
            )
        });
        let keys = self
            .disclosure
            .zip(self.on_toggle.clone())
            .filter(|_| enabled)
            .map(|(expanded, toggle)| {
                let handle = focus_handle.clone();
                move |event: &KeyDownEvent, window: &mut Window, cx: &mut App| {
                    if !handle.is_focused(window) {
                        return;
                    }
                    let open = match event.keystroke.key.as_str() {
                        "right" => true,
                        "left" => false,
                        _ => return,
                    };
                    if open != expanded {
                        cx.stop_propagation();
                        toggle(open, window, cx);
                    }
                }
            });

        let leading = match (self.leading, self.icon) {
            (Some(element), _) => Some(element),
            (None, Some(face)) => Some(Glyph::CONTROL.face(face, icon_ink)),
            (None, None) => None,
        };
        let title = div()
            .text_size(kind.title.0)
            .line_height(kind.title.1)
            .font_weight(if emphasized && self.quiet {
                FontWeight::MEDIUM
            } else if emphasized {
                FontWeight::SEMIBOLD
            } else {
                kind.title_weight
            })
            .text_color(title_ink)
            .map(|title| {
                if self.lines > 1 {
                    title
                        .overflow_hidden()
                        .text_ellipsis()
                        .line_clamp(self.lines)
                } else {
                    title.truncate()
                }
            })
            .child(self.label.clone());
        let second = match (self.second_line, self.subtitle) {
            (Some(line), _) => Some(line),
            (None, Some(subtitle)) => Some(
                div()
                    .flex()
                    .items_center()
                    .gap(space::SM)
                    .min_w_0()
                    .when_some(self.indicator, |line, color| {
                        line.child(
                            div()
                                .flex_none()
                                .size(dot::MEDIUM)
                                .rounded(radius::PILL)
                                .bg(color),
                        )
                    })
                    .child(div().flex_1().min_w_0().truncate().child(subtitle))
                    .into_any_element(),
            ),
            (None, None) => None,
        };
        let column = div()
            .flex_1()
            .min_w_0()
            .flex()
            .flex_col()
            .gap(metrics.line_gap)
            .child(title)
            .when_some(second, |column, second| {
                column.child(
                    div()
                        .min_w_0()
                        .text_size(kind.second.0)
                        .line_height(kind.second.1)
                        .text_color(second_ink(&colors, self.size))
                        .child(second),
                )
            });
        let trailing = (self.trailing.is_some() || self.accessory.is_some()).then(|| {
            div()
                .flex_none()
                .flex()
                .items_center()
                .gap(space::SM)
                .text_size(kind.second.0)
                .line_height(kind.second.1)
                .font_features(tabular())
                .text_color(value_ink)
                .when_some(self.trailing, |group, value| group.child(value))
                .when_some(self.accessory, |group, accessory| group.child(accessory))
        });
        let actions = self.actions.filter(|_| show_actions).map(|actions| {
            div()
                .flex_none()
                .flex()
                .items_center()
                .gap(space::XS)
                .opacity(reveal)
                // An action's press is the action's alone: the row behind it
                // neither runs nor shows its press.
                .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                .child(actions)
                .automation(Node::new(
                    format!("{}.actions", self.id),
                    Role::Region,
                    format!("Actions for {}", self.label),
                ))
        });

        Control::new(id)
            .relative()
            .w_full()
            // A row keeps its height when its list runs out of room; the list scrolls instead.
            .flex_none()
            .min_h(metrics.min_height)
            .when(two_lines || self.lines > 1, |control| {
                control.py(metrics.padding_y)
            })
            .pl(metrics.padding_left + self.indent)
            .pr(metrics.padding_right)
            .justify_start()
            .gap(metrics.gap)
            .rounded(radius::TRACK)
            .bg(colors.wash(alpha))
            .opacity(opacity)
            .accessibility_label(name)
            .selected(self.selected)
            // A list's row is an item a screen reader can say is selected
            // and, when it folds others, open or closed.
            .when(self.role == Role::Row, |control| {
                control
                    .role(accesskit::Role::ListItem)
                    .aria_selected(self.selected)
            })
            .when_some(folds, |control, expanded| control.aria_expanded(expanded))
            .disabled(self.disabled)
            .tab_stop(self.tab_stop)
            .track_focus(&focus_handle)
            .when(enabled, |control| {
                control
                    .cursor_pointer()
                    .track_interaction_and(&state, self.on_hover.clone())
            })
            .when_some(
                self.on_press.clone().filter(|_| enabled),
                |control, press| {
                    control.on_mouse_down(MouseButton::Left, move |event, window, cx| {
                        if event.modifiers.modified() {
                            return;
                        }
                        // What the press opened keeps the keyboard: the row
                        // does not take it, nor does a list around it.
                        window.prevent_default();
                        press(event, window, cx);
                    })
                },
            )
            .when_some(self.on_click, |control, handler| {
                let pressed = self.on_press.is_some();
                control.on_click(move |event, window, cx| {
                    // The press already ran it.
                    if pressed && runs_on_press(event) {
                        return;
                    }
                    handler(event, window, cx)
                })
            })
            .when_some(keys, |control, keys| control.on_key_down(keys))
            .when_some(chevron, |control, chevron| control.child(chevron))
            .when_some(leading, |control, leading| {
                control.child(
                    div()
                        .flex_none()
                        .min_w(glyph::LG)
                        .flex()
                        .items_center()
                        .justify_center()
                        .child(leading),
                )
            })
            .child(column)
            .map(|control| match (actions, trailing) {
                (Some(actions), _) => control.child(actions),
                (None, Some(trailing)) => control.child(trailing),
                (None, None) => control,
            })
            .child(ring)
            .automation(node)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_content_row_reads_larger_than_a_sidebar_row() {
        let sidebar = RowType::of(ControlSize::Medium);
        // SH-43: 13 px on a 17 px line.
        assert_eq!(sidebar.title, (gpui_kit::px(13.), gpui_kit::px(17.)));
        assert_eq!(sidebar.second, text::MICRO);
        assert_eq!(sidebar.title_weight, FontWeight::NORMAL);
        // COD-08: 14/21 at weight 500 over a 13 px detail line.
        let content = RowType::of(ControlSize::Large);
        assert_eq!(content.title, text::LEAD);
        assert_eq!(content.title_weight, FontWeight::MEDIUM);
        assert_eq!(content.second, text::BODY);
        assert_eq!(RowType::of(ControlSize::XLarge), sidebar);
        assert_eq!(RowType::of(ControlSize::Small), sidebar);
    }

    #[test]
    fn only_a_one_line_sidebar_title_rests_quiet() {
        assert!(title_rests_quiet(ControlSize::Medium, false));
        assert!(title_rests_quiet(ControlSize::Small, false));
        assert!(!title_rests_quiet(ControlSize::Medium, true));
        assert!(!title_rests_quiet(ControlSize::Large, false));
    }

    #[test]
    fn a_dimmed_row_comes_back_when_selected_and_disabled_wins() {
        assert_eq!(row_opacity(false, false, false), 1.);
        assert_eq!(row_opacity(false, true, false), DIMMED_OPACITY);
        assert_eq!(row_opacity(false, true, true), 1.);
        assert_eq!(row_opacity(true, true, false), tokens::DISABLED_OPACITY);
        assert_eq!(row_opacity(true, false, true), tokens::DISABLED_OPACITY);
        // Dimmed still reads as available: lighter than disabled.
        const { assert!(DIMMED_OPACITY > tokens::DISABLED_OPACITY) };
    }

    #[test]
    fn the_selection_is_quieter_in_a_background_window() {
        for colors in [Colors::dark(), Colors::light()] {
            assert_eq!(selection(&colors, true), colors.state.selected);
            assert_eq!(selection(&colors, false), colors.state.selected_inactive);
        }
    }

    #[test]
    fn the_value_and_second_line_take_their_reference_inks() {
        let colors = Colors::dark();
        assert_eq!(value_ink(&colors, false), colors.text_tertiary);
        assert_eq!(value_ink(&colors, true), colors.text_secondary);
        assert_eq!(
            second_ink(&colors, ControlSize::Medium),
            colors.text_tertiary
        );
        assert_eq!(
            second_ink(&colors, ControlSize::Large),
            colors.text_secondary
        );
    }

    #[test]
    fn rows_take_the_reference_heights_and_gaps() {
        use gpui_kit::px;
        // SH-43 and COD-08: 30 and 34 high, a content row's parts 7 apart.
        assert_eq!(row_height(ControlSize::Medium), px(30.));
        assert_eq!(row_height(ControlSize::Large), px(34.));
        assert_eq!(row_height(ControlSize::Small), px(24.));
        assert_eq!(row_height(ControlSize::XLarge), px(38.));
        assert_eq!(row_gap(ControlSize::Large), px(7.));
        assert_eq!(row_gap(ControlSize::Medium), px(8.));
    }

    #[test]
    fn rows_pad_ten_pixels_but_the_small_one() {
        assert_eq!(row_padding(ControlSize::Medium), gpui_kit::px(10.));
        assert_eq!(row_padding(ControlSize::Large), gpui_kit::px(10.));
        assert_eq!(row_padding(ControlSize::XLarge), gpui_kit::px(10.));
        assert_eq!(
            row_padding(ControlSize::Small),
            ControlSize::Small.padding()
        );
    }
}
