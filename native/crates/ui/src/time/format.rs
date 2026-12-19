//! Time labels as pure functions of a timestamp, the current time and the
//! person's calendar.
//!
//! Each label comes with the instant its text next changes, so the shared
//! tick redraws it exactly when it must and never on a guess. Nothing here
//! reads a clock or the system: every input is passed, so tests decide them.
//!
//! The vocabulary is the reference's (inventory PRM-68, LST-29, TRC-12,
//! TRC-27, TRP-42):
//!
//! | Function | Examples |
//! | --- | --- |
//! | [`age`] | "now", "5m", "2h", "3d", "2w", "3mo", "2y" |
//! | [`age_pair`] | "2d/3h": the chat's age, then its state's |
//! | [`ago`] | "just now", "5m ago", "2h ago", "yesterday", "4d ago", "Jun 3", "Jun 3, 2024" |
//! | [`day_heading`] | "Today", "Yesterday", "Wednesday", "Jun 3", "Jun 3, 2024" |
//! | [`day_line`] | "Dec 9, 3:42 PM", "Dec 9, 2025, 3:42 PM" |
//! | [`clock_time`] | "3:42 PM", or "15:42" on a 24-hour clock |
//! | [`moment`], [`since`] | "3:42 PM" on the same day, else the day line; "since 3:42 PM" |
//! | [`running_clock`] | nothing for 2 s, then "12s", "3m", "1h 4m" |
//! | [`duration`], [`worked_for`] | "2m 14s"; "Worked", "Worked for 2m 14s" |
//! | [`playback_time`] | "3:07", "1:02:09" |
//! | [`hour_label`] | "12 AM" to "11 PM", or "00:00" to "23:00" |
//!
//! Dates and clock times follow the person's [`Style`] (a 12 or 24-hour
//! clock, the day or the month first) where the reference hard-codes the
//! American form; the names stay English, like the rest of the interface.
//!
//! A missing, zero or negative timestamp gives no text, as in the reference.
//! A timestamp in the future (clock skew between the agent server and this
//! machine) reads as the present: "now", "just now", a hidden clock.

use jiff::civil::Date;
use jiff::tz::TimeZone;
use jiff::{Timestamp, ZonedDateTime};

/// Milliseconds since the Unix epoch, the unit the agent server sends.
pub type EpochMs = i64;

pub const SECOND: i64 = 1_000;
pub const MINUTE: i64 = 60 * SECOND;
pub const HOUR: i64 = 60 * MINUTE;
pub const DAY: i64 = 24 * HOUR;
pub const WEEK: i64 = 7 * DAY;

/// A compact age reads "now" below this.
const NOW_BELOW: i64 = 45 * SECOND;
/// Ages are counted in weeks below this, then in months.
const WEEKS_BELOW: i64 = 5 * WEEK;
/// The reference's month: whole days divided by 30.
const MONTH: i64 = 30 * DAY;
/// Ages are counted in years from here. The reference stops at months, so a
/// two-year-old chat read "24mo" there and "104w" in our first build (D-067).
/// A year is 365 days, the same fixed-length counting as the month.
const YEAR: i64 = 365 * DAY;
/// The last month count before the year unit takes over, so no "12mo" shows
/// for the five days between 360 and 365.
const LAST_MONTH: i64 = 11;
/// A running clock stays hidden this long, so a call that ends at once never
/// flashes one (TRP-42).
const CLOCK_HIDDEN_BELOW: i64 = 2 * SECOND;
/// Day lines are drawn only from 1 January 2000 UTC: an earlier time is a
/// missing or broken one (TRC-12).
const VISIBLE_FROM: EpochMs = 946_684_800_000;

const MONTHS: [&str; 12] = [
    "Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec",
];
const WEEKDAYS: [&str; 7] = [
    "Sunday",
    "Monday",
    "Tuesday",
    "Wednesday",
    "Thursday",
    "Friday",
    "Saturday",
];

/// How the person's system writes clock times and dates.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Style {
    /// A 24-hour clock ("15:42") rather than a 12-hour one ("3:42 PM").
    pub hour24: bool,
    /// Hours below ten written with two digits ("09:05").
    pub pad_hour: bool,
    /// The day before the month ("9 Dec") rather than after ("Dec 9").
    pub day_first: bool,
}

impl Style {
    /// The reference's writing: "Dec 9, 2025, 3:42 PM".
    pub const MONTH_FIRST_12H: Self = Self {
        hour24: false,
        pad_hour: false,
        day_first: false,
    };
    /// The usual writing in most of Europe: "9 Dec 2025, 15:42".
    pub const DAY_FIRST_24H: Self = Self {
        hour24: true,
        pad_hour: true,
        day_first: true,
    };

    /// A clock time: "3:42 PM", "15:42" or "09:05".
    fn clock(self, hour: i8, minute: i8) -> String {
        let (hour, suffix) = if self.hour24 {
            (hour, "")
        } else {
            (twelve_hour(hour), if hour < 12 { " AM" } else { " PM" })
        };
        if self.pad_hour {
            format!("{hour:02}:{minute:02}{suffix}")
        } else {
            format!("{hour}:{minute:02}{suffix}")
        }
    }

