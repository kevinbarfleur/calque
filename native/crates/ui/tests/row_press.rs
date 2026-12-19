//! A row that runs on the press (ROW-35, SH-40): at once, without taking
//! the keyboard from what it opened, with nothing more on the release; a
//! double click presses twice; Enter, Space and a modified click still
//! click; the chevron folds without pressing; the pointer's comings and
//! goings are heard; a row beside the selection takes a weaker wash (LST-20).

use gpui_kit::prelude::*;
use gpui_kit::{
    ClickEvent, Context, FocusHandle, InputEvent as _, IntoElement, Modifiers, MouseButton,
    MouseDownEvent, MouseUpEvent, Pixels, Point, Render, Rgba, TestAppContext, Window, div, point,
    px,
};
use std::time::Duration;
use ui::automation::{Node, Role};
use ui::list_row::{beside_selection, selection};
use ui::testkit::{Harness, Options, same_color};
use ui::{ActiveTheme as _, Automation as _, ListRow};

/// Three rows that run on the press, the first folding others, and a field
/// that the press gives the keyboard to, as an opened chat's message box.
struct List {
    log: Vec<String>,
    field: FocusHandle,
    expanded: bool,
    selected: Option<&'static str>,
    beside: Option<&'static str>,
}

impl List {
    fn new(cx: &mut Context<Self>) -> Self {
        Self {
            log: Vec::new(),
            field: cx.focus_handle(),
            expanded: false,
            selected: None,
            beside: None,
        }
    }
}

impl Render for List {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let row = |id: &'static str, list: &Self, cx: &mut Context<Self>| {
            let (press, click, hover) = (cx.entity(), cx.entity(), cx.entity());
            ListRow::new(id, id)
                .selected(list.selected == Some(id))
                .beside(list.beside == Some(id))
                .on_press(move |event: &MouseDownEvent, window, cx| {
                    press.update(cx, |list, cx| {
                        list.log.push(format!("press {id} {}", event.click_count));
                        window.focus(&list.field, cx);
                        cx.notify();
                    });
                })
                .on_click(move |_: &ClickEvent, _, cx| {
                    click.update(cx, |list, cx| {
                        list.log.push(format!("click {id}"));
                        cx.notify();
                    });
                })
                .on_hover(move |hovered, _, cx| {
                    hover.update(cx, |list, _| {
                        list.log.push(format!("hover {id} {hovered}"));
                    });
                })
        };
        let toggle = cx.entity();
        let first =
            row("list.a", self, cx)
                .disclosure(self.expanded)
                .on_toggle(move |open, _, cx| {
                    toggle.update(cx, |list, cx| {
                        list.expanded = open;
                        list.log.push(format!("toggle {open}"));
                        cx.notify();
                    });
                });
        div()
            .w(px(280.))
            .flex()
            .flex_col()
            .child(first)
            .child(row("list.b", self, cx))
            .child(row("list.c", self, cx))
            .child(
                div()
                    .id("field")
                    .h(px(20.))
                    .track_focus(&self.field)
                    .automation(
                        Node::new("field", Role::TextField, "Field").focus(&self.field, window),
                    ),
            )
    }
}

fn mount(cx: &mut TestAppContext) -> Harness<List> {
    Harness::mount(cx, Options::new(400., 300.), |_, cx| cx.new(List::new))
}

/// What the rows heard, emptied.
fn heard(ui: &mut Harness<List>) -> Vec<String> {
    ui.update(|list, _, _| std::mem::take(&mut list.log))
}

/// What the rows heard but the pointer's comings and goings, emptied.
fn ran(ui: &mut Harness<List>) -> Vec<String> {
    heard(ui)
        .into_iter()
        .filter(|entry| !entry.starts_with("hover"))
        .collect()
}

fn center(ui: &mut Harness<List>, id: &str) -> Point<Pixels> {
    ui.find(id).bounds.center()
}

/// A press and a release of the primary button holding `modifiers`.
fn click_with(ui: &mut Harness<List>, id: &str, modifiers: Modifiers) {
    let position = center(ui, id);
    ui.hover(id);
    let window = ui.window();
    ui.cx()
        .update_window(window, |_, window, cx| {
            window.dispatch_event(
                MouseDownEvent {
                    button: MouseButton::Left,
                    position,
                    modifiers,
                    click_count: 1,
                    first_mouse: false,
                }
                .to_platform_input(),
                cx,
            );
            window.dispatch_event(
                MouseUpEvent {
                    button: MouseButton::Left,
                    position,
                    modifiers,
                    click_count: 1,
                }
                .to_platform_input(),
                cx,
            );
        })
        .unwrap();
    ui.settle();
}

