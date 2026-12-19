//! The agent status chip and the chip shape the composer's row shares
//! (F-082, CHP-02, CHP-03), in a window: widths from the measured label,
//! the geometry the model chip shares, working and idle, and every state
//! reached through the pointer and the keyboard, read from the automation
//! tree and the painted frame.

use gpui_kit::prelude::*;
use gpui_kit::{
    AnyElement, Context, Hsla, IntoElement, MouseButton, Render, Rgba, TestAppContext, Window, div,
    point, px,
};
use std::cell::Cell;
use std::rc::Rc;
use std::time::Duration;
use ui::automation::Role;
use ui::testkit::{Harness, Options, same_color};
use ui::theme::over;
use ui::tokens::{DISABLED_OPACITY, chip};
use ui::working_mark::{Activity, IDLE_STRENGTH};
use ui::{ActiveTheme as _, Colors, ModelChip, Scheme, StatusChip};

const CHIP: &str = "probe.status";
const MARK: &str = "probe.status.mark";
const MODEL: &str = "probe.model";

/// Long enough for any hover fill or colour change to arrive.
const SETTLED: Duration = Duration::from_millis(400);

#[derive(Clone)]
struct State {
    activity: Activity,
    elapsed: Option<&'static str>,
    expanded: bool,
    disabled: Option<&'static str>,
    clicks: Rc<Cell<usize>>,
}

