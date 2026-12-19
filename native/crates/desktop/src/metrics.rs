//! The editor's own measures: the parts of the window Hideout does not have
//! (the right panel, the dock, the status bar, the viewport's overlays and
//! the overview's cards), taken from the mockups' kit (`docs/mockups/kit.py`,
//! in logical pixels).
//!
//! Like `ui::metrics`, this is a token source: the `styling_sources` rule
//! lets a literal be written here and nowhere else in the views. Everything
//! the design system already measures (spacing, type, radii, controls,
//! the title bar and the sidebar) still comes from the `ui` crate.

use gpui_kit::{Pixels, px};

/// The main column's width from which Render, Walk and Stop show their
/// words; narrower, they are icons with their word in the tooltip.
pub const TOOLBAR_WORDS: Pixels = px(880.);
/// The main column's width from which the toolbar shows the open scene's
/// style; narrower, the inspector's Style tab still names it.
pub const TOOLBAR_STYLE: Pixels = px(640.);

/// Under this width of the viewport, the board's pickers leave the top
/// row to the mode switch and float under it.
pub const BOARD_PICKERS_BESIDE: Pixels = px(880.);
/// The room the mode switch takes at the viewport's top, its margin
/// included, when the pickers float under it.
pub const MODE_SWITCH_ROOM: Pixels = px(44.);

/// The dock's width from which the Activity filters show their counts.
pub const DOCK_FILTER_COUNTS: Pixels = px(560.);

/// The status bar along the window's bottom edge (kit: `H - STATUS`).
pub const STATUS_BAR: Pixels = px(28.);

/// The right panel's width (kit: `W - RP`).
pub const RIGHT_PANEL: Pixels = px(368.);

/// The dock's height when nothing is remembered (kit: the board's dock, 336).
pub const DOCK_HEIGHT: Pixels = px(336.);
/// The least the dock is dragged to.
pub const DOCK_MIN: Pixels = px(120.);
/// The most a remembered height reads as; the window's room limits it further.
pub const DOCK_MAX: Pixels = px(2000.);
/// The dock's band of tabs, which stays while its content is hidden.
pub const DOCK_TABS: Pixels = px(44.);
/// What the viewport keeps above the dock at the least.
pub const VIEWPORT_MIN: Pixels = px(200.);

/// A thumbnail of the board's grid (kit: 58 by 33, at the render's 16:9).
pub const THUMB: (Pixels, Pixels) = (px(64.), px(36.));

/// A render's thumbnail on its line of the Activity feed (kit: 42 by 24).
pub const FEED_THUMB: (Pixels, Pixels) = (px(40.), px(22.));
/// The feed's column of clock times, wide enough for "12:59 PM" in the
/// monospace face.
pub const FEED_TIME: Pixels = px(64.);

/// The column of a change's id on its line of the Changes tab, wide enough
/// for "c99" in the monospace face.
pub const CHANGE_ID: Pixels = px(32.);

/// The labels' column of the inspector's fields (kit: 92).
pub const FIELD_LABEL: Pixels = px(92.);

/// An overview card: its least width, and its picture's height (kit: 292
/// by 154 on a 908 wide row of three).
pub const CARD_MIN: Pixels = px(264.);
pub const CARD_PICTURE: Pixels = px(154.);

/// The Deliverables page (`docs/mockups/views/deliverables.png`): the list's
/// width, and its width when the detail would fall under its least width;
/// the detail's least width, under which the right column's sections go
/// into the detail; a row's featured capture.
pub const DELIVERABLES_LIST: Pixels = px(392.);
pub const DELIVERABLES_LIST_NARROW: Pixels = px(300.);
pub const DELIVERABLE_DETAIL_MIN: Pixels = px(560.);
pub const DELIVERABLE_PICTURE: (Pixels, Pixels) = (px(112.), px(63.));
/// The overview page's widest content.
pub const OVERVIEW_MAX: Pixels = px(1180.);

/// The Map (`shell::map`): the plan of a study's scene seen from above.
pub mod map {
    use gpui_kit::{Hsla, Pixels, hsla, px};

