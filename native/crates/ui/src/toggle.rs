//! A switch for a setting that takes effect at once (SH-44, SET-23, PRM-45).
//!
//! # Anatomy
//!
//! A track 34 by 20, fully rounded, with a 16 px thumb 2 px from its edges,
//! at the start when off and at the end when on. Off, the track is the
//! switch track wash and the thumb the thumb colour; on, the track takes the
//! primary colour and the thumb its ink. The reference's track is 44 by 26
//! (SH-44); ours stays the compact size the gap analysis kept (SET-23).
//!
//! The switch always carries the name of the setting it changes. It can
//! also draw that name after the track, 8 px away in 13/18 text (PRM-45), as
//! part of the same control, so a press on the name flips it too; otherwise
//! the caller draws the name beside it, as a settings row does.
//!
//! # States
//!
//! - Hover and pressed: the off track deepens and the on track moves toward
//!   its ink, on the system's timing.
//! - Focus: a ring around the track, for keyboard focus only.
//! - Disabled: the whole switch at the disabled opacity. It takes no input
//!   and Tab passes it by.
//!
//! # Keys
//!
//! Space flips the switch that holds the keyboard; Enter does too.
//!
//! # Motion
//!
//! The thumb travels on [`motion::thumb`], a critically damped spring that
//! arrives in about 220 ms and turns smoothly when flipped mid-flight; the
//! track's colour crossfades on the state colour timing, and the thumb trades
//! colours quickly so the two never read as one tone. The reference's switch
//! jumps (SET-23); ours springs. Under reduced motion the thumb takes its
//! place at once and the colours keep their timing.
//!
//! # Automation
//!
//! A `switch` node with the switch's id and the setting's name, checked,
//! hovered, pressed, focused, focus-visible and disabled, and the command it
//! runs. The platform's accessibility layer hears a switch named by the
//! setting, on or off (D-060).

use crate::automation::{Automation as _, Node, Role};
use crate::focus;
use crate::interaction::{Fill, Interaction, TrackInteraction as _, tracker};
use crate::motion;
use crate::theme::{ActiveTheme as _, mix};
use crate::tokens::switch::{HEIGHT, INSET, THUMB, WIDTH};
use crate::tokens::{self, radius, space, text};
use gpui_kit::base::Switch;
use gpui_kit::base::motion::transition;
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{
    App, ElementId, IntoElement, ParentElement as _, RenderOnce, SharedString, Styled as _, Window,
    div,
};
use std::rc::Rc;

#[cfg(test)]
mod tests;

type ChangeHandler = Rc<dyn Fn(bool, &mut Window, &mut App)>;

#[derive(IntoElement)]
pub struct Toggle {
    id: SharedString,
    label: SharedString,
    checked: bool,
    disabled: bool,
    show_label: bool,
    command: Option<SharedString>,
    preview: Option<Interaction>,
    on_change: Option<ChangeHandler>,
}

impl Toggle {
    /// `id` is the automation id, a dotted path derived from data. `label`
    /// names the setting the switch changes: it is the switch's accessible
    /// name, and it is drawn after the track with [`Toggle::show_label`].
    pub fn new(id: impl Into<SharedString>, label: impl Into<SharedString>, checked: bool) -> Self {
        Self {
            id: id.into(),
            label: label.into(),
            checked,
            disabled: false,
            show_label: false,
            command: None,
            preview: None,
            on_change: None,
        }
    }

    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    /// Draws the setting's name after the track, as part of the control.
    pub fn show_label(mut self, show: bool) -> Self {
        self.show_label = show;
        self
    }

    /// The id of the command the switch runs, from the application's command table.
    pub fn command(mut self, command: impl Into<SharedString>) -> Self {
        self.command = Some(command.into());
        self
    }

    /// Asked with the value the switch is flipped to.
    pub fn on_change(mut self, handler: impl Fn(bool, &mut Window, &mut App) + 'static) -> Self {
        self.on_change = Some(Rc::new(handler));
        self
    }

    /// Draws the switch in a fixed pointer state, for the component gallery.
    pub fn preview(mut self, interaction: Interaction) -> Self {
        self.preview = Some(interaction);
        self
    }
}

impl RenderOnce for Toggle {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let colors = cx.theme().colors;
        let id = ElementId::Name(self.id.clone());
        let state = tracker(&id, window, cx);
        let interaction = self.preview.unwrap_or(*state.read(cx));
        let enabled = !self.disabled;
        let checked = self.checked;

        // The colours cross-fade while the thumb travels on a spring.
        let on = transition(
            (id.clone(), "on"),
            if checked { 1. } else { 0. },
            motion::state_color(),
            window,
            cx,
        );
        let thumb_on = transition(
            (id.clone(), "thumb-on"),
            if checked { 1. } else { 0. },
            motion::swap(),
            window,
            cx,
        );
        let travel = motion::spring(
            (id.clone(), "thumb"),
            if checked { 1. } else { 0. },
            motion::thumb(),
            window,
            cx,
        );
        let ladder = colors.state;
        let off_fill = Fill {
            rest: ladder.track,
            hover: ladder.track_hover,
            pressed: ladder.track_hover,
        };
        let off = colors.wash(off_fill.sample(&id, interaction, enabled, window, cx));
        let solid = transition(
            (id.clone(), "solid"),
            if !enabled {
                0.
            } else if interaction.is_pressed() {
                ladder.solid_pressed
            } else if interaction.hovered {
                ladder.solid_hover
            } else {
                0.
            },
            if interaction.hovered {
                motion::hover_in()
            } else {
                motion::hover_out()
            },
            window,
            cx,
        );
        let on_color = mix(colors.primary, colors.primary_ink, solid);
        let focus_handle = focus::handle(&id, window, cx);
        let ring_visible = focus::is_visible(&focus_handle, window);
        let ring = focus::ring(&id, ring_visible, radius::PILL, window, cx);
        let mut node = Node::new(self.id, Role::Switch, self.label.clone())
            .hovered(enabled && interaction.hovered)
            .pressed(enabled && interaction.is_pressed())
            .focus(&focus_handle, window)
            .checked(checked)
            .disabled(self.disabled);
        node.command = self.command;

        let track = div()
            .relative()
            .flex_none()
            .flex()
            .items_center()
            .w(WIDTH)
            .h(HEIGHT)
            .rounded(radius::PILL)
            .bg(mix(off, on_color, on))
            .child(
                div()
                    .ml(INSET + (WIDTH - THUMB - INSET * 2.) * travel)
                    .size(THUMB)
                    .rounded(radius::PILL)
                    .bg(mix(colors.thumb, colors.primary_ink, thumb_on))
                    .shadow(colors.lift()),
            )
            .child(ring);
        let (size, line) = text::BODY;
        let name = self.show_label.then(|| {
            div()
                .text_size(size)
                .line_height(line)
                .text_color(colors.text)
                .child(self.label.clone())
        });

        Switch::new(id)
            .checked(checked)
            .disabled(self.disabled)
            .accessibility_label(self.label)
            .track_focus(&focus_handle)
            .flex_none()
            .flex()
            .items_center()
            .gap(space::MD)
            .when(enabled, |control| {
                control.cursor_pointer().track_interaction(&state)
            })
            .when(!enabled, |control| {
                control.opacity(tokens::DISABLED_OPACITY)
            })
            .when_some(self.on_change, |control, handler| {
                control.on_change(move |next, _, window, cx| handler(next, window, cx))
            })
            .child(track)
            .children(name)
            .automation(node)
    }
}
