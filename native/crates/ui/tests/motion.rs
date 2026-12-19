//! Motion in a window: values reach their targets on the test clock,
//! reduced motion makes spatial moves instant while fades keep their timing,
//! delayed elements stay absent until their delay has passed, and repeating
//! motion rests when the window is inactive.

use gpui_kit::base::motion::{spring as toolkit_spring, transition};
use gpui_kit::prelude::*;
use gpui_kit::{
    AnyElement, Context, IntoElement, Render, ScrollHandle, TestAppContext, VisualTestContext,
    Window, div, point, px,
};
use std::cell::Cell;
use std::rc::Rc;
use std::time::Duration;
use ui::automation::{Node, Role};
use ui::motion::scroll::ScrollMotion;
use ui::motion::{self, Appearance, Preference, delay, presence, repeat};
use ui::testkit::{Harness, Options};
use ui::{ActiveTheme as _, Automation as _};

fn ms(milliseconds: u64) -> Duration {
    Duration::from_millis(milliseconds)
}

fn reduce_motion<V: 'static>(ui: &mut Harness<V>, reduce: bool) {
    // Under the test scheduler the system is never read, so returning to
    // `System` would keep the last value: `Allow` restores motion.
    let preference = if reduce {
        Preference::Reduce
    } else {
        Preference::Allow
    };
    ui.cx().update(|cx| motion::set_preference(preference, cx));
    ui.settle();
}

/// How a moving box finds its place.
#[derive(Clone, Copy)]
enum Driver {
    /// The toolkit's spring with one of our roles, as the existing controls call it.
    ToolkitSpring,
    /// Our spring, which asks the policy itself.
    Spring,
    /// A timed move.
    Width,
}

struct Mover {
    driver: Driver,
    target: f32,
}

impl Render for Mover {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let target = px(self.target);
        let left = match self.driver {
            Driver::ToolkitSpring => toolkit_spring("mover", target, motion::glide(), window, cx),
            Driver::Spring => motion::spring("mover", target, motion::glide(), window, cx),
            Driver::Width => px(transition(
                "mover",
                self.target,
                motion::width(),
                window,
                cx,
            )),
        };
        div().size_full().relative().child(
            div()
                .absolute()
                .top(px(0.))
                .left(left)
                .size(px(20.))
                .automation(Node::new("mover", Role::Region, "Mover")),
        )
    }
}

fn mover(cx: &TestAppContext, driver: Driver) -> Harness<Mover> {
    let mut ui = Harness::mount(cx, Options::new(800., 400.), move |_, cx| {
        cx.new(|_| Mover { driver, target: 0. })
    });
    ui.frame();
    ui
}

fn left(ui: &mut Harness<Mover>) -> f32 {
    ui.find("mover").bounds.x
}

fn send_to<V: TargetView + 'static>(ui: &mut Harness<V>, target: f32) {
    ui.update(|view, _, cx| {
        view.set_target(target);
        cx.notify();
    });
    // The view renders at the instant its state changes, as in the app.
    ui.frame();
}

trait TargetView {
    fn set_target(&mut self, target: f32);
}

impl TargetView for Mover {
    fn set_target(&mut self, target: f32) {
        self.target = target;
    }
}

#[gpui_kit::test]
fn a_spring_reaches_its_target_on_the_test_clock(cx: &mut TestAppContext) {
    for driver in [Driver::ToolkitSpring, Driver::Spring] {
        let mut ui = mover(cx, driver);
        send_to(&mut ui, 300.);
        assert_eq!(left(&mut ui), 0., "the move starts where the box is");
        ui.advance(ms(60));
        let midway = left(&mut ui);
        assert!(midway > 0. && midway < 300., "{midway}");
        // Arrived, to the eye, in the glide's 240 ms; at rest soon after.
        ui.advance(ms(180));
        assert!(left(&mut ui) > 296., "{}", left(&mut ui));
        ui.advance(ms(400));
        assert_eq!(left(&mut ui), 300.);
    }
}

#[gpui_kit::test]
fn a_timed_move_reaches_its_target(cx: &mut TestAppContext) {
    let mut ui = mover(cx, Driver::Width);
    send_to(&mut ui, 200.);
    ui.advance(ms(80));
    let midway = left(&mut ui);
    assert!(midway > 0. && midway < 200., "{midway}");
    ui.advance(ms(80));
    assert_eq!(left(&mut ui), 200.);
}

