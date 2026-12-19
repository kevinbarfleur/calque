//! Alerts in a window, driven like a person would, and the queue and
//! defaults on their own.

use super::{Alert, AlertButton, AlertRole, Alerts, Prompt, Queue, Reply};
use crate::automation::{Role, Tree};
use crate::motion::duration;
use crate::testkit::{Harness, Options};
use crate::theme::ActiveTheme as _;
use crate::{AlertHost, Button};
use gpui_kit::{
    AppContext as _, Context, Entity, IntoElement, ParentElement as _, Render, SharedString,
    Styled as _, TestAppContext, Window, div, point, px,
};
use std::cell::RefCell;
use std::rc::Rc;
use std::time::Duration;

const HOST: &str = "probe.alert";
const RAISE: &str = "probe.raise";

type Log = Rc<RefCell<Vec<String>>>;

/// A window with a button and the alert host.
struct Probe {
    alerts: Entity<Alerts>,
}

impl Render for Probe {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        div()
            .size_full()
            .p(px(40.))
            .bg(cx.theme().colors.surface)
            .child(Button::new(RAISE, "Raise"))
            .child(AlertHost::new(HOST, &self.alerts))
    }
}

fn mount(cx: &TestAppContext) -> Harness<Probe> {
    Harness::mount(cx, Options::default(), |_, cx| {
        let alerts = cx.new(|_| Alerts::new());
        cx.new(|_| Probe { alerts })
    })
}

/// Raises `alert` as the person's press on the raise button would.
fn raise(ui: &mut Harness<Probe>, alert: Alert) {
    ui.click(RAISE);
    let alerts = ui.read(|probe, _| probe.alerts.clone());
    ui.cx()
        .update(|cx| alerts.update(cx, |alerts, cx| alerts.show(alert, cx)));
    settle(ui);
}

fn settle(ui: &mut Harness<Probe>) {
    ui.frame();
    ui.advance(duration::DIALOG_MOVE);
    ui.frame();
}

fn queued(ui: &mut Harness<Probe>) -> usize {
    ui.read(|probe, cx| probe.alerts.read(cx).len())
}

/// A button that writes its reply to the log.
fn logged(log: &Log, button: AlertButton) -> AlertButton {
    let log = log.clone();
    button.on_press(move |reply: &Reply, _, _| {
        let entry = match &reply.text {
            Some(text) => format!("{}:{text}", reply.button),
            None => reply.button.to_string(),
        };
        log.borrow_mut().push(entry);
    })
}

fn focused(tree: &Tree) -> Option<String> {
    tree.nodes
        .iter()
        .find(|node| node.states.focused && node.id.as_ref() != HOST)
        .map(|node| node.id.to_string())
}

fn delete_chat(log: &Log) -> Alert {
    Alert::new("Delete chat?")
        .message("The conversation is removed from the agent server.")
        .button(logged(log, AlertButton::cancel("cancel", "Cancel")))
        .button(logged(
            log,
            AlertButton::new("delete", "Delete").destructive(),
        ))
}

#[gpui_kit::test]
fn a_destructive_confirmation_cancels_on_escape_and_deletes_on_its_button(cx: &mut TestAppContext) {
    let log = Log::default();
    let mut ui = mount(cx);
    raise(&mut ui, delete_chat(&log));
    let tree = ui.frame();
    tree.assert_no_conflicts();
    let dialog = tree.expect(HOST);
    assert_eq!(dialog.role, Role::AlertDialog);
    assert!(dialog.states.modal);
    assert_eq!(dialog.label.as_ref(), "Delete chat?");
    assert_eq!(
        dialog.description.as_deref(),
        Some("The conversation is removed from the agent server.")
    );
    assert_eq!(dialog.bounds.width, 400.);
    assert!(
        !tree.contains("probe.alert.close"),
        "an alert has no close button"
    );
    let cancel = tree.expect("probe.alert.action.cancel").bounds;
    let delete = tree.expect("probe.alert.action.delete").bounds;
    assert!(cancel.x < delete.x);
    // The keyboard is on Cancel, the first stop.
    assert_eq!(focused(&tree).as_deref(), Some("probe.alert.action.cancel"));

    ui.press("escape");
    assert_eq!(*log.borrow(), ["cancel"]);
    assert_eq!(queued(&mut ui), 0);
    settle(&mut ui);
    let tree = ui.frame();
    assert!(!tree.contains(HOST));
    assert!(tree.expect(RAISE).states.focused, "the keyboard comes back");

    raise(&mut ui, delete_chat(&log));
    ui.click("probe.alert.action.delete");
    assert_eq!(*log.borrow(), ["cancel", "delete"]);
    // A press on the scrim of the next one cancels it.
    settle(&mut ui);
    raise(&mut ui, delete_chat(&log));
    ui.click(point(px(10.), px(780.)));
    assert_eq!(*log.borrow(), ["cancel", "delete", "cancel"]);
}

