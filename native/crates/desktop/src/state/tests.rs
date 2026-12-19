//! What the window remembers: its keys, its layout across a remount, when
//! it writes (D-015), and where its frame goes back.

use super::frame::{self, Frame, Placement, Screen, WINDOW_FRAMES};
use super::{KEYS, WindowState};
use crate::profile::Profile;
use crate::shell::Shell;
use crate::store::{self, WRITE_DELAY};
use crate::testing::{mount_shell, run};
use gpui_kit::{Bounds, DisplayId, Pixels, TestAppContext, WindowBounds, point, px, size};
use serde_json::{Value, json};
use std::path::Path;
use std::time::Duration;
use ui::testkit::Harness;

fn read(path: &Path) -> Value {
    serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap()
}

fn profile(directory: &tempfile::TempDir) -> Profile {
    Profile::new(directory.path().join("profile"))
}

/// Reads the store of `profile`, as a launch does before its first paint.
fn launch_store(cx: &mut TestAppContext, profile: &Profile) {
    cx.update(|cx| store::init(Some(profile), KEYS, cx));
    crate::store::tests::forget_at_the_end(cx);
}

// The keys.

#[test]
fn values_outside_their_range_are_repaired() {
    use super::SIDEBAR_WIDTH;
    // The reference's bounds and ideal width (SH-23).
    assert_eq!(SIDEBAR_WIDTH.read(Some(&json!(12))), 300.);
    assert_eq!(SIDEBAR_WIDTH.read(Some(&json!(9000))), 480.);
    assert_eq!(SIDEBAR_WIDTH.read(Some(&json!("wide"))), 320.);
    // The first builds wrote `300` for the width: the same value, not a repair.
    use crate::store::{Checked, Declared as _};
    assert_eq!(SIDEBAR_WIDTH.check(&json!(300)), Checked::Sound);
    assert_eq!(
        SIDEBAR_WIDTH.check(&json!(12)),
        Checked::Repaired(json!(300.0))
    );
}

#[test]
fn the_dock_keys_hold_their_ranges() {
    use super::{DOCK_HEIGHT, DOCK_SHOWN, DOCK_TAB, SIDEBAR_COLLAPSED};
    use crate::navigation::DockTab;
    assert!(!SIDEBAR_COLLAPSED.read(None));
    assert!(SIDEBAR_COLLAPSED.read(Some(&json!(true))));
    assert_eq!(DOCK_HEIGHT.read(None), crate::metrics::DOCK_HEIGHT.as_f32());
    assert_eq!(
        DOCK_HEIGHT.read(Some(&json!(10))),
        crate::metrics::DOCK_MIN.as_f32()
    );
    assert_eq!(
        DOCK_HEIGHT.read(Some(&json!("tall"))),
        crate::metrics::DOCK_HEIGHT.as_f32()
    );
    assert!(DOCK_SHOWN.read(None));
    assert_eq!(DOCK_TAB.read(Some(&json!("changes"))), DockTab::Changes);
    assert_eq!(DOCK_TAB.read(Some(&json!("chats"))), DockTab::Activity);
    // Every key is declared once, so the store checks it when it reads.
    let mut names: Vec<&str> = KEYS.iter().map(|key| key.name()).collect();
    names.sort();
    names.dedup();
    assert_eq!(names.len(), KEYS.len());
}

#[gpui_kit::test]
fn the_layout_goes_through_the_store_and_back(cx: &mut TestAppContext) {
    cx.update(|cx| store::install(store::UiState::default(), cx));
    let layout = WindowState {
        sidebar_width: 300.,
        dock_height: 240.,
    };
    cx.update(|cx| layout.save(cx));
    let loaded = cx.update(|cx| WindowState::load(cx));
    assert_eq!(loaded, layout);
}

/// A file Hideout's first builds wrote, with keys the shell does not use:
/// the shell reads its width and leaves the other keys where they are.
#[gpui_kit::test]
fn the_layout_of_the_first_builds_is_read_and_kept_readable(cx: &mut TestAppContext) {
    let directory = tempfile::tempdir().unwrap();
    let profile = profile(&directory);
    std::fs::create_dir_all(profile.root()).unwrap();
    std::fs::write(
        profile.window_state(),
        r#"{"panes":["ses_a",null],"focused":1,"split_ratio":0.4,"sidebar_width":300}"#,
    )
    .unwrap();
    launch_store(cx, &profile);
    let loaded = cx.update(|cx| WindowState::load(cx));
    assert_eq!(loaded.sidebar_width, 300.);

    // The migrated file is written once, with its version, and an older
    // build still finds its four keys in it.
    cx.executor().advance_clock(WRITE_DELAY);
    cx.run_until_parked();
    let written = read(&profile.window_state());
    assert_eq!(written["version"], json!(store::VERSION));
    assert_eq!(written["panes"], json!(["ses_a", null]));
    assert_eq!(written["sidebar_width"].as_f64(), Some(300.));
}

