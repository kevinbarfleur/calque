//! The files chip and its list: the files attached to the chat and the
//! files its agent edited (F-109: CHP-14, which the README's default 25
//! turns from the reference's shares into one "Files" chip; on the chip
//! shape of CHP-02 and the shared popover of CHP-16).
//!
//! # The chip
//!
//! A chip of the composer's control row, after the child agents chip and
//! before the activity chip (CHP-01: agents, shares, activity), shown only
//! while the chat has at least one such file (the caller leaves it out
//! otherwise). The shared chip body ([`crate::chip`]): the paperclip glyph
//! in the mark's box at the chips' line ([`Glyph::CHIP`]), then the count,
//! in the secondary ink as the other list chips. The count is every file,
//! even when the list stops at [`LISTED`].
//!
//! Hover, pressed, focus-visible, expanded (its list open) and disabled
//! are the chip body's.
//!
//! # The list
//!
//! [`FilesList`], in the row's shared popover ([`crate::ChipList`]): one
//! section, "Files", with a row per file, newest first, titled by the
//! file's name with what it is under it ("Attached image", "Edited, +2
//! -1"). Choosing a row opens the file (the caller's handler).
//!
//! # Automation
//!
//! The chip is a button named by [`name`] ("1 file", "3 files"), valued by
//! the count, described by the same words, with the command it runs. The
//! list is `<id>.list` (`<id>` being the popover's dialog) with its section
//! `<id>.all`; each row is its caller's id.

use crate::chip::Chip;
use crate::chip_list::ChipList;
use crate::form::{FormSection, NavRow, SectionRow};
use crate::icon::{Glyph, IconName};
use crate::interaction::OnHover;
use crate::theme::ActiveTheme as _;
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{App, ClickEvent, IntoElement, RenderOnce, SharedString, Window};
use std::rc::Rc;

/// The most rows the list shows (CHP-14: at most 30).
pub const LISTED: usize = 30;

/// The chip's accessible name: "1 file" or "`N` files".
pub fn name(count: usize) -> String {
    if count == 1 {
        "1 file".into()
    } else {
        format!("{count} files")
    }
}

type ClickHandler = Rc<dyn Fn(&ClickEvent, &mut Window, &mut App)>;

/// The files chip. See the module documentation.
#[derive(IntoElement)]
pub struct FilesChip {
    id: SharedString,
    count: usize,
    expanded: bool,
    command: Option<SharedString>,
    on_click: Option<ClickHandler>,
    on_hover: Option<OnHover>,
}

impl FilesChip {
    /// `id` is the automation id; `count` every file it stands for.
    pub fn new(id: impl Into<SharedString>, count: usize) -> Self {
        Self {
            id: id.into(),
            count,
            expanded: false,
            command: None,
            on_click: None,
            on_hover: None,
        }
    }

    /// Its list is open.
    pub fn expanded(mut self, expanded: bool) -> Self {
        self.expanded = expanded;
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
}

impl RenderOnce for FilesChip {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let ink = cx.theme().colors.text_secondary;
        let name = name(self.count);
        Chip::new(self.id, name.clone())
            .lead(Glyph::CHIP.icon(IconName::Paperclip, ink))
            .label(Some(self.count.to_string()))
            .ink(ink)
            .value(self.count.to_string())
            .description(Some(name))
            .expanded(self.expanded)
            .when_some(self.command, |chip, command| chip.command(command))
            .handler(self.on_click)
            .on_hover(self.on_hover)
    }
}

/// A file of the list.
pub struct FileEntry {
    /// Its row's automation id.
    pub id: SharedString,
    /// The file's name.
    pub name: SharedString,
    /// What it is, such as "Attached image".
    pub detail: SharedString,
    /// The command its row runs.
    pub command: Option<SharedString>,
    pub on_click: Option<ClickHandler>,
}

impl FileEntry {
    pub fn new(
        id: impl Into<SharedString>,
        name: impl Into<SharedString>,
        detail: impl Into<SharedString>,
    ) -> Self {
        Self {
            id: id.into(),
            name: name.into(),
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

/// The files chip's list. See the module documentation.
#[derive(IntoElement)]
pub struct FilesList {
    id: SharedString,
    files: Vec<FileEntry>,
}

impl FilesList {
    /// `id` is the popover's automation id.
    pub fn new(id: impl Into<SharedString>) -> Self {
        Self {
            id: id.into(),
            files: Vec::new(),
        }
    }

    /// The files, newest first; only the first [`LISTED`] are listed.
    pub fn files(mut self, entries: impl IntoIterator<Item = FileEntry>) -> Self {
        self.files.extend(entries.into_iter().take(LISTED));
        self
    }
}

impl RenderOnce for FilesList {
    fn render(self, _: &mut Window, _: &mut App) -> impl IntoElement {
        // The handler is passed straight to the row, which declares its node.
        let rows: Vec<SectionRow> = self
            .files
            .into_iter()
            .map(|entry| {
                let handler = entry.on_click;
                NavRow::new(entry.id, entry.name)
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
        let mut list = ChipList::new(self.id.clone(), "Files");
        if !rows.is_empty() {
            list = list.section(
                FormSection::new(format!("{}.all", self.id), "Files")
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
        assert_eq!(name(1), "1 file");
        assert_eq!(name(2), "2 files");
        assert_eq!(name(31), "31 files");
    }
}
