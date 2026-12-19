//! Time labels, and the shared tick that keeps them current.
//!
//! Every age, relative time, date and clock the application shows comes from
//! here, so one vocabulary and one cadence apply everywhere:
//!
//! - [`format`] holds the labels as pure functions of a timestamp, the
//!   current time and a [`Calendar`], each with the instant its text next
//!   changes. Tests call them with any time and any calendar.
//! - [`Calendar::system`] reads the person's time zone and how their system
//!   writes clock times and dates (12 or 24 hours, day or month first).
//! - The functions at this level ([`age`], [`ago`], [`day_heading`],
//!   [`day_line`], [`since`], [`running_clock`] and the others) draw a label
//!   in a view's render and keep it current through one shared timer.
//!
//! # The shared tick
//!
//! Drawing a label records the view and the instant that label next changes.
//! One timer for the whole application waits for the earliest instant and
//! redraws only the views that are due, which record their next instants as
//! they draw. There is no timer per row, the cadence follows each label's
//! magnitude (every second for a young running clock, once a day for "3d"),
//! and with no label on screen no timer runs at all.
//!
//! Labels read the time on a grid, 30 s for ages, relative times and dates
//! (the reference's refresh), 1 s for running clocks, so every label on
//! screen agrees and the ones that change flip together on one tick.
//! [`use_scheduler_clock`] puts labels on the test scheduler's clock.
//!
//! ```ignore
//! fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
//!     let age = ui::time::age(self.session.updated_ms, cx);
//!     ListRow::new(id, title).when_some(age, |row, age| row.trailing(age))
//! }
//! ```

pub mod format;
mod system;
mod ticks;

pub use format::{Calendar, EpochMs, Label, Style, duration, worked_for};
pub use ticks::{
    CLOCK_TICK, LABEL_TICK, age, age_pair, ago, calendar, clock_time, day_heading, day_line,
    moment, next_tick, now, running_clock, set_calendar, since, use_scheduler_clock,
};
