//! The test harness itself: each gesture reaches the element under it, keys
//! reach the focused field, waits let test time pass, and the painted frame
//! can be read where it cannot be rasterised.

use gpui_kit::component::input::{Input, InputState, Textarea, TextareaState};
use gpui_kit::prelude::*;
use gpui_kit::{
    Context, Entity, IntoElement, MouseButton, Render, Rgba, TestAppContext, Window, blue, div,
    green, point, px, red,
};
use std::cell::RefCell;
use std::rc::Rc;
use std::time::Duration;
use ui::automation::{Node, Role};
use ui::testkit::{Harness, Options, same_color};
use ui::{ActiveTheme as _, Automation as _, Button, Scheme};

/// What the gesture pads heard.
#[derive(Default)]
struct Heard {
    clicks: Vec<usize>,
    right_presses: usize,
    drag: Vec<f32>,
    dropped: Option<f32>,
    scrolled: f32,
}

struct Gestures {
    heard: Rc<RefCell<Heard>>,
}

impl Render for Gestures {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        let heard = self.heard.clone();
        let (click, right, moved, released, wheel) = (
            heard.clone(),
            heard.clone(),
            heard.clone(),
            heard.clone(),
            heard,
        );
        div()
            .size_full()
            .p(px(20.))
            .flex()
            .flex_col()
            .gap(px(20.))
            .child(
                div()
                    .id("pad")
                    .w(px(200.))
                    .h(px(80.))
                    .on_click(move |event, _, _| {
                        click.borrow_mut().clicks.push(event.click_count())
                    })
                    .on_mouse_down(MouseButton::Right, move |_, _, _| {
                        right.borrow_mut().right_presses += 1
                    })
                    .automation(Node::new("gesture.pad", Role::Button, "Pad")),
            )
            .child(
                div()
                    .id("track")
                    .w(px(400.))
                    .h(px(40.))
                    .on_mouse_move(move |event, _, _| {
                        if event.dragging() {
                            moved.borrow_mut().drag.push(event.position.x.as_f32());
                        }
                    })
                    .on_mouse_up(MouseButton::Left, move |event, _, _| {
                        released.borrow_mut().dropped = Some(event.position.x.as_f32())
                    })
                    .automation(Node::new("gesture.track", Role::Splitter, "Track")),
            )
            .child(
                div()
                    .id("wheel")
                    .w(px(200.))
                    .h(px(60.))
                    .on_scroll(move |event, _, _| {
                        wheel.borrow_mut().scrolled += event.delta.pixel_delta(px(16.)).y.as_f32()
                    })
                    .automation(Node::new("gesture.wheel", Role::Region, "Wheel")),
            )
    }
}

fn gestures(cx: &TestAppContext) -> (Harness<Gestures>, Rc<RefCell<Heard>>) {
    let heard = Rc::new(RefCell::new(Heard::default()));
    let ui = Harness::mount(cx, Options::new(800., 600.), {
        let heard = heard.clone();
        move |_, cx| cx.new(|_| Gestures { heard })
    });
    (ui, heard)
}

#[gpui_kit::test]
fn clicks_reach_the_node_they_name(cx: &mut TestAppContext) {
    let (mut ui, heard) = gestures(cx);
    ui.click("gesture.pad");
    assert_eq!(heard.borrow().clicks, [1]);
    // The second press of a double click carries its count.
    ui.double_click("gesture.pad");
    assert_eq!(heard.borrow().clicks, [1, 1, 2]);
    ui.right_click("gesture.pad");
    assert_eq!(heard.borrow().right_presses, 1);
    // A point outside every pad reaches none of them.
    ui.click(point(px(700.), px(500.)));
    assert_eq!(heard.borrow().clicks.len(), 3);
}

#[gpui_kit::test]
fn a_drag_travels_with_the_button_held_and_ends_where_it_aims(cx: &mut TestAppContext) {
    let (mut ui, heard) = gestures(cx);
    let track = ui.find("gesture.track").bounds;
    let y = track.y + track.height / 2.;
    let (start, end) = (track.x + 10., track.x + 330.);
    ui.drag(point(px(start), px(y)), point(px(end), px(y)));
    let heard = heard.borrow();
    assert_eq!(heard.drag.len(), 4, "{:?}", heard.drag);
    assert!(heard.drag.windows(2).all(|pair| pair[0] < pair[1]));
    assert_eq!(heard.drag.last().copied(), Some(end));
    assert_eq!(heard.dropped, Some(end));
}

#[gpui_kit::test]
fn the_wheel_scrolls_the_node_under_the_pointer(cx: &mut TestAppContext) {
    let (mut ui, heard) = gestures(cx);
    ui.scroll("gesture.wheel", point(px(0.), px(-30.)));
    assert_eq!(heard.borrow().scrolled, -30.);
    // Over another node, the wheel does not reach it.
    ui.scroll("gesture.pad", point(px(0.), px(-30.)));
    assert_eq!(heard.borrow().scrolled, -30.);
}