#[gpui_kit::test]
fn a_redirected_spring_turns_back_from_where_it_is(cx: &mut TestAppContext) {
    let mut ui = mover(cx, Driver::Spring);
    send_to(&mut ui, 300.);
    ui.advance(ms(80));
    let at_turn = left(&mut ui);
    send_to(&mut ui, 0.);
    // No jump at the turn: it is still near where it was, and moving on for
    // a moment, since its speed carries over.
    let just_after = left(&mut ui);
    assert!(
        (just_after - at_turn).abs() < 1.,
        "{at_turn} then {just_after}"
    );
    ui.advance(ms(8));
    assert!(left(&mut ui) >= at_turn, "it reversed on the spot");
    ui.advance(ms(1000));
    assert_eq!(left(&mut ui), 0.);
}

/// D-014: the spring roles declared no reduced-motion policy. A spring moves
/// something, so under reduced motion it must adopt its target on the frame
/// the target changes, whether a control calls the toolkit's spring with our
/// role or ours.
#[gpui_kit::test]
fn under_reduced_motion_springs_and_moves_adopt_their_target_at_once(cx: &mut TestAppContext) {
    for driver in [Driver::ToolkitSpring, Driver::Spring, Driver::Width] {
        let mut ui = mover(cx, driver);
        reduce_motion(&mut ui, true);
        send_to(&mut ui, 300.);
        assert_eq!(left(&mut ui), 300.);
        // A move in flight when the setting changes lands at once too.
        reduce_motion(&mut ui, false);
        send_to(&mut ui, 0.);
        ui.advance(ms(40));
        assert!(left(&mut ui) > 0.);
        reduce_motion(&mut ui, true);
        assert_eq!(left(&mut ui), 0.);
        reduce_motion(&mut ui, false);
    }
}

#[gpui_kit::test]
fn an_explicit_preference_overrides_and_returns_to_the_system(cx: &mut TestAppContext) {
    let mut ui = mover(cx, Driver::Spring);
    let mut reduced_after = |preference| {
        ui.cx().update(|cx| {
            motion::set_preference(preference, cx);
            motion::reduced(cx)
        })
    };
    // The test scheduler never reads the system, which leaves motion on.
    assert!(!reduced_after(Preference::System));
    assert!(reduced_after(Preference::Reduce));
    assert!(!reduced_after(Preference::Allow));
    // Back to the system, which has not answered: the last value holds.
    assert!(!reduced_after(Preference::System));
    assert!(reduced_after(Preference::Reduce));
    assert!(reduced_after(Preference::System));
}

/// A window root that follows the system setting, as the app's root does.
struct Following {
    _system: gpui_kit::Subscription,
}

impl Render for Following {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div().size_full()
    }
}

#[gpui_kit::test]
fn reading_the_system_again_on_activation_keeps_an_explicit_choice(cx: &mut TestAppContext) {
    let mut ui = Harness::mount(cx, Options::new(200., 200.), |window, cx| {
        cx.new(|cx| Following {
            _system: motion::follow_system(window, cx),
        })
    });
    ui.cx()
        .update(|cx| motion::set_preference(Preference::Reduce, cx));
    let window = ui.window();
    for _ in 0..2 {
        ui.cx()
            .update_window(window, |_, window, _| window.activate_window())
            .unwrap();
        ui.settle();
        VisualTestContext::from_window(window, ui.cx()).deactivate_window();
    }
    assert!(ui.cx().update(|cx| motion::reduced(cx)));
}

/// An overlay card shown with a presence.
struct Overlay {
    open: bool,
    appearance: Appearance,
}

impl TargetView for Overlay {
    fn set_target(&mut self, target: f32) {
        self.open = target > 0.;
    }
}

impl Render for Overlay {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let frame = presence("card", self.open, &self.appearance, window, cx);
        let surface = cx.theme().colors.overlay;
        div().size_full().relative().when(frame.is_drawn(), |root| {
            root.child(
                div()
                    .absolute()
                    .top(px(100.) + frame.offset.y)
                    .left(px(100.) + frame.offset.x)
                    .size(px(80.))
                    .bg(surface)
                    .opacity(frame.opacity)
                    .automation(Node::new("card", Role::Card, "Card")),
            )
        })
    }
}

