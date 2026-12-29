//! A segmented control: a few exclusive choices on one track (SH-44, PRM-44).
//!
//! # Anatomy
//!
//! A track of the medium control's height on the plate wash, radius 8, with
//! 2 px between its edge and its segments and between two segments. Each
//! segment fills the track's height less that inset, radius 6, with 12 px at
//! its sides (4 when the segments share the row, 7 around a glyph shown
//! alone), a 13 px label at weight 500, an optional leading glyph (13 px
//! beside the label, 16 px alone) and an optional count badge after the
//! label, 4 px apart.
//!
//! The selected segment has no fill of its own: it sits on an indicator, the
//! indicator role lifted by its small shadow, that glides to the new choice
//! on the pill spring (MOT-03) and can be redirected while it is still moving.
//! Segments keep their natural width, so the indicator follows the measured
//! position and width of the selected one.
//!
//! # Layout
//!
//! Stretched, the control fills its row and the segments share it equally
//! (SH-44, COD-04). A track too narrow for its segments scrolls sideways
//! with no scroll bar (SH-44), and the keyboard brings the segment it
//! reaches into view. A segment can show its glyph alone, keeping its label
//! as its tooltip and accessible name (SH-44, PAN-05).
//!
//! # States
//!
//! - Hover and pressed, on a segment that is not selected: the ghost washes
//!   on the system's timing, and the label moves from the secondary to the
//!   primary text colour.
//! - Selected: the indicator under it, the label in the primary text colour.
//! - Focus: the ring around the segment holding the keyboard, for keyboard
//!   focus only.
//! - Disabled: a segment, or the whole control, at the disabled opacity
//!   (PRM-44: 0.4). It takes no input and the keyboard skips it.
//! - Unanswered: nothing is selected and no indicator shows, as a question
//!   nobody answered yet (IMD-22). The indicator fades in where the first
//!   choice lands, and fades out where it was if the answer is withdrawn.
//!
//! # Keys
//!
//! The control is one tab stop: Tab enters on the selected segment (the
//! first that can be chosen when none is) and leaves with the next Tab.
//! Right and Down choose the next segment that can be chosen, Left and Up
//! the previous one, wrapping at both ends; Home and End choose the first
//! and the last. The keyboard moves with the choice (PRM-44). Space and
//! Enter choose the focused segment. The keys are bound in the control's own
//! key context, so they win over its owner's.
//!
//! # Motion
//!
//! The indicator glides on [`motion::pill`] (about 220 ms, critically damped)
//! and fades in and out on the state colour timing. Under reduced motion it
//! takes its place at once; the colours keep their timing.
//!
//! # Automation
//!
//! The track is a `segmented-control` node with the control's id and label,
//! and the selected segment's label as its value (none while unanswered).
//! Each segment is a `segmented-option` node `<id>.<key>`, named by its label
//! even when only its glyph shows, with hovered, pressed, focused,
//! focus-visible, selected and disabled, its count as its value, and the
//! command it runs: its own ([`Segment::command`]) or else the control's.
//! The platform's accessibility layer hears a radio group of radio buttons
//! with the same names.

mod keys;
#[cfg(test)]
mod tests;

pub use keys::Step;

use crate::automation::{Automation as _, Node, Role};
use crate::focus;
use crate::glyphs::{CountBadge, count_text};
use crate::icon::{Face, Glyph};
use crate::interaction::{Fill, TrackInteraction as _, child_id, tracker};
use crate::motion;
use crate::theme::{ActiveTheme as _, mix};
use crate::tokens::{self, ControlSize, radius, segmented as geometry};
use gpui_kit::base::Button as Control;
use gpui_kit::base::motion::transition;
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{
    AnyElement, App, ElementId, Entity, FocusHandle, FontWeight, Global, InteractiveElement as _,
    IntoElement, KeyBinding, ParentElement as _, Pixels, RenderOnce, ScrollHandle, SharedString,
    StatefulInteractiveElement as _, Styled as _, Window, accesskit, actions, div, point, px,
};
use std::rc::Rc;

/// The key context of a segmented control holding the keyboard.
pub const CONTEXT: &str = "Segmented";

