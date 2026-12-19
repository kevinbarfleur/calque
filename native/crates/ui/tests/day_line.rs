//! The day line in a window (F-097): a heading named by its day, centred
//! in its column, in the small size, with its room above and under.

use gpui_kit::prelude::*;
use gpui_kit::{Context, IntoElement, Render, TestAppContext, Window, div, px};
use ui::DayLine;
use ui::automation::Role;
use ui::metrics::{DAY_LINE_BOTTOM, DAY_LINE_TOP};
use ui::testkit::{Harness, Options};

const LINE: &str = "pane.1.message.m1.day";

struct Column;

impl Render for Column {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div()
            .w(px(400.))
            .flex()
            .flex_col()
            .child(DayLine::new(LINE, "Dec 9, 2025, 3:42 PM"))
            .child(div().id("row").h(px(20.)))
    }
}

#[gpui_kit::test]
fn the_line_is_a_centred_heading_over_its_row(cx: &mut TestAppContext) {
    let mut ui = Harness::mount(cx, Options::new(400., 200.), |_, cx| cx.new(|_| Column));
    let tree = ui.frame();
    tree.assert_no_conflicts();
    let line = tree.expect(LINE);
    assert_eq!(line.role, Role::Heading);
    assert_eq!(&*line.label, "Dec 9, 2025, 3:42 PM");
    // Centred: as much room on each side.
    let left = line.bounds.x;
    let right = 400. - (line.bounds.x + line.bounds.width);
    assert!((left - right).abs() < 1., "{left} {right}");
    // The small line height, with its room above.
    assert_eq!(line.bounds.height, ui::tokens::text::SMALL.1.as_f32());
    assert_eq!(line.bounds.y, DAY_LINE_TOP.as_f32());
    assert!(DAY_LINE_BOTTOM.as_f32() > 0.);
}
