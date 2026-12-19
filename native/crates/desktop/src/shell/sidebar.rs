//! The sidebar column: its width, its edge, and its collapse (F-036).
//!
//! # Collapse
//!
//! The flag is the store's `sidebar_collapsed` key (`crate::state`), so it
//! is remembered across launches, which the reference does on the web only
//! (SH-20). Every way to change it, the sidebar's hide button, the "Show
//! sidebar" button, the chord, the palette and the control surface, runs
//! `sidebar.toggle` and ends in [`Shell::toggle_sidebar`]; the shell also
//! observes the key, so a change made elsewhere redraws the window. One flag
//! serves the whole window, as one serves every section of the reference.
//!
//! # Glide
//!
//! The width the column takes follows the glide spring (`ui::motion::glide`,
//! about 240 ms; README conflict C8) between the sidebar's width and nothing.
//! The sidebar keeps its own width inside the column and slides out to the
//! left (MOT-02), while the detail, which takes the rest of the window,
//! reflows on every frame: what the reference glides on its own (MOT-01)
//! moves with it, without measuring anything. A toggle during the glide
//! turns the spring around from where the column is, at its speed; under
//! reduced motion the column takes its place at once. A collapsed sidebar is
//! not drawn at all, so nothing in it takes the pointer or the keyboard.
//!
//! [`Glide`] is where the column stands in the frame being drawn; the layout
//! at every width (F-037) and the collapsed bar read it.
//!
//! # Floating
//!
//! When the window has no room for the column (`layout`), the column closes
//! whatever the flag says, and the flag is left as the person set it. The
//! way to the sidebar is then the collapsed bar, and every way to toggle it
//! opens and closes it over the detail instead: at its own width, from the
//! left edge, on the overlay fill with a popover's shadow, sliding in and
//! out on the same glide. It hides what lies beneath it from the pointer,
//! the detail's title bar included. It closes when a press lands on the
//! section's detail, when it is hidden, and at once when the window gives
//! the column room again, which then takes the sidebar where the flag puts
//! it. As Hideout's closes when a chat opens from it, it closes when an
//! item of the project tree opens from it.
//!
//! # Collapsed bar
//!
//! While the sidebar is away, the toolbar starts with the way back, "Show
//! sidebar" (SH-22, SH-27). Hideout's bar also holds New chat and its
//! section strip; the editor has neither. The bar opens as the sidebar
//! leaves: its width and its opacity follow the glide.
//!
//! # Edge
//!
//! The sidebar's edge is a resize handle like the split divider (`grip`):
//! the resize cursor, a line under the pointer and while dragged (D-012),
//! and a double click back to the default width. The width is kept within
//! the reference's bounds (SH-23) and remembered, which the reference never
//! does.
//!
//! # Keyboard
//!
//! A collapse that takes the control holding the keyboard away gives the
//! keyboard to the window, as the focus watch does for any control that
//! leaves (`focus`). Hideout gives it to the focused pane's message box
//! first; the shell has none.
//!
//! The sidebar opened over the detail takes the keyboard, as a popover does:
//! Tab moves through its controls and the window's chords still work. It
//! remembers what had the keyboard before, by its automation id, and gives
//! it back when it closes while it still holds the keyboard; Escape closes
//! it (`sidebar.close`, in the sidebar's own key context). Gone in the
//! meantime, the keyboard goes to the window. A close that put the keyboard
//! somewhere itself, such as a press on a control, keeps it there.

use super::grip::{self, Edge};
use super::title_bar::{self, InTitleBar as _};
use super::{Resize, Shell};
use crate::commands::{Command, FLOATING_SIDEBAR_CONTEXT, Invocation, Runs as _};
use crate::state::SIDEBAR_COLLAPSED;
use crate::store;
use gpui_kit::*;
use ui::automation::{Node, Role};
use ui::metrics::{DIVIDER_GRIP, SIDEBAR_MAX, SIDEBAR_MIN};
use ui::tokens::space;
use ui::{ActiveTheme as _, Automation as _, ControlSize, Elevation, IconButton, IconName, motion};

/// The key of the glide's spring among the window's motion state.
const GLIDE: &str = "sidebar.glide";
/// The key of the floating sidebar's spring.
const FLOAT: &str = "sidebar.float";
/// The automation id of the floating sidebar.
pub const OVERLAY: &str = "sidebar.overlay";

/// Whether the person collapsed the sidebar: the store's flag.
pub fn collapsed(cx: &App) -> bool {
    store::get(&SIDEBAR_COLLAPSED, cx)
}

