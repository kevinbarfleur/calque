//! Pointer state for a control, and the animated fill derived from it.
//!
//! The toolkit can swap a style on hover, but only instantly. Tracking the
//! state here lets every control share the same timed response.

use crate::motion;
use crate::theme::ActiveTheme as _;
use gpui_kit::base::motion::transition;
use gpui_kit::{
    App, ElementId, Entity, InteractiveElement, MouseButton, SharedString,
    StatefulInteractiveElement, Window,
};
use std::rc::Rc;
use std::sync::Arc;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Interaction {
    pub hovered: bool,
    pub pressed: bool,
}

impl Interaction {
    pub const HOVERED: Self = Self {
        hovered: true,
        pressed: false,
    };
    pub const PRESSED: Self = Self {
        hovered: true,
        pressed: true,
    };

    /// A press only shows while the pointer is still over the control, so the
    /// person can see that releasing outside cancels it.
    pub fn is_pressed(self) -> bool {
        self.pressed && self.hovered
    }
}

/// An id scoped under a control's own id, for its parts and private state.
pub(crate) fn child_id(id: &ElementId, name: impl Into<SharedString>) -> ElementId {
    ElementId::NamedChild(Arc::new(id.clone()), name.into())
}

/// The pointer state kept for the control with this id.
pub fn tracker(id: &ElementId, window: &mut Window, cx: &mut App) -> Entity<Interaction> {
    window.use_keyed_state(child_id(id, "interaction"), cx, |_, _| {
        Interaction::default()
    })
}

fn update(state: &Entity<Interaction>, cx: &mut App, change: impl FnOnce(&mut Interaction)) {
    state.update(cx, |interaction, cx| {
        let before = *interaction;
        change(interaction);
        if *interaction != before {
            cx.notify();
        }
    });
}

/// Called when the pointer enters an element (`true`) and leaves it.
pub type OnHover = Rc<dyn Fn(bool, &mut Window, &mut App)>;

pub trait TrackInteraction: Sized {
    /// Records hover and press on this element into `state`.
    fn track_interaction(self, state: &Entity<Interaction>) -> Self {
        self.track_interaction_and(state, None)
    }

    /// Records hover and press into `state`, and tells `hover` too: an
    /// element hears its hover through one listener only.
    fn track_interaction_and(self, state: &Entity<Interaction>, hover: Option<OnHover>) -> Self;
}

impl<E: InteractiveElement + StatefulInteractiveElement> TrackInteraction for E {
    fn track_interaction_and(self, state: &Entity<Interaction>, then: Option<OnHover>) -> Self {
        let (hover, down, up, up_out) =
            (state.clone(), state.clone(), state.clone(), state.clone());
        self.on_hover(move |hovered, window, cx| {
            update(&hover, cx, |state| state.hovered = *hovered);
            if let Some(then) = &then {
                then(*hovered, window, cx);
            }
        })
        .on_mouse_down(MouseButton::Left, move |_, _, cx| {
            update(&down, cx, |state| state.pressed = true)
        })
        .on_mouse_up(MouseButton::Left, move |_, _, cx| {
            update(&up, cx, |state| state.pressed = false)
        })
        .on_mouse_up_out(MouseButton::Left, move |_, _, cx| {
            update(&up_out, cx, |state| state.pressed = false)
        })
    }
}

/// The three opacities a control moves between.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Fill {
    pub rest: f32,
    pub hover: f32,
    pub pressed: f32,
}

impl Fill {
    /// A control with no fill at rest, such as a list row or a quiet button.
    pub fn ghost(cx: &App) -> Self {
        let state = cx.theme().colors.state;
        Self {
            rest: 0.,
            hover: state.hover,
            pressed: state.pressed,
        }
    }

    /// A control that is a visible plate at rest.
    pub fn plate(cx: &App) -> Self {
        let state = cx.theme().colors.state;
        Self {
            rest: state.plate,
            hover: state.plate_hover,
            pressed: state.plate_pressed,
        }
    }

    /// A solid control: the amount it moves toward its label colour.
    pub fn solid(cx: &App) -> Self {
        let state = cx.theme().colors.state;
        Self {
            rest: 0.,
            hover: state.solid_hover,
            pressed: state.solid_pressed,
        }
    }

    /// A control whose fill does not answer the pointer.
    pub fn fixed(alpha: f32) -> Self {
        Self {
            rest: alpha,
            hover: alpha,
            pressed: alpha,
        }
    }

    /// The opacity to draw now, moving toward the state's target with the
    /// system's timing: quick in, slower out, immediate on press.
    pub fn sample(
        self,
        id: &ElementId,
        interaction: Interaction,
        enabled: bool,
        window: &mut Window,
        cx: &mut App,
    ) -> f32 {
        let (target, policy) = if !enabled {
            (self.rest, motion::hover_out())
        } else if interaction.is_pressed() {
            (self.pressed, motion::press_in())
        } else if interaction.hovered {
            (self.hover, motion::hover_in())
        } else {
            (self.rest, motion::hover_out())
        };
        transition((id.clone(), "fill"), target, policy, window, cx)
    }
}
