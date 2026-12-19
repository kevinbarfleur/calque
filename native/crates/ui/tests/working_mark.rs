//! The working mark in a window: its node, its colours and sizes as painted,
//! the breath on the shared beat, the rest that asks for nothing, and the
//! pauses (inactive window, reduced motion, hidden by the caller, scrolled
//! out of view).

use gpui_kit::prelude::*;
use gpui_kit::{
    Context, Hsla, IntoElement, Render, TestAppContext, VisualTestContext, Window, div,
};
use gpui_kit::{point, px};
use std::cell::Cell;
use std::rc::Rc;
use std::time::Duration;
use ui::automation::{Node, Role};
use ui::motion::duration::STATE_COLOR;
use ui::motion::{self, Preference};
use ui::testkit::{Harness, Options, Paint, same_color};
use ui::working_mark::{Activity, BEAT, BREATH, IDLE_STRENGTH, Place, TICK, TROUGH_STRENGTH, ink};
use ui::{ActiveTheme as _, Automation as _, Colors, Scheme, Status, WorkingMark};

fn ms(milliseconds: u64) -> Duration {
    Duration::from_millis(milliseconds)
}

#[derive(Clone)]
struct Spec {
    id: String,
    activity: Activity,
    place: Place,
    label: Option<&'static str>,
}

fn spec(id: impl Into<String>, activity: Activity) -> Spec {
    Spec {
        id: id.into(),
        activity,
        place: Place::Row,
        label: None,
    }
}

impl Spec {
    fn at(mut self, place: Place) -> Self {
        self.place = place;
        self
    }
}

/// A column of marks, as a list of rows would hold them.
struct Marks {
    specs: Vec<Spec>,
    visible: bool,
}

impl Render for Marks {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        let visible = self.visible;
        div()
            .size_full()
            .flex()
            .flex_col()
            .items_start()
            .gap(px(10.))
            .p(px(10.))
            .children(self.specs.iter().map(move |spec| {
                let mark = WorkingMark::new(spec.id.clone(), spec.activity)
                    .place(spec.place)
                    .visible(visible);
                match spec.label {
                    Some(label) => mark.label(label),
                    None => mark,
                }
            }))
    }
}

/// How many times the view was woken.
type Wakes = Rc<Cell<usize>>;

fn observe<V: 'static>(ui: &mut Harness<V>) -> Wakes {
    let wakes = Wakes::default();
    let view = ui.view().clone();
    let counter = wakes.clone();
    ui.cx().update(|cx| {
        cx.observe(&view, move |_, _| counter.set(counter.get() + 1))
            .detach()
    });
    wakes
}

fn mount(cx: &TestAppContext, options: Options, specs: Vec<Spec>) -> (Harness<Marks>, Wakes) {
    let mut ui = Harness::mount(cx, options, move |_, cx| {
        cx.new(|_| Marks {
            specs,
            visible: true,
        })
    });
    let wakes = observe(&mut ui);
    ui.frame();
    (ui, wakes)
}

fn activate<V: 'static>(ui: &mut Harness<V>) {
    let window = ui.window();
    ui.cx()
        .update_window(window, |_, window, _| window.activate_window())
        .unwrap();
    ui.settle();
}

fn deactivate<V: 'static>(ui: &mut Harness<V>) {
    let window = ui.window();
    VisualTestContext::from_window(window, ui.cx()).deactivate_window();
}

fn reduce_motion<V: 'static>(ui: &mut Harness<V>, reduce: bool) {
    // The test scheduler never reads the system: `Allow` restores motion.
    let preference = if reduce {
        Preference::Reduce
    } else {
        Preference::Allow
    };
    ui.cx().update(|cx| motion::set_preference(preference, cx));
    ui.settle();
}

/// Whether the last frame asked for another on the next display refresh.
fn asked_for_a_frame<V: 'static>(ui: &mut Harness<V>) -> bool {
    let window = ui.window();
    ui.cx()
        .update_window(window, |_, window, cx| window.simulate_next_frame(cx))
        .unwrap()
        > 0
}

fn colors<V: 'static>(ui: &mut Harness<V>) -> Colors {
    ui.cx().update(|cx| cx.theme().colors)
}