fn overlay(cx: &TestAppContext, appearance: Appearance) -> Harness<Overlay> {
    let mut ui = Harness::mount(cx, Options::new(400., 400.), move |_, cx| {
        cx.new(|_| Overlay {
            open: false,
            appearance,
        })
    });
    ui.frame();
    ui
}

/// The opacity the card's own fill was painted with.
fn card_alpha(ui: &mut Harness<Overlay>) -> f32 {
    let bounds = ui.find("card").bounds;
    let near = |a: f32, b: f32| (a - b).abs() < 0.5;
    ui.paint()
        .iter()
        .find(|paint| {
            near(paint.bounds.x, bounds.x)
                && near(paint.bounds.y, bounds.y)
                && near(paint.bounds.width, bounds.width)
                && near(paint.bounds.height, bounds.height)
        })
        .and_then(|paint| paint.fill)
        .map(|fill| fill.a)
        .expect("the card paints its fill")
}

#[gpui_kit::test]
fn an_overlay_enters_moves_into_place_and_leaves_after_its_exit(cx: &mut TestAppContext) {
    let mut ui = overlay(cx, Appearance::menu());
    assert!(!ui.frame().contains("card"));
    send_to(&mut ui, 1.);
    let first = ui.find("card").bounds.y;
    assert_eq!(first, 96., "it starts 4 px toward its anchor");
    ui.advance(ms(60));
    let midway = ui.find("card").bounds.y;
    assert!(midway > 96. && midway < 100., "{midway}");
    let alpha = card_alpha(&mut ui);
    assert!(alpha > 0.3 && alpha < 1., "{alpha}");
    ui.advance(ms(60));
    assert_eq!(ui.find("card").bounds.y, 100.);
    assert_eq!(card_alpha(&mut ui), 1.);

    send_to(&mut ui, 0.);
    ui.advance(ms(100));
    assert!(ui.frame().contains("card"), "still drawn while it leaves");
    ui.advance(ms(20));
    assert!(!ui.frame().contains("card"));
}

#[gpui_kit::test]
fn under_reduced_motion_an_overlay_fades_in_place(cx: &mut TestAppContext) {
    let mut ui = overlay(cx, Appearance::dialog());
    reduce_motion(&mut ui, true);
    send_to(&mut ui, 1.);
    assert_eq!(ui.find("card").bounds.y, 100., "no rise");
    ui.advance(ms(100));
    assert_eq!(ui.find("card").bounds.y, 100.);
    let alpha = card_alpha(&mut ui);
    assert!(
        alpha > 0.3 && alpha < 1.,
        "the fade keeps its timing: {alpha}"
    );
    ui.advance(ms(100));
    assert_eq!(card_alpha(&mut ui), 1.);
    send_to(&mut ui, 0.);
    ui.advance(ms(100));
    assert_eq!(ui.find("card").bounds.y, 100., "no fall either");
    ui.advance(ms(100));
    assert!(!ui.frame().contains("card"));
}

/// A loader that only shows once its delay has passed.
struct Loading {
    loading: bool,
    notified: Rc<Cell<usize>>,
}

impl TargetView for Loading {
    fn set_target(&mut self, target: f32) {
        self.loading = target > 0.;
    }
}

impl Render for Loading {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let shows = delay::appear_after("loader", self.loading, delay::LOADER, window, cx);
        div().size_full().when(shows, |root| {
            root.child(
                div()
                    .size(px(20.))
                    .automation(Node::new("loader", Role::Status, "Loading")),
            )
        })
    }
}

fn loading(cx: &TestAppContext) -> Harness<Loading> {
    let notified = Rc::new(Cell::new(0));
    let mut ui = Harness::mount(cx, Options::new(400., 400.), {
        let notified = notified.clone();
        move |_, cx| {
            cx.new(|_| Loading {
                loading: false,
                notified,
            })
        }
    });
    // Counts the notifications the view receives, to see it woken.
    let view = ui.view().clone();
    ui.cx().update(|cx| {
        cx.observe(&view, move |_, _| notified.set(notified.get() + 1))
            .detach()
    });
    ui.frame();
    ui
}

#[gpui_kit::test]
fn a_delayed_element_is_absent_until_its_delay_has_passed(cx: &mut TestAppContext) {
    let mut ui = loading(cx);
    send_to(&mut ui, 1.);
    assert!(!ui.frame().contains("loader"));
    let notified = ui.read(|view, _| view.notified.clone());
    let before = notified.get();
    ui.advance(ms(199));
    assert!(!ui.frame().contains("loader"));
    assert_eq!(notified.get(), before, "nothing redraws while it waits");
    ui.advance(ms(1));
    assert!(
        notified.get() > before,
        "the view is woken when the delay ends"
    );
    assert!(ui.frame().contains("loader"));
}

