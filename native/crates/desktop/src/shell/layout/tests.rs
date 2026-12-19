//! The layout at every width: its rules without a window, then the real
//! window resized across them.

use super::Layout;
use crate::commands::{Command, Refusal};
use crate::library::fixture::SCENE;
use crate::shell::Shell;
use crate::shell::sidebar::OVERLAY;
use crate::state::SIDEBAR_COLLAPSED;
use crate::store;
use crate::testing::{WINDOW_SIZE, facts, mount_shell, press, run};
use gpui_kit::{TestAppContext, point, px, size};
use serde_json::{Value, json};
use std::time::Duration;
use ui::automation::Tree;
use ui::metrics::{PANE_MIN, SIDEBAR_DOCKS_FROM, SIDEBAR_MAX, SIDEBAR_WIDTH, TITLE_BAR};
use ui::testkit::Harness;

/// Long enough for the sidebar's glides to come to rest.
const SETTLE: Duration = Duration::from_millis(720);

/// The thresholds in logical pixels, as the tests give the window's width.
fn docks_from() -> f32 {
    SIDEBAR_DOCKS_FROM.as_f32()
}

fn detail_min() -> f32 {
    PANE_MIN.as_f32()
}

// The rules, without a window.

#[test]
fn the_thresholds_are_the_design_systems_and_keep_their_values() {
    // 01-gaps 4: about 900 px for the sidebar, 360 px the detail (F-037).
    assert_eq!((SIDEBAR_DOCKS_FROM, PANE_MIN), (px(900.), px(360.)));
}

#[test]
fn the_sidebar_docks_from_its_threshold_and_only_beside_a_detail_of_its_minimum() {
    let sidebar = SIDEBAR_WIDTH;
    // One threshold, crossed once: nothing changes on either side of it.
    let floats: Vec<bool> = (800..1000)
        .map(|width| Layout::new(size(px(width as f32), px(WINDOW_SIZE.1)), sidebar).floats)
        .collect();
    let flips = floats.windows(2).filter(|pair| pair[0] != pair[1]).count();
    assert_eq!(flips, 1);
    assert!(Layout::new(size(px(docks_from() - 1.), px(WINDOW_SIZE.1)), sidebar).floats);
    assert!(!Layout::new(size(px(docks_from()), px(WINDOW_SIZE.1)), sidebar).floats);
    assert!(Layout::new(size(px(760.), px(WINDOW_SIZE.1)), sidebar).floats);

    // The detail's minimum holds too, but with one detail it never binds:
    // at the threshold, the widest sidebar still leaves it more than 360 px.
    // Hideout's split, two panes of 360 px each, is where it binds.
    assert!(SIDEBAR_MAX.as_f32() + 1. + detail_min() < docks_from());
    assert!(!Layout::new(size(px(docks_from()), px(WINDOW_SIZE.1)), SIDEBAR_MAX).floats);
    let room = Layout::new(size(px(docks_from()), px(WINDOW_SIZE.1)), SIDEBAR_MAX).sidebar_room();
    assert_eq!(room, px(docks_from() - 1. - detail_min()));
    assert!(room > SIDEBAR_MAX);
}

// The window, resized.

fn resize(ui: &mut Harness<Shell>, width: f32) {
    let window = ui.window();
    ui.cx()
        .simulate_window_resize(window, size(px(width), px(WINDOW_SIZE.1)));
    ui.frame();
    ui.advance(SETTLE);
}

fn state(ui: &mut Harness<Shell>) -> Value {
    ui.read(|shell, cx| shell.control_state(cx))
}

/// Where the main column starts.
fn detail_x(ui: &mut Harness<Shell>) -> f32 {
    ui.find("main").bounds.x
}

/// What is drawn past the window's sides, or under its buttons from the
/// title bar: each as a line naming the node and where it lies.
fn misplaced(tree: &Tree, width: f32) -> Vec<String> {
    let mut wrong = Vec::new();
    let minimize = tree.get("titlebar.minimize").map(|node| node.bounds.x);
    for node in tree.nodes.iter().filter(|node| !node.states.clipped) {
        let bounds = node.bounds;
        let right = bounds.x + bounds.width;
        if bounds.x < -0.5 || right > width + 0.5 {
            wrong.push(format!("{} outside: {}..{}", node.id, bounds.x, right));
        }
        let in_title_bar = bounds.y < TITLE_BAR.as_f32() && bounds.y + bounds.height > 0.;
        if let Some(minimize) = minimize
            && in_title_bar
            && node.role.is_interactive()
            && !node.id.starts_with("titlebar.")
            && right > minimize + 0.5
            && bounds.x < width
        {
            wrong.push(format!(
                "{} under the window buttons: {}..{}",
                node.id, bounds.x, right
            ));
        }
    }
    wrong
}