impl Default for State {
    fn default() -> Self {
        Self {
            activity: Activity::Working,
            elapsed: Some("now"),
            expanded: false,
            disabled: None,
            clicks: Rc::default(),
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
        let status: AnyElement = StatusChip::new(CHIP, state.activity)
            .elapsed(state.elapsed)
            .expanded(state.expanded)
            .disabled(state.disabled)
            .command("menu.status")
            .on_click(move |_, _, _| clicks.set(clicks.get() + 1))
            .into_any_element();
        // The model chip beside it, as the row draws both.
        let model = ModelChip::new(MODEL, "anthropic", "claude-fable-5", "Fable 5")
            .on_click(|_, _, _| {})
            .into_any_element();
        div()
            .size_full()
            .p(px(20.))
            .flex()
            .items_center()
            .gap(px(8.))
            .bg(cx.theme().colors.surface)
            .child(status)
            .child(model)
    }
}

fn scene(cx: &TestAppContext) -> Harness<Scene> {
    ui::testkit::init(cx, Scheme::Dark);
    let mut ui = Harness::mount(
        cx,
        Options::new(600., 200.).scheme(Scheme::Dark),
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

/// The width a label takes in a chip, measured as the chip measures it.
fn measured(ui: &mut Harness<Scene>, label: &str) -> f32 {
    ui.update(|_, window, _| ui::chip::measure(label, window))
        .as_f32()
}

#[track_caller]
fn assert_fill(ui: &mut Harness<Scene>, target: &str, expected: Hsla, what: &str) {
    let painted = ui.fill_at(target);
    assert!(
        same_color(painted, expected, 0.01),
        "{what}: painted {painted:?}, expected {:?}",
        Rgba::from(expected)
    );
}

#[gpui_kit::test]
fn the_chip_says_what_the_agent_does_and_for_how_long(cx: &mut TestAppContext) {
    let mut ui = scene(cx);
    let tree = ui.frame();
    tree.assert_no_conflicts();
    let chip = tree.expect(CHIP);
    assert_eq!(chip.role, Role::Button);
    assert_eq!(&*chip.label, "Agent working");
    assert_eq!(chip.value.as_deref(), Some("working"));
    assert_eq!(chip.command.as_deref(), Some("menu.status"));
    assert!(chip.states.busy && !chip.states.disabled);
    // The time it shows is its description.
    assert_eq!(chip.description.as_deref(), Some("now"));
    // Its mark is the working mark, under it.
    let mark = tree.expect(MARK);
    assert_eq!(mark.value.as_deref(), Some("working"));
    assert!(chip.bounds.contains(mark.bounds.center()));
    change(&mut ui, |state| {
        state.activity = Activity::Idle;
        state.elapsed = Some("12m");
    });
    let chip = ui.find(CHIP);
    assert_eq!(&*chip.label, "Agent idle");
    assert_eq!(chip.value.as_deref(), Some("idle"));
    assert!(!chip.states.busy);
    assert_eq!(ui.find(MARK).value.as_deref(), Some("idle"));
}

#[gpui_kit::test]
fn the_width_comes_from_the_measured_label(cx: &mut TestAppContext) {
    let mut ui = scene(cx);
    for label in ["now", "3m", "12m", "2h", "3mo"] {
        change(&mut ui, |state| state.elapsed = Some(label));
        let text = measured(&mut ui, label);
        let expected = ui::chip::width(Some(px(text))).as_f32();
        let chip = ui.find(CHIP).bounds;
        assert_eq!(chip.width, expected, "`{label}` measured {text}");
        // Its sides, its mark's box, the label, its gap and its end.
        let frame = (chip::PADDING_X * 2. + chip::LEAD + chip::GAP + chip::END).as_f32();
        assert!(chip.width - (frame + text) < 1., "`{label}`");
    }
    // Tabular digits: any two minutes of two digits are as wide.
    assert_eq!(measured(&mut ui, "11m"), measured(&mut ui, "88m"));
    // The mark alone: a square as tall as the chip.
    change(&mut ui, |state| state.elapsed = None);
    let chip = ui.find(CHIP).bounds;
    assert_eq!(
        (chip.width, chip.height),
        (chip::HEIGHT.as_f32(), chip::HEIGHT.as_f32())
    );
    let mark = ui.find(MARK).bounds.center();
    assert!((mark.x.as_f32() - (chip.x + chip.width / 2.)).abs() < 0.5);
}

#[gpui_kit::test]
fn the_status_and_model_chips_share_one_shape(cx: &mut TestAppContext) {
    let mut ui = scene(cx);
    let tree = ui.frame();
    let status = tree.expect(CHIP).bounds;
    let model = tree.expect(MODEL).bounds;
    assert_eq!(status.height, chip::HEIGHT.as_f32());
    assert_eq!(model.height, chip::HEIGHT.as_f32());
    assert_eq!(status.y, model.y, "one line");
    // Both marks sit in a box of LEAD after a side of PADDING_X: the
    // working mark at its centre, the model's badge filling it.
    let mark = tree.expect(MARK).bounds.center();
    let lead_centre = (chip::PADDING_X + chip::LEAD / 2.).as_f32();
    assert!(
        (mark.x.as_f32() - status.x - lead_centre).abs() < 0.5,
        "{mark:?}"
    );
    assert!((mark.y.as_f32() - status.y - status.height / 2.).abs() < 0.5);
    // Same corners: a capsule for both, hover shows it.
    ui.hover(CHIP);
    ui.advance(SETTLED);
    let radius = |ui: &mut Harness<Scene>, bounds: ui::automation::Rect| {
        ui.paint()
            .into_iter()
            .filter(|paint| paint.bounds == bounds && paint.fill.is_some_and(|fill| fill.a > 0.))
            .map(|paint| paint.corner_radii[0])
            .fold(None, |most: Option<f32>, radius| {
                Some(most.map_or(radius, |most| most.max(radius)))
            })
    };
    let status_radius = radius(&mut ui, status).expect("the hovered status chip's wash");
    ui.hover(MODEL);
    ui.advance(SETTLED);
    let model_radius = radius(&mut ui, model).expect("the hovered model chip's wash");
    assert_eq!(status_radius, model_radius);
    // Round ends: the corner reaches half the height at least.
    assert!(
        status_radius >= chip::HEIGHT.as_f32() / 2.,
        "{status_radius}"
    );
}

#[gpui_kit::test]
fn working_is_full_ink_and_idle_is_quiet(cx: &mut TestAppContext) {
    let mut ui = scene(cx);
    let colors = colors(&mut ui);
    let ground = colors.surface;
    // A mark that starts working waits for the next beat at full strength.
    assert_fill(&mut ui, MARK, over(colors.text, ground), "working");
    change(&mut ui, |state| state.activity = Activity::Idle);
    ui.advance(SETTLED);
    assert_fill(
        &mut ui,
        MARK,
        over(colors.text.opacity(IDLE_STRENGTH), ground),
        "idle",
    );
}

#[gpui_kit::test]
fn hover_and_press_light_the_chip_and_a_click_opens(cx: &mut TestAppContext) {
    let mut ui = scene(cx);
    let colors = colors(&mut ui);
    let ground = colors.surface;
    // Away from its mark, on its label.
    let label = |ui: &mut Harness<Scene>| {
        let chip = ui.find(CHIP).bounds;
        point(px(chip.x + chip.width - 8.), px(chip.y + chip.height / 2.))
    };
    let at = label(&mut ui);
    assert_eq!(ui.fill_at(at), Rgba::from(ground));
    ui.hover(CHIP);
    ui.advance(SETTLED);
    assert!(ui.find(CHIP).states.hovered);
    let painted = ui.fill_at(at);
    assert!(same_color(
        painted,
        over(colors.wash(colors.state.hover), ground),
        0.01
    ));
    ui.mouse_down(CHIP, MouseButton::Left);
    assert!(ui.find(CHIP).states.pressed);
    let painted = ui.fill_at(at);
    assert!(same_color(
        painted,
        over(colors.wash(colors.state.pressed), ground),
        0.01
    ));
    ui.mouse_up(CHIP, MouseButton::Left);
    assert_eq!(clicks(&mut ui), 1);
    // Its menu open: lit with the selected wash, away from the pointer.
    change(&mut ui, |state| state.expanded = true);
    ui.hover(point(px(560.), px(180.)));
    ui.advance(SETTLED);
    assert!(ui.find(CHIP).states.expanded);
    let painted = ui.fill_at(at);
    assert!(same_color(
        painted,
        over(colors.wash(colors.state.selected), ground),
        0.01
    ));
}

#[gpui_kit::test]
fn the_keyboard_reaches_the_chip_with_a_ring(cx: &mut TestAppContext) {
    let mut ui = scene(cx);
    ui.press("tab");
    let chip = ui.find(CHIP);
    assert!(chip.states.focused && chip.states.focus_visible);
    ui.press("enter");
    assert_eq!(clicks(&mut ui), 1, "Enter opens it");
    // A click leaves no ring.
    ui.click(CHIP);
    assert!(!ui.find(CHIP).states.focus_visible);
}

#[gpui_kit::test]
fn a_disabled_chip_takes_no_input_and_says_why(cx: &mut TestAppContext) {
    let mut ui = scene(cx);
    change(&mut ui, |state| {
        state.disabled = Some("The chat is reconnecting.")
    });
    let chip = ui.find(CHIP);
    assert!(chip.states.disabled);
    assert_eq!(
        chip.description.as_deref(),
        Some("The chat is reconnecting.")
    );
    ui.click(CHIP);
    assert_eq!(clicks(&mut ui), 0);
    assert!(!ui.find(CHIP).states.hovered);
    // Faded: its mark at the disabled opacity of its full ink.
    let colors = colors(&mut ui);
    let painted = ui.fill_at(MARK);
    assert!(same_color(
        painted,
        over(colors.text.opacity(DISABLED_OPACITY), colors.surface),
        0.02
    ));
    change(&mut ui, |state| state.disabled = None);
    ui.click(CHIP);
    assert_eq!(clicks(&mut ui), 1, "it answers again");
}
