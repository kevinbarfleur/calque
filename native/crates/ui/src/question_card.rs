//! The parts of a question's card and of its receipt (F-111: IMD-18,
//! IMD-19, IMD-20, IMD-22, IMD-23, IMD-32, IMD-35, TRP-32, TRC-22, FEE-23).
//!
//! # A field's prompt
//!
//! The question itself, 15/21 semibold: what the agent asks leads, never a
//! server's generic heading (D-056). A multiple choice adds its counter at
//! the end of the line, "selected/total" in 12/16 tabular figures, tertiary
//! (IMD-18, IMD-20).
//!
//! # An option
//!
//! A full-width row of the design system ([`ListRow`], large): its number
//! (1 to 9 pick it from the keyboard), the label on up to three lines and
//! its description under it (D-037), with the rows' hover, press and focus
//! fills, which fade (better than the original 44: the reference has only a
//! pressed opacity). A single choice shows a 16 px check at the end of the
//! picked row (IMD-19); a multiple choice a 20 px disc before the label that
//! fills with a check (IMD-20). While an answer travels or after it was
//! taken the card is read-only: the picked rows stay as they are, the
//! others fade to the disabled opacity and take no click (IMD-23).
//!
//! # The footer (IMD-35)
//!
//! The tally, 14/18 semibold on one line, says what will be sent ("Choose
//! above" while nothing is), then the actions at the end: Dismiss, and Send,
//! which rests at the disabled opacity until the answer is complete, reads
//! "Sending..." while it travels, and once taken gives way to a 14 px check
//! and "Sent", crossfaded on the state colour transition rather than
//! swapped.
//!
//! # The receipt (TRC-22, FEE-23)
//!
//! An answered question stays in the transcript as a quiet block: a check
//! and "Answer sent" in the success ink (or "Not answered" in the tertiary
//! ink when it was dismissed or failed), then each question asked with the
//! answer given, at 13/20.

use crate::automation::{Automation as _, Node, Role};
use crate::glyphs::CheckDisc;
use crate::icon::{Glyph, IconName};
use crate::list_row::ListRow;
use crate::motion;
use crate::theme::{ActiveTheme as _, Status};
use crate::tokens::{ControlSize, request, space};
use gpui_kit::base::motion::transition;
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{
    AnyElement, App, ClickEvent, ElementId, FontWeight, IntoElement, ParentElement as _,
    RenderOnce, SharedString, Styled as _, Window, div,
};
use std::rc::Rc;

/// How many options a field takes, for its option rows.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Choice {
    Single,
    Multiple,
}

/// The prompt of one field, with the counter of a multiple choice.
#[derive(IntoElement)]
pub struct FieldPrompt {
    id: SharedString,
    text: SharedString,
    counter: Option<(usize, usize)>,
}

impl FieldPrompt {
    pub fn new(id: impl Into<SharedString>, text: impl Into<SharedString>) -> Self {
        Self {
            id: id.into(),
            text: text.into(),
            counter: None,
        }
    }

    /// The counter alone, for a field whose question titles its card.
    pub fn counter_only(id: impl Into<SharedString>, selected: usize, total: usize) -> Self {
        Self::new(id, "").counter(selected, total)
    }

    /// "selected/total" at the end of the line (IMD-20).
    pub fn counter(mut self, selected: usize, total: usize) -> Self {
        self.counter = Some((selected, total));
        self
    }
}

/// The counter's words: "2/4".
pub fn counter_text(selected: usize, total: usize) -> String {
    format!("{selected}/{total}")
}

impl RenderOnce for FieldPrompt {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let colors = cx.theme().colors;
        let (size, line) = request::QUESTION;
        let (counter_size, counter_line) = request::COUNTER;
        let counter = self.counter.map(|(selected, total)| {
            let text = counter_text(selected, total);
            div()
                .flex_none()
                .text_size(counter_size)
                .line_height(counter_line)
                .text_color(colors.text_tertiary)
                .font_features(tabular())
                .child(text.clone())
                .automation(Node::new(format!("{}.counter", self.id), Role::Text, text))
        });
        let prompt = (!self.text.is_empty()).then(|| {
            div()
                .flex_1()
                .min_w_0()
                .text_size(size)
                .line_height(line)
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(colors.text)
                .child(self.text.clone())
                .automation(Node::new(self.id, Role::Heading, self.text))
        });
        div()
            .flex()
            .items_baseline()
            .justify_end()
            .gap(space::MD)
            .children(prompt)
            .children(counter)
    }
}

