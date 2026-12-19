//! Notice rows in a window (F-098): a read notice with its glyph and time,
//! one that opens like a tool group, its cut detail that a click shows
//! whole, and the right click its owner hears on the detail.

use gpui_kit::prelude::*;
use gpui_kit::{Context, IntoElement, Render, TestAppContext, Window, div, px};
use ui::automation::Role;
use ui::notice_row::{NoticeDetail, NoticeGlyph, NoticeRow};
use ui::testkit::{Harness, Options};

const READ: &str = "pane.1.message.x1";
const OPENS: &str = "pane.1.message.x2";
const DETAIL: &str = "pane.1.message.x2.detail";

#[derive(Default)]
struct Notices {
    expanded: bool,
    whole: bool,
    toggles: Vec<bool>,
    details: usize,
    menus: usize,
}

impl Render for Notices {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let (toggle, more, menu) = (cx.entity(), cx.entity(), cx.entity());
        div()
            .w(px(400.))
            .p(px(16.))
            .flex()
            .flex_col()
            .child(
                NoticeRow::new(READ, "Stopped")
                    .time(Some("3:42 PM".into()))
                    .glyph(NoticeGlyph::Stopped),
            )
            .child(
                NoticeRow::new(OPENS, "Ran cargo test")
                    .time(Some("3:43 PM".into()))
                    .detail(Some(NoticeDetail {
                        text: if self.whole {
                            "all of it"
                        } else {
                            "some of…"
                        }
                        .into(),
                        clamps: true,
                        whole: self.whole,
                    }))
                    .expanded(self.expanded)
                    .command("notice.toggle")
                    .detail_command("notice.detail")
                    .on_toggle(move |open, _, cx| {
                        toggle.update(cx, |notices, cx| {
                            notices.toggles.push(open);
                            notices.expanded = open;
                            cx.notify();
                        })
                    })
                    .on_detail(move |_, cx| {
                        more.update(cx, |notices, cx| {
                            notices.details += 1;
                            notices.whole = !notices.whole;
                            cx.notify();
                        })
                    })
                    .on_secondary_click(move |_, _, cx| {
                        menu.update(cx, |notices, cx| {
                            notices.menus += 1;
                            cx.notify();
                        })
                    }),
            )
    }
}

fn mount(cx: &TestAppContext) -> Harness<Notices> {
    Harness::mount(cx, Options::new(440., 300.), |_, cx| {
        cx.new(|_| Notices::default())
    })
}

#[gpui_kit::test]
fn a_notice_without_detail_is_read_with_its_time(cx: &mut TestAppContext) {
    let mut ui = mount(cx);
    let tree = ui.frame();
    tree.assert_no_conflicts();
    let read = tree.expect(READ);
    assert_eq!(read.role, Role::Notice);
    assert_eq!(&*read.label, "Stopped");
    assert_eq!(read.description.as_deref(), Some("3:42 PM"));
    assert!(read.command.is_none());
    assert!(read.bounds.height >= ui::metrics::ACTIVITY_ROW.as_f32());
}

#[gpui_kit::test]
fn a_notice_with_a_detail_opens_and_its_cut_detail_shows_whole(cx: &mut TestAppContext) {
    let mut ui = mount(cx);
    let header = ui.find(OPENS);
    assert_eq!(header.role, Role::Button);
    assert_eq!(header.command.as_deref(), Some("notice.toggle"));
    assert_eq!(header.description.as_deref(), Some("3:43 PM"));
    assert!(!header.states.expanded);
    assert!(!ui.frame().contains(DETAIL));
    ui.click(OPENS);
    let detail = ui.find(DETAIL);
    assert_eq!(&*detail.label, "some of…");
    assert_eq!(detail.command.as_deref(), Some("notice.detail"));
    assert!(!detail.states.expanded);
    assert!(detail.bounds.y >= ui.find(OPENS).bounds.y);
    ui.click(DETAIL);
    let detail = ui.find(DETAIL);
    assert_eq!(&*detail.label, "all of it");
    assert!(detail.states.expanded);
    ui.right_click(DETAIL);
    assert_eq!(
        ui.read(|notices, _| (notices.details, notices.menus)),
        (1, 1)
    );
    // The keyboard folds it.
    ui.press("tab");
    ui.press("left");
    assert!(!ui.find(OPENS).states.expanded);
    assert_eq!(ui.read(|notices, _| notices.toggles.clone()), [true, false]);
}