/// The one dot painted inside the node `id`, from a fresh frame. The
/// renderer draws a rounded quad as several pieces of the same quad, each
/// clipped to a part of it: they must agree, and the piece that carries the
/// corners stands for the dot.
#[track_caller]
fn dot<V: 'static>(ui: &mut Harness<V>, id: &str) -> Paint {
    let area = ui.find(id).bounds;
    let within = |paint: &Paint| {
        let bounds = paint.bounds;
        bounds.x >= area.x - 0.01
            && bounds.y >= area.y - 0.01
            && bounds.x + bounds.width <= area.x + area.width + 0.01
            && bounds.y + bounds.height <= area.y + area.height + 0.01
    };
    let pieces: Vec<Paint> = ui
        .paint()
        .into_iter()
        .filter(|paint| paint.fill.is_some() && within(paint))
        .collect();
    assert!(!pieces.is_empty(), "`{id}` paints no dot");
    assert!(
        pieces
            .iter()
            .all(|piece| piece.bounds == pieces[0].bounds && piece.fill == pieces[0].fill),
        "`{id}` paints one dot: {pieces:?}"
    );
    pieces
        .into_iter()
        .find(|piece| piece.corner_radii.iter().any(|radius| *radius > 0.))
        .expect("the dot is round")
}

fn close(a: f32, b: f32) -> bool {
    (a - b).abs() < 0.01
}

/// The dot at rest: its full diameter in its full colour.
#[track_caller]
fn assert_rests(paint: &Paint, diameter: f32, color: Hsla) {
    assert!(close(paint.bounds.width, diameter), "{paint:?}");
    assert!(close(paint.bounds.height, diameter), "{paint:?}");
    assert!(
        same_color(paint.fill.unwrap(), color, 0.01),
        "{:?} against {color:?}",
        paint.fill
    );
}

/// The dot at the deepest of a breath: its full size, at the trough's
/// strength of its colour.
#[track_caller]
fn assert_faintest(paint: &Paint, diameter: f32, color: Hsla) {
    assert!(close(paint.bounds.width, diameter), "{paint:?}");
    assert!(close(paint.bounds.height, diameter), "{paint:?}");
    let fill = paint.fill.unwrap();
    assert!(
        same_color(Hsla { a: color.a, ..fill }, color, 0.01),
        "{fill:?}"
    );
    assert!(close(fill.a, color.a * TROUGH_STRENGTH), "{fill:?}");
}

/// The strength the dot shows, against its colour at rest.
fn strength(paint: &Paint, color: Hsla) -> f32 {
    paint.fill.unwrap().a / color.a
}

#[gpui_kit::test]
fn every_state_names_itself_and_only_work_is_busy(cx: &mut TestAppContext) {
    let mut specs: Vec<Spec> = Activity::ALL
        .into_iter()
        .map(|activity| spec(format!("mark.{}", activity.key()), activity))
        .collect();
    specs.push(Spec {
        label: Some("Waiting for approval"),
        ..spec("mark.approval", Activity::Waiting)
    });
    let (mut ui, _) = mount(cx, Options::new(400., 400.), specs);
    let tree = ui.frame();
    tree.assert_no_conflicts();
    for activity in Activity::ALL {
        let node = tree.expect(&format!("mark.{}", activity.key()));
        assert_eq!(node.role, Role::Status);
        assert_eq!(node.label.as_ref(), activity.name());
        assert_eq!(node.value.as_deref(), Some(activity.key()));
        assert_eq!(
            node.states.busy,
            activity == Activity::Working,
            "{activity:?}"
        );
        assert!(!node.states.clipped);
    }
    let approval = tree.expect("mark.approval");
    assert_eq!(approval.label.as_ref(), "Waiting for approval");
    assert_eq!(approval.value.as_deref(), Some("waiting"));
}

#[gpui_kit::test]
fn each_state_paints_its_colour_role_at_each_size_in_both_schemes(cx: &mut TestAppContext) {
    for scheme in [Scheme::Dark, Scheme::Light] {
        let specs = Place::ALL
            .into_iter()
            .flat_map(|place| {
                Activity::ALL.into_iter().map(move |activity| {
                    spec(format!("{}.{}", place.key(), activity.key()), activity).at(place)
                })
            })
            .collect();
        let (mut ui, _) = mount(cx, Options::new(400., 800.).scheme(scheme), specs);
        let colors = colors(&mut ui);
        for place in Place::ALL {
            let diameter = place.diameter().as_f32();
            for activity in Activity::ALL {
                let id = format!("{}.{}", place.key(), activity.key());
                let node = ui.find(&id);
                assert!(close(node.bounds.width, diameter), "{id} box");
                assert!(close(node.bounds.height, diameter), "{id} box");
                let paint = dot(&mut ui, &id);
                assert_rests(&paint, diameter, ink(activity, place, &colors));
                // Round: the corners take at least half the side.
                assert!(
                    paint
                        .corner_radii
                        .iter()
                        .all(|radius| *radius >= diameter / 2. - 0.01)
                );
            }
        }
        // The roles themselves, as a person sees them.
        let green = colors.hue(Status::Success).solid;
        assert!(same_color(
            dot(&mut ui, "row.working").fill.unwrap(),
            green,
            0.01
        ));
        assert!(same_color(
            dot(&mut ui, "chip.working").fill.unwrap(),
            colors.text,
            0.01
        ));
        let idle = dot(&mut ui, "chip.idle").fill.unwrap();
        assert!(
            close(idle.a, IDLE_STRENGTH),
            "{scheme:?} idle at {}",
            idle.a
        );
        let amber = colors.hue(Status::Waiting).solid;
        assert!(same_color(
            dot(&mut ui, "header.waiting").fill.unwrap(),
            amber,
            0.01
        ));
        let red = colors.hue(Status::Danger).solid;
        assert!(same_color(
            dot(&mut ui, "line.failed").fill.unwrap(),
            red,
            0.01
        ));
    }
}

