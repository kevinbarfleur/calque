//! Window operations on the platform's window that never activate it.
//!
//! The framework's own `resize`, `minimize_window`, `zoom_window` and
//! `activate_window` all activate the window on Windows, and activation
//! simulates an Alt keypress through `SendInput`. The control surface must
//! never take the keyboard from the application in use, so it moves, sizes,
//! minimizes, maximizes and raises the window itself, always with the flags
//! that leave activation alone (`SWP_NOACTIVATE`, `SW_SHOWMINNOACTIVE`,
//! `SW_SHOWNOACTIVATE`).
//!
//! These calls make the window process messages (`WM_SIZE`, `WM_MOVE`)
//! that re-enter the application, so they are made from the control
//! server's thread, never inside an update of the application: the window's
//! thread then handles those messages while it is free.
//!
//! Windows has no command that maximizes without activating. A maximize is
//! therefore what the system's own does, minus the activation: the window
//! gets the maximized style and covers the monitor's work area, its frame
//! beyond the edges. Restoring clears the style and applies the window's
//! placement again with `SW_SHOWNOACTIVATE`, which returns it to the size and
//! position it had before (the system keeps that rectangle in both cases).

use gpui_kit::Window;

/// A platform window handle, kept as a number so it can cross threads.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Hwnd(pub isize);

/// Whether this instance keeps its windows behind every other window
/// (task-314): an instance launched in the background for tests, so its
/// windows stay out of the way of the person using the machine. They are
/// still shown, so the framework keeps drawing them (it stops only for a
/// hidden, minimized or cloaked window), and captures, hit tests and posted
/// input reach them as before.
static BEHIND: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// Keeps every window of this instance behind the others from now on.
pub fn keep_behind(behind: bool) {
    BEHIND.store(behind, std::sync::atomic::Ordering::Relaxed);
}

/// Whether this instance keeps its windows behind the others.
pub fn behind() -> bool {
    BEHIND.load(std::sync::atomic::Ordering::Relaxed)
}

/// The platform handle of a window, when the platform has one (the test
/// platform does not).
#[cfg(windows)]
pub fn hwnd(window: &Window) -> Option<Hwnd> {
    use raw_window_handle::{HasWindowHandle, RawWindowHandle};
    match HasWindowHandle::window_handle(window).ok()?.as_raw() {
        RawWindowHandle::Win32(handle) => Some(Hwnd(handle.hwnd.get())),
        _ => None,
    }
}

#[cfg(not(windows))]
pub fn hwnd(_: &Window) -> Option<Hwnd> {
    None
}

