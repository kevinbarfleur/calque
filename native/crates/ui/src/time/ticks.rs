//! The shared tick: one timer for every time label on screen.
//!
//! A view draws a label through [`age`], [`ago`] and their siblings. Each
//! reads the one shared time and records that the view must be redrawn when
//! that label next changes. The application keeps, per view, the earliest
//! such instant and runs a single timer to the earliest of all. When it
//! fires, the views that are due are redrawn, draw their labels again, and so
//! record their next instants. Therefore:
//!
//! - there is no timer per row or per view, only one for the application;
//! - nothing wakes the application while no label on screen is about to
//!   change: a view that stops drawing labels, or is no longer drawn, is
//!   forgotten after its last instant, and with nothing recorded no timer
//!   runs;
//! - a label changes at the cadence of its magnitude: a running clock under a
//!   minute every second, a "5m" age every minute, a "3d" age once a day.
//!
//! # One grid for every label
//!
//! Labels are read on a grid of instants rather than at whatever moment a
//! view draws: ages, relative times and dates on a 30 s grid (the reference
//! refreshes them every 30 s), running clocks on a 1 s grid. Every label is
//! computed from the same grid instant, so two rows that should agree never
//! differ, a view redrawn between ticks for another reason keeps what it
//! showed, and every age that changes flips on the same tick.
//!
//! A view that drew a label and then stops may be redrawn once more, at its
//! last recorded instant: the price of keeping a single instant per view.

use super::format::{self, Calendar, EpochMs, Label, SECOND};
use gpui_kit::{App, BorrowAppContext as _, Context, EntityId, Global, SharedString, Task};
use std::collections::HashMap;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

/// The grid of ages, relative times and dates.
pub const LABEL_TICK: i64 = 30 * SECOND;
/// The grid of running clocks.
pub const CLOCK_TICK: i64 = SECOND;

/// Where the time of day comes from.
#[derive(Clone, Copy, Debug)]
enum Source {
    /// The system clock.
    System,
    /// The scheduler's clock, read as `start` when it showed `origin`. Time
    /// then passes for labels exactly as it does for timers, which is what a
    /// test needs: none passes until the test advances that clock.
    Scheduler { start: EpochMs, origin: Instant },
}

impl Source {
    fn now(self, cx: &App) -> EpochMs {
        match self {
            Self::System => system_now(),
            Self::Scheduler { start, origin } => {
                let passed = cx
                    .background_executor()
                    .now()
                    .saturating_duration_since(origin);
                start.saturating_add(i64::try_from(passed.as_millis()).unwrap_or(i64::MAX))
            }
        }
    }
}

fn system_now() -> EpochMs {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |since| {
            i64::try_from(since.as_millis()).unwrap_or(i64::MAX)
        })
}

/// The application's time labels: the clock they read, the calendar they
/// follow, and the views waiting for one to change.
pub(crate) struct Ticks {
    source: Source,
    calendar: Calendar,
    /// Each view showing a label, with the instant it must be redrawn.
    watchers: HashMap<EntityId, EpochMs>,
    /// When the timer fires: the earliest instant of all.
    due: Option<EpochMs>,
    timer: Option<Task<()>>,
}

impl Global for Ticks {}

impl Ticks {
    fn new(source: Source, calendar: Calendar) -> Self {
        Self {
            source,
            calendar,
            watchers: HashMap::new(),
            due: None,
            timer: None,
        }
    }

    /// Draws a label read on the grid of `grain` and records when the view
    /// must be redrawn for it.
    fn show(
        &mut self,
        view: EntityId,
        grain: i64,
        label: impl FnOnce(EpochMs, &Calendar) -> Label,
        cx: &mut App,
    ) -> Option<SharedString> {
        let now = floor(self.source.now(cx), grain);
        let label = label(now, &self.calendar);
        if let Some(changes_at) = label.changes_at {
            self.watch(view, ceil(changes_at, grain), cx);
        }
        label.text.map(SharedString::from)
    }

    fn watch(&mut self, view: EntityId, due: EpochMs, cx: &mut App) {
        let entry = self.watchers.entry(view).or_insert(due);
        *entry = (*entry).min(due);
        if self.due.is_none_or(|current| due < current) {
            self.schedule(cx);
        }
    }

