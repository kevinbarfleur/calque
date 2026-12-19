//! The window's own buttons at the end of the title bar: minimize, maximize
//! (restore once maximized) and close.
//!
//! The toolkit's title bar draws them without automation nodes, and the
//! window draws its own title bar anyway (see `title_bar`), so these are
//! drawn here with the toolkit's look and the platform's behaviour; their
//! glyphs go through the design system's pipeline ([`Glyph::WINDOW`]). On
//! Windows each one is a window control area, so the system handles a press
//! on it (`HTMINBUTTON`, `HTMAXBUTTON`, `HTCLOSE`, which snap layouts need);
//! each also occludes whatever lies beneath it, so no drag area painted
//! before it can win the platform's hit test.
//!
//! The control surface reads them as `titlebar.minimize`, `titlebar.maximize`
//! and `titlebar.close`; a click through it reaches the element only, never
//! the system, so scripts use the `window.*` methods to act on the window.

use gpui_kit::component::{ActiveTheme as _, window_corner_radii};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{
    App, Hsla, InteractiveElement as _, IntoElement, ParentElement as _, Pixels, RenderOnce,
    SharedString, StatefulInteractiveElement as _, Styled as _, Window, WindowControlArea, div, px,
};
use ui::automation::{Automation as _, Node, Role};
use ui::interaction::{TrackInteraction as _, tracker};
use ui::{Glyph, IconName};

/// The width of each button: the title bar's height, as the toolkit draws them.
const BUTTON_WIDTH: Pixels = ui::metrics::TITLE_BAR;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Kind {
    Minimize,
    Maximize,
    Restore,
    Close,
}

impl Kind {
    fn id(self) -> &'static str {
        match self {
            Self::Minimize => "titlebar.minimize",
            // One id for the toggle, whatever it shows.
            Self::Maximize | Self::Restore => "titlebar.maximize",
            Self::Close => "titlebar.close",
        }
    }

    fn label(self) -> &'static str {
        match self {
            Self::Minimize => "Minimize",
            Self::Maximize => "Maximize",
            Self::Restore => "Restore",
            Self::Close => "Close",
        }
    }

    fn icon(self) -> IconName {
        match self {
            Self::Minimize => IconName::WindowMinimize,
            Self::Maximize => IconName::WindowMaximize,
            Self::Restore => IconName::WindowRestore,
            Self::Close => IconName::WindowClose,
        }
    }

    fn area(self) -> WindowControlArea {
        match self {
            Self::Minimize => WindowControlArea::Min,
            Self::Maximize | Self::Restore => WindowControlArea::Max,
            Self::Close => WindowControlArea::Close,
        }
    }
}

/// The three buttons, flush with the window's right edge.
#[derive(IntoElement)]
pub struct WindowButtons;

impl RenderOnce for WindowButtons {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        // The system draws its own buttons on macOS.
        if cfg!(target_os = "macos") {
            return div().into_any_element();
        }
        let maximize = if window.is_maximized() {
            Kind::Restore
        } else {
            Kind::Maximize
        };
        // Only the close button meets the window's rounded corner.
        let corner = window_corner_radii(window, cx).top_right;
        div()
            .flex()
            .flex_none()
            .h_full()
            .items_center()
            .child(button(Kind::Minimize, px(0.), window, cx))
            .child(button(maximize, px(0.), window, cx))
            .child(button(Kind::Close, corner, window, cx))
            .into_any_element()
    }
}

fn button(kind: Kind, corner: Pixels, window: &mut Window, cx: &mut App) -> impl IntoElement {
    let theme = cx.theme();
    let (hover_bg, hover_fg, active_bg): (Hsla, Hsla, Hsla) = if kind == Kind::Close {
        (theme.danger, theme.danger_foreground, theme.danger_active)
    } else {
        (
            theme.secondary_hover,
            theme.secondary_foreground,
            theme.secondary_active,
        )
    };
    let foreground = theme.foreground;
    let id = SharedString::from(kind.id());
    let state = tracker(&gpui_kit::ElementId::Name(id.clone()), window, cx);
    let interaction = *state.read(cx);
    let node = Node::new(id.clone(), Role::IconButton, kind.label())
        .hovered(interaction.hovered)
        .pressed(interaction.is_pressed());
    // The glyph takes its colour when it is drawn, so it follows the
    // tracked pointer rather than the hover style.
    let ink = if interaction.hovered {
        hover_fg
    } else {
        foreground
    };

    div()
        .id(id)
        .flex()
        .w(BUTTON_WIDTH)
        .h_full()
        .flex_shrink_0()
        .justify_center()
        .items_center()
        .rounded_tr(corner)
        .hover(move |style| style.bg(hover_bg))
        .active(move |style| style.bg(active_bg))
        .track_interaction(&state)
        .occlude()
        .when(cfg!(target_os = "windows"), |button| {
            button.window_control_area(kind.area())
        })
        .when(cfg!(target_os = "linux"), |button| {
            button.on_click(move |_, window, cx| {
                cx.stop_propagation();
                match kind {
                    Kind::Minimize => window.minimize_window(),
                    Kind::Maximize | Kind::Restore => window.zoom_window(),
                    Kind::Close => window.remove_window(),
                }
            })
        })
        .child(Glyph::WINDOW.icon(kind.icon(), ink))
        .automation(node)
}

#[cfg(test)]
mod tests {
    use super::Kind;

    #[test]
    fn ids_and_labels() {
        assert_eq!(Kind::Maximize.id(), Kind::Restore.id());
        assert_eq!(Kind::Restore.label(), "Restore");
        for kind in [Kind::Minimize, Kind::Maximize, Kind::Close] {
            assert!(kind.id().starts_with("titlebar."));
        }
    }
}
