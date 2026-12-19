//! The settings the header's gear opens (F-059, SH-12), with its chord.
//!
//! The settings window, with its panes for the rest of the settings, comes
//! with the features they set (Hideout's F-168). Until it lands,
//! `settings.open` opens a dialog over the window with the one setting the
//! application has, its appearance (SET-43: System, Light or Dark), and says
//! that the rest comes later: the gear works now and never opens an empty
//! surface. Each choice runs `appearance.set`, the control surface's path,
//! so the scheme crossfades as it does from anywhere.
//!
//! The gear shows pressed while the dialog is open. The dialog closes on
//! Done, its close button, Escape or a press beside it, and gives the
//! keyboard back to the gear, or to what had it when the gear is not shown
//! (opened by the chord with the sidebar away). Hideout gives it back to the
//! message box that had it first; the shell has none.

use super::Shell;
use super::sidebar_header::SETTINGS;
use crate::appearance::{self, Preference};
use crate::commands::{Command, Invocation};
use gpui_kit::{App, Context, IntoElement as _};
use ui::{ChoiceRow, Dialog, DialogAction, Dismissal, FormSection, IconName};

/// The dialog's automation id: its choices are `settings.appearance.<key>`.
pub const DIALOG: &str = "settings";

/// What each appearance choice says.
fn title(preference: Preference) -> &'static str {
    match preference {
        Preference::System => "System",
        Preference::Light => "Light",
        Preference::Dark => "Dark",
    }
}

impl Shell {
    /// Opens the settings.
    pub(super) fn open_settings(&mut self, cx: &mut Context<Self>) {
        self.column.header.settings_open = true;
        cx.notify();
    }

    fn close_settings(&mut self, cx: &mut Context<Self>) {
        self.column.header.settings_open = false;
        cx.notify();
    }

    /// The dialog, drawn on every frame so it can leave once closed.
    pub(super) fn settings_dialog(&self, cx: &mut Context<Self>) -> Dialog {
        let chosen = appearance::preference(cx);
        let view = cx.entity().downgrade();
        let done = view.clone();
        Dialog::new(DIALOG, "Settings")
            .icon(IconName::Settings)
            .subtitle(
                "The appearance is the one setting for now: the others come with the features \
                 they set.",
            )
            .open(self.column.header.settings_open)
            .trigger(SETTINGS)
            .body(move |_, _| {
                let rows = Preference::ALL.map(|preference| {
                    let view = view.clone();
                    let choose = Invocation::new(Command::AppearanceSet)
                        .text("appearance", preference.key());
                    ChoiceRow::new(
                        format!("{DIALOG}.appearance.{}", preference.key()),
                        title(preference),
                        preference == chosen,
                    )
                    .command(Command::AppearanceSet.id())
                    .on_click(move |_, window, cx: &mut App| {
                        let choose = choose.clone();
                        view.update(cx, |this, cx| {
                            let _ = this.run(choose, window, cx);
                        })
                        .ok();
                    })
                });
                FormSection::new(format!("{DIALOG}.appearance"), "Appearance")
                    .titled()
                    .rows(rows)
                    .footer("System follows the light or dark setting of the operating system.")
                    .into_any_element()
            })
            .primary(DialogAction::new("done", "Done").on_press(move |_, cx| {
                done.update(cx, |this, cx| this.close_settings(cx)).ok();
            }))
            .on_close(cx.listener(|this, _: &Dismissal, _, cx| this.close_settings(cx)))
    }
}
