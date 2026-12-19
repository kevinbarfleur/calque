//! The rows of the transcript's activity: the header of a group of tool
//! calls or of a folded turn, the line of one tool call, the "N earlier"
//! line and the column that holds an opened group's calls (F-091, F-092:
//! TRC-23, TRC-24, TRC-25, TRC-27, TRP-10). What they say is the caller's
//! (the desktop's tool-name table and row model); how they look is here.
//!
//! # Anatomy
//!
//! Every row leads with a box of [`ACTIVITY_LEAD`] (18 px) at the column's
//! edge, so every glyph of the transcript stands on one centre line
//! (TRP-10): the disclosure mark, the working mark in its place while the
//! group works, or a call's icon.
//!
//! - [`ActivityHeader`]: at least [`ACTIVITY_ROW`] (28 px) high, the lead,
//!   8 px, then the label at the reading size in the secondary ink, on one
//!   line with an ellipsis; then, when there are, the summary in the
//!   tertiary ink and the failures ("1 failed") in the danger hue; at the
//!   line's end the elapsed clock (TRC-23, TRC-27).
//! - [`CallLine`]: at least [`TRANSCRIPT_ROW`] high, the call's glyph at the
//!   menu size in the lead, then its line in the monospace face at the small
//!   size, one line with an ellipsis, then its failure and its clock
//!   (TRC-25). The glyph is quiet at rest, a step brighter while the call
//!   runs, and the danger hue's alert circle once it failed.
//! - [`EarlierLine`]: "N earlier" in the tertiary ink after the mark turned
//!   up (TRC-24).
//! - [`ActivityDetails`]: an opened group's column, its rule under the
//!   centre of the lead (TRC-24).
//! - The clock: the small size in the monospace face with tabular digits,
//!   in the tertiary ink, so its width holds as it ticks (TRP-42, MOT-21).
//!   It is the text node `<row id>.clock`, named by what it reads.
//!
//! # States
//!
//! | State | Header and earlier line |
//! | --- | --- |
//! | Rest | no fill |
//! | Hover | the ghost hover wash; the label and the mark a step brighter |
//! | Pressed | the ghost pressed wash, at once |
//! | Focus visible | the focus ring, for keyboard focus only |
//! | Expanded | the mark turned down |
//! | Working | the working mark breathing in place of the mark, busy |
//!
//! No colour of these rows says "needs you": a running call or group is
//! drawn in the inks and the working mark's green, never in the waiting
//! hue, which belongs to a request for the person (D-027). Disabled,
//! selected, loading and empty do not apply: an activity row is always
//! there to fold, and what it folds is never chosen.
//!
//! # Keyboard and pointer
//!
//! Tab reaches the header and the earlier line (D-064). A click, Enter and
//! Space fold or unfold the header, or reveal earlier calls; Right opens a
//! folded header and Left folds an open one, otherwise the key goes on to
//! the surface around it. A call line given [`CallLine::on_open`] is a
//! button too (F-095: TRC-25): Tab reaches it, and a click, Enter or Space
//! opens its call's detail, with the header's washes and ring. Without one
//! it is read.
//!
//! # Motion
//!
//! The mark turns as [`DisclosureMark`] does. The working mark breathes on
//! the shared beat ([`WorkingMark`]). The washes fade as every quiet
//! control's do.
//!
//! # Automation
//!
//! The header is a button with its caller's id and label, the expanded,
//! busy, hovered, pressed, focused and focus-visible states, its
//! description and its command; its working mark is `<id>.mark`. A call
//! line is a text node named by its line, described by its tool, busy while
//! it runs and valued by its failure; one that opens is a button so named,
//! with its hovered, pressed, focused and focus-visible states and its
//! command. The earlier line is a button.

