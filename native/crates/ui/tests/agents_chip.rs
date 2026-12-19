//! The child agents chip and its list (F-089, CHP-13) in a window: its
//! glyph, count and name, its width from the measured count, every state
//! reached through the pointer and the keyboard, the hover it reports for
//! the shared popover's hand-over (CHP-16), and the list's rows.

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
use ui::{ActiveTheme as _, AgentEntry, AgentsChip, AgentsList, Colors, Scheme};

const CHIP: &str = "probe.agents";
const LIST: &str = "probe.popover";

const SETTLED: Duration = Duration::from_millis(400);

#[derive(Clone)]
struct State {
    count: usize,
    expanded: bool,
    disabled: Option<&'static str>,
    agents: Vec<(&'static str, &'static str, &'static str)>,
    clicks: Rc<Cell<usize>>,
    hovers: Rc<RefCell<Vec<bool>>>,
    chosen: Rc<RefCell<Vec<String>>>,
}

impl Default for State {
    fn default() -> Self {
        Self {
            count: 2,
            expanded: false,
            disabled: None,
            agents: vec![
                ("critic", "Review the rows", "Working"),
                ("scout", "Explore the list", "Waiting for approval"),
            ],
            clicks: Rc::default(),
            hovers: Rc::default(),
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
        let (clicks, hovers) = (state.clicks.clone(), state.hovers.clone());
        let chip: AnyElement = AgentsChip::new(CHIP, state.count)
            .expanded(state.expanded)
            .disabled(state.disabled)
            .command("menu.agents")
            .on_click(move |_, _, _| clicks.set(clicks.get() + 1))
            .on_hover(move |hovered, _, _| hovers.borrow_mut().push(hovered))
            .into_any_element();
        let rows = state.agents.iter().copied().map(|(key, title, detail)| {
            let chosen = state.chosen.clone();
            AgentEntry::new(format!("{LIST}.chat.{key}"), title, detail)
                .command("chat.open")
                .on_click(move |_, _, _| chosen.borrow_mut().push(key.to_string()))
        });
        let list = AgentsList::new(LIST).agents(rows.collect::<Vec<_>>());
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
        Options::new(600., 500.).scheme(Scheme::Dark),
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

#[gpui_kit::test]
fn the_chip_counts_the_live_sub_agents(cx: &mut TestAppContext) {
    let mut ui = scene(cx);
    let tree = ui.frame();
    tree.assert_no_conflicts();
    let node = tree.expect(CHIP);
    assert_eq!(node.role, Role::Button);
    assert_eq!(&*node.label, "2 agents");
    assert_eq!(node.value.as_deref(), Some("2"));
    assert_eq!(node.description.as_deref(), Some("2 agents"));
    assert_eq!(node.command.as_deref(), Some("menu.agents"));
    change(&mut ui, |state| state.count = 1);
    assert_eq!(&*ui.find(CHIP).label, "1 agent");
}

#[gpui_kit::test]
fn the_width_comes_from_the_measured_count(cx: &mut TestAppContext) {
    let mut ui = scene(cx);
    for count in [1, 7, 12, 128] {
        change(&mut ui, |state| state.count = count);
        let text = ui
            .update(|_, window, _| ui::chip::measure(&count.to_string(), window))
            .as_f32();
        let bounds = ui.find(CHIP).bounds;
        assert_eq!(
            bounds.width,
            ui::chip::width(Some(px(text))).as_f32(),
            "{count}"
        );
        assert_eq!(bounds.height, chip::HEIGHT.as_f32());
    }
}

#[gpui_kit::test]
fn hover_press_and_open_light_the_chip_and_hover_is_reported(cx: &mut TestAppContext) {
    let mut ui = scene(cx);
    let colors = colors(&mut ui);
    let ground = colors.surface;
    let bounds = ui.find(CHIP).bounds;
    let at = point(px(bounds.x + bounds.width - 6.), px(bounds.y + 4.));
    assert_eq!(ui.fill_at(at), Rgba::from(ground));
    ui.hover(CHIP);
    ui.advance(SETTLED);
    assert!(ui.find(CHIP).states.hovered);
    assert!(same_color(
        ui.fill_at(at),
        over(colors.wash(colors.state.hover), ground),
        0.01
    ));
    // The pointer's entry is heard, for the shared popover's hand-over.
    assert_eq!(
        ui.read(|scene, _| scene.state.hovers.borrow().clone()),
        [true]
    );
    ui.mouse_down(CHIP, MouseButton::Left);
    assert!(ui.find(CHIP).states.pressed);
    assert!(same_color(
        ui.fill_at(at),
        over(colors.wash(colors.state.pressed), ground),
        0.01
    ));
    ui.mouse_up(CHIP, MouseButton::Left);
    assert_eq!(clicks(&mut ui), 1);
    change(&mut ui, |state| state.expanded = true);
    ui.hover(point(px(580.), px(480.)));
    ui.advance(SETTLED);
    // And its leaving, last (a press may report the pointer again).
    let hovers = ui.read(|scene, _| scene.state.hovers.borrow().clone());
    assert_eq!(hovers.last(), Some(&false), "{hovers:?}");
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
    assert_eq!(clicks(&mut ui), 1);
    ui.click(CHIP);
    assert!(!ui.find(CHIP).states.focus_visible);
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
}

#[gpui_kit::test]
fn the_list_has_a_row_per_sub_agent(cx: &mut TestAppContext) {
    let mut ui = scene(cx);
    let tree = ui.frame();
    tree.assert_no_conflicts();
    let list = tree.expect("probe.popover.list");
    assert_eq!(list.role, Role::List);
    assert_eq!(list.bounds.width, chip::POPOVER_WIDTH.as_f32());
    assert_eq!(&*tree.expect("probe.popover.live").label, "Agents");
    let critic = tree.expect("probe.popover.chat.critic");
    let scout = tree.expect("probe.popover.chat.scout");
    assert!(critic.bounds.y < scout.bounds.y, "in the caller's order");
    assert_eq!(&*critic.label, "Review the rows");
    assert_eq!(critic.description.as_deref(), Some("Working"));
    assert_eq!(scout.description.as_deref(), Some("Waiting for approval"));
    assert_eq!(critic.command.as_deref(), Some("chat.open"));
    ui.hover("probe.popover.chat.scout");
    ui.advance(SETTLED);
    assert!(ui.find("probe.popover.chat.scout").states.hovered);
    ui.click("probe.popover.chat.scout");
    assert_eq!(
        ui.read(|scene, _| scene.state.chosen.borrow().clone()),
        ["scout"]
    );
    // No sub-agent: no section at all.
    change(&mut ui, |state| state.agents.clear());
    assert!(!ui.frame().contains("probe.popover.live"));
}
