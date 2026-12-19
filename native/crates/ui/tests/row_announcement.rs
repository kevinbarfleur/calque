//! What a list row says to automation and to a screen reader (ROW-55): the
//! announcement that replaces its drawn label, its selected state, and an
//! expanded state only for a row that folds something.

use gpui_kit::prelude::*;
use gpui_kit::{
    ClickEvent, Context, IntoElement, Render, TestAppContext, VisualTestContext, Window, div, px,
};
use serde_json::{Value, json};
use ui::testkit::{Harness, Options};
use ui::{ListRow, SessionLine, SessionState};

const SAID: &str = "atlas, Port the sidebar, Idle, 5m";

/// A chat's row that announces itself and folds a child, a plain row, and
/// a row that shows more without a chevron.
#[derive(Default)]
struct List {
    selected: bool,
    folded: bool,
}

impl Render for List {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let line = SessionLine::new("list.chat", SessionState::Idle).age(Some("5m".into()));
        let this = cx.entity();
        div()
            .w(px(320.))
            .p(px(8.))
            .flex()
            .flex_col()
            .child(
                ListRow::new("list.chat", "Port the sidebar")
                    .announce(SAID)
                    .session(line, cx)
                    .session_fold(!self.folded)
                    .on_toggle(move |open, _, cx| {
                        this.update(cx, |list, cx| {
                            list.folded = !open;
                            cx.notify();
                        })
                    })
                    .selected(self.selected)
                    .on_click(cx.listener(|list, _: &ClickEvent, _, cx| {
                        list.selected = true;
                        cx.notify();
                    })),
            )
            .child(ListRow::new("list.plain", "Settings"))
            .child(ListRow::new("list.more", "3 more").expanded(false))
    }
}

fn mount(cx: &TestAppContext) -> Harness<List> {
    let mut ui = Harness::mount(cx, Options::new(600., 300.), |_, cx| {
        cx.new(|_| List::default())
    });
    let window = ui.window();
    VisualTestContext::from_window(window, ui.cx()).simulate_accessibility_activation();
    ui.frame();
    ui.frame();
    ui
}

/// What the platform's accessibility layer heard of the element named
/// `name`: its role, selected and expanded states.
#[track_caller]
fn heard(ui: &mut Harness<List>, name: &str) -> Value {
    ui.frame();
    let window = ui.window();
    let json = ui
        .cx()
        .update_window(window, |_, window, _| window.debug_a11y_tree_json())
        .expect("the test window is open")
        .expect("accessibility is active");
    let tree: Value = serde_json::from_str(&json).unwrap();
    let found: Vec<&Value> = tree["nodes"]
        .as_object()
        .unwrap()
        .values()
        .map(|node| &node["aria"])
        .filter(|aria| aria["label"] == json!(name))
        .collect();
    assert_eq!(found.len(), 1, "{name:?} in {json}");
    json!({
        "role": found[0]["role"],
        "selected": found[0]["selected"],
        "expanded": found[0]["expanded"],
    })
}

#[gpui_kit::test]
fn the_announcement_names_the_row_and_the_title_names_its_chevron(cx: &mut TestAppContext) {
    let mut ui = mount(cx);
    let tree = ui.frame();
    tree.assert_no_conflicts();
    let row = tree.expect("list.chat");
    assert_eq!(row.label.as_ref(), SAID);
    assert_eq!(row.description.as_deref(), Some("Idle"));
    assert_eq!(row.value.as_deref(), Some("5m"));
    assert!(row.states.expanded && !row.states.selected);
    assert_eq!(
        tree.expect("list.chat.disclosure").label.as_ref(),
        "Collapse Port the sidebar"
    );
    // A row that announces nothing is named by its drawn label.
    assert_eq!(tree.expect("list.plain").label.as_ref(), "Settings");

    assert_eq!(
        heard(&mut ui, SAID),
        json!({ "role": "ListItem", "selected": false, "expanded": true })
    );
    // A row that folds nothing has no expanded state; one that shows more
    // without a chevron has one.
    assert_eq!(
        heard(&mut ui, "Settings"),
        json!({ "role": "ListItem", "selected": false, "expanded": null })
    );
    assert_eq!(heard(&mut ui, "3 more")["expanded"], json!(false));
}

#[gpui_kit::test]
fn selection_and_folding_reach_the_screen_reader(cx: &mut TestAppContext) {
    let mut ui = mount(cx);
    ui.click("list.chat");
    let row = ui.find("list.chat");
    assert!(row.states.selected);
    assert_eq!(row.label.as_ref(), SAID);
    assert_eq!(heard(&mut ui, SAID)["selected"], json!(true));

    ui.click("list.chat.disclosure");
    let row = ui.find("list.chat");
    assert!(!row.states.expanded);
    assert_eq!(row.label.as_ref(), SAID, "folding keeps the words");
    assert_eq!(
        heard(&mut ui, SAID),
        json!({ "role": "ListItem", "selected": true, "expanded": false })
    );
}
