//! Disclosure: the one mark that says something folds, and a section whose
//! header folds a group of rows.
//!
//! # The mark
//!
//! [`DisclosureMark`] is the only drawing of a disclosure in the application
//! (ICO-34, D-063): the Lucide `ChevronRight` at [`MARK`], 13 px with the
//! interface line (PRM-47), pointing right while folded and turned a quarter
//! down while open. It turns over [`duration::CHEVRON`] on the ease-out curve
//! (MOT-29) instead of swapping glyphs, as the reference does everywhere but
//! its form disclosure (ICO-05; inventory README, "Better than the original"
//! 15). A turn moves, so under reduced motion it settles at once. List rows,
//! the transcript's tool groups, the diff's file headers and [`Disclosure`]
//! draw it.
//!
//! # The section
//!
//! [`Disclosure`] folds a group of rows away under a header (PRM-47), such
//! as a form's advanced options:
//!
//! - Header: a button the width of its column, 28 px high
//!   ([`ControlSize::Medium`]), 4 px of padding at each end, radius 6. The
//!   mark leads, 6 px before a 13 px title at weight 600, then, while folded,
//!   an optional summary at weight 400 on one line ending in an ellipsis.
//! - Body: the caller's children, shown while open, in a column 10 px apart
//!   and 10 px under the header (PRM-42: a form section's gap; PRM-47: the
//!   body is a nested section). It opens to its measured height on the
//!   reveal ([`motion::reveal`]) and closes to nothing, at once under
//!   reduced motion, where the reference shows and hides it at once.
//!
//! # States
//!
//! | State | Look |
//! | --- | --- |
//! | Rest | no fill; the title in the secondary ink, the mark and the summary in the tertiary |
//! | Hover | the hover wash; the title moves to the primary ink and the mark to the secondary |
//! | Pressed | the pressed wash, at once |
//! | Focus visible | the focus ring, for keyboard focus only |
//! | Expanded | the mark turned down, the body shown, the summary hidden |
//! | Disabled | the whole section at the disabled opacity, inert and skipped by Tab |
//!
//! Selected, busy, loading, empty and error do not apply: a disclosure is
//! not chosen and does no work, and its body says what it holds.
//!
//! # Keyboard and pointer
//!
//! Tab reaches the header. A click, Enter and Space fold or unfold it. Right
//! opens a folded section and Left folds an open one; otherwise the key goes
//! on to the surface around it, such as a list that moves its selection.
//!
//! # Automation
//!
//! The header is a button named by its title, `<id>`, with the expanded,
//! hovered, pressed, focused, focus-visible and disabled states, the summary
//! as its description while it is drawn, and its command. While open, the
//! body is the region `<id>.body`, named by the title: the reference's
//! `aria-controls`.
//!
//! # Values chosen here
//!
//! - The reference styles neither hover nor press (PRM-47). Ours takes the
//!   ghost washes, as every quiet control does, and so pads the header at
//!   the start as well as the end (the reference pads only the end, 4 px),
//!   so the wash clears the mark.
//! - The reference draws the title in step 11 and the mark and summary in
//!   step 10; ours reads step 11 as the secondary ink, as the segmented
//!   control does (PRM-44), and step 10 as the tertiary, so the summary
//!   stays quieter than the title. Under the pointer each moves one step up,
//!   as the segmented control's hover moves to step 12.

use crate::automation::{Automation as _, Node, Role};
use crate::focus;
use crate::icon::{Glyph, IconName};
use crate::interaction::{Fill, Interaction, TrackInteraction as _, child_id, tracker};
use crate::list_row::emphasis;
use crate::motion::{self, Effect, curve, duration};
use crate::theme::{ActiveTheme as _, Colors, mix};
use crate::tokens::{self, ControlSize, glyph, radius, space, stroke, text};
use gpui_kit::base::Button as Control;
use gpui_kit::base::motion::{Transition, transition};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{
    AnyElement, App, ElementId, FontWeight, Hsla, InteractiveElement as _, IntoElement,
    KeyDownEvent, ParentElement, Pixels, RenderOnce, SharedString, Styled as _, Transformation,
    Window, div, radians,
};
use std::f32::consts::FRAC_PI_2;
use std::rc::Rc;

/// The one disclosure glyph: 13 px (PRM-47) with the interface line.
pub const MARK: Glyph = Glyph::new(glyph::SM, stroke::GLYPH);

/// The debug selector every mark paints under, so a test can read the box a
/// mark was painted in (the toolkit records the last one of a frame).
pub const DEBUG_SELECTOR: &str = "disclosure-mark";

/// The mark's turn, in radians: pointing right when folded, down when open.
pub fn angle(expanded: bool) -> f32 {
    if expanded { FRAC_PI_2 } else { 0. }
}

/// How the mark turns (MOT-29: 160 ms, ease-out). A turn moves, so it
/// settles at once under reduced motion.
pub fn turn() -> Transition {
    motion::timed(duration::CHEVRON, curve::EASE_OUT, Effect::Move)
}

