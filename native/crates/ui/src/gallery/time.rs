//! Gallery section: time labels, live.
//!
//! Each row shows one format for a time relative to the moment the section
//! opened, drawn through the shared tick, so the ages and the running clock
//! visibly advance while it stays open. The last rows write one instant in
//! both styles, the reference's and the usual European one, in the system's
//! time zone. Every value is an automation node `gallery.time.<row>`.

use crate::automation::{Automation as _, Node, Role};
use crate::theme::ActiveTheme as _;
use crate::time::format::{DAY, HOUR, MINUTE, SECOND, WEEK};
use crate::time::{self, Calendar, EpochMs, Style, format};
use crate::tokens::{space, text};
use gpui_kit::{
    App, AppContext as _, Context, Entity, FontWeight, IntoElement, ParentElement as _, Render,
    SharedString, Styled as _, Window, div,
};

pub struct TimeSection {
    opened: EpochMs,
}

impl TimeSection {
    pub fn new(cx: &mut App) -> Entity<Self> {
        let opened = on_the_grid(time::now(cx));
        cx.new(|_| Self { opened })
    }
}

/// `now` on the labels' grid. Labels read the time every 30 s
/// ([`time::LABEL_TICK`]), so an example anchored between two grid instants
/// would read short of what its row states ("Age, 5 min" as "4m") until the
/// next one, and the running clock would start in the future.
fn on_the_grid(now: EpochMs) -> EpochMs {
    now.div_euclid(time::LABEL_TICK) * time::LABEL_TICK
}

impl Render for TimeSection {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let opened = self.opened;
        let before = |elapsed: i64| Some(opened - elapsed);
        let calendar = time::calendar(cx);
        let styled = |style: Style| {
            let calendar = Calendar::new(calendar.zone.clone(), style);
            format::day_line(before(2 * DAY), opened, &calendar).text
        };
        let rows: Vec<(&str, &str, Option<SharedString>)> = vec![
            ("age.now", "Age, 10 s", time::age(before(10 * SECOND), cx)),
            (
                "age.minutes",
                "Age, 5 min",
                time::age(before(5 * MINUTE), cx),
            ),
            ("age.hours", "Age, 3 h", time::age(before(3 * HOUR), cx)),
            ("age.days", "Age, 2 days", time::age(before(2 * DAY), cx)),
            ("age.weeks", "Age, 3 weeks", time::age(before(3 * WEEK), cx)),
            (
                "age.months",
                "Age, 4 months",
                time::age(before(120 * DAY), cx),
            ),
            (
                "age.years",
                "Age, 2 years",
                time::age(before(730 * DAY), cx),
            ),
            (
                "age.pair",
                "Idle chat, 2 days and 3 h",
                time::age_pair(before(2 * DAY), before(3 * HOUR), cx),
            ),
            (
                "ago.minutes",
                "Relative, 5 min",
                time::ago(before(5 * MINUTE), cx),
            ),
            ("ago.day", "Relative, 1 day", time::ago(before(DAY), cx)),
            (
                "ago.date",
                "Relative, 10 days",
                time::ago(before(10 * DAY), cx),
            ),
            (
                "heading.today",
                "Day heading, now",
                time::day_heading(Some(opened), cx),
            ),
            (
                "heading.week",
                "Day heading, 3 days",
                time::day_heading(before(3 * DAY), cx),
            ),
            (
                "line",
                "Day line, 2 days",
                time::day_line(before(2 * DAY), cx),
            ),
            ("since", "Since, 2 h", time::since(before(2 * HOUR), cx)),
            (
                "clock",
                "Clock time, now",
                time::clock_time(Some(opened), cx),
            ),
            (
                "running",
                "Running clock",
                time::running_clock(Some(opened), cx),
            ),
            (
                "worked",
                "Finished turn, 2 min 14 s",
                Some(time::worked_for(Some(2 * MINUTE + 14 * SECOND)).into()),
            ),
            (
                "style.reference",
                "Month first, 12 hours",
                styled(Style::MONTH_FIRST_12H).map(Into::into),
            ),
            (
                "style.european",
                "Day first, 24 hours",
                styled(Style::DAY_FIRST_24H).map(Into::into),
            ),
        ];

