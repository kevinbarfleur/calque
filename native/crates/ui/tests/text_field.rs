//! Text fields driven the way a person and the control surface drive them:
//! pointer presses, keys through the window's dispatch, text through the
//! focused element's input handler. Painted colours are read from the frame.

use gpui_kit::component::input::{InputState, TextareaState};
use gpui_kit::prelude::*;
use gpui_kit::{
    Context, Entity, Hsla, IntoElement, Render, Rgba, StyleRefinement, TestAppContext, Window, div,
    point, px,
};
use std::cell::RefCell;
use std::rc::Rc;
use std::time::Duration;
use ui::automation::Role;
use ui::motion::{Preference, set_preference};
use ui::testkit::{Harness, Options, Paint, same_color};
use ui::theme::over;
use ui::{ActiveTheme as _, Button, FieldSize, Refusal, Scheme, TextField};

const FIELD: &str = "probe.field";
const NOTES: &str = "probe.notes";

/// How the probe draws its field.
#[derive(Clone, Default)]
struct Config {
    search: bool,
    clearable: bool,
    labelled: bool,
    error: Option<&'static str>,
    disabled: bool,
    read_only: bool,
    busy: bool,
    size: FieldSize,
}

/// What the probe's fields reported.
#[derive(Default)]
struct Heard {
    submitted: Vec<String>,
    notes_submitted: Vec<String>,
    cancelled: usize,
}

/// A button, then a one-line field, then a field of several lines, on the
/// theme's surface.
struct Probe {
    input: Entity<InputState>,
    notes: Entity<TextareaState>,
    config: Config,
    refusal: Refusal,
    heard: Rc<RefCell<Heard>>,
}

impl Render for Probe {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let config = &self.config;
        let (submitted, cancelled, notes) =
            (self.heard.clone(), self.heard.clone(), self.heard.clone());
        let field = if config.search {
            TextField::search(FIELD, "Search chats", &self.input)
        } else {
            TextField::new(FIELD, "Title", &self.input)
        };
        let field = field
            .size(config.size)
            .placeholder("Untitled")
            .error(config.error)
            .disabled(config.disabled)
            .read_only(config.read_only)
            .busy(config.busy)
            .refusal(self.refusal)
            .command("probe.save")
            .on_submit(move |value, _, _| submitted.borrow_mut().submitted.push(value.to_string()))
            .on_cancel(move |_, _| cancelled.borrow_mut().cancelled += 1);
        let field = if config.clearable {
            field.clearable()
        } else {
            field
        };
        let field = if config.labelled {
            field.labelled()
        } else {
            field
        };
        div()
            .size_full()
            .p(px(40.))
            .bg(cx.theme().colors.surface)
            .flex()
            .flex_col()
            .gap(px(24.))
            .child(Button::new("probe.before", "Before"))
            .child(div().w(px(320.)).child(field))
            .child(div().w(px(320.)).child(
                TextField::multiline(NOTES, "Notes", &self.notes).on_submit(move |value, _, _| {
                    notes.borrow_mut().notes_submitted.push(value.to_string())
                }),
            ))
    }
}

fn probe_in(
    cx: &TestAppContext,
    options: Options,
    config: Config,
    value: &'static str,
) -> (Harness<Probe>, Rc<RefCell<Heard>>) {
    let heard = Rc::new(RefCell::new(Heard::default()));
    let ui = Harness::mount(cx, options, {
        let heard = heard.clone();
        move |window, cx| {
            let input = cx.new(|cx| InputState::new(window, cx).default_value(value));
            let notes = cx.new(|cx| TextareaState::new(window, cx).auto_grow(1, 6));
            cx.new(|_| Probe {
                input,
                notes,
                config,
                refusal: Refusal::default(),
                heard,
            })
        }
    });
    (ui, heard)
}

fn probe(cx: &TestAppContext, config: Config) -> (Harness<Probe>, Rc<RefCell<Heard>>) {
    probe_in(cx, Options::new(600., 400.), config, "")
}