    /// The room left around the plan in the viewport.
    pub const MARGIN: Pixels = px(48.);
    /// A cell of the ground overlaps its neighbours by this much: no seam.
    pub const SEAM: Pixels = px(0.5);
    /// The ground's colours are muted toward a dark grey by this share, as
    /// the core's image of the plan does, so the entities read over the
    /// fields.
    pub const MUTE: f32 = 0.55;
    pub const MUTE_GREY: f32 = 0.16;
    /// What the viewport shows around the plan.
    pub fn backdrop() -> Hsla {
        hsla(0., 0., 0.11, 1.)
    }
    /// The 10 m grid's lines.
    pub const GRID_LINE: Pixels = px(1.);
    pub fn grid() -> Hsla {
        hsla(0., 0., 1., 0.10)
    }
    /// The smallest a disc or a line is drawn, however far the plan is.
    pub const MIN_RADIUS: Pixels = px(2.);
    pub const MIN_LINE: Pixels = px(1.5);
    /// An entity's outline, and how much a hidden entity shows.
    pub const EDGE: Pixels = px(1.);
    pub fn edge() -> Hsla {
        hsla(0., 0., 0., 0.45)
    }
    pub const HIDDEN: f32 = 0.35;
    /// A mountain's foot is its outline only.
    pub const MOUNTAIN: Pixels = px(2.);
    pub const MOUNTAIN_OPACITY: f32 = 0.6;
    /// A view's cone, white in either theme as the map is dark in both: its
    /// fill and its edges.
    pub fn cone() -> Hsla {
        hsla(0., 0., 1., 1.)
    }
    pub const CONE_FILL: f32 = 0.10;
    /// The route the built place measured: footsteps, light dots ringed
    /// dark, which read over the routes' warm and pale lines.
    pub const STEP: Pixels = px(2.2);
    pub const STEP_EDGE: Pixels = px(0.8);
    pub fn step() -> Hsla {
        hsla(0., 0., 0.97, 1.)
    }
    pub fn step_edge() -> Hsla {
        hsla(0., 0., 0.08, 0.9)
    }
    /// A zone's station not built yet: an empty cone and eye in amber, as
    /// the walker, since the game does not have it.
    pub fn unbuilt() -> Hsla {
        walker()
    }
    pub const CONE_EDGE: f32 = 0.55;
    /// A view's eye and a lamp's foot.
    pub const EYE: Pixels = px(4.5);
    pub const LAMP: Pixels = px(3.5);
    pub fn eye() -> Hsla {
        hsla(0., 0., 1., 1.)
    }
    pub fn eye_edge() -> Hsla {
        hsla(0., 0., 0., 0.8)
    }
    /// The selected entity's ring, in the accent, and its gap.
    pub const SELECTION: Pixels = px(2.);
    pub const SELECTION_GAP: Pixels = px(3.);
    pub const SELECTION_OUTLINE: Pixels = px(2.5);
    /// A name on the plan: its size, its plate, and where it sits from the
    /// building's centre or the view's eye.
    pub const LABEL: Pixels = px(11.);
    pub const LABEL_PAD: Pixels = px(4.);
    pub const LABEL_HEIGHT: Pixels = px(17.);
    pub const LABEL_RADIUS: Pixels = px(4.);
    /// The room between a name and the one it moved down past.
    pub const LABEL_GAP: Pixels = px(2.);
    pub const LABEL_BESIDE: Pixels = px(10.);
    pub const LABEL_EYE: Pixels = px(9.);
    pub fn label() -> Hsla {
        hsla(0., 0., 1., 0.95)
    }
    pub fn plate() -> Hsla {
        hsla(0., 0., 0.08, 0.78)
    }
    /// The scale bar at the bottom left, north at the bottom right.
    pub const SCALE_INSET: Pixels = px(20.);
    pub const SCALE_BAR: Pixels = px(3.);
    /// The bar's least length: it takes the first round length past it.
    pub const SCALE_LEAST: Pixels = px(60.);
    pub const NORTH_INSET: Pixels = px(44.);
    /// The walker of the running game: a disc at its feet and a nose
    /// toward where it looks.
    pub const WALKER: Pixels = px(6.);
    pub const WALKER_NOSE: Pixels = px(17.);
    pub const WALKER_EDGE: Pixels = px(1.5);
    pub fn walker() -> Hsla {
        hsla(38. / 360., 0.92, 0.58, 1.)
    }
    /// How far from a thin shape a click still picks it.
    pub const CLICK_SLACK: Pixels = px(6.);
}
