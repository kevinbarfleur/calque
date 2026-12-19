//! The disclosure in a window: the one mark, painted at its size and line
//! and turning on the clock, and the section, driven by the pointer and the
//! keyboard, read through the automation tree and the painted fills.

use gpui_kit::assets::AllAssets;
use gpui_kit::prelude::*;
use gpui_kit::{
    ClickEvent, Context, IntoElement, KeyDownEvent, MouseButton, Pixels, Point, Render, Rgba,
    SvgRenderer, TestAppContext, VisualTestContext, Window, div, point, px,
};
use std::f32::consts::{FRAC_PI_2, SQRT_2};
use std::sync::Arc;
use std::time::Duration;
use ui::automation::{Node, Role};
use ui::disclosure::{self, DEBUG_SELECTOR, Disclosure, DisclosureMark, MARK};
use ui::icon::{IconName, document};
use ui::motion::{self, Preference};
use ui::testkit::{Harness, Options, Paint, same_color};
use ui::tokens::{self, ControlSize, stroke};
use ui::{ActiveTheme as _, Automation as _, Button, Colors, ListRow, Scheme};

const SECTION: &str = "form.advanced";
const BODY: &str = "form.advanced.body";
/// The height of each row the test folds under the header.
const ROW: f32 = 28.;
/// An empty point of the window, where only the ground shows.
const GROUND: Point<Pixels> = point(px(390.), px(390.));

fn ms(milliseconds: u64) -> Duration {
    Duration::from_millis(milliseconds)
}

fn close(a: f32, b: f32, tolerance: f32) -> bool {
    (a - b).abs() <= tolerance
}

fn reduce_motion<V: 'static>(ui: &mut Harness<V>, reduce: bool) {
    // Under the test scheduler the system is never read: `Allow` restores motion.
    let preference = if reduce {
        Preference::Reduce
    } else {
        Preference::Allow
    };
    ui.cx().update(|cx| motion::set_preference(preference, cx));
    ui.settle();
}

/// Lets every fade, turn and reveal finish.
fn settle_motion<V: 'static>(ui: &mut Harness<V>) {
    ui.frame();
    ui.advance(ms(1000));
}

fn colors<V: 'static>(ui: &mut Harness<V>) -> Colors {
    ui.read(|_, cx| cx.theme().colors)
}

/// `top` over `below`, with straight alpha, as the frame composes them.
fn over(below: Rgba, top: Rgba) -> Rgba {
    let alpha = top.a + below.a * (1. - top.a);
    if alpha <= 0. {
        return Rgba::default();
    }
    let channel = |top_channel: f32, below_channel: f32| {
        (top_channel * top.a + below_channel * below.a * (1. - top.a)) / alpha
    };
    Rgba {
        r: channel(top.r, below.r),
        g: channel(top.g, below.g),
        b: channel(top.b, below.b),
        a: alpha,
    }
}

/// Asserts that the header's fill is the ink at `alpha` over the ground.
#[track_caller]
fn assert_wash<V: 'static>(ui: &mut Harness<V>, alpha: f32) {
    let colors = colors(ui);
    let below = ui.fill_at(GROUND);
    let expected = over(below, Rgba::from(colors.ink.opacity(alpha)));
    let painted = ui.fill_at(SECTION);
    assert!(
        same_color(painted, expected, 0.004),
        "painted {painted:?}, expected the ink at {alpha} over {below:?}"
    );
}

/// The box the last disclosure mark of the frame was painted in.
fn painted_mark<V: 'static>(ui: &mut Harness<V>) -> Option<gpui_kit::Bounds<Pixels>> {
    ui.frame();
    let window = ui.window();
    VisualTestContext::from_window(window, ui.cx()).debug_bounds(DEBUG_SELECTOR)
}

/// A form section that folds two rows under a disclosure, and a button
/// after it, with what the disclosure asked for and the keys that went past it.
#[derive(Default)]
struct Form {
    expanded: bool,
    disabled: bool,
    toggles: Vec<bool>,
    passed: Vec<String>,
}

impl Render for Form {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let this = cx.entity();
        let row = |id: &'static str, label: &'static str| {
            div()
                .w_full()
                .h(px(ROW))
                .automation(Node::new(id, Role::Text, label))
        };
        div()
            .w(px(320.))
            .p(px(16.))
            .flex()
            .flex_col()
            .on_key_down(cx.listener(|form, event: &KeyDownEvent, _, cx| {
                form.passed.push(event.keystroke.key.clone());
                cx.notify();
            }))
            .child(
                Disclosure::new(SECTION, "Advanced")
                    .summary("Automatic, 3 retries")
                    .expanded(self.expanded)
                    .disabled(self.disabled)
                    .command("form.advanced.toggle")
                    .on_toggle(move |open, _, cx| {
                        this.update(cx, |form, cx| {
                            form.toggles.push(open);
                            form.expanded = open;
                            cx.notify();
                        })
                    })
                    .child(row("form.advanced.retries", "Retries"))
                    .child(row("form.advanced.timeout", "Timeout")),
            )
            .child(
                Button::new("form.after", "After")
                    .on_click(cx.listener(|_, _: &ClickEvent, _, _| {})),
            )
    }
}