use crate::automation::{Automation as _, Node, Role};
use crate::disclosure::{DisclosureMark, ToggleHandler, arrow, inks};
use crate::focus;
use crate::fonts;
use crate::icon::{Glyph, IconName};
use crate::interaction::{Fill, TrackInteraction as _, tracker};
use crate::list_row::emphasis;
use crate::metrics::{
    ACTIVITY_LEAD, ACTIVITY_ROW, READING_TEXT, TOOL_FAILURE_MAX_WIDTH, TRANSCRIPT_ROW,
};
use crate::theme::ActiveTheme as _;
use crate::tokens::{radius, space, stroke, text};
use crate::working_mark::{Activity, Place, WorkingMark};
use gpui_kit::base::Button as Control;
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{
    AnyElement, App, ClickEvent, ElementId, FontFeatures, Hsla, InteractiveElement as _,
    IntoElement, KeyDownEvent, ParentElement, RenderOnce, SharedString, Styled as _, Window, div,
    relative,
};
use std::f32::consts::FRAC_PI_2;
use std::rc::Rc;
use std::sync::Arc;

/// Tabular figures, so a clock keeps its width as it ticks.
fn tabular() -> FontFeatures {
    FontFeatures(Arc::new(vec![("tnum".into(), 1)]))
}

/// The elapsed clock at a row's end (TRP-42): `<row id>.clock`, named by
/// what it reads.
fn clock(row: &SharedString, text: SharedString, cx: &App) -> impl IntoElement {
    let node = Node::new(format!("{row}.clock"), Role::Text, text.clone());
    div()
        .flex_none()
        .font_family(fonts::MONO)
        .font_features(tabular())
        .text_size(text::SMALL.0)
        .line_height(text::SMALL.1)
        .text_color(cx.theme().colors.text_tertiary)
        .child(text)
        .automation(node)
}

/// The leading box every glyph of the transcript is centred in (TRP-10).
pub(crate) fn lead(child: impl IntoElement) -> impl IntoElement {
    div()
        .flex_none()
        .size(ACTIVITY_LEAD)
        .flex()
        .items_center()
        .justify_center()
        .child(child)
}

/// The header of a group of tool calls or of a folded turn. See the module
/// documentation.
#[derive(IntoElement)]
pub struct ActivityHeader {
    id: SharedString,
    label: SharedString,
    node_label: Option<SharedString>,
    failure: Option<SharedString>,
    summary: Option<SharedString>,
    clock: Option<SharedString>,
    description: Option<SharedString>,
    expanded: bool,
    working: bool,
    command: Option<SharedString>,
    on_toggle: Option<ToggleHandler>,
}

impl ActivityHeader {
    /// `id` is the automation id; `label` is drawn and names the header.
    pub fn new(id: impl Into<SharedString>, label: impl Into<SharedString>) -> Self {
        Self {
            id: id.into(),
            label: label.into(),
            node_label: None,
            failure: None,
            summary: None,
            clock: None,
            description: None,
            expanded: false,
            working: false,
            command: None,
            on_toggle: None,
        }
    }

    /// What the header says to the automation tree, when it is more than
    /// its label, such as "Ran 2 commands. 1 failed".
    pub fn node_label(mut self, label: impl Into<SharedString>) -> Self {
        self.node_label = Some(label.into());
        self
    }

    /// A failure count after the label, in the danger hue ("1 failed").
    pub fn failure(mut self, failure: Option<SharedString>) -> Self {
        self.failure = failure;
        self
    }

    /// A quieter account after the label, such as an opened fold's summary.
    pub fn summary(mut self, summary: Option<SharedString>) -> Self {
        self.summary = summary;
        self
    }

    /// The elapsed clock at the line's end, when it shows (TRP-42).
    pub fn clock(mut self, clock: Option<SharedString>) -> Self {
        self.clock = clock;
        self
    }

    pub fn description(mut self, description: Option<SharedString>) -> Self {
        self.description = description;
        self
    }

    /// Whether what the header folds is shown. The caller keeps this state
    /// and changes it from [`Self::on_toggle`].
    pub fn expanded(mut self, expanded: bool) -> Self {
        self.expanded = expanded;
        self
    }

    /// The group works: the working mark breathes in place of the mark, and
    /// the header is busy.
    pub fn working(mut self, working: bool) -> Self {
        self.working = working;
        self
    }

    /// The id of the command the header runs, from the application's command table.
    pub fn command(mut self, command: impl Into<SharedString>) -> Self {
        self.command = Some(command.into());
        self
    }

    /// Called with the expanded state the person asks for, from a click,
    /// Enter, Space, Right or Left.
    pub fn on_toggle(mut self, handler: impl Fn(bool, &mut Window, &mut App) + 'static) -> Self {
        self.on_toggle = Some(Rc::new(handler));
        self
    }
}

