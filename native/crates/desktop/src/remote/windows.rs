//! The windows the control surface reaches, and what it reports about them.
//!
//! The control surface reaches every window the application's opener
//! registers (`crate::windows`), whatever it shows, and every shell's window,
//! which registers itself when it is created. A request that names no window
//! means the main one: the main window while it is open, else the first
//! window still open.

use crate::shell::Shell;
use crate::windows::Target;
use control::api::{Scheme, WindowId, WindowInfo};
use control::wire::Rect;
use control::{Error, ErrorCode, Outcome};
use gpui_kit::{AnyWindowHandle, App, Entity, FocusHandle, WeakEntity, Window};
use ui::ActiveTheme as _;

/// Makes a shell's window reachable through the control surface, as the
/// main window. A window the opener opened is registered already; this
/// reaches the shells a test mounts on its own.
pub fn register(window: AnyWindowHandle, shell: WeakEntity<Shell>, cx: &mut App) {
    crate::windows::track(window, Target::main(), shell, cx);
}

/// The number a window goes by on the wire.
pub fn window_id(handle: AnyWindowHandle) -> u64 {
    handle.window_id().as_u64()
}

pub fn unavailable(message: impl Into<String>) -> Error {
    Error::new(ErrorCode::Unavailable, message)
}

/// The registered windows that are still open, main window first.
pub fn open(cx: &App) -> Vec<AnyWindowHandle> {
    crate::windows::all(cx)
}

/// The window a request names, or the main window.
pub fn find(cx: &App, id: Option<WindowId>) -> Outcome<AnyWindowHandle> {
    let open = open(cx);
    match id {
        None => open
            .first()
            .copied()
            .ok_or_else(|| unavailable("no window is open yet")),
        Some(id) => open
            .into_iter()
            .find(|handle| window_id(*handle) == id.0)
            .ok_or_else(|| {
                Error::not_found(format!("no window {id}; `appctl windows` lists them"))
            }),
    }
}

/// The shell a window shows; `None` for a window that shows something else.
pub fn shell_of(window: &Window, cx: &App) -> Option<Entity<Shell>> {
    crate::windows::content(window.window_handle(), cx)?
        .downcast::<Shell>()
        .ok()
}

/// The keyboard root of what a window shows.
pub fn root_focus(window: &Window, cx: &App) -> Option<FocusHandle> {
    crate::windows::root_focus(window.window_handle(), cx)
}

/// Runs `act` in the window a request names.
pub fn in_window<R>(
    cx: &mut App,
    id: Option<WindowId>,
    act: impl FnOnce(&mut Window, &mut App) -> Outcome<R>,
) -> Outcome<R> {
    let handle = find(cx, id)?;
    handle
        .update(cx, |_, window, cx| act(window, cx))
        .map_err(|_| unavailable("the window is closing"))?
}

pub fn scheme(cx: &App) -> Scheme {
    match cx.theme().scheme {
        ui::Scheme::Dark => Scheme::Dark,
        ui::Scheme::Light => Scheme::Light,
    }
}

pub fn info(window: &Window, cx: &App) -> WindowInfo {
    let bounds = window.bounds();
    WindowInfo {
        id: WindowId(window_id(window.window_handle())),
        // What the platform shows, read back from it; a headless window has
        // nothing to read, so it reports the title it was given.
        title: super::native::title(window)
            .or_else(|| crate::windows::title(window.window_handle(), cx).map(Into::into))
            .unwrap_or_default(),
        bounds: Rect {
            x: bounds.origin.x.as_f32(),
            y: bounds.origin.y.as_f32(),
            width: bounds.size.width.as_f32(),
            height: bounds.size.height.as_f32(),
        },
        scale_factor: window.scale_factor(),
        active: window.is_window_active(),
        maximized: window.is_maximized(),
        fullscreen: window.is_fullscreen(),
        scheme: scheme(cx),
    }
}