type ClickHandler = Rc<dyn Fn(&ClickEvent, &mut Window, &mut App)>;

/// Figures of one width, so a counter and the numbers line up.
fn tabular() -> gpui_kit::FontFeatures {
    gpui_kit::FontFeatures(std::sync::Arc::new(vec![("tnum".into(), 1)]))
}

/// One option of a choice (see the module documentation).
#[derive(IntoElement)]
pub struct ChoiceOption {
    id: SharedString,
    label: SharedString,
    description: Option<SharedString>,
    number: usize,
    choice: Choice,
    picked: bool,
    read_only: bool,
    command: Option<SharedString>,
    on_click: Option<ClickHandler>,
}

impl ChoiceOption {
    /// `number` counts from 1.
    pub fn new(
        id: impl Into<SharedString>,
        label: impl Into<SharedString>,
        number: usize,
        choice: Choice,
    ) -> Self {
        Self {
            id: id.into(),
            label: label.into(),
            description: None,
            number,
            choice,
            picked: false,
            read_only: false,
            command: None,
            on_click: None,
        }
    }

    /// Its description; one that only repeats the label is not drawn.
    pub fn description(mut self, description: Option<impl Into<SharedString>>) -> Self {
        let label = self.label.clone();
        self.description = description
            .map(Into::into)
            .filter(|text: &SharedString| !text.trim().is_empty() && text.trim() != label.trim());
        self
    }

    pub fn picked(mut self, picked: bool) -> Self {
        self.picked = picked;
        self
    }

    /// An answer travels or was taken: the row takes no click.
    pub fn read_only(mut self, read_only: bool) -> Self {
        self.read_only = read_only;
        self
    }

    pub fn command(mut self, command: impl Into<SharedString>) -> Self {
        self.command = Some(command.into());
        self
    }

    pub fn on_click(
        mut self,
        handler: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_click = Some(Rc::new(handler));
        self
    }
}

impl RenderOnce for ChoiceOption {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let colors = cx.theme().colors;
        let (size, line) = request::DETAIL;
        let number = div()
            .min_w(request::OPTION_INDEX)
            .text_size(size)
            .line_height(line)
            .text_color(colors.text_tertiary)
            .font_features(tabular())
            .child(self.number.to_string());
        let leading = div()
            .flex()
            .items_center()
            .gap(space::MD)
            .child(number)
            .when(self.choice == Choice::Multiple, |leading| {
                leading.child(CheckDisc::new(self.picked))
            });
        let check = (self.choice == Choice::Single && self.picked)
            .then(|| Glyph::CHECK.icon(IconName::Check, colors.primary));
        let on_click = self.on_click.filter(|_| !self.read_only);
        ListRow::new(self.id, self.label)
            .size(ControlSize::Large)
            .lines(3)
            .leading(leading)
            .checked(self.picked)
            .disabled(self.read_only && !self.picked)
            .when_some(self.description, |row, description| {
                row.subtitle(description)
            })
            .when_some(check, |row, check| row.accessory(check))
            .when_some(self.command, |row, command| row.command(command))
            // Read-only, the click does nothing (IMD-23).
            .on_click(move |event, window, cx| {
                if let Some(handler) = &on_click {
                    handler(event, window, cx);
                }
            })
    }
}

/// How the answer stands, for the footer's end.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SendState {
    /// Not sent yet; `ready`: complete enough to send.
    Idle {
        ready: bool,
    },
    Sending,
    Sent,
}

/// The answer footer: the tally, Dismiss, and Send (see the module
/// documentation).
#[derive(IntoElement)]
pub struct AnswerFooter {
    id: SharedString,
    tally: Option<SharedString>,
    actions: Vec<AnyElement>,
    state: SendState,
}

/// What the tally says while nothing is chosen (IMD-35).
pub const NOTHING_CHOSEN: &str = "Choose above";

impl AnswerFooter {
    /// `tally`: what will be sent, `None` while nothing is.
    pub fn new(
        id: impl Into<SharedString>,
        tally: Option<impl Into<SharedString>>,
        state: SendState,
    ) -> Self {
        Self {
            id: id.into(),
            tally: tally.map(Into::into),
            actions: Vec::new(),
            state,
        }
    }

    /// An action at the end, such as Dismiss or Send.
    pub fn action(mut self, action: impl IntoElement) -> Self {
        self.actions.push(action.into_any_element());
        self
    }
}

