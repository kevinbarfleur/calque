//! A chat's row with sub-agent chats under it, in a window (ROW-09, ROW-11):
//! the 28 px child row and its indent, the chevron in the row's lead, its
//! turn on the list's fold, its washes, and folding from the pointer and the
//! keyboard without opening the chat.

use gpui_kit::prelude::*;
use gpui_kit::{
    ClickEvent, Context, IntoElement, MouseButton, Render, Rgba, TestAppContext, Window, div, px,
};
use std::time::Duration;
use ui::automation::Role;
use ui::motion::{self, Preference};
use ui::testkit::{Harness, Options, same_color};
use ui::{ListRow, SessionLine, SessionState};

/// A parent, a child that folds a grandchild, a leaf child, and a row six
/// levels deep that folds.
#[derive(Default)]
struct Tree {
    opened: Vec<&'static str>,
    folded: Vec<&'static str>,
    toggles: Vec<(&'static str, bool)>,
}

impl Tree {
    fn row(
        &self,
        id: &'static str,
        title: &'static str,
        depth: usize,
        folds: bool,
        cx: &mut Context<Self>,
    ) -> ListRow {
        let line = SessionLine::new(id, SessionState::Idle)
            .age(Some("5m".into()))
            .branch(Some("main".into()));
        let mut row = ListRow::new(id, title)
            .session(line, cx)
            .on_click(cx.listener(move |tree, _: &ClickEvent, _, cx| {
                tree.opened.push(id);
                cx.notify();
            }));
        if depth > 0 {
            row = row.sub_session(depth);
        }
        if folds {
            let this = cx.entity();
            row = row
                .session_fold(!self.folded.contains(&id))
                .on_toggle(move |open, _, cx| {
                    this.update(cx, |tree, cx| {
                        tree.toggles.push((id, open));
                        if open {
                            tree.folded.retain(|folded| *folded != id);
                        } else {
                            tree.folded.push(id);
                        }
                        cx.notify();
                    })
                });
        }
        row
    }
}

impl Render for Tree {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        div()
            .w(px(320.))
            .p(px(8.))
            .flex()
            .flex_col()
            .child(self.row("tree.parent", "Port the sidebar", 0, true, cx))
            .child(self.row("tree.child", "Explore the list", 1, true, cx))
            .child(self.row("tree.grand", "Read the order", 2, false, cx))
            .child(self.row("tree.leaf", "Check the rows", 1, false, cx))
            .child(self.row("tree.deep", "Six levels down", 6, true, cx))
    }
}

fn mount(cx: &TestAppContext) -> Harness<Tree> {
    let mut ui = Harness::mount(cx, Options::new(600., 400.), |_, cx| {
        cx.new(|_| Tree::default())
    });
    // Fills read in an active window, as the person sees them.
    let window = ui.window();
    ui.cx()
        .update_window(window, |_, window, _| window.activate_window())
        .unwrap();
    ui.settle();
    ui
}

fn close(a: f32, b: f32) -> bool {
    (a - b).abs() < 0.51
}

fn turn(ui: &mut Harness<Tree>, id: &str) -> f32 {
    ui.frame()
        .expect(id)
        .value
        .as_deref()
        .and_then(|value| value.parse().ok())
        .expect("the chevron reports its turn")
}

#[gpui_kit::test]
fn child_rows_are_one_short_line_indented_ten_pixels_a_level(cx: &mut TestAppContext) {
    let mut ui = mount(cx);
    let tree = ui.frame();
    tree.assert_no_conflicts();
    assert_eq!(tree.unlabeled().count(), 0);

    // ROW-02: the parent keeps its 38 px row; ROW-09: children take 28.
    let parent = tree.expect("tree.parent");
    assert!(close(parent.bounds.height, 38.), "{parent:?}");
    for id in ["tree.child", "tree.grand", "tree.leaf", "tree.deep"] {
        let row = tree.expect(id);
        assert!(close(row.bounds.height, 28.), "{id}: {:?}", row.bounds);
        assert_eq!(row.role, Role::Row);
        // One line: the status line's parts are gone, the state still
        // describes the row.
        assert_eq!(row.description.as_deref(), Some("Idle"), "{id}");
        assert!(!tree.contains(&format!("{id}.age")), "{id}");
        assert!(!tree.contains(&format!("{id}.branch")), "{id}");
    }
    // The rows follow each other with no gap.
    let child = tree.expect("tree.child");
    assert!(close(child.bounds.y, parent.bounds.y + 38.));

    // ROW-01, ROW-11: the chevron's column is 2 px past the indent, 12 px
    // wide, as tall as the row: the indent is 10 px a level, up to four.
    for (id, indent) in [("tree.parent", 0.), ("tree.child", 10.), ("tree.deep", 40.)] {
        let row = tree.expect(id);
        let chevron = tree.expect(&format!("{id}.disclosure"));
        assert_eq!(chevron.role, Role::Button);
        assert!(
            close(chevron.bounds.x, row.bounds.x + indent + 2.),
            "{id}: {chevron:?}"
        );
        assert!(close(chevron.bounds.width, 12.), "{id}: {chevron:?}");
        assert!(close(chevron.bounds.y, row.bounds.y), "{id}: {chevron:?}");
        assert!(
            close(chevron.bounds.height, row.bounds.height),
            "{id}: {chevron:?}"
        );
        assert!(chevron.states.expanded);
        assert!(row.states.expanded);
    }
    assert!(!tree.contains("tree.grand.disclosure"));
    assert!(!tree.contains("tree.leaf.disclosure"));
    assert_eq!(
        tree.expect("tree.child.disclosure").label.as_ref(),
        "Collapse Explore the list"
    );
}

