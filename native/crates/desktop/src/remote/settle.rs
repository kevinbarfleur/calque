//! Answering an input once the window shows it.
//!
//! An input changes the application's state at once, but the window shows
//! the change only in its next frame, and the queries (`ui.tree`, `ui.find`,
//! `ui.get`, `ui.wait`, `ui.screenshot`) read the last painted frame. So an
//! input answers once its window has painted a frame rendered after it: a
//! script that acts and then reads sees what it did. What an input starts
//! without finishing (a chat that loads from the agent server) still needs
//! `ui.wait`.
//!
//! The window is refreshed so that frame comes even when the input changed
//! nothing. A window that paints nothing (a minimized one) is not waited for
//! longer than [`LIMIT`].

use super::windows::{self, window_id};
use control::api::WindowId;
use futures::channel::oneshot;
use gpui_kit::{App, Global, Window};
use std::collections::HashMap;
use std::time::Duration;

/// The longest an input waits for its window's frame.
pub const LIMIT: Duration = Duration::from_millis(500);

/// Who waits for each window's next painted frame.
#[derive(Default)]
struct Waiting(HashMap<u64, Vec<oneshot::Sender<()>>>);

impl Global for Waiting {}

/// Called at the end of each painted frame: wakes those waiting for it.
pub fn painted(window: &Window, cx: &mut App) {
    if !cx.has_global::<Waiting>() {
        return;
    }
    let id = window_id(window.window_handle());
    if let Some(waiting) = cx.global_mut::<Waiting>().0.remove(&id) {
        for waiter in waiting {
            let _ = waiter.send(());
        }
    }
}

/// Resolves once the window a request names has painted a frame rendered
/// after this call, or after [`LIMIT`]; at once when there is no such window.
pub fn next_frame(window: Option<WindowId>, cx: &mut App) -> oneshot::Receiver<()> {
    let (settled, answer) = oneshot::channel();
    let Ok(handle) = windows::find(cx, window) else {
        let _ = settled.send(());
        return answer;
    };
    let (painted, frame) = oneshot::channel();
    cx.default_global::<Waiting>()
        .0
        .entry(window_id(handle))
        .or_default()
        .push(painted);
    let _ = handle.update(cx, |_, window, _| window.refresh());
    let limit = cx.background_executor().timer(LIMIT);
    cx.spawn(async move |_| {
        futures::future::select(frame, limit).await;
        let _ = settled.send(());
    })
    .detach();
    answer
}
