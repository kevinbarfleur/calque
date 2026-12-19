//! The select in a window, driven as a person drives it: its trigger and its
//! states, its menu and keys, what it asks for, its forms without a choice,
//! and what a screen reader hears.

use super::{Select, SelectOption};
use crate::Button;
use crate::automation::{Role, Tree};
use crate::motion::delay;
use crate::motion::duration;
use crate::testkit::{self, Harness, Options};
use crate::theme::{ActiveTheme as _, Colors, over};
use crate::tokens::{menu as menu_geometry, select as geometry, space};
use gpui_kit::{
    AppContext as _, Context, IntoElement, MouseButton, ParentElement as _, Render, SharedString,
    Styled as _, TestAppContext, VisualTestContext, Window, div, px,
};

const ID: &str = "settings.provider";

/// A select between two buttons, recording what it asks for. Its fields are
/// what the test arranges.
struct Form {
    options: Vec<SelectOption>,
    selected: Option<&'static str>,
    disabled: bool,
    busy: bool,
    changes: Vec<SharedString>,
}

fn providers() -> Vec<SelectOption> {
    vec![
        SelectOption::new("anthropic", "Anthropic").subtitle("Signed in"),
        SelectOption::new("local", "Local models"),
        SelectOption::new("openai", "OpenAI").disabled("No key yet"),
        SelectOption::new("lab", "Lab"),
    ]
}

impl Render for Form {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let this = cx.entity().downgrade();
        let mut select = Select::new(ID, "Provider", self.options.clone())
            .disabled(self.disabled)
            .busy(self.busy)
            .command("settings.provider")
            .on_change(move |key, _, cx| {
                let key = key.clone();
                this.update(cx, |form, cx| {
                    form.changes.push(key);
                    cx.notify();
                })
                .ok();
            });
        if let Some(key) = self.selected {
            select = select.selected(key);
        }
        // An opaque ground, so painted fills compose as the screen shows them.
        div()
            .size_full()
            .bg(cx.theme().colors.surface)
            .p(px(20.))
            .flex()
            .items_start()
            .gap(px(8.))
            .child(Button::new("before", "Before"))
            .child(select)
            .child(Button::new("after", "After"))
    }
}

fn mount_with(cx: &TestAppContext, arrange: impl FnOnce(&mut Form)) -> Harness<Form> {
    let mut form = Form {
        options: providers(),
        selected: Some("anthropic"),
        disabled: false,
        busy: false,
        changes: Vec::new(),
    };
    arrange(&mut form);
    Harness::mount(cx, Options::new(800., 600.), |_, cx| cx.new(|_| form))
}

fn mount(cx: &TestAppContext) -> Harness<Form> {
    mount_with(cx, |_| {})
}

fn item(key: &str) -> String {
    format!("{ID}.menu.item.{key}")
}

fn changes(ui: &mut Harness<Form>) -> Vec<String> {
    ui.read(|form, _| form.changes.iter().map(ToString::to_string).collect())
}

fn colors(ui: &mut Harness<Form>) -> Colors {
    ui.read(|_, cx| cx.theme().colors)
}

/// Lets the menu finish arriving or leaving.
fn settle(ui: &mut Harness<Form>) -> Tree {
    ui.frame();
    ui.advance(duration::MENU);
    ui.frame()
}

fn highlighted(tree: &Tree) -> Vec<String> {
    tree.nodes
        .iter()
        .filter(|node| node.role == Role::MenuItem && node.states.focused)
        .map(|node| node.id.to_string())
        .collect()
}

#[gpui_kit::test]
fn the_trigger_names_the_field_and_carries_the_current_value(cx: &mut TestAppContext) {
    let mut ui = mount(cx);
    let tree = ui.frame();
    tree.assert_no_conflicts();
    let trigger = tree.expect(ID);
    assert_eq!(trigger.role, Role::Select);
    assert_eq!(trigger.label, "Provider");
    assert_eq!(trigger.value.as_deref(), Some("Anthropic"));
    assert_eq!(trigger.command.as_deref(), Some("settings.provider"));
    assert!(!trigger.states.expanded && !trigger.states.disabled);
    assert_eq!(trigger.bounds.height, geometry::HEIGHT.as_f32());
    assert!(!tree.contains(&format!("{ID}.menu")));
}