/// The mark's angle now, turning toward [`angle`] of `expanded`. The state
/// is kept under `id` within the nearest enclosing element that has an id.
/// Call it while rendering, on every frame.
pub fn turning(id: impl Into<ElementId>, expanded: bool, window: &mut Window, cx: &mut App) -> f32 {
    transition((id.into(), "turn"), angle(expanded), turn(), window, cx)
}

/// The space between a section's header and its body, and between the
/// body's rows: a form section's gap (PRM-42: 10 px).
pub fn section_gap() -> Pixels {
    space::MD + space::HAIR
}

/// The title's and the mark's inks, at `lit` from 0 at rest to 1 under the
/// pointer: one step up each (see the module documentation).
pub fn inks(colors: &Colors, lit: f32) -> (Hsla, Hsla) {
    (
        mix(colors.text_secondary, colors.text, lit),
        mix(colors.text_tertiary, colors.text_secondary, lit),
    )
}

/// What an arrow key asks of a disclosure that is `expanded`: `Some` with the
/// state to take, or `None` to leave the key to the surface around it.
pub fn arrow(key: &str, expanded: bool) -> Option<bool> {
    match key {
        "right" if !expanded => Some(true),
        "left" if expanded => Some(false),
        _ => None,
    }
}

/// The disclosure chevron: one glyph that turns. Display only: the control
/// that folds is its caller's, such as a row or a [`Disclosure`] header.
#[derive(IntoElement)]
pub struct DisclosureMark {
    id: ElementId,
    expanded: bool,
    color: Option<Hsla>,
    angle: Option<f32>,
}

impl DisclosureMark {
    /// `id` names the turn's state; it needs to be unique only among the
    /// marks of the nearest enclosing element that has an id.
    pub fn new(id: impl Into<ElementId>, expanded: bool) -> Self {
        Self {
            id: id.into(),
            expanded,
            color: None,
            angle: None,
        }
    }

    /// The mark's ink: the tertiary text colour by default (PRM-47: step 10).
    pub fn color(mut self, color: Hsla) -> Self {
        self.color = Some(color);
        self
    }

    /// Draws the mark at `angle`, from a [`turning`] its caller keeps, such
    /// as a control that reports the turn, instead of turning it itself.
    pub fn turned(mut self, angle: f32) -> Self {
        self.angle = Some(angle);
        self
    }
}

impl RenderOnce for DisclosureMark {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let color = self.color.unwrap_or(cx.theme().colors.text_tertiary);
        let angle = match self.angle {
            Some(angle) => angle,
            None => turning(self.id, self.expanded, window, cx),
        };
        MARK.icon(IconName::ChevronRight, color)
            .with_transformation(Transformation::rotate(radians(angle)))
            .debug_selector(|| DEBUG_SELECTOR.into())
    }
}

/// Called with the expanded state the person asks for.
pub type ToggleHandler = Rc<dyn Fn(bool, &mut Window, &mut App)>;

/// A header that folds the rows under it. See the module documentation.
#[derive(IntoElement)]
pub struct Disclosure {
    id: SharedString,
    title: SharedString,
    summary: Option<SharedString>,
    expanded: bool,
    disabled: bool,
    command: Option<SharedString>,
    on_toggle: Option<ToggleHandler>,
    children: Vec<AnyElement>,
    preview: Option<Interaction>,
    preview_focus: bool,
}

impl Disclosure {
    /// `id` is the automation id, a dotted path derived from data. `title`
    /// is drawn and names the header.
    pub fn new(id: impl Into<SharedString>, title: impl Into<SharedString>) -> Self {
        Self {
            id: id.into(),
            title: title.into(),
            summary: None,
            expanded: false,
            disabled: false,
            command: None,
            on_toggle: None,
            children: Vec::new(),
            preview: None,
            preview_focus: false,
        }
    }

    /// A short account of what is folded away, such as the chosen values,
    /// drawn after the title while the section is folded.
    pub fn summary(mut self, summary: impl Into<SharedString>) -> Self {
        self.summary = Some(summary.into());
        self
    }

    /// Whether the body is shown. The caller keeps this state and changes it
    /// from [`Self::on_toggle`].
    pub fn expanded(mut self, expanded: bool) -> Self {
        self.expanded = expanded;
        self
    }

    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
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

    /// Draws the header in a pointer state, for the gallery.
    pub fn preview(mut self, interaction: Interaction) -> Self {
        self.preview = Some(interaction);
        self
    }

    /// Draws the header with keyboard focus, for the gallery.
    pub fn preview_focus(mut self) -> Self {
        self.preview_focus = true;
        self
    }
}

impl ParentElement for Disclosure {
    fn extend(&mut self, elements: impl IntoIterator<Item = AnyElement>) {
        self.children.extend(elements);
    }
}

