//! Test support for the desktop views: the real window mounted the way
//! `main` builds it, and the command table's keys for the harness to press.
//!
//! Hideout's version scripts an agent server for its chats; here the window
//! reads a library holding the answers recorded from the core's real
//! service (`crate::library::fixture`), or one whose service does not
//! answer.

use crate::commands::{Chord, Command, Facts, Platform, Refusal};
use crate::library::{self, Library, fixture};
use crate::shell::{self, Shell};
use gpui_kit::{App, AppContext as _, TestAppContext};
use ui::Scheme;
use ui::testkit::{self, Harness, Options};

/// The size the window opens at.
pub const WINDOW_SIZE: (f32, f32) = (1320., 860.);

fn window() -> Options {
    Options::new(WINDOW_SIZE.0, WINDOW_SIZE.1).scheme(Scheme::Dark)
}

/// Opens the application window as `main` does, over the recorded
/// service: the keys of the command table are bound and the shell is
/// mounted.
pub fn mount_shell(cx: &TestAppContext) -> Harness<Shell> {
    mount_shell_with(cx, window())
}

/// Opens the application window at the size and in the scheme `options`
/// give, over the recorded service.
pub fn mount_shell_with(cx: &TestAppContext, options: Options) -> Harness<Shell> {
    mount_over(cx, options, fixture::recorded)
}

/// Opens the application window while the service does not answer.
pub fn mount_unreachable(cx: &TestAppContext) -> Harness<Shell> {
    mount_over(cx, window(), |_| fixture::unreachable())
}

fn mount_over(
    cx: &TestAppContext,
    options: Options,
    library: impl FnOnce(&mut App) -> Library,
) -> Harness<Shell> {
    testkit::init(cx, Scheme::Dark);
    cx.update(|cx| {
        shell::bind_keys(cx);
        let made = library(cx);
        library::install(made, cx);
    });
    Harness::mount(cx, options, |window, cx| {
        cx.new(|cx| Shell::new(window, cx))
    })
}

/// The first chord the command table gives `command` on this platform, in
/// the notation [`Harness::press`] takes, so no test writes a chord itself.
#[track_caller]
pub fn keys(command: Command, cx: &App) -> String {
    let platform = Platform::current(cx);
    let chord = command
        .spec()
        .keys
        .on(platform)
        .first()
        .unwrap_or_else(|| panic!("`{}` has no chord", command.id()));
    Chord::parse(chord)
        .expect("the table's chords parse")
        .binding(platform)
}

/// Presses the chord of `command`, as the keyboard would.
#[track_caller]
pub fn press<V>(ui: &mut Harness<V>, command: Command) {
    let keys = ui.read(|_, cx| keys(command, cx));
    ui.press(&keys);
}

/// Runs a command by id, as the control server's `command.run` does.
pub fn run(ui: &mut Harness<Shell>, id: &str, args: serde_json::Value) -> Result<(), Refusal> {
    let args = args.as_object().cloned().unwrap_or_default();
    ui.update(|shell, window, cx| shell.run_by_id(id, &args, window, cx))
}

/// Turns the wheel over `scroller`, a node that stays in place while its
/// content moves, until the node `id` is whole in its area, as a person
/// scrolls a list to reach a row below its fold.
#[track_caller]
pub fn reveal<V: 'static>(ui: &mut Harness<V>, scroller: &str, id: &str) {
    use gpui_kit::{point, px};
    for _ in 0..40 {
        let (node, area) = (ui.find(id), ui.find(scroller).bounds);
        let whole =
            node.bounds.y >= area.y && node.bounds.y + node.bounds.height <= area.y + area.height;
        if !node.states.clipped && whole {
            return;
        }
        ui.scroll(scroller, point(px(0.), px(-120.)));
        ui.frame();
    }
    panic!("`{id}` never came into view in `{scroller}`");
}

/// What the command rules read about the window now.
pub fn facts(ui: &mut Harness<Shell>) -> Facts {
    ui.read(|shell, cx| shell.facts(cx))
}