#[gpui_kit::test]
fn a_click_opens_the_menu_titled_by_the_field_with_a_check_on_the_current_option(
    cx: &mut TestAppContext,
) {
    let mut ui = mount(cx);
    ui.click(ID);
    let tree = settle(&mut ui);
    let trigger = tree.expect(ID);
    assert!(trigger.states.expanded);
    let menu = tree.expect(&format!("{ID}.menu"));
    assert_eq!((menu.role, &*menu.label), (Role::Menu, "Provider"));
    let title = tree.expect(&format!("{ID}.menu.section.options"));
    assert_eq!((title.role, &*title.label), (Role::Heading, "Provider"));
    // Below the trigger, 6 px away, at least as wide as it.
    assert_eq!(
        menu.bounds.y,
        trigger.bounds.y + trigger.bounds.height + space::SM.as_f32()
    );
    assert!(menu.bounds.width >= trigger.bounds.width.max(menu_geometry::MIN_WIDTH.as_f32()));
    let menu_id = format!("{ID}.menu");
    let options: Vec<(&str, bool, bool, Option<&str>)> = tree
        .children(&menu_id)
        .filter(|node| node.role == Role::MenuItem)
        .map(|node| {
            (
                &*node.label,
                node.states.checked,
                node.states.disabled,
                node.description.as_deref(),
            )
        })
        .collect();
    assert_eq!(
        options,
        [
            ("Anthropic", true, false, Some("Signed in")),
            ("Local models", false, false, None),
            ("OpenAI", false, true, Some("No key yet")),
            ("Lab", false, false, None),
        ]
    );
    // The pointer opened it: the current option is highlighted, as a
    // native list shows where the choice is.
    assert_eq!(highlighted(&tree), [item("anthropic")]);
}

#[gpui_kit::test]
fn choosing_an_option_asks_for_it_and_closes_the_menu(cx: &mut TestAppContext) {
    let mut ui = mount(cx);
    ui.click(ID);
    settle(&mut ui);
    ui.click(item("lab").as_str());
    assert_eq!(changes(&mut ui), ["lab"]);
    let tree = settle(&mut ui);
    assert!(!tree.contains(&format!("{ID}.menu")));
    let trigger = tree.expect(ID);
    assert!(!trigger.states.expanded);
    assert!(
        trigger.states.focused,
        "the keyboard is back on the trigger"
    );
    assert_eq!(
        trigger.value.as_deref(),
        Some("Anthropic"),
        "the owner decides"
    );
}

#[gpui_kit::test]
fn choosing_the_current_option_or_a_disabled_one_asks_nothing(cx: &mut TestAppContext) {
    let mut ui = mount(cx);
    ui.click(ID);
    settle(&mut ui);
    ui.click(item("openai").as_str());
    assert!(
        ui.frame().contains(&format!("{ID}.menu")),
        "a disabled option keeps it open"
    );
    ui.click(item("anthropic").as_str());
    settle(&mut ui);
    assert_eq!(changes(&mut ui), Vec::<String>::new());
    assert!(!ui.frame().contains(&format!("{ID}.menu")));
}

#[gpui_kit::test]
fn the_keyboard_opens_moves_finds_and_chooses(cx: &mut TestAppContext) {
    let mut ui = mount(cx);
    ui.press("tab tab");
    let trigger = ui.find(ID);
    assert!(trigger.states.focused && trigger.states.focus_visible);
    // Space opens on the current option.
    ui.press("space");
    let tree = settle(&mut ui);
    assert!(tree.expect(ID).states.expanded);
    assert_eq!(highlighted(&tree), [item("anthropic")]);
    // Down skips the disabled option and wraps.
    ui.press("down down");
    assert_eq!(highlighted(&ui.frame()), [item("lab")]);
    ui.press("down");
    assert_eq!(highlighted(&ui.frame()), [item("anthropic")]);
    // Typing a title's first letters finds it.
    ui.type_text("lo");
    assert_eq!(highlighted(&ui.frame()), [item("local")]);
    ui.press("enter");
    assert_eq!(changes(&mut ui), ["local"]);
    let tree = settle(&mut ui);
    assert!(!tree.contains(&format!("{ID}.menu")));
    assert!(tree.expect(ID).states.focused);
}

#[gpui_kit::test]
fn down_and_up_open_the_menu_and_escape_closes_it(cx: &mut TestAppContext) {
    let mut ui = mount(cx);
    ui.press("tab tab");
    ui.press("down");
    let tree = settle(&mut ui);
    assert!(tree.expect(ID).states.expanded);
    ui.press("escape");
    let tree = settle(&mut ui);
    assert!(!tree.contains(&format!("{ID}.menu")));
    let trigger = tree.expect(ID);
    assert!(trigger.states.focused && !trigger.states.expanded);
    ui.press("up");
    assert!(settle(&mut ui).expect(ID).states.expanded);
    // Tab closes it and moves on.
    ui.press("tab");
    let tree = settle(&mut ui);
    assert!(!tree.contains(&format!("{ID}.menu")));
    assert!(tree.expect("after").states.focused);
    assert_eq!(changes(&mut ui), Vec::<String>::new());
}

#[gpui_kit::test]
fn a_press_on_the_open_trigger_closes_the_menu(cx: &mut TestAppContext) {
    let mut ui = mount(cx);
    ui.click(ID);
    settle(&mut ui);
    ui.click(ID);
    let tree = settle(&mut ui);
    assert!(!tree.contains(&format!("{ID}.menu")));
    assert!(!tree.expect(ID).states.expanded);
}

