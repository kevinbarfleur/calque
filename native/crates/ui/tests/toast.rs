//! Toasts in a window, driven as a person would: where they stand, how long
//! they stay on the test clock, what holds them (the pointer, the keyboard,
//! an inactive window), how they stack, and what closing, the action and the
//! body do, with the events the control surface streams.

use gpui_kit::prelude::*;
use gpui_kit::{
    Context, Entity, IntoElement, Render, TestAppContext, VisualTestContext, Window, div, point, px,
};
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::time::Duration;
use ui::automation::{Rect, Role};
use ui::motion::{self, Preference};
use ui::testkit::{Harness, Options, Paint, same_color};
use ui::toast::{self, Place, ToastEnd, ToastEvent, ToastState, Toasts};
use ui::{ActiveTheme as _, Button, Elevation, Scheme, Status, Toast, ToastKind, ToastStack};

fn ms(milliseconds: u64) -> Duration {
    Duration::from_millis(milliseconds)
}

const WINDOW: (f32, f32) = (1280., 800.);

/// A window with a button to type from and the stack.
struct Host;

impl Render for Host {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div()
            .size_full()
            .p(px(40.))
            .child(Button::new("host.before", "Before"))
            .child(ToastStack::new())
    }
}

fn mount(cx: &TestAppContext, scheme: Scheme) -> Harness<Host> {
    let mut ui = Harness::mount(
        cx,
        Options::new(WINDOW.0, WINDOW.1).scheme(scheme),
        |_, cx| cx.new(|_| Host),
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

fn reduce_motion<V: 'static>(ui: &mut Harness<V>, reduce: bool) {
    let preference = if reduce {
        Preference::Reduce
    } else {
        Preference::Allow
    };
    ui.cx().update(|cx| motion::set_preference(preference, cx));
    ui.settle();
}

fn raise<V: 'static>(ui: &mut Harness<V>, toast: Toast) -> String {
    let id = ui.cx().update(|cx| toast::show(toast, cx));
    ui.frame();
    id.to_string()
}

fn store<V: 'static>(ui: &mut Harness<V>) -> Entity<Toasts> {
    ui.cx().update(Toasts::global)
}

fn list<V: 'static>(ui: &mut Harness<V>) -> Vec<ToastState> {
    let store = store(ui);
    ui.cx().update(|cx| store.read(cx).list(cx))
}

fn held<V: 'static>(ui: &mut Harness<V>) -> bool {
    let store = store(ui);
    ui.cx().update(|cx| store.read(cx).is_held())
}

type Events = Rc<RefCell<Vec<ToastEvent>>>;

fn record<V: 'static>(ui: &mut Harness<V>) -> Events {
    let events = Events::default();
    let sink = events.clone();
    let store = store(ui);
    ui.cx().update(|cx| {
        cx.subscribe(&store, move |_, event: &ToastEvent, _| {
            sink.borrow_mut().push(event.clone())
        })
        .detach()
    });
    events
}

fn ended(id: &str, reason: ToastEnd) -> ToastEvent {
    ToastEvent::Ended {
        id: id.to_string().into(),
        reason,
    }
}

fn shows<V: 'static>(ui: &mut Harness<V>, id: &str) -> bool {
    ui.frame().contains(&format!("toast.{id}"))
}

#[gpui_kit::test]
fn a_toast_stands_at_the_top_right_and_names_itself(cx: &mut TestAppContext) {
    let mut ui = mount(cx, Scheme::Dark);
    let id = raise(
        &mut ui,
        Toast::error("Could not save")
            .description("The disk is full")
            .caption("from build"),
    );
    assert_eq!(id, "1", "ids count from one");
    ui.advance(ms(400));
    let tree = ui.frame();
    let stack = tree.expect("toasts");
    assert_eq!(
        (stack.role, stack.label.as_ref()),
        (Role::Region, "Notifications")
    );
    let card = tree.expect("toast.1");
    assert_eq!(card.role, Role::Alert, "a failure is announced at once");
    assert_eq!(card.label, "Could not save");
    assert_eq!(card.value.as_deref(), Some("error"));
    assert_eq!(
        card.description.as_deref(),
        Some("The disk is full\nfrom build")
    );
    assert_eq!(card.parent.as_deref(), Some("toasts"));
    // 16 from the top and right, 360 wide (PRM-51).
    assert_eq!(card.bounds.x, WINDOW.0 - 16. - 360.);
    assert_eq!(card.bounds.y, 16.);
    assert_eq!(card.bounds.width, 360.);
    let close = tree.expect("toast.1.close");
    assert_eq!(
        (close.role, close.label.as_ref()),
        (Role::IconButton, "Close notification")
    );
    assert_eq!((close.bounds.width, close.bounds.height), (28., 28.));
    // The close button ends 4 from the card's edge, inside its 1 px hairline.
    let card_right = card.bounds.x + card.bounds.width;
    assert_eq!(close.bounds.x + close.bounds.width, card_right - 1. - 4.);
}