#[gpui_kit::test]
fn a_test_without_a_profile_saves_nowhere(cx: &mut TestAppContext) {
    // `current()` is none in test builds unless the variable names one, so
    // the store keeps to memory and never reads or writes the owner's file.
    if std::env::var_os(control::discovery::PROFILE_VARIABLE).is_none() {
        cx.update(|cx| store::init(crate::profile::current(), KEYS, cx));
        cx.update(|cx| WindowState::default().save(cx));
        cx.executor().advance_clock(WRITE_DELAY * 2);
        cx.run_until_parked();
        assert_eq!(
            cx.update(|cx| WindowState::load(cx)),
            WindowState::default()
        );
    }
}

// D-015: Hideout's layout was written synchronously on the interface thread
// at each open and each split toggle. The shell's commands that change what
// it remembers write the same way: after the delay, off the thread.

#[gpui_kit::test]
fn changing_the_layout_writes_nothing_on_the_interface_thread(cx: &mut TestAppContext) {
    let directory = tempfile::tempdir().unwrap();
    let profile = profile(&directory);
    let path = profile.window_state();
    launch_store(cx, &profile);
    let mut ui = mount_shell(cx);
    ui.frame();

    let study = format!("study:{}", crate::library::fixture::SCENE);
    for (command, args) in [
        ("sidebar.toggle", json!({})),
        ("tree.open", json!({ "item": study })),
        ("viewport.map", json!({})),
        ("dock.tab", json!({ "tab": "changes" })),
    ] {
        let args = args.as_object().cloned().unwrap_or_default();
        let written_by_the_event = ui.update(|shell, window, cx| {
            shell.run_by_id(command, &args, window, cx).unwrap();
            path.exists()
        });
        assert!(
            !written_by_the_event,
            "`{command}` wrote the layout on the interface thread, inside its own event"
        );
    }
    assert!(!path.exists(), "nothing is written before the delay");
    ui.advance(WRITE_DELAY - Duration::from_millis(1));
    assert!(!path.exists(), "nothing is written before the delay");

    // The changes are written together, once, by the background writer.
    ui.advance(Duration::from_millis(1));
    let saved = read(&path);
    assert_eq!(saved["sidebar_collapsed"], json!(true));
    assert_eq!(saved["open_item"], json!(study));
    assert_eq!(saved["viewport"], json!("map"));
    assert_eq!(saved["dock_tab"], json!("changes"));
}

// The layout survives a remount.

fn layout(ui: &mut Harness<Shell>) -> Value {
    let state = ui.read(|shell, cx| shell.control_state(cx));
    json!({
        "width": state["sidebar"]["width"],
        "collapsed": state["sidebar"]["collapsed"],
        "item": state["navigation"]["item"],
        "mode": state["navigation"]["mode"],
        "dock": state["dock"]["tab"],
        "dock_shown": state["dock"]["shown"],
        "dock_height": state["dock"]["height"],
    })
}

#[gpui_kit::test]
fn the_layout_survives_a_remount(cx: &mut TestAppContext) {
    let directory = tempfile::tempdir().unwrap();
    let profile = profile(&directory);
    launch_store(cx, &profile);
    let mut ui = mount_shell(cx);
    ui.frame();

    let study = format!("study-{}", crate::library::fixture::SCENE);
    ui.click(format!("sidebar.tree.{study}"));
    let edge = ui.find("sidebar.edge").bounds.center();
    ui.drag("sidebar.edge", point(edge.x + px(40.), edge.y));
    let dock = ui.find("dock.edge").bounds.center();
    ui.drag("dock.edge", point(dock.x, dock.y - px(60.)));
    run(&mut ui, "viewport.live", json!({})).unwrap();
    run(&mut ui, "dock.tab", json!({ "tab": "runs" })).unwrap();
    run(&mut ui, "sidebar.toggle", json!({})).unwrap();
    // The glide has arrived, as a relaunch shows it at once.
    ui.advance(ui::motion::duration::GLIDE * 3);
    ui.frame();
    let before = layout(&mut ui);
    assert_eq!(
        before["item"],
        json!(format!("study:{}", crate::library::fixture::SCENE))
    );
    assert_eq!(before["mode"], json!("live"));
    assert_eq!(before["dock"], json!("runs"));
    assert_eq!(before["collapsed"], json!(true));
    assert!(before["width"].as_f64().unwrap() > 320., "{before}");
    assert!(before["dock_height"].as_f64().unwrap() > 336., "{before}");

    // The background writer has the last word; the window closes; a new
    // launch reads the file, the only thing that crosses.
    ui.advance(WRITE_DELAY);
    let window = ui.window();
    ui.cx()
        .update(|cx| window.update(cx, |_, window, _| window.remove_window()))
        .unwrap();
    drop(ui);
    launch_store(cx, &profile);
    let mut again = mount_shell(cx);
    let after = layout(&mut again);
    assert_eq!(after, before);
    again.frame().assert_no_conflicts();
}

