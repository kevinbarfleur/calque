//! The application's control surface: the `control` crate's server, answered
//! from the real windows.
//!
//! At launch the application starts a [`control::Server`] on its profile
//! directory, on a Tokio runtime of its own (`main`), with a [`Bridge`] as its
//! handler. The bridge runs every call on the application's thread (see
//! `bridge`); `appctl` and any other client then reach every action and
//! every state through the named pipe the profile's `control.json` names.
//!
//! # What it never does
//!
//! - It never activates a window through the platform: on Windows the
//!   framework's activation simulates an Alt keypress with `SendInput`. Input
//!   is dispatched into the window, focus is the application's own, and the
//!   window operations use flags that do not activate (see `native`).
//! - It never moves the system cursor or takes the keyboard from the
//!   application in use.
//!
//! # Modules
//!
//! - `bridge`: the [`control::Handler`] implementation and its job queue.
//! - `windows`: which windows are reachable, and what is reported about them.
//! - `input`: pointer, keys and text, through the window's dispatch.
//! - `settle`: an input answers once its window shows it.
//! - `native`: window operations that never activate.
//! - `capture`: screenshots of covered windows.
//! - `report`: state, commands, log and performance figures.
//! - `events`: the subscriptions and what feeds them.
//! - `perf`: frame times of real frames.

mod bridge;
mod capture;
pub mod events;
mod input;
pub(crate) mod native;
pub mod perf;
mod report;
mod settle;
#[cfg(test)]
mod tests;
pub mod windows;

pub use bridge::Bridge;
pub use events::{Events, Hub};
pub use windows::register;

use crate::profile::Profile;
use control::{Server, ServerOptions};
use gpui_kit::{App, Global};
use std::sync::Arc;

/// The running server. Dropping it closes every connection and removes the
/// discovery file, which quitting does.
struct Running(Option<Server>);

impl Global for Running {}

/// Installs the event hub, so views report what subscribers follow.
pub fn install_events(cx: &mut App) -> Arc<Hub> {
    let hub = Arc::new(Hub::default());
    cx.set_global(Events(hub.clone()));
    hub
}

/// Starts the control server on `profile`, on `runtime`. A failure is
/// logged: the application works without its control surface.
pub fn start(profile: &Profile, runtime: &tokio::runtime::Runtime, cx: &mut App) {
    let hub = install_events(cx);
    crate::logging::forward_to(hub.clone());
    let bridge = Arc::new(Bridge::new(Some(profile.clone()), hub, cx));
    let options = ServerOptions::new(profile.root(), env!("CARGO_PKG_VERSION"));
    match runtime.block_on(Server::start(bridge, options)) {
        Ok(server) => {
            log::info!("control server: {}", server.endpoint());
            cx.set_global(Running(Some(server)));
            cx.on_app_quit(|cx| {
                drop(cx.global_mut::<Running>().0.take());
                async {}
            })
            .detach();
        }
        Err(error) => log::error!("the control server did not start: {error}"),
    }
}