    /// A date with the month's short name: "Jun 3", "3 Jun", "Jun 3, 2024"
    /// or "3 Jun 2024".
    fn date(self, date: Date, with_year: bool) -> String {
        let month = MONTHS[(date.month() - 1) as usize];
        let day = date.day();
        match (self.day_first, with_year) {
            (false, false) => format!("{month} {day}"),
            (false, true) => format!("{month} {day}, {}", date.year()),
            (true, false) => format!("{day} {month}"),
            (true, true) => format!("{day} {month} {}", date.year()),
        }
    }
}

/// 0 and 12 read 12 on a 12-hour clock.
fn twelve_hour(hour: i8) -> i8 {
    match hour % 12 {
        0 => 12,
        other => other,
    }
}

/// Where labels are read: the time zone that decides the local day and the
/// clock time, and how they are written.
#[derive(Clone, Debug, PartialEq)]
pub struct Calendar {
    pub zone: TimeZone,
    pub style: Style,
}

impl Calendar {
    pub fn new(zone: TimeZone, style: Style) -> Self {
        Self { zone, style }
    }

    /// Coordinated universal time, written in `style`.
    pub fn utc(style: Style) -> Self {
        Self::new(TimeZone::UTC, style)
    }

    /// The local date and time of `at`, or `None` beyond the years the
    /// calendar covers (-9999 to 9999).
    fn local(&self, at: EpochMs) -> Option<ZonedDateTime> {
        let timestamp = Timestamp::from_millisecond(at).ok()?;
        Some(timestamp.to_zoned_datetime(self.zone.clone()))
    }

    /// The first instant of a local day. A day that skips midnight, at a
    /// daylight saving change, starts at its first existing instant.
    fn start_of(&self, date: Date) -> Option<EpochMs> {
        let start = date.to_zoned_datetime(self.zone.clone()).ok()?;
        Some(start.timestamp().as_millisecond())
    }

    /// The local midnight after `today`.
    fn next_midnight(&self, today: &ZonedDateTime) -> Option<EpochMs> {
        self.start_of(today.date().tomorrow().ok()?)
    }

    /// When a date label next changes: it carries the year once its year
    /// differs from the current one, which only the new year can change, and
    /// only while the date is not already in a past year.
    fn year_change(&self, then: &ZonedDateTime, today: &ZonedDateTime) -> Option<EpochMs> {
        if then.year() < today.year() {
            return None;
        }
        self.start_of(Date::new(today.year() + 1, 1, 1).ok()?)
    }

    /// The local day of `at`, to group rows by day (the reference's `dayKey`).
    pub fn day_of(&self, at: Option<EpochMs>) -> Option<Date> {
        Some(self.local(known(at)?)?.date())
    }

    /// The local clock time `hour`:`minute` on the calendar day after the
    /// one `at` falls on, such as "until tomorrow 09:00" (ROW-27). A time a
    /// daylight saving change skips is taken after the gap, and a time it
    /// repeats at its first instant. `None` beyond the calendar's years.
    pub fn next_day_at(&self, at: EpochMs, hour: i8, minute: i8) -> Option<EpochMs> {
        let tomorrow = self.local(at)?.date().tomorrow().ok()?;
        let time = jiff::civil::Time::new(hour, minute, 0, 0).ok()?;
        let local = tomorrow.to_datetime(time);
        Some(
            local
                .to_zoned_datetime(self.zone.clone())
                .ok()?
                .timestamp()
                .as_millisecond(),
        )
    }
}

/// A label and the instant its text next changes.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Label {
    /// What to draw, or `None` when there is nothing to show.
    pub text: Option<String>,
    /// When the text next changes, or `None` when it never does.
    pub changes_at: Option<EpochMs>,
}

impl Label {
    /// Nothing to show, ever: the timestamp is missing.
    pub const NONE: Self = Self {
        text: None,
        changes_at: None,
    };

    fn new(text: impl Into<String>, changes_at: Option<EpochMs>) -> Self {
        Self {
            text: Some(text.into()),
            changes_at,
        }
    }

    fn map(self, change: impl FnOnce(String) -> String) -> Self {
        Self {
            text: self.text.map(change),
            changes_at: self.changes_at,
        }
    }
}

/// A timestamp worth showing: the reference treats a missing or zero time as
/// unknown, and a negative one cannot come from a real clock.
fn known(at: Option<EpochMs>) -> Option<EpochMs> {
    at.filter(|at| *at > 0)
}

fn earliest(a: Option<EpochMs>, b: Option<EpochMs>) -> Option<EpochMs> {
    match (a, b) {
        (Some(a), Some(b)) => Some(a.min(b)),
        (one, None) | (None, one) => one,
    }
}

/// Whole local days from `from` to `to`, negative when `to` is earlier.
fn days_between(from: Date, to: Date) -> i64 {
    to.duration_since(from).as_hours() / 24
}