#[gpui_kit::test]
fn a_band_across_the_top_pushes_the_stack_down(cx: &mut TestAppContext) {
    struct Titled;
    impl Render for Titled {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            div()
                .size_full()
                .child(ToastStack::new().below(ui::metrics::TITLE_BAR))
        }
    }
    let mut ui = Harness::mount(cx, Options::new(WINDOW.0, WINDOW.1), |_, cx| {
        cx.new(|_| Titled)
    });
    activate(&mut ui);
    raise(&mut ui, Toast::new("Moment marked"));
    ui.advance(ms(400));
    assert_eq!(
        ui.find("toast.1").bounds.y,
        ui::metrics::TITLE_BAR.as_f32() + 16.
    );
    assert_eq!(
        ui.find("toast.1").role,
        Role::Notice,
        "only a failure interrupts"
    );
}

#[gpui_kit::test]
fn a_toast_stays_four_seconds_then_ends(cx: &mut TestAppContext) {
    let mut ui = mount(cx, Scheme::Dark);
    let events = record(&mut ui);
    let dismissed = Rc::new(Cell::new(None));
    let seen = dismissed.clone();
    raise(
        &mut ui,
        Toast::success("Copied").on_dismiss(move |end, _| seen.set(Some(end))),
    );
    ui.advance(ms(3999));
    assert!(shows(&mut ui, "1"));
    ui.advance(ms(1));
    assert!(!shows(&mut ui, "1"), "a leaving card has no node");
    assert_eq!(dismissed.get(), Some(ToastEnd::Timeout));
    // Drawn while it fades out, then forgotten.
    let state = list(&mut ui);
    assert_eq!(state[0].place, Place::Leaving);
    ui.advance(ms(160));
    assert!(list(&mut ui).is_empty());
    assert_eq!(
        *events.borrow(),
        [
            ToastEvent::Raised {
                id: "1".into(),
                kind: ToastKind::Success,
                title: "Copied".into()
            },
            ended("1", ToastEnd::Timeout),
        ]
    );
}

#[gpui_kit::test]
fn a_strong_alert_stays_its_own_dwell_and_a_sticky_one_stays(cx: &mut TestAppContext) {
    let mut ui = mount(cx, Scheme::Dark);
    raise(
        &mut ui,
        Toast::warning("Needs your approval").dwell(toast::STRONG_DWELL),
    );
    raise(&mut ui, Toast::info("Connected").sticky());
    ui.advance(ms(7999));
    assert!(shows(&mut ui, "1"));
    ui.advance(ms(1));
    assert!(!shows(&mut ui, "1"));
    ui.advance(ms(60_000));
    assert!(shows(&mut ui, "2"), "a sticky toast stays");
}

#[gpui_kit::test]
fn the_pointer_on_a_card_holds_every_dwell_and_leaving_resumes(cx: &mut TestAppContext) {
    let mut ui = mount(cx, Scheme::Dark);
    raise(&mut ui, Toast::new("First"));
    raise(&mut ui, Toast::new("Second"));
    ui.advance(ms(1000));
    ui.hover("toast.2");
    let tree = ui.frame();
    assert!(tree.expect("toast.2").states.hovered);
    ui.advance(ms(30_000));
    assert!(shows(&mut ui, "1") && shows(&mut ui, "2"), "both held");
    ui.hover(point(px(10.), px(700.)));
    ui.frame();
    ui.advance(ms(2999));
    assert!(shows(&mut ui, "1") && shows(&mut ui, "2"));
    ui.advance(ms(1));
    assert!(!shows(&mut ui, "1") && !shows(&mut ui, "2"));
}

