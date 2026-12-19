//! Buttons, pills and floating surfaces in a window (F-020): every state
//! reached through the pointer and the keyboard, read from the automation
//! tree and the painted frame.
//!
//! Colours are read where the toolkit's fills compose over the surface
//! ([`Harness::fill_at`]); glyphs and text are drawn as paths and sprites the
//! harness cannot read, so a glyph's or a label's room is measured from the
//! control's width instead.

use gpui_kit::prelude::*;
use gpui_kit::{
    AnyElement, Context, Hsla, IntoElement, MouseButton, Render, Rgba, TestAppContext, Window, div,
    point, px,
};
use std::cell::Cell;
use std::rc::Rc;
use std::time::Duration;
use ui::automation::Role;
use ui::button::{Button, ButtonVariant};
use ui::floating::{ActionBar, ComposerPlate, JUMP_SIZE, JumpToLatest};
use ui::icon::{IconButton, IconButtonVariant, IconName, Symbol};
use ui::metrics;
use ui::motion::{self, Preference, duration};
use ui::pill::{Pill, ValuePill};
use ui::testkit::{Harness, Options, Paint, same_color};
use ui::theme::{Status, over};
use ui::tokens::{ControlSize, dock, glyph, pill};
use ui::{ActiveTheme as _, Colors, Scheme};

fn ms(milliseconds: u64) -> Duration {
    Duration::from_millis(milliseconds)
}

fn close(a: f32, b: f32, tolerance: f32) -> bool {
    (a - b).abs() <= tolerance
}

/// What a test changes in its scene between frames.
#[derive(Clone, Default)]
struct State {
    busy: bool,
    on: bool,
    shown: bool,
    clicks: Rc<Cell<usize>>,
}

impl State {
    /// A click handler that counts.
    fn counter(&self) -> impl Fn(&gpui_kit::ClickEvent, &mut Window, &mut gpui_kit::App) + 'static {
        let clicks = self.clicks.clone();
        move |_, _, _| clicks.set(clicks.get() + 1)
    }
}

type Build = Box<dyn Fn(&State) -> AnyElement>;

/// A view that draws what its closure builds from the state, on the surface.
struct Scene {
    state: State,
    build: Build,
}

impl Render for Scene {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        div()
            .size_full()
            .p(px(20.))
            .flex()
            .items_start()
            .gap(px(12.))
            .bg(cx.theme().colors.surface)
            .child((self.build)(&self.state))
    }
}

fn scene_in(
    cx: &TestAppContext,
    scheme: Scheme,
    build: impl Fn(&State) -> AnyElement + 'static,
) -> Harness<Scene> {
    ui::testkit::init(cx, scheme);
    Harness::mount(cx, Options::new(800., 400.).scheme(scheme), |_, cx| {
        cx.new(|_| Scene {
            state: State::default(),
            build: Box::new(build),
        })
    })
}

fn scene(cx: &TestAppContext, build: impl Fn(&State) -> AnyElement + 'static) -> Harness<Scene> {
    scene_in(cx, Scheme::Dark, build)
}

fn colors(ui: &mut Harness<Scene>) -> Colors {
    ui.read(|_, cx| cx.theme().colors)
}

fn change(ui: &mut Harness<Scene>, edit: impl FnOnce(&mut State)) {
    ui.update(|scene, _, cx| {
        edit(&mut scene.state);
        cx.notify();
    });
}

/// Long enough for any hover fill to arrive or leave.
const SETTLED: Duration = Duration::from_millis(200);

#[track_caller]
fn assert_fill(ui: &mut Harness<Scene>, id: &str, expected: Hsla, what: &str) {
    let painted = ui.fill_at(id);
    assert!(
        same_color(painted, expected, 0.01),
        "{what}: painted {painted:?}, expected {:?}",
        Rgba::from(expected)
    );
}

// Buttons.

/// The colour each variant shows at rest, under the pointer and pressed.
fn button_fills(variant: ButtonVariant, colors: &Colors) -> [Hsla; 3] {
    let state = colors.state;
    let ground = colors.surface;
    let danger = colors.hue(Status::Danger).solid;
    let plate = |alpha: f32| over(colors.wash(alpha), ground);
    match variant {
        ButtonVariant::Primary => [
            colors.primary,
            ui::theme::mix(colors.primary, colors.primary_ink, state.solid_hover),
            ui::theme::mix(colors.primary, colors.primary_ink, state.solid_pressed),
        ],
        ButtonVariant::Destructive => [
            danger,
            ui::theme::mix(danger, colors.text, state.solid_hover),
            ui::theme::mix(danger, colors.text, state.solid_pressed),
        ],
        ButtonVariant::Secondary => [
            plate(state.plate),
            plate(state.plate_hover),
            plate(state.plate_pressed),
        ],
        ButtonVariant::Ghost => [ground, plate(state.hover), plate(state.pressed)],
    }
}

