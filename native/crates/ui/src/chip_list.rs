//! The body of the popover the composer row's list chips share (CHP-16):
//! the activity chip's (F-086) and the child agents chip's (F-089).
//!
//! # Anatomy
//!
//! A column [`chip::POPOVER_WIDTH`] wide inside the popover's surface
//! (`crate::popover`), the settings form's titled sections stacked
//! [`space::LG`] apart ([`FormSection`]: a title, then a card of rows with
//! hairlines between them), as the chat info popover lays out its own
//! (F-073). A section with no row takes no room, so the reference's rule
//! "each only when non-empty" (CHP-15) is the caller's list of sections.
//! Past [`menu::MAX_HEIGHT`] the column scrolls, as a menu's body does.
//!
//! # States
//!
//! The rows' own: hover, pressed, focus-visible and disabled are the form
//! rows' and buttons' (`crate::form`).
//!
//! # Automation
//!
//! The column is the list `<id>.list`, named by the caller (`<id>` is the
//! popover's dialog, which holds it); each section is its own list and
//! each row its own node.
//!
//! [`chip::POPOVER_WIDTH`]: crate::tokens::chip::POPOVER_WIDTH

use crate::automation::{Automation as _, Node, Role};
use crate::form::FormSection;
use crate::tokens::{chip, menu, space};
use gpui_kit::{
    ElementId, InteractiveElement as _, IntoElement, ParentElement as _, RenderOnce, SharedString,
    StatefulInteractiveElement as _, Styled as _, div,
};

/// The popover's column of sections. See the module documentation.
#[derive(IntoElement)]
pub struct ChipList {
    id: SharedString,
    label: SharedString,
    sections: Vec<FormSection>,
}

impl ChipList {
    /// `id` is the popover's automation id, under which the column is
    /// `<id>.list`; `label` names the column.
    pub fn new(id: impl Into<SharedString>, label: impl Into<SharedString>) -> Self {
        Self {
            id: id.into(),
            label: label.into(),
            sections: Vec::new(),
        }
    }

    /// A section, drawn only when it has something to show.
    pub fn section(mut self, section: FormSection) -> Self {
        if !section.is_empty() {
            self.sections.push(section);
        }
        self
    }
}

impl RenderOnce for ChipList {
    fn render(self, _: &mut gpui_kit::Window, _: &mut gpui_kit::App) -> impl IntoElement {
        div()
            .id(ElementId::Name(format!("{}.body", self.id).into()))
            .w(chip::POPOVER_WIDTH)
            .max_h(menu::MAX_HEIGHT)
            .overflow_y_scroll()
            .p(space::SM)
            .flex()
            .flex_col()
            .gap(space::LG)
            .children(self.sections)
            .automation(Node::new(
                format!("{}.list", self.id),
                Role::List,
                self.label,
            ))
    }
}