impl RenderOnce for ActivityHeader {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let colors = cx.theme().colors;
        let id = ElementId::Name(self.id.clone());
        let state = tracker(&id, window, cx);
        let interaction = *state.read(cx);
        let alpha = Fill::ghost(cx).sample(&id, interaction, true, window, cx);
        let lit = emphasis(&id, "lit", interaction.hovered, window, cx);
        let (label_ink, mark_ink) = inks(&colors, lit);

        let focus_handle = focus::handle(&id, window, cx);
        let focused = focus_handle.is_focused(window);
        let ring_visible = focus::is_visible(&focus_handle, window);
        let ring = focus::ring(&id, ring_visible, radius::CONTROL, window, cx);

        let expanded = self.expanded;
        let mut node = Node::new(
            self.id.clone(),
            Role::Button,
            self.node_label
                .clone()
                .unwrap_or_else(|| self.label.clone()),
        )
        .hovered(interaction.hovered)
        .pressed(interaction.is_pressed())
        .focused(focused)
        .focus_visible(ring_visible)
        .focusable(&focus_handle)
        .expanded(expanded)
        .busy(self.working);
        node.description = self.description;
        node.command = self.command;

        let toggle = self.on_toggle;
        let keys = toggle.clone().map(|toggle| {
            let handle = focus_handle.clone();
            move |event: &KeyDownEvent, window: &mut Window, cx: &mut App| {
                if !handle.is_focused(window) {
                    return;
                }
                if let Some(open) = arrow(&event.keystroke.key, expanded) {
                    cx.stop_propagation();
                    toggle(open, window, cx);
                }
            }
        });
        let mark = if self.working {
            WorkingMark::new(format!("{}.mark", self.id), Activity::Working)
                .place(Place::Line)
                .into_any_element()
        } else {
            DisclosureMark::new("mark", expanded)
                .color(mark_ink)
                .into_any_element()
        };

        Control::new(id.clone())
            .relative()
            .w_full()
            .flex_none()
            .min_h(ACTIVITY_ROW)
            .justify_start()
            .gap(space::SM)
            // The lead stays on the column's edge; the end clears the wash.
            .pr(space::XS)
            .rounded(radius::CONTROL)
            .bg(colors.wash(alpha))
            .accessibility_label(self.label.clone())
            .track_focus(&focus_handle)
            .cursor_pointer()
            .track_interaction(&state)
            .when_some(toggle, |header, toggle| {
                header.on_click(move |_, window, cx| toggle(!expanded, window, cx))
            })
            .when_some(keys, |header, keys| header.on_key_down(keys))
            .child(lead(mark))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .flex()
                    .items_baseline()
                    .gap(space::XS)
                    .text_size(READING_TEXT.0)
                    .line_height(READING_TEXT.1)
                    .child(
                        div()
                            .min_w_0()
                            .truncate()
                            .text_color(label_ink)
                            .child(self.label),
                    )
                    .when_some(self.summary, |line, summary| {
                        line.child(
                            div()
                                .min_w_0()
                                .truncate()
                                .text_color(colors.text_tertiary)
                                .child(summary),
                        )
                    })
                    .when_some(self.failure, |line, failure| {
                        line.child(div().flex_none().text_color(colors.danger).child(failure))
                    }),
            )
            .when_some(self.clock, |header, text| {
                header.child(clock(&self.id, text, cx))
            })
            .child(ring)
            .automation(node)
    }
}

/// How a call stands, for its glyph's ink.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum CallState {
    /// Over: the quiet ink.
    Rest,
    /// Running in the live turn: a step brighter.
    Running,
    /// Failed, with what the tool said.
    Failed(SharedString),
}

/// The line of one tool call. See the module documentation.
#[derive(IntoElement)]
pub struct CallLine {
    id: SharedString,
    glyph: IconName,
    line: SharedString,
    tool: SharedString,
    state: CallState,
    clock: Option<SharedString>,
    command: Option<SharedString>,
    on_open: Option<RevealHandler>,
}

