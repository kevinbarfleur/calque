//! The menu in a window, driven as a person drives it: where it hangs, its
//! keys, where the keyboard goes, what closes it, its motion and its nodes.

use super::{Action, Menu, MenuItem, Submenu};
use crate::automation::{Role, Tree};
use crate::motion::{self, Preference, duration};
use crate::overlay::{Anchor, Dismiss, Placement};
use crate::testkit::{self, Harness, Options};
use crate::theme::{ActiveTheme as _, over};
use crate::tokens::space;
use crate::{Button, Scheme};
use gpui_kit::{
    AppContext as _, Context, Hsla, InteractiveElement as _, IntoElement, ParentElement as _,
    Pixels, Point, Render, StatefulInteractiveElement as _, Styled as _, TestAppContext,
    VisualTestContext, Window, div, point, px,
};
use std::cell::RefCell;
use std::rc::Rc;
use std::time::Duration;

const SETTLED: Duration = duration::MENU;

type Chosen = Rc<RefCell<Vec<&'static str>>>;

/// A window with one trigger and its menu, which records what it is asked.
struct Demo {
    open: bool,
    anchor: Anchor,
    placement: Placement,
    /// Where the trigger sits.
    at: Point<Pixels>,
    items: Vec<MenuItem>,
    max_height: Option<Pixels>,
    /// A container that clips the trigger, and a panel drawn after it over
    /// the space below, as a pane and its neighbour.
    clipped: bool,
    closed: Vec<Dismiss>,
    panel_clicks: usize,
}

fn items(chosen: &Chosen) -> Vec<MenuItem> {
    let pick = |id: &'static str| {
        let chosen = chosen.clone();
        move |_: &mut Window, _: &mut gpui_kit::App| chosen.borrow_mut().push(id)
    };
    vec![
        Action::new("open", "Open")
            .shortcut(Some("Ctrl+O".into()))
            .command("file.open")
            .on_select(pick("open"))
            .into(),
        Action::new("rename", "Rename")
            .on_select(pick("rename"))
            .into(),
        Action::new("archive", "Archive")
            .disabled("Nothing to archive")
            .on_select(pick("archive"))
            .into(),
        MenuItem::separator(),
        MenuItem::section(
            "view",
            Some("View".into()),
            vec![
                Action::new("compact", "Compact")
                    .checked(true)
                    .on_select(pick("compact"))
                    .into(),
                Action::new("roomy", "Roomy")
                    .checked(false)
                    .on_select(pick("roomy"))
                    .into(),
            ],
        ),
        Submenu::new(
            "move",
            "Move to",
            vec![
                Action::new("left", "Left pane")
                    .on_select(pick("left"))
                    .into(),
                Action::new("right", "Right pane")
                    .on_select(pick("right"))
                    .into(),
            ],
        )
        .into(),
        MenuItem::separator(),
        Action::new("delete", "Delete")
            .destructive()
            .on_select(pick("delete"))
            .into(),
    ]
}

impl Render for Demo {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let colors = cx.theme().colors;
        let mut menu = Menu::new("demo-menu")
            .open(self.open)
            .content("demo.menu", "Demo", self.items.clone())
            .anchor(&self.anchor)
            .placement(self.placement)
            .trigger("demo.trigger")
            .on_close(cx.listener(|demo, reason: &Dismiss, _, cx| {
                demo.closed.push(*reason);
                demo.open = false;
                cx.notify();
            }));
        if let Some(height) = self.max_height {
            menu = menu.max_height(height);
        }
        let trigger = self.anchor.track(
            Button::new("demo.trigger", "Open")
                .expanded(self.open)
                .on_click(cx.listener(|demo, _, _, cx| {
                    demo.open = !demo.open;
                    cx.notify();
                })),
        );
        let place = div().absolute().left(self.at.x).top(self.at.y);
        let root = div().size_full().bg(colors.surface);
        if !self.clipped {
            return root.child(place.child(trigger).child(menu));
        }
        root.child(
            place
                .w(px(120.))
                .h(px(40.))
                .overflow_hidden()
                .child(trigger)
                .child(menu),
        )
        .child(
            div()
                .id("panel")
                .absolute()
                .left(px(0.))
                .top(self.at.y + px(40.))
                .w(px(600.))
                .h(px(500.))
                .bg(colors.raised)
                .on_click(cx.listener(|demo, _, _, cx| {
                    demo.panel_clicks += 1;
                    cx.notify();
                })),
        )
    }
}

