//! A menu with a search field (F-080), driven as a person drives it: the
//! field takes the keyboard as the menu opens, its text filters the
//! entries (the owner filters, as the model picker does), the highlight
//! follows, and the list keys still move it.

use gpui_kit::component::input::InputState;
use gpui_kit::prelude::*;
use gpui_kit::{Context, Entity, IntoElement, Render, TestAppContext, Window, div, px};
use std::cell::RefCell;
use std::rc::Rc;
use std::time::Duration;
use ui::automation::{Role, Tree};
use ui::menu::{Action, MenuSearch};
use ui::testkit::{Harness, Options};
use ui::{ActiveTheme as _, Anchor, Button, Dismiss, Menu, MenuItem, Placement};

const SETTLED: Duration = ui::motion::duration::MENU;
const MENU: &str = "demo.menu";

const FRUITS: [&str; 6] = ["Apple", "Apricot", "Banana", "Blueberry", "Cherry", "Date"];
const ROOTS: [&str; 6] = ["Beet", "Carrot", "Garlic", "Onion", "Potato", "Radish"];

type Chosen = Rc<RefCell<Vec<String>>>;

struct Demo {
    open: bool,
    anchor: Anchor,
    search: Entity<InputState>,
    chosen: Chosen,
    closed: Vec<Dismiss>,
}

impl Demo {
    fn items(&self, cx: &gpui_kit::App) -> Vec<MenuItem> {
        let query = self.search.read(cx).value().to_lowercase();
        let section = |id: &str, title: &str, names: &[&str]| {
            let entries: Vec<MenuItem> = names
                .iter()
                .filter(|name| name.to_lowercase().contains(query.trim()))
                .map(|name| {
                    let chosen = self.chosen.clone();
                    let picked = name.to_string();
                    Action::new(name.to_lowercase(), *name)
                        .checked(*name == "Onion")
                        .on_select(move |_, _| chosen.borrow_mut().push(picked.clone()))
                        .into()
                })
                .collect();
            (!entries.is_empty()).then(|| MenuItem::section(id, Some(title.into()), entries))
        };
        [
            section("fruit", "Fruit", &FRUITS),
            section("root", "Roots", &ROOTS),
        ]
        .into_iter()
        .flatten()
        .collect()
    }
}

impl Render for Demo {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let colors = cx.theme().colors;
        let menu = Menu::new("demo-menu")
            .open(self.open)
            .content(MENU, "Demo", self.items(cx))
            .anchor(&self.anchor)
            .placement(Placement::default())
            .max_height(px(200.))
            .trigger("demo.trigger")
            .search(
                MenuSearch::new(&self.search, "Search vegetables")
                    .placeholder("Search")
                    .empty("Nothing grows by that name"),
            )
            .on_close(cx.listener(|demo, reason: &Dismiss, _, cx| {
                demo.closed.push(*reason);
                demo.open = false;
                cx.notify();
            }));
        let trigger = self.anchor.track(
            Button::new("demo.trigger", "Open")
                .expanded(self.open)
                .on_click(cx.listener(|demo, _, _, cx| {
                    demo.open = !demo.open;
                    cx.notify();
                })),
        );
        div().size_full().bg(colors.surface).child(
            div()
                .absolute()
                .left(px(100.))
                .top(px(40.))
                .child(trigger)
                .child(menu),
        )
    }
}

fn mount(cx: &TestAppContext) -> (Harness<Demo>, Chosen) {
    let chosen: Chosen = Rc::default();
    let record = chosen.clone();
    let ui = Harness::mount(cx, Options::default(), move |window, cx| {
        let search = cx.new(|cx| InputState::new(window, cx));
        cx.new(|cx| {
            // The entries follow the field's text.
            cx.observe(&search, |_, _, cx| cx.notify()).detach();
            Demo {
                open: false,
                anchor: Anchor::new(),
                search,
                chosen: record,
                closed: Vec::new(),
            }
        })
    });
    (ui, chosen)
}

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
    format!("{MENU}.item.{id}")
}

#[gpui_kit::test]
fn the_field_takes_the_keyboard_and_the_checked_entry_shows(cx: &mut TestAppContext) {
    let (mut ui, _) = mount(cx);
    open(&mut ui);
    let tree = ui.frame();
    tree.assert_no_conflicts();
    let field = tree.expect("demo.menu.search");
    assert_eq!(field.role, Role::TextField);
    assert_eq!(field.label, "Search vegetables");
    assert!(field.states.focused, "the field has the keyboard");
    assert_eq!(highlighted(&tree), [item("onion")]);
    // The field tops the surface, over the body: the entry scrolled into
    // view lies under it.
    let menu = tree.expect(MENU).bounds;
    let onion = tree.expect(&item("onion")).bounds;
    assert!(menu.y <= field.bounds.y);
    assert!(field.bounds.y + field.bounds.height <= onion.y);
    assert!(onion.y + onion.height <= menu.y + menu.height + 0.5);
    // Twelve entries in 200 px: the body scrolls, and says so.
    let cue = tree.expect(MENU).value.clone();
    assert!(
        matches!(cue.as_deref(), Some("before" | "both" | "after")),
        "{cue:?}"
    );
}