actions!(
    segmented,
    [SelectNext, SelectPrevious, SelectFirst, SelectLast]
);

/// Marks an application whose segmented keys are bound.
struct KeysBound;

impl Global for KeysBound {}

/// Binds the control's keys, once per application. The control binds them
/// as it draws, so an application, a test or the gallery needs no setup.
fn bind_keys(cx: &mut App) {
    if cx.has_global::<KeysBound>() {
        return;
    }
    cx.set_global(KeysBound);
    let context = Some(CONTEXT);
    cx.bind_keys([
        KeyBinding::new("right", SelectNext, context),
        KeyBinding::new("down", SelectNext, context),
        KeyBinding::new("left", SelectPrevious, context),
        KeyBinding::new("up", SelectPrevious, context),
        KeyBinding::new("home", SelectFirst, context),
        KeyBinding::new("end", SelectLast, context),
    ]);
}

type ChangeHandler = Rc<dyn Fn(usize, &mut Window, &mut App)>;

/// Offset from the first segment and width of each segment, as last laid out.
#[derive(Clone, Default, PartialEq)]
struct Measured(Vec<(Pixels, Pixels)>);

/// One choice of a segmented control.
#[derive(Clone)]
pub struct Segment {
    key: SharedString,
    label: SharedString,
    face: Option<Face>,
    count: usize,
    dot: bool,
    disabled: bool,
    command: Option<SharedString>,
}

impl Segment {
    /// `key`, stable data such as `chat`, makes the segment's id
    /// `<control id>.<key>`; `label` is drawn and names it.
    pub fn new(key: impl Into<SharedString>, label: impl Into<SharedString>) -> Self {
        Self {
            key: key.into(),
            label: label.into(),
            face: None,
            count: 0,
            dot: false,
            disabled: false,
            command: None,
        }
    }

    /// The id of the command this choice runs, when each choice runs its
    /// own, such as a section strip whose segments open one section each.
    /// Without one, the segment names the control's command.
    pub fn command(mut self, command: impl Into<SharedString>) -> Self {
        self.command = Some(command.into());
        self
    }

    /// A glyph before the label: an [`IconName`](crate::IconName), a
    /// [`Symbol`](crate::Symbol) or a [`Face`].
    pub fn icon(mut self, face: impl Into<Face>) -> Self {
        self.face = Some(face.into());
        self
    }

    /// A count badge after the label, such as the number of changed files.
    /// Zero shows none.
    pub fn badge(mut self, count: usize) -> Self {
        self.count = count;
        self
    }

    /// A small dot at the corner of the glyph: something waits there.
    pub fn dot(mut self, dot: bool) -> Self {
        self.dot = dot;
        self
    }

    /// A segment that cannot be chosen now.
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }
}

impl<K: Into<SharedString>, L: Into<SharedString>> From<(K, L)> for Segment {
    fn from((key, label): (K, L)) -> Self {
        Self::new(key, label)
    }
}

#[derive(IntoElement)]
pub struct Segmented {
    id: SharedString,
    label: SharedString,
    segments: Vec<Segment>,
    selected: Option<usize>,
    disabled: bool,
    stretch: bool,
    icons_only: bool,
    reselect: bool,
    command: Option<SharedString>,
    on_change: Option<ChangeHandler>,
}

impl Segmented {
    /// `id` is the automation id and `label` names the whole control. Each
    /// segment is a [`Segment`] or a `(key, label)` pair. The first segment
    /// is selected until [`Segmented::selected`] or [`Segmented::selection`]
    /// says otherwise.
    pub fn new(
        id: impl Into<SharedString>,
        label: impl Into<SharedString>,
        segments: impl IntoIterator<Item = impl Into<Segment>>,
    ) -> Self {
        Self {
            id: id.into(),
            label: label.into(),
            segments: segments.into_iter().map(Into::into).collect(),
            selected: Some(0),
            disabled: false,
            stretch: false,
            icons_only: false,
            reselect: false,
            command: None,
            on_change: None,
        }
    }

    pub fn selected(self, index: usize) -> Self {
        self.selection(Some(index))
    }

