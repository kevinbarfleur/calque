//! Component tests: the design-system controls in a headless window, read
//! through the automation tree, driven through window input events.

use gpui_kit::prelude::*;
use gpui_kit::{
    AnyElement, Context, Entity, IntoElement, MouseButton, Render, SharedString, StyleRefinement,
    TestAppContext, Visibility, Window, div, point, px,
};
use std::cell::Cell;
use std::rc::Rc;
use ui::automation::{Conflict, Node, Role, Tree};
use ui::testkit::{Harness, Options};
use ui::{Automation as _, Button, IconButton, IconName, ListRow, Segmented, Toggle};

/// A view that draws what its closure builds for the current variant.
struct Scene {
    build: Box<dyn Fn(usize) -> AnyElement>,
    variant: usize,
}

impl Render for Scene {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div()
            .size_full()
            .p(px(20.))
            .child((self.build)(self.variant))
    }
}

fn scene(cx: &TestAppContext, build: impl Fn(usize) -> AnyElement + 'static) -> Harness<Scene> {
    Harness::mount(cx, Options::new(800., 600.), |_, cx| {
        cx.new(|_| Scene {
            build: Box::new(build),
            variant: 0,
        })
    })
}

/// Shows another variant of the scene.
fn show(ui: &mut Harness<Scene>, variant: usize) {
    ui.update(|scene, _, cx| {
        scene.variant = variant;
        cx.notify();
    });
}

#[gpui_kit::test]
fn a_button_records_its_role_label_and_bounds(cx: &mut TestAppContext) {
    let mut ui = scene(cx, |_| Button::new("form.save", "Save").into_any_element());
    let tree = ui.frame();
    let save = tree.expect("form.save");
    assert_eq!(save.role, Role::Button);
    assert_eq!(save.label, "Save");
    assert_eq!(save.states, Default::default());
    assert!(save.bounds.width > 0. && save.bounds.height > 0.);
    // Window coordinates: the scene pads its content by 20 px.
    assert_eq!((save.bounds.x, save.bounds.y), (20., 20.));
    tree.assert_no_conflicts();
    assert_eq!(tree.unlabeled().count(), 0);
}

#[gpui_kit::test]
fn an_icon_button_is_named_by_its_tooltip(cx: &mut TestAppContext) {
    let mut ui = scene(cx, |_| {
        div()
            .flex()
            .child(
                IconButton::new("toolbar.split", IconName::Columns2, "Split view").selected(true),
            )
            .child(IconButton::new("toolbar.close", IconName::X, "Close pane").disabled(true))
            .into_any_element()
    });
    let tree = ui.frame();
    let split = tree.expect("toolbar.split");
    assert_eq!(split.role, Role::IconButton);
    assert_eq!(split.label, "Split view");
    assert!(split.states.selected);
    let close = tree.expect("toolbar.close");
    assert!(close.states.disabled);
    assert!(close.bounds.x > split.bounds.x);
}

#[gpui_kit::test]
fn a_row_records_its_value_caption_and_states(cx: &mut TestAppContext) {
    let mut ui = scene(cx, |_| {
        div()
            .w(px(300.))
            .flex()
            .flex_col()
            .child(
                ListRow::new("sidebar.row.s1", "Fix the build")
                    .trailing("5m")
                    .subtitle("Working")
                    .selected(true)
                    .busy(true),
            )
            .child(ListRow::new("sidebar.fold", "3 more").expanded(true))
            .child(ListRow::new("menu.item.fast", "Fast").role(Role::MenuItem))
            .into_any_element()
    });
    let tree = ui.frame();
    let row = tree.expect("sidebar.row.s1");
    assert_eq!(row.role, Role::Row);
    assert_eq!(row.value.as_deref(), Some("5m"));
    assert_eq!(row.description.as_deref(), Some("Working"));
    assert!(row.states.selected && row.states.busy);
    assert!(tree.expect("sidebar.fold").states.expanded);
    assert_eq!(tree.expect("menu.item.fast").role, Role::MenuItem);
    // Rows stack top to bottom, and the tree keeps that order.
    let order: Vec<&str> = tree.nodes.iter().map(|node| &*node.id).collect();
    assert_eq!(order, ["sidebar.row.s1", "sidebar.fold", "menu.item.fast"]);
}