impl CallLine {
    /// `id` is the automation id; `line` says what the call did, `tool`
    /// names the tool, and `glyph` is its icon at rest and while running.
    pub fn new(
        id: impl Into<SharedString>,
        glyph: IconName,
        line: impl Into<SharedString>,
        tool: impl Into<SharedString>,
    ) -> Self {
        Self {
            id: id.into(),
            glyph,
            line: line.into(),
            tool: tool.into(),
            state: CallState::Rest,
            clock: None,
            command: None,
            on_open: None,
        }
    }

    pub fn state(mut self, state: CallState) -> Self {
        self.state = state;
        self
    }

    /// The elapsed clock at the line's end, while the call runs (TRP-42).
    pub fn clock(mut self, clock: Option<SharedString>) -> Self {
        self.clock = clock;
        self
    }

    /// The id of the command the line runs, from the application's table.
    pub fn command(mut self, command: impl Into<SharedString>) -> Self {
        self.command = Some(command.into());
        self
    }

    /// Makes the line a button that opens its call's detail (F-095).
    pub fn on_open(
        mut self,
        handler: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_open = Some(Rc::new(handler));
        self
    }
}

/// The glyph and ink of a call in `state`.
pub fn call_glyph(glyph: IconName, state: &CallState, cx: &App) -> (IconName, Hsla) {
    let colors = cx.theme().colors;
    match state {
        CallState::Rest => (glyph, colors.text_tertiary),
        CallState::Running => (glyph, colors.text_secondary),
        CallState::Failed(_) => (IconName::CircleAlert, colors.danger),
    }
}

impl RenderOnce for CallLine {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let Self {
            id: name,
            glyph,
            line,
            tool,
            state: call,
            clock: elapsed,
            command,
            on_open,
        } = self;
        let colors = cx.theme().colors;
        let (glyph, ink) = call_glyph(glyph, &call, cx);
        let failure = match &call {
            CallState::Failed(detail) => Some(detail.clone()),
            _ => None,
        };
        let running = call == CallState::Running;
        let content = |row: gpui_kit::Div, cx: &App| {
            row.flex()
                .items_center()
                .gap(space::SM)
                .min_h(TRANSCRIPT_ROW)
                .text_size(text::SMALL.0)
                .line_height(text::SMALL.1)
                .child(lead(Glyph::MENU.icon(glyph, ink)))
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .truncate()
                        .font_family(fonts::MONO)
                        .text_color(colors.text_secondary)
                        .child(line.clone()),
                )
                .when_some(failure.clone(), |row, failure| {
                    row.child(
                        div()
                            .flex_none()
                            .max_w(relative(TOOL_FAILURE_MAX_WIDTH))
                            .truncate()
                            .text_color(colors.danger)
                            .child(failure),
                    )
                })
                .when_some(elapsed.clone(), |row, text| {
                    row.child(clock(&name, text, cx))
                })
        };
        let Some(open) = on_open else {
            // A call line is read, not acted on: its value is the failure.
            let mut node = Node::new(name.clone(), Role::Text, line.clone())
                .description(tool.clone())
                .busy(running);
            node.value = failure.clone();
            return content(div(), cx).automation(node).into_any_element();
        };
        // A line that opens its call's detail is a button (F-095).
        let id = ElementId::Name(name.clone());
        let state = tracker(&id, window, cx);
        let interaction = *state.read(cx);
        let alpha = Fill::ghost(cx).sample(&id, interaction, true, window, cx);
        let focus_handle = focus::handle(&id, window, cx);
        let ring_visible = focus::is_visible(&focus_handle, window);
        let ring = focus::ring(&id, ring_visible, radius::CONTROL, window, cx);
        let mut node = Node::new(name.clone(), Role::Button, line.clone())
            .description(tool.clone())
            .busy(running)
            .hovered(interaction.hovered)
            .pressed(interaction.is_pressed())
            .focused(focus_handle.is_focused(window))
            .focus_visible(ring_visible)
            .focusable(&focus_handle);
        node.value = failure.clone();
        node.command = command;
        Control::new(id)
            .relative()
            .w_full()
            .flex_none()
            .justify_start()
            // The lead stays on the column's edge; the end clears the wash.
            .pr(space::XS)
            .rounded(radius::CONTROL)
            .bg(colors.wash(alpha))
            .accessibility_label(line.clone())
            .track_focus(&focus_handle)
            .cursor_pointer()
            .track_interaction(&state)
            .on_click(move |event, window, cx| open(event, window, cx))
            .child(content(div().flex_1().min_w_0(), cx))
            .child(ring)
            .automation(node)
            .into_any_element()
    }
}