/// The compact age of an elapsed time, and the elapsed time at which that
/// text next changes.
fn compact(elapsed: i64) -> (String, i64) {
    if elapsed < NOW_BELOW {
        return ("now".into(), NOW_BELOW);
    }
    if elapsed < HOUR {
        // From 45 s the count starts at one minute.
        let minutes = (elapsed / MINUTE).max(1);
        return (format!("{minutes}m"), (minutes + 1) * MINUTE);
    }
    if elapsed < DAY {
        let hours = elapsed / HOUR;
        return (format!("{hours}h"), (hours + 1) * HOUR);
    }
    if elapsed < WEEK {
        let days = elapsed / DAY;
        return (format!("{days}d"), (days + 1) * DAY);
    }
    if elapsed < WEEKS_BELOW {
        let weeks = elapsed / WEEK;
        return (format!("{weeks}w"), (weeks + 1) * WEEK);
    }
    if elapsed < YEAR {
        let months = (elapsed / MONTH).min(LAST_MONTH);
        let next = if months < LAST_MONTH {
            (months + 1) * MONTH
        } else {
            YEAR
        };
        return (format!("{months}mo"), next);
    }
    let years = elapsed / YEAR;
    (format!("{years}y"), (years + 1).saturating_mul(YEAR))
}

/// How long ago `since` was, in the compact form of chat rows and chips:
/// "now" under 45 s, then minutes (at least "1m"), hours, days, weeks under
/// five weeks, 30-day months, and 365-day years.
pub fn age(since: Option<EpochMs>, now: EpochMs) -> Label {
    let Some(since) = known(since) else {
        return Label::NONE;
    };
    let (text, next) = compact(now.saturating_sub(since));
    Label::new(text, since.checked_add(next))
}

/// An idle chat's two ages, "2d/3h": since it started, then since its state
/// last changed (LST-29). Either alone when the other is unknown.
pub fn age_pair(started: Option<EpochMs>, since: Option<EpochMs>, now: EpochMs) -> Label {
    let (whole, state) = (age(started, now), age(since, now));
    let changes_at = earliest(whole.changes_at, state.changes_at);
    let text = match (whole.text, state.text) {
        (Some(whole), Some(state)) => Some(format!("{whole}/{state}")),
        (one, None) | (None, one) => one,
    };
    Label { text, changes_at }
}

/// How long ago `at` was, in words: "just now" under a minute, "5m ago",
/// "2h ago", then by local calendar day: "yesterday", "4d ago" within a week,
/// then the date, with the year when it is not the current one.
///
/// The reference counts "yesterday" as 24 to 48 hours ago, so a time from
/// two calendar days back could read "yesterday"; local days are used here.
pub fn ago(at: Option<EpochMs>, now: EpochMs, calendar: &Calendar) -> Label {
    let Some(at) = known(at) else {
        return Label::NONE;
    };
    let elapsed = now.saturating_sub(at);
    if elapsed < MINUTE {
        return Label::new("just now", at.checked_add(MINUTE));
    }
    if elapsed < HOUR {
        let minutes = elapsed / MINUTE;
        return Label::new(
            format!("{minutes}m ago"),
            at.checked_add((minutes + 1) * MINUTE),
        );
    }
    if elapsed < DAY {
        let hours = elapsed / HOUR;
        return Label::new(format!("{hours}h ago"), at.checked_add((hours + 1) * HOUR));
    }
    let (Some(then), Some(today)) = (calendar.local(at), calendar.local(now)) else {
        return Label::NONE;
    };
    let midnight = calendar.next_midnight(&today);
    match days_between(then.date(), today.date()) {
        // Only a day longer than 24 hours, at a daylight saving change, holds
        // a whole day of elapsed time.
        ..=0 => {
            let hours = elapsed / HOUR;
            Label::new(
                format!("{hours}h ago"),
                earliest(at.checked_add((hours + 1) * HOUR), midnight),
            )
        }
        1 => Label::new("yesterday", midnight),
        days @ 2..=6 => Label::new(format!("{days}d ago"), midnight),
        _ => Label::new(
            calendar
                .style
                .date(then.date(), then.year() != today.year()),
            calendar.year_change(&then, &today),
        ),
    }
}

/// The heading of a local day: "Today", "Yesterday", the weekday's full name
/// within a week, then the date, with the year when it is not the current
/// one. A day still ahead (clock skew) shows its date until it arrives.
pub fn day_heading(at: Option<EpochMs>, now: EpochMs, calendar: &Calendar) -> Label {
    let Some(at) = known(at) else {
        return Label::NONE;
    };
    let (Some(then), Some(today)) = (calendar.local(at), calendar.local(now)) else {
        return Label::NONE;
    };
    let midnight = calendar.next_midnight(&today);
    let date = || {
        calendar
            .style
            .date(then.date(), then.year() != today.year())
    };
    match days_between(then.date(), today.date()) {
        0 => Label::new("Today", midnight),
        1 => Label::new("Yesterday", midnight),
        2..=6 => {
            let weekday = then.weekday().to_sunday_zero_offset() as usize;
            Label::new(WEEKDAYS[weekday], midnight)
        }
        ..0 => Label::new(date(), midnight),
        _ => Label::new(date(), calendar.year_change(&then, &today)),
    }
}

/// The clock time of `at`: "3:42 PM", or "15:42" on a 24-hour clock. It never
/// changes, so it has no instant of change.
pub fn clock_time(at: Option<EpochMs>, calendar: &Calendar) -> Option<String> {
    let local = calendar.local(known(at)?)?;
    Some(calendar.style.clock(local.hour(), local.minute()))
}

