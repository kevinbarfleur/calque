//! The list's fold in a window (F-054; ROW-37, LST-11): a row that folds
//! the rows under it, the reveal that holds them and a row below. The rows
//! open and close on the fold's spring, the row below glides with them, the
//! chevron turns in step, what changes inside a fold lands at once, a fold
//! of a list moves only for the person's toggle, a fold sent back turns from
//! where it stands, reduced motion lands everything at once, and a fold asks
//! for frames only while it moves.

use gpui_kit::prelude::*;
use gpui_kit::{Context, IntoElement, Render, TestAppContext, Window, div, px};
use std::time::Duration;
use ui::automation::{Node, Role};
use ui::motion::fold::{self, Moves};
use ui::motion::{self, Preference, reveal};
use ui::testkit::{Harness, Options};
use ui::{Automation as _, ListRow};

/// The height of each folded row.
const ROW: f32 = 30.;

fn ms(milliseconds: u64) -> Duration {
    Duration::from_millis(milliseconds)
}

/// A parent row that folds `rows` under it, then a row below.
struct List {
    open: bool,
    rows: usize,
    moves: Moves,
}

impl Render for List {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let this = cx.entity();
        let parent = ListRow::new("list.parent", "Parent")
            .disclosure(self.open)
            .on_toggle(move |open, _, cx| {
                this.update(cx, |list, cx| {
                    list.open = open;
                    cx.notify();
                })
            });
        let rows = self.rows;
        let moves = self.moves;
        let body = reveal::with_moves("list.body", self.open, moves, window, cx, move |_, _| {
            div()
                .w_full()
                .flex()
                .flex_col()
                .children((0..rows).map(|index| {
                    div().w_full().h(px(ROW)).automation(Node::new(
                        format!("list.row.{index}"),
                        Role::Row,
                        format!("Row {index}"),
                    ))
                }))
                .into_any_element()
        });
        div()
            .w(px(300.))
            .flex()
            .flex_col()
            .child(parent)
            .children(body.map(|body| {
                div()
                    .w_full()
                    .child(body)
                    .automation(Node::new("list.body", Role::Region, "Body"))
            }))
            .child(div().w_full().h(px(ROW)).automation(Node::new(
                "list.below",
                Role::Row,
                "Below",
            )))
    }
}

fn mount(cx: &TestAppContext, open: bool) -> Harness<List> {
    let mut ui = Harness::mount(cx, Options::new(400., 600.), move |_, cx| {
        cx.new(|_| List {
            open,
            rows: 3,
            moves: Moves::Always,
        })
    });
    // What a first frame starts (the row's first fills) settles first.
    for _ in 0..10 {
        if !asked_for_a_frame(&mut ui) {
            break;
        }
        ui.advance(ms(500));
        ui.frame();
    }
    ui
}

fn reduce_motion(ui: &mut Harness<List>, reduce: bool) {
    let preference = if reduce {
        Preference::Reduce
    } else {
        Preference::Allow
    };
    ui.cx().update(|cx| motion::set_preference(preference, cx));
    ui.settle();
}

/// The body's height, the top of the row below and the chevron's turn in
/// degrees, from one fresh frame.
fn sample(ui: &mut Harness<List>) -> (f32, f32, f32) {
    let tree = ui.frame();
    let body = tree.get("list.body").map_or(0., |body| body.bounds.height);
    let below = tree.expect("list.below").bounds.y;
    let turn = tree
        .expect("list.parent.disclosure")
        .value
        .as_deref()
        .and_then(|value| value.parse().ok())
        .expect("the chevron reports its turn");
    (body, below, turn)
}

/// Where the fold's spring stands `elapsed` after a toggle from rest.
fn travelled(elapsed: Duration) -> f32 {
    fold::spring().position(0., 1., elapsed)
}

fn close(a: f32, b: f32, tolerance: f32) -> bool {
    (a - b).abs() <= tolerance
}

/// Runs the callbacks waiting for the next frame and says how many there were.
fn asked_for_a_frame(ui: &mut Harness<List>) -> bool {
    let window = ui.window();
    ui.cx()
        .update_window(window, |_, window, cx| window.simulate_next_frame(cx))
        .unwrap()
        > 0
}