    /// Sets the one timer to the earliest instant, or stops it when no view
    /// waits. Replacing the timer cancels the previous one.
    fn schedule(&mut self, cx: &mut App) {
        self.due = self.watchers.values().copied().min();
        self.timer = self.due.map(|due| {
            let wait = due.saturating_sub(self.source.now(cx)).max(0);
            let wait = Duration::from_millis(u64::try_from(wait).unwrap_or(0));
            cx.spawn(async move |cx| {
                cx.background_executor().timer(wait).await;
                cx.update(Self::fire);
            })
        })
    }

    /// Redraws the views that are due, then waits for the next instant.
    fn fire(cx: &mut App) {
        cx.update_global::<Self, _>(|ticks, cx| {
            // This runs inside the timer's own task, which ends right after:
            // let it finish instead of cancelling it from within.
            if let Some(finished) = ticks.timer.take() {
                finished.detach();
            }
            // The system clock may have moved since the timer was set, so the
            // instants are checked against it rather than trusted.
            let now = ticks.source.now(cx);
            let mut due = Vec::new();
            ticks.watchers.retain(|view, at| {
                let waiting = *at > now;
                if !waiting {
                    due.push(*view);
                }
                waiting
            });
            ticks.schedule(cx);
            for view in due {
                cx.notify(view);
            }
        });
    }

    /// Redraws every view showing a label, after a change that affects them
    /// all, such as the calendar.
    fn wake_all(&mut self, cx: &mut App) {
        let views: Vec<EntityId> = self.watchers.drain().map(|(view, _)| view).collect();
        self.schedule(cx);
        for view in views {
            cx.notify(view);
        }
    }
}

/// The latest instant of the grid at or before `at`.
fn floor(at: EpochMs, grain: i64) -> EpochMs {
    at.div_euclid(grain).saturating_mul(grain)
}

/// The earliest instant of the grid at or after `at`.
fn ceil(at: EpochMs, grain: i64) -> EpochMs {
    let below = floor(at, grain);
    if below == at {
        at
    } else {
        below.saturating_add(grain)
    }
}

fn ensure(cx: &mut App) {
    if !cx.has_global::<Ticks>() {
        cx.set_global(Ticks::new(Source::System, Calendar::system()));
    }
}

fn show(
    view: EntityId,
    grain: i64,
    cx: &mut App,
    label: impl FnOnce(EpochMs, &Calendar) -> Label,
) -> Option<SharedString> {
    ensure(cx);
    cx.update_global::<Ticks, _>(|ticks, cx| ticks.show(view, grain, label, cx))
}

/// The current time, in milliseconds since the Unix epoch, from the clock
/// the labels read.
pub fn now(cx: &App) -> EpochMs {
    cx.try_global::<Ticks>()
        .map_or_else(system_now, |ticks| ticks.source.now(cx))
}

/// The calendar labels follow: the system's unless one was set.
pub fn calendar(cx: &mut App) -> Calendar {
    ensure(cx);
    cx.global::<Ticks>().calendar.clone()
}

/// Makes every label follow `calendar`, and redraws them.
pub fn set_calendar(calendar: Calendar, cx: &mut App) {
    ensure(cx);
    cx.update_global::<Ticks, _>(|ticks, cx| {
        ticks.calendar = calendar;
        ticks.wake_all(cx);
    });
    // Clock times never change on their own, so no view waits for them.
    cx.refresh_windows();
}

/// Reads the time from the scheduler's clock from now on, starting at
/// `start`, so labels and timers see the same time. For tests and captures,
/// where time must pass only on request.
pub fn use_scheduler_clock(start: EpochMs, cx: &mut App) {
    ensure(cx);
    cx.update_global::<Ticks, _>(|ticks, cx| {
        let origin = cx.background_executor().now();
        ticks.source = Source::Scheduler { start, origin };
        ticks.wake_all(cx);
    });
}

/// When the shared timer next fires, or `None` while no label waits.
pub fn next_tick(cx: &App) -> Option<EpochMs> {
    cx.try_global::<Ticks>().and_then(|ticks| ticks.due)
}

/// The compact age of `since` ("now", "5m", "3mo", "2y"), kept current.
/// See [`format::age`].
pub fn age<V: 'static>(since: Option<EpochMs>, cx: &mut Context<V>) -> Option<SharedString> {
    let view = cx.entity_id();
    show(view, LABEL_TICK, cx, |now, _| format::age(since, now))
}