#[gpui_kit::test]
fn a_working_mark_breathes_in_place_then_rests_on_the_beat(cx: &mut TestAppContext) {
    let (mut ui, _) = mount(
        cx,
        Options::new(200., 200.),
        vec![spec("mark", Activity::Working).at(Place::Chip)],
    );
    activate(&mut ui);
    let colors = colors(&mut ui);
    let color = ink(Activity::Working, Place::Chip, &colors);
    let diameter = Place::Chip.diameter().as_f32();

    // The first mark starts the shared clock, at the start of a breath.
    let start = dot(&mut ui, "mark");
    assert_rests(&start, diameter, color);
    ui.advance(BREATH / 4);
    let fading = dot(&mut ui, "mark");
    let fading = strength(&fading, color);
    assert!(fading < 1. && fading > TROUGH_STRENGTH, "{fading}");
    ui.advance(BREATH / 4);
    let deepest = dot(&mut ui, "mark");
    assert_faintest(&deepest, diameter, color);
    assert_eq!(deepest.bounds, start.bounds, "it breathes in place");
    ui.advance(BREATH / 4);
    let returning = dot(&mut ui, "mark");
    assert!(close(strength(&returning, color), fading), "symmetric");

    // The rest: a full dot until the next beat.
    ui.advance(BREATH / 4);
    assert_rests(&dot(&mut ui, "mark"), diameter, color);
    ui.advance(BEAT - BREATH - ms(1));
    assert_rests(&dot(&mut ui, "mark"), diameter, color);

    // The next beat breathes the same way.
    ui.advance(ms(1) + BREATH / 2);
    assert_faintest(&dot(&mut ui, "mark"), diameter, color);
}

#[gpui_kit::test]
fn a_breath_wakes_its_view_on_ticks_and_a_rest_only_at_the_next_beat(cx: &mut TestAppContext) {
    let (mut ui, wakes) = mount(
        cx,
        Options::new(200., 200.),
        vec![spec("mark", Activity::Working)],
    );
    activate(&mut ui);
    ui.frame();
    // No display refresh is asked for: the view is woken on the tick.
    assert!(!asked_for_a_frame(&mut ui));
    let before = wakes.get();
    ui.advance(TICK - ms(1));
    assert_eq!(wakes.get(), before, "nothing between ticks");
    ui.advance(ms(1));
    assert_eq!(wakes.get(), before + 1, "woken on the tick");

    // From the end of the breath, nothing until the next beat.
    ui.advance(BREATH - TICK);
    ui.frame();
    assert!(!asked_for_a_frame(&mut ui));
    let before = wakes.get();
    ui.advance(BEAT - BREATH - ms(1));
    assert_eq!(wakes.get(), before, "a rest costs nothing");
    ui.advance(ms(1));
    assert_eq!(wakes.get(), before + 1, "woken for the next breath");
}