#[gpui_kit::test]
fn each_variant_answers_the_pointer_with_its_fills_in_both_schemes(cx: &mut TestAppContext) {
    for scheme in [Scheme::Dark, Scheme::Light] {
        for variant in ButtonVariant::ALL {
            let mut ui = scene_in(cx, scheme, move |_| {
                Button::new("action", "Delete everything")
                    .variant(variant)
                    .into_any_element()
            });
            let colors = colors(&mut ui);
            let [rest, hover, pressed] = button_fills(variant, &colors);
            let what = format!("{scheme:?} {variant:?}");
            assert_fill(&mut ui, "action", rest, &format!("{what} at rest"));
            ui.hover("action");
            ui.advance(SETTLED);
            assert!(ui.find("action").states.hovered);
            assert_fill(&mut ui, "action", hover, &format!("{what} hovered"));
            ui.mouse_down("action", MouseButton::Left);
            assert!(ui.find("action").states.pressed);
            assert_fill(&mut ui, "action", pressed, &format!("{what} pressed"));
            ui.mouse_up("action", MouseButton::Left);
            ui.hover(point(px(700.), px(350.)));
            ui.advance(SETTLED);
            assert_fill(&mut ui, "action", rest, &format!("{what} left"));
        }
    }
}

#[gpui_kit::test]
fn a_button_that_is_on_rests_on_its_stronger_fill(cx: &mut TestAppContext) {
    let mut ui = scene(cx, |_| {
        div()
            .flex()
            .gap(px(12.))
            .child(
                Button::new("ghost", "Bold")
                    .variant(ButtonVariant::Ghost)
                    .checked(true),
            )
            .child(Button::new("secondary", "Model").expanded(true))
            .child(
                Button::new("primary", "Chosen")
                    .variant(ButtonVariant::Primary)
                    .checked(true),
            )
            .into_any_element()
    });
    let colors = colors(&mut ui);
    let state = colors.state;
    ui.advance(SETTLED);
    let ground = colors.surface;
    assert_fill(
        &mut ui,
        "ghost",
        over(colors.wash(state.selected), ground),
        "ghost on",
    );
    assert_fill(
        &mut ui,
        "secondary",
        over(colors.wash(state.plate_pressed), ground),
        "secondary open",
    );
    assert_fill(&mut ui, "primary", colors.primary, "primary keeps its fill");
    let tree = ui.frame();
    assert!(tree.expect("ghost").states.checked);
    assert!(tree.expect("secondary").states.expanded);
}

#[gpui_kit::test]
fn a_disabled_button_fades_and_takes_no_input(cx: &mut TestAppContext) {
    let mut ui = scene(cx, |state| {
        Button::new("action", "Save")
            .variant(ButtonVariant::Primary)
            .disabled(true)
            .on_click(state.counter())
            .into_any_element()
    });
    let colors = colors(&mut ui);
    let faded = over(
        Hsla {
            a: ui::tokens::DISABLED_OPACITY,
            ..colors.primary
        },
        colors.surface,
    );
    assert_fill(&mut ui, "action", faded, "disabled primary");
    ui.click("action");
    let node = ui.find("action");
    assert!(node.states.disabled && !node.states.hovered);
    let clicks = ui.read(|scene, _| scene.state.clicks.get());
    assert_eq!(clicks, 0);
}

#[gpui_kit::test]
fn a_click_or_a_key_runs_the_action_until_it_is_busy(cx: &mut TestAppContext) {
    let mut ui = scene(cx, |state| {
        Button::new("action", "Refresh")
            .icon(IconName::RefreshCw)
            .busy(state.busy)
            .command("connection.refresh")
            .on_click(state.counter())
            .into_any_element()
    });
    let clicks = ui.read(|scene, _| scene.state.clicks.clone());
    ui.press("tab");
    let node = ui.find("action");
    assert!(node.states.focused && node.states.focus_visible);
    assert_eq!(node.command.as_deref(), Some("connection.refresh"));
    assert_eq!(node.role, Role::Button);
    ui.press("enter");
    ui.press("space");
    assert_eq!(clicks.get(), 2);
    ui.click("action");
    assert_eq!(clicks.get(), 3);

    change(&mut ui, |state| state.busy = true);
    let node = ui.find("action");
    assert!(node.states.busy && !node.states.disabled);
    // Still focused, still in the order, but nothing runs twice.
    assert!(node.states.focused);
    ui.press("enter");
    ui.click("action");
    assert_eq!(clicks.get(), 3);
    assert!(!ui.find("action").states.hovered, "a busy button rests");

    change(&mut ui, |state| state.busy = false);
    ui.click("action");
    assert_eq!(clicks.get(), 4);
    assert!(!ui.find("action").states.busy);
}

/// The loader's track: the one quad with a border inside `area`.
fn track_within(ui: &mut Harness<Scene>, id: &str) -> Option<Paint> {
    let area = ui.find(id).bounds;
    ui.paint_within(id).into_iter().find(|paint| {
        paint.border_widths.iter().any(|width| *width > 0.)
            && paint.bounds.width < area.width
            && paint.border_color.a > 0.
    })
}