impl RenderOnce for AnswerFooter {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let colors = cx.theme().colors;
        let (size, line) = request::TALLY;
        let tally = self.tally.clone().unwrap_or_else(|| NOTHING_CHOSEN.into());
        let ink = if self.tally.is_some() {
            colors.text
        } else {
            colors.text_tertiary
        };
        let sent = self.state == SendState::Sent;
        // "Sent" fades in over the actions' place (IMD-35, better than the
        // original 44).
        let element = ElementId::Name(format!("{}.sent", self.id).into());
        let shown = transition(
            element,
            if sent { 1. } else { 0. },
            motion::state_color(),
            window,
            cx,
        );
        let (receipt_size, receipt_line) = request::RECEIPT;
        let receipt = sent.then(|| {
            div()
                .flex()
                .items_center()
                .gap(space::XS)
                .opacity(shown)
                .child(Glyph::ROW.icon(IconName::Check, colors.text_secondary))
                .child(
                    div()
                        .text_size(receipt_size)
                        .line_height(receipt_line)
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(colors.text_secondary)
                        .child("Sent"),
                )
                .automation(Node::new(format!("{}.sent", self.id), Role::Status, "Sent"))
        });
        div()
            .flex()
            .items_center()
            .gap(space::LG)
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .text_size(size)
                    .line_height(line)
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(ink)
                    .text_ellipsis()
                    .whitespace_nowrap()
                    .overflow_hidden()
                    .child(tally.clone())
                    .automation(Node::new(format!("{}.tally", self.id), Role::Status, tally)),
            )
            .when(!sent, |footer| {
                footer.child(
                    div()
                        .flex()
                        .items_center()
                        .gap(request::BUTTON_GAP)
                        .children(self.actions),
                )
            })
            .children(receipt)
    }
}

/// One question of a receipt and the answer given.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Answered {
    pub prompt: SharedString,
    /// `None` when nothing was given.
    pub answer: Option<SharedString>,
}

/// An answered question in the transcript (see the module documentation).
#[derive(IntoElement)]
pub struct AnswerReceipt {
    id: SharedString,
    sent: bool,
    lines: Vec<Answered>,
}

/// What a receipt's head says.
pub const ANSWER_SENT: &str = "Answer sent";
pub const NOT_ANSWERED: &str = "Not answered";

impl AnswerReceipt {
    /// `sent`: the question was answered, rather than dismissed or failed.
    pub fn new(id: impl Into<SharedString>, sent: bool, lines: Vec<Answered>) -> Self {
        Self {
            id: id.into(),
            sent,
            lines,
        }
    }
}

impl RenderOnce for AnswerReceipt {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let colors = cx.theme().colors;
        let (size, line) = request::RECEIPT;
        let (head, ink, glyph) = if self.sent {
            (
                ANSWER_SENT,
                colors.hue(Status::Success).strong,
                IconName::Check,
            )
        } else {
            (NOT_ANSWERED, colors.text_tertiary, IconName::X)
        };
        let description = self
            .lines
            .iter()
            .map(|answered| match &answered.answer {
                Some(answer) => format!("{}: {answer}", answered.prompt),
                None => answered.prompt.to_string(),
            })
            .collect::<Vec<_>>()
            .join("\n");
        div()
            .flex()
            .flex_col()
            .gap(space::HAIR)
            .text_size(size)
            .line_height(line)
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(space::SM)
                    .text_color(ink)
                    .font_weight(FontWeight::SEMIBOLD)
                    .child(Glyph::ROW.icon(glyph, ink))
                    .child(head),
            )
            .children(self.lines.into_iter().map(|answered| {
                div()
                    .flex()
                    .flex_wrap()
                    .gap_x(space::SM)
                    .pl(Glyph::ROW.size + space::SM)
                    .child(
                        div()
                            .text_color(colors.text_secondary)
                            .child(answered.prompt),
                    )
                    .when_some(answered.answer, |line, answer| {
                        line.child(div().text_color(colors.text).child(answer))
                    })
            }))
            .automation(Node::new(self.id, Role::Status, head).description(description))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_description_that_repeats_the_label_is_not_drawn() {
        let option = |description: &str| {
            ChoiceOption::new("o", "Red", 1, Choice::Single)
                .description(Some(description.to_string()))
                .description
        };
        assert_eq!(option("Red"), None);
        assert_eq!(option("  "), None);
        assert_eq!(option("A warm hue"), Some("A warm hue".into()));
    }

    #[test]
    fn the_counter_reads_selected_over_total() {
        assert_eq!(counter_text(2, 4), "2/4");
        assert_eq!(counter_text(0, 3), "0/3");
    }
}
