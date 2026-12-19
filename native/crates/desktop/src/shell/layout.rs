//! The layout at every size (F-037: SH-25, owner question 01 Q4, D-007).
//!
//! The window keeps its 760 px minimum, with no bottom tab bar and no
//! single-column layout (01 Q4, README default 12). Above that minimum three
//! rules hold the window together. Each is a step of the window's width, so
//! the layout changes only where a threshold is crossed, never on every
//! pixel of a resize (README, "Better than the original" 10).
//!
//! # The sidebar steps aside
//!
//! The sidebar takes its column only on a window of [`SIDEBAR_DOCKS_FROM`]
//! or more (01-gaps 4: "about 900 px"), and only while the main column keeps
//! its minimum beside it. Otherwise it floats: its column closes as if it
//! were collapsed, the toolbar shows the way back, and "Show sidebar" opens
//! it over the main column until a press lands outside it or it is hidden
//! again (`sidebar`). The person's own collapse is the store's flag; the
//! layout never writes it, so the sidebar docks again as they left it once
//! the window has room.
//!
//! # The main column keeps its minimum
//!
//! The main column is never narrower than [`PANE_MIN`] (01-gaps 4),
//! Hideout's minimum for a pane: the sidebar's edge stops where the main
//! column would fall under it.
//!
//! # The right panel steps aside
//!
//! The right panel (`panel`) shows only while the viewport keeps
//! [`PANE_MIN`] beside it; on a narrower main column the viewport and the
//! dock take the whole width, and the Outliner waits for room.
//!
//! The dock's height (`dock`) is kept within what the window's height
//! leaves the viewport.

#[cfg(test)]
mod tests;

use super::Shell;
use crate::metrics::{DOCK_MIN, RIGHT_PANEL, STATUS_BAR, VIEWPORT_MIN};
use gpui_kit::{Pixels, Size, Window, px};
use ui::metrics::{PANE_MIN, SIDEBAR_DOCKS_FROM, TITLE_BAR};
use ui::tokens::stroke;

/// The rules of the frame being drawn, from the window's size.
#[derive(Clone, Debug, PartialEq)]
pub struct Layout {
    /// The window's width.
    pub window: Pixels,
    /// The window's height.
    pub height: Pixels,
    /// The sidebar has no room for its column: it floats, when shown.
    pub floats: bool,
    /// The main column has room for the right panel beside the viewport.
    pub panel: bool,
}

impl Layout {
    /// The rules for a window of `size` and a sidebar `sidebar` wide.
    pub fn new(size: Size<Pixels>, sidebar: Pixels) -> Self {
        let window = size.width;
        let floats = window < SIDEBAR_DOCKS_FROM || docked_room(window) < sidebar;
        Self {
            window,
            height: size.height,
            floats,
            panel: true,
        }
    }

    /// The widest the docked sidebar may be: wider, the main column would
    /// fall under its minimum.
    pub fn sidebar_room(&self) -> Pixels {
        docked_room(self.window)
    }

    /// Whether the right panel shows beside the viewport.
    pub fn panel_shows(&self) -> bool {
        self.panel
    }

    /// The highest the dock may be: the viewport keeps its least height
    /// under the toolbar, above the status bar.
    pub fn dock_room(&self) -> Pixels {
        (self.height - TITLE_BAR - STATUS_BAR - VIEWPORT_MIN).max(DOCK_MIN)
    }

    /// Where the dock's top edge is when it is `height` high.
    pub fn dock_top(&self, height: Pixels) -> Pixels {
        self.height - STATUS_BAR - height
    }

    /// What `state.get` reports, under `layout`.
    pub fn state(&self, detail: Pixels) -> serde_json::Value {
        serde_json::json!({
            "window": self.window.as_f32(),
            "height": self.height.as_f32(),
            "sidebar": if self.floats { "floating" } else { "docked" },
            "detail_width": detail.as_f32(),
            "panel": self.panel,
            "thresholds": {
                "sidebar_docks_from": SIDEBAR_DOCKS_FROM.as_f32(),
                "detail_min": PANE_MIN.as_f32(),
                "right_panel": RIGHT_PANEL.as_f32(),
            },
        })
    }
}

/// The width a docked sidebar leaves the main column at its minimum, past
/// the hairline at its edge.
fn docked_room(window: Pixels) -> Pixels {
    window - stroke::HAIRLINE - PANE_MIN
}

/// Whether a main column `detail` wide holds the right panel beside a
/// viewport of its minimum width.
pub fn panel_fits(detail: Pixels) -> bool {
    detail - RIGHT_PANEL - stroke::HAIRLINE >= PANE_MIN
}

impl Shell {
    /// Measures the window for the frame that starts. Called first thing in
    /// each render: the sidebar's glide reads it.
    pub(super) fn measure_layout(&mut self, window: &Window) {
        self.layout = Layout::new(window.viewport_size(), self.column.width);
    }

    /// Decides whether the right panel shows, once the sidebar's glide has
    /// set the main column's width for this frame.
    pub(super) fn measure_panel(&mut self) {
        self.layout.panel = panel_fits(self.detail_width());
    }

    /// The width the main column takes in the frame being drawn, past the
    /// sidebar's column and the hairline at its edge.
    pub(super) fn detail_width(&self) -> Pixels {
        let column = self.column.glide;
        let edge = if column.drawn() {
            stroke::HAIRLINE
        } else {
            px(0.)
        };
        (self.layout.window - column.shown - edge).max(px(0.))
    }

    /// The viewport's width in the frame being drawn: the main column, less
    /// the right panel while it shows.
    pub(super) fn viewport_width(&self) -> Pixels {
        let detail = self.detail_width();
        if self.layout.panel_shows() {
            (detail - crate::metrics::RIGHT_PANEL).max(px(0.))
        } else {
            detail
        }
    }

    /// The layout in the control surface's state (`super::state`).
    pub(super) fn layout_state(&self) -> serde_json::Value {
        self.layout.state(self.detail_width())
    }
}