fn value(ui: &mut Harness<Probe>) -> String {
    ui.read(|probe, cx| probe.input.read(cx).value().to_string())
}

fn notes(ui: &mut Harness<Probe>) -> String {
    ui.read(|probe, cx| probe.notes.read(cx).value().to_string())
}

/// What the field's box paints: its plate (transparent when it has none)
/// and its edge. GPUI paints a box's border in a quad of its own, after the
/// box's children, so the two are read from the quads with the box's bounds.
struct Box {
    plate: Hsla,
    edge: Hsla,
}

fn painted_box(ui: &mut Harness<Probe>, id: &str) -> Box {
    let bounds = ui.find(id).bounds;
    let quads: Vec<Paint> = ui
        .paint()
        .into_iter()
        .filter(|paint| paint.bounds == bounds)
        .collect();
    let plate = quads
        .iter()
        .filter_map(|paint| paint.fill)
        .find(|fill| fill.a > 0.)
        .unwrap_or_default();
    let edge = quads
        .iter()
        .find(|paint| paint.border_widths.iter().all(|width| *width > 0.))
        .unwrap_or_else(|| panic!("no edge at {bounds:?}"))
        .border_color;
    Box { plate, edge }
}

/// The focus ring's quad: a border drawn just outside the box.
fn ring_alpha(ui: &mut Harness<Probe>, id: &str) -> f32 {
    let bounds = ui.find(id).bounds;
    ui.paint()
        .into_iter()
        .filter(|paint| {
            paint.bounds.x < bounds.x
                && paint.bounds.y < bounds.y
                && paint.bounds.width > bounds.width
                && paint.bounds.width < bounds.width + 8.
        })
        .map(|paint| paint.border_color.a)
        .fold(0., f32::max)
}

#[gpui_kit::test]
fn the_node_names_the_field_and_carries_its_value(cx: &mut TestAppContext) {
    let (mut ui, _) = probe_in(cx, Options::new(600., 400.), Config::default(), "Draft");
    let tree = ui.frame();
    tree.assert_no_conflicts();
    let node = tree.expect(FIELD);
    assert_eq!(node.role, Role::TextField);
    assert_eq!(node.label.as_ref(), "Title");
    assert_eq!(node.value.as_deref(), Some("Draft"));
    assert_eq!(node.command.as_deref(), Some("probe.save"));
    assert_eq!(node.states, ui::automation::States::default());
    assert_eq!(node.bounds.height, 32.);
    assert_eq!(tree.expect(NOTES).value.as_deref(), Some(""));
}

#[gpui_kit::test]
fn typed_keys_reach_the_field_with_accents_and_emoji(cx: &mut TestAppContext) {
    let (mut ui, heard) = probe(cx, Config::default());
    ui.click(FIELD);
    assert!(ui.find(FIELD).states.focused);
    // One keystroke per character, through `Window::dispatch_keystroke`.
    ui.type_text("Café naïve 🚀 ok");
    assert_eq!(value(&mut ui), "Café naïve 🚀 ok");
    assert_eq!(ui.find(FIELD).value.as_deref(), Some("Café naïve 🚀 ok"));
    ui.press("backspace backspace backspace");
    assert_eq!(value(&mut ui), "Café naïve 🚀");
    // Undo is the toolkit's.
    ui.press("ctrl-z");
    assert_eq!(value(&mut ui), "Café naïve 🚀 ok");
    ui.press("enter");
    assert_eq!(heard.borrow().submitted, ["Café naïve 🚀 ok"]);
}

#[gpui_kit::test]
fn inserted_text_arrives_whole_and_one_line_drops_line_breaks(cx: &mut TestAppContext) {
    let (mut ui, _) = probe(cx, Config::default());
    // As the control surface's `ui.focus` and `ui.type` do.
    let handle = ui
        .update(|_, window, _| ui::automation::focus_handle(window, FIELD))
        .expect("the field takes the keyboard");
    ui.update(|_, window, cx| window.focus(&handle, cx));
    assert!(ui.insert_text("Ça va 👋\r\nsecond"));
    assert_eq!(value(&mut ui), "Ça va 👋second");
}