fn mount_with(
    cx: &TestAppContext,
    options: Options,
    arrange: impl FnOnce(&mut Demo, &Chosen),
) -> (Harness<Demo>, Chosen) {
    let chosen: Chosen = Rc::default();
    let mut demo = Demo {
        open: false,
        anchor: Anchor::new(),
        placement: Placement::default(),
        at: point(px(100.), px(80.)),
        items: items(&chosen),
        max_height: None,
        clipped: false,
        closed: Vec::new(),
        panel_clicks: 0,
    };
    arrange(&mut demo, &chosen);
    let ui = Harness::mount(cx, options, |_, cx| cx.new(|_| demo));
    (ui, chosen)
}

fn mount(cx: &TestAppContext) -> (Harness<Demo>, Chosen) {
    mount_with(cx, Options::default(), |_, _| {})
}

/// Opens the menu with a click on its trigger and lets it settle.
fn open(ui: &mut Harness<Demo>) {
    ui.click("demo.trigger");
    ui.frame();
    ui.advance(SETTLED);
}

fn highlighted(tree: &Tree) -> Vec<String> {
    tree.nodes
        .iter()
        .filter(|node| node.role == Role::MenuItem && node.states.focused)
        .map(|node| node.id.to_string())
        .collect()
}

fn item(id: &str) -> String {
    format!("demo.menu.item.{id}")
}

fn closed(ui: &mut Harness<Demo>) -> Vec<Dismiss> {
    ui.read(|demo, _| demo.closed.clone())
}

/// The strongest painted fill of the surface's colour, wherever it is.
fn surface_alpha(ui: &mut Harness<Demo>) -> f32 {
    let overlay = ui.read(|_, cx| cx.theme().colors.overlay);
    ui.paint()
        .iter()
        .filter_map(|paint| paint.fill)
        .filter(|fill| testkit::same_color(Hsla { a: 1., ..*fill }, overlay, 0.01))
        .map(|fill| fill.a)
        .fold(0., f32::max)
}

#[gpui_kit::test]
fn the_menu_hangs_from_its_trigger_and_names_every_entry(cx: &mut TestAppContext) {
    let (mut ui, _) = mount(cx);
    open(&mut ui);
    let tree = ui.frame();
    tree.assert_no_conflicts();
    assert_eq!(tree.unlabeled().count(), 0);

    let trigger = tree.expect("demo.trigger");
    assert!(trigger.states.expanded);
    let menu = tree.expect("demo.menu");
    assert_eq!(menu.role, Role::Menu);
    assert_eq!(menu.label, "Demo");
    assert_eq!(menu.bounds.x, trigger.bounds.x, "aligned with the trigger");
    assert_eq!(
        menu.bounds.y,
        trigger.bounds.y + trigger.bounds.height + space::SM.as_f32(),
        "6 px below it"
    );

    let entries: Vec<&str> = tree
        .children("demo.menu")
        .filter(|node| node.role == Role::MenuItem)
        .map(|node| node.id.as_ref())
        .collect();
    let expected: Vec<String> = [
        "open", "rename", "archive", "compact", "roomy", "move", "delete",
    ]
    .map(item)
    .into();
    assert_eq!(entries, expected);
    let heading = tree.expect("demo.menu.section.view");
    assert_eq!(
        (heading.role, heading.label.as_ref()),
        (Role::Heading, "View")
    );
    assert!(tree.expect(&item("compact")).states.checked);
    assert!(!tree.expect(&item("roomy")).states.checked);
    let archive = tree.expect(&item("archive"));
    assert!(archive.states.disabled);
    assert_eq!(archive.description.as_deref(), Some("Nothing to archive"));
    assert_eq!(
        tree.expect(&item("open")).command.as_deref(),
        Some("file.open")
    );
    assert!(!tree.expect(&item("move")).states.expanded);
    // A pointer opened it, so the checked entry is highlighted, without a ring.
    assert_eq!(highlighted(&tree), [item("compact")]);
    assert!(!tree.expect(&item("compact")).states.focus_visible);
}

