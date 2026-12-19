//! Gallery section: the settings form.
//!
//! A settings page first: its title with a tile, a section of live
//! preferences (a switch and a select, each flipped or opened from its label
//! too, and a button with its own label), a section of rows (navigation with
//! a tile and a value, an action, a dangerous action, a read-only pair, a
//! pressable pair, a help link, a pair of live buttons), a list of choices
//! with a footer, prose and copyable code. Then every state side by side,
//! shown through previews where the pointer or the keyboard would be needed:
//! rest, hover, pressed, focus visible, disabled with a reason, busy, danger,
//! invalid; and a section with a title alone. Every part is an automation
//! node `gallery.form.<part>`; the last answer given is `gallery.form.last`.
//!
//! The rows answer the pointer and the keyboard but run nothing here: the
//! desktop coverage rule knows a control by its name, and these rows join its
//! list when a view first runs them (as the grouped rows and tiles of the
//! rows section do).

use crate::automation::{Automation as _, Node, Role};
use crate::button::{Button, ButtonVariant};
use crate::form::{
    ActionRow, ButtonRow, ChoiceRow, Code, FormSection, FormText, InfoRow, LinkRow, NavRow,
    PageTitle, PlainRow, PreferenceRow, SelectRow, SwitchRow,
};
use crate::glyphs::{Dot, DotKind};
use crate::icon::IconName;
use crate::interaction::Interaction;
use crate::select::SelectOption;
use crate::theme::ActiveTheme as _;
use crate::tokens::{space, text};
use gpui_kit::{
    App, AppContext as _, ClickEvent, Context, Div, Entity, FontWeight, IntoElement,
    ParentElement as _, Pixels, Render, SharedString, Styled as _, Window, div, px,
};

/// The width of a settings column. A gallery measure: the settings window
/// sets its own.
const COLUMN: Pixels = px(520.);

pub struct FormSectionGallery {
    sound: bool,
    telemetry: bool,
    theme: SharedString,
    last: SharedString,
}

impl FormSectionGallery {
    pub fn new(cx: &mut App) -> Entity<Self> {
        cx.new(|_| Self {
            sound: true,
            telemetry: false,
            theme: "system".into(),
            last: "Nothing answered yet".into(),
        })
    }

    /// Records an answer, so the gallery shows it.
    fn answered(&mut self, what: impl Into<SharedString>, cx: &mut Context<Self>) {
        self.last = format!("Last: {}", what.into()).into();
        cx.notify();
    }
}

fn heading(title: &'static str, cx: &App) -> Div {
    div()
        .text_size(text::BODY.0)
        .font_weight(FontWeight::SEMIBOLD)
        .text_color(cx.theme().colors.text)
        .child(title)
}

fn id(part: &str) -> SharedString {
    format!("gallery.form.{part}").into()
}