#[gpui_kit::test]
fn alerts_wait_in_line_and_the_next_one_shows_at_once(cx: &mut TestAppContext) {
    let log = Log::default();
    let mut ui = mount(cx);
    let first = Alert::new("First").button(logged(&log, AlertButton::new("one", "One")));
    let second = Alert::new("Second")
        .button(logged(&log, AlertButton::cancel("not-now", "Not now")))
        .button(logged(&log, AlertButton::new("two", "Two")));
    raise(&mut ui, first);
    let alerts = ui.read(|probe, _| probe.alerts.clone());
    ui.cx()
        .update(|cx| alerts.update(cx, |alerts, cx| alerts.show(second, cx)));
    assert_eq!(queued(&mut ui), 2);
    assert_eq!(ui.find(HOST).label.as_ref(), "First");

    ui.click("probe.alert.action.one");
    // No exit between them: the second shows on the next frames, with the
    // keyboard on its first stop.
    ui.frame();
    ui.frame();
    let tree = ui.frame();
    assert_eq!(tree.expect(HOST).label.as_ref(), "Second");
    assert!(!tree.contains("probe.alert.action.one"));
    assert_eq!(
        focused(&tree).as_deref(),
        Some("probe.alert.action.not-now")
    );
    ui.click("probe.alert.action.two");
    assert_eq!(*log.borrow(), ["one", "two"]);
    assert_eq!(queued(&mut ui), 0);
}

/// The card's horizontal place through the next 400 ms.
fn course(ui: &mut Harness<Probe>) -> Vec<f32> {
    (0..40)
        .map(|_| {
            let x = ui.frame().expect(HOST).bounds.x;
            ui.advance(Duration::from_millis(10));
            x
        })
        .collect()
}

#[gpui_kit::test]
fn an_alert_that_must_be_answered_shakes_instead_of_closing(cx: &mut TestAppContext) {
    let log = Log::default();
    let dismissed = Rc::new(RefCell::new(0));
    let mut ui = mount(cx);
    let must = Alert::new("Discard changes?")
        .cancelable(false)
        .button(logged(&log, AlertButton::new("keep", "Keep editing")))
        .button(logged(
            &log,
            AlertButton::new("discard", "Discard").destructive(),
        ));
    raise(&mut ui, must);
    let rest = ui.find(HOST).bounds.x;
    ui.press("escape");
    assert!(course(&mut ui).iter().any(|x| (x - rest).abs() > 1.));
    ui.click(point(px(10.), px(780.)));
    assert!(course(&mut ui).iter().any(|x| (x - rest).abs() > 1.));
    assert_eq!(queued(&mut ui), 1);
    assert!(log.borrow().is_empty());
    ui.click("probe.alert.action.keep");
    assert_eq!(*log.borrow(), ["keep"]);

    // A cancelable alert without a cancel button closes and says so.
    settle(&mut ui);
    let counter = dismissed.clone();
    let may = Alert::new("Preview unavailable").on_dismiss(move |_, _| *counter.borrow_mut() += 1);
    raise(&mut ui, may);
    ui.press("escape");
    assert_eq!(*dismissed.borrow(), 1);
    assert_eq!(queued(&mut ui), 0);
}

fn rename(log: &Log) -> Alert {
    let prompt = Prompt::new("Fix the build").validate(|text| {
        if text.trim().is_empty() {
            Err("Enter a name.".into())
        } else {
            Ok(())
        }
    });
    Alert::prompt("Rename chat", prompt)
        .button(logged(log, AlertButton::cancel("cancel", "Cancel")))
        .button(logged(
            log,
            AlertButton::new("rename", "Rename").preferred(),
        ))
}

#[gpui_kit::test]
fn a_rename_prompt_refuses_an_empty_name_and_submits_on_enter(cx: &mut TestAppContext) {
    let log = Log::default();
    let mut ui = mount(cx);
    raise(&mut ui, rename(&log));
    let tree = ui.frame();
    let field = tree.expect("probe.alert.field");
    assert_eq!(field.role, Role::TextField);
    assert_eq!(field.value.as_deref(), Some("Fix the build"));
    assert_eq!(focused(&tree).as_deref(), Some("probe.alert.field"));
    // The field comes first, the footer after it.
    assert!(field.bounds.y < tree.expect("probe.alert.action.rename").bounds.y);

    ui.press("ctrl-a backspace");
    let rest = ui.find(HOST).bounds.x;
    ui.press("enter");
    let field = ui.find("probe.alert.field");
    assert!(field.states.invalid);
    assert_eq!(field.description.as_deref(), Some("Enter a name."));
    assert_eq!(queued(&mut ui), 1, "a refused name keeps the prompt");
    assert!(
        course(&mut ui).iter().any(|x| (x - rest).abs() > 1.),
        "it shakes"
    );
    assert!(log.borrow().is_empty());

    // The reason leaves with the next edit, and Enter renames.
    ui.type_text("Release notes");
    assert!(!ui.find("probe.alert.field").states.invalid);
    ui.press("enter");
    assert_eq!(*log.borrow(), ["rename:Release notes"]);
    assert_eq!(queued(&mut ui), 0);
}