/// The entries were drawn, but nothing told the platform they were there.
#[gpui_kit::test]
fn a_screen_reader_hears_the_menu_and_each_entry(cx: &mut TestAppContext) {
    let (mut ui, _) = mount(cx);
    let window = ui.window();
    VisualTestContext::from_window(window, ui.cx()).simulate_accessibility_activation();
    open(&mut ui);
    ui.frame();
    let json = ui
        .cx()
        .update_window(window, |_, window, _| window.debug_a11y_tree_json())
        .unwrap()
        .expect("accessibility is active");
    let tree: serde_json::Value = serde_json::from_str(&json).unwrap();
    let heard = |role: &str| {
        let mut names: Vec<&str> = tree["nodes"]
            .as_object()
            .unwrap()
            .values()
            .map(|node| &node["aria"])
            .filter(|aria| aria["role"] == role)
            .filter_map(|aria| aria["label"].as_str())
            .collect();
        names.sort_unstable();
        names
    };
    assert_eq!(heard("Menu"), ["Demo"]);
    assert_eq!(
        heard("MenuItem"),
        [
            "Archive", "Compact", "Delete", "Move to", "Open", "Rename", "Roomy"
        ]
    );
}

#[gpui_kit::test]
fn the_keyboard_walks_past_disabled_entries_and_chooses(cx: &mut TestAppContext) {
    let (mut ui, chosen) = mount(cx);
    open(&mut ui);
    for (key, expected) in [
        ("down", "roomy"),
        ("down", "move"),
        ("down", "delete"),
        ("down", "open"),
        ("up", "delete"),
        ("home", "open"),
        ("down", "rename"),
        ("down", "compact"),
        ("pageup", "open"),
        ("end", "delete"),
        // Type-ahead: a letter, the same letter again, then after a pause
        // the start of a word.
        ("r", "rename"),
        ("r", "roomy"),
        ("pause", "roomy"),
        ("d", "delete"),
        ("e", "delete"),
        ("pause", "delete"),
        ("o", "open"),
    ] {
        if key == "pause" {
            ui.advance(super::model::TYPEAHEAD_RESET);
            continue;
        }
        ui.press(key);
        let tree = ui.frame();
        assert_eq!(highlighted(&tree), [item(expected)], "after {key}");
        assert!(tree.expect(&item(expected)).states.focus_visible);
    }
    ui.press("down");
    ui.press("enter");
    assert_eq!(*chosen.borrow(), ["rename"]);
    assert_eq!(closed(&mut ui), [Dismiss::Chosen]);
    ui.advance(SETTLED);
    let tree = ui.frame();
    assert!(!tree.contains("demo.menu"));
    assert!(tree.expect("demo.trigger").states.focused);
}

#[gpui_kit::test]
fn escape_and_tab_close_and_hand_the_keyboard_back(cx: &mut TestAppContext) {
    let (mut ui, chosen) = mount(cx);
    open(&mut ui);
    ui.press("escape");
    assert_eq!(closed(&mut ui), [Dismiss::Escape]);
    // A leaving menu can no longer be acted on.
    assert!(!ui.frame().contains("demo.menu"));
    ui.advance(SETTLED);
    assert!(ui.find("demo.trigger").states.focused);

    open(&mut ui);
    ui.press("tab");
    assert_eq!(closed(&mut ui), [Dismiss::Escape, Dismiss::Tab]);
    ui.advance(SETTLED);
    let tree = ui.frame();
    assert!(!tree.contains("demo.menu"));
    assert!(highlighted(&tree).is_empty());

    // Space chooses like Enter.
    open(&mut ui);
    ui.press("space");
    assert_eq!(*chosen.borrow(), ["compact"]);
}

#[gpui_kit::test]
fn a_press_outside_closes_but_not_one_on_the_trigger_or_in_a_submenu(cx: &mut TestAppContext) {
    let (mut ui, chosen) = mount(cx);
    open(&mut ui);
    ui.click(point(px(900.), px(600.)));
    assert_eq!(closed(&mut ui), [Dismiss::Outside]);

    // The trigger toggles the menu itself.
    ui.advance(SETTLED);
    open(&mut ui);
    ui.click("demo.trigger");
    assert_eq!(closed(&mut ui), [Dismiss::Outside]);
    assert!(!ui.read(|demo, _| demo.open));

    // A press in the submenu is not outside the menu.
    ui.advance(SETTLED);
    open(&mut ui);
    ui.hover(item("move").as_str());
    ui.frame();
    ui.advance(SETTLED);
    let tree = ui.frame();
    assert!(tree.expect(&item("move")).states.expanded);
    let submenu = tree.expect("demo.menu.submenu.move");
    assert_eq!(submenu.role, Role::Menu);
    assert_eq!(submenu.label, "Move to");
    ui.click(item("left").as_str());
    assert_eq!(*chosen.borrow(), ["left"]);
    assert_eq!(closed(&mut ui), [Dismiss::Outside, Dismiss::Chosen]);
}