#[gpui_kit::test]
fn a_wait_shorter_than_the_delay_shows_nothing(cx: &mut TestAppContext) {
    let mut ui = loading(cx);
    send_to(&mut ui, 1.);
    ui.advance(ms(150));
    send_to(&mut ui, 0.);
    ui.advance(ms(500));
    assert!(!ui.frame().contains("loader"));
    // A new wait starts from zero.
    send_to(&mut ui, 1.);
    ui.advance(ms(150));
    assert!(!ui.frame().contains("loader"));
    ui.advance(ms(50));
    assert!(ui.frame().contains("loader"));
}

#[gpui_kit::test]
fn a_delay_holds_under_reduced_motion(cx: &mut TestAppContext) {
    let mut ui = loading(cx);
    reduce_motion(&mut ui, true);
    send_to(&mut ui, 1.);
    ui.advance(ms(100));
    assert!(!ui.frame().contains("loader"));
    ui.advance(ms(100));
    assert!(ui.frame().contains("loader"));
}

/// A row that preloads once the pointer has rested on it.
struct Preloading {
    pending: delay::Pending,
    preloaded: usize,
}

impl Render for Preloading {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        div().size_full().child(
            div()
                .id("row")
                .w(px(200.))
                .h(px(28.))
                .on_hover(cx.listener(|view, hovered: &bool, _, cx| {
                    if *hovered {
                        view.pending
                            .schedule(delay::HOVER_PRELOAD, cx, |view, _| view.preloaded += 1);
                    } else {
                        view.pending.cancel();
                    }
                }))
                .automation(Node::new("row", Role::Row, "Row")),
        )
    }
}

#[gpui_kit::test]
fn a_hover_preload_waits_for_the_pointer_to_settle(cx: &mut TestAppContext) {
    let mut ui = Harness::mount(cx, Options::new(400., 400.), |_, cx| {
        cx.new(|_| Preloading {
            pending: delay::Pending::default(),
            preloaded: 0,
        })
    });
    ui.hover("row");
    ui.advance(ms(49));
    assert_eq!(ui.read(|view, _| view.preloaded), 0);
    ui.advance(ms(1));
    assert_eq!(ui.read(|view, _| view.preloaded), 1);

    // Passing over the row starts nothing.
    ui.hover(point(px(300.), px(300.)));
    ui.hover("row");
    ui.advance(ms(30));
    ui.hover(point(px(300.), px(300.)));
    ui.advance(ms(200));
    assert_eq!(ui.read(|view, _| view.preloaded), 1);
}

/// A disclosure body on the measured reveal.
struct Disclosure {
    open: bool,
}

impl TargetView for Disclosure {
    fn set_target(&mut self, target: f32) {
        self.open = target > 0.;
    }
}

impl Render for Disclosure {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let body = motion::reveal("body", self.open, window, cx, |_, _| -> AnyElement {
            div().h(px(120.)).w_full().into_any_element()
        });
        div()
            .w(px(300.))
            .flex()
            .flex_col()
            .children(body.map(|body| {
                div()
                    .w_full()
                    .child(body)
                    .automation(Node::new("body", Role::Region, "Body"))
            }))
    }
}

fn disclosure(cx: &TestAppContext) -> Harness<Disclosure> {
    let mut ui = Harness::mount(cx, Options::new(400., 400.), |_, cx| {
        cx.new(|_| Disclosure { open: false })
    });
    ui.frame();
    ui
}

#[gpui_kit::test]
fn a_reveal_opens_to_its_measured_height_and_closes_to_nothing(cx: &mut TestAppContext) {
    let mut ui = disclosure(cx);
    assert!(!ui.frame().contains("body"));
    send_to(&mut ui, 1.);
    assert_eq!(
        ui.find("body").bounds.height,
        0.,
        "measured before it opens"
    );
    ui.advance(ms(100));
    let opening = ui.find("body").bounds.height;
    assert!(opening > 0. && opening < 120., "{opening}");
    ui.advance(ms(1000));
    assert_eq!(ui.find("body").bounds.height, 120.);

    send_to(&mut ui, 0.);
    ui.advance(ms(100));
    let closing = ui.find("body").bounds.height;
    assert!(closing > 0. && closing < 120., "{closing}");
    ui.advance(ms(1000));
    assert!(!ui.frame().contains("body"));
}