#[gpui_kit::test]
fn the_chevron_folds_without_opening_and_turns_on_the_fold(cx: &mut TestAppContext) {
    let mut ui = mount(cx);
    assert_eq!(turn(&mut ui, "tree.parent.disclosure"), 90.);

    ui.click("tree.parent.disclosure");
    assert_eq!(
        ui.read(|tree, _| tree.toggles.clone()),
        [("tree.parent", false)]
    );
    assert!(ui.read(|tree, _| tree.opened.is_empty()));
    assert!(!ui.find("tree.parent").states.expanded);
    assert_eq!(
        ui.find("tree.parent.disclosure").label.as_ref(),
        "Expand Port the sidebar"
    );
    // F-054: on the list's fold, the reference spring, from down to right:
    // about a third of the way at 80 ms, at rest once the fold settles.
    ui.advance(Duration::from_millis(80));
    let turning = turn(&mut ui, "tree.parent.disclosure");
    let travelled = 1. - turning / 90.;
    let expected = motion::fold::spring().position(0., 1., Duration::from_millis(80));
    assert!(
        (travelled - expected).abs() < 0.02,
        "the fold's share of the quarter: {turning}"
    );
    ui.advance(motion::fold::settle_time());
    assert_eq!(turn(&mut ui, "tree.parent.disclosure"), 0.);

    ui.click("tree.parent.disclosure");
    ui.advance(motion::fold::settle_time());
    assert_eq!(turn(&mut ui, "tree.parent.disclosure"), 90.);

    // Under reduced motion the chevron turns at once.
    ui.cx()
        .update(|cx| motion::set_preference(Preference::Reduce, cx));
    ui.click("tree.child.disclosure");
    assert_eq!(turn(&mut ui, "tree.child.disclosure"), 0.);
    // A click on the row itself opens it.
    ui.click("tree.child");
    assert_eq!(ui.read(|tree, _| tree.opened.clone()), ["tree.child"]);
}

#[gpui_kit::test]
fn the_focused_row_folds_with_left_and_unfolds_with_right(cx: &mut TestAppContext) {
    let mut ui = mount(cx);
    let mut reached = false;
    for _ in 0..12 {
        ui.press("tab");
        if ui.find("tree.child").states.focused {
            reached = true;
            break;
        }
    }
    assert!(reached, "Tab reaches the child row");
    assert!(ui.find("tree.child").states.focus_visible);
    ui.press("left");
    ui.press("left");
    ui.press("right");
    ui.press("right");
    assert_eq!(
        ui.read(|tree, _| tree.toggles.clone()),
        [("tree.child", false), ("tree.child", true)]
    );
    assert!(ui.read(|tree, _| tree.opened.is_empty()));
    // A row that folds nothing lets the arrows pass.
    for _ in 0..4 {
        ui.press("tab");
        if ui.find("tree.leaf").states.focused {
            break;
        }
    }
    assert!(ui.find("tree.leaf").states.focused);
    ui.press("left");
    assert_eq!(ui.read(|tree, _| tree.toggles.len()), 2);
}

#[gpui_kit::test]
fn the_chevron_takes_the_ghost_washes_under_the_pointer(cx: &mut TestAppContext) {
    let mut ui = mount(cx);
    // The glyph's box is centred on a child row's chevron; a point of the
    // row past the title reads the row's own fill.
    let elsewhere = |ui: &mut Harness<Tree>| {
        let row = ui.find("tree.child").bounds;
        gpui_kit::point(px(row.x + row.width - 20.), px(row.y + row.height / 2.))
    };
    ui.frame();
    let at = elsewhere(&mut ui);
    let rest = ui.fill_at("tree.child.disclosure");
    assert!(same_color(rest, ui.fill_at(at), 0.004));

    ui.hover("tree.child.disclosure");
    ui.advance(Duration::from_millis(600));
    let chevron = ui.find("tree.child.disclosure");
    assert!(chevron.states.hovered);
    // The row under it is lit too: the chevron is part of it.
    assert!(ui.find("tree.child").states.hovered);
    let lit: Rgba = ui.fill_at("tree.child.disclosure");
    assert!(
        !same_color(lit, ui.fill_at(at), 0.004),
        "the chevron washes over the row's hover: {lit:?}"
    );

    ui.mouse_down("tree.child.disclosure", MouseButton::Left);
    assert!(ui.find("tree.child.disclosure").states.pressed);
    let pressed = ui.fill_at("tree.child.disclosure");
    assert!(
        !same_color(pressed, lit, 0.004),
        "the press is darker at once"
    );
    ui.mouse_up("tree.child.disclosure", MouseButton::Left);
    // The press folded the branch, and did not open the row.
    assert_eq!(
        ui.read(|tree, _| tree.toggles.clone()),
        [("tree.child", false)]
    );
    assert!(ui.read(|tree, _| tree.opened.is_empty()));
}