#[gpui_kit::test]
#[should_panic(
    expected = "no automation node `gesture.pda` in the frame of 3 nodes. Nearest ids: [\"gesture.pad\""
)]
fn aiming_at_a_missing_node_names_the_nearest_ones(cx: &mut TestAppContext) {
    let (mut ui, _) = gestures(cx);
    ui.click("gesture.pda");
}

/// A text field that has the keyboard focus from the start.
struct Field {
    input: Entity<InputState>,
}

impl Render for Field {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div().p(px(20.)).w(px(400.)).child(Input::new(&self.input))
    }
}

#[gpui_kit::test]
fn typed_text_and_keys_reach_the_focused_field(cx: &mut TestAppContext) {
    let mut ui = Harness::mount(cx, Options::default(), |window, cx| {
        let input = cx.new(|cx| InputState::new(window, cx));
        input.update(cx, |input, cx| input.focus(window, cx));
        cx.new(|_| Field { input })
    });
    let value =
        |ui: &mut Harness<Field>| ui.read(|field, cx| field.input.read(cx).value().to_string());

    ui.type_text("Hello world");
    assert_eq!(value(&mut ui), "Hello world");
    ui.press("backspace backspace");
    assert_eq!(value(&mut ui), "Hello wor");
    ui.press("home");
    ui.type_text(">");
    assert_eq!(value(&mut ui), ">Hello wor");
}

/// A multi-line text box that has the keyboard focus from the start.
struct Note {
    input: Entity<TextareaState>,
}

impl Render for Note {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div()
            .p(px(20.))
            .w(px(400.))
            .child(Textarea::new(&self.input))
    }
}

#[gpui_kit::test]
fn inserted_text_arrives_whole_with_its_accents_emoji_and_line_breaks(cx: &mut TestAppContext) {
    let mut ui = Harness::mount(cx, Options::default(), |window, cx| {
        let input = cx.new(|cx| TextareaState::new(window, cx));
        input.update(cx, |input, cx| input.focus(window, cx));
        cx.new(|_| Note { input })
    });
    let value =
        |ui: &mut Harness<Note>| ui.read(|note, cx| note.input.read(cx).value().to_string());

    assert!(ui.insert_text("Café naïve 🚀\r\nsecond line"));
    assert_eq!(value(&mut ui), "Café naïve 🚀\nsecond line");
    // A paste-sized text arrives in one piece too.
    let paste = "0123456789".repeat(2_000);
    assert!(ui.insert_text(&paste));
    assert_eq!(
        value(&mut ui).len(),
        "Café naïve 🚀\nsecond line".len() + paste.len()
    );
    // Enter is a key, not text: unhandled, it types nothing.
    let before = value(&mut ui);
    ui.press("escape");
    assert_eq!(value(&mut ui), before);
}

#[gpui_kit::test]
fn a_painted_node_keeps_the_handle_that_focuses_it(cx: &mut TestAppContext) {
    let mut ui = Harness::mount(cx, Options::new(600., 400.), |_, cx| cx.new(|_| Swatch));
    ui.frame();
    let (button, square) = ui.update(|_, window, _| {
        (
            ui::automation::focus_handle(window, "swatch.button"),
            ui::automation::focus_handle(window, "swatch.square"),
        )
    });
    assert!(square.is_none(), "a region does not take the keyboard");
    let button = button.expect("a button takes the keyboard");
    ui.update(|_, window, cx| window.focus(&button, cx));
    assert!(ui.find("swatch.button").states.focused);
    assert!(
        ui.update(|_, window, _| ui::automation::focus_handle(window, "missing"))
            .is_none()
    );
}

/// A button that appears a while after the view does.
struct Late {
    shown: bool,
}

impl Render for Late {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div().when(self.shown, |late| {
            late.child(Button::new("late.button", "Ready"))
        })
    }
}

fn late(cx: &TestAppContext) -> Harness<Late> {
    Harness::mount(cx, Options::default(), |_, cx| {
        cx.new(|cx: &mut Context<Late>| {
            cx.spawn(async move |this, cx| {
                cx.background_executor()
                    .timer(Duration::from_millis(300))
                    .await;
                let _ = this.update(cx, |this, cx| {
                    this.shown = true;
                    cx.notify();
                });
            })
            .detach();
            Late { shown: false }
        })
    })
}

#[gpui_kit::test]
fn a_wait_lets_test_time_pass_until_the_frame_shows_it(cx: &mut TestAppContext) {
    let mut ui = late(cx);
    // Time stands still until a test lets it pass.
    assert!(!ui.frame().contains("late.button"));
    ui.settle();
    assert!(!ui.frame().contains("late.button"));
    let tree = ui.wait_until("the late button", |tree| tree.contains("late.button"));
    assert_eq!(tree.expect("late.button").label, "Ready");
}

