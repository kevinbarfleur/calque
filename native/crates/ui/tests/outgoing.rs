//! A message on its way as a person meets it (F-079): a dimmed bubble with
//! its actions before it, and a note under it that springs in from nothing,
//! keeps its last words while it springs out, and lands at once under
//! reduced motion.

use gpui_kit::prelude::*;
use gpui_kit::{Context, IntoElement, Render, SharedString, TestAppContext, Window, div, px};
use std::time::Duration;
use ui::automation::Role;
use ui::metrics::PENDING_NOTE_TEXT;
use ui::motion::{self, Preference};
use ui::testkit::{Harness, Options};
use ui::{ActiveTheme as _, Automation as _, Button, ButtonVariant, OutgoingBubble, PendingNote};

const BUBBLE: &str = "probe.bubble";
const NOTE: &str = "probe.note";
const QUEUED: &str = "Queued: sent when the turn ends.";

fn ms(milliseconds: u64) -> Duration {
    Duration::from_millis(milliseconds)
}

struct Probe {
    note: Option<SharedString>,
    dimmed: bool,
}

impl Render for Probe {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        div()
            .w(px(480.))
            .flex()
            .flex_col()
            .bg(cx.theme().colors.surface)
            .child(
                OutgoingBubble::new(BUBBLE, "Then the lints")
                    .description("You")
                    .state("queued")
                    .dimmed(self.dimmed)
                    .action(Button::new("probe.cancel", "Cancel").variant(ButtonVariant::Ghost)),
            )
            .child(PendingNote::new(NOTE, self.note.clone()))
            .child(
                div()
                    .w_full()
                    .h(px(20.))
                    .automation(ui::automation::Node::new("probe.below", Role::Row, "Below")),
            )
    }
}

fn mount(cx: &TestAppContext, note: Option<&str>) -> Harness<Probe> {
    let note = note.map(|note| SharedString::from(note.to_string()));
    let mut ui = Harness::mount(cx, Options::new(520., 200.), move |_, cx| {
        cx.new(|_| Probe {
            note: note.clone(),
            dimmed: true,
        })
    });
    // A note's wait, then its spring, settle.
    for _ in 0..2 {
        ui.advance(ms(1000));
        ui.frame();
    }
    ui
}

fn say(ui: &mut Harness<Probe>, note: Option<&str>) {
    let note = note.map(|note| SharedString::from(note.to_string()));
    ui.update(|probe, _, cx| {
        probe.note = note;
        cx.notify();
    });
}

/// The note's height: the gap between the bubble and the row below.
fn note_height(ui: &mut Harness<Probe>) -> f32 {
    let tree = ui.frame();
    let bubble = tree.expect(BUBBLE).bounds;
    // The bubble's row is as tall as its tallest part, the bubble here.
    tree.expect("probe.below").bounds.y - (bubble.y + bubble.height)
}

fn reduce_motion(ui: &mut Harness<Probe>) {
    ui.cx()
        .update(|cx| motion::set_preference(Preference::Reduce, cx));
    ui.settle();
}

#[gpui_kit::test]
fn the_bubble_names_its_message_and_state_with_its_actions_before_it(cx: &mut TestAppContext) {
    let mut ui = mount(cx, None);
    let tree = ui.frame();
    let bubble = tree.expect(BUBBLE);
    assert_eq!(
        (bubble.role, &*bubble.label),
        (Role::Message, "Then the lints")
    );
    assert_eq!(bubble.description.as_deref(), Some("You"));
    assert_eq!(bubble.value.as_deref(), Some("queued"));
    let cancel = tree.expect("probe.cancel").bounds;
    assert!(
        cancel.x + cancel.width <= bubble.bounds.x,
        "the action stands before the bubble: {cancel:?} {:?}",
        bubble.bounds
    );
    // It sits at the row's end, as the person's messages do.
    assert!((bubble.bounds.x + bubble.bounds.width - 480.).abs() < 1.);
}