#[gpui_kit::test]
fn an_inactive_window_holds_the_dwell(cx: &mut TestAppContext) {
    let mut ui = mount(cx, Scheme::Dark);
    raise(&mut ui, Toast::new("Refresh failed"));
    ui.advance(ms(1000));
    deactivate(&mut ui);
    ui.frame();
    assert!(held(&mut ui));
    ui.advance(ms(60_000));
    assert!(
        shows(&mut ui, "1"),
        "held while the window is in the background"
    );
    activate(&mut ui);
    ui.frame();
    ui.advance(ms(2999));
    assert!(shows(&mut ui, "1"));
    ui.advance(ms(1));
    assert!(!shows(&mut ui, "1"));
}

#[gpui_kit::test]
fn the_keyboard_in_a_card_holds_it_and_returns_where_it_was(cx: &mut TestAppContext) {
    let mut ui = mount(cx, Scheme::Dark);
    ui.press("tab");
    assert!(ui.find("host.before").states.focused);
    raise(&mut ui, Toast::new("Saved").action("Open", |_, _| {}));
    ui.press("tab");
    let tree = ui.frame();
    assert!(
        tree.expect("toast.1.action").states.focus_visible,
        "Tab reaches the toast"
    );
    ui.advance(ms(30_000));
    assert!(shows(&mut ui, "1"), "held while the keyboard is in it");
    ui.press("tab");
    assert!(ui.find("toast.1.close").states.focused);
    ui.press("enter");
    let tree = ui.frame();
    assert!(!tree.contains("toast.1"));
    assert!(
        tree.expect("host.before").states.focused,
        "the keyboard goes back where it was"
    );
}

#[gpui_kit::test]
fn the_close_button_ends_the_toast(cx: &mut TestAppContext) {
    let mut ui = mount(cx, Scheme::Dark);
    let events = record(&mut ui);
    raise(&mut ui, Toast::new("Moment marked"));
    ui.advance(ms(300));
    ui.hover("toast.1.close");
    assert!(ui.find("toast.1.close").states.hovered);
    ui.click("toast.1.close");
    assert!(!shows(&mut ui, "1"));
    assert_eq!(events.borrow().last(), Some(&ended("1", ToastEnd::Closed)));
}

#[gpui_kit::test]
fn the_action_runs_then_ends_the_toast_unless_it_keeps_it(cx: &mut TestAppContext) {
    let mut ui = mount(cx, Scheme::Dark);
    let events = record(&mut ui);
    let opened = Rc::new(Cell::new(0));
    let count = opened.clone();
    raise(
        &mut ui,
        Toast::info("Needs your answer").action("Open", move |_, _| count.set(count.get() + 1)),
    );
    let kept = opened.clone();
    raise(
        &mut ui,
        Toast::new("Moment marked")
            .action("Show", move |_, _| kept.set(kept.get() + 10))
            .keep_open_on_action(),
    );
    ui.advance(ms(300));
    let action = ui.find("toast.1.action");
    assert_eq!((action.role, action.label.as_ref()), (Role::Button, "Open"));
    ui.click("toast.1.action");
    assert_eq!(opened.get(), 1);
    assert!(!shows(&mut ui, "1"));
    ui.click("toast.2.action");
    assert_eq!(opened.get(), 11);
    assert!(shows(&mut ui, "2"), "the action keeps it open");
    let events = events.borrow();
    assert!(events.contains(&ToastEvent::Acted { id: "1".into() }));
    assert!(events.contains(&ended("1", ToastEnd::Action)));
    assert!(events.contains(&ToastEvent::Acted { id: "2".into() }));
    assert!(!events.contains(&ended("2", ToastEnd::Action)));
}

#[gpui_kit::test]
fn pressing_the_body_runs_it_and_ends_the_toast(cx: &mut TestAppContext) {
    let mut ui = mount(cx, Scheme::Dark);
    let events = record(&mut ui);
    let pressed = Rc::new(Cell::new(false));
    let flag = pressed.clone();
    raise(
        &mut ui,
        Toast::success("Chat finished").on_press(move |_, _| flag.set(true)),
    );
    ui.advance(ms(300));
    let body = ui.find("toast.1.body");
    assert_eq!(
        (body.role, body.label.as_ref()),
        (Role::Button, "Chat finished")
    );
    ui.click("toast.1.body");
    assert!(pressed.get());
    assert!(!shows(&mut ui, "1"));
    assert_eq!(events.borrow().last(), Some(&ended("1", ToastEnd::Pressed)));
}

