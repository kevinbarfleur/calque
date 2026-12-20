//! The desktop application.

// A window application, not a console one: without this Windows opened a
// command prompt beside the application, and closing it closed the
// application (20 December 2026). The log goes to the profile's file; the
// processes it starts (its service, Godot) are created without a console
// window of their own.
#![cfg_attr(all(windows, not(test)), windows_subsystem = "windows")]

mod appearance;
mod branding;
mod commands;
#[cfg(test)]
mod coverage;
mod library;
mod logging;
mod metrics;
mod navigation;
mod platform;
mod profile;
mod remote;
mod shell;
mod state;
mod store;
#[cfg(test)]
mod testing;
mod theme_icon;
mod windows;

use gpui_kit::*;
use shell::Shell;

/// `CALQUE_BACKGROUND=1` opens the window without taking the keyboard from
/// the application in use, so test instances never interrupt the owner.
const BACKGROUND_VARIABLE: &str = control::discovery::BACKGROUND_VARIABLE;

fn opens_in_background(value: Option<&str>) -> bool {
    matches!(value.map(str::trim), Some("1" | "true"))
}

/// The background runtime the control server and the core service's
/// client run on, as Hideout's control server and agent client share one.
fn background_runtime() -> std::io::Result<tokio::runtime::Runtime> {
    tokio::runtime::Builder::new_multi_thread()
        .worker_threads(2)
        .thread_name("background")
        .enable_all()
        .build()
}

/// Keeps the background runtime alive as long as the application.
struct BackgroundRuntime(#[allow(dead_code, reason = "held, never read")] tokio::runtime::Runtime);

impl Global for BackgroundRuntime {}

fn main() {
    let profile = profile::current();
    logging::init(profile);
    match profile {
        Some(profile) => log::info!("profile: {}", profile.root().display()),
        None => log::warn!("no profile directory could be found: nothing will be saved"),
    }
    let background = opens_in_background(std::env::var(BACKGROUND_VARIABLE).ok().as_deref());
    let runtime = match background_runtime() {
        Ok(runtime) => runtime,
        Err(error) => {
            log::error!("the background runtime did not start: {error:#}");
            std::process::exit(1);
        }
    };

    application().with_assets(assets::AllAssets).run(move |cx| {
        init(cx);
        // Read before the first paint: the window opens where it was, in
        // the scheme the person chose or the system's (SKN-01).
        store::init(profile, state::KEYS, cx);
        ui::fonts::load(cx);
        appearance::install(cx);
        theme_icon::install(cx);
        shell::bind_keys(cx);
        match profile {
            Some(profile) => remote::start(profile, &runtime, cx),
            None => log::warn!("no profile: the control server does not start"),
        }
        // Looks for the core's service, or starts one, and keeps the
        // window's content current (`library`).
        library::connect(runtime.handle().clone(), service::Plan::from_env(), cx);
        // The tasks run on the runtime for as long as the application.
        cx.set_global(BackgroundRuntime(runtime));

        // The opener names the window, restores its frame and registers it.
        windows::init(background, cx);
        windows::open(windows::Target::main(), cx, |window, cx| {
            cx.new(|cx| Shell::new(window, cx))
        })
        .detach();
    });
}

#[cfg(test)]
mod tests {
    use super::opens_in_background;

    #[test]
    fn only_an_explicit_value_opens_in_the_background() {
        assert!(opens_in_background(Some("1")));
        assert!(opens_in_background(Some("true")));
        assert!(!opens_in_background(None));
        assert!(!opens_in_background(Some("0")));
        assert!(!opens_in_background(Some("")));
    }
}
