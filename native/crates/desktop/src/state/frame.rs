//! A window's frame: where it was, its size, whether it was maximized, and
//! on which display (SH-01). Each kind of window keeps its own under a key of
//! its own, and opens at its own size the first time ([`Framing`]).
//!
//! One frame is kept per display, the most recent first, so a window that
//! lived on a monitor that is now unplugged comes back where it was on the
//! displays still there. At launch the frame of the most recent display that
//! still exists is used, kept wholly inside that display's work area; when no
//! saved display is connected, the window is centred on the main display.
//!
//! Positions and sizes are the content's, in logical pixels, as the
//! framework reports and takes them. A maximized window keeps the bounds it
//! returns to.

use crate::store::{self, Key};
use gpui_kit::{
    App, Bounds, Context, DisplayId, Pixels, PlatformDisplay, Size, Window, WindowBounds, point,
    px, size,
};
use serde::{Deserialize, Serialize};

/// Displays whose frame is remembered at most.
const DISPLAYS_MAX: usize = 8;

/// The frame on each display the main window was on, the most recent first.
pub const WINDOW_FRAMES: Key<Vec<Frame>> =
    Key::new("window_frames", Vec::new).repaired(|frames| Some(repaired(frames)));

/// Where a kind of window keeps its frames, and the sizes it opens at.
pub struct Framing {
    /// Its own key of the store; a feature that adds a kind lists it in
    /// `state::KEYS` too, so the store checks it when it reads its file.
    pub frames: &'static Key<Vec<Frame>>,
    /// The size it opens at when no frame is remembered.
    pub size: Size<Pixels>,
    /// The smallest it may be.
    pub min_size: Size<Pixels>,
}

/// The main window's.
pub const MAIN: Framing = Framing {
    frames: &WINDOW_FRAMES,
    size: ui::metrics::WINDOW_SIZE,
    min_size: ui::metrics::WINDOW_MIN_SIZE,
};

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Frame {
    /// The display's stable identifier; `None` when the platform gives none.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub display: Option<String>,
    pub x: f32,
    pub y: f32,
    pub width: f32,
    pub height: f32,
    #[serde(default)]
    pub maximized: bool,
}

impl Frame {
    pub fn new(display: Option<String>, bounds: Bounds<Pixels>, maximized: bool) -> Self {
        Self {
            display,
            x: bounds.origin.x.as_f32(),
            y: bounds.origin.y.as_f32(),
            width: bounds.size.width.as_f32(),
            height: bounds.size.height.as_f32(),
            maximized,
        }
    }

    pub fn bounds(&self) -> Bounds<Pixels> {
        Bounds {
            origin: point(px(self.x), px(self.y)),
            size: size(px(self.width), px(self.height)),
        }
    }

    fn sound(&self) -> bool {
        [self.x, self.y, self.width, self.height]
            .iter()
            .all(|value| value.is_finite())
            && self.width > 0.
            && self.height > 0.
    }
}

/// Frames with numbers that mean nothing are dropped, and one is kept per
/// display, the most recent.
fn repaired(frames: Vec<Frame>) -> Vec<Frame> {
    let mut kept: Vec<Frame> = Vec::new();
    for frame in frames.into_iter().filter(Frame::sound) {
        if !kept.iter().any(|other| other.display == frame.display) {
            kept.push(frame);
        }
    }
    kept.truncate(DISPLAYS_MAX);
    kept
}

/// The frames with `frame` first, in place of the one on its display.
pub fn remember(frames: Vec<Frame>, frame: Frame) -> Vec<Frame> {
    repaired(std::iter::once(frame).chain(frames).collect())
}

/// A display, as placing a window needs it.
#[derive(Clone, Debug)]
pub struct Screen {
    pub id: DisplayId,
    pub uuid: Option<String>,
    pub bounds: Bounds<Pixels>,
    /// The part the taskbar or the dock leaves.
    pub visible: Bounds<Pixels>,
}

impl Screen {
    pub fn of(display: &dyn PlatformDisplay) -> Self {
        Self {
            id: display.id(),
            uuid: display.uuid().ok().map(|uuid| uuid.to_string()),
            bounds: display.bounds(),
            visible: display.visible_bounds(),
        }
    }
}

/// Where the window opens.
#[derive(Clone, Debug, PartialEq)]
pub struct Placement {
    /// The content's bounds; for a maximized window, those it returns to.
    pub bounds: Bounds<Pixels>,
    pub maximized: bool,
    pub display: Option<DisplayId>,
}

impl Placement {
    /// The bounds to open the window with. A launch in the background opens
    /// a maximized frame at the bounds it returns to: the system's maximize
    /// activates the window, which such a launch never does.
    pub fn window_bounds(&self, background: bool) -> WindowBounds {
        if self.maximized && !background {
            WindowBounds::Maximized(self.bounds)
        } else {
            WindowBounds::Windowed(self.bounds)
        }
    }
}