#[gpui_kit::test]
fn a_segmented_control_records_itself_and_each_choice(cx: &mut TestAppContext) {
    let mut ui = scene(cx, |_| {
        Segmented::new(
            "pane.1.tabs",
            "Pane view",
            [
                ("chat", "Chat"),
                ("terminal", "Terminal"),
                ("changes", "Changes"),
            ],
        )
        .selected(1)
        .into_any_element()
    });
    let tree = ui.frame();
    let group = tree.expect("pane.1.tabs");
    assert_eq!(group.role, Role::SegmentedControl);
    assert_eq!(group.value.as_deref(), Some("Terminal"));
    let choices: Vec<(&str, bool)> = tree
        .children("pane.1.tabs")
        .map(|node| (&*node.id, node.states.selected))
        .collect();
    assert_eq!(
        choices,
        [
            ("pane.1.tabs.chat", false),
            ("pane.1.tabs.terminal", true),
            ("pane.1.tabs.changes", false),
        ]
    );
    assert!(
        tree.children("pane.1.tabs")
            .all(|node| node.role == Role::SegmentedOption)
    );
}

#[gpui_kit::test]
fn a_switch_records_its_label_and_whether_it_is_on(cx: &mut TestAppContext) {
    let mut ui = scene(cx, |_| {
        div()
            .flex()
            .child(Toggle::new("settings.sound", "Sound", true))
            .child(Toggle::new("settings.locked", "Locked", false).disabled(true))
            .into_any_element()
    });
    let tree = ui.frame();
    let sound = tree.expect("settings.sound");
    assert_eq!((sound.role, &*sound.label), (Role::Switch, "Sound"));
    assert!(sound.states.checked);
    let locked = tree.expect("settings.locked");
    assert!(!locked.states.checked && locked.states.disabled);
}

#[gpui_kit::test]
fn hover_and_press_follow_window_input(cx: &mut TestAppContext) {
    let mut ui = scene(cx, |_| {
        div()
            .flex()
            .gap(px(40.))
            .child(Button::new("form.save", "Save"))
            .child(ListRow::new("list.row", "Row").disabled(true))
            .into_any_element()
    });

    ui.hover("form.save");
    let save = ui.find("form.save");
    assert!(save.states.hovered && !save.states.pressed);

    ui.mouse_down("form.save", MouseButton::Left);
    assert!(ui.find("form.save").states.pressed);

    ui.mouse_up("form.save", MouseButton::Left);
    let save = ui.find("form.save");
    assert!(save.states.hovered && !save.states.pressed);

    ui.hover(point(px(780.), px(580.)));
    assert!(!ui.find("form.save").states.hovered);

    // A disabled control does not answer the pointer.
    ui.hover("list.row");
    let row = ui.find("list.row");
    assert!(!row.states.hovered);
    assert!(row.states.disabled);
}

#[gpui_kit::test]
fn keyboard_focus_is_visible_and_pointer_focus_is_not(cx: &mut TestAppContext) {
    let mut ui = scene(cx, |_| {
        div()
            .flex()
            .child(Button::new("form.cancel", "Cancel"))
            .child(Button::new("form.save", "Save"))
            .into_any_element()
    });
    assert!(!ui.find("form.cancel").states.focused);

    // Tab moves focus to the first control and shows the ring.
    ui.press("tab");
    let tree = ui.frame();
    let cancel = tree.expect("form.cancel");
    assert!(cancel.states.focused && cancel.states.focus_visible);
    assert!(!tree.expect("form.save").states.focused);

    // A click focuses the control without the ring.
    ui.click("form.save");
    let tree = ui.frame();
    let save = tree.expect("form.save");
    assert!(save.states.focused && !save.states.focus_visible);
    assert!(!tree.expect("form.cancel").states.focused);
}

#[gpui_kit::test]
fn a_custom_element_records_its_node_and_holds_its_children(cx: &mut TestAppContext) {
    let mut ui = scene(cx, |_| {
        div()
            .flex()
            .flex_col()
            .child(
                // An element without an id of its own takes the node's id.
                div()
                    .p(px(8.))
                    .child(Button::new("card.ok", "OK"))
                    .automation(Node::new("card", Role::Card, "Confirm").description("Sure?")),
            )
            .child(
                // An element with an id keeps it; the node is recorded on it.
                div()
                    .id("divider")
                    .h(px(4.))
                    .w_full()
                    .on_click(|_, _, _| {})
                    .automation(Node::new("panes.divider", Role::Splitter, "Resize panes")),
            )
            .into_any_element()
    });
    let tree = ui.frame();
    let card = tree.expect("card");
    assert_eq!(card.role, Role::Card);
    assert_eq!(card.description.as_deref(), Some("Sure?"));
    assert_eq!(tree.expect("card.ok").parent.as_deref(), Some("card"));
    assert_eq!(tree.expect("card.ok").depth, 1);
    let divider = tree.expect("panes.divider");
    assert_eq!(divider.role, Role::Splitter);
    assert!(divider.bounds.y > card.bounds.y);
    tree.assert_no_conflicts();
}

