//! A tool call's detail parts and its call line in a window (F-095): a call
//! line that opens is a button with its washes, ring and keys; the chips say
//! a failure in the danger hue; a cut error shows the rest on a click.

use gpui_kit::prelude::*;
use gpui_kit::{Context, IntoElement, Render, TestAppContext, Window, div, px};
use std::time::Duration;
use ui::activity_row::{CallLine, CallState};
use ui::automation::Role;
use ui::testkit::{Harness, Options, same_color};
use ui::tool_detail::{DetailChips, DetailSection, MetaChip};
use ui::{ActiveTheme as _, IconName, Status};

const CALL: &str = "pane.1.tool.c1";
const CHIPS: &str = "detail.chips";
const ERROR: &str = "detail.error";
const OUTPUT: &str = "detail.output";

#[derive(Default)]
struct Detail {
    opened: usize,
    whole: bool,
}

impl Render for Detail {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let open = cx.entity();
        let toggle = cx.entity();
        let error = if self.whole {
            "a long error, whole"
        } else {
            "a long error…"
        };
        div()
            .w(px(360.))
            .p(px(16.))
            .flex()
            .flex_col()
            .gap(px(8.))
            .child(
                CallLine::new(CALL, IconName::Terminal, "cargo test", "bash")
                    .state(CallState::Failed("exit 101".into()))
                    .command("tool.detail")
                    .on_open(move |_, _, cx| {
                        open.update(cx, |detail, cx| {
                            detail.opened += 1;
                            cx.notify();
                        })
                    }),
            )
            .child(DetailChips::new(
                CHIPS,
                vec![
                    MetaChip::new("tool", "bash"),
                    MetaChip::new("status", "Failed").danger(true),
                ],
            ))
            .child(DetailSection::text(OUTPUT, "Output", "test result: FAILED"))
            .child(
                DetailSection::text(ERROR, "Error", error)
                    .danger(true)
                    .clamped(self.whole)
                    .command("tool.error")
                    .on_toggle(move |_, _, cx| {
                        toggle.update(cx, |detail, cx| {
                            detail.whole = !detail.whole;
                            cx.notify();
                        })
                    }),
            )
    }
}

fn mount(cx: &TestAppContext) -> Harness<Detail> {
    Harness::mount(cx, Options::new(400., 400.), |_, cx| {
        cx.new(|_| Detail::default())
    })
}

#[gpui_kit::test]
fn a_call_line_that_opens_is_a_button_with_its_states(cx: &mut TestAppContext) {
    let mut ui = mount(cx);
    let tree = ui.frame();
    tree.assert_no_conflicts();
    let line = tree.expect(CALL);
    assert_eq!(line.role, Role::Button);
    assert_eq!(&*line.label, "cargo test");
    assert_eq!(line.description.as_deref(), Some("bash"));
    assert_eq!(line.value.as_deref(), Some("exit 101"));
    assert_eq!(line.command.as_deref(), Some("tool.detail"));

    // Hover lights it with the ghost wash.
    let rest = ui.fill_at(CALL);
    ui.hover(CALL);
    ui.advance(Duration::from_millis(300));
    ui.frame();
    assert!(ui.find(CALL).states.hovered);
    let lit = ui.fill_at(CALL);
    assert!(!same_color(rest, lit, 0.004), "the hover wash shows");

    ui.click(CALL);
    assert_eq!(ui.read(|detail, _| detail.opened), 1);

    // The keyboard: Tab reaches it with its ring, Enter and Space open it.
    ui.press("tab");
    let line = ui.find(CALL);
    assert!(line.states.focused && line.states.focus_visible);
    ui.press("enter");
    ui.press("space");
    assert_eq!(ui.read(|detail, _| detail.opened), 3);
}

#[gpui_kit::test]
fn the_chips_say_a_failure_in_the_danger_hue(cx: &mut TestAppContext) {
    let mut ui = mount(cx);
    let tree = ui.frame();
    assert_eq!(tree.expect(CHIPS).role, Role::List);
    let tool = tree.expect(&format!("{CHIPS}.tool"));
    assert_eq!(&*tool.label, "bash");
    assert_eq!(tool.value, None);
    let status = tree.expect(&format!("{CHIPS}.status"));
    assert_eq!(&*status.label, "Failed");
    assert_eq!(status.value.as_deref(), Some("danger"));
    let tint = ui.read(|_, cx| cx.theme().colors.hue(Status::Danger).tint);
    let painted = ui.fill_at(format!("{CHIPS}.status").as_str());
    let plate = ui.fill_at(format!("{CHIPS}.tool").as_str());
    assert!(!same_color(painted, plate, 0.004), "a failure is tinted");
    assert!(tint.a > 0.);
}

#[gpui_kit::test]
fn a_cut_error_shows_the_rest_on_a_click(cx: &mut TestAppContext) {
    let mut ui = mount(cx);
    let tree = ui.frame();
    let output = tree.expect(&format!("{OUTPUT}.text"));
    assert_eq!(&*output.label, "test result: FAILED");
    assert_eq!(output.command, None, "nothing to cut");
    assert_eq!(tree.expect(OUTPUT).role, Role::Region);
    let error = tree.expect(&format!("{ERROR}.text"));
    assert_eq!(error.command.as_deref(), Some("tool.error"));
    assert!(!error.states.expanded);
    ui.click(format!("{ERROR}.text").as_str());
    let error = ui.find(&format!("{ERROR}.text"));
    assert_eq!(&*error.label, "a long error, whole");
    assert!(error.states.expanded);
}