    /// The selected segment, or `None` for a question not answered yet.
    pub fn selection(mut self, index: Option<usize>) -> Self {
        self.selected = index;
        self
    }

    /// Makes every segment unavailable.
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    /// Fills the row, the segments sharing its width equally.
    pub fn stretch(mut self, stretch: bool) -> Self {
        self.stretch = stretch;
        self
    }

    /// Shows the glyph alone on the segments that have one, such as a narrow
    /// header (PAN-24). The label stays the tooltip and the accessible name.
    pub fn icons_only(mut self, icons_only: bool) -> Self {
        self.icons_only = icons_only;
        self
    }

    /// Also calls [`Segmented::on_change`] when the selected segment is chosen
    /// again, such as a section strip that goes back to the top of a section.
    pub fn reselect(mut self, reselect: bool) -> Self {
        self.reselect = reselect;
        self
    }

    /// The id of the command every choice runs, from the application's command table.
    pub fn command(mut self, command: impl Into<SharedString>) -> Self {
        self.command = Some(command.into());
        self
    }

    /// Asked with the index of a segment that was chosen while another one,
    /// or none, was selected.
    pub fn on_change(mut self, handler: impl Fn(usize, &mut Window, &mut App) + 'static) -> Self {
        self.on_change = Some(Rc::new(handler));
        self
    }
}

/// What the keys of one drawn control act on.
struct Keys {
    handles: Vec<FocusHandle>,
    enabled: Vec<bool>,
    selected: Option<usize>,
    on_change: Option<ChangeHandler>,
    scroll: ScrollHandle,
    measured: Entity<Measured>,
}

impl Keys {
    /// Moves the keyboard by `by` and chooses where it lands.
    fn go(&self, by: Step, window: &mut Window, cx: &mut App) {
        let from = self
            .handles
            .iter()
            .position(|handle| handle.is_focused(window))
            .or(self.selected);
        let Some(target) = keys::step(&self.enabled, from, by) else {
            return;
        };
        window.focus(&self.handles[target], cx);
        self.reveal(target, cx);
        if Some(target) != self.selected
            && let Some(change) = &self.on_change
        {
            change(target, window, cx);
        }
        // The tab stop follows the keyboard on the next frame.
        window.refresh();
    }

    /// Scrolls the track so that the segment at `index` shows.
    fn reveal(&self, index: usize, cx: &App) {
        let Some(&(left, width)) = self.measured.read(cx).0.get(index) else {
            return;
        };
        let view = self.scroll.bounds().size.width - geometry::INSET * 2.;
        let offset = self.scroll.offset();
        let limit = self.scroll.max_offset().x.max(px(0.));
        let scrolled = keys::reveal(
            (-offset.x).as_f32(),
            view.as_f32(),
            left.as_f32(),
            width.as_f32(),
        );
        let scrolled = px(scrolled).min(limit).max(px(0.));
        if scrolled != -offset.x {
            self.scroll.set_offset(point(-scrolled, offset.y));
        }
    }
}

impl RenderOnce for Segmented {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        bind_keys(cx);
        let colors = cx.theme().colors;
        let count = self.segments.len();
        let selected = self.selected.filter(|index| *index < count);
        let (font_size, _) = tokens::text::BODY;
        let track_id = ElementId::Name(self.id.clone());

        let measured = window.use_keyed_state(child_id(&track_id, "measured"), cx, |_, _| {
            Measured::default()
        });
        let scroll = window
            .use_keyed_state(child_id(&track_id, "scroll"), cx, |_, _| {
                ScrollHandle::new()
            })
            .read(cx)
            .clone();
        // Where the indicator last stood, so it can fade out there when the
        // answer is withdrawn.
        let last_selected =
            window.use_keyed_state(child_id(&track_id, "last"), cx, |_, _| selected);
        if selected.is_some() {
            last_selected.update(cx, |last, _| *last = selected);
        }

        let enabled: Vec<bool> = self
            .segments
            .iter()
            .map(|segment| !self.disabled && !segment.disabled)
            .collect();
        let ids: Vec<SharedString> = self
            .segments
            .iter()
            .map(|segment| format!("{}.{}", self.id, segment.key).into())
            .collect();
        let handles: Vec<FocusHandle> = ids
            .iter()
            .map(|id| focus::handle(&ElementId::Name(id.clone()), window, cx))
            .collect();
        let focused = handles.iter().position(|handle| handle.is_focused(window));
        let stop = keys::stop(&enabled, selected, focused);