#[gpui_kit::test]
fn a_submenu_opens_beside_its_entry_and_answers_right_left_and_escape(cx: &mut TestAppContext) {
    let (mut ui, chosen) = mount(cx);
    open(&mut ui);
    ui.press("down");
    ui.press("down");
    ui.press("right");
    ui.frame();
    ui.advance(SETTLED);
    let tree = ui.frame();
    assert!(tree.expect(&item("move")).states.expanded);
    let mut lit = highlighted(&tree);
    lit.sort();
    assert_eq!(lit, [item("left"), item("move")], "one highlight per level");
    let (menu, entry, submenu) = (
        tree.expect("demo.menu").bounds,
        tree.expect(&item("move")).bounds,
        tree.expect("demo.menu.submenu.move").bounds,
    );
    // Beside the menu, its first row level with the entry that opened it.
    assert_eq!(submenu.x, menu.x + menu.width);
    assert_eq!(submenu.y, entry.y - space::XS.as_f32());

    ui.press("down");
    assert!(highlighted(&ui.frame()).contains(&item("right")));
    ui.press("left");
    let tree = ui.frame();
    assert!(!tree.contains("demo.menu.submenu.move"));
    assert_eq!(highlighted(&tree), [item("move")]);

    // Enter opens it too, and Escape closes only the submenu.
    ui.press("enter");
    assert!(ui.frame().contains("demo.menu.submenu.move"));
    ui.press("escape");
    let tree = ui.frame();
    assert!(tree.contains("demo.menu") && !tree.contains("demo.menu.submenu.move"));
    assert!(closed(&mut ui).is_empty());
    ui.press("right");
    ui.press("enter");
    assert_eq!(*chosen.borrow(), ["left"]);
}

#[gpui_kit::test]
fn a_disabled_entry_takes_no_highlight_and_no_choice(cx: &mut TestAppContext) {
    let (mut ui, chosen) = mount(cx);
    open(&mut ui);
    ui.hover(item("archive").as_str());
    ui.click(item("archive").as_str());
    let tree = ui.frame();
    assert!(chosen.borrow().is_empty());
    assert!(tree.contains("demo.menu"));
    assert!(!tree.expect(&item("archive")).states.focused);
    // The pointer highlights an enabled entry, and leaving it clears it.
    ui.hover(item("rename").as_str());
    let tree = ui.frame();
    let rename = tree.expect(&item("rename"));
    assert!(rename.states.hovered && rename.states.focused && !rename.states.focus_visible);
    ui.hover(point(px(900.), px(600.)));
    assert!(highlighted(&ui.frame()).is_empty());
}

#[gpui_kit::test]
fn the_menu_fades_in_toward_its_trigger_and_fades_out(cx: &mut TestAppContext) {
    let (mut ui, _) = mount(cx);
    ui.click("demo.trigger");
    let place = |ui: &mut Harness<Demo>| ui.find("demo.menu").bounds.y;
    let (first, first_alpha) = (place(&mut ui), surface_alpha(&mut ui));
    ui.advance(SETTLED / 2);
    let (midway, midway_alpha) = (place(&mut ui), surface_alpha(&mut ui));
    ui.advance(SETTLED / 2);
    let (settled, settled_alpha) = (place(&mut ui), surface_alpha(&mut ui));
    // Below its trigger, it comes 4 px down from the trigger's side.
    assert_eq!(settled - first, 4.);
    assert!(first < midway && midway < settled);
    assert!(first_alpha < 0.05, "{first_alpha}");
    assert!(first_alpha < midway_alpha && midway_alpha < 1.);
    assert!((settled_alpha - 1.).abs() < 0.01);

    ui.press("escape");
    ui.frame();
    ui.advance(SETTLED / 2);
    let leaving = surface_alpha(&mut ui);
    assert!(
        leaving > 0. && leaving < 1.,
        "still drawn while it leaves: {leaving}"
    );
    ui.advance(SETTLED / 2);
    assert_eq!(surface_alpha(&mut ui), 0.);
}