/// A width the pointer asks for, brought within the sidebar's bounds.
pub fn clamp_width(width: Pixels) -> Pixels {
    width.clamp(SIDEBAR_MIN, SIDEBAR_MAX)
}

/// The width the column heads for.
pub fn target(width: Pixels, collapsed: bool) -> Pixels {
    if collapsed { px(0.) } else { width }
}

/// Where the sidebar column stands in the frame being drawn.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Glide {
    /// The sidebar's own width.
    pub width: Pixels,
    /// The width the column takes now.
    pub shown: Pixels,
    /// Where it is heading: away, or back.
    pub collapsed: bool,
}

impl Glide {
    /// At rest where the flag puts it, as at launch.
    pub fn at_rest(width: Pixels, collapsed: bool) -> Self {
        Self {
            width,
            shown: target(width, collapsed),
            collapsed,
        }
    }

    /// Whether any of the sidebar shows.
    pub fn drawn(self) -> bool {
        self.shown > px(0.)
    }

    /// How far the sidebar has gone, from 0 (all of it shows) to 1 (none).
    pub fn progress(self) -> f32 {
        if self.width <= px(0.) {
            return 1.;
        }
        (1. - self.shown / self.width).clamp(0., 1.)
    }

    /// Where the sidebar's content starts, left of the column by what is
    /// hidden: it slides rather than squeezes.
    pub fn offset(self) -> Pixels {
        (self.shown - self.width).min(px(0.))
    }

    /// The width the sidebar's content is laid out at. A width that glides
    /// down, after a reset, lays the content out at the width it passes.
    pub fn content_width(self) -> Pixels {
        self.shown.max(self.width)
    }

    /// Whether the edge can be grabbed: the sidebar shows, or is on its way.
    pub fn grabbable(self) -> bool {
        !self.collapsed && self.drawn()
    }
}

/// The sidebar column's state in the shell.
pub struct Column {
    /// The sidebar's width when it shows, remembered.
    pub width: Pixels,
    /// Where the column stands in the frame being drawn.
    pub glide: Glide,
    /// Where the floating sidebar stands in the frame being drawn.
    pub float: Glide,
    /// The person opened the sidebar over the detail, while it floats.
    pub open_over: bool,
    /// What holds the keyboard in the sidebar open over the detail.
    pub(super) float_focus: FocusHandle,
    /// The automation id of what had the keyboard when the sidebar opened
    /// over the detail; `None` for the window itself.
    return_to: Option<SharedString>,
    /// The width a drag of the edge left, until the next frame takes it.
    released: Option<Pixels>,
    /// The header's own state: the list's scroll, which its fade follows,
    /// and the settings its gear opens (`sidebar_header`).
    pub(super) header: super::sidebar_header::Header,
    /// Redraws the window when the flag changes elsewhere.
    _collapsed: Subscription,
}

impl Column {
    pub fn new(width: f32, cx: &mut Context<Shell>) -> Self {
        let width = clamp_width(px(width));
        Self {
            width,
            // A launch shows the sidebar where it was left, without a glide.
            glide: Glide::at_rest(width, collapsed(cx)),
            float: Glide::at_rest(width, true),
            open_over: false,
            float_focus: cx.focus_handle(),
            return_to: None,
            released: None,
            header: Default::default(),
            _collapsed: store::observe(&SIDEBAR_COLLAPSED, cx, |_, _, cx| cx.notify()),
        }
    }

    /// The edge was let go. The pointer may have moved again after the last
    /// frame was drawn: the next frame takes that width at once too, rather
    /// than gliding the last pixels of the drag.
    pub fn released(&mut self) {
        self.released = Some(self.width);
    }
}

/// The width of the collapsed bar: "Show sidebar" and a gap after it.
pub(super) fn bar_width() -> Pixels {
    ControlSize::Medium.height() + space::MD
}

impl Shell {
    /// Whether the sidebar shows, or is on its way: in its column, or over
    /// the detail while it floats.
    pub(super) fn sidebar_shows(&self, cx: &App) -> bool {
        if self.layout.floats {
            self.column.open_over
        } else {
            !collapsed(cx)
        }
    }