/// Called when the earlier line is pressed.
pub type RevealHandler = Rc<dyn Fn(&ClickEvent, &mut Window, &mut App)>;

/// "N earlier": the calls of an opened group before the ones it shows. See
/// the module documentation.
#[derive(IntoElement)]
pub struct EarlierLine {
    id: SharedString,
    hidden: usize,
    next: usize,
    command: Option<SharedString>,
    on_reveal: Option<RevealHandler>,
}

impl EarlierLine {
    /// `hidden` calls are not shown; a press reveals the `next` of them.
    pub fn new(id: impl Into<SharedString>, hidden: usize, next: usize) -> Self {
        Self {
            id: id.into(),
            hidden,
            next,
            command: None,
            on_reveal: None,
        }
    }

    pub fn command(mut self, command: impl Into<SharedString>) -> Self {
        self.command = Some(command.into());
        self
    }

    pub fn on_reveal(
        mut self,
        handler: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_reveal = Some(Rc::new(handler));
        self
    }
}

impl RenderOnce for EarlierLine {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let colors = cx.theme().colors;
        let id = ElementId::Name(self.id.clone());
        let state = tracker(&id, window, cx);
        let interaction = *state.read(cx);
        let alpha = Fill::ghost(cx).sample(&id, interaction, true, window, cx);
        let lit = emphasis(&id, "lit", interaction.hovered, window, cx);
        let (_, mark_ink) = inks(&colors, lit);
        let focus_handle = focus::handle(&id, window, cx);
        let ring_visible = focus::is_visible(&focus_handle, window);
        let ring = focus::ring(&id, ring_visible, radius::CONTROL, window, cx);
        let text = format!("{} earlier", self.hidden);
        let mut node = Node::new(
            self.id.clone(),
            Role::Button,
            format!(
                "Show {} earlier calls, {} total earlier",
                self.next, self.hidden
            ),
        )
        .hovered(interaction.hovered)
        .pressed(interaction.is_pressed())
        .focused(focus_handle.is_focused(window))
        .focus_visible(ring_visible)
        .focusable(&focus_handle);
        node.command = self.command;
        Control::new(id.clone())
            .relative()
            .w_full()
            .flex_none()
            .min_h(TRANSCRIPT_ROW)
            .justify_start()
            .gap(space::SM)
            // The lead stays on the column's edge; the end clears the wash.
            .pr(space::XS)
            .rounded(radius::CONTROL)
            .bg(colors.wash(alpha))
            .accessibility_label(text.clone())
            .track_focus(&focus_handle)
            .cursor_pointer()
            .track_interaction(&state)
            .when_some(self.on_reveal, |line, reveal| {
                line.on_click(move |event, window, cx| reveal(event, window, cx))
            })
            // The mark turned to point up, at the calls it brings back.
            .child(lead(
                DisclosureMark::new("mark", false)
                    .color(mark_ink)
                    .turned(-FRAC_PI_2),
            ))
            .child(
                div()
                    .text_size(text::SMALL.0)
                    .line_height(text::SMALL.1)
                    .text_color(colors.text_tertiary)
                    .child(text),
            )
            .child(ring)
            .automation(node)
    }
}

/// The column of an opened group: its calls over a rule under the centre of
/// the header's lead (TRC-24).
#[derive(IntoElement, Default)]
pub struct ActivityDetails {
    children: Vec<AnyElement>,
}

impl ActivityDetails {
    pub fn new() -> Self {
        Self::default()
    }
}

impl ParentElement for ActivityDetails {
    fn extend(&mut self, elements: impl IntoIterator<Item = AnyElement>) {
        self.children.extend(elements);
    }
}

impl RenderOnce for ActivityDetails {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let colors = cx.theme().colors;
        div()
            // The rule stands under the centre of the header's lead.
            .ml(ACTIVITY_LEAD / 2. - stroke::HAIRLINE / 2.)
            .pl(ACTIVITY_LEAD / 2. - stroke::HAIRLINE / 2. + space::XS)
            .border_l(stroke::HAIRLINE)
            .border_color(colors.hairline())
            .flex()
            .flex_col()
            .children(self.children)
    }
}
