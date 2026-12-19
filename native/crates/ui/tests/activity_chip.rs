//! The activity chip and its list (F-086, CHP-15) in a window: its glyph,
//! count and name, its width from the measured count, every state reached
//! through the pointer and the keyboard, and the list's sections, rows and
//! Withdraw, read from the automation tree and the painted frame.

use gpui_kit::prelude::*;
use gpui_kit::{
    AnyElement, Context, IntoElement, MouseButton, Render, Rgba, TestAppContext, Window, div,
    point, px,
};
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::time::Duration;
use ui::automation::Role;
use ui::testkit::{Harness, Options, same_color};
use ui::theme::over;
use ui::tokens::chip;
use ui::{ActiveTheme as _, ActivityChip, ActivityList, Colors, QueuedEntry, RunningEntry, Scheme};

const CHIP: &str = "probe.activity";
const LIST: &str = "probe.list";

/// Long enough for any hover fill or colour change to arrive.
const SETTLED: Duration = Duration::from_millis(400);

#[derive(Clone)]
struct State {
    running: usize,
    queued: usize,
    expanded: bool,
    disabled: Option<&'static str>,
    /// Each waiting message: its key and why Withdraw waits.
    waiting: Vec<(&'static str, Option<&'static str>)>,
    calls: Vec<&'static str>,
    clicks: Rc<Cell<usize>>,
    chosen: Rc<RefCell<Vec<String>>>,
}

impl Default for State {
    fn default() -> Self {
        Self {
            running: 1,
            queued: 2,
            expanded: false,
            disabled: None,
            waiting: vec![
                ("q1", None),
                ("q2", Some("The message is being withdrawn.")),
            ],
            calls: vec!["c1"],
            clicks: Rc::default(),
            chosen: Rc::default(),
        }
    }
}

struct Scene {
    state: State,
}

impl Render for Scene {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let state = self.state.clone();
        let clicks = state.clicks.clone();
        let chip: AnyElement = ActivityChip::new(CHIP, state.running, state.queued)
            .expanded(state.expanded)
            .disabled(state.disabled)
            .command("menu.activity")
            .on_click(move |_, _, _| clicks.set(clicks.get() + 1))
            .into_any_element();
        let running = state.calls.iter().copied().map(|call| {
            let chosen = state.chosen.clone();
            RunningEntry::new(format!("{LIST}.running.{call}"), "cargo build", "bash")
                .command("tool.reveal")
                .on_click(move |_, _, _| chosen.borrow_mut().push(format!("reveal {call}")))
        });
        let queued = state.waiting.iter().copied().map(|(key, blocked)| {
            let chosen = state.chosen.clone();
            QueuedEntry::new(
                format!("{LIST}.queued.{key}"),
                format!("Message {key}"),
                "Queued: sent when the turn ends.",
            )
            .blocked(blocked)
            .command("queued.cancel")
            .on_withdraw(move |_, _, _| chosen.borrow_mut().push(format!("withdraw {key}")))
        });
        let list = ActivityList::new(LIST)
            .running(running.collect::<Vec<_>>())
            .queued(queued.collect::<Vec<_>>());
        div()
            .size_full()
            .p(px(20.))
            .flex()
            .flex_col()
            .gap(px(8.))
            .bg(cx.theme().colors.surface)
            .child(div().flex().child(chip))
            .child(list)
    }
}

fn scene(cx: &TestAppContext) -> Harness<Scene> {
    ui::testkit::init(cx, Scheme::Dark);
    let mut ui = Harness::mount(
        cx,
        Options::new(600., 700.).scheme(Scheme::Dark),
        |_, cx| {
            cx.new(|_| Scene {
                state: State::default(),
            })
        },
    );
    ui.frame();
    ui
}

fn change(ui: &mut Harness<Scene>, edit: impl FnOnce(&mut State)) {
    ui.update(|scene, _, cx| {
        edit(&mut scene.state);
        cx.notify();
    });
}

fn colors(ui: &mut Harness<Scene>) -> Colors {
    ui.read(|_, cx| cx.theme().colors)
}

fn clicks(ui: &mut Harness<Scene>) -> usize {
    ui.read(|scene, _| scene.state.clicks.get())
}