#[gpui_kit::test]
fn a_mark_rests_in_an_inactive_window_under_reduced_motion_and_when_hidden(
    cx: &mut TestAppContext,
) {
    let (mut ui, wakes) = mount(
        cx,
        Options::new(200., 200.),
        vec![spec("mark", Activity::Working)],
    );
    let diameter = Place::Row.diameter().as_f32();
    let color = ink(Activity::Working, Place::Row, &colors(&mut ui));
    // Samples a whole beat, 200 ms apart, so some fall deep in a breath.
    let still = |ui: &mut Harness<Marks>, wakes: &Wakes, what: &str| {
        let before = wakes.get();
        for _ in 0..8 {
            assert_rests(&dot(ui, "mark"), diameter, color);
            assert!(!asked_for_a_frame(ui), "{what}: a frame was asked for");
            ui.advance(BEAT / 8);
        }
        assert_eq!(wakes.get(), before, "{what}: the view was woken");
        assert!(ui.find("mark").states.busy, "{what}: still working");
    };

    // The harness opens its window inactive, as a window in the background.
    still(&mut ui, &wakes, "inactive window");

    // Active: the first mark starts the shared clock.
    activate(&mut ui);
    ui.frame();
    ui.advance(BREATH / 2);
    assert_faintest(&dot(&mut ui, "mark"), diameter, color);

    // Losing the window mid-breath stops the breath: the dot returns to its
    // full colour as a colour change does, without a flash, then rests.
    deactivate(&mut ui);
    assert_faintest(&dot(&mut ui, "mark"), diameter, color);
    ui.advance(STATE_COLOR / 2);
    let returning = strength(&dot(&mut ui, "mark"), color);
    assert!(returning > TROUGH_STRENGTH && returning < 1., "{returning}");
    ui.advance(STATE_COLOR / 2);
    assert_rests(&dot(&mut ui, "mark"), diameter, color);
    asked_for_a_frame(&mut ui);
    still(&mut ui, &wakes, "deactivated");

    // Back mid-breath on the shared clock: the window left at the middle of
    // a breath, then the settle and a whole beat passed. Rather than jump into
    // the breath halfway, it rests until the next beat.
    activate(&mut ui);
    assert_rests(&dot(&mut ui, "mark"), diameter, color);
    ui.advance(ms(100));
    assert_rests(&dot(&mut ui, "mark"), diameter, color);
    let next_beat = BEAT - BREATH / 2 - STATE_COLOR - ms(100);
    ui.advance(next_beat + BREATH / 2);
    assert_faintest(&dot(&mut ui, "mark"), diameter, color);

    // Reduced motion mid-breath: the same return, a fade, then rest.
    reduce_motion(&mut ui, true);
    ui.frame();
    ui.advance(STATE_COLOR);
    asked_for_a_frame(&mut ui);
    still(&mut ui, &wakes, "reduced motion");
    reduce_motion(&mut ui, false);

    ui.update(|marks, _, cx| {
        marks.visible = false;
        cx.notify();
    });
    still(&mut ui, &wakes, "hidden by the caller");
}

#[gpui_kit::test]
fn other_states_never_move(cx: &mut TestAppContext) {
    let specs = [Activity::Waiting, Activity::Idle, Activity::Failed]
        .into_iter()
        .map(|activity| spec(activity.key(), activity).at(Place::Header))
        .collect();
    let (mut ui, wakes) = mount(cx, Options::new(200., 200.), specs);
    activate(&mut ui);
    let colors = colors(&mut ui);
    let diameter = Place::Header.diameter().as_f32();
    let before = wakes.get();
    for _ in 0..8 {
        for activity in [Activity::Waiting, Activity::Idle, Activity::Failed] {
            let paint = dot(&mut ui, activity.key());
            assert_rests(&paint, diameter, ink(activity, Place::Header, &colors));
        }
        assert!(!asked_for_a_frame(&mut ui));
        ui.advance(BEAT / 8 + ms(5));
    }
    assert_eq!(wakes.get(), before);
}

#[gpui_kit::test]
fn marks_that_start_apart_breathe_in_step(cx: &mut TestAppContext) {
    let (mut ui, _) = mount(
        cx,
        Options::new(200., 200.),
        vec![spec("first", Activity::Working)],
    );
    activate(&mut ui);
    let diameter = Place::Row.diameter().as_f32();
    let color = ink(Activity::Working, Place::Row, &colors(&mut ui));
    ui.frame();

    // A second chat starts working in the middle of a breath.
    ui.advance(BREATH / 2);
    ui.update(|marks, _, cx| {
        marks.specs.push(spec("second", Activity::Working));
        cx.notify();
    });
    assert_faintest(&dot(&mut ui, "first"), diameter, color);
    assert_rests(&dot(&mut ui, "second"), diameter, color);

    // It joins on the next beat, in step with the first.
    ui.advance(BEAT);
    assert_faintest(&dot(&mut ui, "first"), diameter, color);
    assert_faintest(&dot(&mut ui, "second"), diameter, color);
    for _ in 0..8 {
        ui.advance(BEAT / 8 + ms(7));
        let first = dot(&mut ui, "first").fill;
        assert_eq!(first, dot(&mut ui, "second").fill);
    }
}