#[gpui_kit::test]
fn a_busy_button_shows_its_loader_after_the_delay(cx: &mut TestAppContext) {
    let mut ui = scene(cx, |state| {
        div()
            .flex()
            .gap(px(12.))
            .child(
                Button::new("refresh", "Refresh")
                    .icon(IconName::RefreshCw)
                    .busy(state.busy),
            )
            .child(
                Button::new("save", "Save")
                    .variant(ButtonVariant::Primary)
                    .busy(state.busy),
            )
            .into_any_element()
    });
    let rest = ui.find("save").bounds;
    change(&mut ui, |state| state.busy = true);
    assert!(!ui.frame().contains("refresh.loader"));
    ui.advance(ms(199));
    assert!(
        !ui.frame().contains("refresh.loader"),
        "a quick action shows none"
    );
    ui.advance(ms(1));
    let tree = ui.frame();
    for id in ["refresh", "save"] {
        let loader = tree.expect(&format!("{id}.loader"));
        assert_eq!(loader.role, Role::Status);
        assert!(loader.states.busy);
    }
    // The loader takes the glyph's room at the button's glyph size.
    let loader = tree.expect("refresh.loader").bounds;
    assert!(close(
        loader.width,
        ControlSize::Medium.glyph().as_f32(),
        0.01
    ));
    // A button without a glyph keeps its width and centres its loader.
    let busy = tree.expect("save").bounds;
    assert_eq!((busy.width, busy.height), (rest.width, rest.height));
    let centre = tree.expect("save.loader").bounds.center();
    assert!(close(centre.x.as_f32(), busy.center().x.as_f32(), 0.5));
    assert!(close(centre.y.as_f32(), busy.center().y.as_f32(), 0.5));

    // It fades in over the loader's fade, in the primary's label colour on
    // the solid fill, where the theme's loader ink would match the fill.
    ui.advance(duration::LOADER_FADE);
    let colors = colors(&mut ui);
    let track = track_within(&mut ui, "save").expect("the loader paints its track");
    assert!(same_color(
        track.border_color,
        Hsla {
            a: 0.12,
            ..colors.primary_ink
        },
        0.01
    ));
    let track = track_within(&mut ui, "refresh").expect("the loader paints its track");
    assert!(same_color(
        track.border_color,
        Hsla {
            a: 0.12,
            ..colors.text
        },
        0.01
    ));

    change(&mut ui, |state| state.busy = false);
    let tree = ui.frame();
    assert!(!tree.contains("refresh.loader") && !tree.contains("save.loader"));
}

#[gpui_kit::test]
fn the_leading_glyph_takes_its_size_and_gap_at_every_size(cx: &mut TestAppContext) {
    let sizes = [
        ControlSize::Small,
        ControlSize::Medium,
        ControlSize::Large,
        ControlSize::XLarge,
    ];
    let mut ui = scene(cx, move |_| {
        div()
            .flex()
            .flex_col()
            .items_start()
            .gap(px(8.))
            .children(sizes.iter().enumerate().map(|(index, size)| {
                div()
                    .flex()
                    .gap(px(8.))
                    .child(Button::new(format!("bare.{index}"), "Add account").size(*size))
                    .child(
                        Button::new(format!("glyph.{index}"), "Add account")
                            .icon(IconName::Plus)
                            .size(*size),
                    )
            }))
            .into_any_element()
    });
    let tree = ui.frame();
    for (index, size) in sizes.iter().enumerate() {
        let bare = tree.expect(&format!("bare.{index}")).bounds;
        let glyph = tree.expect(&format!("glyph.{index}")).bounds;
        assert_eq!(glyph.height, size.height().as_f32(), "{size:?}");
        let room = glyph.width - bare.width;
        assert!(
            close(room, (size.glyph() + size.gap()).as_f32(), 0.01),
            "{size:?}: {room}"
        );
    }
    // DSH-34: a 13 px glyph 4 px before the label in a 28 px button.
    let medium = tree.expect("glyph.1").bounds.width - tree.expect("bare.1").bounds.width;
    assert_eq!(medium, 17.);
}

#[gpui_kit::test]
fn the_focus_ring_shows_for_the_keyboard_only(cx: &mut TestAppContext) {
    let mut ui = scene(cx, |_| {
        div()
            .flex()
            .gap(px(12.))
            .child(Button::new("button", "Save"))
            .child(Pill::new("pill", "Model").chevron())
            .child(
                IconButton::new("round", IconName::Paperclip, "Attach files")
                    .variant(IconButtonVariant::Round),
            )
            .into_any_element()
    });
    let colors = colors(&mut ui);
    for id in ["button", "pill", "round"] {
        ui.press("tab");
        ui.advance(SETTLED);
        let node = ui.find(id);
        assert!(node.states.focused && node.states.focus_visible, "{id}");
        // The ring: a border of the focus colour two pixels outside the control.
        let ring = ui
            .paint()
            .into_iter()
            .find(|paint| {
                paint.border_color.a > 0. && same_color(paint.border_color, colors.focus_ring, 0.01)
            })
            .unwrap_or_else(|| panic!("{id}: no ring painted"));
        assert!(close(ring.bounds.x, node.bounds.x - 2., 0.01), "{id}");
        assert!(
            close(ring.bounds.width, node.bounds.width + 4., 0.01),
            "{id}"
        );
    }
    ui.click("pill");
    let node = ui.find("pill");
    assert!(node.states.focused && !node.states.focus_visible);
}

