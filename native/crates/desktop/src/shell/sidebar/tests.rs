//! The sidebar column: its glide, its collapse from every place that asks
//! for it, where the keyboard goes, its edge, and its memory across a
//! launch.

use super::{Glide, clamp_width, target};
use crate::commands::Command;
use crate::profile::Profile;
use crate::shell::{Resize, Shell};
use crate::state::{KEYS, SIDEBAR_COLLAPSED};
use crate::store::{self, WRITE_DELAY};
use crate::testing::{facts, mount_shell, press, run};
use gpui_kit::{MouseButton, TestAppContext, point, px};
use serde_json::{Value, json};
use std::cell::Cell;
use std::rc::Rc;
use std::time::Duration;
use ui::metrics::{SIDEBAR_MAX, SIDEBAR_MIN, SIDEBAR_WIDTH};
use ui::motion::{self, Preference, duration};
use ui::testkit::Harness;

/// Long enough for the glide to come to rest over any width.
const SETTLE: Duration = Duration::from_millis(720);

fn ms(milliseconds: u64) -> Duration {
    Duration::from_millis(milliseconds)
}

/// Where the detail starts: the width the sidebar column takes on screen.
fn detail_x(ui: &mut Harness<Shell>) -> f32 {
    ui.find("main").bounds.x
}

fn width(ui: &mut Harness<Shell>) -> f32 {
    ui.read(|shell, _| shell.column.width.as_f32())
}

fn sidebar_state(ui: &mut Harness<Shell>) -> Value {
    ui.read(|shell, cx| shell.control_state(cx))["sidebar"].clone()
}

/// The strongest fill painted as a line inside a resize grip: a quad no
/// wider than the grip, running most of its height.
fn line(ui: &mut Harness<Shell>, grip: &str) -> f32 {
    let area = ui.find(grip).bounds;
    ui.paint()
        .iter()
        .filter(|paint| {
            let bounds = paint.bounds;
            bounds.width <= area.width
                && bounds.x >= area.x - 0.5
                && bounds.x + bounds.width <= area.x + area.width + 0.5
                && bounds.height >= area.height / 2.
        })
        .filter_map(|paint| paint.fill)
        .map(|fill| fill.a)
        .fold(0., f32::max)
}

// The glide, without a window.

#[test]
fn the_glide_slides_the_sidebar_rather_than_squeezing_it() {
    let width = px(320.);
    let open = Glide::at_rest(width, false);
    assert_eq!(open.shown, width);
    assert!(open.drawn() && open.grabbable());
    assert_eq!((open.progress(), open.offset()), (0., px(0.)));

    let gone = Glide::at_rest(width, true);
    assert_eq!(gone.shown, px(0.));
    assert!(!gone.drawn() && !gone.grabbable());
    assert_eq!(gone.progress(), 1.);

    // A quarter of the way out: the content keeps its width and slides.
    let leaving = Glide {
        width,
        shown: px(240.),
        collapsed: true,
    };
    assert_eq!(leaving.progress(), 0.25);
    assert_eq!(leaving.offset(), px(-80.));
    assert_eq!(leaving.content_width(), width);
    assert!(
        leaving.drawn() && !leaving.grabbable(),
        "no edge on the way out"
    );
    // On the way back, the edge can be grabbed again.
    assert!(
        Glide {
            collapsed: false,
            ..leaving
        }
        .grabbable()
    );

    // A width gliding down after a reset lays the content out as it passes.
    let narrowing = Glide {
        width,
        shown: px(400.),
        collapsed: false,
    };
    assert_eq!(narrowing.progress(), 0.);
    assert_eq!(narrowing.offset(), px(0.));
    assert_eq!(narrowing.content_width(), px(400.));

    assert_eq!(target(width, false), width);
    assert_eq!(target(width, true), px(0.));
}