/// The line above the first row of a day in a transcript: "Dec 9, 3:42 PM",
/// with the year when it is not the current one ("Dec 9, 2025, 3:42 PM").
/// Nothing before the year 2000 (TRC-12).
pub fn day_line(at: Option<EpochMs>, now: EpochMs, calendar: &Calendar) -> Label {
    let Some(at) = known(at).filter(|at| *at >= VISIBLE_FROM) else {
        return Label::NONE;
    };
    let (Some(then), Some(today)) = (calendar.local(at), calendar.local(now)) else {
        return Label::NONE;
    };
    let style = calendar.style;
    let text = format!(
        "{}, {}",
        style.date(then.date(), then.year() != today.year()),
        style.clock(then.hour(), then.minute())
    );
    Label::new(text, calendar.year_change(&then, &today))
}

/// When something happened, as precisely as a reader needs it: the clock time
/// on the same local day ("3:42 PM"), else the [`day_line`].
pub fn moment(at: Option<EpochMs>, now: EpochMs, calendar: &Calendar) -> Label {
    let Some(at) = known(at) else {
        return Label::NONE;
    };
    let (Some(then), Some(today)) = (calendar.local(at), calendar.local(now)) else {
        return Label::NONE;
    };
    if then.date() == today.date() {
        let text = calendar.style.clock(then.hour(), then.minute());
        return Label::new(text, calendar.next_midnight(&today));
    }
    day_line(Some(at), now, calendar)
}

/// A caption for a state that began at `at`: "since 3:42 PM", or
/// "since Dec 9, 3:42 PM" from another day.
pub fn since(at: Option<EpochMs>, now: EpochMs, calendar: &Calendar) -> Label {
    moment(at, now, calendar).map(|moment| format!("since {moment}"))
}

/// The clock of something still running: nothing for its first 2 seconds,
/// then "12s" under a minute, "3m" under an hour, then "1h 4m" (TRP-42).
pub fn running_clock(start: Option<EpochMs>, now: EpochMs) -> Label {
    let Some(start) = known(start) else {
        return Label::NONE;
    };
    let elapsed = now.saturating_sub(start);
    if elapsed < CLOCK_HIDDEN_BELOW {
        return Label {
            text: None,
            changes_at: start.checked_add(CLOCK_HIDDEN_BELOW),
        };
    }
    let (text, next) = if elapsed < MINUTE {
        let seconds = elapsed / SECOND;
        (format!("{seconds}s"), (seconds + 1) * SECOND)
    } else if elapsed < HOUR {
        let minutes = elapsed / MINUTE;
        (format!("{minutes}m"), (minutes + 1) * MINUTE)
    } else {
        let minutes = elapsed / MINUTE;
        (
            format!("{}h {}m", minutes / 60, minutes % 60),
            (minutes + 1) * MINUTE,
        )
    };
    Label::new(text, start.checked_add(next))
}

/// A finished span of time: "14s" under a minute, "2m 14s" under an hour,
/// then "1h 4m". Nothing under a second.
pub fn duration(milliseconds: i64) -> Option<String> {
    if milliseconds < SECOND {
        return None;
    }
    let seconds = milliseconds / SECOND;
    Some(if seconds < 60 {
        format!("{seconds}s")
    } else if seconds < 3_600 {
        format!("{}m {}s", seconds / 60, seconds % 60)
    } else {
        format!("{}h {}m", seconds / 3_600, seconds % 3_600 / 60)
    })
}

/// The label of a folded finished turn: "Worked for 2m 14s", or "Worked"
/// when the turn took under a second or its length is unknown (TRC-08).
pub fn worked_for(milliseconds: Option<i64>) -> String {
    match milliseconds.and_then(duration) {
        Some(duration) => format!("Worked for {duration}"),
        None => "Worked".into(),
    }
}

/// A position in a recording, in whole seconds: "3:07", and "1:02:09" from
/// an hour.
pub fn playback_time(milliseconds: i64) -> String {
    let seconds = milliseconds.max(0) / SECOND;
    let (hours, minutes, seconds) = (seconds / 3_600, seconds % 3_600 / 60, seconds % 60);
    if hours > 0 {
        format!("{hours}:{minutes:02}:{seconds:02}")
    } else {
        format!("{minutes}:{seconds:02}")
    }
}

