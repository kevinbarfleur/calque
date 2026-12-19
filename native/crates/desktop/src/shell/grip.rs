//! A resize handle: the sidebar's edge and the dock's top edge (MOT-08,
//! SH-23).
//!
//! A handle is a grip wider than the hairline it moves, centred on it, with
//! the resize cursor. Its line lights up while the pointer is anywhere over
//! the grip and for as long as it is dragged, wherever the pointer goes
//! meanwhile (D-012: the sidebar edge had the cursor and no line, and the
//! divider lit only with the pointer on its 2 px line). The line fades with
//! the hover timing of every other control.
//!
//! The caller places the grip and starts the drag on its press; the window
//! follows the pointer and ends the drag on the release (`Shell`). The grip
//! hides what lies beneath it from the pointer, the window's root included,
//! so a release over the grip itself, as in a plain click or the first click
//! of a double click, ends the drag here.

use super::Shell;
use gpui_kit::base::motion::transition;
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use ui::ActiveTheme as _;
use ui::Automation as _;
use ui::automation::{Automated, Node};
use ui::interaction::{TrackInteraction as _, tracker};
use ui::metrics::DIVIDER_GRIP;
use ui::motion;
use ui::tokens::stroke;

/// Which way the hairline a grip moves runs.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Edge {
    /// An upright edge, moved left and right: the sidebar's.
    Upright,
    /// A level edge, moved up and down: the dock's.
    Level,
}

/// A handle with the element id `id`, the automation `node` (the grip adds
/// its hover and its press), drawn as dragged while `dragged`, calling
/// `on_press` when the primary button goes down on it. Absolutely placed,
/// across the whole of its parent along its edge: the caller sets where.
pub(super) fn grip(
    id: &'static str,
    edge: Edge,
    node: Node,
    dragged: bool,
    on_press: impl Fn(&MouseDownEvent, &mut Window, &mut App) + 'static,
    window: &mut Window,
    cx: &mut Context<Shell>,
) -> Automated<Stateful<Div>> {
    let id = ElementId::Name(id.into());
    let pointer = tracker(&id, window, cx);
    let hovered = pointer.read(cx).hovered;
    let lit = hovered || dragged || node.states.focus_visible;
    let colors = cx.theme().colors;
    let strength = transition(
        (id.clone(), "line"),
        if lit { colors.state.plate_pressed } else { 0. },
        if lit {
            motion::hover_in()
        } else {
            motion::hover_out()
        },
        window,
        cx,
    );
    let upright = edge == Edge::Upright;
    div()
        .id(id)
        .absolute()
        .flex()
        .when(upright, |grip| {
            grip.top_0()
                .bottom_0()
                .w(DIVIDER_GRIP)
                .justify_center()
                .cursor_col_resize()
        })
        .when(!upright, |grip| {
            grip.left_0()
                .right_0()
                .h(DIVIDER_GRIP)
                .flex_col()
                .justify_center()
                .cursor_row_resize()
        })
        .track_interaction(&pointer)
        // Nothing beneath the grip is hit, the headers' drag areas included
        // (see `title_bar`).
        .occlude()
        .on_mouse_down(MouseButton::Left, move |event, window, cx| {
            on_press(event, window, cx);
            cx.stop_propagation();
        })
        .on_mouse_up(
            MouseButton::Left,
            cx.listener(|this, _: &MouseUpEvent, _, cx| this.end_resize(cx)),
        )
        .when(strength > 0. && upright, |grip| {
            grip.child(div().w(stroke::DIVIDER).h_full().bg(colors.wash(strength)))
        })
        .when(strength > 0. && !upright, |grip| {
            grip.child(div().h(stroke::DIVIDER).w_full().bg(colors.wash(strength)))
        })
        .automation(node.hovered(hovered).pressed(dragged))
}

impl Shell {
    /// Ends the drag of a handle, if one is dragged, and keeps the layout it
    /// left.
    pub(super) fn end_resize(&mut self, cx: &mut Context<Self>) {
        if let Some(resize) = self.resizing.take() {
            if resize == super::Resize::Sidebar {
                self.column.released();
            }
            self.persist(cx);
            cx.notify();
        }
    }
}