fn mount(cx: &TestAppContext) -> Harness<Form> {
    mount_in(cx, Scheme::Dark)
}

fn mount_in(cx: &TestAppContext, scheme: Scheme) -> Harness<Form> {
    let mut ui = Harness::mount(cx, Options::new(400., 400.).scheme(scheme), |_, cx| {
        cx.new(|_| Form::default())
    });
    reduce_motion(&mut ui, false);
    ui.frame();
    ui
}

fn set<V: 'static>(ui: &mut Harness<V>, change: impl FnOnce(&mut V)) {
    ui.update(|view, _, cx| {
        change(view);
        cx.notify();
    });
}

#[gpui_kit::test]
fn a_folded_header_names_itself_and_hides_its_body(cx: &mut TestAppContext) {
    let mut ui = mount(cx);
    let tree = ui.frame();
    tree.assert_no_conflicts();
    let header = tree.expect(SECTION);
    assert_eq!(header.role, Role::Button);
    assert_eq!(header.label.as_ref(), "Advanced");
    assert_eq!(header.description.as_deref(), Some("Automatic, 3 retries"));
    assert_eq!(header.command.as_deref(), Some("form.advanced.toggle"));
    assert!(!header.states.expanded && !header.states.disabled);
    // PRM-47: 28 px high, the width of its column.
    assert_eq!(header.bounds.height, ControlSize::Medium.height().as_f32());
    assert_eq!(header.bounds.width, 320. - 32.);
    assert!(!tree.contains(BODY));
    assert!(!tree.contains("form.advanced.retries"));
}

#[gpui_kit::test]
fn a_click_unfolds_the_body_and_hides_the_summary(cx: &mut TestAppContext) {
    let mut ui = mount(cx);
    ui.click(SECTION);
    assert_eq!(ui.read(|form, _| form.toggles.clone()), [true]);
    settle_motion(&mut ui);
    let tree = ui.frame();
    let header = tree.expect(SECTION);
    assert!(header.states.expanded);
    assert_eq!(header.description, None, "the summary shows only folded");
    let body = tree.expect(BODY);
    assert_eq!(body.role, Role::Region);
    assert_eq!(body.label.as_ref(), "Advanced");
    // The rows, 10 px under the header and 10 px apart (PRM-42, PRM-47).
    let retries = tree.expect("form.advanced.retries");
    let timeout = tree.expect("form.advanced.timeout");
    assert_eq!(retries.parent.as_deref(), Some(BODY));
    assert!(close(
        retries.bounds.y,
        header.bounds.y + header.bounds.height + 10.,
        0.01
    ));
    assert!(close(timeout.bounds.y, retries.bounds.y + ROW + 10., 0.01));
    assert!(close(body.bounds.height, 10. + ROW + 10. + ROW, 0.01));

    ui.click(SECTION);
    assert_eq!(ui.read(|form, _| form.toggles.clone()), [true, false]);
    settle_motion(&mut ui);
    let tree = ui.frame();
    assert!(!tree.contains(BODY));
    assert_eq!(
        tree.expect(SECTION).description.as_deref(),
        Some("Automatic, 3 retries")
    );
}

#[gpui_kit::test]
fn enter_and_space_fold_from_the_keyboard_with_a_ring(cx: &mut TestAppContext) {
    let mut ui = mount(cx);
    ui.press("tab");
    let header = ui.find(SECTION);
    assert!(header.states.focused && header.states.focus_visible);
    ui.press("enter");
    assert!(ui.find(SECTION).states.expanded);
    ui.press("space");
    assert!(!ui.find(SECTION).states.expanded);
    assert_eq!(ui.read(|form, _| form.toggles.clone()), [true, false]);

    // The ring: the focus colour, 2 px outside the header, once it faded in.
    settle_motion(&mut ui);
    let bounds = ui.find(SECTION).bounds;
    let ring_color = colors(&mut ui).focus_ring;
    let width = tokens::FOCUS_RING.as_f32();
    let ring = ui.paint().into_iter().find(|paint: &Paint| {
        paint.border_widths == [width; 4]
            && close(paint.bounds.x, bounds.x - width, 0.01)
            && close(paint.bounds.width, bounds.width + width * 2., 0.01)
    });
    let ring = ring.expect("a ring around the header");
    assert!(same_color(ring.border_color, ring_color, 0.004));
}

