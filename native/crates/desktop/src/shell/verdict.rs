//! The verdict on the render the open study's board shows, at the top of
//! the dock's Verdicts tab (`docs/screens.md`, "Dock"; the right column of
//! `docs/mockups/views/review.png`): on the whole run or on the light and
//! view shown (`verdict.scope`), Keep, Rework or Reject with what should
//! change, in the person's words (`verdict.give`).
//!
//! The core records the verdict under the writer's name: the person's as
//! `joueur`, with the token the application gave its own service; an
//! application an agent drives writes under the agent's name, and the band
//! says so before the click.

use super::Shell;
use crate::commands::{Command, Invocation, Refusal, Runs as _};
use crate::library::Content;
use crate::navigation::{self, VerdictList, VerdictOn};
use gpui_kit::component::input::InputState;
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use serde_json::{Value, json};
use std::cell::RefCell;
use ui::automation::{Node, Role};
use ui::tokens::{space, text};
use ui::{
    ActiveTheme as _, Automation as _, Button, ButtonVariant, FieldSize, IconName, Segment,
    Segmented, TextField,
};

/// The automation ids of the band's parts.
pub const BAND: &str = "dock.verdicts.give";
pub const SCOPE: &str = "dock.verdicts.give.scope";
pub const NOTE: &str = "dock.verdicts.give.note";

/// What the window keeps of the verdict band.
#[derive(Default)]
pub(super) struct VerdictBand {
    pub on: VerdictOn,
    /// What the tab lists under the band.
    pub list: VerdictList,
    /// The note field, made with the first frame that draws it.
    pub note: RefCell<Option<Entity<InputState>>>,
}

/// What a verdict judges: the study, its run, and the light and view on
/// a verdict on one view.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Target {
    pub name: String,
    pub run: String,
    /// The run's number among the study's runs, "13".
    pub number: Option<usize>,
    pub shown: Option<(String, String)>,
}

impl Shell {
    /// What a verdict given now judges, on the open study's board.
    pub(super) fn verdict_target(&self, content: &Content, cx: &App) -> Option<Target> {
        let item = navigation::current(cx);
        let name = item.study()?;
        let run = self.board_run(name, content)?;
        let runs = super::board::runs_of(name, content);
        let number = runs
            .iter()
            .position(|known| *known == run)
            .map(|index| runs.len() - index);
        let shown = (self.verdict.on == VerdictOn::View)
            .then(|| self.board_shown(name, &run, content))
            .flatten();
        Some(Target {
            name: name.to_string(),
            run,
            number,
            shown,
        })
    }

    /// `verdict.give`: the verdict on the target, with the invocation's
    /// note or the note field's text; the field empties.
    pub(super) fn give_verdict(
        &mut self,
        invocation: &Invocation,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let content = crate::library::content(cx);
        let (Some(target), Some(choice)) =
            (self.verdict_target(&content, cx), invocation.choice_arg())
        else {
            return;
        };
        let field = self.verdict.note.borrow().clone();
        let note = match invocation.text_arg("note") {
            Some(note) => note.to_string(),
            None => field
                .as_ref()
                .map(|field| field.read(cx).value().trim().to_string())
                .unwrap_or_default(),
        };
        if let Some(field) = field {
            field.update(cx, |field, cx| field.set_value(String::new(), window, cx));
        }
        if let Some(library) = crate::library::global(cx) {
            library.update(cx, |library, cx| {
                library.give_verdict(target.name, target.run, choice, note, target.shown, cx);
            });
        }
    }

    /// The band's state, as `state.get` reports it under `verdict`.
    pub(super) fn verdict_state(&self, cx: &App) -> Value {
        let content = crate::library::content(cx);
        json!({
            "on": self.verdict.on.key(),
            "list": self.verdict.list.key(),
            "target": self.verdict_target(&content, cx).map(|target| json!({
                "name": target.name,
                "run": target.run,
                "light": target.shown.as_ref().map(|shown| shown.0.clone()),
                "view": target.shown.as_ref().map(|shown| shown.1.clone()),
            })),
            "note": self
                .verdict
                .note
                .borrow()
                .as_ref()
                .map(|field| field.read(cx).value().to_string()),
        })
    }

    fn verdict_note(&self, window: &mut Window, cx: &mut Context<Self>) -> Entity<InputState> {
        if let Some(field) = self.verdict.note.borrow().clone() {
            return field;
        }
        let field = cx.new(|cx| InputState::new(window, cx));
        self.verdict.note.replace(Some(field.clone()));
        field
    }