#[gpui_kit::test]
fn a_narrow_window_puts_the_sidebar_away_and_keeps_the_persons_choice(cx: &mut TestAppContext) {
    let mut ui = mount_shell(cx);
    ui.frame();
    assert_eq!(detail_x(&mut ui), SIDEBAR_WIDTH.as_f32());
    assert_eq!(state(&mut ui)["layout"]["sidebar"], json!("docked"));

    resize(&mut ui, docks_from() - 1.);
    let tree = ui.frame();
    assert!(!tree.contains("sidebar"), "the column closed");
    assert_eq!(detail_x(&mut ui), 0.);
    let show = tree.expect("toolbar.sidebar");
    assert_eq!(show.label, "Show sidebar");
    let sidebar = &state(&mut ui)["sidebar"];
    assert_eq!(sidebar["floating"], json!(true));
    assert_eq!(
        sidebar["collapsed"],
        json!(false),
        "the flag is the person's"
    );
    assert!(facts(&mut ui).sidebar_collapsed, "what the person sees");
    assert!(!cx.update(|cx| store::get(&SIDEBAR_COLLAPSED, cx)));

    // Room again: the sidebar comes back where the person left it.
    resize(&mut ui, docks_from());
    assert!(ui.frame().contains("sidebar.hide"));
    assert_eq!(detail_x(&mut ui), SIDEBAR_WIDTH.as_f32());

    // Collapsed by the person, it stays collapsed across both thresholds.
    run(&mut ui, "sidebar.toggle", json!({})).unwrap();
    ui.advance(SETTLE);
    resize(&mut ui, 800.);
    resize(&mut ui, 1320.);
    assert!(!ui.frame().contains("sidebar"));
    assert!(cx.update(|cx| store::get(&SIDEBAR_COLLAPSED, cx)));
}

#[gpui_kit::test]
fn show_sidebar_opens_it_over_the_detail_until_a_press_puts_it_away(cx: &mut TestAppContext) {
    let mut ui = mount_shell(cx);
    resize(&mut ui, 820.);
    assert!(!ui.frame().contains("sidebar"));

    ui.click("toolbar.sidebar");
    ui.advance(SETTLE);
    let tree = ui.frame();
    let over = tree.expect(OVERLAY);
    assert_eq!(over.bounds.x, 0.);
    assert_eq!(over.bounds.width, SIDEBAR_WIDTH.as_f32());
    assert!(
        tree.subtree(OVERLAY)
            .iter()
            .any(|node| &*node.id == "sidebar.tree")
    );
    // Over the detail: it keeps the whole window.
    assert_eq!(detail_x(&mut ui), 0.);
    assert!(!facts(&mut ui).sidebar_collapsed);
    assert!(
        !cx.update(|cx| store::get(&SIDEBAR_COLLAPSED, cx)),
        "the flag is untouched"
    );
    tree.assert_no_conflicts();
    assert!(
        misplaced(&tree, 820.).is_empty(),
        "{:?}",
        misplaced(&tree, 820.)
    );

    // A press on the detail beside it puts it away.
    ui.click(point(px(700.), px(400.)));
    ui.advance(SETTLE);
    assert!(!ui.frame().contains(OVERLAY));

    // An item picked from it opens, and the sidebar goes, as Hideout's does
    // when a chat opens from it.
    run(&mut ui, "sidebar.toggle", json!({})).unwrap();
    ui.advance(SETTLE);
    ui.click(format!("sidebar.tree.study-{SCENE}"));
    ui.advance(SETTLE);
    let tree = ui.frame();
    assert!(tree.contains("viewport") && !tree.contains(OVERLAY));

    // Its hide button puts it away.
    run(&mut ui, "sidebar.toggle", json!({})).unwrap();
    ui.advance(SETTLE);
    assert!(ui.frame().contains(OVERLAY));
    ui.click("sidebar.hide");
    ui.advance(SETTLE);
    assert!(!ui.frame().contains(OVERLAY));

    // Open over the detail when the window widens, the sidebar takes its
    // column at once, and only once.
    run(&mut ui, "sidebar.toggle", json!({})).unwrap();
    ui.advance(SETTLE);
    let window = ui.window();
    ui.cx()
        .simulate_window_resize(window, size(px(1320.), px(WINDOW_SIZE.1)));
    let tree = ui.frame();
    assert!(!tree.contains(OVERLAY));
    tree.assert_no_conflicts();
    ui.advance(SETTLE);
    assert_eq!(
        ui.find("main").bounds.x,
        SIDEBAR_WIDTH.as_f32(),
        "docked again"
    );
    assert_eq!(state(&mut ui)["sidebar"]["open_over"], json!(false));
}

/// Whether the sidebar open over the detail holds the keyboard.
fn over_has_the_keyboard(ui: &mut Harness<Shell>) -> bool {
    ui.update(|shell, window, cx| shell.column.float_focus.contains_focused(window, cx))
}