#[gpui_kit::test]
fn several_lines_take_line_breaks_and_submit_on_ctrl_enter(cx: &mut TestAppContext) {
    let (mut ui, heard) = probe(cx, Config::default());
    ui.click(NOTES);
    assert!(ui.insert_text("Première ligne 🚀\r\nsecond"));
    assert_eq!(notes(&mut ui), "Première ligne 🚀\nsecond");
    // A typed line break is the Enter key: a new line, not a submit.
    ui.type_text("\nthird");
    assert_eq!(notes(&mut ui), "Première ligne 🚀\nsecond\nthird");
    ui.press("shift-enter");
    assert_eq!(notes(&mut ui), "Première ligne 🚀\nsecond\nthird\n");
    assert!(heard.borrow().notes_submitted.is_empty());
    ui.press("ctrl-enter");
    assert_eq!(
        heard.borrow().notes_submitted,
        ["Première ligne 🚀\nsecond\nthird\n"]
    );
    // The field grows with its lines.
    assert!(ui.find(NOTES).bounds.height > 32.);
}

#[gpui_kit::test]
fn escape_cancels_and_never_empties_a_plain_field(cx: &mut TestAppContext) {
    let (mut ui, heard) = probe(cx, Config::default());
    ui.click(FIELD);
    ui.type_text("keep me");
    ui.press("escape");
    assert_eq!(heard.borrow().cancelled, 1);
    assert_eq!(value(&mut ui), "keep me");
}

#[gpui_kit::test]
fn escape_empties_a_search_before_it_cancels(cx: &mut TestAppContext) {
    let config = Config {
        search: true,
        ..Config::default()
    };
    let (mut ui, heard) = probe(cx, config);
    ui.click(FIELD);
    ui.type_text("design");
    ui.press("escape");
    assert_eq!(value(&mut ui), "");
    assert_eq!(heard.borrow().cancelled, 0);
    assert!(
        ui.find(FIELD).states.focused,
        "the keyboard stays in the search"
    );
    ui.press("escape");
    assert_eq!(heard.borrow().cancelled, 1);
}

#[gpui_kit::test]
fn the_clear_button_shows_with_text_and_empties_the_field(cx: &mut TestAppContext) {
    let config = Config {
        clearable: true,
        size: FieldSize::Compact,
        ..Config::default()
    };
    let (mut ui, _) = probe(cx, config);
    let clear = "probe.field.clear";
    assert!(!ui.frame().contains(clear), "nothing to clear yet");
    ui.click(FIELD);
    ui.type_text("abc");
    let button = ui.find(clear);
    assert_eq!(button.role, Role::IconButton);
    assert_eq!(button.label.as_ref(), "Clear Title");
    assert_eq!((button.bounds.width, button.bounds.height), (20., 20.));
    // In the compact box's corner square: 4 px from its end, top and bottom.
    let field = ui.find(FIELD).bounds;
    assert_eq!(field.height, 28.);
    assert_eq!(
        field.x + field.width - (button.bounds.x + button.bounds.width),
        4.
    );
    assert_eq!(button.bounds.y - field.y, 4.);
    ui.click(clear);
    assert_eq!(value(&mut ui), "");
    assert!(
        ui.find(FIELD).states.focused,
        "the keyboard stays in the field"
    );
    assert!(!ui.frame().contains(clear));
}

