//! Gallery section: dialogs and alerts, live.
//!
//! - A dialog with every part: a glyph before the title, a subtitle, a body
//!   with a labelled field and enough text to scroll between fading edges,
//!   an action on each place of the footer, and the close button. Save
//!   refuses an empty name: the card shakes and the reason shows under the
//!   field.
//! - A dialog that must be answered: Escape and a press on the scrim shake
//!   it; the close button still closes it.
//! - Alerts: a destructive confirmation, a rename prompt that refuses an
//!   empty name, an alert with more actions than its footer holds (listed),
//!   and two alerts raised at once, shown one after the other.
//!
//! Every trigger is `gallery.dialogs.<part>`, the dialogs are
//! `gallery.dialogs.settings.dialog` and `gallery.dialogs.unsaved.dialog`,
//! the alerts show in `gallery.dialogs.alert`, and the last outcome is
//! `gallery.dialogs.last`. The motion section's switch compares full and
//! reduced motion.

use crate::alert::{Alert, AlertButton, AlertHost, Alerts, Prompt, Reply};
use crate::automation::{Automation as _, Node, Role};
use crate::dialog::{Dialog, DialogAction, Dismissal};
use crate::refusal::Refusal;
use crate::text_field::TextField;
use crate::theme::ActiveTheme as _;
use crate::tokens::{space, text};
use crate::{Button, ButtonVariant, Symbol};
use gpui_kit::component::input::{InputEvent, InputState};
use gpui_kit::{
    App, AppContext as _, ClickEvent, Context, Div, Entity, FontWeight, IntoElement,
    ParentElement as _, Pixels, Render, SharedString, Styled as _, Window, div, px,
};

/// The width of a row's label. A gallery measure, not a token.
const LABEL: Pixels = px(140.);

/// The reason an empty name is refused.
const NAME_REQUIRED: &str = "Enter a name.";

/// The project the settings dialog opens on: a sample, never the product's
/// own name, which `branding/app.json` owns.
const SAMPLE_PROJECT: &str = "Garden planner";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Open {
    Settings,
    Unsaved,
}

pub struct DialogsSection {
    open: Option<Open>,
    alerts: Entity<Alerts>,
    name: Entity<InputState>,
    error: Option<SharedString>,
    refusal: Refusal,
    title: SharedString,
    last: SharedString,
}

impl DialogsSection {
    pub fn new(window: &mut Window, cx: &mut App) -> Entity<Self> {
        cx.new(|cx| {
            let name = cx.new(|cx| InputState::new(window, cx).default_value(SAMPLE_PROJECT));
            // A refusal's reason leaves on the next edit.
            cx.subscribe(&name, |section: &mut Self, _, event: &InputEvent, cx| {
                if matches!(event, InputEvent::Change) && section.error.take().is_some() {
                    cx.notify();
                }
            })
            .detach();
            Self {
                open: None,
                alerts: cx.new(|_| Alerts::new()),
                name,
                error: None,
                refusal: Refusal::default(),
                title: "Fix the build".into(),
                last: "Nothing answered yet".into(),
            }
        })
    }

    fn record(&mut self, last: impl Into<SharedString>, cx: &mut Context<Self>) {
        self.last = last.into();
        cx.notify();
    }

    /// Saves the settings, or refuses an empty name.
    fn save(&mut self, cx: &mut Context<Self>) {
        let name = self.name.read(cx).value();
        if name.trim().is_empty() {
            self.error = Some(NAME_REQUIRED.into());
            self.refusal.raise();
            self.record("Settings refused", cx);
        } else {
            self.open = None;
            self.record(format!("Saved {name}"), cx);
        }
    }

    fn close(&mut self, what: impl Into<SharedString>, cx: &mut Context<Self>) {
        self.open = None;
        self.error = None;
        self.record(what, cx);
    }

    /// Queues an alert.
    fn raise(&self, alert: Alert, cx: &mut Context<Self>) {
        self.alerts.update(cx, |alerts, cx| {
            alerts.show(alert, cx);
        });
    }