// The window's frame.

fn screen(id: u64, uuid: &str, x: f32, width: f32, height: f32) -> Screen {
    let bounds = Bounds {
        origin: point(px(x), px(0.)),
        size: size(px(width), px(height)),
    };
    Screen {
        id: DisplayId::new(id),
        uuid: Some(uuid.into()),
        bounds,
        // A taskbar of 48 at the bottom.
        visible: Bounds {
            origin: bounds.origin,
            size: size(px(width), px(height - 48.)),
        },
    }
}

fn frame_on(display: &str, x: f32, y: f32, width: f32, height: f32, maximized: bool) -> Frame {
    Frame {
        display: Some(display.into()),
        x,
        y,
        width,
        height,
        maximized,
    }
}

fn bounds(x: f32, y: f32, width: f32, height: f32) -> Bounds<Pixels> {
    Bounds {
        origin: point(px(x), px(y)),
        size: size(px(width), px(height)),
    }
}

#[test]
fn a_first_launch_opens_centred_on_the_main_display() {
    let main = screen(1, "main", 0., 1920., 1080.);
    let placement = frame::place(&frame::MAIN, &[], std::slice::from_ref(&main), Some(&main));
    assert_eq!(
        placement,
        Placement {
            // 1320 x 860 in the 1920 x 1032 the taskbar leaves.
            bounds: bounds(300., 86., 1320., 860.),
            maximized: false,
            display: Some(DisplayId::new(1)),
        }
    );
}

#[test]
fn the_frame_comes_back_on_its_display() {
    let main = screen(1, "main", 0., 1920., 1080.);
    let side = screen(2, "side", 1920., 2560., 1440.);
    let screens = [main.clone(), side];
    let frames = [
        frame_on("side", 2100., 120., 1000., 700., false),
        frame_on("main", 40., 40., 900., 600., false),
    ];
    let placement = frame::place(&frame::MAIN, &frames, &screens, Some(&main));
    assert_eq!(placement.bounds, bounds(2100., 120., 1000., 700.));
    assert_eq!(placement.display, Some(DisplayId::new(2)));
    assert!(!placement.maximized);
}

#[test]
fn a_maximized_frame_opens_maximized_over_the_bounds_it_returns_to() {
    let main = screen(1, "main", 0., 1920., 1080.);
    let frames = [frame_on("main", 100., 80., 1000., 700., true)];
    let placement = frame::place(
        &frame::MAIN,
        &frames,
        std::slice::from_ref(&main),
        Some(&main),
    );
    assert!(placement.maximized);
    assert_eq!(
        placement.window_bounds(false),
        WindowBounds::Maximized(bounds(100., 80., 1000., 700.))
    );
    // A launch in the background never maximizes through the system, which
    // would activate the window.
    assert_eq!(
        placement.window_bounds(true),
        WindowBounds::Windowed(bounds(100., 80., 1000., 700.))
    );
}

#[test]
fn an_unplugged_display_gives_way_to_the_next_frame_or_the_centre() {
    let main = screen(1, "main", 0., 1920., 1080.);
    let screens = std::slice::from_ref(&main);
    // The side display is gone; the window was on the main one before.
    let frames = [
        frame_on("side", 2100., 120., 1000., 700., false),
        frame_on("main", 40., 40., 900., 600., false),
    ];
    assert_eq!(
        frame::place(&frame::MAIN, &frames, screens, Some(&main)).bounds,
        bounds(40., 40., 900., 600.)
    );
    // No saved display is there: centred on the main one, at the last size,
    // maximized as it was.
    let frames = [frame_on("side", 2100., 120., 1000., 700., true)];
    assert_eq!(
        frame::place(&frame::MAIN, &frames, screens, Some(&main)),
        Placement {
            bounds: bounds(460., 166., 1000., 700.),
            maximized: true,
            display: Some(DisplayId::new(1)),
        }
    );
}

