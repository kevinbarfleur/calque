//! The strip at the top of the window: which parts of it drag the window
//! and which belong to the app.
//!
//! Before a press, Windows asks the window what lies under it
//! (`WM_NCHITTEST`). GPUI answers with the first window-control area, in
//! paint order, under the app's pointer (`gpui-pre-windows`, `events.rs`,
//! `handle_hit_test_msg`), so a control drawn inside a drag area answers
//! `HTCAPTION`: a person's click on it starts a window move and never
//! reaches it (task-300). The title bar therefore marks only its empty space
//! as drag areas (its paddings, the gaps between its controls, the space
//! above and below each control, the title) and never draws a control inside
//! one. That is also why the panes' headers
//! do not use the toolkit's `TitleBar`, which wraps all its children in one
//! drag area.
//!
//! A press on a drag area goes to the system, which moves the window,
//! maximizes it on a double click and opens the system menu on a right
//! click. `e2e/scenarios/title-bar-hit-test.toml` checks every control and
//! the empty space between them.

use super::TITLE_BAR_HEIGHT;
use super::window_buttons::WindowButtons;
use gpui_kit::component::{GlobalState, window_corner_radii};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{
    AnyElement, App, Div, InteractiveElement, IntoElement, MouseButton, ParentElement as _, Pixels,
    RenderOnce, Styled as _, Window, WindowControlArea, div,
};
use ui::ActiveTheme as _;
use ui::tokens::space;

pub trait Drags: InteractiveElement + Sized {
    /// Marks the element as empty title-bar space: a press there drags the
    /// window, and never starts a text selection (the system's move loop
    /// swallows the release, so a started selection would follow the pointer).
    fn drags(self) -> Self;
}

impl<E: InteractiveElement> Drags for E {
    fn drags(self) -> Self {
        // GPUI still delivers the caption press to the app before the
        // system's move loop starts (`handle_nc_mouse_down_msg`).
        self.window_control_area(WindowControlArea::Drag)
            .on_mouse_down(MouseButton::Left, |_, _, cx| {
                GlobalState::suppress_text_selection(cx)
            })
    }
}

/// A fixed stretch of empty title-bar space, as wide as a padding or a gap.
pub fn drag(width: Pixels) -> Div {
    div().w(width).h_full().flex_none().drags()
}

pub trait InTitleBar: IntoElement + Sized {
    /// Places a control in the title bar, centred in its height, with empty
    /// space above and below it that drags the window. That space lies beside
    /// the control, never under it: maximized, the window has no resize band
    /// at its top, so a person throws the pointer at the screen's edge and
    /// drags from there, over a control too.
    fn in_title_bar(self) -> Div;
}

impl<E: IntoElement> InTitleBar for E {
    fn in_title_bar(self) -> Div {
        // A column stretches its children across: the spaces take the
        // control's width.
        let space = || div().flex_1().drags();
        div()
            .h_full()
            .flex_none()
            .flex()
            .flex_col()
            .child(space())
            .child(self)
            .child(space())
    }
}

/// A pane's header row: its content between two stretches of empty space,
/// and on the last pane the window's own buttons, flush with its edge.
#[derive(IntoElement)]
pub struct PaneHeader {
    content: AnyElement,
    last: bool,
}

impl PaneHeader {
    /// `content` must keep its controls outside its drag areas (see the module).
    pub fn new(content: impl IntoElement, last: bool) -> Self {
        Self {
            content: content.into_any_element(),
            last,
        }
    }
}

impl RenderOnce for PaneHeader {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let colors = cx.theme().colors;
        div()
            .h(TITLE_BAR_HEIGHT)
            .flex_none()
            .flex()
            .items_center()
            .border_b_1()
            .border_color(colors.hairline())
            .child(drag(space::LG))
            .child(self.content)
            .when(self.last, |row| {
                // Only the last header meets the window's rounded corner.
                let corner = window_corner_radii(window, cx).top_right;
                row.bg(colors.surface)
                    .rounded_tr(corner)
                    .child(WindowButtons)
            })
            .when(!self.last, |row| row.child(drag(space::MD)))
    }
}