impl FormSectionGallery {
    /// A click handler that records `what`.
    fn note(
        this: &Entity<Self>,
        what: &'static str,
    ) -> impl Fn(&ClickEvent, &mut Window, &mut App) + 'static {
        let this = this.downgrade();
        move |_, _, cx| {
            this.update(cx, |gallery, cx| gallery.answered(what, cx))
                .ok();
        }
    }

    fn page(&self, cx: &mut Context<Self>) -> Div {
        let this = cx.entity();
        let weak = this.downgrade();
        let themes = [
            SelectOption::new("system", "System").subtitle("Follows Windows"),
            SelectOption::new("light", "Light").subtitle("Always light"),
            SelectOption::new("dark", "Dark").subtitle("Always dark"),
        ];
        let preferences = FormSection::new(id("preferences"), "Preferences")
            .titled()
            .footer("Changes apply at once.")
            .row(
                SwitchRow::new(id("sound"), "Sound", self.sound)
                    .subtitle("Plays when a turn ends")
                    .on_change({
                        let weak = weak.clone();
                        move |on, _, cx| {
                            weak.update(cx, |gallery, cx| {
                                gallery.sound = on;
                                gallery.answered(format!("sound {on}"), cx);
                            })
                            .ok();
                        }
                    }),
            )
            .row(
                SelectRow::new(id("theme"), "Theme", themes)
                    .selected(self.theme.clone())
                    .on_change({
                        let weak = weak.clone();
                        move |key, _, cx| {
                            let key = key.clone();
                            weak.update(cx, |gallery, cx| {
                                gallery.theme = key.clone();
                                gallery.answered(format!("theme {key}"), cx);
                            })
                            .ok();
                        }
                    }),
            )
            .row(
                PreferenceRow::new(
                    id("shortcut"),
                    "New chat",
                    Button::new(id("shortcut.edit"), "Ctrl+N")
                        .on_click(Self::note(&this, "shortcut")),
                )
                .subtitle("Press to record a shortcut")
                .labels(id("shortcut.edit")),
            );
        let server = FormSection::new(id("server"), "Server")
            .titled()
            .row(
                NavRow::new(id("models"), "Models")
                    .icon(IconName::Cpu)
                    .subtitle("Shown in the model picker")
                    .value("12"),
            )
            .row(ActionRow::new(id("reconnect"), "Reconnect").leading(Dot::new(DotKind::Working)))
            .row(ActionRow::new(id("forget"), "Forget server").danger())
            .row(InfoRow::new(id("version"), "Version", "2.0.1"))
            // A pressable pair, drawn under the pointer.
            .row(
                InfoRow::new(id("address"), "Address", "127.0.0.1:4096")
                    .preview(Interaction::HOVERED),
            )
            .row(LinkRow::new(id("help"), "How the server is found").icon(IconName::BookOpen))
            .row(
                ButtonRow::new()
                    .child(
                        Button::new(id("connect"), "Connect")
                            .on_click(Self::note(&this, "connect")),
                    )
                    .child(
                        Button::new(id("remove"), "Remove")
                            .variant(ButtonVariant::Destructive)
                            .on_click(Self::note(&this, "remove")),
                    ),
            );
        let modes = [
            ("auto", "Automatic"),
            ("plan", "Plan first"),
            ("build", "Build at once"),
        ]
        .map(|(key, title)| ChoiceRow::new(id(&format!("mode.{key}")), title, key == "auto"));
        let mode = FormSection::new(id("mode"), "Agent mode")
            .titled()
            .footer("New chats start in this mode.")
            .rows(modes)
            .row(PlainRow::new().child(FormText::note(id("mode.note"), "Open chats keep theirs.")));
        div()
            .w(COLUMN)
            .flex()
            .flex_col()
            .gap(space::XXL)
            .child(PageTitle::new(id("title"), "Settings").icon(IconName::Settings))
            .child(preferences)
            .child(server)
            .child(mode)
            .child(FormText::prose(
                id("prose"),
                "The agent server runs on this machine; start it with:",
            ))
            .child(Code::new(id("code"), "opencode serve --port 4096"))
    }

    fn states(&self, cx: &mut Context<Self>) -> Div {
        let weak = cx.entity().downgrade();
        let telemetry = |key: &str, title: &'static str| {
            let weak = weak.clone();
            SwitchRow::new(id(key), title, self.telemetry).on_change(move |on, _, cx| {
                weak.update(cx, |gallery, cx| {
                    gallery.telemetry = on;
                    gallery.answered(format!("telemetry {on}"), cx);
                })
                .ok();
            })
        };
        let themes = || {
            [
                SelectOption::new("system", "System"),
                SelectOption::new("dark", "Dark"),
            ]
        };
        let rows = FormSection::new(id("row_states"), "Row states")
            .titled()
            .row(ActionRow::new(id("state.rest"), "Rest"))
            .row(ActionRow::new(id("state.hover"), "Hover").preview(Interaction::HOVERED))
            .row(ActionRow::new(id("state.pressed"), "Pressed").preview(Interaction::PRESSED))
            .row(ActionRow::new(id("state.focus"), "Focus visible").preview_focus())
            .row(NavRow::new(id("state.disabled"), "Disabled").disabled("Connect a server first"))
            .row(ActionRow::new(id("state.busy"), "Refreshing").busy(true))
            .row(ActionRow::new(id("state.danger"), "Delete all chats").danger())
            .row(ChoiceRow::new(id("state.selected"), "Selected", true))
            .row(InfoRow::new(id("state.loading"), "Server version", "2.0.1").busy(true));
        let settings = FormSection::new(id("setting_states"), "Setting states")
            .titled()
            .row(telemetry("telemetry", "Send diagnostics"))
            .row(
                telemetry("telemetry.disabled", "Send diagnostics, locked")
                    .disabled("Set by your administrator"),
            )
            .row(telemetry("telemetry.busy", "Send diagnostics, saving").busy(true))
            .row(
                telemetry("telemetry.invalid", "Send diagnostics, refused")
                    .error("The server refused the change"),
            )
            .row(SelectRow::new(id("theme.busy"), "Theme, loading", themes()).busy(true))
            .row(
                SelectRow::new(id("theme.disabled"), "Theme, locked", themes())
                    .disabled("Follows the system while high contrast is on"),
            )
            .row(SelectRow::new(
                id("theme.single"),
                "Theme, one option",
                [("system", "System")],
            ))
            .row(
                SelectRow::new(id("theme.invalid"), "Theme, lost", themes())
                    .selected("sepia")
                    .error("The saved theme no longer exists"),
            );
        div()
            .w(COLUMN)
            .flex()
            .flex_col()
            .gap(space::XXL)
            .child(rows)
            .child(settings)
            .child(FormSection::new(id("later"), "A title alone").titled())
            .child(FormSection::new(id("empty"), "Nothing at all"))
            .child(FormText::error(id("error"), "Could not load the models."))
            .child(FormText::success(id("success"), "Saved."))
    }
}