#[gpui_kit::test]
fn cancel_never_checks_the_prompt_s_text(cx: &mut TestAppContext) {
    let log = Log::default();
    let mut ui = mount(cx);
    raise(&mut ui, rename(&log));
    ui.press("ctrl-a backspace");
    ui.click("probe.alert.action.cancel");
    assert_eq!(*log.borrow(), ["cancel:"]);
}

#[gpui_kit::test]
fn three_actions_are_listed_and_the_footer_keeps_cancel(cx: &mut TestAppContext) {
    let log = Log::default();
    let mut ui = mount(cx);
    // The reference's "Close session?" with an open task (PRM-31).
    let close = Alert::new("Close session?")
        .message("Fix the build")
        .button(logged(&log, AlertButton::new("done", "Mark Task Done")))
        .button(logged(
            &log,
            AlertButton::new("cancel-task", "Cancel Task").destructive(),
        ))
        .button(logged(&log, AlertButton::new("leave", "Leave Task Open")))
        .button(logged(&log, AlertButton::cancel("cancel", "Cancel")));
    raise(&mut ui, close);
    let tree = ui.frame();
    tree.assert_no_conflicts();
    let card = tree.expect(HOST).bounds;
    let rows: Vec<_> = ["done", "cancel-task", "leave"]
        .iter()
        .map(|key| tree.expect(&format!("probe.alert.action.{key}")).bounds)
        .collect();
    for row in &rows {
        assert_eq!((row.x, row.width), (card.x + 20., card.width - 40.));
    }
    assert_eq!(rows[0].y + rows[0].height + 7., rows[1].y);
    assert_eq!(rows[1].y + rows[1].height + 7., rows[2].y);
    let cancel = tree.expect("probe.alert.action.cancel").bounds;
    assert!(cancel.y > rows[2].y + rows[2].height);
    assert_eq!(focused(&tree).as_deref(), Some("probe.alert.action.done"));
    ui.click("probe.alert.action.leave");
    assert_eq!(*log.borrow(), ["leave"]);
}

#[gpui_kit::test]
fn an_alert_without_buttons_has_ok_and_a_prompt_cancel_and_ok(cx: &mut TestAppContext) {
    let mut ui = mount(cx);
    raise(&mut ui, Alert::new("Preview unavailable"));
    let tree = ui.frame();
    assert_eq!(tree.expect("probe.alert.action.ok").label.as_ref(), "OK");
    ui.click("probe.alert.action.ok");
    settle(&mut ui);
    raise(&mut ui, Alert::prompt("Name", Prompt::new("")));
    let tree = ui.frame();
    assert!(tree.contains("probe.alert.action.cancel"));
    assert!(tree.contains("probe.alert.action.ok"));
}

#[gpui_kit::test]
fn a_secret_prompt_never_shows_its_text_in_the_tree(cx: &mut TestAppContext) {
    let log = Log::default();
    let mut ui = mount(cx);
    let secret = Alert::prompt(
        "Token",
        Prompt::new("").secure().placeholder("Paste the token"),
    )
    .button(logged(&log, AlertButton::cancel("cancel", "Cancel")))
    .button(logged(&log, AlertButton::new("save", "Save")));
    raise(&mut ui, secret);
    ui.type_text("hunter2");
    let field = ui.find("probe.alert.field");
    assert_eq!(field.value.as_deref(), Some("\u{2022}".repeat(7).as_str()));
    ui.press("enter");
    // The handler still receives the text.
    assert_eq!(*log.borrow(), ["save:hunter2"]);
}

#[test]
fn the_queue_is_first_in_first_out() {
    let mut queue = Queue::default();
    assert!(queue.head().is_none());
    let (a, b, c) = (
        queue.push(Alert::new("a")),
        queue.push(Alert::new("b")),
        queue.push(Alert::new("c")),
    );
    assert!(a < b && b < c);
    assert_eq!(queue.head().map(|(id, _)| id), Some(a));
    // Taking one out of the middle keeps the order of the rest.
    assert!(queue.remove(b).is_some());
    assert!(queue.remove(b).is_none());
    assert_eq!(
        queue.remove(a).map(|alert| alert.title().clone()),
        Some("a".into())
    );
    assert_eq!(queue.head().map(|(id, _)| id), Some(c));
    assert_eq!(queue.len(), 1);
}

#[test]
fn defaults_and_labels_follow_the_reference() {
    let plain = Alert::new("Done").buttons();
    assert_eq!(plain.len(), 1);
    assert_eq!(plain[0].label().as_ref(), "OK");
    let prompt = Alert::prompt("Name", Prompt::new("")).buttons();
    let roles: Vec<_> = prompt.iter().map(|button| button.role()).collect();
    assert_eq!(roles, [AlertRole::Cancel, AlertRole::Default]);
    // A button without a label reads OK.
    assert_eq!(AlertButton::new("go", "").label(), SharedString::from("OK"));
    assert_eq!(
        Prompt::new("x")
            .validate(|text| if text.is_empty() {
                Err("no".into())
            } else {
                Ok(())
            })
            .check(""),
        Err(SharedString::from("no"))
    );
    assert_eq!(Prompt::new("x").check(""), Ok(()));
}