fn chosen(ui: &mut Harness<Scene>) -> Vec<String> {
    ui.read(|scene, _| scene.state.chosen.borrow().clone())
}

fn measured(ui: &mut Harness<Scene>, label: &str) -> f32 {
    ui.update(|_, window, _| ui::chip::measure(label, window))
        .as_f32()
}

#[gpui_kit::test]
fn the_chip_counts_what_runs_and_waits_under_its_glyph(cx: &mut TestAppContext) {
    let mut ui = scene(cx);
    let tree = ui.frame();
    tree.assert_no_conflicts();
    let node = tree.expect(CHIP);
    assert_eq!(node.role, Role::Button);
    assert_eq!(&*node.label, "1 running, 2 queued");
    assert_eq!(node.description.as_deref(), Some("1 running, 2 queued"));
    // The terminal while a call runs.
    assert_eq!(node.value.as_deref(), Some("running"));
    assert_eq!(node.command.as_deref(), Some("menu.activity"));
    assert!(!node.states.disabled && !node.states.expanded);
    // Waits alone: the hourglass.
    change(&mut ui, |state| state.running = 0);
    let node = ui.find(CHIP);
    assert_eq!(&*node.label, "2 queued");
    assert_eq!(node.value.as_deref(), Some("waiting"));
    change(&mut ui, |state| {
        state.running = 3;
        state.queued = 0;
    });
    let node = ui.find(CHIP);
    assert_eq!(&*node.label, "3 running");
    assert_eq!(node.value.as_deref(), Some("running"));
}

#[gpui_kit::test]
fn the_width_comes_from_the_measured_count(cx: &mut TestAppContext) {
    let mut ui = scene(cx);
    for (running, queued) in [(1, 0), (2, 1), (9, 3), (40, 60)] {
        change(&mut ui, |state| {
            state.running = running;
            state.queued = queued;
        });
        let label = (running + queued).to_string();
        let text = measured(&mut ui, &label);
        let bounds = ui.find(CHIP).bounds;
        assert_eq!(
            bounds.width,
            ui::chip::width(Some(px(text))).as_f32(),
            "{label}"
        );
        assert_eq!(bounds.height, chip::HEIGHT.as_f32());
    }
}

#[gpui_kit::test]
fn hover_press_and_open_light_the_chip(cx: &mut TestAppContext) {
    let mut ui = scene(cx);
    let colors = colors(&mut ui);
    let ground = colors.surface;
    let label = |ui: &mut Harness<Scene>| {
        let bounds = ui.find(CHIP).bounds;
        point(px(bounds.x + bounds.width - 6.), px(bounds.y + 4.))
    };
    let at = label(&mut ui);
    assert_eq!(ui.fill_at(at), Rgba::from(ground));
    ui.hover(CHIP);
    ui.advance(SETTLED);
    assert!(ui.find(CHIP).states.hovered);
    assert!(same_color(
        ui.fill_at(at),
        over(colors.wash(colors.state.hover), ground),
        0.01
    ));
    ui.mouse_down(CHIP, MouseButton::Left);
    assert!(ui.find(CHIP).states.pressed);
    assert!(same_color(
        ui.fill_at(at),
        over(colors.wash(colors.state.pressed), ground),
        0.01
    ));
    ui.mouse_up(CHIP, MouseButton::Left);
    assert_eq!(clicks(&mut ui), 1);
    // Its list open: the selected wash, away from the pointer.
    change(&mut ui, |state| state.expanded = true);
    ui.hover(point(px(580.), px(680.)));
    ui.advance(SETTLED);
    assert!(ui.find(CHIP).states.expanded);
    assert!(same_color(
        ui.fill_at(at),
        over(colors.wash(colors.state.selected), ground),
        0.01
    ));
}

#[gpui_kit::test]
fn the_keyboard_reaches_the_chip_with_a_ring(cx: &mut TestAppContext) {
    let mut ui = scene(cx);
    ui.press("tab");
    let node = ui.find(CHIP);
    assert!(node.states.focused && node.states.focus_visible);
    ui.press("enter");
    assert_eq!(clicks(&mut ui), 1, "Enter opens its list");
    ui.click(CHIP);
    assert!(
        !ui.find(CHIP).states.focus_visible,
        "a click leaves no ring"
    );
}

