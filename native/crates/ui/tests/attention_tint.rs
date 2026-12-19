//! A chat's copy in "Needs attention" tinted by its reason (F-048): the
//! dot and the caption take the hue the caller gives, and the caption says
//! which in the automation tree; then the calendar day "Until tomorrow"
//! ends on, across midnight and a daylight saving change.

use gpui_kit::prelude::*;
use gpui_kit::{Context, IntoElement, Render, TestAppContext, Window, div, px};
use jiff::tz::TimeZone;
use ui::ActiveTheme as _;
use ui::testkit::{Harness, Options, same_color};
use ui::theme::Status;
use ui::time::{Calendar, Style};
use ui::tokens::attention;
use ui::{ListRow, SessionLine, SessionState};

struct Rows;

const TINTS: [(&str, &str, Status); 3] = [
    ("rows.failed", "Failed", attention::FAILED),
    ("rows.finished", "Finished", attention::FINISHED),
    ("rows.approval", "Needs approval", attention::APPROVAL),
];

impl Render for Rows {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let mut column = div().w(px(320.)).p(px(8.)).flex().flex_col();
        for (id, words, tint) in TINTS {
            let line = SessionLine::new(id, SessionState::Waiting)
                .label(words)
                .age(Some("5m".into()))
                .caption(Some(words.into()))
                .tint(Some(tint));
            column = column.child(ListRow::new(id, "Ship the release").session(line, cx));
        }
        let plain = SessionLine::new("rows.plain", SessionState::Waiting)
            .label("Needs approval")
            .caption(Some("Needs approval".into()));
        column.child(ListRow::new("rows.plain", "Fix the build").session(plain, cx))
    }
}

#[gpui_kit::test]
fn the_dot_and_the_caption_take_the_reason_s_hue(cx: &mut TestAppContext) {
    let mut ui = Harness::mount(cx, Options::new(600., 400.), |_, cx| cx.new(|_| Rows));
    ui.advance(std::time::Duration::from_secs(1));
    let tree = ui.frame();
    let colors = ui.read(|_, cx| cx.theme().colors);
    for (id, words, tint) in TINTS {
        let caption = tree.expect(&format!("{id}.caption"));
        assert_eq!(caption.label, words);
        assert_eq!(
            caption.value.as_deref(),
            Some(ui::session_row::tint_key(tint))
        );
        let mark = tree.expect(&format!("{id}.mark"));
        assert_eq!(mark.value.as_deref(), Some("waiting"), "still waiting");
        let fill = ui.fill_at(format!("{id}.mark").as_str());
        assert!(
            same_color(fill, colors.hue(tint).solid, 0.02),
            "{id}: {fill:?}"
        );
    }
    // The hues of the reasons: waiting, danger, unread's progress.
    assert_eq!(attention::ANSWER, Status::Waiting);
    assert_eq!(attention::LIMIT, Status::Danger);
    assert_eq!(ui::session_row::tint_key(attention::FINISHED), "progress");
    // Without a tint, the waiting hue and no value.
    let plain = tree.expect("rows.plain.caption");
    assert_eq!(plain.value, None);
    let fill = ui.fill_at("rows.plain.mark");
    assert!(same_color(fill, colors.hue(Status::Waiting).solid, 0.02));
    // The danger dot differs from the waiting one: the hue is drawn.
    assert!(!same_color(
        colors.hue(attention::FAILED).solid,
        colors.hue(Status::Waiting).solid,
        0.02
    ));
}

/// Milliseconds of a local time in `zone`.
fn at(zone: &TimeZone, year: i16, month: i8, day: i8, hour: i8, minute: i8) -> i64 {
    jiff::civil::date(year, month, day)
        .at(hour, minute, 0, 0)
        .to_zoned_datetime(zone.clone())
        .unwrap()
        .timestamp()
        .as_millisecond()
}

#[test]
fn tomorrow_at_nine_is_the_next_calendar_day_in_local_time() {
    let zone = TimeZone::posix("CET-1CEST,M3.5.0,M10.5.0/3").unwrap();
    let calendar = Calendar::new(zone.clone(), Style::DAY_FIRST_24H);
    let nine = at(&zone, 2026, 12, 12, 9, 0);
    // Late in the evening, and in the morning before nine: the next day.
    assert_eq!(
        calendar.next_day_at(at(&zone, 2026, 12, 11, 23, 30), 9, 0),
        Some(nine)
    );
    assert_eq!(
        calendar.next_day_at(at(&zone, 2026, 12, 11, 8, 0), 9, 0),
        Some(nine)
    );
    // Just past midnight, local, it is already the 12th: the 13th.
    assert_eq!(
        calendar.next_day_at(at(&zone, 2026, 12, 12, 0, 30), 9, 0),
        Some(at(&zone, 2026, 12, 13, 9, 0))
    );
    // 23:30 UTC on the 11th is 00:30 on the 12th in Paris.
    let utc_evening = at(&TimeZone::UTC, 2026, 12, 11, 23, 30);
    assert_eq!(
        calendar.next_day_at(utc_evening, 9, 0),
        Some(at(&zone, 2026, 12, 13, 9, 0))
    );
    let utc = Calendar::utc(Style::DAY_FIRST_24H);
    assert_eq!(
        utc.next_day_at(utc_evening, 9, 0),
        Some(at(&TimeZone::UTC, 2026, 12, 12, 9, 0))
    );
    // Across the spring change, the night is an hour shorter: 09:00 is
    // still 09:00 local.
    let before = at(&zone, 2027, 3, 27, 22, 0);
    let after = calendar.next_day_at(before, 9, 0).unwrap();
    assert_eq!(after, at(&zone, 2027, 3, 28, 9, 0));
    assert_eq!(
        after - before,
        10 * 3_600_000,
        "eleven local hours, ten real"
    );
}