#[gpui_kit::test]
#[should_panic(expected = "waited 100ms for the late button; the last frame held []")]
fn a_wait_that_runs_out_says_what_it_waited_for(cx: &mut TestAppContext) {
    let mut ui = late(cx);
    ui.wait_until_within(Duration::from_millis(100), "the late button", |tree| {
        tree.contains("late.button")
    });
}

/// Fills placed at known points: an opaque ground, a translucent square with
/// a border, and a button.
struct Swatch;

impl Render for Swatch {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div()
            .relative()
            .size_full()
            .bg(red())
            .child(
                div()
                    .absolute()
                    .left(px(100.))
                    .top(px(100.))
                    .w(px(100.))
                    .h(px(100.))
                    .bg(blue().opacity(0.5))
                    .border_4()
                    .border_color(green())
                    .automation(Node::new("swatch.square", Role::Region, "Square")),
            )
            .child(
                div()
                    .absolute()
                    .left(px(300.))
                    .top(px(100.))
                    .child(Button::new("swatch.button", "Press")),
            )
    }
}

#[gpui_kit::test]
fn the_painted_fills_compose_at_a_point(cx: &mut TestAppContext) {
    let mut ui = Harness::mount(cx, Options::new(600., 400.), |_, cx| cx.new(|_| Swatch));
    let ground: Rgba = red().into();
    assert!(same_color(
        ui.fill_at(point(px(50.), px(50.))),
        ground,
        0.002
    ));

    let half_blue = Rgba {
        r: 0.5,
        g: 0.,
        b: 0.5,
        a: 1.,
    };
    let inside = ui.fill_at("swatch.square");
    assert!(same_color(inside, half_blue, 0.01), "{inside:?}");
    let border = ui.fill_at(point(px(102.), px(150.)));
    assert!(same_color(border, Rgba::from(green()), 0.01), "{border:?}");

    // The quads within a node are the ones that cover it.
    let square = ui.find("swatch.square").bounds;
    let within = ui.paint_within("swatch.square");
    assert!(within.iter().any(|paint| paint.bounds == square));
    assert!(within.iter().all(|paint| paint.bounds.x < 300.));
}

#[gpui_kit::test]
fn a_hovered_button_paints_its_plate(cx: &mut TestAppContext) {
    let mut ui = Harness::mount(cx, Options::new(600., 400.), |_, cx| cx.new(|_| Swatch));
    let resting = ui.fill_at("swatch.button");
    ui.hover("swatch.button");
    assert!(ui.find("swatch.button").states.hovered);
    // The plate eases toward its hover fill on the scheduler's clock.
    assert!(same_color(ui.fill_at("swatch.button"), resting, 0.002));
    ui.advance(Duration::from_millis(500));
    let hovered = ui.fill_at("swatch.button");
    assert!(
        !same_color(resting, hovered, 0.002),
        "the hover changed nothing painted: {resting:?}"
    );
    // And back once the pointer leaves.
    ui.hover(point(px(580.), px(380.)));
    ui.frame();
    ui.advance(Duration::from_millis(1000));
    assert!(same_color(ui.fill_at("swatch.button"), resting, 0.002));
}

/// A ground painted with the theme's surface colour.
struct Surface;

impl Render for Surface {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        div().size_full().bg(cx.theme().colors.surface)
    }
}

#[gpui_kit::test]
fn the_window_takes_the_scheme_it_is_given(cx: &mut TestAppContext) {
    for scheme in [Scheme::Light, Scheme::Dark] {
        let mut ui = Harness::mount(cx, Options::new(200., 100.).scheme(scheme), |_, cx| {
            cx.new(|_| Surface)
        });
        let surface = ui.read(|_, cx| cx.theme().colors.surface);
        assert_eq!(ui.read(|_, cx| cx.theme().scheme), scheme);
        let painted = ui.fill_at(point(px(100.), px(50.)));
        assert!(
            same_color(painted, surface, 0.002),
            "{scheme:?}: {painted:?}"
        );
    }
}

/// The reason image snapshots are not offered: if this starts failing, the
/// toolkit can rasterise headless frames on Windows and the harness should
/// compare images instead.
#[cfg(target_os = "windows")]
#[gpui_kit::test]
fn frames_cannot_be_rasterised_headless_on_windows(cx: &mut TestAppContext) {
    let mut ui = Harness::mount(cx, Options::new(200., 100.), |_, cx| cx.new(|_| Surface));
    ui.frame();
    let window = ui.window();
    let result = ui
        .cx()
        .update_window(window, |_, window, _| window.render_to_image().map(|_| ()))
        .unwrap();
    let error = result.expect_err("a headless frame was rasterised");
    assert!(
        error.to_string().contains("no HeadlessRenderer"),
        "{error:#}"
    );
}