#[gpui_kit::test]
fn a_waiting_bubble_is_dimmed(cx: &mut TestAppContext) {
    let mut ui = mount(cx, None);
    let dimmed = ui.fill_at(BUBBLE);
    ui.update(|probe, _, cx| {
        probe.dimmed = false;
        cx.notify();
    });
    let plain = ui.fill_at(BUBBLE);
    // The plate over the ground: the dimmed one keeps that share of it.
    let ground = ui.fill_at("probe.below");
    let share = (dimmed.r - ground.r) / (plain.r - ground.r);
    assert!(
        share > 0. && share < 1.,
        "the waiting plate is fainter: {dimmed:?} against {plain:?} on {ground:?}"
    );
    assert!(
        (share - ui::tokens::DIMMED_OPACITY).abs() < 0.05,
        "dimmed to the token: {share}"
    );
}

#[gpui_kit::test]
fn the_note_springs_in_from_nothing(cx: &mut TestAppContext) {
    let mut ui = mount(cx, None);
    assert_eq!(note_height(&mut ui), 0.);
    assert!(ui.frame().get(NOTE).is_none());
    say(&mut ui, Some(QUEUED));
    // It waits first: nothing while a short state could still pass.
    assert_eq!(note_height(&mut ui), 0.);
    ui.advance(ms(150));
    assert_eq!(note_height(&mut ui), 0.);
    ui.advance(ms(50));
    // Sent off on this frame: nothing yet.
    let first = note_height(&mut ui);
    ui.advance(ms(80));
    let early = note_height(&mut ui);
    ui.advance(ms(1000));
    let full = note_height(&mut ui);
    let expected = PENDING_NOTE_TEXT.1.as_f32() + ui::metrics::PENDING_NOTE_TOP.as_f32();
    assert!(first < early && early < full, "{first} {early} {full}");
    assert!((full - expected).abs() < 0.5, "{full} against {expected}");
    let note = ui.find(NOTE);
    assert_eq!((note.role, &*note.label), (Role::Status, QUEUED));
}

#[gpui_kit::test]
fn a_leaving_note_keeps_its_words_until_it_has_gone(cx: &mut TestAppContext) {
    let mut ui = mount(cx, Some(QUEUED));
    let full = note_height(&mut ui);
    assert!(full > 0.);
    say(&mut ui, None);
    ui.advance(ms(60));
    // Its state is over: no status node, while its last words leave.
    assert!(ui.frame().get(NOTE).is_none());
    let height = note_height(&mut ui);
    assert!(height > 0. && height < full, "{height} of {full}");
    ui.advance(ms(1000));
    assert_eq!(note_height(&mut ui), 0.);
    assert!(ui.frame().get(NOTE).is_none());
}

#[gpui_kit::test]
fn under_reduced_motion_the_note_takes_its_height_at_once(cx: &mut TestAppContext) {
    let mut ui = mount(cx, None);
    reduce_motion(&mut ui);
    say(&mut ui, Some(QUEUED));
    // The wait holds: it is not motion.
    let _ = note_height(&mut ui);
    ui.advance(ms(200));
    let _ = note_height(&mut ui);
    let shown = note_height(&mut ui);
    assert!(shown > 0., "it does not travel");
    say(&mut ui, None);
    let _ = note_height(&mut ui);
    assert_eq!(note_height(&mut ui), 0.);
}

#[gpui_kit::test]
fn a_state_that_passes_within_a_blink_shows_no_note(cx: &mut TestAppContext) {
    let mut ui = mount(cx, None);
    say(&mut ui, Some("Sending"));
    let _ = note_height(&mut ui);
    ui.advance(ms(120));
    assert_eq!(note_height(&mut ui), 0.);
    say(&mut ui, None);
    let _ = note_height(&mut ui);
    ui.advance(ms(1000));
    assert_eq!(note_height(&mut ui), 0.);
    assert!(ui.frame().get(NOTE).is_none(), "never drawn");
}