impl Render for FormSectionGallery {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let last = self.last.clone();
        div()
            .flex()
            .flex_col()
            .gap(space::LG)
            .child(heading("Settings form", cx))
            .child(
                div()
                    .flex()
                    .items_start()
                    .gap(space::XXL)
                    .child(self.page(cx))
                    .child(self.states(cx)),
            )
            .child(
                div()
                    .text_size(text::SMALL.0)
                    .text_color(cx.theme().colors.text_secondary)
                    .child(last.clone())
                    .automation(Node::new(id("last"), Role::Status, last)),
            )
            .automation(Node::new("gallery.form", Role::Region, "Settings form"))
    }
}

#[cfg(test)]
mod tests {
    use super::FormSectionGallery;
    use crate::testkit::{Harness, Options};
    use gpui_kit::TestAppContext;

    #[gpui_kit::test]
    fn every_part_is_named_and_the_live_ones_answer(cx: &mut TestAppContext) {
        let mut ui = Harness::mount(cx, Options::new(1200., 1800.), |_, cx| {
            FormSectionGallery::new(cx)
        });
        let tree = ui.frame();
        tree.assert_no_conflicts();
        assert_eq!(tree.unlabeled().count(), 0);
        for part in [
            "title",
            "preferences",
            "sound",
            "sound.label",
            "theme",
            "shortcut.edit",
            "models",
            "reconnect",
            "forget",
            "version",
            "address",
            "help",
            "connect",
            "remove",
            "mode.auto",
            "code",
            "state.hover",
            "state.focus",
            "state.disabled",
            "state.busy",
            "telemetry.disabled",
            "telemetry.invalid.label",
            "theme.single",
            "later.title",
        ] {
            let id = format!("gallery.form.{part}");
            assert!(tree.contains(&id), "no node `{id}`");
        }
        assert!(!tree.contains("gallery.form.empty"));
        assert!(tree.expect("gallery.form.state.hover").states.hovered);
        assert!(tree.expect("gallery.form.state.focus").states.focus_visible);
        assert!(tree.expect("gallery.form.state.disabled").states.disabled);
        assert_eq!(
            tree.expect("gallery.form.theme.invalid").value.as_deref(),
            Some("System"),
            "a lost value falls back to the first option"
        );

        assert!(tree.expect("gallery.form.mode.auto").states.selected);
        assert!(tree.expect("gallery.form.address").states.hovered);

        ui.click("gallery.form.sound.label");
        assert!(!ui.find("gallery.form.sound").states.checked);
        assert_eq!(ui.find("gallery.form.last").label, "Last: sound false");
        ui.click("gallery.form.theme.label");
        ui.frame();
        ui.click("gallery.form.theme.menu.item.dark");
        assert_eq!(ui.find("gallery.form.theme").value.as_deref(), Some("Dark"));
        ui.click("gallery.form.remove");
        assert_eq!(ui.find("gallery.form.last").label, "Last: remove");
    }
}