    /// A button of an alert that writes its answer into the section.
    fn answer(&self, button: AlertButton, cx: &mut Context<Self>) -> AlertButton {
        let this = cx.entity().downgrade();
        button.on_press(move |reply: &Reply, _, cx| {
            let reply = reply.clone();
            this.update(cx, |section, cx| {
                if let (Some(text), "rename") = (&reply.text, reply.button.as_ref()) {
                    section.title = text.clone();
                }
                let last = match &reply.text {
                    Some(text) => format!("Answered {} with \"{text}\"", reply.button),
                    None => format!("Answered {}", reply.button),
                };
                section.record(last, cx);
            })
            .ok();
        })
    }

    fn confirm(&self, cx: &mut Context<Self>) -> Alert {
        Alert::new(format!("Delete \"{}\"?", self.title))
            .message("The conversation is removed from the agent server. Files in the project are not touched.")
            .button(self.answer(AlertButton::cancel("cancel", "Cancel"), cx))
            .button(self.answer(AlertButton::new("delete", "Delete").destructive(), cx))
    }

    fn rename(&self, cx: &mut Context<Self>) -> Alert {
        let prompt = Prompt::new(self.title.clone()).validate(|text| {
            if text.trim().is_empty() {
                Err(NAME_REQUIRED.into())
            } else {
                Ok(())
            }
        });
        Alert::prompt("Rename chat", prompt)
            .button(self.answer(AlertButton::cancel("cancel", "Cancel"), cx))
            .button(self.answer(AlertButton::new("rename", "Rename").preferred(), cx))
    }

    fn listed(&self, cx: &mut Context<Self>) -> Alert {
        Alert::new("Close session?")
            .message(format!("This chat has one open task: {}.", self.title))
            .button(self.answer(AlertButton::new("done", "Mark Task Done"), cx))
            .button(self.answer(
                AlertButton::new("cancel-task", "Cancel Task").destructive(),
                cx,
            ))
            .button(self.answer(AlertButton::new("leave", "Leave Task Open"), cx))
            .button(self.answer(AlertButton::cancel("cancel", "Cancel"), cx))
    }

    fn trigger(
        &self,
        id: &'static str,
        label: &'static str,
        act: impl Fn(&mut Self, &mut Context<Self>) + 'static,
        cx: &mut Context<Self>,
    ) -> Button {
        Button::new(id, label)
            .on_click(cx.listener(move |section, _: &ClickEvent, _, cx| act(section, cx)))
    }

    fn settings(&self, cx: &mut Context<Self>) -> Dialog {
        let this = cx.entity().downgrade();
        let act = |what: &'static str| {
            let this = this.clone();
            move |_: &mut Window, cx: &mut App| {
                this.update(cx, |section, cx| match what {
                    "save" => section.save(cx),
                    _ => section.close(format!("Settings: {what}"), cx),
                })
                .ok();
            }
        };
        let (name, error) = (self.name.clone(), self.error.clone());
        let submit = act("save");
        let colors = cx.theme().colors;
        Dialog::new("gallery.dialogs.settings.dialog", "Project settings")
            .icon(Symbol::Chat)
            .subtitle("How this project shows in the sidebar.")
            .open(self.open == Some(Open::Settings))
            .trigger("gallery.dialogs.settings")
            .refusal(self.refusal)
            .body(move |_, _| {
                let submit = submit.clone();
                div()
                    .flex()
                    .flex_col()
                    .gap(space::LG)
                    .child(
                        TextField::new("gallery.dialogs.settings.name", "Name", &name)
                            .labelled()
                            .error(error.clone())
                            .on_submit(move |_, window, cx| submit(window, cx)),
                    )
                    .children((1..=12).map(|line| {
                        div()
                            .text_color(colors.text_secondary)
                            .child(format!("Note {line}: a line of the body, so it scrolls."))
                    }))
                    .into_any_element()
            })
            .leading(DialogAction::new("reset", "Reset").on_press(act("reset")))
            .secondary(DialogAction::new("cancel", "Cancel").on_press(act("cancel")))
            .primary(DialogAction::new("save", "Save").on_press(act("save")))
            .on_close(cx.listener(|section, reason: &Dismissal, _, cx| {
                section.close(format!("Settings closed: {reason:?}"), cx)
            }))
    }

    fn unsaved(&self, cx: &mut Context<Self>) -> Dialog {
        let this = cx.entity().downgrade();
        let act = |what: &'static str| {
            let this = this.clone();
            move |_: &mut Window, cx: &mut App| {
                this.update(cx, |section, cx| {
                    section.close(format!("Unsaved: {what}"), cx)
                })
                .ok();
            }
        };
        Dialog::new("gallery.dialogs.unsaved.dialog", "Discard unsaved changes?")
            .subtitle("Escape and the dimmed window are refused: the dialog must be answered.")
            .open(self.open == Some(Open::Unsaved))
            .trigger("gallery.dialogs.unsaved")
            .dismissable(false)
            .secondary(DialogAction::new("keep", "Keep editing").on_press(act("keep")))
            .primary(
                DialogAction::new("discard", "Discard")
                    .destructive()
                    .on_press(act("discard")),
            )
            .on_close(cx.listener(|section, reason: &Dismissal, _, cx| {
                section.close(format!("Unsaved closed: {reason:?}"), cx)
            }))
    }
}