#[gpui_kit::test]
fn the_tree_follows_the_last_painted_frame(cx: &mut TestAppContext) {
    let mut ui = scene(cx, |variant| {
        let second = if variant == 0 { "list.b" } else { "list.c" };
        div()
            .flex()
            .flex_col()
            .child(ListRow::new("list.a", "A"))
            .child(ListRow::new(second, "Second"))
            .into_any_element()
    });
    let tree = ui.frame();
    assert!(tree.contains("list.a") && tree.contains("list.b"));

    show(&mut ui, 1);
    let tree = ui.frame();
    assert!(tree.contains("list.a") && tree.contains("list.c"));
    assert!(!tree.contains("list.b"), "a removed row left a stale node");
    assert_eq!(tree.nodes.len(), 2);

    // Frames that change nothing keep the same tree.
    assert_eq!(ui.frame(), tree);
    assert_eq!(ui.frame(), tree);
}

#[gpui_kit::test]
fn an_element_that_is_not_painted_has_no_node(cx: &mut TestAppContext) {
    let mut ui = scene(cx, |_| {
        let mut hidden = div().child(Button::new("hidden.button", "Hidden"));
        hidden.style().visibility = Some(Visibility::Hidden);
        div()
            .flex()
            .flex_col()
            .child(hidden)
            .child(
                // A clip that leaves no room: the button paints but cannot be seen.
                div()
                    .h(px(0.))
                    .overflow_hidden()
                    .child(Button::new("clipped.button", "Clipped")),
            )
            .child(Button::new("shown.button", "Shown"))
            .into_any_element()
    });
    let tree = ui.frame();
    assert!(!tree.contains("hidden.button"));
    assert!(tree.expect("clipped.button").states.clipped);
    assert!(!tree.expect("shown.button").states.clipped);
}

/// A child view drawn through the cache, counting its renders.
struct Cached {
    renders: Rc<Cell<usize>>,
}

impl Render for Cached {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        self.renders.set(self.renders.get() + 1);
        div()
            .flex()
            .child(Button::new("cached.save", "Save"))
            .child(div().w(px(200.)).child(ListRow::new("cached.row", "Row")))
    }
}

struct Host {
    child: Entity<Cached>,
    ticks: usize,
}

impl Render for Host {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div()
            .size_full()
            .flex()
            .flex_col()
            .child(Button::new("host.ticks", format!("Ticks {}", self.ticks)))
            .child(
                self.child
                    .clone()
                    .cached(StyleRefinement::default().w_full().h(px(40.))),
            )
    }
}

#[gpui_kit::test]
fn a_cached_view_keeps_its_nodes_while_it_is_reused(cx: &mut TestAppContext) {
    let renders = Rc::new(Cell::new(0));
    let mut ui = Harness::mount(cx, Options::new(800., 600.), |_, cx| {
        let child = cx.new(|_| Cached {
            renders: renders.clone(),
        });
        cx.new(|_| Host { child, ticks: 0 })
    });
    let tree = ui.frame();
    assert!(tree.contains("cached.save") && tree.contains("cached.row"));
    let first = renders.get();

    // Only the host changes: the child is replayed from the cache.
    ui.update(|host, _, cx| {
        host.ticks += 1;
        cx.notify();
    });
    let tree = ui.redraw();
    assert_eq!(
        renders.get(),
        first,
        "the child view should have been reused"
    );
    assert_eq!(tree.expect("host.ticks").label, "Ticks 1");
    assert!(tree.contains("cached.save") && tree.contains("cached.row"));
    tree.assert_no_conflicts();

    let tree = ui.redraw();
    assert!(tree.contains("cached.save"));
}