impl RenderOnce for Disclosure {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let colors = cx.theme().colors;
        let id = ElementId::Name(self.id.clone());
        let state = tracker(&id, window, cx);
        let interaction = self.preview.unwrap_or(*state.read(cx));
        let enabled = !self.disabled;
        let hovered = enabled && interaction.hovered;
        let alpha = Fill::ghost(cx).sample(&id, interaction, enabled, window, cx);
        let lit = emphasis(&id, "lit", hovered, window, cx);
        let (title_ink, mark_ink) = inks(&colors, lit);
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
        let focused = self.preview_focus || focus_handle.is_focused(window);
        let ring_visible = self.preview_focus || focus::is_visible(&focus_handle, window);
        let ring = focus::ring(&id, ring_visible, radius::CONTROL, window, cx);

        let expanded = self.expanded;
        let summary = self.summary.filter(|_| !expanded);
        let mut node = Node::new(self.id.clone(), Role::Button, self.title.clone())
            .hovered(hovered)
            .pressed(enabled && interaction.is_pressed())
            .focused(focused)
            .focus_visible(ring_visible)
            .focusable(&focus_handle)
            .expanded(expanded)
            .disabled(self.disabled);
        node.description = summary.clone();
        node.command = self.command;

        let toggle = self.on_toggle.filter(|_| enabled);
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

        let header = Control::new(id.clone())
            .relative()
            .w_full()
            .flex_none()
            .h(ControlSize::Medium.height())
            .px(space::XS)
            .justify_start()
            .gap(space::SM)
            .rounded(radius::CONTROL)
            .bg(colors.wash(alpha))
            .accessibility_label(self.title.clone())
            .disabled(self.disabled)
            .track_focus(&focus_handle)
            .when(enabled, |header| {
                header.cursor_pointer().track_interaction(&state)
            })
            .when_some(toggle, |header, toggle| {
                header.on_click(move |_, window, cx| toggle(!expanded, window, cx))
            })
            .when_some(keys, |header, keys| header.on_key_down(keys))
            .child(DisclosureMark::new("mark", expanded).color(mark_ink))
            .child(
                div()
                    .min_w_0()
                    .truncate()
                    .text_size(text::BODY.0)
                    .line_height(text::BODY.1)
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(title_ink)
                    .child(self.title.clone()),
            )
            .when_some(summary, |header, summary| {
                header.child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .truncate()
                        .text_size(text::BODY.0)
                        .line_height(text::BODY.1)
                        .font_weight(FontWeight::NORMAL)
                        .text_color(colors.text_tertiary)
                        .child(summary),
                )
            })
            .child(ring)
            .automation(node);

        let children = self.children;
        let body = motion::reveal(child_id(&id, "body"), expanded, window, cx, |_, _| {
            div()
                .w_full()
                .flex()
                .flex_col()
                .pt(section_gap())
                .gap(section_gap())
                .children(children)
                .into_any_element()
        })
        .map(|body| {
            div().w_full().child(body).automation(Node::new(
                format!("{}.body", self.id),
                Role::Region,
                self.title,
            ))
        });

        div()
            .w_full()
            .flex()
            .flex_col()
            .opacity(opacity)
            .child(header)
            .children(body)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use gpui_kit::px;
    use std::time::Duration;

    #[test]
    fn the_mark_is_the_reference_size_on_the_interface_line() {
        assert_eq!(MARK.size, px(13.));
        assert_eq!(MARK.line, stroke::GLYPH);
    }

    #[test]
    fn the_mark_turns_a_quarter_to_open() {
        assert_eq!(angle(false), 0.);
        assert_eq!(angle(true), FRAC_PI_2);
    }

    #[test]
    fn the_turn_takes_the_reference_timing() {
        // MOT-29: 160 ms ease-out. The turn on the clock, and at once under
        // reduced motion, is in `tests/disclosure.rs`.
        assert_eq!(duration::CHEVRON, Duration::from_millis(160));
        // Half way through its time, an ease-out turn is past half its angle.
        assert!(curve::EASE_OUT.sample(0.5) > 0.6);
    }

    #[test]
    fn the_body_sits_a_section_gap_under_the_header() {
        assert_eq!(section_gap(), px(10.));
    }

    #[test]
    fn the_arrows_open_and_fold_and_pass_on_otherwise() {
        assert_eq!(arrow("right", false), Some(true));
        assert_eq!(arrow("left", true), Some(false));
        assert_eq!(arrow("right", true), None);
        assert_eq!(arrow("left", false), None);
        assert_eq!(arrow("down", false), None);
        assert_eq!(arrow("enter", true), None);
    }

    /// Equal once both pass through RGB, as a mix does.
    fn same(a: Hsla, b: Hsla) -> bool {
        let (a, b) = (gpui_kit::Rgba::from(a), gpui_kit::Rgba::from(b));
        [(a.r, b.r), (a.g, b.g), (a.b, b.b), (a.a, b.a)]
            .iter()
            .all(|(a, b)| (a - b).abs() < 1e-4)
    }

    #[test]
    fn the_header_brightens_one_step_under_the_pointer() {
        for colors in [Colors::dark(), Colors::light()] {
            let (title, mark) = inks(&colors, 0.);
            assert!(same(title, colors.text_secondary) && same(mark, colors.text_tertiary));
            let (title, mark) = inks(&colors, 1.);
            assert!(same(title, colors.text) && same(mark, colors.text_secondary));
        }
    }
}