#[gpui_kit::test]
fn a_click_focuses_without_a_ring(cx: &mut TestAppContext) {
    let mut ui = mount(cx);
    ui.click(SECTION);
    let header = ui.find(SECTION);
    assert!(header.states.focused && !header.states.focus_visible);
}

#[gpui_kit::test]
fn right_opens_left_folds_and_other_keys_pass_on(cx: &mut TestAppContext) {
    let mut ui = mount(cx);
    ui.press("tab");
    ui.press("right");
    assert!(ui.find(SECTION).states.expanded);
    // Already open: Right is the surface's.
    ui.press("right");
    ui.press("left");
    assert!(!ui.find(SECTION).states.expanded);
    ui.press("left");
    ui.press("down");
    let (toggles, passed) = ui.read(|form, _| (form.toggles.clone(), form.passed.clone()));
    assert_eq!(toggles, [true, false]);
    // The arrows the header acted on stopped there; the others went on.
    let arrows: Vec<&str> = passed
        .iter()
        .map(String::as_str)
        .filter(|key| ["right", "left", "down"].contains(key))
        .collect();
    assert_eq!(arrows, ["right", "left", "down"]);
}

#[gpui_kit::test]
fn the_header_washes_under_the_pointer_and_presses_at_once(cx: &mut TestAppContext) {
    for scheme in [Scheme::Dark, Scheme::Light] {
        let mut ui = mount_in(cx, scheme);
        let state = colors(&mut ui).state;
        assert_wash(&mut ui, 0.);
        ui.hover(SECTION);
        assert!(ui.find(SECTION).states.hovered);
        settle_motion(&mut ui);
        assert_wash(&mut ui, state.hover);

        ui.mouse_down(SECTION, MouseButton::Left);
        assert!(ui.find(SECTION).states.pressed);
        ui.frame();
        ui.advance(ms(16));
        assert_wash(&mut ui, state.pressed);
        ui.mouse_up(SECTION, MouseButton::Left);

        ui.hover(GROUND);
        settle_motion(&mut ui);
        assert_wash(&mut ui, 0.);
    }
}

#[gpui_kit::test]
fn a_disabled_section_is_inert_and_skipped_by_tab(cx: &mut TestAppContext) {
    let mut ui = mount(cx);
    set(&mut ui, |form| form.disabled = true);
    ui.click(SECTION);
    ui.hover(SECTION);
    settle_motion(&mut ui);
    let header = ui.find(SECTION);
    assert!(header.states.disabled && !header.states.hovered && !header.states.expanded);
    assert_wash(&mut ui, 0.);
    assert!(ui.read(|form, _| form.toggles.is_empty()));

    ui.press("tab");
    let tree = ui.frame();
    assert!(!tree.expect(SECTION).states.focused);
    assert!(tree.expect("form.after").states.focused);
}

#[gpui_kit::test]
fn the_body_opens_on_the_reveal(cx: &mut TestAppContext) {
    let mut ui = mount(cx);
    let full = 10. + ROW + 10. + ROW;
    ui.click(SECTION);
    assert_eq!(ui.find(BODY).bounds.height, 0., "measured before it opens");
    ui.advance(ms(60));
    let opening = ui.find(BODY).bounds.height;
    assert!(opening > 0. && opening < full, "{opening}");
    settle_motion(&mut ui);
    assert!(close(ui.find(BODY).bounds.height, full, 0.01));

    ui.click(SECTION);
    ui.advance(ms(60));
    let closing = ui.find(BODY).bounds.height;
    assert!(closing > 0. && closing < full, "{closing}");
    settle_motion(&mut ui);
    assert!(!ui.frame().contains(BODY));
}

#[gpui_kit::test]
fn under_reduced_motion_the_body_opens_and_folds_at_once(cx: &mut TestAppContext) {
    let mut ui = mount(cx);
    reduce_motion(&mut ui, true);
    ui.click(SECTION);
    assert!(close(
        ui.find(BODY).bounds.height,
        10. + ROW + 10. + ROW,
        0.01
    ));
    ui.click(SECTION);
    assert!(!ui.frame().contains(BODY));
}

#[gpui_kit::test]
fn the_header_paints_the_one_mark_at_its_size(cx: &mut TestAppContext) {
    let mut ui = mount(cx);
    let header = ui.find(SECTION).bounds;
    let mark = painted_mark(&mut ui).expect("the header paints the disclosure mark");
    let side = MARK.size.as_f32();
    assert_eq!(
        (mark.size.width.as_f32(), mark.size.height.as_f32()),
        (side, side)
    );
    // It leads the header, 4 px in, centred on its height.
    assert!(close(mark.origin.x.as_f32(), header.x + 4., 0.01));
    assert!(close(
        mark.center().y.as_f32(),
        header.center().y.as_f32(),
        0.01
    ));
}