#[test]
fn a_width_stays_within_the_reference_bounds() {
    // SH-23: minimum 300, ideal 320, maximum 480.
    assert_eq!(
        (SIDEBAR_MIN, SIDEBAR_WIDTH, SIDEBAR_MAX),
        (px(300.), px(320.), px(480.))
    );
    assert_eq!(clamp_width(px(12.)), SIDEBAR_MIN);
    assert_eq!(clamp_width(px(355.)), px(355.));
    assert_eq!(clamp_width(px(9000.)), SIDEBAR_MAX);
}

// Collapsing and bringing it back.

#[gpui_kit::test]
fn the_hide_button_slides_the_sidebar_away_and_show_sidebar_brings_it_back(
    cx: &mut TestAppContext,
) {
    let mut ui = mount_shell(cx);
    let width = width(&mut ui);
    assert_eq!(width, SIDEBAR_WIDTH.as_f32());
    let tree = ui.frame();
    let hide = tree.expect("sidebar.hide");
    assert_eq!(hide.label, "Hide sidebar");
    assert_eq!(hide.command.as_deref(), Some("sidebar.toggle"));
    assert!(!tree.contains("toolbar.sidebar"));
    assert_eq!(detail_x(&mut ui), width);

    ui.click("sidebar.hide");
    assert!(facts(&mut ui).sidebar_collapsed);
    // The glide starts from where the column is, and goes on frame by frame.
    assert_eq!(detail_x(&mut ui), width);
    ui.advance(ms(60));
    let midway = detail_x(&mut ui);
    assert!(midway > 0. && midway < width, "{midway}");
    let tree = ui.frame();
    let sidebar = tree.expect("sidebar").bounds;
    assert_eq!(sidebar.width, width, "the sidebar slides, at its own width");
    assert!((sidebar.x + width - midway).abs() < 0.5, "{sidebar:?}");
    assert!(!tree.contains("sidebar.edge"), "no edge on the way out");
    assert!(
        tree.contains("toolbar.sidebar"),
        "the way back opens as the sidebar leaves"
    );

    ui.advance(SETTLE);
    let tree = ui.frame();
    assert_eq!(detail_x(&mut ui), 0.);
    for gone in ["sidebar", "sidebar.hide", "sidebar.edge"] {
        assert!(!tree.contains(gone), "`{gone}` is not drawn once collapsed");
    }
    let show = tree.expect("toolbar.sidebar");
    assert_eq!(show.label, "Show sidebar");
    assert_eq!(show.command.as_deref(), Some("sidebar.toggle"));
    assert!(!show.states.clipped);
    let state = sidebar_state(&mut ui);
    assert_eq!(state["collapsed"], json!(true));
    assert_eq!(state["shown"], json!(0.));
    assert_eq!(state["width"], json!(width), "the width is kept");

    ui.click("toolbar.sidebar");
    assert!(!facts(&mut ui).sidebar_collapsed);
    ui.advance(ms(60));
    let midway = detail_x(&mut ui);
    assert!(midway > 0. && midway < width, "{midway}");
    ui.advance(SETTLE);
    let tree = ui.frame();
    assert_eq!(detail_x(&mut ui), width);
    assert!(tree.contains("sidebar.hide") && tree.contains("sidebar.edge"));
    assert!(!tree.contains("toolbar.sidebar"));
    assert_eq!(sidebar_state(&mut ui)["shown"], json!(width));
    tree.assert_no_conflicts();
}

/// README conflict C8: the glide spring, arriving in the reference's
/// 240 ms, its eye-level arrival being all but 1 percent of the travel.
#[gpui_kit::test]
fn the_glide_arrives_in_the_reference_time(cx: &mut TestAppContext) {
    // The share of its way the column has gone `after` the toggle.
    let travel = |collapse: bool, after: Duration, cx: &mut TestAppContext| {
        // Each window starts where the toggle leaves from.
        cx.update(|cx| store::set(&SIDEBAR_COLLAPSED, !collapse, cx));
        let mut ui = mount_shell(cx);
        let width = width(&mut ui);
        ui.frame();
        run(&mut ui, "sidebar.toggle", json!({})).unwrap();
        ui.frame();
        ui.advance(after);
        let shown = detail_x(&mut ui);
        let gone = if collapse { width - shown } else { shown };
        gone / width
    };
    for collapse in [true, false] {
        let arrived = travel(collapse, duration::GLIDE, cx);
        assert!(arrived >= 0.985, "{collapse}: {arrived} at 240 ms");
        let before = travel(collapse, duration::GLIDE.mul_f32(0.8), cx);
        assert!(before < 0.97, "{collapse}: {before} at 192 ms");
    }
}