        let shown = transition(
            (track_id.clone(), "indicator-shown"),
            if selected.is_some() { 1. } else { 0. },
            motion::state_color(),
            window,
            cx,
        );
        // Until the first layout has been measured there is nowhere to draw
        // the indicator; it appears in place on the next frame, without motion.
        let target = selected.or(*last_selected.read(cx));
        let indicator = target
            .and_then(|index| measured.read(cx).0.get(index).copied())
            .filter(|_| shown > 0.)
            .map(|(left, width)| {
                let left = motion::spring(
                    (track_id.clone(), "indicator-left"),
                    left,
                    motion::pill(),
                    window,
                    cx,
                );
                let width = motion::spring(
                    (track_id.clone(), "indicator-width"),
                    width,
                    motion::pill(),
                    window,
                    cx,
                );
                div()
                    .absolute()
                    .top_0()
                    .bottom_0()
                    .left(left)
                    .w(width)
                    .rounded(radius::CONTROL)
                    .bg(colors.indicator)
                    .shadow(colors.lift())
                    .opacity(shown)
            });

        let mut group = Node::new(self.id.clone(), Role::SegmentedControl, self.label.clone())
            .disabled(self.disabled);
        group.value = selected.map(|index| self.segments[index].label.clone());

        let stretch = self.stretch;
        let segments: Vec<AnyElement> = self
            .segments
            .into_iter()
            .zip(ids)
            .enumerate()
            .map(|(index, (segment, automation_id))| {
                let id = ElementId::Name(automation_id.clone());
                let live = enabled[index];
                let chosen = selected == Some(index);
                let state = tracker(&id, window, cx);
                let interaction = *state.read(cx);
                let fill = if chosen {
                    Fill::fixed(0.)
                } else {
                    Fill::ghost(cx)
                };
                let wash = fill.sample(&id, interaction, live, window, cx);
                let lit = chosen || (live && interaction.hovered);
                let emphasis = transition(
                    (id.clone(), "label"),
                    if lit { 1. } else { 0. },
                    if lit {
                        motion::hover_in()
                    } else {
                        motion::hover_out()
                    },
                    window,
                    cx,
                );
                let ink = mix(colors.text_secondary, colors.text, emphasis);
                let handle = handles[index].clone();
                let ring_visible = focus::is_visible(&handle, window);
                let ring = focus::ring(&id, ring_visible, radius::CONTROL, window, cx);

                let alone = self.icons_only && segment.face.is_some();
                let padding = if alone {
                    geometry::ICON_PADDING_X
                } else if stretch {
                    geometry::STRETCHED_PADDING_X
                } else {
                    geometry::PADDING_X
                };
                let glyph = segment.face.map(|face| {
                    let glyph = if alone {
                        Glyph::CONTROL
                    } else {
                        Glyph::CONTROL.at(ControlSize::Medium.glyph())
                    };
                    glyph.face(face, ink)
                });
                let badge = count_text(segment.count).map(|_| CountBadge::new(segment.count));

                let mut node =
                    Node::new(automation_id, Role::SegmentedOption, segment.label.clone())
                        .hovered(live && interaction.hovered)
                        .pressed(live && interaction.is_pressed())
                        .focus(&handle, window)
                        .selected(chosen)
                        .disabled(!live);
                node.value = count_text(segment.count);
                // A segment's own command wins over the control's.
                node.command = segment.command.clone().or_else(|| self.command.clone());
                let choose = self
                    .on_change
                    .clone()
                    .filter(|_| live && (!chosen || self.reselect));
                let toggled = if chosen {
                    accesskit::Toggled::True
                } else {
                    accesskit::Toggled::False
                };

                Control::new(id)
                    .relative()
                    .h_full()
                    .map(|control| {
                        if stretch {
                            control.flex_1().min_w_0()
                        } else {
                            control.flex_none()
                        }
                    })
                    .px(padding)
                    .gap(ControlSize::Medium.gap())
                    .rounded(radius::CONTROL)
                    .bg(colors.wash(wash))
                    .text_size(font_size)
                    .font_weight(FontWeight::MEDIUM)
                    .text_color(ink)
                    .role(accesskit::Role::RadioButton)
                    .aria_toggled(toggled)
                    .aria_selected(chosen)
                    .aria_position_in_set(index + 1)
                    .aria_size_of_set(count)
                    .accessibility_label(segment.label.clone())
                    .selected(chosen)
                    .disabled(!live)
                    .tab_stop(stop == Some(index))
                    .track_focus(&handle)
                    .when(live, |control| {
                        control.cursor_pointer().track_interaction(&state)
                    })
                    // A whole disabled control fades as one, at its track.
                    .when(!live && !self.disabled, |control| {
                        control.opacity(tokens::DISABLED_OPACITY)
                    })
                    .when(alone, |control| {
                        control.tooltip(crate::tooltip::tooltip(segment.label.clone()))
                    })
                    .when_some(choose, |control, handler| {
                        control.on_click(move |_, window, cx| handler(index, window, cx))
                    })
                    .children(glyph.map(|glyph| {
                        div()
                            .relative()
                            .flex()
                            .child(glyph)
                            .when(segment.dot, |glyph| {
                                glyph.child(
                                    div()
                                        .absolute()
                                        .top(px(-2.))
                                        .right(px(-3.))
                                        .size(tokens::dot::MEDIUM)
                                        .rounded(radius::PILL)
                                        .bg(colors.hue(crate::Status::Progress).solid),
                                )
                            })
                    }))
                    .when(!alone, |control| control.child(segment.label))
                    .children(badge)
                    .child(ring)
                    .automation(node)
                    .into_any_element()
            })
            .collect();