/// An idle chat's two ages ("2d/3h"), kept current. See [`format::age_pair`].
pub fn age_pair<V: 'static>(
    started: Option<EpochMs>,
    since: Option<EpochMs>,
    cx: &mut Context<V>,
) -> Option<SharedString> {
    let view = cx.entity_id();
    show(view, LABEL_TICK, cx, |now, _| {
        format::age_pair(started, since, now)
    })
}

/// How long ago `at` was ("5m ago", "yesterday", "Jun 3"), kept current.
/// See [`format::ago`].
pub fn ago<V: 'static>(at: Option<EpochMs>, cx: &mut Context<V>) -> Option<SharedString> {
    let view = cx.entity_id();
    show(view, LABEL_TICK, cx, |now, calendar| {
        format::ago(at, now, calendar)
    })
}

/// The heading of the local day of `at` ("Today", "Wednesday"), kept
/// current. See [`format::day_heading`].
pub fn day_heading<V: 'static>(at: Option<EpochMs>, cx: &mut Context<V>) -> Option<SharedString> {
    let view = cx.entity_id();
    show(view, LABEL_TICK, cx, |now, calendar| {
        format::day_heading(at, now, calendar)
    })
}

/// A transcript's day line ("Dec 9, 3:42 PM"), kept current. See
/// [`format::day_line`].
pub fn day_line<V: 'static>(at: Option<EpochMs>, cx: &mut Context<V>) -> Option<SharedString> {
    let view = cx.entity_id();
    show(view, LABEL_TICK, cx, |now, calendar| {
        format::day_line(at, now, calendar)
    })
}

/// When `at` happened ("3:42 PM" today, else its day line), kept current.
/// See [`format::moment`].
pub fn moment<V: 'static>(at: Option<EpochMs>, cx: &mut Context<V>) -> Option<SharedString> {
    let view = cx.entity_id();
    show(view, LABEL_TICK, cx, |now, calendar| {
        format::moment(at, now, calendar)
    })
}

/// A caption such as "since 3:42 PM", kept current. See [`format::since`].
pub fn since<V: 'static>(at: Option<EpochMs>, cx: &mut Context<V>) -> Option<SharedString> {
    let view = cx.entity_id();
    show(view, LABEL_TICK, cx, |now, calendar| {
        format::since(at, now, calendar)
    })
}

/// The clock of something running since `start` ("12s", "3m", "1h 4m"),
/// hidden for its first 2 seconds and ticking each second. See
/// [`format::running_clock`].
pub fn running_clock<V: 'static>(
    start: Option<EpochMs>,
    cx: &mut Context<V>,
) -> Option<SharedString> {
    let view = cx.entity_id();
    show(view, CLOCK_TICK, cx, |now, _| {
        format::running_clock(start, now)
    })
}