/// An hour of the day on a chart axis: "12 AM" to "11 PM", or "00:00" to
/// "23:00" on a 24-hour clock. Hours past 23 wrap.
pub fn hour_label(hour: u8, style: Style) -> String {
    let hour = (hour % 24) as i8;
    if style.hour24 {
        style.clock(hour, 0)
    } else {
        let suffix = if hour < 12 { "AM" } else { "PM" };
        format!("{} {suffix}", twelve_hour(hour))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use jiff::tz::Offset;

    /// 2026-12-10T12:00:00Z, a Thursday.
    const NOW: EpochMs = 1_796_904_000_000;

    fn instant(text: &str) -> EpochMs {
        text.parse::<Timestamp>()
            .expect("a valid instant")
            .as_millisecond()
    }

    fn text(label: &Label) -> &str {
        label.text.as_deref().unwrap_or("")
    }

    fn utc() -> Calendar {
        Calendar::utc(Style::MONTH_FIRST_12H)
    }

    #[test]
    fn the_reference_instant_is_what_the_tests_say() {
        assert_eq!(instant("2026-12-10T12:00:00Z"), NOW);
        let local = utc().local(NOW).unwrap();
        assert_eq!(local.weekday().to_sunday_zero_offset(), 4, "a Thursday");
    }

    /// The age of something `elapsed` ago, and when it changes, relative to it.
    fn age_after(elapsed: i64) -> (String, Option<i64>) {
        let since = NOW - elapsed;
        let label = age(Some(since), NOW);
        (
            text(&label).to_string(),
            label.changes_at.map(|at| at - since),
        )
    }

    #[test]
    fn ages_cross_every_unit_at_the_reference_thresholds() {
        let cases: [(i64, &str); 30] = [
            (0, "now"),
            (44_999, "now"),
            (45_000, "1m"),
            (59_999, "1m"),
            (MINUTE, "1m"),
            (2 * MINUTE - 1, "1m"),
            (2 * MINUTE, "2m"),
            (HOUR - 1, "59m"),
            (HOUR, "1h"),
            (DAY - 1, "23h"),
            (DAY, "1d"),
            (WEEK - 1, "6d"),
            (WEEK, "1w"),
            (5 * WEEK - 1, "4w"),
            (5 * WEEK, "1mo"),
            (60 * DAY - 1, "1mo"),
            (60 * DAY, "2mo"),
            (330 * DAY - 1, "10mo"),
            (330 * DAY, "11mo"),
            (360 * DAY, "11mo"),
            (YEAR - 1, "11mo"),
            (YEAR, "1y"),
            (2 * YEAR - 1, "1y"),
            (2 * YEAR, "2y"),
            // D-067: two years of weeks, 104w in the first build.
            (104 * WEEK, "1y"),
            (10 * YEAR, "10y"),
            // Future times from clock skew read as the present.
            (-1, "now"),
            (-5 * MINUTE, "now"),
            (-10 * YEAR, "now"),
            (NOW - 1, "56y"),
        ];
        for (elapsed, expected) in cases {
            assert_eq!(age_after(elapsed).0, expected, "after {elapsed} ms");
        }
    }

    #[test]
    fn an_age_changes_exactly_when_its_text_does() {
        // Around every boundary, the instant of change is the first instant
        // with another text, and nothing changes before it.
        let boundaries = [
            0,
            45 * SECOND,
            MINUTE,
            2 * MINUTE,
            HOUR,
            DAY,
            WEEK,
            5 * WEEK,
            60 * DAY,
            330 * DAY,
            YEAR,
            2 * YEAR,
        ];
        let since = NOW - 400 * WEEK;
        for boundary in boundaries {
            for elapsed in [boundary - 1, boundary, boundary + 1] {
                let now = since + elapsed;
                let label = age(Some(since), now);
                let at = label.changes_at.expect("ages always change");
                assert!(at > now, "the change is ahead at {elapsed}");
                assert_eq!(age(Some(since), at - 1).text, label.text, "at {elapsed}");
                assert_ne!(age(Some(since), at).text, label.text, "at {elapsed}");
            }
        }
    }

    #[test]
    fn ages_name_when_they_change() {
        assert_eq!(age_after(0).1, Some(45 * SECOND));
        assert_eq!(age_after(-MINUTE).1, Some(45 * SECOND));
        assert_eq!(age_after(50 * SECOND).1, Some(2 * MINUTE));
        assert_eq!(age_after(5 * MINUTE).1, Some(6 * MINUTE));
        assert_eq!(age_after(59 * MINUTE).1, Some(HOUR));
        assert_eq!(age_after(3 * HOUR).1, Some(4 * HOUR));
        assert_eq!(age_after(6 * DAY).1, Some(WEEK));
        assert_eq!(age_after(4 * WEEK).1, Some(5 * WEEK));
        assert_eq!(age_after(40 * DAY).1, Some(60 * DAY));
        assert_eq!(age_after(340 * DAY).1, Some(YEAR));
        assert_eq!(age_after(3 * YEAR).1, Some(4 * YEAR));
    }

    #[test]
    fn unknown_times_show_nothing() {
        for missing in [None, Some(0), Some(-5)] {
            assert_eq!(age(missing, NOW), Label::NONE);
            assert_eq!(age_pair(missing, missing, NOW), Label::NONE);
            assert_eq!(ago(missing, NOW, &utc()), Label::NONE);
            assert_eq!(day_heading(missing, NOW, &utc()), Label::NONE);
            assert_eq!(day_line(missing, NOW, &utc()), Label::NONE);
            assert_eq!(moment(missing, NOW, &utc()), Label::NONE);
            assert_eq!(since(missing, NOW, &utc()), Label::NONE);
            assert_eq!(running_clock(missing, NOW), Label::NONE);
            assert_eq!(clock_time(missing, &utc()), None);
            assert_eq!(utc().day_of(missing), None);
        }
    }

    #[test]
    fn times_beyond_the_calendar_show_nothing_instead_of_failing() {
        let far = Some(i64::MAX / 2);
        assert_eq!(day_heading(far, NOW, &utc()), Label::NONE);
        assert_eq!(day_line(far, NOW, &utc()), Label::NONE);
        assert_eq!(clock_time(far, &utc()), None);
        // Relative forms read a far future as the present.
        assert_eq!(text(&age(far, NOW)), "now");
        assert_eq!(text(&ago(far, NOW, &utc())), "just now");
        // A start at the dawn of the epoch is old, not broken.
        assert_eq!(text(&age(Some(1), NOW)), "56y");
        assert_eq!(age(Some(1), i64::MAX).changes_at, None, "no overflow");
    }

    #[test]
    fn an_idle_chat_shows_both_ages() {
        let started = Some(NOW - 2 * DAY);
        let changed = Some(NOW - 3 * HOUR - MINUTE);
        let label = age_pair(started, changed, NOW);
        assert_eq!(text(&label), "2d/3h");
        // The state's age changes first.
        assert_eq!(label.changes_at, Some(NOW - MINUTE + HOUR));
        assert_eq!(text(&age_pair(started, None, NOW)), "2d");
        assert_eq!(text(&age_pair(None, changed, NOW)), "3h");
    }

    #[test]
    fn relative_times_cross_their_thresholds() {
        let calendar = utc();
        let cases: [(&str, &str); 16] = [
            ("2026-12-10T12:00:00Z", "just now"),
            ("2026-12-10T12:00:30Z", "just now"),
            ("2026-12-10T11:59:00.001Z", "just now"),
            ("2026-12-10T11:59:00Z", "1m ago"),
            ("2026-12-10T11:00:00.001Z", "59m ago"),
            ("2026-12-10T11:00:00Z", "1h ago"),
            ("2026-12-09T12:00:00.001Z", "23h ago"),
            ("2026-12-09T12:00:00Z", "yesterday"),
            ("2026-12-09T00:00:00Z", "yesterday"),
            ("2026-12-08T23:59:59Z", "2d ago"),
            ("2026-12-04T00:00:00Z", "6d ago"),
            ("2026-12-03T23:59:59Z", "Dec 3"),
            ("2026-06-03T09:00:00Z", "Jun 3"),
            ("2026-01-01T00:00:00Z", "Jan 1"),
            ("2025-12-31T23:59:59Z", "Dec 31, 2025"),
            ("1999-06-03T09:00:00Z", "Jun 3, 1999"),
        ];
        for (at, expected) in cases {
            let label = ago(Some(instant(at)), NOW, &calendar);
            assert_eq!(text(&label), expected, "for {at}");
        }
    }

    #[test]
    fn a_relative_time_changes_exactly_when_its_text_does() {
        let calendar = Calendar::new(
            TimeZone::get("America/New_York").expect("the bundled time zone database"),
            Style::MONTH_FIRST_12H,
        );
        let at = instant("2026-03-07T10:00:00Z");
        let mut now = at - MINUTE;
        let mut texts = Vec::new();
        // Walk from before the time to a year after it, change by change,
        // across the spring daylight saving change of 8 March.
        while let Some(next) = ago(Some(at), now, &calendar).changes_at {
            let label = ago(Some(at), now, &calendar);
            assert!(next > now);
            assert_eq!(ago(Some(at), next - 1, &calendar).text, label.text);
            assert_ne!(ago(Some(at), next, &calendar).text, label.text);
            texts.push(label.text.unwrap());
            now = next;
            assert!(texts.len() < 200, "the walk ends");
        }
        assert_eq!(texts.first().map(String::as_str), Some("just now"));
        assert!(texts.contains(&"yesterday".to_string()));
        assert!(texts.contains(&"6d ago".to_string()));
        assert_eq!(texts.last().map(String::as_str), Some("Mar 7"));
        assert_eq!(text(&ago(Some(at), now, &calendar)), "Mar 7, 2026");
    }

    #[test]
    fn yesterday_follows_local_days_in_the_persons_zone() {
        // 22:30 in Paris on the 8th (21:30 UTC) is two local days before
        // 00:30 on the 10th, although only 26 hours have passed.
        let paris = Calendar::new(TimeZone::get("Europe/Paris").unwrap(), Style::DAY_FIRST_24H);
        let now = instant("2026-12-09T23:30:00Z");
        assert_eq!(
            text(&ago(Some(instant("2026-12-08T21:30:00Z")), now, &paris)),
            "2d ago"
        );
        assert_eq!(
            text(&ago(Some(instant("2026-12-08T23:30:00Z")), now, &paris)),
            "yesterday"
        );
        // In UTC the first one is still yesterday.
        assert_eq!(
            text(&ago(Some(instant("2026-12-08T21:30:00Z")), now, &utc())),
            "yesterday"
        );
        assert_eq!(
            text(&ago(Some(instant("2026-11-30T12:00:00Z")), now, &paris)),
            "30 Nov"
        );
    }

    #[test]
    fn a_day_longer_than_24_hours_counts_hours_until_midnight() {
        // New York falls back on 1 November 2026: that local day lasts 25 hours.
        let new_york = Calendar::new(
            TimeZone::get("America/New_York").unwrap(),
            Style::MONTH_FIRST_12H,
        );
        let at = instant("2026-11-01T04:10:00Z"); // 00:10 EDT
        let now = instant("2026-11-02T04:40:00Z"); // 23:40 EST, the same day
        let label = ago(Some(at), now, &new_york);
        assert_eq!(text(&label), "24h ago");
        assert_eq!(label.changes_at, Some(instant("2026-11-02T05:00:00Z")));
        assert_eq!(
            text(&ago(Some(at), instant("2026-11-02T05:00:00Z"), &new_york)),
            "yesterday"
        );
    }

    #[test]
    fn day_headings_name_local_days() {
        let calendar = utc();
        let cases: [(&str, &str); 11] = [
            ("2026-12-10T23:59:59Z", "Today"),
            ("2026-12-10T00:00:00Z", "Today"),
            ("2026-12-09T23:59:59Z", "Yesterday"),
            ("2026-12-09T00:00:00Z", "Yesterday"),
            ("2026-12-08T12:00:00Z", "Tuesday"),
            ("2026-12-04T00:00:00Z", "Friday"),
            ("2026-12-03T23:59:59Z", "Dec 3"),
            ("2026-01-01T00:00:00Z", "Jan 1"),
            ("2025-06-03T00:00:00Z", "Jun 3, 2025"),
            // A day still ahead shows its date.
            ("2026-12-11T00:00:00Z", "Dec 11"),
            ("2027-01-01T00:00:00Z", "Jan 1, 2027"),
        ];
        for (at, expected) in cases {
            let label = day_heading(Some(instant(at)), NOW, &calendar);
            assert_eq!(text(&label), expected, "for {at}");
        }
        let day_first = Calendar::utc(Style::DAY_FIRST_24H);
        let older = Some(instant("2025-06-03T00:00:00Z"));
        assert_eq!(text(&day_heading(older, NOW, &day_first)), "3 Jun 2025");
    }

    #[test]
    fn day_headings_change_at_local_midnight_and_at_the_new_year() {
        let calendar = Calendar::new(
            TimeZone::fixed(Offset::constant(-5)),
            Style::MONTH_FIRST_12H,
        );
        // 12:00 UTC is 07:00 at UTC-5; its next midnight is 05:00 UTC.
        let midnight = Some(instant("2026-12-11T05:00:00Z"));
        let today = day_heading(Some(NOW), NOW, &calendar);
        assert_eq!((text(&today), today.changes_at), ("Today", midnight));
        let ahead = day_heading(Some(NOW + DAY), NOW, &calendar);
        assert_eq!((text(&ahead), ahead.changes_at), ("Dec 11", midnight));
        let old = day_heading(Some(instant("2026-06-03T12:00:00Z")), NOW, &calendar);
        assert_eq!(old.changes_at, Some(instant("2027-01-01T05:00:00Z")));
        let older = day_heading(Some(instant("2025-06-03T12:00:00Z")), NOW, &calendar);
        assert_eq!(older.changes_at, None, "a past year's date never changes");
    }

    #[test]
    fn day_lines_carry_the_clock_and_a_differing_year() {
        let calendar = utc();
        let line = |at: &str| day_line(Some(instant(at)), NOW, &calendar);
        assert_eq!(text(&line("2026-12-09T15:42:00Z")), "Dec 9, 3:42 PM");
        assert_eq!(text(&line("2025-12-09T15:42:00Z")), "Dec 9, 2025, 3:42 PM");
        assert_eq!(text(&line("2026-12-10T00:05:00Z")), "Dec 10, 12:05 AM");
        assert_eq!(text(&line("2026-12-10T12:59:00Z")), "Dec 10, 12:59 PM");
        assert_eq!(text(&line("2000-01-01T00:00:00Z")), "Jan 1, 2000, 12:00 AM");
        assert_eq!(line("1999-12-31T23:59:59Z"), Label::NONE, "before 2000");
        assert_eq!(
            line("2026-12-09T15:42:00Z").changes_at,
            Some(instant("2027-01-01T00:00:00Z"))
        );
        let european = Calendar::utc(Style::DAY_FIRST_24H);
        let at = Some(instant("2025-12-09T09:05:00Z"));
        assert_eq!(text(&day_line(at, NOW, &european)), "9 Dec 2025, 09:05");
    }

    #[test]
    fn clock_times_follow_the_persons_clock() {
        let at = |text: &str| Some(instant(text));
        let us = utc();
        assert_eq!(
            clock_time(at("2026-12-10T09:05:00Z"), &us).unwrap(),
            "9:05 AM"
        );
        assert_eq!(
            clock_time(at("2026-12-10T00:00:00Z"), &us).unwrap(),
            "12:00 AM"
        );
        assert_eq!(
            clock_time(at("2026-12-10T12:00:00Z"), &us).unwrap(),
            "12:00 PM"
        );
        assert_eq!(
            clock_time(at("2026-12-10T23:59:00Z"), &us).unwrap(),
            "11:59 PM"
        );
        let european = Calendar::utc(Style::DAY_FIRST_24H);
        assert_eq!(
            clock_time(at("2026-12-10T09:05:00Z"), &european).unwrap(),
            "09:05"
        );
        assert_eq!(
            clock_time(at("2026-12-10T23:59:00Z"), &european).unwrap(),
            "23:59"
        );
        let unpadded = Calendar::utc(Style {
            pad_hour: false,
            ..Style::DAY_FIRST_24H
        });
        assert_eq!(
            clock_time(at("2026-12-10T09:05:00Z"), &unpadded).unwrap(),
            "9:05"
        );
        // The zone decides the hour: 23:30 UTC is 00:30 the next day in Paris.
        let paris = Calendar::new(TimeZone::get("Europe/Paris").unwrap(), Style::DAY_FIRST_24H);
        assert_eq!(
            clock_time(at("2026-12-10T23:30:00Z"), &paris).unwrap(),
            "00:30"
        );
        assert_eq!(
            paris.day_of(at("2026-12-10T23:30:00Z")),
            Some(Date::constant(2026, 12, 11))
        );
    }

    #[test]
    fn moments_drop_the_date_on_the_same_day() {
        let calendar = utc();
        let today = moment(Some(instant("2026-12-10T08:15:00Z")), NOW, &calendar);
        assert_eq!(text(&today), "8:15 AM");
        assert_eq!(today.changes_at, Some(instant("2026-12-11T00:00:00Z")));
        let earlier = Some(instant("2026-12-09T08:15:00Z"));
        assert_eq!(text(&moment(earlier, NOW, &calendar)), "Dec 9, 8:15 AM");
        assert_eq!(
            text(&since(earlier, NOW, &calendar)),
            "since Dec 9, 8:15 AM"
        );
        assert_eq!(
            text(&since(
                Some(instant("2026-12-10T11:59:00Z")),
                NOW,
                &calendar
            )),
            "since 11:59 AM"
        );
    }

    #[test]
    fn running_clocks_appear_after_two_seconds_and_tick() {
        let start = NOW;
        let clock = |elapsed: i64| running_clock(Some(start), start + elapsed);
        let cases: [(i64, Option<&str>, i64); 12] = [
            (-3 * SECOND, None, 2 * SECOND),
            (0, None, 2 * SECOND),
            (1_999, None, 2 * SECOND),
            (2 * SECOND, Some("2s"), 3 * SECOND),
            (12_500, Some("12s"), 13 * SECOND),
            (MINUTE - 1, Some("59s"), MINUTE),
            (MINUTE, Some("1m"), 2 * MINUTE),
            (3 * MINUTE + 30 * SECOND, Some("3m"), 4 * MINUTE),
            (HOUR - 1, Some("59m"), HOUR),
            (HOUR, Some("1h 0m"), HOUR + MINUTE),
            (HOUR + 4 * MINUTE, Some("1h 4m"), HOUR + 5 * MINUTE),
            (26 * HOUR + 59 * MINUTE, Some("26h 59m"), 27 * HOUR),
        ];
        for (elapsed, expected, next) in cases {
            let label = clock(elapsed);
            assert_eq!(label.text.as_deref(), expected, "after {elapsed} ms");
            assert_eq!(label.changes_at, Some(start + next), "after {elapsed} ms");
        }
    }

    #[test]
    fn finished_turns_say_how_long_they_worked() {
        assert_eq!(worked_for(None), "Worked");
        assert_eq!(worked_for(Some(-1)), "Worked");
        assert_eq!(worked_for(Some(999)), "Worked");
        assert_eq!(worked_for(Some(SECOND)), "Worked for 1s");
        assert_eq!(worked_for(Some(MINUTE - 1)), "Worked for 59s");
        assert_eq!(worked_for(Some(MINUTE)), "Worked for 1m 0s");
        assert_eq!(
            worked_for(Some(2 * MINUTE + 14 * SECOND)),
            "Worked for 2m 14s"
        );
        assert_eq!(worked_for(Some(HOUR - 1)), "Worked for 59m 59s");
        assert_eq!(worked_for(Some(HOUR)), "Worked for 1h 0m");
        assert_eq!(
            worked_for(Some(HOUR + 4 * MINUTE + 59 * SECOND)),
            "Worked for 1h 4m"
        );
        assert_eq!(duration(30 * HOUR).as_deref(), Some("30h 0m"));
    }

    #[test]
    fn playback_positions_add_hours_from_sixty_minutes() {
        assert_eq!(playback_time(-5), "0:00");
        assert_eq!(playback_time(999), "0:00");
        assert_eq!(playback_time(3 * MINUTE + 7 * SECOND + 900), "3:07");
        assert_eq!(playback_time(HOUR - 1), "59:59");
        assert_eq!(playback_time(HOUR), "1:00:00");
        assert_eq!(playback_time(HOUR + 2 * MINUTE + 9 * SECOND), "1:02:09");
    }

    #[test]
    fn hour_labels_cover_the_day() {
        let twelve: Vec<String> = (0..24)
            .map(|hour| hour_label(hour, Style::MONTH_FIRST_12H))
            .collect();
        assert_eq!(twelve[0], "12 AM");
        assert_eq!(twelve[1], "1 AM");
        assert_eq!(twelve[11], "11 AM");
        assert_eq!(twelve[12], "12 PM");
        assert_eq!(twelve[23], "11 PM");
        assert_eq!(hour_label(0, Style::DAY_FIRST_24H), "00:00");
        assert_eq!(hour_label(13, Style::DAY_FIRST_24H), "13:00");
        assert_eq!(hour_label(24, Style::DAY_FIRST_24H), "00:00", "wraps");
    }

    #[test]
    fn labels_are_the_same_whatever_the_machine_runs_in() {
        // Only the calendar passed in decides a label: the same inputs give
        // the same text in any process locale or zone.
        let at = Some(instant("2026-12-09T15:42:00Z"));
        let calendar = Calendar::new(
            TimeZone::fixed(Offset::constant(14)),
            Style::MONTH_FIRST_12H,
        );
        assert_eq!(text(&day_line(at, NOW, &calendar)), "Dec 10, 5:42 AM");
        let calendar = Calendar::new(
            TimeZone::fixed(Offset::constant(-12)),
            Style::MONTH_FIRST_12H,
        );
        assert_eq!(text(&day_line(at, NOW, &calendar)), "Dec 9, 3:42 AM");
    }
}