    /// Hides the sidebar, or shows it: in its column, or over the detail
    /// while the window has no room for the column.
    pub(super) fn toggle_sidebar(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.resizing == Some(Resize::Sidebar) {
            self.resizing = None;
        }
        if self.layout.floats {
            if self.column.open_over {
                self.close_floating_sidebar(window, cx);
            } else {
                self.open_floating_sidebar(window, cx);
            }
            return;
        }
        let hide = !collapsed(cx);
        if hide {
            self.keyboard_out_of_the_sidebar(window, cx);
        }
        store::set(&SIDEBAR_COLLAPSED, hide, cx);
        cx.notify();
    }

    /// Opens the sidebar over the detail with the keyboard, remembering what
    /// had it.
    fn open_floating_sidebar(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.column.return_to = keyboard_node(window, cx);
        self.column.open_over = true;
        // Taken once the sidebar is drawn, as the toolkit gives a handle
        // focused before its first frame.
        window.focus(&self.column.float_focus, cx);
        cx.notify();
    }

    /// Closes the sidebar open over the detail, if it is, and gives the
    /// keyboard back where it was when it opened, if the sidebar still
    /// holds it.
    pub(super) fn close_floating_sidebar(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if !self.column.open_over {
            return;
        }
        let back = self.column.return_to.take();
        if self.column.float_focus.contains_focused(window, cx) {
            let target = match back {
                // The window itself had it.
                None => Some(self.focus.clone()),
                Some(id) => ui::automation::focus_handle(window, &id),
            }
            .unwrap_or_else(|| self.focus.clone());
            window.focus(&target, cx);
        }
        self.column.open_over = false;
        cx.notify();
    }

    /// Gives the keyboard to the window when a control of the sidebar has
    /// it: at once, before the sidebar has finished leaving.
    fn keyboard_out_of_the_sidebar(&self, window: &mut Window, cx: &mut Context<Self>) {
        if sidebar_has_keyboard(window, cx) {
            window.focus(&self.focus, cx);
        }
    }

    /// Moves the column, and the floating sidebar, one frame along their
    /// glides. Called as each frame of the window starts, once the layout
    /// is measured and before anything reads [`Column::glide`].
    pub(super) fn glide_sidebar(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let floats = self.layout.floats;
        // The layout closes the column without touching the person's flag.
        let away = collapsed(cx) || floats;
        let width = self.column.width;
        let target = target(width, away);
        let spring = motion::glide();
        let released = self.column.released.take();
        let shown = if self.resizing == Some(Resize::Sidebar) || released == Some(target) {
            // The edge follows the pointer: the spring adopts each width at
            // once, and travels again from the last one once released.
            gpui_kit::base::motion::spring(GLIDE, target, spring.with_travel(false), window, cx)
        } else {
            motion::spring(GLIDE, target, spring, window, cx)
        };
        self.column.glide = Glide {
            width,
            shown: shown.max(px(0.)),
            collapsed: away,
        };

        // A window that has room again takes the floating sidebar away at
        // once: the column comes back in its place. The focus watch gives
        // the keyboard a place if it was in the sidebar (`focus`).
        if !floats {
            self.column.open_over = false;
            self.column.return_to = None;
        }
        let open = floats && self.column.open_over;
        let over = self::target(width, !open);
        let float = if floats {
            motion::spring(FLOAT, over, motion::glide(), window, cx)
        } else {
            let at_once = motion::glide().with_travel(false);
            gpui_kit::base::motion::spring(FLOAT, over, at_once, window, cx)
        };
        self.column.float = Glide {
            width,
            shown: float.max(px(0.)),
            collapsed: !open,
        };
    }

    /// The sidebar floating over the detail, while any of it shows. Drawn
    /// once the column has gone, so the window never draws two sidebars.
    pub(super) fn floating_sidebar(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        let float = self.column.float;
        if !float.drawn() || self.column.glide.drawn() {
            return None;
        }
        let colors = cx.theme().colors;
        Some(
            div()
                .absolute()
                .top_0()
                .bottom_0()
                .left_0()
                .w(float.shown)
                .overflow_hidden()
                // Nothing beneath takes the pointer, the detail's title bar
                // included (see `title_bar`).
                .occlude()
                .bg(colors.overlay)
                .border_r_1()
                .border_color(colors.hairline())
                .shadow(colors.shadow(Elevation::Popover))
                // It holds the keyboard while open, and Escape closes it.
                .track_focus(&self.column.float_focus)
                .key_context(FLOATING_SIDEBAR_CONTEXT)
                .child(
                    div()
                        .absolute()
                        .top_0()
                        .bottom_0()
                        .left(float.offset())
                        .w(float.content_width())
                        .child(self.sidebar(cx)),
                )
                .automation(Node::new(OVERLAY, Role::Region, "Sidebar over the detail"))
                .into_any_element(),
        )
    }

