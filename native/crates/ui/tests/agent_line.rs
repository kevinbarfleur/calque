//! The line of a sub-agent started, driven as a person drives it (F-108):
//! its sentence, its kind, at rest, working and failed; hover, press and the
//! keyboard's ring; a click, Enter and Space opening it.

use gpui_kit::prelude::*;
use gpui_kit::{Context, IntoElement, Render, TestAppContext, Window, div, px};
use std::cell::RefCell;
use std::rc::Rc;
use ui::automation::Role;
use ui::metrics::ACTIVITY_ROW;
use ui::testkit::{Harness, Options};
use ui::{ActiveTheme as _, AgentLine, AgentLineState};

struct Probe {
    opened: Rc<RefCell<Vec<&'static str>>>,
}

impl Probe {
    fn line(&self, key: &'static str, line: AgentLine) -> AgentLine {
        let opened = self.opened.clone();
        line.command("chat.open")
            .on_open(move |_, _, _| opened.borrow_mut().push(key))
    }
}

impl Render for Probe {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        div()
            .size_full()
            .p(px(40.))
            .bg(cx.theme().colors.surface)
            .child(
                div()
                    .w(px(600.))
                    .flex()
                    .flex_col()
                    .child(
                        self.line(
                            "rest",
                            AgentLine::new("probe.rest", "Started")
                                .chat(Some("Review the rows".into()))
                                .kind(Some("explore".into())),
                        ),
                    )
                    .child(
                        self.line(
                            "working",
                            AgentLine::new("probe.working", "Started")
                                .chat(Some("Explore the list".into()))
                                .state(AgentLineState::Working),
                        ),
                    )
                    .child(
                        self.line(
                            "failed",
                            AgentLine::new("probe.failed", "Started an agent")
                                .kind(Some("Measure the gaps".into()))
                                .state(AgentLineState::Failed("Unknown agent".into())),
                        ),
                    ),
            )
    }
}

fn probe(cx: &TestAppContext) -> Harness<Probe> {
    let mut ui = Harness::mount(cx, Options::new(800., 400.), |_, cx| {
        cx.new(|_| Probe {
            opened: Rc::default(),
        })
    });
    ui.settle();
    ui.frame();
    ui
}

#[gpui_kit::test]
fn a_line_says_what_was_started_in_each_state(cx: &mut TestAppContext) {
    let mut ui = probe(cx);
    let rest = ui.find("probe.rest");
    assert_eq!(rest.role, Role::Button);
    assert_eq!(rest.label.as_ref(), "Started Review the rows");
    assert_eq!(rest.description.as_deref(), Some("explore"));
    assert_eq!(rest.command.as_deref(), Some("chat.open"));
    assert!(!rest.states.busy);
    assert!(rest.bounds.height >= ACTIVITY_ROW.as_f32());
    let working = ui.find("probe.working");
    assert!(working.states.busy);
    assert_eq!(working.description.as_deref(), Some("In progress"));
    let failed = ui.find("probe.failed");
    assert_eq!(failed.label.as_ref(), "Started an agent");
    assert_eq!(failed.value.as_deref(), Some("Unknown agent"));
    assert!(!failed.states.busy);
}

#[gpui_kit::test]
fn the_pointer_and_the_keyboard_open_a_line(cx: &mut TestAppContext) {
    let mut ui = probe(cx);
    let rest = ui.fill_at("probe.rest");
    ui.hover("probe.rest");
    ui.advance(std::time::Duration::from_millis(300));
    assert!(ui.find("probe.rest").states.hovered);
    assert_ne!(rest, ui.fill_at("probe.rest"), "the hover wash shows");
    ui.mouse_down("probe.rest", gpui_kit::MouseButton::Left);
    assert!(ui.find("probe.rest").states.pressed);
    ui.mouse_up("probe.rest", gpui_kit::MouseButton::Left);
    for _ in 0..4 {
        if ui.find("probe.working").states.focused {
            break;
        }
        ui.press("tab");
    }
    let working = ui.find("probe.working");
    assert!(working.states.focused && working.states.focus_visible);
    ui.press("enter");
    ui.press("tab");
    ui.press("space");
    let opened = ui.read(|probe, _| probe.opened.borrow().clone());
    assert_eq!(opened, ["rest", "working", "failed"]);
}
