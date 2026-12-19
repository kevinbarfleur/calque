//! The files chip and its list (F-109, CHP-14) in a window: its glyph,
//! count and name, its pointer and keyboard states, the hover it reports
//! for the shared popover's hand-over (CHP-16), and the list's rows, at
//! most 30 of them.

use gpui_kit::prelude::*;
use gpui_kit::{
    AnyElement, Context, IntoElement, MouseButton, Render, TestAppContext, Window, div, px,
};
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use ui::automation::Role;
use ui::testkit::{Harness, Options};
use ui::{FileEntry, FilesChip, FilesList};

const CHIP: &str = "probe.files";
const LIST: &str = "probe.popover";

struct Scene {
    count: usize,
    clicks: Rc<Cell<usize>>,
    hovers: Rc<RefCell<Vec<bool>>>,
    chosen: Rc<RefCell<Vec<String>>>,
}

impl Render for Scene {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        let (clicks, hovers) = (self.clicks.clone(), self.hovers.clone());
        let chip: AnyElement = FilesChip::new(CHIP, self.count)
            .command("menu.files")
            .on_click(move |_, _, _| clicks.set(clicks.get() + 1))
            .on_hover(move |hovered, _, _| hovers.borrow_mut().push(hovered))
            .into_any_element();
        let rows = (0..self.count).map(|index| {
            let chosen = self.chosen.clone();
            let key = format!("edited.{}", index + 1);
            FileEntry::new(
                format!("{LIST}.{key}"),
                format!("file{index}.rs"),
                "Edited, +1",
            )
            .command("tool.detail")
            .on_click(move |_, _, _| chosen.borrow_mut().push(key.clone()))
        });
        div()
            .size_full()
            .p(px(20.))
            .flex()
            .flex_col()
            .gap(px(8.))
            .child(chip)
            .child(FilesList::new(LIST).files(rows.collect::<Vec<_>>()))
    }
}

fn scene(cx: &TestAppContext, count: usize) -> Harness<Scene> {
    let mut ui = Harness::mount(cx, Options::new(600., 2400.), move |_, cx| {
        cx.new(|_| Scene {
            count,
            clicks: Rc::default(),
            hovers: Rc::default(),
            chosen: Rc::default(),
        })
    });
    ui.settle();
    ui.frame();
    ui
}

#[gpui_kit::test]
fn the_chip_is_named_by_its_count_and_answers_the_pointer(cx: &mut TestAppContext) {
    let mut ui = scene(cx, 3);
    let chip = ui.find(CHIP);
    assert_eq!(chip.role, Role::Button);
    assert_eq!(chip.label.as_ref(), "3 files");
    assert_eq!(chip.value.as_deref(), Some("3"));
    assert_eq!(chip.description.as_deref(), Some("3 files"));
    assert_eq!(chip.command.as_deref(), Some("menu.files"));
    ui.hover(CHIP);
    assert!(ui.find(CHIP).states.hovered);
    ui.mouse_down(CHIP, MouseButton::Left);
    assert!(ui.find(CHIP).states.pressed);
    ui.mouse_up(CHIP, MouseButton::Left);
    let clicks = ui.read(|scene, _| scene.clicks.get());
    assert_eq!(clicks, 1);
    let hovers = ui.read(|scene, _| scene.hovers.borrow().clone());
    assert_eq!(
        hovers.first(),
        Some(&true),
        "the hand-over hears the pointer"
    );
}

#[gpui_kit::test]
fn the_keyboard_rings_the_chip_and_runs_it(cx: &mut TestAppContext) {
    let mut ui = scene(cx, 3);
    ui.press("tab");
    assert!(ui.find(CHIP).states.focus_visible);
    ui.press("enter");
    assert_eq!(ui.read(|scene, _| scene.clicks.get()), 1);
}

#[gpui_kit::test]
fn the_list_shows_thirty_rows_at_most_each_opening_its_file(cx: &mut TestAppContext) {
    let mut ui = scene(cx, 34);
    let tree = ui.frame();
    assert_eq!(
        tree.expect(CHIP).label.as_ref(),
        "34 files",
        "the count is whole"
    );
    assert!(tree.contains(&format!("{LIST}.edited.30")));
    assert!(!tree.contains(&format!("{LIST}.edited.31")));
    let row = tree.expect(&format!("{LIST}.edited.1"));
    assert_eq!(row.label.as_ref(), "file0.rs");
    assert_eq!(row.command.as_deref(), Some("tool.detail"));
    assert!(tree.contains(&format!("{LIST}.all")));
    ui.click(&*format!("{LIST}.edited.2"));
    let chosen = ui.read(|scene, _| scene.chosen.borrow().clone());
    assert_eq!(chosen, ["edited.2"]);
}
