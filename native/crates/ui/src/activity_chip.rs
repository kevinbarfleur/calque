//! The activity chip and its list: what runs or waits in the open chat
//! right now (F-086: CHP-15 as 06-gaps 12 adapts it, on the chip shape of
//! CHP-02 and the shared popover of CHP-16).
//!
//! # The chip
//!
//! The last chip of the composer's control row, shown only while something
//! runs or waits (the caller leaves it out otherwise). The shared chip body
//! ([`crate::chip`]): a glyph in the mark's box at the chips' line
//! ([`Glyph::CHIP`]), then the count of what runs and waits.
//!
//! | What there is | Glyph | Value |
//! | --- | --- | --- |
//! | at least one running tool call | the terminal | `running` |
//! | only messages waiting | an hourglass | `waiting` |
//!
//! The reference draws its own hourglass, 12.5 px at a 1.95 line with an
//! ink inset; ours is the bundled one at the chips' size and line, so the
//! row keeps one drawing per meaning.
//!
//! Its ink is the secondary text colour: the reference dims every chip but
//! the status chip (`CHIP_OPACITY` 0.78 over the same colour), so the
//! status chip stays the strongest of the row.
//!
//! Hover, pressed, focus-visible, expanded (its list open) and disabled
//! are the chip body's.
//!
//! # The list
//!
//! [`ActivityList`], in the row's shared popover ([`crate::ChipList`]):
//!
//! 1. "Running": a row per running tool call, titled by what it acts on
//!    (its command, its file), its tool's name under it. Choosing one
//!    reveals the call in the transcript (the caller's handler).
//! 2. "Queued": a row per message waiting to reach the agent, its first
//!    line over the note that says how it waits, and a Withdraw button,
//!    disabled with its reason when the message cannot be withdrawn now.
//!
//! Each section shows only when it has rows (CHP-15).
//!
//! # Automation
//!
//! The chip is a button named by [`name`] ("2 running, 1 queued"), valued
//! `running` or `waiting` (its glyph), described by the same words, with
//! the command it runs. The list is `<id>.list` (`<id>` being the
//! popover's dialog) with its sections `<id>.running` and `<id>.queued`; each entry's row is its caller's id,
//! a queued row's label `<id>.label` and its button the caller's.

use crate::chip::Chip;
use crate::chip_list::ChipList;
use crate::form::{FormSection, NavRow, PreferenceRow, SectionRow};
use crate::icon::{Glyph, IconName};
use crate::interaction::{Interaction, OnHover};
use crate::theme::ActiveTheme as _;
use crate::{Button, ButtonVariant, ControlSize};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{App, ClickEvent, IntoElement, RenderOnce, SharedString, Window};
use std::rc::Rc;

/// The chip's accessible name: the non-zero parts, "2 running, 1 queued"
/// (CHP-15's "`N` running"), or "Activity" when nothing is counted.
pub fn name(running: usize, queued: usize) -> String {
    let parts: Vec<String> = [(running, "running"), (queued, "queued")]
        .into_iter()
        .filter(|(count, _)| *count > 0)
        .map(|(count, what)| format!("{count} {what}"))
        .collect();
    if parts.is_empty() {
        "Activity".into()
    } else {
        parts.join(", ")
    }
}

/// What the chip's glyph says: something runs, or only messages wait.
pub fn lead_key(running: usize) -> &'static str {
    if running > 0 { "running" } else { "waiting" }
}

type ClickHandler = Rc<dyn Fn(&ClickEvent, &mut Window, &mut App)>;

/// The activity chip. See the module documentation.
#[derive(IntoElement)]
pub struct ActivityChip {
    id: SharedString,
    running: usize,
    queued: usize,
    expanded: bool,
    disabled: Option<SharedString>,
    command: Option<SharedString>,
    on_click: Option<ClickHandler>,
    on_hover: Option<OnHover>,
    preview: Option<Interaction>,
    preview_focus: bool,
}

impl ActivityChip {
    /// `id` is the automation id; `running` counts the running tool calls
    /// and `queued` the messages waiting.
    pub fn new(id: impl Into<SharedString>, running: usize, queued: usize) -> Self {
        Self {
            id: id.into(),
            running,
            queued,
            expanded: false,
            disabled: None,
            command: None,
            on_click: None,
            on_hover: None,
            preview: None,
            preview_focus: false,
        }
    }

    /// Its list is open.
    pub fn expanded(mut self, expanded: bool) -> Self {
        self.expanded = expanded;
        self
    }

    /// The chip takes no input, for this reason.
    pub fn disabled(mut self, reason: Option<impl Into<SharedString>>) -> Self {
        self.disabled = reason.map(Into::into);
        self
    }

    /// The id of the command the chip runs, from the application's table.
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

    /// Hears the pointer enter and leave it (`Chip::on_hover`).
    pub fn on_hover(mut self, handler: impl Fn(bool, &mut Window, &mut App) + 'static) -> Self {
        self.on_hover = Some(Rc::new(handler));
        self
    }

    /// Draws the chip in a fixed pointer state, for the component gallery.
    pub fn preview(mut self, interaction: Interaction) -> Self {
        self.preview = Some(interaction);
        self
    }

    /// Draws the focus ring regardless of focus, for the component gallery.
    pub fn preview_focus(mut self) -> Self {
        self.preview_focus = true;
        self
    }
}