/// A drawing rasterised by the toolkit's own SVG renderer, the one the
/// window uses, at twice the device size of a 2x display.
struct Raster {
    width: usize,
    height: usize,
    alpha: Vec<f32>,
    density: f32,
}

impl Raster {
    fn of(document: &[u8]) -> Self {
        let scale = 2.;
        let image = SvgRenderer::new(Arc::new(AllAssets))
            .render_single_frame(document, scale)
            .expect("the drawing renders");
        let size = image.size(0);
        Self {
            width: size.width.0 as usize,
            height: size.height.0 as usize,
            alpha: image
                .as_bytes(0)
                .expect("one frame")
                .as_chunks::<4>()
                .0
                .iter()
                .map(|pixel| pixel[3] as f32 / 255.)
                .collect(),
            density: scale * 2.,
        }
    }

    /// The line's width: a row three eighths of the way down crosses the
    /// middle of the upper 45 degree leg over the width times root two.
    fn line(&self) -> f32 {
        let row = (self.height as f32 * 0.375) as usize;
        let ink: f32 = self.alpha[row * self.width..(row + 1) * self.width]
            .iter()
            .sum();
        ink / self.density / SQRT_2
    }
}

#[test]
fn the_mark_is_drawn_on_the_interface_line() {
    let raster = Raster::of(&document(IconName::ChevronRight, MARK).unwrap());
    assert_eq!(raster.width as f32 / raster.density, MARK.size.as_f32());
    let line = raster.line();
    assert!(close(line, stroke::GLYPH.as_f32(), 0.08), "{line}");
}

/// A mark alone, and the angle the disclosure's turn gives now.
struct Turn {
    open: bool,
}

impl Render for Turn {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let angle = disclosure::turning("turn", self.open, window, cx);
        div()
            .id("turn-host")
            .size(px(40.))
            .child(DisclosureMark::new("mark", self.open))
            .automation(Node::new("turn", Role::Status, "Turn").value(format!("{angle}")))
    }
}

fn angle(ui: &mut Harness<Turn>) -> f32 {
    ui.find("turn")
        .value
        .clone()
        .expect("an angle")
        .parse()
        .expect("a number")
}

#[gpui_kit::test]
fn the_turn_takes_160_ms_on_the_ease_out_curve(cx: &mut TestAppContext) {
    let mut ui = Harness::mount(cx, Options::new(100., 100.), |_, cx| {
        cx.new(|_| Turn { open: false })
    });
    reduce_motion(&mut ui, false);
    assert_eq!(angle(&mut ui), 0.);
    set(&mut ui, |turn| turn.open = true);
    ui.frame();
    ui.advance(ms(80));
    let half = angle(&mut ui) / FRAC_PI_2;
    // Ease-out: past half the angle at half the time, not yet there.
    assert!(half > 0.6 && half < 1., "{half}");
    ui.advance(ms(80));
    assert!(close(angle(&mut ui), FRAC_PI_2, 1e-4));

    set(&mut ui, |turn| turn.open = false);
    ui.frame();
    ui.advance(ms(80));
    let back = angle(&mut ui) / FRAC_PI_2;
    assert!(back > 0. && back < 0.4, "{back}");
    ui.advance(ms(200));
    assert_eq!(angle(&mut ui), 0.);
}

#[gpui_kit::test]
fn under_reduced_motion_the_mark_turns_at_once(cx: &mut TestAppContext) {
    let mut ui = Harness::mount(cx, Options::new(100., 100.), |_, cx| {
        cx.new(|_| Turn { open: false })
    });
    reduce_motion(&mut ui, true);
    set(&mut ui, |turn| turn.open = true);
    assert_eq!(angle(&mut ui), FRAC_PI_2);
    set(&mut ui, |turn| turn.open = false);
    assert_eq!(angle(&mut ui), 0.);
}

/// A row that folds others draws the same mark.
struct Folding;

impl Render for Folding {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div().w(px(280.)).child(
            ListRow::new("list.parent", "Parent")
                .disclosure(true)
                .on_toggle(|_, _, _| {}),
        )
    }
}

#[gpui_kit::test]
fn a_folding_row_draws_the_one_mark(cx: &mut TestAppContext) {
    let mut ui = Harness::mount(cx, Options::new(300., 100.), |_, cx| cx.new(|_| Folding));
    let chevron = ui.find("list.parent.disclosure").bounds;
    let mark = painted_mark(&mut ui).expect("the row paints the disclosure mark");
    let side = MARK.size.as_f32();
    assert_eq!(
        (mark.size.width.as_f32(), mark.size.height.as_f32()),
        (side, side)
    );
    assert!(chevron.contains(mark.center()));
}