#[gpui_kit::test]
fn the_chord_and_the_command_toggle_it_alike(cx: &mut TestAppContext) {
    let mut ui = mount_shell(cx);
    ui.frame();
    press(&mut ui, Command::SidebarToggle);
    assert!(facts(&mut ui).sidebar_collapsed, "the chord collapses it");
    run(&mut ui, "sidebar.toggle", json!({})).unwrap();
    assert!(
        !facts(&mut ui).sidebar_collapsed,
        "the command brings it back"
    );
}

#[gpui_kit::test]
fn a_toggle_during_the_glide_turns_back_from_where_the_column_is(cx: &mut TestAppContext) {
    let mut ui = mount_shell(cx);
    let width = width(&mut ui);
    ui.frame();
    run(&mut ui, "sidebar.toggle", json!({})).unwrap();
    ui.frame();
    ui.advance(ms(80));
    let at_turn = detail_x(&mut ui);
    assert!(at_turn > 0. && at_turn < width, "{at_turn}");

    run(&mut ui, "sidebar.toggle", json!({})).unwrap();
    let just_after = detail_x(&mut ui);
    assert!(
        (just_after - at_turn).abs() < 1.,
        "no jump at the turn: {at_turn} then {just_after}"
    );
    // Its speed carries it on for a moment before it turns.
    ui.advance(ms(8));
    assert!(detail_x(&mut ui) <= at_turn, "it reversed on the spot");
    ui.advance(SETTLE);
    assert_eq!(detail_x(&mut ui), width);
    assert!(ui.frame().contains("sidebar.edge"));
}

#[gpui_kit::test]
fn under_reduced_motion_the_sidebar_goes_and_comes_back_at_once(cx: &mut TestAppContext) {
    let mut ui = mount_shell(cx);
    let width = width(&mut ui);
    cx.update(|cx| motion::set_preference(Preference::Reduce, cx));
    ui.frame();

    run(&mut ui, "sidebar.toggle", json!({})).unwrap();
    let tree = ui.frame();
    assert_eq!(detail_x(&mut ui), 0.);
    assert!(!tree.contains("sidebar"));
    assert!(tree.contains("toolbar.sidebar"));
    assert_eq!(ui.read(|shell, _| shell.column.glide.progress()), 1.);

    run(&mut ui, "sidebar.toggle", json!({})).unwrap();
    let tree = ui.frame();
    assert_eq!(detail_x(&mut ui), width);
    assert!(tree.contains("sidebar.edge"));
    assert!(!tree.contains("toolbar.sidebar"));
}

// The keyboard.

fn give_the_keyboard_to(ui: &mut Harness<Shell>, id: &str) {
    ui.frame();
    ui.update(|_, window, cx| {
        let handle = ui::automation::focus_handle(window, id).expect("it takes the keyboard");
        window.focus(&handle, cx);
    });
    assert!(ui.find(id).states.focused);
}

/// Hideout gives the keyboard to the open chat's message box when the
/// sidebar leaves under it; the shell has no message box, so its root takes
/// it at once, before the sidebar has finished leaving.
#[gpui_kit::test]
fn a_collapse_takes_the_keyboard_out_of_the_sidebar_to_the_window(cx: &mut TestAppContext) {
    let mut ui = mount_shell(cx);
    give_the_keyboard_to(&mut ui, "sidebar.settings");
    press(&mut ui, Command::SidebarToggle);
    let tree = ui.frame();
    assert!(tree.contains("sidebar"), "still on its way out");
    assert!(!tree.expect("sidebar.settings").states.focused);
    let root = ui.update(|shell, window, _| shell.focus.is_focused(window));
    assert!(root, "the window has the keyboard");
}