// Icon buttons.

#[gpui_kit::test]
fn icon_buttons_come_in_every_size_and_shape(cx: &mut TestAppContext) {
    let sizes = [
        ControlSize::Small,
        ControlSize::Medium,
        ControlSize::Large,
        ControlSize::XLarge,
    ];
    let mut ui = scene(cx, move |_| {
        div()
            .flex()
            .flex_col()
            .gap(px(8.))
            .children(
                IconButtonVariant::ALL
                    .iter()
                    .enumerate()
                    .map(|(row, variant)| {
                        div()
                            .flex()
                            .gap(px(8.))
                            .children(sizes.iter().enumerate().map(move |(column, size)| {
                                IconButton::new(
                                    format!("icon.{row}.{column}"),
                                    Symbol::Search,
                                    "Search",
                                )
                                .variant(*variant)
                                .size(*size)
                            }))
                    }),
            )
            .into_any_element()
    });
    let tree = ui.frame();
    for (row, variant) in IconButtonVariant::ALL.iter().enumerate() {
        for (column, size) in sizes.iter().enumerate() {
            let node = tree.expect(&format!("icon.{row}.{column}"));
            assert_eq!(node.role, Role::IconButton);
            assert_eq!(
                (node.bounds.width, node.bounds.height),
                (size.height().as_f32(), size.height().as_f32()),
                "{variant:?} {size:?}"
            );
        }
    }
    // The round ones are circles, the ghost a rounded square: read the
    // corners of the hovered plate.
    for (row, variant) in IconButtonVariant::ALL.iter().enumerate() {
        let id = format!("icon.{row}.1");
        ui.hover(id.as_str());
        ui.advance(SETTLED);
        let area = ui.find(&id).bounds;
        let corner = ui
            .paint_within(&id)
            .into_iter()
            .filter(|paint| paint.bounds == area && paint.fill.is_some_and(|fill| fill.a > 0.))
            .flat_map(|paint| paint.corner_radii)
            .fold(0f32, f32::max);
        if *variant == IconButtonVariant::Ghost {
            assert_eq!(corner, 6., "{variant:?}");
        } else {
            assert!(corner >= area.width / 2., "{variant:?}: {corner}");
        }
    }
}

#[gpui_kit::test]
fn the_round_tool_and_the_floating_button_answer_the_pointer(cx: &mut TestAppContext) {
    for scheme in [Scheme::Dark, Scheme::Light] {
        let mut ui = scene_in(cx, scheme, |_| {
            div()
                .flex()
                .gap(px(12.))
                .child(
                    IconButton::new("round", IconName::Paperclip, "Attach files")
                        .variant(IconButtonVariant::Round),
                )
                .child(
                    IconButton::new("on", IconName::Reply, "Reply")
                        .variant(IconButtonVariant::Round)
                        .selected(true),
                )
                .child(
                    IconButton::new("floating", Symbol::JumpToLatest, "Jump to latest")
                        .variant(IconButtonVariant::Floating),
                )
                .into_any_element()
        });
        let colors = colors(&mut ui);
        let state = colors.state;
        let ground = colors.surface;
        // CMP-08: a 28 px circle, transparent at rest.
        let round = ui.find("round").bounds;
        assert_eq!((round.width, round.height), (28., 28.));
        assert_fill(&mut ui, "round", ground, "round at rest");
        ui.hover("round");
        ui.advance(SETTLED);
        assert_fill(
            &mut ui,
            "round",
            over(colors.wash(state.hover), ground),
            "round hovered",
        );
        ui.mouse_down("round", MouseButton::Left);
        assert_fill(
            &mut ui,
            "round",
            over(colors.wash(state.pressed), ground),
            "round pressed",
        );
        ui.mouse_up("round", MouseButton::Left);
        // One that is on rests on the selected wash.
        assert_fill(
            &mut ui,
            "on",
            over(colors.wash(state.selected), ground),
            "round on",
        );
        assert!(ui.find("on").states.selected);
        // Floating: the overlay fill and a hairline edge, the washes over it.
        assert_fill(&mut ui, "floating", colors.overlay, "floating at rest");
        let area = ui.find("floating").bounds;
        let edge = ui
            .paint_within("floating")
            .into_iter()
            .find(|paint| paint.bounds == area && paint.border_widths[0] > 0.)
            .expect("the floating edge is painted");
        assert!(same_color(edge.border_color, colors.hairline(), 0.01));
        ui.hover("floating");
        ui.advance(SETTLED);
        let overlay = colors.overlay;
        assert_fill(
            &mut ui,
            "floating",
            over(colors.wash(state.hover), overlay),
            "floating hovered",
        );
    }
}