#[test]
fn a_frame_is_kept_inside_its_display() {
    let main = screen(1, "main", 0., 1920., 1080.);
    let screens = std::slice::from_ref(&main);
    let place = |frame: Frame| frame::place(&frame::MAIN, &[frame], screens, Some(&main)).bounds;
    // Partly below the taskbar: moved up so the whole window shows.
    assert_eq!(
        place(frame_on("main", 1200., 700., 1000., 700., false)),
        bounds(920., 332., 1000., 700.)
    );
    // Larger than the display now is: as large as the work area.
    assert_eq!(
        place(frame_on("main", 0., 0., 3000., 2000., false)),
        bounds(0., 0., 1920., 1032.)
    );
    // Smaller than the window allows: the smallest window.
    assert_eq!(
        place(frame_on("main", 100., 100., 200., 100., false)),
        bounds(100., 100., 760., 480.)
    );
    // Its centre off the display: centred on it.
    assert_eq!(
        place(frame_on("main", 5000., 3000., 1000., 700., false)),
        bounds(460., 166., 1000., 700.)
    );
    // Without a display identifier, the display that holds its centre.
    let mut anonymous = frame_on("main", 300., 200., 1000., 700., false);
    anonymous.display = None;
    assert_eq!(place(anonymous), bounds(300., 200., 1000., 700.));
}

#[test]
fn one_frame_is_kept_per_display_the_latest_first() {
    let mut frames = Vec::new();
    for index in 0..10 {
        frames = frame::remember(
            frames,
            frame_on(&format!("display-{index}"), 0., 0., 900., 600., false),
        );
    }
    frames = frame::remember(frames, frame_on("display-9", 50., 50., 1000., 700., true));
    assert_eq!(frames.len(), 8);
    assert_eq!(
        frames[0],
        frame_on("display-9", 50., 50., 1000., 700., true)
    );
    assert_eq!(frames[1].display.as_deref(), Some("display-8"));
    // Numbers that mean nothing are dropped when the file is read.
    let stored = json!([
        { "display": "a", "x": 0, "y": 0, "width": 0, "height": 600 },
        { "display": "b", "x": 10, "y": 10, "width": 900, "height": 600 },
        { "display": "b", "x": 20, "y": 20, "width": 900, "height": 600 },
    ]);
    let read = WINDOW_FRAMES.read(Some(&stored));
    assert_eq!(read, [frame_on("b", 10., 10., 900., 600., false)]);
}

#[gpui_kit::test]
fn the_frame_follows_the_window_and_is_written_after_the_delay(cx: &mut TestAppContext) {
    let directory = tempfile::tempdir().unwrap();
    let profile = profile(&directory);
    launch_store(cx, &profile);
    let mut ui = mount_shell(cx);
    ui.update(|_, window, cx| frame::follow(&frame::MAIN, window, cx));
    let window = ui.window();

    ui.cx()
        .simulate_window_resize(window, size(px(1000.), px(700.)));
    ui.settle();
    let frames = ui.read(|_, cx| store::get(&WINDOW_FRAMES, cx));
    assert_eq!(frames.len(), 1);
    assert_eq!((frames[0].width, frames[0].height), (1000., 700.));
    assert!(frames[0].display.is_some(), "the display is named");
    assert!(!profile.window_state().exists());

    ui.advance(WRITE_DELAY);
    let saved = read(&profile.window_state());
    assert_eq!(saved["window_frames"][0]["width"], json!(1000.0));
    assert_eq!(saved["window_frames"][0]["height"], json!(700.0));
}

#[gpui_kit::test]
fn the_window_losing_the_focus_writes_without_waiting(cx: &mut TestAppContext) {
    let directory = tempfile::tempdir().unwrap();
    let profile = profile(&directory);
    launch_store(cx, &profile);
    let mut ui = mount_shell(cx);
    ui.update(|_, window, cx| {
        frame::follow(&frame::MAIN, window, cx);
        window.activate_window();
    });
    let window = ui.window();
    ui.cx()
        .simulate_window_resize(window, size(px(1100.), px(720.)));
    ui.settle();
    assert!(!profile.window_state().exists(), "the delay has not ended");

    gpui_kit::VisualTestContext::from_window(window, ui.cx()).deactivate_window();
    ui.settle();
    let saved = read(&profile.window_state());
    assert_eq!(saved["window_frames"][0]["width"], json!(1100.0));
}