impl RenderOnce for ActivityChip {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let ink = cx.theme().colors.text_secondary;
        let glyph = if self.running > 0 {
            IconName::Terminal
        } else {
            IconName::Hourglass
        };
        let name = name(self.running, self.queued);
        let chip = Chip::new(self.id, name.clone())
            .lead(Glyph::CHIP.icon(glyph, ink))
            .label(Some((self.running + self.queued).to_string()))
            .ink(ink)
            .value(lead_key(self.running))
            .description(Some(name))
            .expanded(self.expanded)
            .disabled(self.disabled)
            .when_some(self.command, |chip, command| chip.command(command))
            .handler(self.on_click)
            .on_hover(self.on_hover)
            .when_some(self.preview, |chip, interaction| chip.preview(interaction));
        if self.preview_focus {
            chip.preview_focus()
        } else {
            chip
        }
    }
}

/// A running tool call of the list.
pub struct RunningEntry {
    /// Its row's automation id.
    pub id: SharedString,
    /// What the call acts on, such as its command.
    pub title: SharedString,
    /// The tool's name.
    pub tool: SharedString,
    /// The command its row runs.
    pub command: Option<SharedString>,
    pub on_click: Option<ClickHandler>,
}

impl RunningEntry {
    pub fn new(
        id: impl Into<SharedString>,
        title: impl Into<SharedString>,
        tool: impl Into<SharedString>,
    ) -> Self {
        Self {
            id: id.into(),
            title: title.into(),
            tool: tool.into(),
            command: None,
            on_click: None,
        }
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

/// A message of the list waiting to reach the agent.
pub struct QueuedEntry {
    /// Its row's automation id; its Withdraw button is `<id>.withdraw`.
    pub id: SharedString,
    /// Its first line.
    pub text: SharedString,
    /// How it waits, such as "Queued: sent when the turn ends.".
    pub note: SharedString,
    /// Why it cannot be withdrawn now, when it cannot.
    pub blocked: Option<SharedString>,
    /// The command Withdraw runs.
    pub command: Option<SharedString>,
    pub on_withdraw: Option<ClickHandler>,
}

impl QueuedEntry {
    pub fn new(
        id: impl Into<SharedString>,
        text: impl Into<SharedString>,
        note: impl Into<SharedString>,
    ) -> Self {
        Self {
            id: id.into(),
            text: text.into(),
            note: note.into(),
            blocked: None,
            command: None,
            on_withdraw: None,
        }
    }

    /// Withdraw waits, for this reason.
    pub fn blocked(mut self, reason: Option<impl Into<SharedString>>) -> Self {
        self.blocked = reason.map(Into::into);
        self
    }

    pub fn command(mut self, command: impl Into<SharedString>) -> Self {
        self.command = Some(command.into());
        self
    }

    pub fn on_withdraw(
        mut self,
        handler: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_withdraw = Some(Rc::new(handler));
        self
    }
}

/// The word on a queued message's button.
pub const WITHDRAW: &str = "Withdraw";

/// The activity chip's list. See the module documentation.
#[derive(IntoElement)]
pub struct ActivityList {
    id: SharedString,
    running: Vec<RunningEntry>,
    queued: Vec<QueuedEntry>,
}

impl ActivityList {
    /// `id` is the list's automation id.
    pub fn new(id: impl Into<SharedString>) -> Self {
        Self {
            id: id.into(),
            running: Vec::new(),
            queued: Vec::new(),
        }
    }

    pub fn running(mut self, entries: impl IntoIterator<Item = RunningEntry>) -> Self {
        self.running.extend(entries);
        self
    }

    pub fn queued(mut self, entries: impl IntoIterator<Item = QueuedEntry>) -> Self {
        self.queued.extend(entries);
        self
    }
}

impl RenderOnce for ActivityList {
    fn render(self, _: &mut Window, _: &mut App) -> impl IntoElement {
        // The handlers are passed straight to the controls, so each one
        // declares its own node with them.
        let running = self.running.into_iter().map(|entry| {
            let handler = entry.on_click;
            NavRow::new(entry.id, entry.title)
                .subtitle(entry.tool)
                .when_some(entry.command, |row, command| row.command(command))
                .on_click(move |event, window, cx| {
                    if let Some(handler) = &handler {
                        handler(event, window, cx);
                    }
                })
        });
        let queued = self.queued.into_iter().map(|entry| {
            let handler = entry.on_withdraw;
            let button = Button::new(format!("{}.withdraw", entry.id), WITHDRAW)
                .variant(ButtonVariant::Ghost)
                .size(ControlSize::Small)
                // A disabled button takes no click.
                .disabled(entry.blocked.is_some())
                .when_some(entry.command, |button, command| button.command(command))
                .on_click(move |event, window, cx| {
                    if let Some(handler) = &handler {
                        handler(event, window, cx);
                    }
                });
            let row = PreferenceRow::new(entry.id, entry.text, button);
            match entry.blocked {
                Some(reason) => row.disabled(reason),
                None => row.subtitle(entry.note),
            }
        });
        // Each section only when it has rows (CHP-15): a title alone would
        // still draw.
        let section = |key: &str, title: &str, rows: Vec<SectionRow>| {
            (!rows.is_empty()).then(|| {
                FormSection::new(format!("{}.{key}", self.id), title.to_string())
                    .titled()
                    .rows(rows)
            })
        };
        let running = section(
            "running",
            "Running",
            running.map(SectionRow::from).collect(),
        );
        let queued = section("queued", "Queued", queued.map(SectionRow::from).collect());
        let mut list = ChipList::new(self.id.clone(), "Activity");
        for section in [running, queued].into_iter().flatten() {
            list = list.section(section);
        }
        list
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_chip_is_named_by_what_runs_and_waits() {
        assert_eq!(name(1, 0), "1 running");
        assert_eq!(name(2, 1), "2 running, 1 queued");
        assert_eq!(name(0, 3), "3 queued");
        assert_eq!(name(0, 0), "Activity");
    }

    #[test]
    fn the_glyph_says_running_while_a_call_runs() {
        assert_eq!(lead_key(1), "running");
        assert_eq!(lead_key(0), "waiting");
    }
}