#[gpui_kit::test]
fn without_a_message_box_the_keyboard_goes_to_the_window(cx: &mut TestAppContext) {
    let mut ui = mount_shell(cx);
    give_the_keyboard_to(&mut ui, "sidebar.hide");
    ui.click("sidebar.hide");
    ui.advance(SETTLE);
    let root = ui.update(|shell, window, _| shell.focus.is_focused(window));
    assert!(root, "the window keeps the keyboard");
    // So its chords still work.
    let study = format!("study:{}", crate::library::fixture::SCENE);
    run(&mut ui, "tree.open", json!({ "item": study })).unwrap();
    press(&mut ui, Command::ViewportMap);
    assert_eq!(
        ui.read(|shell, cx| shell.control_state(cx))["navigation"]["mode"],
        json!("map")
    );
}

// The edge.

/// D-012: the sidebar edge showed a resize cursor but no line, unlike
/// Hideout's split divider, which lit only with the pointer on its 2 px
/// line. Both handles now light a line anywhere over their grip, and keep
/// it while they are dragged; the shell has the edge alone.
#[gpui_kit::test]
fn the_edge_shows_its_line_under_the_pointer_and_while_dragged(cx: &mut TestAppContext) {
    let mut ui = mount_shell(cx);
    let grip = "sidebar.edge";
    ui.hover(point(px(-1.), px(-1.)));
    ui.advance(duration::HOVER_OUT);
    assert_eq!(line(&mut ui, grip), 0., "`{grip}` draws no line at rest");

    // Near the side of the grip, off the line itself.
    let area = ui.find(grip).bounds;
    let side = point(px(area.x + 1.), px(area.y + area.height / 2.));
    ui.hover(side);
    ui.advance(duration::HOVER_IN);
    assert!(ui.find(grip).states.hovered);
    assert!(
        line(&mut ui, grip) > 0.,
        "`{grip}` draws its line under the pointer"
    );

    // Dragged, the line stays while the pointer runs ahead of it.
    ui.mouse_down(side, MouseButton::Left);
    ui.hover(point(px(area.x - 40.), px(area.y + area.height / 2.)));
    ui.advance(duration::HOVER_OUT);
    assert!(ui.find(grip).states.pressed, "`{grip}` is being dragged");
    assert!(line(&mut ui, grip) > 0., "`{grip}` keeps its line");
    ui.mouse_up(point(px(area.x - 40.), px(area.y + 1.)), MouseButton::Left);
}

#[gpui_kit::test]
fn the_edge_follows_the_pointer_within_its_bounds_and_a_double_click_restores_it(
    cx: &mut TestAppContext,
) {
    let mut ui = mount_shell(cx);
    ui.frame();
    let edge = ui.find("sidebar.edge");
    assert_eq!(edge.command.as_deref(), Some("sidebar.reset_width"));
    assert_eq!(edge.value.as_deref(), Some("320"));

    // The column follows the pointer without gliding behind it.
    ui.drag("sidebar.edge", point(px(400.), px(400.)));
    assert_eq!(width(&mut ui), 400.);
    assert_eq!(detail_x(&mut ui), 400.);
    ui.drag("sidebar.edge", point(px(100.), px(400.)));
    assert_eq!(width(&mut ui), SIDEBAR_MIN.as_f32());
    ui.drag("sidebar.edge", point(px(1000.), px(400.)));
    assert_eq!(width(&mut ui), SIDEBAR_MAX.as_f32());
    assert_eq!(detail_x(&mut ui), SIDEBAR_MAX.as_f32());
    assert_eq!(ui.find("sidebar.edge").value.as_deref(), Some("480"));

    // A move that no frame drew before the release still lands at once (the
    // harness draws after every event, so the state is set as such a move
    // leaves it).
    ui.drag("sidebar.edge", point(px(400.), px(400.)));
    assert_eq!(detail_x(&mut ui), 400.);
    ui.update(|shell, _, _| {
        shell.resizing = Some(Resize::Sidebar);
        shell.column.width = px(440.);
    });
    ui.update(|shell, _, cx| shell.end_resize(cx));
    assert_eq!(
        detail_x(&mut ui),
        440.,
        "the last pixels of a drag do not glide"
    );
    ui.drag("sidebar.edge", point(px(1000.), px(400.)));

    // A click that does not move ends on the grip, which lets go of it:
    // the window behind never sees that release.
    ui.click("sidebar.edge");
    assert!(!ui.find("sidebar.edge").states.pressed);

    // A double click goes back to the default width, gliding there.
    ui.double_click("sidebar.edge");
    assert!(!ui.find("sidebar.edge").states.pressed);
    assert_eq!(width(&mut ui), SIDEBAR_WIDTH.as_f32());
    ui.advance(ms(60));
    let midway = detail_x(&mut ui);
    assert!(
        midway < SIDEBAR_MAX.as_f32() && midway > SIDEBAR_WIDTH.as_f32(),
        "{midway}"
    );
    ui.advance(SETTLE);
    assert_eq!(detail_x(&mut ui), SIDEBAR_WIDTH.as_f32());
}

