//! What the window remembers between launches (SH-38): its layout and its
//! frame (`frame`).
//!
//! Every value is a key of the interface store (`store.rs`), whose file
//! lives in the profile (see `profile.rs`).
//!
//! The keys kept here are the sidebar's width and collapse, the dock's
//! height, whether it shows and its tab, the groups folded in the tree and
//! in the Outliner, the zones whose folders show, the window's frame and the
//! appearance, with Hideout's names, defaults and ranges where Hideout has
//! the same key, so the two products read the same file the same way. The
//! open item and the viewport's mode are the navigation's keys
//! (`crate::navigation`).

pub mod frame;
#[cfg(test)]
mod tests;

use crate::metrics::{DOCK_HEIGHT as DOCK_DEFAULT, DOCK_MAX, DOCK_MIN};
use crate::navigation::DockTab;
use crate::store::{self, Declared, Key};
use gpui_kit::App;

pub const SIDEBAR_WIDTH: Key<f32> =
    Key::new("sidebar_width", || ui::metrics::SIDEBAR_WIDTH.as_f32()).repaired(|width| {
        width.is_finite().then(|| {
            width.clamp(
                ui::metrics::SIDEBAR_MIN.as_f32(),
                ui::metrics::SIDEBAR_MAX.as_f32(),
            )
        })
    });
pub const SIDEBAR_COLLAPSED: Key<bool> = Key::new("sidebar_collapsed", || false);
/// The dock's height while it shows.
pub const DOCK_HEIGHT: Key<f32> =
    Key::new("dock_height", || DOCK_DEFAULT.as_f32()).repaired(|height| {
        height
            .is_finite()
            .then(|| height.clamp(DOCK_MIN.as_f32(), DOCK_MAX.as_f32()))
    });
/// Whether the dock shows its content, or only its tabs.
pub const DOCK_SHOWN: Key<bool> = Key::new("dock_shown", || true);
/// The dock's open tab.
pub const DOCK_TAB: Key<DockTab> = Key::new("dock_tab", DockTab::default);
/// The groups of the project tree the person folded, by key (`zones`,
/// `places`, `studies`, `library`).
pub const TREE_FOLDED: Key<Vec<String>> = Key::new("tree_folded", Vec::new);
/// The zones whose other folders the tree lists, by letter, lower case.
pub const ZONES_OPEN: Key<Vec<String>> = Key::new("tree_zones_open", Vec::new);
/// The Outliner's groups the person folded, by key (`trees`, `hedges`...).
pub const OUTLINER_FOLDED: Key<Vec<String>> = Key::new("outliner_folded", Vec::new);

/// Every key the window declares: the store checks each one when it reads
/// its file.
pub const KEYS: &[&dyn Declared] = &[
    &SIDEBAR_WIDTH,
    &SIDEBAR_COLLAPSED,
    &DOCK_HEIGHT,
    &DOCK_SHOWN,
    &DOCK_TAB,
    &TREE_FOLDED,
    &ZONES_OPEN,
    &OUTLINER_FOLDED,
    &crate::navigation::OPEN_ITEM,
    &crate::navigation::VIEWPORT,
    &frame::WINDOW_FRAMES,
    &crate::appearance::PREFERENCE,
];

/// The window's layout, as the shell applies it.
#[derive(Clone, Debug, PartialEq)]
pub struct WindowState {
    pub sidebar_width: f32,
    pub dock_height: f32,
}

impl Default for WindowState {
    fn default() -> Self {
        Self {
            sidebar_width: SIDEBAR_WIDTH.default_value(),
            dock_height: DOCK_HEIGHT.default_value(),
        }
    }
}

impl WindowState {
    /// The layout the store holds.
    pub fn load(cx: &App) -> Self {
        Self {
            sidebar_width: store::get(&SIDEBAR_WIDTH, cx),
            dock_height: store::get(&DOCK_HEIGHT, cx),
        }
    }

    /// Hands the layout to the store, which writes it after its delay, off
    /// the interface thread.
    pub fn save(&self, cx: &mut App) {
        store::set(&SIDEBAR_WIDTH, self.sidebar_width, cx);
        store::set(&DOCK_HEIGHT, self.dock_height, cx);
    }
}