/// Where a window of `framing` opens now: from its frames in the store and
/// the displays connected.
pub fn placement(framing: &Framing, cx: &App) -> Placement {
    let screens: Vec<Screen> = cx
        .displays()
        .iter()
        .map(|display| Screen::of(display.as_ref()))
        .collect();
    let primary = cx
        .primary_display()
        .map(|display| Screen::of(display.as_ref()));
    place(
        framing,
        &store::get(framing.frames, cx),
        &screens,
        primary.as_ref(),
    )
}

/// The frame of the most recent display still connected, kept inside its
/// work area; else the window centred on the main display, at the size it
/// last had.
pub fn place(
    framing: &Framing,
    frames: &[Frame],
    screens: &[Screen],
    primary: Option<&Screen>,
) -> Placement {
    let minimum = framing.min_size;
    for frame in frames {
        let bounds = frame.bounds();
        let screen = match &frame.display {
            Some(uuid) => screens
                .iter()
                .find(|screen| screen.uuid.as_deref() == Some(uuid.as_str())),
            None => screens
                .iter()
                .find(|screen| screen.bounds.contains(&bounds.center())),
        };
        if let Some(screen) = screen {
            return Placement {
                bounds: inside(bounds, screen, minimum),
                maximized: frame.maximized,
                display: Some(screen.id),
            };
        }
    }
    let last = frames.first();
    let wanted = last.map_or(framing.size, |frame| frame.bounds().size);
    match primary.or(screens.first()) {
        Some(screen) => Placement {
            bounds: centred(wanted, screen, minimum),
            maximized: last.is_some_and(|frame| frame.maximized),
            display: Some(screen.id),
        },
        None => Placement {
            bounds: Bounds {
                origin: point(px(0.), px(0.)),
                size: wanted,
            },
            maximized: false,
            display: None,
        },
    }
}

/// The size, no smaller than the window allows and no larger than the area.
fn fitted(wanted: Size<Pixels>, area: Size<Pixels>, minimum: Size<Pixels>) -> Size<Pixels> {
    let side = |wanted: Pixels, minimum: Pixels, area: Pixels| {
        px(wanted.as_f32().max(minimum.as_f32()).min(area.as_f32()))
    };
    size(
        side(wanted.width, minimum.width, area.width),
        side(wanted.height, minimum.height, area.height),
    )
}

fn centred(wanted: Size<Pixels>, screen: &Screen, minimum: Size<Pixels>) -> Bounds<Pixels> {
    Bounds::centered_at(
        screen.visible.center(),
        fitted(wanted, screen.visible.size, minimum),
    )
}

/// `bounds` moved wholly inside the screen's work area, so the title bar can
/// always be reached; centred when it was not on the screen at all.
fn inside(bounds: Bounds<Pixels>, screen: &Screen, minimum: Size<Pixels>) -> Bounds<Pixels> {
    if !screen.bounds.contains(&bounds.center()) {
        return centred(bounds.size, screen, minimum);
    }
    let area = screen.visible;
    let size = fitted(bounds.size, area.size, minimum);
    let along = |start: Pixels, low: Pixels, length: Pixels, span: Pixels| {
        let high = low.as_f32() + span.as_f32() - length.as_f32();
        px(start.as_f32().min(high).max(low.as_f32()))
    };
    Bounds {
        origin: point(
            along(bounds.origin.x, area.origin.x, size.width, area.size.width),
            along(
                bounds.origin.y,
                area.origin.y,
                size.height,
                area.size.height,
            ),
        ),
        size,
    }
}

/// Records `window`'s frame in the store, under `framing`'s key.
pub fn record(framing: &Framing, window: &Window, cx: &mut App) {
    // A minimized window is parked off every display by the system: where
    // it is then is not where the person put it.
    let shown = window.bounds();
    if !cx
        .displays()
        .iter()
        .any(|display| display.bounds().contains(&shown.center()))
    {
        return;
    }
    let (bounds, maximized) = match window.window_bounds() {
        WindowBounds::Windowed(bounds) | WindowBounds::Fullscreen(bounds) => (bounds, false),
        WindowBounds::Maximized(bounds) => (bounds, true),
    };
    let display = window
        .display(cx)
        .and_then(|display| display.uuid().ok())
        .map(|uuid| uuid.to_string());
    let frames = remember(
        store::get(framing.frames, cx),
        Frame::new(display, bounds, maximized),
    );
    store::set(framing.frames, frames, cx);
}

/// Keeps the store's frame up to date as `window` moves and resizes, and
/// writes at once when it loses the focus (SH-37); the store writes what is
/// left when the window closes or the application quits.
///
/// Only a move or a resize records the frame, never the opening: a launch in
/// the background opens a maximized frame unmaximized (see `Placement`), and
/// must not forget that it was.
pub fn follow<V: 'static>(framing: &'static Framing, window: &mut Window, cx: &mut Context<V>) {
    cx.observe_window_bounds(window, move |_, window, cx| record(framing, window, cx))
        .detach();
    cx.observe_window_activation(window, |_, window, cx| {
        if !window.is_window_active() {
            store::save_now(cx);
        }
    })
    .detach();
}
