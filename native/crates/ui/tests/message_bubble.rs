//! Message bubbles in a window (F-094, F-098): the person's own on the
//! bubble fill at the column's end, injected text outlined at its start
//! under its source, a long one that collapses from the pointer and the
//! keyboard with a ring, its quote, and the right click its owner hears.

use gpui_kit::prelude::*;
use gpui_kit::{Context, IntoElement, Render, TestAppContext, Window, div, px};
use ui::automation::Role;
use ui::message_bubble::{MessageBubble, Side};
use ui::testkit::{Harness, Options, same_color};
use ui::{ActiveTheme as _, tokens};

const OWN: &str = "pane.1.message.m1";
const INJECTED: &str = "pane.1.message.m2";

#[derive(Default)]
struct Chat {
    expanded: bool,
    toggles: Vec<bool>,
    menus: usize,
}

impl Render for Chat {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let toggled = cx.entity();
        let menu = cx.entity();
        let text = if self.expanded {
            "line 1\nline 2\nline 3"
        } else {
            "line 1…"
        };
        div()
            .w(px(400.))
            .p(px(16.))
            .flex()
            .flex_col()
            .gap(px(16.))
            .child(
                MessageBubble::new(OWN, "> earlier\n\nline 1\nline 2\nline 3", text)
                    .description("You")
                    .quote(Some("earlier".into()))
                    .collapsible(self.expanded)
                    .command("message.toggle")
                    .on_toggle(move |open, _, cx| {
                        toggled.update(cx, |chat, cx| {
                            chat.toggles.push(open);
                            chat.expanded = open;
                            cx.notify();
                        })
                    })
                    .on_secondary_click(move |_, _, cx| {
                        menu.update(cx, |chat, cx| {
                            chat.menus += 1;
                            cx.notify();
                        })
                    }),
            )
            .child(
                MessageBubble::new(INJECTED, "Continue the task.", "Continue the task.")
                    .description("OpenCode")
                    .side(Side::Injected {
                        source: "Added by OpenCode".into(),
                    }),
            )
    }
}

fn mount(cx: &TestAppContext) -> Harness<Chat> {
    Harness::mount(cx, Options::new(440., 400.), |_, cx| {
        cx.new(|_| Chat::default())
    })
}

#[gpui_kit::test]
fn the_own_message_ends_the_column_and_the_injected_one_starts_it(cx: &mut TestAppContext) {
    let mut ui = mount(cx);
    let tree = ui.frame();
    tree.assert_no_conflicts();
    let own = tree.expect(OWN);
    assert_eq!(own.role, Role::Message);
    assert_eq!(own.description.as_deref(), Some("You"));
    let injected = tree.expect(INJECTED);
    assert_eq!(injected.description.as_deref(), Some("OpenCode"));
    assert!(own.bounds.x > injected.bounds.x, "own at the end");
    // Within the column's 78 %.
    assert!(own.bounds.width <= 400. * ui::metrics::BUBBLE_MAX_WIDTH + 0.5);
    let source = tree.expect("pane.1.message.m2.source");
    assert_eq!(&*source.label, "Added by OpenCode");
    assert!(source.bounds.y + source.bounds.height <= injected.bounds.y);
    // The quote leads the own message.
    let quote = tree.expect("pane.1.message.m1.quote");
    assert_eq!(&*quote.label, "earlier");
    assert!(quote.bounds.y < own.bounds.y + own.bounds.height / 2.);
}

#[gpui_kit::test]
fn the_own_message_is_filled_and_the_injected_one_outlined(cx: &mut TestAppContext) {
    let mut ui = mount(cx);
    let colors = ui.read(|_, cx| cx.theme().colors);
    let own = ui.find(OWN).bounds;
    let injected = ui.find(INJECTED).bounds;
    let paints = ui.paint();
    let plate = |bounds: &ui::automation::Rect| {
        paints
            .iter()
            .find(|paint| {
                (paint.bounds.x - bounds.x).abs() < 0.5 && (paint.bounds.y - bounds.y).abs() < 0.5
            })
            .cloned()
            .expect("a plate")
    };
    let own = plate(&own);
    assert!(same_color(
        own.fill.expect("filled"),
        colors.stage.bubble,
        0.004
    ));
    assert_eq!(own.border_widths, [0.; 4]);
    let injected = plate(&injected);
    assert!(injected.fill.is_none_or(|fill| fill.a == 0.), "no fill");
    assert_eq!(
        injected.border_widths,
        [tokens::stroke::HAIRLINE.as_f32(); 4]
    );
    assert!(same_color(injected.border_color, colors.hairline(), 0.004));
}

#[gpui_kit::test]
fn a_click_toggles_a_long_message(cx: &mut TestAppContext) {
    let mut ui = mount(cx);
    let own = ui.find(OWN);
    assert!(!own.states.expanded);
    assert_eq!(own.command.as_deref(), Some("message.toggle"));
    ui.click(OWN);
    assert!(ui.find(OWN).states.expanded);
    ui.click(OWN);
    assert!(!ui.find(OWN).states.expanded);
    assert_eq!(ui.read(|chat, _| chat.toggles.clone()), [true, false]);
    // A short one takes no toggle.
    assert!(ui.find(INJECTED).command.is_none());
    ui.click(INJECTED);
    assert_eq!(ui.read(|chat, _| chat.toggles.len()), 2);
}

#[gpui_kit::test]
fn the_keyboard_toggles_a_long_message_with_a_ring(cx: &mut TestAppContext) {
    let mut ui = mount(cx);
    ui.press("tab");
    let own = ui.find(OWN);
    assert!(own.states.focused && own.states.focus_visible);
    ui.press("enter");
    assert!(ui.find(OWN).states.expanded);
    ui.press("space");
    assert!(!ui.find(OWN).states.expanded);
    ui.press("right");
    assert!(ui.find(OWN).states.expanded);
    ui.press("left");
    assert!(!ui.find(OWN).states.expanded);
    assert_eq!(
        ui.read(|chat, _| chat.toggles.clone()),
        [true, false, true, false],
        "one toggle per key"
    );
    // A click focuses without a ring.
    ui.click(INJECTED);
    ui.click(OWN);
    let own = ui.find(OWN);
    assert!(own.states.focused && !own.states.focus_visible);
}

#[gpui_kit::test]
fn a_right_click_asks_for_the_menu(cx: &mut TestAppContext) {
    let mut ui = mount(cx);
    ui.right_click(OWN);
    assert_eq!(ui.read(|chat, _| chat.menus), 1);
    assert!(
        !ui.find(OWN).states.expanded,
        "a right click does not toggle"
    );
}