/// The clock time of `at` ("3:42 PM" or "15:42"). It never changes, so the
/// view is not recorded. See [`format::clock_time`].
pub fn clock_time(at: Option<EpochMs>, cx: &mut App) -> Option<SharedString> {
    format::clock_time(at, &calendar(cx)).map(SharedString::from)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::automation::{Automation as _, Node, Role, Tree};
    use crate::testkit::{Harness, Options};
    use crate::time::Style;
    use gpui_kit::{
        AppContext as _, IntoElement, ParentElement as _, Render, TestAppContext, Window, div,
    };
    use std::cell::Cell;
    use std::rc::Rc;

    /// 2026-12-10T12:00:00Z, on both grids.
    const NOW: EpochMs = 1_796_904_000_000;
    const MINUTE: i64 = 60 * SECOND;

    #[derive(Clone, Copy)]
    enum Kind {
        Age,
        Ago,
        Line,
        Clock,
        Running,
    }

    /// A view that shows labels in rows, as a sidebar does.
    struct Probe {
        rows: Vec<(Kind, Option<EpochMs>)>,
        renders: usize,
    }

    impl Render for Probe {
        fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
            self.renders += 1;
            let rows: Vec<_> = self
                .rows
                .clone()
                .into_iter()
                .enumerate()
                .map(|(index, (kind, at))| {
                    let text = match kind {
                        Kind::Age => age(at, cx),
                        Kind::Ago => ago(at, cx),
                        Kind::Line => day_line(at, cx),
                        Kind::Clock => clock_time(at, cx),
                        Kind::Running => running_clock(at, cx),
                    }
                    .unwrap_or_default();
                    div().child(text.clone()).automation(Node::new(
                        format!("probe.{index}"),
                        Role::Text,
                        text,
                    ))
                })
                .collect();
            div()
                .children(rows)
                .automation(Node::new("probe", Role::List, "Labels"))
        }
    }

    fn mount(cx: &mut TestAppContext, rows: Vec<(Kind, Option<EpochMs>)>) -> Harness<Probe> {
        cx.update(|cx| {
            use_scheduler_clock(NOW, cx);
            set_calendar(Calendar::utc(Style::MONTH_FIRST_12H), cx);
        });
        Harness::mount(cx, Options::default(), |_, cx| {
            cx.new(|_| Probe { rows, renders: 0 })
        })
    }

    fn texts(tree: &Tree) -> Vec<String> {
        let mut rows: Vec<(String, String)> = tree
            .nodes
            .iter()
            .filter(|node| node.id.starts_with("probe."))
            .map(|node| (node.id.to_string(), node.label.to_string()))
            .collect();
        rows.sort();
        rows.into_iter().map(|(_, label)| label).collect()
    }

    /// Counts the times the probe is told to redraw.
    fn notifications(ui: &mut Harness<Probe>) -> Rc<Cell<usize>> {
        let count = Rc::new(Cell::new(0));
        let view = ui.view().clone();
        let counter = count.clone();
        ui.cx().update(|cx| {
            cx.observe(&view, move |_, _| counter.set(counter.get() + 1))
                .detach();
        });
        count
    }

    fn tick(ui: &mut Harness<Probe>) -> Option<EpochMs> {
        ui.cx().update(|cx| next_tick(cx))
    }

    fn watchers(ui: &mut Harness<Probe>) -> usize {
        ui.cx().update(|cx| cx.global::<Ticks>().watchers.len())
    }

    #[gpui_kit::test]
    fn an_age_changes_on_the_shared_tick_and_only_then(cx: &mut TestAppContext) {
        let mut ui = mount(cx, vec![(Kind::Age, Some(NOW - 40 * SECOND))]);
        assert_eq!(texts(&ui.frame()), ["now"]);
        // "now" ends 45 s after the time, at NOW + 5 s; the grid takes it to NOW + 30 s.
        assert_eq!(tick(&mut ui), Some(NOW + 30 * SECOND));
        let notified = notifications(&mut ui);

        ui.advance(Duration::from_secs(29));
        assert_eq!(notified.get(), 0, "nothing is due before the tick");
        // A redraw for another reason still reads the last grid instant.
        assert_eq!(texts(&ui.redraw()), ["now"]);

        ui.advance(Duration::from_secs(1));
        assert_eq!(notified.get(), 1, "the tick redraws the view once");
        assert_eq!(texts(&ui.redraw()), ["1m"]);
        // "1m" lasts until 2 minutes after the time, NOW + 80 s, on the grid NOW + 90 s.
        assert_eq!(tick(&mut ui), Some(NOW + 90 * SECOND));
    }

    #[gpui_kit::test]
    fn every_label_that_changes_flips_on_the_same_tick(cx: &mut TestAppContext) {
        let mut ui = mount(
            cx,
            vec![
                (Kind::Age, Some(NOW - 40 * SECOND)),
                (Kind::Age, Some(NOW - 15 * SECOND)),
                (Kind::Age, Some(NOW - 59 * MINUTE - 50 * SECOND)),
                (Kind::Ago, Some(NOW - 50 * SECOND)),
                (Kind::Age, Some(NOW - 3 * 24 * 60 * MINUTE)),
            ],
        );
        assert_eq!(texts(&ui.frame()), ["now", "now", "59m", "just now", "3d"]);
        assert_eq!(
            watchers(&mut ui),
            1,
            "one entry for the view, not one per row"
        );
        let notified = notifications(&mut ui);

        ui.advance(Duration::from_secs(30));
        assert_eq!(notified.get(), 1);
        assert_eq!(texts(&ui.redraw()), ["1m", "1m", "1h", "1m ago", "3d"]);
    }

    #[gpui_kit::test]
    fn ages_tick_at_the_cadence_of_their_magnitude(cx: &mut TestAppContext) {
        let mut ui = mount(cx, vec![(Kind::Age, Some(NOW - 3 * 60 * MINUTE))]);
        assert_eq!(texts(&ui.frame()), ["3h"]);
        // "3h" next changes an hour later: no wake-up before.
        assert_eq!(tick(&mut ui), Some(NOW + 60 * MINUTE));
        let notified = notifications(&mut ui);
        ui.advance(Duration::from_secs(59 * 60));
        assert_eq!(notified.get(), 0);
        ui.advance(Duration::from_secs(60));
        assert_eq!(notified.get(), 1);
        assert_eq!(texts(&ui.redraw()), ["4h"]);
    }

    #[gpui_kit::test]
    fn a_running_clock_ticks_each_second_then_each_minute(cx: &mut TestAppContext) {
        let mut ui = mount(cx, vec![(Kind::Running, Some(NOW))]);
        assert_eq!(texts(&ui.frame()), [""], "hidden for 2 seconds");
        assert_eq!(tick(&mut ui), Some(NOW + 2 * SECOND));
        ui.advance(Duration::from_secs(2));
        assert_eq!(texts(&ui.redraw()), ["2s"]);
        ui.advance(Duration::from_secs(1));
        assert_eq!(texts(&ui.redraw()), ["3s"]);
        ui.advance(Duration::from_secs(57));
        assert_eq!(texts(&ui.redraw()), ["1m"]);
        assert_eq!(tick(&mut ui), Some(NOW + 2 * MINUTE));
    }

    #[gpui_kit::test]
    fn nothing_wakes_once_no_label_is_shown(cx: &mut TestAppContext) {
        let mut ui = mount(cx, vec![(Kind::Age, Some(NOW - 40 * SECOND))]);
        ui.frame();
        assert!(tick(&mut ui).is_some());
        // The label leaves the screen; the view is forgotten at its next instant.
        ui.update(|probe, _, cx| {
            probe.rows.clear();
            cx.notify();
        });
        ui.redraw();
        ui.advance(Duration::from_secs(30));
        assert_eq!(tick(&mut ui), None, "no timer runs");
        assert_eq!(watchers(&mut ui), 0);

        let renders = ui.read(|probe, _| probe.renders);
        ui.advance(Duration::from_secs(24 * 60 * 60));
        assert_eq!(
            ui.read(|probe, _| probe.renders),
            renders,
            "no redraw in a day"
        );
    }

    #[gpui_kit::test]
    fn labels_that_never_change_set_no_timer(cx: &mut TestAppContext) {
        let old = Some(NOW - 400 * 24 * 60 * MINUTE);
        let mut ui = mount(cx, vec![(Kind::Clock, Some(NOW)), (Kind::Line, old)]);
        assert_eq!(texts(&ui.frame()), ["12:00 PM", "Nov 5, 2025, 12:00 PM"]);
        assert_eq!(tick(&mut ui), None);
    }

    #[gpui_kit::test]
    fn a_new_calendar_redraws_the_labels(cx: &mut TestAppContext) {
        let mut ui = mount(
            cx,
            vec![
                (Kind::Line, Some(NOW - 60 * MINUTE)),
                (Kind::Clock, Some(NOW)),
            ],
        );
        assert_eq!(texts(&ui.frame()), ["Dec 10, 11:00 AM", "12:00 PM"]);
        let notified = notifications(&mut ui);
        ui.cx()
            .update(|cx| set_calendar(Calendar::utc(Style::DAY_FIRST_24H), cx));
        ui.redraw();
        assert!(notified.get() >= 1, "the watching view is told");
        assert_eq!(texts(&ui.redraw()), ["10 Dec, 11:00", "12:00"]);
    }

    #[test]
    fn the_grid_rounds_down_to_read_and_up_to_wake() {
        assert_eq!(floor(NOW + 29_999, LABEL_TICK), NOW);
        assert_eq!(ceil(NOW + 1, LABEL_TICK), NOW + LABEL_TICK);
        assert_eq!(ceil(NOW, LABEL_TICK), NOW);
        assert_eq!(floor(-1, CLOCK_TICK), -CLOCK_TICK);
        assert_eq!(ceil(i64::MAX - 1, LABEL_TICK), i64::MAX, "saturates");
    }
}