#[gpui_kit::test]
fn a_busy_icon_button_takes_no_click_and_shows_a_loader(cx: &mut TestAppContext) {
    let mut ui = scene(cx, |state| {
        IconButton::new("send", Symbol::Send, "Send")
            .variant(IconButtonVariant::Solid)
            .busy(state.busy)
            .command("message.send")
            .on_click(state.counter())
            .into_any_element()
    });
    let clicks = ui.read(|scene, _| scene.state.clicks.clone());
    ui.click("send");
    assert_eq!(clicks.get(), 1);
    change(&mut ui, |state| state.busy = true);
    ui.click("send");
    assert_eq!(clicks.get(), 1);
    let node = ui.find("send");
    assert!(node.states.busy);
    assert_eq!(node.command.as_deref(), Some("message.send"));
    ui.advance(ms(200) + duration::LOADER_FADE);
    let colors = colors(&mut ui);
    let loader = ui.find("send.loader");
    assert_eq!(loader.bounds.width, glyph::LG.as_f32());
    let track = track_within(&mut ui, "send").expect("the loader paints its track");
    assert!(same_color(
        track.border_color,
        Hsla {
            a: 0.12,
            ..colors.primary_ink
        },
        0.01
    ));
}

// Pills.

#[gpui_kit::test]
fn a_pill_has_the_reference_geometry(cx: &mut TestAppContext) {
    let mut ui = scene(cx, |_| {
        div()
            .flex()
            .flex_col()
            .items_start()
            .gap(px(8.))
            .child(Pill::new("bare", "Model"))
            .child(Pill::new("glyph", "Model").icon(IconName::Sparkles))
            .child(Pill::new("chevron", "Model").chevron())
            .child(Pill::new("count", "Model").count(3))
            .child(Pill::new("none", "Model").count(0))
            .child(
                div()
                    .w(px(96.))
                    .flex()
                    .child(Pill::new("narrow", "A model with a very long name").chevron()),
            )
            .into_any_element()
    });
    let tree = ui.frame();
    let bare = tree.expect("bare").bounds;
    assert_eq!(bare.height, pill::HEIGHT.as_f32());
    // The glyph is the composer's 16 px tool glyph, 6 px before the label.
    let glyph = tree.expect("glyph").bounds.width - bare.width;
    assert!(close(glyph, 16. + 6., 0.01), "{glyph}");
    // The chevron is a 12 px menu glyph, 6 px after it.
    let chevron = tree.expect("chevron").bounds.width - bare.width;
    assert!(close(chevron, 12. + 6., 0.01), "{chevron}");
    // A count adds its badge, at least as wide as it is tall.
    let count = tree.expect("count").bounds.width - bare.width;
    assert!(count >= 18. + 6., "{count}");
    assert_eq!(tree.expect("count").value.as_deref(), Some("3"));
    // Zero shows no badge, no value, and leaves no gap.
    assert_eq!(tree.expect("none").value, None);
    assert_eq!(tree.expect("none").bounds.width, bare.width);
    // A narrowed pill cuts its label short rather than overflowing.
    assert!(tree.expect("narrow").bounds.width <= 96.);
}

#[gpui_kit::test]
fn a_pill_answers_the_pointer_and_stays_lit_while_open(cx: &mut TestAppContext) {
    let mut ui = scene(cx, |state| {
        div()
            .flex()
            .gap(px(12.))
            .child(
                Pill::new("model", "Model")
                    .chevron()
                    .expanded(state.on)
                    .command("composer.model")
                    .on_click(state.counter()),
            )
            .child(Pill::new("selected", "Plan").selected(true))
            .child(
                Pill::new("off", "Files")
                    .disabled(true)
                    .on_click(state.counter()),
            )
            .child(ValuePill::new("elapsed", "Elapsed", "1m 20s"))
            .into_any_element()
    });
    let colors = colors(&mut ui);
    let state = colors.state;
    let ground = colors.surface;
    assert_fill(&mut ui, "model", ground, "at rest");
    ui.hover("model");
    ui.advance(SETTLED);
    assert_fill(
        &mut ui,
        "model",
        over(colors.wash(state.hover), ground),
        "hovered",
    );
    ui.mouse_down("model", MouseButton::Left);
    assert_fill(
        &mut ui,
        "model",
        over(colors.wash(state.pressed), ground),
        "pressed",
    );
    ui.mouse_up("model", MouseButton::Left);
    let clicks = ui.read(|scene, _| scene.state.clicks.clone());
    assert_eq!(clicks.get(), 1);
    change(&mut ui, |state| state.on = true);
    ui.hover(point(px(700.), px(350.)));
    ui.advance(SETTLED);
    let lit = over(colors.wash(state.selected), ground);
    assert_fill(&mut ui, "model", lit, "open");
    assert_fill(&mut ui, "selected", lit, "selected");
    let tree = ui.frame();
    let model = tree.expect("model");
    assert_eq!(model.role, Role::Button);
    assert!(model.states.expanded);
    assert_eq!(model.command.as_deref(), Some("composer.model"));
    assert!(tree.expect("selected").states.selected);
    // Disabled: no answer to the pointer, no click.
    ui.click("off");
    assert_eq!(clicks.get(), 1);
    assert!(!ui.find("off").states.hovered);
    // The value pill: a status that shows its value, and no plate ever.
    let value = ui.find("elapsed");
    assert_eq!(value.role, Role::Status);
    assert_eq!(value.value.as_deref(), Some("1m 20s"));
    assert_eq!(value.bounds.height, pill::HEIGHT.as_f32());
    ui.hover("elapsed");
    ui.advance(SETTLED);
    assert_fill(&mut ui, "elapsed", ground, "value pill under the pointer");
}

