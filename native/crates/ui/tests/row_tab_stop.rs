//! A list that is one tab stop (ROW-36): rows that are no tab stop are
//! passed by Tab, still take the keyboard when given it, show the ring for
//! it, and run on Enter.

use gpui_kit::prelude::*;
use gpui_kit::{ClickEvent, Context, IntoElement, Render, TestAppContext, Window, div, px};
use ui::ListRow;
use ui::testkit::{Harness, Options};

/// Three rows, the middle one the list's stop, then a row of another list.
#[derive(Default)]
struct List {
    runs: Vec<&'static str>,
}

impl Render for List {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let row = |id: &'static str, stop: bool, cx: &mut Context<Self>| {
            ListRow::new(id, id).tab_stop(stop).on_click(cx.listener(
                move |list: &mut Self, _: &ClickEvent, _, cx| {
                    list.runs.push(id);
                    cx.notify();
                },
            ))
        };
        div()
            .w(px(280.))
            .flex()
            .flex_col()
            .child(row("list.a", false, cx))
            .child(row("list.b", true, cx))
            .child(row("list.c", false, cx))
            .child(row("other", true, cx))
    }
}

fn focused(ui: &mut Harness<List>) -> Vec<String> {
    ui.frame()
        .nodes
        .iter()
        .filter(|node| node.states.focused)
        .map(|node| node.id.to_string())
        .collect()
}

#[gpui_kit::test]
fn tab_passes_the_rows_that_are_no_stop(cx: &mut TestAppContext) {
    let mut ui = Harness::mount(cx, Options::new(400., 300.), |_, cx| {
        cx.new(|_| List::default())
    });
    ui.press("tab");
    assert_eq!(focused(&mut ui), ["list.b"]);
    ui.press("tab");
    assert_eq!(focused(&mut ui), ["other"], "the list is left at once");
    ui.press("shift-tab");
    assert_eq!(focused(&mut ui), ["list.b"]);

    // Given the keyboard, a row that is no stop takes it, with the ring,
    // runs on Enter, and Tab moves on from it.
    ui.update(|_, window, cx| {
        let handle = ui::automation::focus_handle(window, "list.c").expect("the row is drawn");
        window.focus(&handle, cx);
    });
    let row = ui.find("list.c");
    assert!(row.states.focused && row.states.focus_visible);
    ui.press("enter");
    assert_eq!(ui.read(|list, _| list.runs.clone()), ["list.c"]);
    ui.press("tab");
    assert_eq!(focused(&mut ui), ["other"]);
}
