//! The composer's model chip in a window (F-080): its three fits, its
//! words, and every state reached through the pointer and the keyboard,
//! read from the automation tree and the painted frame.

use gpui_kit::prelude::*;
use gpui_kit::{
    AnyElement, Context, Hsla, IntoElement, MouseButton, Render, Rgba, TestAppContext, Window, div,
    point, px,
};
use std::cell::Cell;
use std::rc::Rc;
use std::time::Duration;
use ui::automation::Role;
use ui::model_chip::APPLYING;
use ui::testkit::{Harness, Options, same_color};
use ui::theme::over;
use ui::{ActiveTheme as _, Colors, ModelChip, ModelFit, Scheme};

const CHIP: &str = "probe.model";

/// Long enough for any hover fill to arrive or leave.
const SETTLED: Duration = Duration::from_millis(200);

/// What a test changes between frames.
#[derive(Clone)]
struct State {
    fit: ModelFit,
    variant: Option<&'static str>,
    expanded: bool,
    applying: bool,
    inert: Option<&'static str>,
    clicks: Rc<Cell<usize>>,
}

impl Default for State {
    fn default() -> Self {
        Self {
            fit: ModelFit::Full,
            variant: Some("high"),
            expanded: false,
            applying: false,
            inert: None,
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
        let chip: AnyElement = ModelChip::new(CHIP, "anthropic", "claude-fable-5", "Fable 5")
            .variant(state.variant)
            .efforts(["low", "medium", "high", "max"])
            .fit(state.fit)
            .expanded(state.expanded)
            .applying(state.applying)
            .inert(state.inert)
            .command("menu.model")
            .on_click(move |_, _, _| clicks.set(clicks.get() + 1))
            .into_any_element();
        div()
            .size_full()
            .p(px(20.))
            .flex()
            .items_start()
            .bg(cx.theme().colors.surface)
            .child(chip)
    }
}

fn scene(cx: &TestAppContext) -> Harness<Scene> {
    ui::testkit::init(cx, Scheme::Dark);
    Harness::mount(
        cx,
        Options::new(600., 300.).scheme(Scheme::Dark),
        |_, cx| {
            cx.new(|_| Scene {
                state: State::default(),
            })
        },
    )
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

#[track_caller]
fn assert_fill(ui: &mut Harness<Scene>, expected: Hsla, what: &str) {
    let painted = ui.fill_at(CHIP);
    assert!(
        same_color(painted, expected, 0.01),
        "{what}: painted {painted:?}, expected {:?}",
        Rgba::from(expected)
    );
}

#[gpui_kit::test]
fn the_chip_names_its_model_and_effort_in_words(cx: &mut TestAppContext) {
    let mut ui = scene(cx);
    let tree = ui.frame();
    tree.assert_no_conflicts();
    let chip = tree.expect(CHIP);
    assert_eq!(chip.role, Role::Button);
    assert_eq!(chip.label, "Model Fable 5, High effort");
    assert_eq!(chip.value.as_deref(), Some("anthropic/claude-fable-5"));
    assert_eq!(chip.command.as_deref(), Some("menu.model"));
    assert!(!chip.states.disabled && !chip.states.busy);
    // No effort chosen on a model that offers some: "Default", never the
    // server's spelling (D-045).
    change(&mut ui, |state| state.variant = None);
    assert_eq!(ui.find(CHIP).label, "Model Fable 5, Default effort");
}

#[gpui_kit::test]
fn the_effort_goes_first_then_the_name(cx: &mut TestAppContext) {
    let mut ui = scene(cx);
    let mut widths = Vec::new();
    for fit in ModelFit::ALL {
        change(&mut ui, |state| state.fit = fit);
        let chip = ui.find(CHIP);
        // Its words stay whatever it shows.
        assert_eq!(chip.label, "Model Fable 5, High effort", "{fit:?}");
        widths.push(chip.bounds.width);
    }
    assert!(
        widths[0] > widths[1] && widths[1] > widths[2],
        "full, name, mark: {widths:?}"
    );
    // The narrowest is its badge and chevron: 18 + 6 + 12 + 4 * 2.
    assert!((widths[2] - 44.).abs() < 0.5, "{widths:?}");
}

#[gpui_kit::test]
fn hover_and_press_light_the_chip_and_a_click_opens(cx: &mut TestAppContext) {
    let mut ui = scene(cx);
    let colors = colors(&mut ui);
    let ground = colors.surface;
    assert_fill(&mut ui, ground, "at rest");
    ui.hover(CHIP);
    ui.advance(SETTLED);
    assert_fill(
        &mut ui,
        over(colors.wash(colors.state.hover), ground),
        "hovered",
    );
    assert!(ui.find(CHIP).states.hovered);
    ui.mouse_down(CHIP, MouseButton::Left);
    assert_fill(
        &mut ui,
        over(colors.wash(colors.state.pressed), ground),
        "pressed",
    );
    assert!(ui.find(CHIP).states.pressed);
    ui.mouse_up(CHIP, MouseButton::Left);
    assert_eq!(clicks(&mut ui), 1);
    // Open: lit with the selected wash.
    change(&mut ui, |state| state.expanded = true);
    ui.hover(point(px(500.), px(250.)));
    ui.advance(SETTLED);
    assert_fill(
        &mut ui,
        over(colors.wash(colors.state.selected), ground),
        "open",
    );
    assert!(ui.find(CHIP).states.expanded);
}

#[gpui_kit::test]
fn the_keyboard_reaches_the_chip_with_a_ring(cx: &mut TestAppContext) {
    let mut ui = scene(cx);
    ui.press("tab");
    let chip = ui.find(CHIP);
    assert!(chip.states.focused && chip.states.focus_visible);
    ui.press("enter");
    assert_eq!(clicks(&mut ui), 1, "Enter opens it");
}

#[gpui_kit::test]
fn while_a_change_is_applied_the_chip_is_dimmed_and_inert(cx: &mut TestAppContext) {
    let mut ui = scene(cx);
    change(&mut ui, |state| state.applying = true);
    let chip = ui.find(CHIP);
    assert!(chip.states.busy && chip.states.disabled);
    assert_eq!(chip.description.as_deref(), Some(APPLYING));
    ui.click(CHIP);
    assert_eq!(clicks(&mut ui), 0);
    assert!(!ui.find(CHIP).states.hovered);
    // Painted at 0.55: the chip's badge plate is fainter than at rest.
    let plate = |ui: &mut Harness<Scene>| {
        let chip = ui.find(CHIP).bounds;
        ui.paint()
            .into_iter()
            .filter(|paint| {
                paint
                    .visible()
                    .is_some_and(|area| chip.contains(area.center()))
                    && paint.fill.is_some_and(|fill| fill.a > 0. && fill.a < 1.)
            })
            .filter_map(|paint| paint.fill.map(|fill| fill.a))
            .fold(0., f32::max)
    };
    let applying = plate(&mut ui);
    change(&mut ui, |state| state.applying = false);
    let rest = plate(&mut ui);
    assert!(
        (applying / rest - ui::tokens::model_chip::APPLYING).abs() < 0.02,
        "the plate at {applying} against {rest} at rest"
    );
    ui.click(CHIP);
    assert_eq!(clicks(&mut ui), 1, "it answers again once applied");
}

#[gpui_kit::test]
fn a_chip_with_no_choice_opens_nothing_and_says_why(cx: &mut TestAppContext) {
    let mut ui = scene(cx);
    change(&mut ui, |state| {
        state.inert = Some("Loading models\u{2026}")
    });
    let chip = ui.find(CHIP);
    assert!(chip.states.disabled && !chip.states.busy);
    assert_eq!(chip.description.as_deref(), Some("Loading models\u{2026}"));
    let inert_width = chip.bounds.width;
    ui.click(CHIP);
    assert_eq!(clicks(&mut ui), 0);
    // No chevron: narrower by the chevron and its gap.
    change(&mut ui, |state| state.inert = None);
    let width = ui.find(CHIP).bounds.width;
    assert!(
        (width - inert_width - 18.).abs() < 0.5,
        "{width} {inert_width}"
    );
}