#[gpui_kit::test]
fn a_reveal_open_on_its_first_frame_takes_its_height_at_once(cx: &mut TestAppContext) {
    // MOT-04: a first build never moves, only a toggle does.
    let mut ui = Harness::mount(cx, Options::new(400., 400.), |_, cx| {
        cx.new(|_| Disclosure { open: true })
    });
    assert_eq!(ui.find("body").bounds.height, 120.);
    // Resting open, it is measured, so a close starts from its height.
    send_to(&mut ui, 0.);
    ui.advance(ms(100));
    let closing = ui.find("body").bounds.height;
    assert!(closing > 0. && closing < 120., "{closing}");
    ui.advance(ms(1000));
    assert!(!ui.frame().contains("body"));
    // Opened again, it is measured before it moves, and opens from nothing.
    send_to(&mut ui, 1.);
    assert_eq!(ui.find("body").bounds.height, 0.);
    ui.advance(ms(1000));
    assert_eq!(ui.find("body").bounds.height, 120.);
}

#[gpui_kit::test]
fn under_reduced_motion_a_reveal_opens_and_closes_at_once(cx: &mut TestAppContext) {
    let mut ui = disclosure(cx);
    reduce_motion(&mut ui, true);
    send_to(&mut ui, 1.);
    assert_eq!(ui.find("body").bounds.height, 120.);
    send_to(&mut ui, 0.);
    assert!(!ui.frame().contains("body"));
}

/// A scrolled column with a glide to a position.
struct Column {
    handle: ScrollHandle,
    motion: ScrollMotion,
}

impl Render for Column {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        self.motion.drive(&self.handle, window, cx);
        div()
            .id("column")
            .w(px(300.))
            .h(px(400.))
            .overflow_y_scroll()
            .track_scroll(&self.handle)
            .child(div().w_full().h(px(6000.)))
            .automation(Node::new("column", Role::Region, "Column"))
    }
}

fn column(cx: &TestAppContext) -> Harness<Column> {
    let mut ui = Harness::mount(cx, Options::new(400., 400.), |_, cx| {
        cx.new(|_| Column {
            handle: ScrollHandle::new(),
            motion: ScrollMotion::default(),
        })
    });
    ui.frame();
    ui
}

fn scroll_to(ui: &mut Harness<Column>, y: f32) {
    ui.update(|view, _, cx| {
        view.motion
            .scroll_to(&view.handle, point(px(0.), px(y)), cx);
        cx.notify();
    });
}

fn offset(ui: &mut Harness<Column>) -> f32 {
    ui.frame();
    ui.read(|view, _| view.handle.offset().y.as_f32())
}

#[gpui_kit::test]
fn a_scroll_of_a_few_screens_glides_there(cx: &mut TestAppContext) {
    let mut ui = column(cx);
    scroll_to(&mut ui, -800.);
    assert_eq!(offset(&mut ui), 0.);
    ui.advance(ms(100));
    let midway = offset(&mut ui);
    assert!(midway < 0. && midway > -800., "{midway}");
    ui.advance(ms(150));
    assert_eq!(offset(&mut ui), -800.);
    assert!(!ui.read(|view, _| view.motion.is_running()));
}

#[gpui_kit::test]
fn a_far_scroll_and_a_reduced_one_jump(cx: &mut TestAppContext) {
    let mut ui = column(cx);
    scroll_to(&mut ui, -4000.);
    assert_eq!(offset(&mut ui), -4000.);
    reduce_motion(&mut ui, true);
    scroll_to(&mut ui, -3600.);
    assert_eq!(offset(&mut ui), -3600.);
}

#[gpui_kit::test]
fn the_person_scrolling_takes_over_from_a_glide(cx: &mut TestAppContext) {
    let mut ui = column(cx);
    scroll_to(&mut ui, -800.);
    offset(&mut ui);
    ui.advance(ms(50));
    offset(&mut ui);
    ui.scroll("column", point(px(0.), px(40.)));
    let taken_over = offset(&mut ui);
    ui.advance(ms(500));
    assert_eq!(offset(&mut ui), taken_over);
    assert!(!ui.read(|view, _| view.motion.is_running()));
}

/// A repeating motion that records its phase.
struct Breathing {
    phase: Rc<Cell<Option<f32>>>,
}