    /// The band over the Verdicts tab's list: the run, the scope, Keep,
    /// Rework and Reject, the note, and whom it is written as.
    pub(super) fn verdict_band(
        &self,
        content: &Content,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let colors = cx.theme().colors;
        let Some(target) = self.verdict_target(content, cx) else {
            return div()
                .flex_none()
                .px(space::LG)
                .py(space::SM)
                .text_size(text::SMALL.0)
                .line_height(text::SMALL.1)
                .text_color(colors.text_tertiary)
                .child("Open a study to give a verdict on its render.")
                .automation(Node::new(
                    BAND,
                    Role::Text,
                    "Open a study to give a verdict on its render.",
                ))
                .into_any_element();
        };
        let title = match target.number {
            Some(number) => format!("Verdict on run {number}"),
            None => "Verdict on this run".to_string(),
        };
        let view = cx.entity();
        let scope = Segmented::new(
            SCOPE,
            "What the verdict judges",
            VerdictOn::ALL.map(|on| Segment::new(on.key(), on.label())),
        )
        .selected(if self.verdict.on == VerdictOn::Run {
            0
        } else {
            1
        })
        .runs(Command::VerdictScope, cx)
        .on_change(move |choice, window, cx| {
            let pick =
                Invocation::new(Command::VerdictScope).text("scope", VerdictOn::ALL[choice].key());
            view.update(cx, |this, cx| {
                let _ = this.run(pick, window, cx);
            });
        });
        let facts = self.facts(cx);
        let button =
            |key: &'static str, label: &'static str, glyph: IconName, cx: &mut Context<Self>| {
                let invocation = Invocation::new(Command::VerdictGive).text("choice", key);
                let refused = match invocation.check(&facts) {
                    Err(Refusal::Disabled(reason)) => Some(reason),
                    _ => None,
                };
                div()
                    .id(SharedString::from(format!("{BAND}.{key}.tip")))
                    .flex_none()
                    .when_some(refused, |slot, reason| {
                        slot.tooltip(ui::tooltip(format!("{label}\n{reason}")))
                    })
                    .child(
                        Button::new(format!("{BAND}.{key}"), label)
                            .variant(ButtonVariant::Secondary)
                            .icon(glyph)
                            .disabled(refused.is_some())
                            .runs(Command::VerdictGive, cx)
                            .on_click(cx.listener(move |this, _, window, cx| {
                                let give =
                                    Invocation::new(Command::VerdictGive).text("choice", key);
                                let _ = this.run(give, window, cx);
                            })),
                    )
            };
        let field = self.verdict_note(window, cx);
        // What the click judges, and under whose name it is written.
        let mut said = match &target.shown {
            Some((light, view)) => format!("On {view}, {light}"),
            None => "On every light and view of the run".to_string(),
        };
        match &content.writes {
            crate::library::Writes::As(actor) if actor != service::PERSON => {
                said.push_str(&format!("; written as {actor}, not as you"));
            }
            _ => {}
        }
        div()
            .flex_none()
            .flex()
            .flex_col()
            .gap(space::XS)
            .px(space::LG)
            .pt(space::SM)
            .pb(space::MD)
            .border_b_1()
            .border_color(colors.hairline())
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(space::MD)
                    .child(
                        div()
                            .flex_none()
                            .font_weight(FontWeight::SEMIBOLD)
                            .child(title.clone()),
                    )
                    .child(div().flex_none().child(scope))
                    .child(button("keep", "Keep", IconName::Check, cx))
                    .child(button("rework", "Rework", IconName::RotateCcw, cx))
                    .child(button("reject", "Reject", IconName::X, cx))
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .key_context(crate::commands::TEXT_CONTEXT)
                            .child(
                                TextField::new(NOTE, "What should change", &field)
                                    .size(FieldSize::Compact)
                                    .placeholder("What should change, in your words"),
                            ),
                    ),
            )
            .child(
                div()
                    .text_size(text::SMALL.0)
                    .line_height(text::SMALL.1)
                    .text_color(colors.text_tertiary)
                    .child(said.clone())
                    .automation(Node::new(format!("{BAND}.target"), Role::Text, said)),
            )
            .automation(Node::new(BAND, Role::Region, title))
            .into_any_element()
    }
}