/// A pane's title as a pill (F-068, PAN-23): the title's line with two
/// hairlines, radius 6, its label in the text colour at rest with no plate,
/// the ghost washes under the pointer, the selected wash while its menu is
/// open, its label's own node, and a right press of its own.
#[gpui_kit::test]
fn a_title_pill_rests_as_a_title_and_answers_as_a_pill(cx: &mut TestAppContext) {
    use ui::automation::Node;
    let right = Rc::new(Cell::new(0));
    let pressed = right.clone();
    let mut ui = scene(cx, move |state| {
        let pressed = pressed.clone();
        div()
            .flex()
            .gap(px(12.))
            .child(
                Pill::new("title", "Fix the build")
                    .title(false)
                    .expanded(state.on)
                    .command("chat.picker")
                    .label_node(Node::new("title.words", Role::Text, "Fix the build"))
                    .on_secondary_press(move |_, _, _| pressed.set(pressed.get() + 1))
                    .on_click(state.counter()),
            )
            .child(Pill::new("quiet", "Update the site").title(true))
            .child(Pill::new("bare", "Fix the build"))
            .child(
                div()
                    .w(px(90.))
                    .flex()
                    .child(Pill::new("narrow", "A title much longer than its room").title(false)),
            )
            .into_any_element()
    });
    let tree = ui.frame();
    let title = tree.expect("title");
    assert_eq!(title.role, Role::Button);
    assert_eq!(title.command.as_deref(), Some("chat.picker"));
    assert_eq!(title.bounds.height, ui::pill::title_height().as_f32());
    assert_eq!(ui::pill::title_height().as_f32(), 22.);
    // The label's own node, inside it, as wide as the words.
    let words = tree.expect("title.words");
    assert_eq!(words.role, Role::Text);
    assert!(title.bounds.contains(words.bounds.center()));
    assert!(
        close(
            title.bounds.width - words.bounds.width,
            ui::pill::title_chrome().as_f32(),
            0.5
        ),
        "{} around {}",
        title.bounds.width,
        words.bounds.width
    );
    assert!(close(
        words.bounds.x - title.bounds.x,
        ui::pill::title_inset().as_f32(),
        0.5
    ));
    // The title's words are set larger than a pill's label.
    assert!(words.bounds.width > tree.expect("bare").bounds.width - 8. * 2. - 0.5);
    // A narrowed title cuts its words short.
    assert!(tree.expect("narrow").bounds.width <= 90.);

    let colors = colors(&mut ui);
    let state = colors.state;
    let ground = colors.surface;
    assert_fill(&mut ui, "title", ground, "at rest, no plate");
    assert_fill(&mut ui, "quiet", ground, "quiet, at rest");
    ui.hover("title");
    ui.advance(SETTLED);
    assert!(ui.find("title").states.hovered);
    assert_fill(
        &mut ui,
        "title",
        over(colors.wash(state.hover), ground),
        "hovered",
    );
    ui.mouse_down("title", MouseButton::Left);
    assert!(ui.find("title").states.pressed);
    assert_fill(
        &mut ui,
        "title",
        over(colors.wash(state.pressed), ground),
        "pressed",
    );
    ui.mouse_up("title", MouseButton::Left);
    let clicks = ui.read(|scene, _| scene.state.clicks.clone());
    assert_eq!(clicks.get(), 1);
    change(&mut ui, |state| state.on = true);
    ui.hover(point(px(700.), px(350.)));
    ui.advance(SETTLED);
    assert_fill(
        &mut ui,
        "title",
        over(colors.wash(state.selected), ground),
        "open",
    );
    assert!(ui.find("title").states.expanded);
    // A right press runs its own handler, and no click.
    ui.right_click("title");
    assert_eq!(right.get(), 1);
    assert_eq!(clicks.get(), 1);
    // The keyboard reaches it and shows the ring.
    ui.press("tab");
    let focused = ui.frame();
    let ringed: Vec<&str> = ["title", "quiet", "bare", "narrow"]
        .into_iter()
        .filter(|id| focused.expect(id).states.focus_visible)
        .collect();
    assert_eq!(ringed.len(), 1);
}

// Floating surfaces.