#[gpui_kit::test]
fn the_rows_open_on_the_fold_and_the_row_below_glides_with_them(cx: &mut TestAppContext) {
    let mut ui = mount(cx, false);
    let (body, top, turn) = sample(&mut ui);
    assert_eq!((body, turn), (0., 0.));
    ui.click("list.parent.disclosure");
    // The toggle's frame: the spring has not moved, the rows are measured.
    let (body, below, turn) = sample(&mut ui);
    assert_eq!((body, below, turn), (0., top, 0.));
    let full = 3. * ROW;
    ui.advance(ms(60));
    let share = travelled(ms(60));
    let (body, below, turn) = sample(&mut ui);
    assert!(close(body, full * share, 0.5), "{body} for {share}");
    // The row below sits right under the moving rows: it glides.
    assert!(close(below, top + body, 0.01), "{below}");
    // The chevron has turned the same share of its quarter.
    assert!(close(turn, 90. * share, 1.), "{turn} for {share}");

    ui.advance(ms(60));
    let share = travelled(ms(120));
    let (later, later_below, later_turn) = sample(&mut ui);
    assert!(later > body && close(later, full * share, 0.5), "{later}");
    assert!(close(later_below, top + later, 0.01));
    assert!(close(later_turn, 90. * share, 1.), "{later_turn}");

    ui.advance(fold::settle_time());
    assert_eq!(sample(&mut ui), (full, top + full, 90.));
}

#[gpui_kit::test]
fn the_rows_close_on_the_fold_and_the_row_below_glides_back(cx: &mut TestAppContext) {
    let mut ui = mount(cx, true);
    let full = 3. * ROW;
    let (body, below, turn) = sample(&mut ui);
    assert_eq!(
        (body, turn),
        (full, 90.),
        "open on its first frame: at once"
    );
    let top = below - full;
    ui.click("list.parent.disclosure");
    ui.advance(ms(100));
    let share = 1. - travelled(ms(100));
    let (body, below, turn) = sample(&mut ui);
    assert!(close(body, full * share, 0.5), "{body} for {share}");
    assert!(close(below, top + body, 0.01));
    assert!(close(turn, 90. * share, 1.), "{turn}");
    // The rows are still drawn while they leave, clipped to the body.
    assert!(ui.frame().contains("list.row.2"));
    ui.advance(fold::settle_time());
    let tree = ui.frame();
    assert!(!tree.contains("list.body") && !tree.contains("list.row.0"));
    assert_eq!(tree.expect("list.below").bounds.y, top);
}

#[gpui_kit::test]
fn a_fold_sent_back_turns_from_where_it_stands(cx: &mut TestAppContext) {
    let mut ui = mount(cx, false);
    ui.click("list.parent.disclosure");
    ui.frame();
    ui.advance(ms(100));
    let (opening, _, turn) = sample(&mut ui);
    ui.click("list.parent.disclosure");
    // No jump: it starts back from the height it had reached, still moving
    // forward for a moment.
    let (sent_back, _, sent_turn) = sample(&mut ui);
    assert!(close(sent_back, opening, 0.5), "{sent_back} from {opening}");
    assert!(close(sent_turn, turn, 1.), "{sent_turn} from {turn}");
    ui.advance(ms(16));
    let (moving, _, _) = sample(&mut ui);
    assert!(moving > opening - 1., "it reversed on the spot: {moving}");
    ui.advance(fold::settle_time() + ms(200));
    assert!(!ui.frame().contains("list.body"));
    assert_eq!(sample(&mut ui).2, 0.);
}

#[gpui_kit::test]
fn rows_that_change_inside_a_fold_land_at_once(cx: &mut TestAppContext) {
    // At rest open, a row the data adds or removes takes its place at once.
    let mut ui = mount(cx, true);
    let (_, top_below, _) = sample(&mut ui);
    ui.update(|list, _, cx| {
        list.rows = 4;
        cx.notify();
    });
    let (body, below, turn) = sample(&mut ui);
    assert_eq!((body, below, turn), (4. * ROW, top_below + ROW, 90.));
    assert!(!asked_for_a_frame(&mut ui), "nothing moves");
    ui.update(|list, _, cx| {
        list.rows = 2;
        cx.notify();
    });
    assert_eq!(sample(&mut ui).0, 2. * ROW);

    // Mid-fold, a row that arrives joins the moving rows: the fold keeps its
    // course and its timing, it does not start again.
    ui.click("list.parent.disclosure");
    ui.advance(ms(100));
    let share = 1. - travelled(ms(100));
    ui.update(|list, _, cx| {
        list.rows = 3;
        cx.notify();
    });
    // One frame measures the new content, then the height follows it.
    ui.frame();
    let (body, _, turn) = sample(&mut ui);
    assert!(close(body, 3. * ROW * share, 0.5), "{body} for {share}");
    assert!(close(turn, 90. * share, 1.), "{turn}");
    ui.advance(fold::settle_time());
    assert!(!ui.frame().contains("list.body"));
}