#[gpui_kit::test]
fn typing_filters_and_enter_picks_the_first_match(cx: &mut TestAppContext) {
    let (mut ui, chosen) = mount(cx);
    open(&mut ui);
    ui.type_text("ap");
    let tree = ui.frame();
    assert_eq!(tree.expect("demo.menu.search").value.as_deref(), Some("ap"));
    // Apple and Apricot are left; the first is highlighted.
    assert!(tree.contains(&item("apple")) && tree.contains(&item("apricot")));
    assert!(!tree.contains(&item("banana")) && !tree.contains("demo.menu.section.root"));
    assert_eq!(highlighted(&tree), [item("apple")]);
    // Space types: it does not choose (the menu's Space is the field's).
    ui.type_text(" ");
    let tree = ui.frame();
    assert_eq!(
        tree.expect("demo.menu.search").value.as_deref(),
        Some("ap ")
    );
    assert_eq!(highlighted(&tree), [item("apple")]);
    // The list keys still move the highlight while the field types.
    ui.press("down");
    assert_eq!(highlighted(&ui.frame()), [item("apricot")]);
    ui.press("up");
    assert_eq!(highlighted(&ui.frame()), [item("apple")]);
    ui.press("pagedown");
    assert_eq!(highlighted(&ui.frame()), [item("apricot")]);
    ui.press("enter");
    ui.advance(SETTLED);
    assert_eq!(chosen.borrow().as_slice(), ["Apricot"]);
    assert_eq!(ui.read(|demo, _| demo.closed.clone()), [Dismiss::Chosen]);
    assert!(!ui.frame().contains(MENU));
}

#[gpui_kit::test]
fn nothing_left_says_so(cx: &mut TestAppContext) {
    let (mut ui, _) = mount(cx);
    open(&mut ui);
    ui.type_text("zz");
    let tree = ui.frame();
    let empty = tree.expect("demo.menu.empty");
    assert_eq!(empty.role, Role::Status);
    assert_eq!(empty.label, "Nothing grows by that name");
    assert!(highlighted(&tree).is_empty());
    // Enter with nothing left does nothing.
    ui.press("enter");
    assert!(ui.frame().contains(MENU));
}

#[gpui_kit::test]
fn escape_empties_the_field_then_closes(cx: &mut TestAppContext) {
    let (mut ui, chosen) = mount(cx);
    open(&mut ui);
    ui.type_text("car");
    ui.press("escape");
    let tree = ui.frame();
    assert!(tree.contains(MENU), "the first Escape empties the field");
    assert_eq!(
        tree.expect("demo.menu.search")
            .value
            .as_deref()
            .unwrap_or(""),
        ""
    );
    // Back to the checked entry.
    assert_eq!(highlighted(&tree), [item("onion")]);
    ui.press("escape");
    ui.advance(SETTLED);
    assert!(!ui.frame().contains(MENU));
    assert_eq!(ui.read(|demo, _| demo.closed.clone()), [Dismiss::Escape]);
    assert!(chosen.borrow().is_empty());
    // The keyboard is back on the trigger.
    assert!(ui.find("demo.trigger").states.focused);
}

#[gpui_kit::test]
fn the_pointer_still_picks(cx: &mut TestAppContext) {
    let (mut ui, chosen) = mount(cx);
    open(&mut ui);
    ui.type_text("b");
    ui.click(item("blueberry").as_str());
    ui.advance(SETTLED);
    assert_eq!(chosen.borrow().as_slice(), ["Blueberry"]);
}

/// Where an entry lies against the body's edge fades: the space between
/// the search field and the bottom of the surface, less a fade on each
/// side that has more to show.
fn clear_of_the_fades(tree: &Tree, id: &str) -> Result<(), String> {
    const FADE: f32 = 16.0;
    let menu = tree.expect(MENU);
    let field = tree.expect("demo.menu.search").bounds;
    let entry = tree.expect(id).bounds;
    let cue = menu.value.as_deref().unwrap_or("none");
    let top = field.y
        + field.height
        + if matches!(cue, "before" | "both") {
            FADE
        } else {
            0.0
        };
    let bottom = menu.bounds.y + menu.bounds.height
        - if matches!(cue, "after" | "both") {
            FADE
        } else {
            0.0
        };
    if entry.y + 0.5 >= top && entry.y + entry.height <= bottom + 0.5 {
        Ok(())
    } else {
        Err(format!(
            "{id} spans {}..{} with the cue {cue}; clear space {top}..{bottom}",
            entry.y,
            entry.y + entry.height
        ))
    }
}

#[gpui_kit::test]
fn the_highlighted_entry_opens_and_moves_clear_of_the_edge_fades(cx: &mut TestAppContext) {
    let (mut ui, _) = mount(cx);
    open(&mut ui);
    let tree = ui.redraw();
    assert_eq!(highlighted(&tree), [item("onion")]);
    clear_of_the_fades(&tree, &item("onion")).unwrap();
    // The list keys bring each entry out from under the fade it meets.
    for (key, id) in [
        ("down", "potato"),
        ("up", "onion"),
        ("up", "garlic"),
        ("up", "carrot"),
    ] {
        ui.press(key);
        let tree = ui.redraw();
        assert_eq!(highlighted(&tree), [item(id)]);
        clear_of_the_fades(&tree, &item(id)).unwrap();
    }
}