#[gpui_kit::test]
fn a_press_runs_at_once_and_its_release_runs_nothing_more(cx: &mut TestAppContext) {
    let mut ui = mount(cx);
    ui.mouse_down("list.b", MouseButton::Left);
    assert_eq!(ran(&mut ui), ["press list.b 1"], "the press ran the row");
    assert!(ui.find("list.b").states.pressed);
    ui.mouse_up("list.b", MouseButton::Left);
    assert!(ran(&mut ui).is_empty(), "the release ran nothing more");
}

#[gpui_kit::test]
fn what_the_press_gave_the_keyboard_keeps_it(cx: &mut TestAppContext) {
    let mut ui = mount(cx);
    ui.click("list.b");
    let tree = ui.frame();
    assert!(
        tree.expect("field").states.focused,
        "the field has the keyboard"
    );
    assert!(
        !tree.expect("list.b").states.focused,
        "the row did not take it"
    );
}

#[gpui_kit::test]
fn a_press_then_a_drag_to_another_row_runs_only_the_press(cx: &mut TestAppContext) {
    let mut ui = mount(cx);
    ui.drag("list.a", "list.c");
    assert_eq!(ran(&mut ui), ["press list.a 1"]);
}

#[gpui_kit::test]
fn a_double_click_presses_twice_with_its_count(cx: &mut TestAppContext) {
    let mut ui = mount(cx);
    ui.double_click("list.c");
    assert_eq!(ran(&mut ui), ["press list.c 1", "press list.c 2"]);
}

#[gpui_kit::test]
fn enter_space_and_a_modified_click_still_click(cx: &mut TestAppContext) {
    let mut ui = mount(cx);
    ui.update(|_, window, cx| {
        let row = ui::automation::focus_handle(window, "list.b").expect("the row is drawn");
        window.focus(&row, cx);
    });
    ui.press("enter");
    ui.press("space");
    assert_eq!(ran(&mut ui), ["click list.b", "click list.b"]);

    click_with(&mut ui, "list.c", Modifiers::control());
    assert_eq!(
        ran(&mut ui),
        ["click list.c"],
        "a modified press waits for its release"
    );
}

#[gpui_kit::test]
fn the_chevron_folds_without_pressing_the_row(cx: &mut TestAppContext) {
    let mut ui = mount(cx);
    ui.click("list.a.disclosure");
    assert_eq!(ran(&mut ui), ["toggle true"]);
}

#[gpui_kit::test]
fn the_row_hears_the_pointer_come_and_go(cx: &mut TestAppContext) {
    let mut ui = mount(cx);
    ui.hover("list.a");
    assert_eq!(heard(&mut ui), ["hover list.a true"]);
    ui.hover("list.b");
    let mut moved = heard(&mut ui);
    moved.sort();
    assert_eq!(moved, ["hover list.a false", "hover list.b true"]);
    ui.hover(point(px(390.), px(290.)));
    assert_eq!(heard(&mut ui), ["hover list.b false"]);
}

/// `top` over `below`, with straight alpha, as the frame composes them.
fn over(below: Rgba, top: Rgba) -> Rgba {
    let alpha = top.a + below.a * (1. - top.a);
    let channel = |top_channel: f32, below_channel: f32| {
        (top_channel * top.a + below_channel * below.a * (1. - top.a)) / alpha
    };
    Rgba {
        r: channel(top.r, below.r),
        g: channel(top.g, below.g),
        b: channel(top.b, below.b),
        a: alpha,
    }
}

#[gpui_kit::test]
fn a_row_beside_the_selection_takes_a_weaker_wash(cx: &mut TestAppContext) {
    let mut ui = mount(cx);
    let window = ui.window();
    ui.cx()
        .update_window(window, |_, window, _| window.activate_window())
        .unwrap();
    ui.update(|list, _, cx| {
        list.selected = Some("list.a");
        list.beside = Some("list.b");
        cx.notify();
    });
    ui.frame();
    ui.advance(Duration::from_millis(600));
    let tree = ui.frame();
    let (a, b) = (tree.expect("list.a"), tree.expect("list.b"));
    assert!(a.states.selected && !a.states.beside);
    assert!(b.states.beside && !b.states.selected);

    let colors = ui.read(|_, cx| cx.theme().colors);
    let ground = ui.fill_at(point(px(390.), px(290.)));
    let wash = |alpha: f32| over(ground, Rgba::from(colors.ink.opacity(alpha)));
    let beside = beside_selection(&colors, true);
    assert!(0. < beside && beside < selection(&colors, true));
    assert!(same_color(
        ui.fill_at("list.a"),
        wash(selection(&colors, true)),
        0.004
    ));
    assert!(same_color(ui.fill_at("list.b"), wash(beside), 0.004));

    // Selected and beside at once, a row is the selection only.
    ui.update(|list, _, cx| {
        list.beside = Some("list.a");
        cx.notify();
    });
    assert!(!ui.find("list.a").states.beside);
}