fn row(label: &'static str, cx: &App) -> Div {
    div().flex().items_center().gap(space::LG).child(
        div()
            .w(LABEL)
            .text_size(text::SMALL.0)
            .font_weight(FontWeight::MEDIUM)
            .text_color(cx.theme().colors.text_tertiary)
            .child(label),
    )
}

impl Render for DialogsSection {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let colors = cx.theme().colors;
        let settings = self.trigger(
            "gallery.dialogs.settings",
            "Project settings",
            |section, cx| {
                section.open = Some(Open::Settings);
                cx.notify();
            },
            cx,
        );
        let unsaved = self.trigger(
            "gallery.dialogs.unsaved",
            "Must be answered",
            |section, cx| {
                section.open = Some(Open::Unsaved);
                cx.notify();
            },
            cx,
        );
        let confirm = self
            .trigger(
                "gallery.dialogs.confirm",
                "Delete chat",
                |section, cx| {
                    let alert = section.confirm(cx);
                    section.raise(alert, cx);
                },
                cx,
            )
            .variant(ButtonVariant::Destructive);
        let rename = self.trigger(
            "gallery.dialogs.rename",
            "Rename chat",
            |section, cx| {
                let alert = section.rename(cx);
                section.raise(alert, cx);
            },
            cx,
        );
        let listed = self.trigger(
            "gallery.dialogs.listed",
            "Close session",
            |section, cx| {
                let alert = section.listed(cx);
                section.raise(alert, cx);
            },
            cx,
        );
        let queue = self.trigger(
            "gallery.dialogs.queue",
            "Two at once",
            |section, cx| {
                let (first, second) = (section.confirm(cx), section.rename(cx));
                section.raise(first, cx);
                section.raise(second, cx);
            },
            cx,
        );
        let last = self.last.clone();
        div()
            .flex()
            .flex_col()
            .gap(space::LG)
            .child(row("Dialog", cx).child(settings))
            .child(row("Must be answered", cx).child(unsaved))
            .child(row("Confirmation", cx).child(confirm))
            .child(row("Prompt", cx).child(rename))
            .child(row("Listed actions", cx).child(listed))
            .child(row("Queue", cx).child(queue))
            .child(
                div()
                    .text_size(text::SMALL.0)
                    .text_color(colors.text_secondary)
                    .child(last.clone())
                    .automation(Node::new("gallery.dialogs.last", Role::Status, last)),
            )
            .child(self.settings(cx))
            .child(self.unsaved(cx))
            .child(AlertHost::new("gallery.dialogs.alert", &self.alerts))
            .automation(Node::new(
                "gallery.dialogs",
                Role::Region,
                "Dialogs and alerts",
            ))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::motion::duration;
    use crate::testkit::{Harness, Options};
    use gpui_kit::TestAppContext;

    fn section(cx: &TestAppContext) -> Harness<DialogsSection> {
        Harness::mount(cx, Options::new(1100., 760.), DialogsSection::new)
    }

    fn settle(ui: &mut Harness<DialogsSection>) {
        ui.frame();
        ui.advance(duration::DIALOG_MOVE);
        ui.frame();
    }

    fn last(ui: &mut Harness<DialogsSection>) -> String {
        ui.find("gallery.dialogs.last").label.to_string()
    }