#[gpui_kit::test]
fn a_change_of_state_fades_its_colour_even_under_reduced_motion(cx: &mut TestAppContext) {
    for reduced in [false, true] {
        let (mut ui, _) = mount(
            cx,
            Options::new(200., 200.),
            vec![spec("mark", Activity::Working)],
        );
        reduce_motion(&mut ui, reduced);
        let colors = colors(&mut ui);
        let (from, to) = (
            ink(Activity::Working, Place::Row, &colors),
            ink(Activity::Failed, Place::Row, &colors),
        );
        ui.update(|marks, _, cx| {
            marks.specs[0].activity = Activity::Failed;
            cx.notify();
        });
        assert!(same_color(dot(&mut ui, "mark").fill.unwrap(), from, 0.01));
        ui.advance(STATE_COLOR / 2);
        let midway = dot(&mut ui, "mark").fill.unwrap();
        assert!(
            !same_color(midway, from, 0.02) && !same_color(midway, to, 0.02),
            "reduced {reduced}: {midway:?}"
        );
        ui.advance(STATE_COLOR / 2);
        assert!(same_color(dot(&mut ui, "mark").fill.unwrap(), to, 0.01));
        assert!(!ui.find("mark").states.busy);
        reduce_motion(&mut ui, false);
    }
}

#[gpui_kit::test]
fn a_turn_that_ends_mid_breath_fades_into_its_new_state_without_a_flash(cx: &mut TestAppContext) {
    let (mut ui, _) = mount(
        cx,
        Options::new(200., 200.),
        vec![spec("mark", Activity::Working)],
    );
    activate(&mut ui);
    let colors = colors(&mut ui);
    let diameter = Place::Row.diameter().as_f32();
    let (working, waiting) = (
        ink(Activity::Working, Place::Row, &colors),
        ink(Activity::Waiting, Place::Row, &colors),
    );
    ui.frame();
    ui.advance(BREATH / 2);
    assert_faintest(&dot(&mut ui, "mark"), diameter, working);

    ui.update(|marks, _, cx| {
        marks.specs[0].activity = Activity::Waiting;
        cx.notify();
    });
    // The frame of the change still shows the faint dot, not a bright one.
    assert_faintest(&dot(&mut ui, "mark"), diameter, working);
    ui.advance(STATE_COLOR / 2);
    let midway = dot(&mut ui, "mark").fill.unwrap();
    assert!(midway.a > TROUGH_STRENGTH && midway.a < 1., "{midway:?}");
    assert!(!same_color(Hsla { a: 1., ..midway }, working, 0.02));
    ui.advance(STATE_COLOR / 2);
    assert_rests(&dot(&mut ui, "mark"), diameter, waiting);
    assert!(!ui.find("mark").states.busy);
}

/// A list taller than its window, scrolled by the person.
struct Scrolled;

impl Render for Scrolled {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div().size_full().child(
            div()
                .id("list")
                .w(px(100.))
                .h(px(100.))
                .overflow_y_scroll()
                .child(div().h(px(300.)))
                .child(WorkingMark::new("mark", Activity::Working))
                .child(div().h(px(300.)))
                .automation(Node::new("list", Role::List, "List")),
        )
    }
}

#[gpui_kit::test]
fn a_mark_scrolled_out_of_view_rests_and_breathes_again_when_scrolled_back(
    cx: &mut TestAppContext,
) {
    let mut ui = Harness::mount(cx, Options::new(200., 200.), |_, cx| cx.new(|_| Scrolled));
    let wakes = observe(&mut ui);
    activate(&mut ui);

    // The first frames find it outside the list's visible area.
    ui.frame();
    ui.frame();
    asked_for_a_frame(&mut ui);
    let tree = ui.frame();
    assert!(tree.expect("mark").states.clipped);
    assert!(!asked_for_a_frame(&mut ui));
    let before = wakes.get();
    ui.advance(BEAT * 2);
    ui.frame();
    assert!(!asked_for_a_frame(&mut ui));
    assert_eq!(wakes.get(), before, "nothing runs out of view");

    // Scrolled into view: the frame that shows it asks for the next one.
    ui.scroll("list", point(px(0.), px(-300.)));
    let tree = ui.frame();
    assert!(!tree.expect("mark").states.clipped);
    assert!(asked_for_a_frame(&mut ui), "it starts again on its own");
    let mut breathed = false;
    for _ in 0..(2 * BEAT.as_millis() / TICK.as_millis()) {
        ui.advance(TICK);
        if dot(&mut ui, "mark").fill.unwrap().a < 0.99 {
            breathed = true;
            break;
        }
    }
    assert!(breathed, "it breathes once back in view");
}