#[cfg(windows)]
mod win32 {
    use super::Hwnd;
    use windows_sys::Win32::Foundation::{HWND, RECT};
    use windows_sys::Win32::Graphics::Gdi::{
        GetMonitorInfoW, MONITOR_DEFAULTTONEAREST, MONITORINFO, MonitorFromWindow,
    };
    use windows_sys::Win32::UI::HiDpi::{GetDpiForWindow, GetSystemMetricsForDpi};
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        GWL_STYLE, GetWindowLongPtrW, GetWindowPlacement, GetWindowRect, GetWindowTextLengthW,
        GetWindowTextW, HWND_BOTTOM, HWND_TOP, IsIconic, IsZoomed, SM_CXPADDEDBORDER,
        SM_CXSIZEFRAME, SM_CYSIZEFRAME, SW_SHOWMINNOACTIVE, SW_SHOWNOACTIVATE, SWP_FRAMECHANGED,
        SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOOWNERZORDER, SWP_NOSIZE, SWP_NOZORDER, SetWindowLongPtrW,
        SetWindowPlacement, SetWindowPos, ShowWindow, WINDOWPLACEMENT, WS_MAXIMIZE,
    };

    fn raw(window: Hwnd) -> HWND {
        window.0 as HWND
    }

    /// The window's title, as the taskbar shows it.
    ///
    /// Safe on the window's own thread, inside an update of the application:
    /// the framework's window procedure leaves `WM_GETTEXT` to the system's,
    /// which answers from the window's text without running anything of the
    /// application.
    pub fn title(window: Hwnd) -> String {
        // SAFETY: plain queries into a buffer of the length given.
        let length = unsafe { GetWindowTextLengthW(raw(window)) }.max(0);
        let mut text = vec![0u16; length as usize + 1];
        let copied = unsafe { GetWindowTextW(raw(window), text.as_mut_ptr(), text.len() as i32) };
        String::from_utf16_lossy(&text[..copied.clamp(0, length) as usize])
    }

    /// The window's rectangle on the screen, frame included, in device pixels.
    pub fn outer(window: Hwnd) -> std::io::Result<RECT> {
        let mut rect = RECT {
            left: 0,
            top: 0,
            right: 0,
            bottom: 0,
        };
        // SAFETY: a plain query; a destroyed window makes it fail.
        if unsafe { GetWindowRect(raw(window), &mut rect) } == 0 {
            return Err(std::io::Error::last_os_error());
        }
        Ok(rect)
    }

    fn set_position(
        window: Hwnd,
        after: HWND,
        (x, y, width, height): (i32, i32, i32, i32),
        flags: u32,
    ) -> std::io::Result<()> {
        // SAFETY: plain window positioning; SWP_NOACTIVATE is always set.
        let done = unsafe {
            SetWindowPos(
                raw(window),
                after,
                x,
                y,
                width,
                height,
                flags | SWP_NOACTIVATE | SWP_NOOWNERZORDER,
            )
        };
        if done == 0 {
            return Err(std::io::Error::last_os_error());
        }
        Ok(())
    }

    pub fn size(window: Hwnd, width: i32, height: i32) -> std::io::Result<()> {
        set_position(
            window,
            std::ptr::null_mut(),
            (0, 0, width, height),
            SWP_NOMOVE | SWP_NOZORDER,
        )
    }

    pub fn place(window: Hwnd, x: i32, y: i32) -> std::io::Result<()> {
        set_position(
            window,
            std::ptr::null_mut(),
            (x, y, 0, 0),
            SWP_NOSIZE | SWP_NOZORDER,
        )
    }

    /// Puts the window on top of the other windows, restored if it was
    /// minimized, without activating it; an instance that keeps its windows
    /// behind (see [`super::behind`]) only restores it, behind the others.
    pub fn raise(window: Hwnd) -> std::io::Result<()> {
        // SAFETY: plain show-state queries and changes.
        if unsafe { IsIconic(raw(window)) } != 0 {
            unsafe { ShowWindow(raw(window), SW_SHOWNOACTIVATE) };
        }
        let after = if super::behind() {
            HWND_BOTTOM
        } else {
            HWND_TOP
        };
        set_position(window, after, (0, 0, 0, 0), SWP_NOMOVE | SWP_NOSIZE)
    }

    /// Puts the window behind every other window, without activating it.
    pub fn sink(window: Hwnd) -> std::io::Result<()> {
        set_position(window, HWND_BOTTOM, (0, 0, 0, 0), SWP_NOMOVE | SWP_NOSIZE)
    }

    pub fn minimize(window: Hwnd) {
        // SAFETY: a show-state change that activates nothing.
        unsafe { ShowWindow(raw(window), SW_SHOWMINNOACTIVE) };
    }

    /// Returns a maximized window to the size and position it had before.
    /// `SW_SHOWNOACTIVATE` alone keeps a maximized window maximized, so the
    /// maximized flag goes first, then the window's own placement (its
    /// normal rectangle, which the system keeps) is applied again.
    fn restore(handle: HWND) -> std::io::Result<()> {
        // SAFETY: the window's own placement and style, read and written
        // back with a show command that activates nothing.
        unsafe {
            let mut placement = WINDOWPLACEMENT {
                length: std::mem::size_of::<WINDOWPLACEMENT>() as u32,
                ..std::mem::zeroed()
            };
            if GetWindowPlacement(handle, &mut placement) == 0 {
                return Err(std::io::Error::last_os_error());
            }
            let style = GetWindowLongPtrW(handle, GWL_STYLE);
            SetWindowLongPtrW(handle, GWL_STYLE, style & !(WS_MAXIMIZE as isize));
            placement.showCmd = SW_SHOWNOACTIVATE as u32;
            placement.flags = 0;
            if SetWindowPlacement(handle, &placement) == 0 {
                return Err(std::io::Error::last_os_error());
            }
        }
        Ok(())
    }

    pub fn toggle_maximize(window: Hwnd) -> std::io::Result<()> {
        let handle = raw(window);
        // SAFETY: show-state queries and changes that activate nothing.
        unsafe {
            if IsZoomed(handle) != 0 {
                return restore(handle);
            }
            if IsIconic(handle) != 0 {
                ShowWindow(handle, SW_SHOWNOACTIVATE);
            }
        }
        let mut monitor = MONITORINFO {
            cbSize: std::mem::size_of::<MONITORINFO>() as u32,
            // SAFETY: a plain data structure, all zeros is a valid value.
            ..unsafe { std::mem::zeroed() }
        };
        // SAFETY: the monitor of a live window, and a structure of the size
        // its `cbSize` states.
        if unsafe {
            GetMonitorInfoW(
                MonitorFromWindow(handle, MONITOR_DEFAULTTONEAREST),
                &mut monitor,
            )
        } == 0
        {
            return Err(std::io::Error::last_os_error());
        }
        let work = monitor.rcWork;
        // A maximized window's frame lies beyond the work area; the
        // framework insets its content by the same thickness.
        // SAFETY: plain metric queries.
        let (frame_x, frame_y) = unsafe {
            let dpi = GetDpiForWindow(handle);
            let padding = GetSystemMetricsForDpi(SM_CXPADDEDBORDER, dpi);
            (
                GetSystemMetricsForDpi(SM_CXSIZEFRAME, dpi) + padding,
                GetSystemMetricsForDpi(SM_CYSIZEFRAME, dpi) + padding,
            )
        };
        // SAFETY: adds the maximized flag to the window's own style.
        unsafe {
            let style = GetWindowLongPtrW(handle, GWL_STYLE);
            SetWindowLongPtrW(handle, GWL_STYLE, style | WS_MAXIMIZE as isize);
        }
        set_position(
            window,
            std::ptr::null_mut(),
            (
                work.left - frame_x,
                work.top - frame_y,
                work.right - work.left + 2 * frame_x,
                work.bottom - work.top + 2 * frame_y,
            ),
            SWP_NOZORDER | SWP_FRAMECHANGED,
        )
    }
}