// Memory.

#[gpui_kit::test]
fn the_sidebar_comes_back_collapsed_after_a_relaunch(cx: &mut TestAppContext) {
    let directory = tempfile::tempdir().unwrap();
    let profile = Profile::new(directory.path().join("profile"));
    let launch = |cx: &mut TestAppContext| {
        cx.update(|cx| store::init(Some(&profile), KEYS, cx));
        store::tests::forget_at_the_end(cx);
    };
    launch(cx);
    let mut ui = mount_shell(cx);
    ui.frame();
    run(&mut ui, "sidebar.toggle", json!({})).unwrap();
    ui.advance(WRITE_DELAY);
    let written: Value =
        serde_json::from_str(&std::fs::read_to_string(profile.window_state()).unwrap()).unwrap();
    assert_eq!(written["sidebar_collapsed"], json!(true));

    // The window closes; a new launch reads the file.
    let window = ui.window();
    ui.cx()
        .update(|cx| window.update(cx, |_, window, _| window.remove_window()))
        .unwrap();
    drop(ui);
    launch(cx);
    assert!(cx.update(|cx| store::get(&SIDEBAR_COLLAPSED, cx)));
    let mut again = mount_shell(cx);
    // Collapsed from the first frame, without a glide.
    let tree = again.frame();
    assert!(!tree.contains("sidebar"));
    assert!(tree.contains("toolbar.sidebar"));
    assert_eq!(detail_x(&mut again), 0.);
    assert_eq!(again.read(|shell, _| shell.column.glide.progress()), 1.);

    // And it comes back where it was.
    again.click("toolbar.sidebar");
    again.advance(SETTLE);
    assert_eq!(detail_x(&mut again), SIDEBAR_WIDTH.as_f32());
}

#[gpui_kit::test]
fn a_change_of_the_flag_elsewhere_redraws_the_window(cx: &mut TestAppContext) {
    let mut ui = mount_shell(cx);
    ui.frame();
    let notified = Rc::new(Cell::new(0));
    let shell = ui.view().clone();
    let counter = notified.clone();
    cx.update(|cx| {
        cx.observe(&shell, move |_, _| counter.set(counter.get() + 1))
            .detach()
    });
    ui.settle();
    notified.set(0);

    // As another window, or a reset of the interface state, would.
    cx.update(|cx| store::set(&SIDEBAR_COLLAPSED, true, cx));
    ui.settle();
    assert!(notified.get() >= 1, "the window is asked to redraw");

    ui.frame();
    ui.advance(SETTLE);
    let tree = ui.frame();
    assert!(!tree.contains("sidebar"));
    assert!(tree.contains("toolbar.sidebar"));
}