#[gpui_kit::test]
fn four_show_newest_on_top_and_a_waiting_one_takes_a_freed_place(cx: &mut TestAppContext) {
    let mut ui = mount(cx, Scheme::Dark);
    for index in 1..=5 {
        raise(&mut ui, Toast::new(format!("Toast {index}")));
    }
    ui.advance(ms(600));
    let tree = ui.frame();
    assert!(!tree.contains("toast.1"), "the oldest waits");
    let tops: Vec<f32> = (2..=5)
        .rev()
        .map(|index| tree.expect(&format!("toast.{index}")).bounds.y)
        .collect();
    assert_eq!(tops[0], 16., "the newest on top");
    for pair in tops.windows(2) {
        assert!(pair[1] > pair[0], "{tops:?}");
    }
    // Cards 8 apart.
    let newest = tree.expect("toast.5");
    assert_eq!(tops[1], newest.bounds.y + newest.bounds.height + 8.);
    // The waiting one has its whole dwell.
    let toasts = list(&mut ui);
    let waiting = toasts.iter().find(|toast| toast.id == "1").unwrap();
    assert_eq!(waiting.place, Place::Waiting);
    assert_eq!(waiting.remaining, Some(toast::DWELL));

    ui.click("toast.4.close");
    ui.advance(ms(600));
    let tree = ui.frame();
    assert!(tree.contains("toast.1"), "it takes the freed place");
    assert!(!tree.contains("toast.4"));
    // The cards after the one that left glided up into its place.
    assert_eq!(
        tree.expect("toast.3").bounds.y,
        newest.bounds.y + newest.bounds.height + 8.
    );
}

#[gpui_kit::test]
fn the_same_id_updates_the_toast_in_place(cx: &mut TestAppContext) {
    let mut ui = mount(cx, Scheme::Dark);
    let events = record(&mut ui);
    let first = Rc::new(Cell::new(None));
    let seen = first.clone();
    raise(
        &mut ui,
        Toast::success("Copied")
            .id("copy")
            .on_dismiss(move |end, _| seen.set(Some(end))),
    );
    ui.advance(ms(3000));
    raise(&mut ui, Toast::success("Copied again").id("copy"));
    assert_eq!(ui.find("toast.copy").label, "Copied again");
    assert_eq!(first.get(), Some(ToastEnd::Replaced));
    assert!(events.borrow().contains(&ended("copy", ToastEnd::Replaced)));
    // Its dwell started again.
    ui.advance(ms(3999));
    assert!(shows(&mut ui, "copy"));
}

#[gpui_kit::test]
fn a_card_arrives_from_the_side_and_leaves_with_a_fade_in_place(cx: &mut TestAppContext) {
    let mut ui = mount(cx, Scheme::Dark);
    raise(&mut ui, Toast::new("Saved"));
    let rest = WINDOW.0 - 16. - 360.;
    assert_eq!(
        ui.find("toast.1").bounds.x,
        rest + 12.,
        "12 px to the right"
    );
    ui.advance(ms(100));
    let midway = ui.find("toast.1").bounds.x;
    assert!(midway > rest && midway < rest + 12., "{midway}");
    ui.advance(ms(100));
    assert_eq!(ui.find("toast.1").bounds.x, rest);

    let card = |ui: &mut Harness<Host>| {
        ui.paint()
            .into_iter()
            .find(|paint| paint.corner_radii[0] == 12. && paint.bounds.width == 360.)
    };
    let before = card(&mut ui).expect("the card's surface");
    ui.click("toast.1.close");
    ui.advance(ms(80));
    let fading = card(&mut ui).expect("drawn while it fades");
    assert_eq!(fading.bounds.x, before.bounds.x, "it fades in place");
    let (alpha, full) = (fading.fill.unwrap().a, before.fill.unwrap().a);
    assert!(alpha > 0. && alpha < full, "{alpha} against {full}");
    ui.advance(ms(80));
    assert!(card(&mut ui).is_none(), "gone after 160 ms");
}

