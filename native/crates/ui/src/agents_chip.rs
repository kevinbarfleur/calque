//! The child agents chip and its list: the sub-agent chats the open chat
//! started that are still at work (F-089: CHP-13, on the chip shape of
//! CHP-02 and the shared popover of CHP-16).
//!
//! # The chip
//!
//! A chip of the composer's control row, before the activity chip (CHP-01:
//! agents, then shares, then activity, last), shown only while at least one
//! sub-agent lives (the caller leaves it out otherwise). The shared chip
//! body ([`crate::chip`]): the bot glyph in the mark's box at the chips'
//! line ([`Glyph::CHIP`]), then the count. Its ink is the secondary text
//! colour, as the activity chip's: the reference dims every chip but the
//! status chip.
//!
//! Hover, pressed, focus-visible, expanded (its list open) and disabled
//! are the chip body's.
//!
//! # The list
//!
//! [`AgentsList`], in the row's shared popover ([`crate::ChipList`]): one
//! section, "Agents", with a row per sub-agent, titled by its chat's title
//! with what it does under it, such as "Working". Choosing a row opens that
//! chat (the caller's handler).
//!
//! # Automation
//!
//! The chip is a button named by [`name`] ("1 agent", "2 agents"), valued
//! by the count, described by the same words, with the command it runs.
//! The list is `<id>.list` (`<id>` being the popover's dialog) with its
//! section `<id>.live`; each row is its caller's id.

use crate::chip::Chip;
use crate::chip_list::ChipList;
use crate::form::{FormSection, NavRow, SectionRow};
use crate::icon::{Glyph, IconName};
use crate::interaction::{Interaction, OnHover};
use crate::theme::ActiveTheme as _;
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{App, ClickEvent, IntoElement, RenderOnce, SharedString, Window};
use std::rc::Rc;

/// The chip's accessible name (CHP-13: "1 agent" or "`N` agents").
pub fn name(count: usize) -> String {
    if count == 1 {
        "1 agent".into()
    } else {
        format!("{count} agents")
    }
}

type ClickHandler = Rc<dyn Fn(&ClickEvent, &mut Window, &mut App)>;

/// The child agents chip. See the module documentation.
#[derive(IntoElement)]
pub struct AgentsChip {
    id: SharedString,
    count: usize,
    expanded: bool,
    disabled: Option<SharedString>,
    command: Option<SharedString>,
    on_click: Option<ClickHandler>,
    on_hover: Option<OnHover>,
    preview: Option<Interaction>,
    preview_focus: bool,
}

impl AgentsChip {
    /// `id` is the automation id; `count` the sub-agents at work.
    pub fn new(id: impl Into<SharedString>, count: usize) -> Self {
        Self {
            id: id.into(),
            count,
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

impl RenderOnce for AgentsChip {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let ink = cx.theme().colors.text_secondary;
        let name = name(self.count);
        let chip = Chip::new(self.id, name.clone())
            .lead(Glyph::CHIP.icon(IconName::Bot, ink))
            .label(Some(self.count.to_string()))
            .ink(ink)
            .value(self.count.to_string())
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

/// A sub-agent of the list.
pub struct AgentEntry {
    /// Its row's automation id.
    pub id: SharedString,
    /// Its chat's title.
    pub title: SharedString,
    /// What it does, such as "Working".
    pub detail: SharedString,
    /// The command its row runs.
    pub command: Option<SharedString>,
    pub on_click: Option<ClickHandler>,
}

impl AgentEntry {
    pub fn new(
        id: impl Into<SharedString>,
        title: impl Into<SharedString>,
        detail: impl Into<SharedString>,
    ) -> Self {
        Self {
            id: id.into(),
            title: title.into(),
            detail: detail.into(),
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

/// The child agents chip's list. See the module documentation.
#[derive(IntoElement)]
pub struct AgentsList {
    id: SharedString,
    agents: Vec<AgentEntry>,
}

impl AgentsList {
    /// `id` is the popover's automation id.
    pub fn new(id: impl Into<SharedString>) -> Self {
        Self {
            id: id.into(),
            agents: Vec::new(),
        }
    }

    pub fn agents(mut self, entries: impl IntoIterator<Item = AgentEntry>) -> Self {
        self.agents.extend(entries);
        self
    }
}

impl RenderOnce for AgentsList {
    fn render(self, _: &mut Window, _: &mut App) -> impl IntoElement {
        // The handler is passed straight to the row, which declares its node.
        let rows: Vec<SectionRow> = self
            .agents
            .into_iter()
            .map(|entry| {
                let handler = entry.on_click;
                NavRow::new(entry.id, entry.title)
                    .subtitle(entry.detail)
                    .when_some(entry.command, |row, command| row.command(command))
                    .on_click(move |event, window, cx| {
                        if let Some(handler) = &handler {
                            handler(event, window, cx);
                        }
                    })
                    .into()
            })
            .collect();
        let mut list = ChipList::new(self.id.clone(), "Agents");
        if !rows.is_empty() {
            list = list.section(
                FormSection::new(format!("{}.live", self.id), "Agents")
                    .titled()
                    .rows(rows),
            );
        }
        list
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_chip_is_named_by_its_count() {
        assert_eq!(name(1), "1 agent");
        assert_eq!(name(2), "2 agents");
        assert_eq!(name(12), "12 agents");
    }
}
