//! The undo pill in a window: where it stands (over the composer, or above
//! the window's bottom), its dwell on the test clock, what holds it, undo,
//! timeout and replacement, its motion, and its dark colours in both
//! schemes.

use gpui_kit::prelude::*;
use gpui_kit::{
    Context, Entity, IntoElement, Render, TestAppContext, VisualTestContext, Window, div, point, px,
};
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::time::Duration;
use ui::automation::Role;
use ui::motion::{self, Preference};
use ui::testkit::{Harness, Options, same_color};
use ui::undo_pill::{self, PillAction, PillEnd, PillEvent, Pills};
use ui::{Anchor, Colors, Scheme, UndoPill, UndoPillHost};

fn ms(milliseconds: u64) -> Duration {
    Duration::from_millis(milliseconds)
}

const WINDOW: (f32, f32) = (1200., 800.);

/// A window with a composer at the bottom of a pane, or none.
struct Host {
    composer: Option<Anchor>,
}

impl Render for Host {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        let pill = match &self.composer {
            Some(composer) => UndoPillHost::new().over(composer),
            None => UndoPillHost::new(),
        };
        div()
            .size_full()
            .relative()
            .children(self.composer.as_ref().map(|composer| {
                div()
                    .absolute()
                    .left(px(300.))
                    .top(px(640.))
                    .w(px(600.))
                    .h(px(90.))
                    .child(composer.measure())
            }))
            .child(pill)
    }
}

fn mount(cx: &TestAppContext, scheme: Scheme, composer: bool) -> Harness<Host> {
    let mut ui = Harness::mount(
        cx,
        Options::new(WINDOW.0, WINDOW.1).scheme(scheme),
        move |_, cx| {
            cx.new(|_| Host {
                composer: composer.then(Anchor::new),
            })
        },
    );
    activate(&mut ui);
    ui.frame();
    ui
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

fn show<V: 'static>(ui: &mut Harness<V>, pill: UndoPill) {
    ui.cx().update(|cx| undo_pill::show(pill, cx));
    ui.frame();
}

fn store<V: 'static>(ui: &mut Harness<V>) -> Entity<Pills> {
    ui.cx().update(Pills::global)
}

type Events = Rc<RefCell<Vec<PillEvent>>>;

fn record<V: 'static>(ui: &mut Harness<V>) -> Events {
    let events = Events::default();
    let sink = events.clone();
    let store = store(ui);
    ui.cx().update(|cx| {
        cx.subscribe(&store, move |_, event: &PillEvent, _| {
            sink.borrow_mut().push(event.clone())
        })
        .detach()
    });
    events
}

fn shows<V: 'static>(ui: &mut Harness<V>) -> bool {
    ui.frame().contains("undo-pill")
}

type Ends = Rc<RefCell<Vec<PillEnd>>>;

fn deleted(ends: &Ends, undone: &Rc<Cell<bool>>) -> UndoPill {
    let (ends, undone) = (ends.clone(), undone.clone());
    UndoPill::new("Chat deleted")
        .undo(move |_, _| undone.set(true))
        .on_end(move |end, _| ends.borrow_mut().push(end))
}

#[gpui_kit::test]
fn it_stands_centred_ten_above_the_composer(cx: &mut TestAppContext) {
    let mut ui = mount(cx, Scheme::Dark, true);
    show(&mut ui, UndoPill::new("Chat deleted").undo(|_, _| {}));
    ui.advance(ms(400));
    let tree = ui.frame();
    let pill = tree.expect("undo-pill");
    assert_eq!(
        (pill.role, pill.label.as_ref()),
        (Role::Alert, "Chat deleted")
    );
    assert_eq!(pill.bounds.y + pill.bounds.height, 640. - 10.);
    assert!((pill.bounds.x + pill.bounds.width / 2. - 600.).abs() < 0.01);
    // PRM-53: at least 36, edge included; an action's 28, 4 around it and
    // the edge make 38.
    assert_eq!(pill.bounds.height, 38.);
    let undo = tree.expect("undo-pill.undo");
    assert_eq!((undo.role, undo.label.as_ref()), (Role::Button, "Undo"));
    assert_eq!(undo.bounds.height, 28.);
    assert_eq!(undo.parent.as_deref(), Some("undo-pill"));
    // 4 from the pill's end, inside its 1 px edge.
    assert_eq!(
        undo.bounds.x + undo.bounds.width,
        pill.bounds.x + pill.bounds.width - 1. - 4.
    );
}