#[gpui_kit::test]
fn the_jump_button_rises_in_and_leaves_on_demand(cx: &mut TestAppContext) {
    let mut ui = scene(cx, |state| {
        div()
            .pt(px(40.))
            .child(
                JumpToLatest::new("jump", state.shown)
                    .command("transcript.jump")
                    .on_click(state.counter()),
            )
            .into_any_element()
    });
    let colors = colors(&mut ui);
    assert!(!ui.frame().contains("jump"), "hidden at first");
    change(&mut ui, |state| state.shown = true);
    let arriving = ui.find("jump");
    assert_eq!(arriving.role, Role::IconButton);
    assert_eq!(arriving.label, "Jump to latest");
    assert_eq!(arriving.command.as_deref(), Some("transcript.jump"));
    assert_eq!(arriving.bounds.width, JUMP_SIZE.height().as_f32());
    ui.advance(duration::JUMP_IN);
    let settled = ui.find("jump").bounds;
    // It rose 12 px into place, and is now the floating fill.
    assert!(
        close(arriving.bounds.y - settled.y, 12., 0.5),
        "{arriving:?}"
    );
    assert_fill(&mut ui, "jump", colors.overlay, "settled");
    ui.click("jump");
    let clicks = ui.read(|scene, _| scene.state.clicks.clone());
    assert_eq!(clicks.get(), 1);

    change(&mut ui, |state| state.shown = false);
    // On its way out it is still drawn, but takes no click.
    assert!(ui.frame().contains("jump"));
    ui.click("jump");
    assert_eq!(clicks.get(), 1);
    ui.advance(duration::JUMP_OUT);
    assert!(!ui.frame().contains("jump"));
}

#[gpui_kit::test]
fn under_reduced_motion_the_jump_button_fades_in_place(cx: &mut TestAppContext) {
    let mut ui = scene(cx, |state| {
        div()
            .pt(px(40.))
            .child(JumpToLatest::new("jump", state.shown))
            .into_any_element()
    });
    ui.cx()
        .update(|cx| motion::set_preference(Preference::Reduce, cx));
    change(&mut ui, |state| state.shown = true);
    let arriving = ui.find("jump").bounds;
    ui.advance(duration::JUMP_IN);
    assert_eq!(ui.find("jump").bounds.y, arriving.y);
    ui.cx()
        .update(|cx| motion::set_preference(Preference::Allow, cx));
}

#[gpui_kit::test]
fn the_action_bar_keeps_the_reference_height_and_divides_its_groups(cx: &mut TestAppContext) {
    let mut ui = scene(cx, |_| {
        let tool = |id: &str, name: IconName, label: &'static str| {
            IconButton::new(id.to_string(), name, label)
                .variant(IconButtonVariant::Round)
                .size(ControlSize::XLarge)
        };
        ActionBar::new("bar", "Actions")
            .child(tool("bar.reply", IconName::Reply, "Reply"))
            .child(tool("bar.copy", IconName::Copy, "Copy"))
            .divider()
            .child(tool(
                "bar.open",
                IconName::ExternalLink,
                "Open in new window",
            ))
            .into_any_element()
    });
    let colors = colors(&mut ui);
    let tree = ui.frame();
    let bar = tree.expect("bar");
    assert_eq!(bar.role, Role::Region);
    assert_eq!(bar.label, "Actions");
    // FEE-24: 46 px high.
    assert_eq!(bar.bounds.height, 46.);
    let (reply, copy, open) = (
        tree.expect("bar.reply").bounds,
        tree.expect("bar.copy").bounds,
        tree.expect("bar.open").bounds,
    );
    // 4 px around the buttons, the hairline edge included.
    assert_eq!(reply.x - bar.bounds.x, 4.);
    assert_eq!(
        bar.bounds.y + bar.bounds.height - (reply.y + reply.height),
        4.
    );
    assert_eq!(copy.x - (reply.x + reply.width), dock::GAP.as_f32());
    // The divider and its margins sit between the groups.
    let between = open.x - (copy.x + copy.width);
    let divider = dock::GAP * 2. + dock::DIVIDER_MARGIN * 2. + px(1.);
    assert!(close(between, divider.as_f32(), 0.01), "{between}");
    let rule = ui
        .paint_within("bar")
        .into_iter()
        .find(|paint| paint.bounds.width == 1. && paint.bounds.height == 18.)
        .expect("the divider is painted");
    assert!(same_color(rule.fill.unwrap(), colors.hairline(), 0.01));
    // The capsule: the floating fill under a hairline edge, fully round.
    let capsule = ui
        .paint_within("bar")
        .into_iter()
        .find(|paint| paint.bounds == bar.bounds && paint.border_widths[0] > 0.)
        .expect("the capsule is painted");
    assert_fill(&mut ui, "bar", colors.overlay, "the capsule");
    assert!(same_color(capsule.border_color, colors.hairline(), 0.01));
    assert!(capsule.corner_radii[0] >= bar.bounds.height / 2.);
}

