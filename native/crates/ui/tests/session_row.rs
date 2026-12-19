//! A chat's row and its group's header in a window (ROW-01 to ROW-05,
//! ROW-19, LST-08): the geometry, the parts of the status line in every
//! state, and the row's own states through simulated input.

use gpui_kit::prelude::*;
use gpui_kit::{
    ClickEvent, Context, IntoElement, MouseButton, Render, TestAppContext, Window, div, px,
};
use ui::automation::{Role, Tree};
use ui::testkit::{Harness, Options};
use ui::{GroupHeader, ListRow, SessionLine, SessionState};

#[derive(Default)]
struct Rows {
    opened: Vec<&'static str>,
}

fn line(id: &str, state: SessionState) -> SessionLine {
    SessionLine::new(id.to_string(), state)
        .age(Some("5m".into()))
        .branch(Some("main".into()))
}

impl Render for Rows {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let row =
            |id: &'static str, title: &'static str, line: SessionLine, cx: &mut Context<Self>| {
                ListRow::new(id, title)
                    .session(line, cx)
                    .on_click(cx.listener(move |rows, _: &ClickEvent, _, cx| {
                        rows.opened.push(id);
                        cx.notify();
                    }))
            };
        let working = row(
            "rows.working",
            "Port the sidebar",
            line("rows.working", SessionState::Working).activity(Some("shell cargo test".into())),
            cx,
        )
        .busy(true);
        let waiting = row(
            "rows.waiting",
            "Ship the release",
            line("rows.waiting", SessionState::Waiting)
                .label("Needs approval")
                .caption(Some("Needs approval".into())),
            cx,
        );
        let offline = row(
            "rows.offline",
            "Rewrite the parser",
            line("rows.offline", SessionState::Offline),
            cx,
        );
        let idle = row(
            "rows.idle",
            "Fix the build",
            line("rows.idle", SessionState::Idle),
            cx,
        );
        let reply = row(
            "rows.reply",
            "A very long title that cannot fit in the column, however wide the window is",
            line("rows.reply", SessionState::Idle).activity(Some(
                "A long first line of the last reply that ends in an ellipsis long before the row ends"
                    .into(),
            )),
            cx,
        )
        .unread(true)
        .selected(true);
        let bare = row(
            "rows.bare",
            "Notes",
            SessionLine::new("rows.bare", SessionState::Idle),
            cx,
        );
        div()
            .w(px(300.))
            .p(px(8.))
            .flex()
            .flex_col()
            .child(GroupHeader::new("rows.header", "atlas, main"))
            .child(working)
            .child(waiting)
            .child(offline)
            .child(idle)
            .child(reply)
            .child(bare)
    }
}

fn mount(cx: &TestAppContext) -> Harness<Rows> {
    Harness::mount(cx, Options::new(600., 500.), |_, cx| {
        cx.new(|_| Rows::default())
    })
}

fn close(a: f32, b: f32) -> bool {
    (a - b).abs() < 0.51
}

fn has(tree: &Tree, id: &str) -> bool {
    tree.contains(id)
}

#[gpui_kit::test]
fn rows_and_header_take_the_reference_geometry(cx: &mut TestAppContext) {
    let mut ui = mount(cx);
    let tree = ui.frame();
    tree.assert_no_conflicts();
    assert_eq!(tree.unlabeled().count(), 0);

    let header = tree.expect("rows.header");
    assert_eq!(header.role, Role::Heading);
    // 8 of padding, then the header's 32 px: the first row starts there.
    let first = tree.expect("rows.working");
    assert!(close(first.bounds.y, 8. + 32.), "{first:?}");
    // The label sits low in the header, on the titles' edge (8 + 14).
    assert!(close(header.bounds.x, 8. + 14.), "{header:?}");
    assert!(close(header.bounds.y + header.bounds.height, 8. + 32. - 5.));
    for id in [
        "rows.working",
        "rows.waiting",
        "rows.offline",
        "rows.idle",
        "rows.reply",
        "rows.bare",
    ] {
        let row = tree.expect(id);
        assert!(close(row.bounds.height, 38.), "{id}: {:?}", row.bounds);
        assert_eq!(row.role, Role::Row);
    }
    // Rows follow each other with no gap.
    let waiting = tree.expect("rows.waiting");
    assert!(close(waiting.bounds.y, first.bounds.y + 38.));
    // The status line starts on the titles' edge, under the header's label.
    let mark = tree.expect("rows.working.mark");
    assert!(close(mark.bounds.x, header.bounds.x), "{mark:?}");
    assert!(mark.bounds.width <= 5.5);
}