#[gpui_kit::test]
fn a_click_and_tab_both_ring_the_field(cx: &mut TestAppContext) {
    let (mut ui, _) = probe(cx, Config::default());
    let full = ui.read(|_, cx| cx.theme().colors.focus_ring.a);
    let ringed = |ui: &mut Harness<Probe>| {
        let ring = ring_alpha(ui, FIELD);
        (ring - full).abs() < 0.01
    };
    assert_eq!(ring_alpha(&mut ui, FIELD), 0.);
    // A click focuses the field with its ring, unlike a button.
    ui.click(FIELD);
    let node = ui.find(FIELD);
    assert!(node.states.focused && node.states.focus_visible);
    // The ring fades in over 120 ms.
    let early = ring_alpha(&mut ui, FIELD);
    assert!(early < full, "{early} at once");
    ui.advance(Duration::from_millis(200));
    assert!(ringed(&mut ui));
    ui.type_text("x");
    assert!(ui.find(FIELD).states.focus_visible);

    // Leaving takes the ring away; Tab brings it back.
    ui.click("probe.before");
    let node = ui.find(FIELD);
    assert!(!node.states.focused && !node.states.focus_visible);
    ui.advance(Duration::from_millis(200));
    assert_eq!(ring_alpha(&mut ui, FIELD), 0.);
    ui.press("tab");
    let node = ui.find(FIELD);
    assert!(node.states.focused && node.states.focus_visible);
    ui.advance(Duration::from_millis(200));
    assert!(ringed(&mut ui));
}

#[gpui_kit::test]
fn a_button_beside_the_field_keeps_its_keyboard_only_ring(cx: &mut TestAppContext) {
    let (mut ui, _) = probe(cx, Config::default());
    ui.click("probe.before");
    let button = ui.find("probe.before");
    assert!(button.states.focused && !button.states.focus_visible);
}

#[gpui_kit::test]
fn hover_and_focus_strengthen_the_plate(cx: &mut TestAppContext) {
    let (mut ui, _) = probe(cx, Config::default());
    let (colors, ground) = ui.read(|_, cx| (cx.theme().colors, cx.theme().colors.surface));
    let painted = |ui: &mut Harness<Probe>| painted_box(ui, FIELD).plate;
    assert!((painted(&mut ui).a - colors.state.plate).abs() < 0.002);
    let resting = ui.fill_at(FIELD);
    assert!(same_color(
        resting,
        over(colors.wash(colors.state.plate), ground),
        0.01
    ));
    assert_eq!(painted_box(&mut ui, FIELD).edge, colors.hairline());

    ui.hover(FIELD);
    assert!(ui.find(FIELD).states.hovered);
    ui.advance(Duration::from_millis(300));
    assert!((painted(&mut ui).a - colors.state.plate_hover).abs() < 0.002);

    ui.hover(point(px(590.), px(390.)));
    ui.frame();
    ui.advance(Duration::from_millis(400));
    assert!((painted(&mut ui).a - colors.state.plate).abs() < 0.002);
    ui.click(FIELD);
    ui.hover(point(px(590.), px(390.)));
    ui.frame();
    ui.advance(Duration::from_millis(400));
    assert!(
        (painted(&mut ui).a - colors.state.plate_hover).abs() < 0.002,
        "a focused field keeps the stronger plate without the pointer"
    );
}

#[gpui_kit::test]
fn a_disabled_field_takes_neither_focus_nor_text(cx: &mut TestAppContext) {
    let config = Config {
        disabled: true,
        ..Config::default()
    };
    let (mut ui, _) = probe_in(cx, Options::new(600., 400.), config, "Locked");
    ui.click(FIELD);
    let node = ui.find(FIELD);
    assert!(node.states.disabled && !node.states.focused && !node.states.hovered);
    assert!(
        ui.update(|_, window, _| ui::automation::focus_handle(window, FIELD))
            .is_none(),
        "the control surface cannot give it the keyboard"
    );
    ui.type_text("x");
    assert_eq!(value(&mut ui), "Locked");
    let colors = ui.read(|_, cx| cx.theme().colors);
    let plate = painted_box(&mut ui, FIELD).plate;
    assert!((plate.a - colors.state.plate * ui::tokens::DISABLED_OPACITY).abs() < 0.002);
}