#[gpui_kit::test]
fn a_disabled_chip_takes_no_input_and_says_why(cx: &mut TestAppContext) {
    let mut ui = scene(cx);
    change(&mut ui, |state| {
        state.disabled = Some("The chat is reconnecting.")
    });
    let node = ui.find(CHIP);
    assert!(node.states.disabled);
    assert_eq!(
        node.description.as_deref(),
        Some("The chat is reconnecting.")
    );
    ui.click(CHIP);
    assert_eq!(clicks(&mut ui), 0);
    assert!(!ui.find(CHIP).states.hovered);
}

#[gpui_kit::test]
fn the_list_shows_each_section_only_with_rows(cx: &mut TestAppContext) {
    let mut ui = scene(cx);
    let tree = ui.frame();
    tree.assert_no_conflicts();
    let list = tree.expect("probe.list.list");
    assert_eq!(list.role, Role::List);
    assert_eq!(&*list.label, "Activity");
    assert_eq!(list.bounds.width, chip::POPOVER_WIDTH.as_f32());
    let running = tree.expect("probe.list.running");
    let queued = tree.expect("probe.list.queued");
    assert_eq!(&*running.label, "Running");
    assert_eq!(&*queued.label, "Queued");
    assert!(running.bounds.y < queued.bounds.y, "Running first");
    let row = tree.expect("probe.list.running.c1");
    assert_eq!(&*row.label, "cargo build");
    assert_eq!(row.description.as_deref(), Some("bash"));
    assert_eq!(row.command.as_deref(), Some("tool.reveal"));
    // Waits alone: no Running section, not even its title.
    change(&mut ui, |state| state.calls.clear());
    let tree = ui.frame();
    assert!(!tree.contains("probe.list.running"));
    assert!(tree.contains("probe.list.queued"));
    change(&mut ui, |state| {
        state.calls = vec!["c1", "c2"];
        state.waiting.clear();
    });
    let tree = ui.frame();
    assert!(!tree.contains("probe.list.queued"));
    assert!(tree.contains("probe.list.running.c2"));
}

#[gpui_kit::test]
fn a_running_row_answers_the_pointer(cx: &mut TestAppContext) {
    let mut ui = scene(cx);
    let row = "probe.list.running.c1";
    ui.hover(row);
    ui.advance(SETTLED);
    assert!(ui.find(row).states.hovered);
    ui.mouse_down(row, MouseButton::Left);
    assert!(ui.find(row).states.pressed);
    ui.mouse_up(row, MouseButton::Left);
    assert_eq!(chosen(&mut ui), ["reveal c1"]);
}

#[gpui_kit::test]
fn withdraw_acts_or_waits_with_its_reason(cx: &mut TestAppContext) {
    let mut ui = scene(cx);
    let tree = ui.frame();
    let label = tree.expect("probe.list.queued.q1.label");
    assert_eq!(&*label.label, "Message q1");
    assert_eq!(
        label.description.as_deref(),
        Some("Queued: sent when the turn ends.")
    );
    let withdraw = tree.expect("probe.list.queued.q1.withdraw");
    assert_eq!(&*withdraw.label, "Withdraw");
    assert_eq!(withdraw.command.as_deref(), Some("queued.cancel"));
    assert!(!withdraw.states.disabled);
    // The second waits: its reason takes the note's line.
    let blocked = tree.expect("probe.list.queued.q2.label");
    assert!(blocked.states.disabled);
    assert_eq!(
        blocked.description.as_deref(),
        Some("The message is being withdrawn.")
    );
    assert!(tree.expect("probe.list.queued.q2.withdraw").states.disabled);
    ui.click("probe.list.queued.q2.withdraw");
    assert!(chosen(&mut ui).is_empty());
    ui.hover("probe.list.queued.q1.withdraw");
    ui.advance(SETTLED);
    assert!(ui.find("probe.list.queued.q1.withdraw").states.hovered);
    ui.click("probe.list.queued.q1.withdraw");
    assert_eq!(chosen(&mut ui), ["withdraw q1"]);
}