#[gpui_kit::test]
fn the_plate_answers_the_pointer_and_rests_pressed_while_open(cx: &mut TestAppContext) {
    let mut ui = mount(cx);
    let colors = colors(&mut ui);
    let ladder = colors.state;
    let plate = |alpha: f32| over(colors.wash(alpha), colors.surface);
    let rest = ui.fill_at(ID);
    assert!(
        testkit::same_color(rest, plate(ladder.plate), 0.01),
        "{rest:?}"
    );
    ui.hover(ID);
    ui.advance(duration::HOVER_IN);
    assert!(ui.find(ID).states.hovered);
    let hovered = ui.fill_at(ID);
    assert!(
        testkit::same_color(hovered, plate(ladder.plate_hover), 0.01),
        "{hovered:?}"
    );
    ui.mouse_down(ID, MouseButton::Left);
    assert!(ui.find(ID).states.pressed);
    let pressed = ui.fill_at(ID);
    assert!(
        testkit::same_color(pressed, plate(ladder.plate_pressed), 0.01),
        "{pressed:?}"
    );
    ui.mouse_up(ID, MouseButton::Left);
    // Open, it stays on its pressed plate once the pointer leaves.
    ui.hover(gpui_kit::point(px(790.), px(10.)));
    settle(&mut ui);
    ui.advance(duration::HOVER_OUT);
    let open = ui.fill_at(ID);
    assert!(
        testkit::same_color(open, plate(ladder.plate_pressed), 0.01),
        "{open:?}"
    );
}

#[gpui_kit::test]
fn an_unanswered_select_shows_its_placeholder_and_no_check(cx: &mut TestAppContext) {
    let mut ui = mount_with(cx, |form| form.selected = None);
    let tree = ui.frame();
    let trigger = tree.expect(ID);
    assert_eq!(trigger.value, None);
    ui.click(ID);
    let tree = settle(&mut ui);
    assert!(
        tree.nodes
            .iter()
            .filter(|node| node.role == Role::MenuItem)
            .all(|node| !node.states.checked)
    );
    // Nothing is current, so the pointer highlights nothing yet.
    assert!(highlighted(&tree).is_empty());
    ui.click(item("anthropic").as_str());
    assert_eq!(changes(&mut ui), ["anthropic"]);
}

#[gpui_kit::test]
fn one_option_or_none_or_disabled_reads_as_plain_text(cx: &mut TestAppContext) {
    for (name, arrange) in [
        (
            "one option",
            (|form: &mut Form| form.options.truncate(1)) as fn(&mut Form),
        ),
        ("disabled", |form: &mut Form| form.disabled = true),
        ("no option", |form: &mut Form| {
            form.options.clear();
            form.selected = None;
        }),
    ] {
        let mut ui = mount_with(cx, arrange);
        let colors = colors(&mut ui);
        let tree = ui.frame();
        let node = tree.expect(ID);
        assert_eq!(node.role, Role::Select, "{name}");
        assert!(node.states.disabled, "{name}");
        assert_eq!(node.bounds.height, geometry::HEIGHT.as_f32(), "{name}");
        let expected = if name == "no option" {
            None
        } else {
            Some("Anthropic")
        };
        assert_eq!(node.value.as_deref(), expected, "{name}");
        // No plate under the text, and no menu for a press.
        let ground = ui.fill_at(ID);
        assert!(
            testkit::same_color(ground, colors.surface, 0.01),
            "{name}: {ground:?}"
        );
        ui.click(ID);
        let tree = settle(&mut ui);
        assert!(!tree.contains(&format!("{ID}.menu")), "{name}");
        // Tab passes it by.
        ui.press("tab tab");
        assert!(ui.find("after").states.focused, "{name}");
    }
}

#[gpui_kit::test]
fn a_busy_select_rests_and_shows_a_loader_after_the_delay(cx: &mut TestAppContext) {
    let mut ui = mount_with(cx, |form| form.busy = true);
    let tree = ui.frame();
    assert!(tree.expect(ID).states.busy);
    ui.click(ID);
    let tree = settle(&mut ui);
    assert!(!tree.contains(&format!("{ID}.menu")), "it takes no click");
    ui.hover(ID);
    assert!(!ui.find(ID).states.hovered);
    ui.advance(delay::LOADER);
    ui.advance(duration::LOADER_FADE);
    assert!(ui.frame().contains(&format!("{ID}.loader")));
}

#[gpui_kit::test]
fn a_screen_reader_hears_a_combo_box_named_by_the_field(cx: &mut TestAppContext) {
    let mut ui = mount(cx);
    let window = ui.window();
    VisualTestContext::from_window(window, ui.cx()).simulate_accessibility_activation();
    ui.frame();
    ui.frame();
    let json = ui
        .cx()
        .update_window(window, |_, window, _| window.debug_a11y_tree_json())
        .unwrap()
        .expect("accessibility is active");
    let tree: serde_json::Value = serde_json::from_str(&json).unwrap();
    let combo: Vec<(Option<&str>, Option<&str>, Option<bool>)> = tree["nodes"]
        .as_object()
        .unwrap()
        .values()
        .map(|node| &node["aria"])
        .filter(|aria| aria["role"] == "ComboBox")
        .map(|aria| {
            (
                aria["label"].as_str(),
                aria["value"].as_str(),
                aria["expanded"].as_bool(),
            )
        })
        .collect();
    assert_eq!(combo, [(Some("Provider"), Some("Anthropic"), Some(false))]);
}