#[gpui_kit::test]
fn the_status_line_shows_the_parts_of_each_state(cx: &mut TestAppContext) {
    let mut ui = mount(cx);
    let tree = ui.frame();

    // Working: the dot, no age, the activity before the branch.
    let working = tree.expect("rows.working");
    assert_eq!(working.description.as_deref(), Some("Working"));
    assert_eq!(working.value, None);
    assert!(working.states.busy);
    assert_eq!(
        tree.expect("rows.working.mark").value.as_deref(),
        Some("working")
    );
    assert!(!has(&tree, "rows.working.age"));
    assert_eq!(
        tree.expect("rows.working.activity").label,
        "shell cargo test"
    );
    assert!(!has(&tree, "rows.working.branch"));

    // Waiting, as a copy in Needs attention: dot, age, the caption at the end.
    let waiting = tree.expect("rows.waiting");
    assert_eq!(waiting.description.as_deref(), Some("Needs approval"));
    assert_eq!(waiting.value.as_deref(), Some("5m"));
    assert_eq!(
        tree.expect("rows.waiting.mark").value.as_deref(),
        Some("waiting")
    );
    let age = tree.expect("rows.waiting.age");
    assert_eq!(
        (age.label.as_ref(), age.description.as_deref()),
        ("Age", Some("5m"))
    );
    assert!(!has(&tree, "rows.waiting.branch"));
    let caption = tree.expect("rows.waiting.caption");
    assert!(close(
        caption.bounds.x + caption.bounds.width,
        waiting.bounds.x + waiting.bounds.width - 8.
    ));

    // Offline: the danger dot and the age.
    assert_eq!(
        tree.expect("rows.offline.mark").value.as_deref(),
        Some("failed")
    );
    assert_eq!(
        tree.expect("rows.offline").description.as_deref(),
        Some("Not connected")
    );
    assert!(has(&tree, "rows.offline.age"));

    // Idle: no dot, the age, the branch.
    assert!(!has(&tree, "rows.idle.mark"));
    assert_eq!(tree.expect("rows.idle.branch").label, "main");
    assert_eq!(
        tree.expect("rows.idle").description.as_deref(),
        Some("Idle")
    );

    // A long title and activity end inside the row; unread and selected are states.
    let reply = tree.expect("rows.reply");
    assert!(reply.states.unread && reply.states.selected);
    let activity = tree.expect("rows.reply.activity");
    assert!(activity.bounds.x + activity.bounds.width <= reply.bounds.x + reply.bounds.width);

    // Nothing to say: an empty line, the row still 38 high.
    for part in ["mark", "age", "activity", "branch", "caption"] {
        assert!(!has(&tree, &format!("rows.bare.{part}")), "{part}");
    }
}

#[gpui_kit::test]
fn a_row_answers_the_pointer_and_the_keyboard(cx: &mut TestAppContext) {
    let mut ui = mount(cx);
    ui.hover("rows.idle");
    assert!(ui.find("rows.idle").states.hovered);
    ui.mouse_down("rows.idle", MouseButton::Left);
    assert!(ui.find("rows.idle").states.pressed);
    ui.mouse_up("rows.idle", MouseButton::Left);
    assert_eq!(ui.read(|rows, _| rows.opened.clone()), ["rows.idle"]);

    let mut reached = false;
    for _ in 0..12 {
        ui.press("tab");
        if ui.find("rows.offline").states.focused {
            reached = true;
            break;
        }
    }
    assert!(reached, "Tab reaches the row");
    assert!(ui.find("rows.offline").states.focus_visible);
    ui.press("enter");
    assert_eq!(
        ui.read(|rows, _| rows.opened.clone()),
        ["rows.idle", "rows.offline"]
    );
}