#[gpui_kit::test]
fn without_a_composer_it_stands_twenty_above_the_bottom(cx: &mut TestAppContext) {
    let mut ui = mount(cx, Scheme::Dark, false);
    show(&mut ui, UndoPill::new("Connection removed"));
    ui.advance(ms(400));
    let pill = ui.find("undo-pill");
    assert_eq!(pill.bounds.y + pill.bounds.height, WINDOW.1 - 20.);
    assert!((pill.bounds.x + pill.bounds.width / 2. - WINDOW.0 / 2.).abs() < 0.01);
    assert_eq!(
        pill.bounds.height, 36.,
        "without an action, its least height"
    );
}

#[gpui_kit::test]
fn a_long_message_ends_in_an_ellipsis_within_the_composer(cx: &mut TestAppContext) {
    let mut ui = mount(cx, Scheme::Dark, true);
    show(
        &mut ui,
        UndoPill::new("A message far too long to fit over a composer of six hundred pixels, which goes on and on")
            .undo(|_, _| {}),
    );
    ui.advance(ms(400));
    let pill = ui.find("undo-pill");
    assert!(pill.bounds.width <= 600., "{}", pill.bounds.width);
    assert!(
        ui.frame().contains("undo-pill.undo"),
        "the action keeps its place"
    );
}

#[gpui_kit::test]
fn it_stays_two_and_a_half_seconds_then_ends_by_timeout(cx: &mut TestAppContext) {
    let mut ui = mount(cx, Scheme::Dark, true);
    let events = record(&mut ui);
    let (ends, undone) = (Ends::default(), Rc::new(Cell::new(false)));
    show(&mut ui, deleted(&ends, &undone));
    ui.advance(ms(2499));
    assert!(shows(&mut ui));
    ui.advance(ms(1));
    assert!(!shows(&mut ui), "a leaving pill has no node");
    assert_eq!(*ends.borrow(), [PillEnd::Timeout]);
    assert!(!undone.get());
    let state = ui.cx().update(|cx| Pills::global(cx).read(cx).state(cx));
    assert!(
        state.is_some_and(|state| state.leaving),
        "drawn while it leaves"
    );
    ui.advance(ms(200));
    let state = ui.cx().update(|cx| Pills::global(cx).read(cx).state(cx));
    assert_eq!(state, None);
    assert_eq!(
        *events.borrow(),
        [
            PillEvent::Shown {
                message: "Chat deleted".into()
            },
            PillEvent::Ended {
                message: "Chat deleted".into(),
                reason: PillEnd::Timeout
            },
        ]
    );
}

#[gpui_kit::test]
fn undo_ends_the_pill_then_runs(cx: &mut TestAppContext) {
    let mut ui = mount(cx, Scheme::Dark, true);
    let events = record(&mut ui);
    let (ends, undone) = (Ends::default(), Rc::new(Cell::new(false)));
    show(&mut ui, deleted(&ends, &undone));
    ui.advance(ms(300));
    ui.hover("undo-pill.undo");
    assert!(ui.find("undo-pill.undo").states.hovered);
    ui.click("undo-pill.undo");
    assert!(undone.get());
    assert!(!shows(&mut ui));
    assert_eq!(*ends.borrow(), [PillEnd::Action]);
    assert_eq!(
        events.borrow()[1..],
        [
            PillEvent::Acted {
                message: "Chat deleted".into(),
                action: "Undo".into()
            },
            PillEvent::Ended {
                message: "Chat deleted".into(),
                reason: PillEnd::Action
            },
        ]
    );
    // Nothing more happens when its dwell would have run out.
    ui.advance(ms(5000));
    assert_eq!(*ends.borrow(), [PillEnd::Action]);
}