        let colors = cx.theme().colors;
        div()
            .flex()
            .flex_col()
            .gap(space::SM)
            .child(
                div()
                    .pb(space::XS)
                    .text_size(text::SMALL.0)
                    .font_weight(FontWeight::MEDIUM)
                    .text_color(colors.text_tertiary)
                    .child("Time labels"),
            )
            .children(rows.into_iter().map(|(row, what, value)| {
                let value = value.unwrap_or_default();
                div()
                    .flex()
                    .items_center()
                    .gap(space::XL)
                    .child(
                        div()
                            .flex_1()
                            .text_size(text::SMALL.0)
                            .text_color(colors.text_secondary)
                            .child(what.to_string()),
                    )
                    .child(
                        div()
                            .flex_1()
                            .text_size(text::BODY.0)
                            .text_color(colors.text)
                            .child(value.clone())
                            .automation(Node::new(
                                format!("gallery.time.{row}"),
                                Role::Text,
                                value,
                            )),
                    )
            }))
            .automation(Node::new("gallery.time", Role::Region, "Time labels"))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testkit::{Harness, Options};
    use gpui_kit::TestAppContext;
    use std::time::Duration;

    /// 2026-12-10T12:00:00Z.
    const NOW: EpochMs = 1_796_904_000_000;

    #[gpui_kit::test]
    fn the_section_shows_every_format_and_keeps_it_current(cx: &mut TestAppContext) {
        cx.update(|cx| {
            time::use_scheduler_clock(NOW, cx);
            time::set_calendar(Calendar::utc(Style::MONTH_FIRST_12H), cx);
        });
        let mut ui = Harness::mount(cx, Options::default(), |_, cx| TimeSection::new(cx));
        let tree = ui.frame();
        let value = |row: &str| {
            tree.expect(&format!("gallery.time.{row}"))
                .label
                .to_string()
        };
        assert_eq!(value("age.now"), "now");
        assert_eq!(value("age.minutes"), "5m");
        assert_eq!(value("age.months"), "4mo");
        assert_eq!(value("age.years"), "2y");
        assert_eq!(value("age.pair"), "2d/3h");
        assert_eq!(value("ago.day"), "yesterday");
        assert_eq!(value("ago.date"), "Nov 30");
        assert_eq!(value("heading.today"), "Today");
        assert_eq!(value("heading.week"), "Monday");
        assert_eq!(value("line"), "Dec 8, 12:00 PM");
        assert_eq!(value("since"), "since 10:00 AM");
        assert_eq!(value("clock"), "12:00 PM");
        assert_eq!(value("running"), "");
        assert_eq!(value("worked"), "Worked for 2m 14s");
        assert_eq!(value("style.european"), "8 Dec, 12:00");
        assert_eq!(tree.expect("gallery.time").label.as_ref(), "Time labels");

        // Ages read the 30 s grid: "now" for 10 s ago turns at 45 s, shown at the 60 s tick.
        ui.advance(Duration::from_secs(50));
        let tree = ui.frame();
        let value = |row: &str| {
            tree.expect(&format!("gallery.time.{row}"))
                .label
                .to_string()
        };
        assert_eq!(value("age.now"), "now");
        assert_eq!(value("running"), "50s");
        ui.advance(Duration::from_secs(10));
        let tree = ui.frame();
        let value = |row: &str| {
            tree.expect(&format!("gallery.time.{row}"))
                .label
                .to_string()
        };
        assert_eq!(value("age.now"), "1m");
        assert_eq!(value("running"), "1m");
    }

    /// Opened between two instants of the labels' grid, each example still
    /// reads what its row states, and the running clock has started.
    #[gpui_kit::test]
    fn opened_off_the_grid_the_examples_read_as_stated(cx: &mut TestAppContext) {
        cx.update(|cx| {
            time::use_scheduler_clock(NOW + 17 * SECOND, cx);
            time::set_calendar(Calendar::utc(Style::MONTH_FIRST_12H), cx);
        });
        let mut ui = Harness::mount(cx, Options::default(), |_, cx| TimeSection::new(cx));
        let tree = ui.frame();
        let value = |row: &str| {
            tree.expect(&format!("gallery.time.{row}"))
                .label
                .to_string()
        };
        assert_eq!(value("age.minutes"), "5m");
        assert_eq!(value("age.hours"), "3h");
        assert_eq!(value("age.days"), "2d");
        assert_eq!(value("age.weeks"), "3w");
        assert_eq!(value("age.pair"), "2d/3h");
        assert_eq!(value("ago.minutes"), "5m ago");
        assert_eq!(value("ago.day"), "yesterday");
        assert_eq!(value("running"), "17s");
        assert_eq!(on_the_grid(NOW + 17 * SECOND), NOW);
    }
}