    /// The column holding the sidebar, while any of it shows.
    pub(super) fn sidebar_column(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        let glide = self.column.glide;
        glide.drawn().then(|| {
            div()
                .relative()
                .h_full()
                .flex_none()
                .w(glide.shown)
                .overflow_hidden()
                .child(
                    div()
                        .absolute()
                        .top_0()
                        .bottom_0()
                        .left(glide.offset())
                        .w(glide.content_width())
                        .child(self.sidebar(cx)),
                )
                .into_any_element()
        })
    }

    /// The sidebar's edge, dragged to resize it; a double click restores
    /// its width.
    pub(super) fn sidebar_edge(
        &self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        let glide = self.column.glide;
        if !glide.grabbable() {
            return None;
        }
        let node = Node::new("sidebar.edge", Role::Splitter, "Resize the sidebar")
            .value(format!("{:.0}", self.column.width.as_f32()))
            .command(Command::SidebarResetWidth.id());
        let press = cx.listener(|this, event: &MouseDownEvent, window, cx| {
            if event.click_count >= 2 {
                let _ = this.run(Invocation::new(Command::SidebarResetWidth), window, cx);
            } else {
                this.resizing = Some(Resize::Sidebar);
            }
            cx.notify();
        });
        let dragged = self.resizing == Some(Resize::Sidebar);
        Some(
            grip::grip(
                "sidebar-edge",
                Edge::Upright,
                node,
                dragged,
                press,
                window,
                cx,
            )
            .left(glide.shown - DIVIDER_GRIP / 2.)
            .into_any_element(),
        )
    }

    /// The sidebar header's button that hides it.
    pub(super) fn hide_sidebar_button(&self, cx: &mut Context<Self>) -> impl IntoElement {
        IconButton::new("sidebar.hide", IconName::PanelLeft, "Hide sidebar")
            .size(ControlSize::Medium)
            .runs(Command::SidebarToggle, cx)
            .on_click(cx.listener(|this, _, window, cx| {
                let _ = this.run(Invocation::new(Command::SidebarToggle), window, cx);
            }))
            .in_title_bar()
    }

    /// The share of the collapsed bar that shows: it opens as the column
    /// leaves.
    pub(super) fn bar_progress(&self) -> f32 {
        self.column.glide.progress()
    }

    /// The collapsed bar at the start of the toolbar: the way back to the
    /// sidebar. Hideout's first pane's header holds it too.
    pub(super) fn collapsed_bar(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        let progress = self.bar_progress();
        if progress <= 0. {
            return None;
        }
        let width = bar_width();
        Some(
            div()
                .h_full()
                .flex_none()
                .w(width * progress)
                .overflow_hidden()
                .opacity(progress)
                .flex()
                .items_center()
                .child(
                    IconButton::new("toolbar.sidebar", IconName::PanelLeft, "Show sidebar")
                        .size(ControlSize::Medium)
                        .runs(Command::SidebarToggle, cx)
                        .on_click(cx.listener(|this, _, window, cx| {
                            let _ = this.run(Invocation::new(Command::SidebarToggle), window, cx);
                        }))
                        .in_title_bar(),
                )
                .child(title_bar::drag(space::MD))
                // The bar serves the window, not the main column whose
                // header holds it: a press on it does not reach the column,
                // whose press would put away the sidebar it brings back
                // (F-037).
                .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                .automation(Node::new("toolbar.bar", Role::Region, "Sidebar hidden"))
                .into_any_element(),
        )
    }
}

/// The automation id of the element holding the keyboard, as the last frame
/// drew it; `None` when the window itself, or an element without a node,
/// holds it.
fn keyboard_node(window: &Window, cx: &App) -> Option<SharedString> {
    window.focused(cx)?;
    ui::automation::snapshot(window)
        .nodes
        .into_iter()
        .find(|node| node.states.focused)
        .map(|node| node.id.clone())
}

/// Whether the control holding the keyboard is in the sidebar, as the last
/// frame drew it.
fn sidebar_has_keyboard(window: &Window, cx: &App) -> bool {
    let Some(focused) = window.focused(cx) else {
        return false;
    };
    ui::automation::snapshot(window)
        .subtree("sidebar")
        .iter()
        .any(|node| {
            ui::automation::focus_handle(window, &node.id).is_some_and(|handle| handle == focused)
        })
}

#[cfg(test)]
mod tests;