#[gpui_kit::test]
fn under_reduced_motion_a_fold_lands_at_once(cx: &mut TestAppContext) {
    let mut ui = mount(cx, false);
    reduce_motion(&mut ui, true);
    let (_, top, _) = sample(&mut ui);
    ui.click("list.parent.disclosure");
    assert_eq!(sample(&mut ui), (3. * ROW, top + 3. * ROW, 90.));
    // Nothing moves on: the frames after it draw the same place.
    ui.advance(ms(16));
    assert_eq!(sample(&mut ui), (3. * ROW, top + 3. * ROW, 90.));
    ui.click("list.parent.disclosure");
    let tree = ui.frame();
    assert!(!tree.contains("list.body"));
    assert_eq!(tree.expect("list.below").bounds.y, top);
    assert_eq!(sample(&mut ui).2, 0.);
    reduce_motion(&mut ui, false);
}

#[gpui_kit::test]
fn a_fold_asks_for_frames_only_while_it_moves(cx: &mut TestAppContext) {
    let mut ui = mount(cx, false);
    asked_for_a_frame(&mut ui);
    ui.frame();
    assert!(
        !asked_for_a_frame(&mut ui),
        "a list at rest asks for nothing"
    );
    ui.click("list.parent.disclosure");
    // At sixty frames a second, the frames the fold asks for until it rests.
    let frame = Duration::from_micros(16_667);
    let mut frames = 0;
    while asked_for_a_frame(&mut ui) {
        frames += 1;
        assert!(frames < 120, "the fold never rests");
        ui.advance(frame);
        ui.frame();
    }
    let budget = (fold::settle_time().as_secs_f32() / frame.as_secs_f32()).ceil() as usize + 2;
    assert!(
        frames > 10 && frames <= budget,
        "{frames} frames, {budget} at most"
    );
    assert_eq!(sample(&mut ui).0, 3. * ROW);
    ui.advance(ms(1000));
    ui.frame();
    assert!(!asked_for_a_frame(&mut ui), "at rest, it asks for nothing");
}

#[gpui_kit::test]
fn a_fold_of_a_list_moves_only_for_the_persons_toggle(cx: &mut TestAppContext) {
    let mut ui = mount(cx, false);
    ui.update(|list, _, cx| {
        list.moves = Moves::OnToggle;
        cx.notify();
    });
    let (_, top, _) = sample(&mut ui);
    // Data opens it: at once, and nothing asks for a frame.
    ui.update(|list, _, cx| {
        list.open = true;
        cx.notify();
    });
    assert_eq!(sample(&mut ui).0, 3. * ROW);
    ui.advance(ms(16));
    assert_eq!(sample(&mut ui).0, 3. * ROW);
    ui.advance(fold::settle_time());
    // The person folds: it moves, from the frame after the toggle.
    ui.update(|list, _, cx| {
        list.open = false;
        fold::toggle(cx);
        cx.notify();
    });
    ui.frame();
    ui.advance(ms(100));
    let share = 1. - travelled(ms(100));
    let (body, below, _) = sample(&mut ui);
    assert!(close(body, 3. * ROW * share, 0.5), "{body} for {share}");
    assert!(close(below, top + body, 0.01));
    // Data sends it back mid-way: it lands at once, no turn of its own.
    ui.update(|list, _, cx| {
        list.open = true;
        cx.notify();
    });
    assert_eq!(sample(&mut ui).0, 3. * ROW);
    // A toggle that changed nothing of this fold leaves it where it is.
    ui.update(|_, _, cx| {
        fold::toggle(cx);
        cx.notify();
    });
    assert_eq!(sample(&mut ui).0, 3. * ROW);
    ui.advance(ms(16));
    ui.frame();
    // Then data closes it: at once, as the toggle was a frame ago.
    ui.update(|list, _, cx| {
        list.open = false;
        cx.notify();
    });
    assert!(!ui.frame().contains("list.body"));
}
