//! Keyboard focus, shown as a ring around the focused control.
//!
//! The ring is a separate layer outside the control's bounds. It takes no room
//! in the layout, so focus never shifts a neighbour, and it stays a true ring
//! over a translucent control. It only appears for keyboard focus: a click
//! does not leave a ring behind.

use crate::interaction::child_id;
use crate::motion;
use crate::theme::ActiveTheme as _;
use crate::tokens;
use gpui_kit::base::motion::transition;
use gpui_kit::{App, ElementId, FocusHandle, Hsla, IntoElement, Pixels, Styled as _, Window, div};

/// The focus handle kept for the control with this id.
pub(crate) fn handle(id: &ElementId, window: &mut Window, cx: &mut App) -> FocusHandle {
    window
        .use_keyed_state(child_id(id, "focus"), cx, |_, cx| cx.focus_handle())
        .read(cx)
        .clone()
}

/// Whether the control holds focus that was reached with the keyboard.
pub(crate) fn is_visible(handle: &FocusHandle, window: &Window) -> bool {
    handle.is_focused(window) && window.last_input_was_keyboard()
}

/// The ring layer for a control with the given corner radius. Add it as a
/// child of the control, which must be positioned.
pub(crate) fn ring(
    id: &ElementId,
    visible: bool,
    corner: Pixels,
    window: &mut Window,
    cx: &mut App,
) -> impl IntoElement + use<> {
    let opacity = transition(
        (id.clone(), "focus-ring"),
        if visible { 1. } else { 0. },
        motion::focus(),
        window,
        cx,
    );
    let color = cx.theme().colors.focus_ring;
    let width = tokens::FOCUS_RING;
    div()
        .absolute()
        .top(-width)
        .bottom(-width)
        .left(-width)
        .right(-width)
        .rounded(corner + width)
        .border(width)
        .border_color(Hsla {
            a: color.a * opacity,
            ..color
        })
}
