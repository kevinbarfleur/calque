//! The agent status chip: the first chip of the composer's control row,
//! which says at a glance whether the agent works and for how long (CHP-03,
//! F-082), and opens the menu that interrupts it (CHP-04).
//!
//! # Anatomy
//!
//! The shared chip body ([`crate::chip`]): the working mark at its chip
//! size ([`Place::Chip`]) in the chip's mark box, then the elapsed time,
//! such as "now", "3m" or "2h", which the caller words and keeps current
//! (`crate::time::age`). The mark stands in for the reference's turning 2
//! by 2 grid (inventory README, default 48 and conflict C7).
//!
//! # States
//!
//! | Agent | Mark | Ink of mark and label |
//! | --- | --- | --- |
//! | Working | breathes on the shared beat | the text colour, full |
//! | Idle | still | the text colour at [`IDLE_STRENGTH`] |
//!
//! The reference draws its idle chip at 39 percent (0.78 times 0.5); ours
//! takes the working mark's idle strength, 0.4, so the chip and its mark
//! read as one. A change of state fades the ink over
//! [`motion::state_color`], as the mark's own colour does.
//!
//! Hover, pressed, focus-visible, expanded (its menu open) and disabled are
//! the chip body's.
//!
//! # Automation
//!
//! A button named "Agent working" or "Agent idle" unless the caller names
//! it more precisely (CHP-03), valued by the state's key, described by the
//! elapsed time it shows (a disabled chip by its reason instead), busy
//! while the agent works, expanded while its menu is open, with the command
//! it runs. Its mark is `<id>.mark`.

use crate::chip::Chip;
use crate::interaction::{Interaction, child_id};
use crate::motion;
use crate::theme::ActiveTheme as _;
use crate::working_mark::{self, Activity, Place, WorkingMark};
use gpui_kit::base::motion::transition;
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{App, ClickEvent, ElementId, IntoElement, RenderOnce, SharedString, Window};
use std::rc::Rc;

pub use crate::working_mark::IDLE_STRENGTH;

/// The chip's accessible name for `activity` (CHP-03).
pub fn name(activity: Activity) -> &'static str {
    if activity.is_busy() {
        "Agent working"
    } else {
        "Agent idle"
    }
}

type ClickHandler = Rc<dyn Fn(&ClickEvent, &mut Window, &mut App)>;

/// The agent status chip. See the module documentation.
#[derive(IntoElement)]
pub struct StatusChip {
    id: SharedString,
    activity: Activity,
    name: Option<SharedString>,
    value: Option<SharedString>,
    elapsed: Option<SharedString>,
    tooltip: Option<SharedString>,
    expanded: bool,
    disabled: Option<SharedString>,
    visible: bool,
    command: Option<SharedString>,
    on_click: Option<ClickHandler>,
    preview: Option<Interaction>,
    preview_focus: bool,
}

impl StatusChip {
    /// `id` is the automation id; `activity` is `Working` while the agent
    /// takes a turn, any other is drawn idle.
    pub fn new(id: impl Into<SharedString>, activity: Activity) -> Self {
        Self {
            id: id.into(),
            activity,
            name: None,
            value: None,
            elapsed: None,
            tooltip: None,
            expanded: false,
            disabled: None,
            visible: true,
            command: None,
            on_click: None,
            preview: None,
            preview_focus: false,
        }
    }

    /// A more precise name than [`name`], such as "Agent stopping".
    pub fn name(mut self, name: impl Into<SharedString>) -> Self {
        self.name = Some(name.into());
        self
    }

    /// Its node's value: the activity's key unless given.
    pub fn value(mut self, value: impl Into<SharedString>) -> Self {
        self.value = Some(value.into());
        self
    }

    /// The elapsed time, such as "3m"; none draws the mark alone.
    pub fn elapsed(mut self, elapsed: Option<impl Into<SharedString>>) -> Self {
        self.elapsed = elapsed.map(Into::into);
        self
    }

    pub fn tooltip(mut self, tooltip: impl Into<SharedString>) -> Self {
        self.tooltip = Some(tooltip.into());
        self
    }

    /// Its menu is open.
    pub fn expanded(mut self, expanded: bool) -> Self {
        self.expanded = expanded;
        self
    }

    /// The chip takes no input, for this reason.
    pub fn disabled(mut self, reason: Option<impl Into<SharedString>>) -> Self {
        self.disabled = reason.map(Into::into);
        self
    }

    /// Whether the chip can be seen, as far as the caller knows: its mark
    /// rests when it cannot ([`WorkingMark::visible`]).
    pub fn visible(mut self, visible: bool) -> Self {
        self.visible = visible;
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

impl RenderOnce for StatusChip {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let colors = cx.theme().colors;
        // Working or idle: the chip knows no other state (CHP-03).
        let activity = if self.activity.is_busy() {
            Activity::Working
        } else {
            Activity::Idle
        };
        let id = ElementId::Name(self.id.clone());
        let ink = transition(
            child_id(&id, "ink"),
            working_mark::ink(activity, Place::Chip, &colors),
            motion::state_color(),
            window,
            cx,
        );
        let mark = WorkingMark::new(format!("{}.mark", self.id), activity)
            .place(Place::Chip)
            .visible(self.visible);
        let name = self.name.unwrap_or_else(|| name(activity).into());
        let tooltip = self.tooltip.unwrap_or_else(|| match &self.elapsed {
            Some(elapsed) => format!("{name}, {elapsed}").into(),
            None => name.clone(),
        });
        let chip = Chip::new(self.id, name)
            .lead(mark)
            .description(self.elapsed.clone())
            .label(self.elapsed)
            .ink(ink)
            .value(self.value.unwrap_or_else(|| activity.key().into()))
            .tooltip(tooltip)
            .expanded(self.expanded)
            .busy(activity.is_busy())
            .disabled(self.disabled)
            .when_some(self.command, |chip, command| chip.command(command))
            .handler(self.on_click)
            .when_some(self.preview, |chip, interaction| chip.preview(interaction));
        if self.preview_focus {
            chip.preview_focus()
        } else {
            chip
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_chip_is_named_by_what_the_agent_does() {
        assert_eq!(name(Activity::Working), "Agent working");
        assert_eq!(name(Activity::Idle), "Agent idle");
        // Waiting for the person is not work in progress.
        assert_eq!(name(Activity::Waiting), "Agent idle");
    }
}