#[gpui_kit::test]
fn under_reduced_motion_a_card_fades_in_place(cx: &mut TestAppContext) {
    let mut ui = mount(cx, Scheme::Dark);
    reduce_motion(&mut ui, true);
    raise(&mut ui, Toast::new("Saved"));
    let rest = WINDOW.0 - 16. - 360.;
    assert_eq!(ui.find("toast.1").bounds.x, rest, "no travel");
    let card = |ui: &mut Harness<Host>| {
        ui.paint()
            .into_iter()
            .find(|paint| paint.corner_radii[0] == 12. && paint.bounds.width == 360.)
            .and_then(|paint| paint.fill)
            .map(|fill| fill.a)
    };
    ui.advance(ms(100));
    let alpha = card(&mut ui).unwrap();
    assert!(
        alpha > 0. && alpha < 1.,
        "the fade keeps its timing: {alpha}"
    );
    reduce_motion(&mut ui, false);
}

/// The card is the floating surface with its hairline, and a typed kind's
/// icon sits on its hue's tint.
fn paints_its_surface_and_tint(cx: &TestAppContext, scheme: Scheme) {
    let mut ui = mount(cx, scheme);
    raise(&mut ui, Toast::success("Copied"));
    raise(&mut ui, Toast::info("Connected"));
    ui.advance(ms(400));
    let colors = ui.cx().update(|cx| cx.theme().colors);
    let surface = colors.elevated_fill(Elevation::Floating);
    // The renderer splits a rounded quad into clipped pieces: one card is
    // every piece with its bounds.
    let paints = ui.paint();
    let mut cards: Vec<Rect> = paints
        .iter()
        .filter(|paint| paint.corner_radii[0] == 12. && paint.bounds.width == 360.)
        .map(|paint| paint.bounds)
        .collect();
    cards.dedup();
    assert_eq!(cards.len(), 2, "{scheme:?}");
    for card in cards {
        let pieces: Vec<&Paint> = paints.iter().filter(|paint| paint.bounds == card).collect();
        assert!(
            pieces.iter().any(|piece| piece
                .fill
                .is_some_and(|fill| same_color(fill, surface, 0.004))),
            "{scheme:?}: the floating fill"
        );
        assert!(
            pieces.iter().any(|piece| piece.border_widths[0] == 1.
                && same_color(piece.border_color, colors.hairline(), 0.004)),
            "{scheme:?}: the hairline edge"
        );
    }
    let mut discs: Vec<&Paint> = paints
        .iter()
        .filter(|paint| paint.bounds.width == 28. && paint.bounds.height == 28.)
        .filter(|paint| paint.fill.is_some_and(|fill| fill.a > 0.))
        .collect();
    discs.dedup_by(|a, b| a.bounds == b.bounds);
    assert_eq!(discs.len(), 1, "only the success toast has a tint");
    let tint = colors.hue(Status::Success).tint;
    assert!(
        same_color(discs[0].fill.unwrap(), tint, 0.004),
        "{scheme:?}"
    );
}

#[gpui_kit::test]
fn the_card_paints_the_floating_surface_and_its_tint_in_the_dark(cx: &mut TestAppContext) {
    paints_its_surface_and_tint(cx, Scheme::Dark);
}

#[gpui_kit::test]
fn the_card_paints_the_floating_surface_and_its_tint_in_the_light(cx: &mut TestAppContext) {
    paints_its_surface_and_tint(cx, Scheme::Light);
}

#[gpui_kit::test]
fn a_toast_raised_outside_any_view_wakes_the_window(cx: &mut TestAppContext) {
    // A window draws only when a view is notified: the stack must wake its
    // owner when the store changes, also when only a timer changed it.
    let mut ui = mount(cx, Scheme::Dark);
    let wakes = Rc::new(Cell::new(0));
    let (view, counter) = (ui.view().clone(), wakes.clone());
    ui.cx().update(|cx| {
        cx.observe(&view, move |_, _| counter.set(counter.get() + 1))
            .detach()
    });
    ui.cx()
        .update(|cx| toast::show(Toast::new("From a task"), cx));
    ui.settle();
    assert!(wakes.get() >= 1, "raising it woke the window");
    ui.frame();
    ui.advance(ms(1000));
    let before = wakes.get();
    ui.advance(ms(3000));
    assert!(wakes.get() > before, "the end of its dwell woke the window");
}