impl Render for Breathing {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let runs = repeat::runs(motion::Effect::Repeat, true, window, cx);
        self.phase
            .set(repeat::cycle("mark", ms(1600), runs, window, cx));
        div().size(px(10.))
    }
}

#[gpui_kit::test]
fn repeating_motion_rests_when_the_window_is_inactive_or_motion_reduced(cx: &mut TestAppContext) {
    let phase = Rc::new(Cell::new(None));
    let mut ui = Harness::mount(cx, Options::new(200., 200.), {
        let phase = phase.clone();
        move |_, cx| cx.new(|_| Breathing { phase })
    });
    let window = ui.window();
    // The harness opens its window without activating it, like a window
    // opened in the background: repeating motion rests there.
    ui.frame();
    assert_eq!(phase.get(), None);
    ui.cx()
        .update_window(window, |_, window, _| window.activate_window())
        .unwrap();
    ui.settle();
    ui.frame();
    assert_eq!(phase.get(), Some(0.));
    ui.advance(ms(400));
    ui.frame();
    let running = phase.get().expect("it runs in an active window");
    assert!((running - 0.25).abs() < 1e-3, "{running}");

    VisualTestContext::from_window(window, ui.cx()).deactivate_window();
    ui.frame();
    assert_eq!(phase.get(), None, "an inactive window rests");

    ui.cx()
        .update_window(window, |_, window, _| window.activate_window())
        .unwrap();
    ui.settle();
    ui.frame();
    assert_eq!(phase.get(), Some(0.), "it starts its cycle again");

    reduce_motion(&mut ui, true);
    ui.frame();
    assert_eq!(phase.get(), None, "reduced motion rests");
}

/// A box whose content's height changes, for a named reason or not.
struct Grower {
    key: u64,
    height: f32,
}

impl Render for Grower {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let content = div().h(px(self.height)).w_full().into_any_element();
        let body = motion::grow("grower", self.key, window, cx, content);
        div()
            .w(px(300.))
            .flex()
            .flex_col()
            .child(div().w_full().child(body).automation(Node::new(
                "grower",
                Role::Region,
                "Grower",
            )))
    }
}

fn grower(cx: &TestAppContext) -> Harness<Grower> {
    let mut ui = Harness::mount(cx, Options::new(400., 600.), |_, cx| {
        cx.new(|_| Grower {
            key: 0,
            height: 100.,
        })
    });
    ui.frame();
    ui
}

fn change(ui: &mut Harness<Grower>, key: u64, height: f32) {
    ui.update(|view, _, cx| {
        view.key = key;
        view.height = height;
        cx.notify();
    });
}

#[gpui_kit::test]
fn a_growth_for_a_named_reason_follows_its_content_on_the_spring(cx: &mut TestAppContext) {
    let mut ui = grower(cx);
    // The first height is taken at once.
    assert_eq!(ui.find("grower").bounds.height, 100.);
    change(&mut ui, 1, 300.);
    // Measured on the frame it changes, where it still shows its height.
    assert_eq!(ui.find("grower").bounds.height, 100.);
    ui.advance(ms(80));
    let moving = ui.find("grower").bounds.height;
    assert!(moving > 100. && moving < 300., "{moving}");
    ui.advance(ms(1000));
    assert_eq!(ui.find("grower").bounds.height, 300.);
    // And back down, from where it is.
    change(&mut ui, 2, 150.);
    ui.frame();
    ui.advance(ms(80));
    let shrinking = ui.find("grower").bounds.height;
    assert!(shrinking > 150. && shrinking < 300., "{shrinking}");
    ui.advance(ms(1000));
    assert_eq!(ui.find("grower").bounds.height, 150.);
}

#[gpui_kit::test]
fn a_height_that_changes_with_the_same_key_follows_at_once(cx: &mut TestAppContext) {
    // A window that resizes reflows the text: nothing named changed.
    let mut ui = grower(cx);
    change(&mut ui, 0, 240.);
    assert_eq!(ui.find("grower").bounds.height, 240.);
}

#[gpui_kit::test]
fn under_reduced_motion_a_growth_lands_at_once(cx: &mut TestAppContext) {
    let mut ui = grower(cx);
    reduce_motion(&mut ui, true);
    change(&mut ui, 1, 300.);
    ui.frame();
    assert_eq!(ui.find("grower").bounds.height, 300.);
}