        let keys = Rc::new(Keys {
            handles,
            enabled,
            selected,
            on_change: self.on_change,
            scroll: scroll.clone(),
            measured: measured.clone(),
        });
        let on = |by: Step| {
            let keys = keys.clone();
            move |window: &mut Window, cx: &mut App| keys.go(by, window, cx)
        };
        let (next, previous, first, last) = (
            on(Step::Next),
            on(Step::Previous),
            on(Step::First),
            on(Step::Last),
        );

        div()
            .id(track_id)
            .key_context(CONTEXT)
            .on_action(move |_: &SelectNext, window, cx| next(window, cx))
            .on_action(move |_: &SelectPrevious, window, cx| previous(window, cx))
            .on_action(move |_: &SelectFirst, window, cx| first(window, cx))
            .on_action(move |_: &SelectLast, window, cx| last(window, cx))
            .role(accesskit::Role::RadioGroup)
            .aria_label(self.label)
            .flex()
            .min_w_0()
            .when(stretch, |track| track.w_full())
            .h(ControlSize::Medium.height())
            .p(geometry::INSET)
            .rounded(radius::TRACK)
            .bg(colors.wash(colors.state.plate))
            .when(self.disabled, |track| {
                track.opacity(tokens::DISABLED_OPACITY)
            })
            .overflow_x_scroll()
            .track_scroll(&scroll)
            .child(
                div()
                    .relative()
                    .h_full()
                    .map(|content| {
                        if stretch {
                            content.flex_1()
                        } else {
                            content.flex_none()
                        }
                    })
                    .children(indicator)
                    .child(
                        div()
                            .flex()
                            .h_full()
                            .gap(geometry::INSET)
                            .when(stretch, |row| row.w_full())
                            .on_children_prepainted(move |bounds, _, cx| {
                                let Some(first) = bounds.first() else { return };
                                let origin = first.origin.x;
                                let next = Measured(
                                    bounds
                                        .iter()
                                        .map(|segment| {
                                            (segment.origin.x - origin, segment.size.width)
                                        })
                                        .collect(),
                                );
                                measured.update(cx, |current, cx| {
                                    if *current != next {
                                        *current = next;
                                        cx.notify();
                                    }
                                });
                            })
                            .children(segments),
                    ),
            )
            .automation(group)
    }
}