#[gpui_kit::test]
fn the_composer_plate_is_raised_and_marks_a_drop(cx: &mut TestAppContext) {
    for scheme in [Scheme::Dark, Scheme::Light] {
        let mut ui = scene_in(cx, scheme, |state| {
            ComposerPlate::new("composer", "Composer")
                .drop_target(state.on)
                .w(px(400.))
                .h(px(90.))
                .into_any_element()
        });
        let colors = colors(&mut ui);
        let edge = |ui: &mut Harness<Scene>| {
            let area = ui.find("composer").bounds;
            ui.paint_within("composer")
                .into_iter()
                .find(|paint| paint.bounds == area && paint.border_widths[0] > 0.)
                .expect("the plate is painted")
        };
        let plate = edge(&mut ui);
        assert_fill(&mut ui, "composer", colors.raised, "the plate");
        assert!(same_color(plate.border_color, colors.hairline(), 0.01));
        assert_eq!(plate.corner_radii, [24.; 4]);
        let node = ui.find("composer");
        assert_eq!((node.role, &*node.label), (Role::Region, "Composer"));
        change(&mut ui, |state| state.on = true);
        ui.advance(duration::DROP_RING);
        // The plate keeps its edge; a ring in the secondary text colour
        // stands 1.5 px outside it, 1.5 px wide (ICO-37, F-081).
        let marked = edge(&mut ui);
        assert!(same_color(marked.border_color, colors.hairline(), 0.01));
        let area = ui.find("composer").bounds;
        let offset = (metrics::COMPOSER_DROP_RING_GAP + metrics::COMPOSER_DROP_RING).as_f32();
        let ring = ui
            .paint()
            .into_iter()
            .find(|paint| {
                (paint.bounds.x - (area.x - offset)).abs() < 0.6
                    && (paint.bounds.width - (area.width + offset * 2.)).abs() < 0.6
            })
            .expect("the drop ring is painted");
        assert_eq!(
            ring.border_widths,
            [metrics::COMPOSER_DROP_RING.as_f32(); 4]
        );
        assert!(same_color(ring.border_color, colors.text_secondary, 0.01));
    }
}

#[gpui_kit::test]
fn every_control_runs_its_command_from_the_tree(cx: &mut TestAppContext) {
    let mut ui = scene(cx, |_| {
        div()
            .flex()
            .gap(px(8.))
            .child(Button::new("a", "A").command("cmd.a"))
            .child(IconButton::new("b", Symbol::Search, "B").command("cmd.b"))
            .child(Pill::new("c", "C").command("cmd.c"))
            .child(JumpToLatest::new("d", true).command("cmd.d"))
            .into_any_element()
    });
    let tree = ui.frame();
    tree.assert_no_conflicts();
    assert_eq!(tree.unlabeled().count(), 0);
    for (id, command) in [
        ("a", "cmd.a"),
        ("b", "cmd.b"),
        ("c", "cmd.c"),
        ("d", "cmd.d"),
    ] {
        assert_eq!(tree.expect(id).command.as_deref(), Some(command));
    }
}

/// F-078 (CMP-16, CMP-18): a button's note is the tooltip's second line and
/// its description, and a right click asks for its menu while it answers
/// the pointer; resting (busy or disabled) it asks nothing.
#[gpui_kit::test]
fn an_icon_button_carries_a_note_and_asks_for_its_menu(cx: &mut TestAppContext) {
    let opened = Rc::new(Cell::new(0));
    let counted = opened.clone();
    let mut ui = scene(cx, move |state| {
        let counted = counted.clone();
        IconButton::new("send", Symbol::Send, "Queue message")
            .variant(IconButtonVariant::Solid)
            .shortcut(Some("Enter".into()))
            .note("Right-click to send now or to interrupt and send.")
            .busy(state.busy)
            .disabled(state.on)
            .on_click(state.counter())
            .on_secondary_click(move |_, _| counted.set(counted.get() + 1))
            .into_any_element()
    });
    let node = ui.find("send");
    assert_eq!(&*node.label, "Queue message");
    assert_eq!(
        node.description.as_deref(),
        Some("Right-click to send now or to interrupt and send.")
    );
    let tooltip = IconButton::new("send", Symbol::Send, "Queue message")
        .shortcut(Some("Enter".into()))
        .note("Right-click to send now or to interrupt and send.")
        .tooltip_text();
    assert_eq!(
        &*tooltip,
        "Queue message  Enter\nRight-click to send now or to interrupt and send."
    );
    ui.right_click("send");
    assert_eq!(opened.get(), 1, "a right click asks for the menu");
    let clicks = ui.read(|scene, _| scene.state.clicks.get());
    assert_eq!(clicks, 0, "a right click is not a click");
    for rest in [
        |state: &mut State| state.busy = true,
        |state: &mut State| state.on = true,
    ] {
        change(&mut ui, |state| *state = State::default());
        change(&mut ui, rest);
        ui.frame();
        ui.right_click("send");
        assert_eq!(opened.get(), 1, "a resting button asks nothing");
    }
}