#[gpui_kit::test]
fn a_read_only_field_focuses_and_refuses_edits(cx: &mut TestAppContext) {
    let config = Config {
        read_only: true,
        clearable: true,
        ..Config::default()
    };
    let (mut ui, _) = probe_in(cx, Options::new(600., 400.), config, "main");
    ui.click(FIELD);
    let node = ui.find(FIELD);
    assert!(node.states.focused && node.states.read_only && !node.states.disabled);
    ui.insert_text("x");
    ui.press("backspace");
    assert_eq!(value(&mut ui), "main");
    assert!(
        !ui.frame().contains("probe.field.clear"),
        "nothing to clear"
    );
    // No plate, the hairline only.
    assert_eq!(painted_box(&mut ui, FIELD).plate.a, 0.);
}

#[gpui_kit::test]
fn an_invalid_field_says_why_and_paints_the_danger_edge(cx: &mut TestAppContext) {
    let config = Config {
        error: Some("A title is required."),
        labelled: true,
        ..Config::default()
    };
    let (mut ui, _) = probe(cx, config);
    let node = ui.find(FIELD);
    assert!(node.states.invalid);
    // The control surface reads the flag by its wire name.
    assert_eq!(
        serde_json::to_value(node.states).unwrap(),
        serde_json::json!({ "invalid": true })
    );
    assert_eq!(node.description.as_deref(), Some("A title is required."));
    ui.advance(Duration::from_millis(300));
    let danger = ui.read(|_, cx| cx.theme().colors.danger);
    let edge = painted_box(&mut ui, FIELD).edge;
    assert!(same_color(edge, danger, 0.01), "{edge:?}");
}

#[gpui_kit::test]
fn a_busy_field_shows_the_loader_after_its_delay(cx: &mut TestAppContext) {
    let config = Config {
        busy: true,
        clearable: true,
        ..Config::default()
    };
    let (mut ui, _) = probe_in(cx, Options::new(600., 400.), config, "design");
    let tree = ui.frame();
    assert!(tree.expect(FIELD).states.busy);
    assert!(
        !tree.contains("probe.field.clear"),
        "the loader takes the slot"
    );
    ui.wait_until("the loader", |tree| tree.contains("probe.field.loader"));
    // The text stays editable while busy.
    ui.click(FIELD);
    ui.type_text("s");
    assert_eq!(value(&mut ui), "designs");
}

fn refuse(ui: &mut Harness<Probe>) {
    ui.update(|probe, _, cx| {
        probe.refusal.raise();
        cx.notify();
    });
}

#[gpui_kit::test]
fn a_refusal_shakes_the_box_once(cx: &mut TestAppContext) {
    let (mut ui, _) = probe(cx, Config::default());
    let rest = ui.find(FIELD).bounds;
    refuse(&mut ui);
    ui.frame();
    // 45% of the 360 ms shake: the deepest swing to the left.
    ui.advance(Duration::from_millis(162));
    let swung = ui.find(FIELD).bounds;
    assert!(
        (swung.x - (rest.x - 6.)).abs() < 0.5,
        "{swung:?} from {rest:?}"
    );
    assert_eq!(swung.y, rest.y);
    ui.advance(Duration::from_millis(400));
    assert_eq!(ui.find(FIELD).bounds, rest);
}

#[gpui_kit::test]
fn under_reduced_motion_a_refusal_flashes_the_edge_in_place(cx: &mut TestAppContext) {
    let (mut ui, _) = probe(cx, Config::default());
    ui.update(|_, _, cx| set_preference(Preference::Reduce, cx));
    let rest = ui.find(FIELD).bounds;
    let (hairline, danger) = ui.read(|_, cx| {
        let colors = cx.theme().colors;
        (colors.hairline(), colors.danger)
    });
    refuse(&mut ui);
    ui.frame();
    ui.advance(Duration::from_millis(60));
    assert_eq!(ui.find(FIELD).bounds, rest, "it does not move");
    let edge = Rgba::from(painted_box(&mut ui, FIELD).edge);
    let toward = |color: Hsla| Rgba::from(color);
    assert!(
        (edge.r - toward(danger).r).abs() < (toward(hairline).r - toward(danger).r).abs(),
        "the edge moves toward the danger colour: {edge:?}"
    );
    ui.advance(Duration::from_millis(400));
    assert_eq!(painted_box(&mut ui, FIELD).edge, hairline);
}