#[gpui_kit::test]
fn an_action_that_keeps_the_pill_runs_and_the_pill_stays(cx: &mut TestAppContext) {
    let mut ui = mount(cx, Scheme::Dark, true);
    let tries = Rc::new(Cell::new(0));
    let count = tries.clone();
    show(
        &mut ui,
        UndoPill::new("Answer not sent")
            .action(PillAction::new("Retry", move |_, _| count.set(count.get() + 1)).keep_open())
            .dwell(ms(6000)),
    );
    ui.advance(ms(300));
    ui.click("undo-pill.retry");
    assert_eq!(tries.get(), 1);
    assert!(shows(&mut ui));
}

#[gpui_kit::test]
fn a_new_pill_replaces_the_old_at_once(cx: &mut TestAppContext) {
    let mut ui = mount(cx, Scheme::Dark, true);
    let (ends, undone) = (Ends::default(), Rc::new(Cell::new(false)));
    show(&mut ui, deleted(&ends, &undone));
    ui.advance(ms(1000));
    show(&mut ui, UndoPill::new("Marked done").undo(|_, _| {}));
    assert_eq!(*ends.borrow(), [PillEnd::Replaced]);
    let tree = ui.frame();
    assert_eq!(tree.expect("undo-pill").label, "Marked done");
    // The new one enters afresh, 16 px low, and has its whole dwell.
    let pill = tree.expect("undo-pill");
    assert_eq!(pill.bounds.y + pill.bounds.height, 640. - 10. + 16.);
    ui.advance(ms(2499));
    assert!(shows(&mut ui));
    ui.advance(ms(1));
    assert!(!shows(&mut ui));
}

#[gpui_kit::test]
fn the_pointer_holds_it_and_leaving_resumes(cx: &mut TestAppContext) {
    let mut ui = mount(cx, Scheme::Dark, true);
    let (ends, undone) = (Ends::default(), Rc::new(Cell::new(false)));
    show(&mut ui, deleted(&ends, &undone));
    ui.advance(ms(500));
    ui.hover("undo-pill");
    assert!(ui.find("undo-pill").states.hovered);
    ui.advance(ms(30_000));
    assert!(shows(&mut ui), "held under the pointer");
    ui.hover(point(px(10.), px(10.)));
    ui.frame();
    ui.advance(ms(1999));
    assert!(shows(&mut ui));
    ui.advance(ms(1));
    assert!(!shows(&mut ui));
    assert_eq!(*ends.borrow(), [PillEnd::Timeout]);
}

#[gpui_kit::test]
fn an_inactive_window_holds_it(cx: &mut TestAppContext) {
    let mut ui = mount(cx, Scheme::Dark, true);
    show(&mut ui, UndoPill::new("Snoozed").undo(|_, _| {}));
    ui.advance(ms(500));
    deactivate(&mut ui);
    ui.frame();
    ui.advance(ms(30_000));
    assert!(shows(&mut ui));
    activate(&mut ui);
    ui.frame();
    ui.advance(ms(2000));
    assert!(!shows(&mut ui));
}

#[gpui_kit::test]
fn a_sticky_pill_stays_until_it_ends_otherwise(cx: &mut TestAppContext) {
    let mut ui = mount(cx, Scheme::Dark, true);
    let (ends, undone) = (Ends::default(), Rc::new(Cell::new(false)));
    show(&mut ui, deleted(&ends, &undone).sticky());
    ui.advance(ms(60_000));
    assert!(shows(&mut ui));
    assert!(ui.cx().update(undo_pill::dismiss));
    assert!(!shows(&mut ui));
    assert_eq!(*ends.borrow(), [PillEnd::Dismissed]);
}