#[gpui_kit::test]
fn two_controls_with_one_id_in_a_frame_are_reported(cx: &mut TestAppContext) {
    let mut ui = scene(cx, |variant| {
        let column = div().flex().flex_col();
        match variant {
            // Same id under the same parent: one element identity, drawn twice.
            0 => column
                .child(Button::new("form.save", "Save"))
                .child(Button::new("form.save", "Save again")),
            // Same id under different parents.
            1 => column
                .child(div().id("left").child(Button::new("form.save", "Save")))
                .child(div().id("right").child(Button::new("form.save", "Save"))),
            _ => column.child(Button::new("form.save", "Save")),
        }
        .into_any_element()
    });
    let tree = ui.frame();
    assert_eq!(
        tree.conflicts(),
        [
            Conflict::DuplicateId {
                id: "form.save".into(),
                count: 2
            },
            Conflict::SharedElement {
                ids: vec![SharedString::from("form.save"), "form.save".into()]
            },
        ]
    );
    let labels: Vec<&str> = tree.nodes.iter().map(|node| &*node.label).collect();
    assert_eq!(labels, ["Save", "Save again"]);

    show(&mut ui, 1);
    let tree = ui.frame();
    assert_eq!(
        tree.conflicts(),
        [Conflict::DuplicateId {
            id: "form.save".into(),
            count: 2
        }]
    );

    // Once the duplicate is gone, so is the report: claims end with their frame.
    show(&mut ui, 2);
    let tree = ui.frame();
    tree.assert_no_conflicts();
    assert_eq!(tree.nodes.len(), 1);
    ui.frame().assert_no_conflicts();
}

#[gpui_kit::test]
#[should_panic(expected = "breaks the automation tree rules")]
fn a_duplicate_fails_the_test_that_reads_the_frame(cx: &mut TestAppContext) {
    let mut ui = scene(cx, |_| {
        div()
            .child(ListRow::new("list.same", "One"))
            .child(ListRow::new("list.same", "Two"))
            .into_any_element()
    });
    ui.frame().assert_no_conflicts();
}

#[gpui_kit::test]
fn controls_record_the_command_they_run(cx: &mut TestAppContext) {
    let mut ui = scene(cx, |_| {
        div()
            .flex()
            .flex_col()
            .w(px(300.))
            .child(Button::new("form.save", "Save").command("form.save"))
            .child(
                IconButton::new("sidebar.new", IconName::SquarePen, "New chat")
                    .command("chat.new")
                    .shortcut(Some("Ctrl+N".into())),
            )
            .child(ListRow::new("sidebar.row.s1", "Fix the build").command("chat.open"))
            .child(
                Segmented::new("pane.1.tabs", "Pane view", [("chat", "Chat")]).command("pane.tab"),
            )
            .child(Toggle::new("settings.sound", "Sound", true).command("settings.sound"))
            .child(Button::new("form.cancel", "Cancel"))
            .into_any_element()
    });
    let tree = ui.frame();
    for (id, command) in [
        ("form.save", Some("form.save")),
        ("sidebar.new", Some("chat.new")),
        ("sidebar.row.s1", Some("chat.open")),
        ("pane.1.tabs.chat", Some("pane.tab")),
        ("settings.sound", Some("settings.sound")),
        ("form.cancel", None),
    ] {
        assert_eq!(tree.expect(id).command.as_deref(), command, "{id}");
    }
    // The shortcut joins the tooltip, not the accessible name.
    assert_eq!(tree.expect("sidebar.new").label, "New chat");
    let button = IconButton::new("sidebar.new", IconName::SquarePen, "New chat");
    assert_eq!(button.tooltip_text(), "New chat");
    let button = button.shortcut(Some("Ctrl+N".into()));
    assert_eq!(button.tooltip_text(), "New chat  Ctrl+N");
}

#[gpui_kit::test]
fn a_painted_frame_serializes_for_the_control_server(cx: &mut TestAppContext) {
    let mut ui = scene(cx, |_| {
        div()
            .w(px(300.))
            .child(ListRow::new("sidebar.row.s1", "Fix the build").selected(true))
            .automation(Node::new("sidebar", Role::Region, "Chats"))
            .into_any_element()
    });
    let tree = ui.frame();
    let json = serde_json::to_value(&tree).unwrap();
    assert_eq!(json["nodes"][0]["id"], "sidebar");
    assert_eq!(json["nodes"][0]["role"], "region");
    let row = &json["nodes"][1];
    assert_eq!(row["parent"], "sidebar");
    assert_eq!(row["states"], serde_json::json!({"selected": true}));
    assert_eq!(row["bounds"]["x"], 20.0);
    let read: Tree = serde_json::from_value(json).unwrap();
    assert_eq!(read, tree);
}