#[gpui_kit::test]
fn both_schemes_paint_the_plate_over_their_ground(cx: &mut TestAppContext) {
    for scheme in [Scheme::Light, Scheme::Dark] {
        let options = Options::new(600., 400.).scheme(scheme);
        let (mut ui, _) = probe_in(cx, options, Config::default(), "");
        let colors = ui.read(|_, cx| cx.theme().colors);
        let painted = ui.fill_at(FIELD);
        let expected = over(colors.wash(colors.state.plate), colors.surface);
        assert!(
            same_color(painted, expected, 0.01),
            "{scheme:?}: {painted:?}"
        );
        assert_eq!(painted_box(&mut ui, FIELD).edge, colors.hairline());
    }
}

#[gpui_kit::test]
fn a_masked_field_shows_dots_in_the_tree(cx: &mut TestAppContext) {
    let (mut ui, _) = probe(cx, Config::default());
    ui.update(|probe, window, cx| {
        probe
            .input
            .update(cx, |state, cx| state.set_masked(true, window, cx))
    });
    ui.click(FIELD);
    ui.type_text("s3cret");
    assert_eq!(value(&mut ui), "s3cret");
    assert_eq!(
        ui.find(FIELD).value.as_deref(),
        Some("\u{2022}".repeat(6).as_str())
    );
}

/// A field inside a view that the window draws from its cache.
struct Cached {
    input: Entity<InputState>,
}

impl Render for Cached {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div()
            .p(px(40.))
            .w(px(360.))
            .child(TextField::new(FIELD, "Title", &self.input).clearable())
    }
}

struct Host {
    inner: Entity<Cached>,
}

impl Render for Host {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div().size_full().child(
            self.inner
                .clone()
                .cached(StyleRefinement::default().size_full()),
        )
    }
}

#[gpui_kit::test]
fn a_field_in_a_cached_view_redraws_when_its_text_changes(cx: &mut TestAppContext) {
    let mut ui = Harness::mount(cx, Options::new(600., 300.), |window, cx| {
        let input = cx.new(|cx| InputState::new(window, cx));
        let inner = cx.new(|_| Cached { input });
        cx.new(|_| Host { inner })
    });
    ui.click(FIELD);
    assert!(ui.insert_text("abc"));
    // Only what changed is drawn again: the field's view must have asked.
    let tree = ui.redraw();
    assert_eq!(tree.expect(FIELD).value.as_deref(), Some("abc"));
    assert!(tree.contains("probe.field.clear"));
}

#[gpui_kit::test]
fn a_labelled_field_draws_its_label_above_the_box(cx: &mut TestAppContext) {
    let config = Config {
        labelled: true,
        size: FieldSize::Compact,
        ..Config::default()
    };
    let (mut ui, _) = probe(cx, config);
    let field = ui.find(FIELD).bounds;
    let before = ui.find("probe.before").bounds;
    // The button, the 24 px gap, an 18 px label line (12/18), 4 px, then the box.
    assert_eq!(field.y - (before.y + before.height), 24. + 18. + 4.);
    // The label is a node of its own, right above the box.
    let label = ui.find("probe.field.label");
    assert_eq!(label.role, Role::Text);
    assert_eq!(label.label.as_ref(), "Title");
    assert_eq!(label.bounds.y + label.bounds.height + 4., field.y);
    // Pressing it gives the field the keyboard.
    ui.click("probe.field.label");
    assert!(ui.find(FIELD).states.focused);
}