    /// The product's display name, from the branding file that owns it.
    fn product_name() -> String {
        let app: serde_json::Value = serde_json::from_str(include_str!(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../../branding/app.json"
        )))
        .unwrap();
        app["displayName"].as_str().unwrap().to_string()
    }

    /// The gallery's sample project is never the product itself (task-303).
    #[test]
    fn the_sample_project_is_not_the_product() {
        let product = product_name();
        assert!(!SAMPLE_PROJECT.contains(&product), "{SAMPLE_PROJECT}");
    }

    #[gpui_kit::test]
    fn every_trigger_is_named_and_the_section_has_no_conflict(cx: &mut TestAppContext) {
        let mut ui = section(cx);
        let tree = ui.frame();
        tree.assert_no_conflicts();
        assert_eq!(tree.unlabeled().count(), 0);
        for part in [
            "settings", "unsaved", "confirm", "rename", "listed", "queue",
        ] {
            assert_eq!(
                tree.expect(&format!("gallery.dialogs.{part}")).role,
                Role::Button,
                "{part}"
            );
        }
    }

    #[gpui_kit::test]
    fn the_settings_dialog_refuses_an_empty_name_then_saves(cx: &mut TestAppContext) {
        let mut ui = section(cx);
        ui.click("gallery.dialogs.settings");
        settle(&mut ui);
        let tree = ui.frame();
        tree.assert_no_conflicts();
        assert_eq!(tree.unlabeled().count(), 0);
        let field = tree.expect("gallery.dialogs.settings.name");
        assert!(field.states.focused);
        assert_eq!(field.value.as_deref(), Some(SAMPLE_PROJECT));
        ui.press("ctrl-a backspace enter");
        assert_eq!(last(&mut ui), "Settings refused");
        assert!(ui.find("gallery.dialogs.settings.name").states.invalid);
        ui.type_text("Atelier");
        ui.click("gallery.dialogs.settings.dialog.action.save");
        assert_eq!(last(&mut ui), "Saved Atelier");
        settle(&mut ui);
        assert!(ui.find("gallery.dialogs.settings").states.focused);
    }

    /// The window beside a leaving dialog is live at once: a trigger outside
    /// its card opens the next dialog while the first one still fades. (Over
    /// the leaving card itself the pointer is swallowed until it is gone.)
    #[gpui_kit::test]
    fn a_dialog_opens_from_beside_one_that_leaves(cx: &mut TestAppContext) {
        let mut ui = section(cx);
        ui.click("gallery.dialogs.settings");
        settle(&mut ui);
        ui.click("gallery.dialogs.settings.dialog.action.save");
        assert_eq!(last(&mut ui), "Saved Garden planner");
        // Still leaving: its card fades for 200 ms.
        ui.advance(std::time::Duration::from_millis(60));
        ui.click("gallery.dialogs.unsaved");
        settle(&mut ui);
        settle(&mut ui);
        let tree = ui.frame();
        assert!(
            tree.contains("gallery.dialogs.unsaved.dialog"),
            "the second dialog did not open"
        );
        assert!(!tree.contains("gallery.dialogs.settings.dialog"));
    }

    #[gpui_kit::test]
    fn the_dialog_that_must_be_answered_ignores_escape(cx: &mut TestAppContext) {
        let mut ui = section(cx);
        ui.click("gallery.dialogs.unsaved");
        settle(&mut ui);
        ui.press("escape");
        settle(&mut ui);
        assert!(ui.frame().contains("gallery.dialogs.unsaved.dialog"));
        ui.click("gallery.dialogs.unsaved.dialog.action.keep");
        assert_eq!(last(&mut ui), "Unsaved: keep");
    }

    #[gpui_kit::test]
    fn two_alerts_raised_at_once_show_one_after_the_other(cx: &mut TestAppContext) {
        let mut ui = section(cx);
        ui.click("gallery.dialogs.queue");
        settle(&mut ui);
        assert_eq!(
            ui.find("gallery.dialogs.alert").label.as_ref(),
            "Delete \"Fix the build\"?"
        );
        ui.press("escape");
        assert_eq!(last(&mut ui), "Answered cancel");
        settle(&mut ui);
        assert_eq!(
            ui.find("gallery.dialogs.alert").label.as_ref(),
            "Rename chat"
        );
        ui.press("ctrl-a");
        ui.type_text("Release notes");
        ui.press("enter");
        assert_eq!(last(&mut ui), "Answered rename with \"Release notes\"");
        ui.click("gallery.dialogs.confirm");
        settle(&mut ui);
        assert_eq!(
            ui.find("gallery.dialogs.alert").label.as_ref(),
            "Delete \"Release notes\"?"
        );
    }
}