#[gpui_kit::test]
fn escape_closes_the_sidebar_over_the_detail_and_gives_the_keyboard_back(cx: &mut TestAppContext) {
    let mut ui = mount_shell(cx);
    run(
        &mut ui,
        "tree.open",
        json!({ "item": format!("study:{SCENE}") }),
    )
    .unwrap();
    resize(&mut ui, 820.);
    let root =
        |ui: &mut Harness<Shell>| ui.update(|shell, window, _| shell.focus.is_focused(window));
    assert!(root(&mut ui));
    // Without the sidebar over the detail, there is nothing to close.
    assert_eq!(
        run(&mut ui, "sidebar.close", json!({})),
        Err(Refusal::Disabled(
            "The sidebar is not open over the detail."
        ))
    );

    // Ctrl+B: the sidebar opens over the detail and takes the keyboard, as
    // a popover does.
    press(&mut ui, Command::SidebarToggle);
    ui.advance(SETTLE);
    // Keys go through the frame last drawn: the sidebar is in it.
    assert!(ui.frame().contains(OVERLAY));
    assert!(over_has_the_keyboard(&mut ui));
    assert!(facts(&mut ui).sidebar_over);
    // The window's chords still work from it.
    press(&mut ui, Command::ViewportLive);
    ui.frame();
    assert_eq!(state(&mut ui)["navigation"]["mode"], json!("live"));
    assert!(over_has_the_keyboard(&mut ui));

    // Escape closes it and the window has the keyboard again.
    ui.press("escape");
    ui.advance(SETTLE);
    assert!(!ui.frame().contains(OVERLAY));
    assert!(!facts(&mut ui).sidebar_over);
    assert!(root(&mut ui), "the window has the keyboard again");
    // So its chords still work.
    press(&mut ui, Command::ViewportBoard);
    ui.frame();
    assert_eq!(state(&mut ui)["navigation"]["mode"], json!("board"));

    // A control of the sidebar holding the keyboard closes it too, and the
    // keyboard goes back where it was before the sidebar opened.
    run(&mut ui, "sidebar.toggle", json!({})).unwrap();
    ui.advance(SETTLE);
    ui.frame();
    ui.update(|_, window, cx| {
        let settings = ui::automation::focus_handle(window, "sidebar.settings").unwrap();
        window.focus(&settings, cx);
    });
    assert!(ui.find("sidebar.settings").states.focused);
    ui.press("escape");
    ui.advance(SETTLE);
    assert!(!ui.frame().contains(OVERLAY));
    // Ctrl+1 gave the board the keyboard before the sidebar opened.
    assert!(
        ui.find("viewport.board.stage").states.focused,
        "the keyboard is back on the board"
    );
}

#[gpui_kit::test]
fn the_edge_stops_where_the_detail_would_fall_under_its_minimum(cx: &mut TestAppContext) {
    let mut ui = mount_shell(cx);
    resize(&mut ui, 1000.);
    assert_eq!(state(&mut ui)["layout"]["sidebar"], json!("docked"));

    // 1000 less the hairline and the detail's minimum leaves the sidebar 639
    // px, past its own maximum: the maximum holds. Docked from 900 px, the
    // room is at least 539 px, so with these metrics the sidebar's maximum
    // always stops the edge before the detail's minimum would.
    ui.drag("sidebar.edge", point(px(990.), px(400.)));
    let width = ui.read(|shell, _| shell.column.width.as_f32());
    assert_eq!(width, SIDEBAR_MAX.as_f32());
    assert!(docks_from() - 1. - detail_min() > SIDEBAR_MAX.as_f32());
    let detail = state(&mut ui)["layout"]["detail_width"].as_f64().unwrap();
    assert!(detail >= detail_min() as f64, "{detail}");
    assert_eq!(state(&mut ui)["layout"]["sidebar"], json!("docked"));
    // And back to its minimum.
    ui.drag("sidebar.edge", point(px(10.), px(400.)));
    let width = ui.read(|shell, _| shell.column.width.as_f32());
    assert_eq!(width, ui::metrics::SIDEBAR_MIN.as_f32());
}

/// D-007: at every width from the minimum, with the sidebar docked,
/// floating or collapsed, on the overview, a study and the styles, nothing
/// is drawn past the window's sides and no control of the title bar lies
/// under the window's buttons.
#[gpui_kit::test]
fn at_every_width_the_headers_fit_beside_the_window_buttons(cx: &mut TestAppContext) {
    let mut ui = mount_shell(cx);
    // The sidebar as wide as it goes, as in the captures of D-007.
    ui.drag("sidebar.edge", point(SIDEBAR_MAX, px(400.)));
    let widths = [
        760.,
        800.,
        docks_from() - 1.,
        docks_from(),
        1000.,
        1150.,
        1201.,
        1320.,
        1600.,
    ];
    let study = format!("study:{SCENE}");
    for section in ["overview", study.as_str(), "styles"] {
        run(&mut ui, "tree.open", json!({ "item": section })).unwrap();
        for collapsed in [false, true] {
            if collapsed != cx.update(|cx| store::get(&SIDEBAR_COLLAPSED, cx)) {
                cx.update(|cx| store::set(&SIDEBAR_COLLAPSED, collapsed, cx));
            }
            for width in widths {
                resize(&mut ui, width);
                let tree = ui.frame();
                let wrong = misplaced(&tree, width);
                assert!(
                    wrong.is_empty(),
                    "{section}, collapsed {collapsed}, {width} px: {wrong:#?}"
                );
                tree.assert_no_conflicts();
                let detail = state(&mut ui)["layout"]["detail_width"].as_f64().unwrap();
                assert!(detail >= detail_min() as f64, "{width} px: {detail}");
            }
        }
    }
}