#[gpui_kit::test]
fn it_rises_sixteen_into_place_and_leaves_the_same_way(cx: &mut TestAppContext) {
    let mut ui = mount(cx, Scheme::Dark, true);
    show(&mut ui, UndoPill::new("Chat deleted").undo(|_, _| {}));
    let bottom = |ui: &mut Harness<Host>| {
        let pill = ui.find("undo-pill");
        pill.bounds.y + pill.bounds.height
    };
    assert_eq!(bottom(&mut ui), 630. + 16.);
    ui.advance(ms(110));
    let midway = bottom(&mut ui);
    assert!(midway > 630. && midway < 646., "{midway}");
    ui.advance(ms(110));
    assert_eq!(bottom(&mut ui), 630.);
}

#[gpui_kit::test]
fn under_reduced_motion_it_fades_in_place(cx: &mut TestAppContext) {
    let mut ui = mount(cx, Scheme::Dark, true);
    ui.cx()
        .update(|cx| motion::set_preference(Preference::Reduce, cx));
    show(&mut ui, UndoPill::new("Chat deleted").undo(|_, _| {}));
    let pill = ui.find("undo-pill");
    assert_eq!(pill.bounds.y + pill.bounds.height, 630., "no rise");
    ui.advance(ms(100));
    let pill = ui.find("undo-pill");
    let alpha = ui
        .paint()
        .into_iter()
        .filter(|paint| paint.bounds == pill.bounds)
        .find_map(|paint| paint.fill)
        .map(|fill| fill.a)
        .unwrap();
    assert!(
        alpha > 0. && alpha < 1.,
        "the fade keeps its timing: {alpha}"
    );
    ui.cx()
        .update(|cx| motion::set_preference(Preference::Allow, cx));
}

/// The pill is dark in both schemes (PRM-53).
fn paints_dark(cx: &TestAppContext, scheme: Scheme) {
    let mut ui = mount(cx, scheme, true);
    show(&mut ui, UndoPill::new("Chat deleted").undo(|_, _| {}));
    ui.advance(ms(400));
    let dark = Colors::dark();
    let pill = ui.find("undo-pill");
    let paints = ui.paint();
    let capsule = paints
        .iter()
        .filter(|paint| paint.bounds == pill.bounds)
        .find_map(|paint| paint.fill.filter(|fill| fill.a > 0.))
        .expect("the capsule's fill");
    assert!(same_color(capsule, dark.surface, 0.004), "{scheme:?}");
    let undo = ui.find("undo-pill.undo");
    let plate = paints
        .iter()
        .filter(|paint| paint.bounds == undo.bounds)
        .find_map(|paint| paint.fill.filter(|fill| fill.a > 0.))
        .expect("the action's plate");
    // The reference's #3a3a3f, opaque.
    let reference = gpui_kit::Rgba {
        r: 58. / 255.,
        g: 58. / 255.,
        b: 63. / 255.,
        a: 1.,
    };
    assert!(same_color(plate, reference, 1.5 / 255.), "{scheme:?}");
}

#[gpui_kit::test]
fn it_is_dark_in_the_dark_scheme(cx: &mut TestAppContext) {
    paints_dark(cx, Scheme::Dark);
}

#[gpui_kit::test]
fn it_is_dark_in_the_light_scheme(cx: &mut TestAppContext) {
    paints_dark(cx, Scheme::Light);
}

#[gpui_kit::test]
fn a_pill_shown_outside_any_view_wakes_the_window(cx: &mut TestAppContext) {
    let mut ui = mount(cx, Scheme::Dark, true);
    let wakes = Rc::new(Cell::new(0));
    let (view, counter) = (ui.view().clone(), wakes.clone());
    ui.cx().update(|cx| {
        cx.observe(&view, move |_, _| counter.set(counter.get() + 1))
            .detach()
    });
    ui.cx()
        .update(|cx| undo_pill::show(UndoPill::new("Chat deleted"), cx));
    ui.settle();
    assert!(wakes.get() >= 1, "showing it woke the window");
    ui.frame();
    ui.advance(ms(500));
    let before = wakes.get();
    ui.advance(ms(2000));
    assert!(wakes.get() > before, "the end of its dwell woke the window");
}