#[gpui_kit::test]
fn under_reduced_motion_the_menu_fades_in_place(cx: &mut TestAppContext) {
    let (mut ui, _) = mount(cx);
    ui.cx()
        .update(|cx| motion::set_preference(Preference::Reduce, cx));
    open(&mut ui);
    let settled = ui.find("demo.menu").bounds.y;
    ui.press("escape");
    ui.frame();
    ui.advance(SETTLED);
    ui.frame();
    ui.click("demo.trigger");
    assert_eq!(ui.find("demo.menu").bounds.y, settled, "no travel");
    assert!(surface_alpha(&mut ui) < 0.05);
    ui.advance(SETTLED / 2);
    let midway = surface_alpha(&mut ui);
    assert!(
        midway > 0. && midway < 1.,
        "the fade keeps its timing: {midway}"
    );
}

#[gpui_kit::test]
fn the_menu_flips_and_shifts_to_stay_in_the_window(cx: &mut TestAppContext) {
    let (mut ui, _) = mount_with(cx, Options::new(800., 600.), |demo, _| {
        demo.at = point(px(740.), px(540.));
    });
    open(&mut ui);
    let tree = ui.frame();
    let (trigger, menu) = (
        tree.expect("demo.trigger").bounds,
        tree.expect("demo.menu").bounds,
    );
    assert_eq!(
        menu.y + menu.height,
        trigger.y - space::SM.as_f32(),
        "no room below: it opens above"
    );
    assert_eq!(menu.x + menu.width, 800. - space::MD.as_f32(), "shifted in");
}

#[gpui_kit::test]
fn a_menu_leaves_its_clipped_pane_and_covers_its_neighbour(cx: &mut TestAppContext) {
    let (mut ui, chosen) = mount_with(cx, Options::default(), |demo, _| {
        demo.clipped = true;
    });
    open(&mut ui);
    let tree = ui.frame();
    let rename = tree.expect(&item("rename"));
    assert!(
        !rename.states.clipped,
        "drawn outside the pane that clips its trigger"
    );
    ui.click(item("rename").as_str());
    assert_eq!(*chosen.borrow(), ["rename"]);
    assert_eq!(
        ui.read(|demo, _| demo.panel_clicks),
        0,
        "the menu covers the panel"
    );
}

#[gpui_kit::test]
fn a_long_menu_scrolls_with_a_fade_where_it_has_more(cx: &mut TestAppContext) {
    let (mut ui, _) = mount_with(cx, Options::default(), |demo, _| {
        demo.items = (0..40)
            .map(|index| Action::new(format!("row{index}"), format!("Row {index}")).into())
            .collect();
        demo.max_height = Some(px(200.));
    });
    open(&mut ui);
    // Which edges carry a fade. A rounded gradient is painted in clipped
    // pieces of one quad, so quads are told apart by their bounds.
    let gradients = |ui: &mut Harness<Demo>| {
        let menu = ui.find("demo.menu").bounds;
        let mut edges: Vec<(bool, bool)> = ui
            .paint_within("demo.menu")
            .into_iter()
            .filter(|paint| paint.fill.is_none())
            .map(|paint| {
                let top = (paint.bounds.y - menu.y).abs() < 1.;
                let bottom =
                    (paint.bounds.y + paint.bounds.height - menu.y - menu.height).abs() < 1.;
                (top, bottom)
            })
            .collect();
        edges.sort();
        edges.dedup();
        edges
    };
    assert_eq!(ui.find("demo.menu").bounds.height, 200.);
    assert_eq!(gradients(&mut ui), [(false, true)], "more below only");
    ui.press("end");
    ui.frame();
    assert!(
        !ui.find(&item("row39")).states.clipped,
        "End brings the last row into view"
    );
    assert_eq!(gradients(&mut ui), [(true, false)], "more above only");
}

#[gpui_kit::test]
fn the_highlight_is_the_hover_wash_over_the_surface_in_both_schemes(cx: &mut TestAppContext) {
    for scheme in [Scheme::Dark, Scheme::Light] {
        let (mut ui, _) = mount_with(cx, Options::default().scheme(scheme), |_, _| {});
        let colors = ui.read(|_, cx| cx.theme().colors);
        open(&mut ui);
        ui.press("down");
        ui.advance(SETTLED);
        let row = item("roomy");
        let lit = ui.fill_at(row.as_str());
        let expected = over(colors.wash(colors.state.hover), colors.overlay);
        assert!(
            testkit::same_color(lit, expected, 0.01),
            "{scheme:?}: {lit:?}"
        );
        let quiet = ui.fill_at(item("rename").as_str());
        assert!(
            testkit::same_color(quiet, colors.overlay, 0.01),
            "{scheme:?}"
        );
        ui.press("escape");
    }
}