/// Where the window is and how large its content is, read on the window's
/// thread, so the operations below can run elsewhere.
#[derive(Clone, Copy, Debug)]
pub struct Geometry {
    pub hwnd: Hwnd,
    pub scale: f32,
    /// The content's top-left corner on the screen, in logical pixels.
    pub x: f32,
    pub y: f32,
    pub width: f32,
    pub height: f32,
}

impl Geometry {
    pub fn of(window: &Window) -> Option<Self> {
        let bounds = window.bounds();
        Some(Self {
            hwnd: hwnd(window)?,
            scale: window.scale_factor(),
            x: bounds.origin.x.as_f32(),
            y: bounds.origin.y.as_f32(),
            width: bounds.size.width.as_f32(),
            height: bounds.size.height.as_f32(),
        })
    }

    fn device(&self, logical: f32) -> i32 {
        (logical * self.scale).round() as i32
    }
}

/// Sizes the window so its content is `width` by `height` logical pixels.
#[cfg(windows)]
pub fn resize(geometry: Geometry, width: f32, height: f32) -> std::io::Result<()> {
    let outer = win32::outer(geometry.hwnd)?;
    // The frame keeps its size: the window grows by what the content does.
    let frame_width = outer.right - outer.left - geometry.device(geometry.width);
    let frame_height = outer.bottom - outer.top - geometry.device(geometry.height);
    win32::size(
        geometry.hwnd,
        geometry.device(width) + frame_width,
        geometry.device(height) + frame_height,
    )
}

/// Moves the window so its content's top-left corner is at `x`, `y` on the
/// screen, in logical pixels.
#[cfg(windows)]
pub fn move_to(geometry: Geometry, x: f32, y: f32) -> std::io::Result<()> {
    let outer = win32::outer(geometry.hwnd)?;
    let offset_x = outer.left - geometry.device(geometry.x);
    let offset_y = outer.top - geometry.device(geometry.y);
    win32::place(
        geometry.hwnd,
        geometry.device(x) + offset_x,
        geometry.device(y) + offset_y,
    )
}

#[cfg(windows)]
pub use win32::{minimize, raise, sink, toggle_maximize};

/// The title the platform shows for the window, read back from it, so the
/// control surface reports what a person sees; `None` without a platform
/// window (a headless test window).
#[cfg(windows)]
pub fn title(window: &Window) -> Option<String> {
    hwnd(window).map(win32::title)
}

#[cfg(not(windows))]
pub fn title(_: &Window) -> Option<String> {
    None
}

#[cfg(not(windows))]
pub fn resize(_: Geometry, _: f32, _: f32) -> std::io::Result<()> {
    Err(std::io::ErrorKind::Unsupported.into())
}

#[cfg(not(windows))]
pub fn move_to(_: Geometry, _: f32, _: f32) -> std::io::Result<()> {
    Err(std::io::ErrorKind::Unsupported.into())
}

#[cfg(not(windows))]
pub fn raise(_: Hwnd) -> std::io::Result<()> {
    Ok(())
}

#[cfg(not(windows))]
pub fn sink(_: Hwnd) -> std::io::Result<()> {
    Ok(())
}

#[cfg(not(windows))]
pub fn minimize(_: Hwnd) {}

#[cfg(not(windows))]
pub fn toggle_maximize(_: Hwnd) -> std::io::Result<()> {
    Err(std::io::ErrorKind::Unsupported.into())
}

/// Whether a message posted to the calling thread still waits in its queue
/// (`app.queue`). Read on the thread that owns the windows, it tells the
/// end-to-end runner when the keys it posted were handled: the platform
/// handles a posted key when its loop takes it from the queue, and the
/// framework's task loop can run several control calls between two such
/// messages, so answering a call proves nothing about the keys (task-315).
/// The high word of `GetQueueStatus` reads the queue as it is now, without
/// taking or dispatching anything.
#[cfg(windows)]
pub fn posted_messages() -> bool {
    use windows_sys::Win32::UI::WindowsAndMessaging::{GetQueueStatus, QS_ALLPOSTMESSAGE};
    // SAFETY: reads the calling thread's queue status; no pointer involved.
    let status = unsafe { GetQueueStatus(QS_ALLPOSTMESSAGE) };
    (status >> 16) & QS_ALLPOSTMESSAGE != 0
}

#[cfg(not(windows))]
pub fn posted_messages() -> bool {
    false
}
