//! The sidebar's header (F-059): the reference's band (SH-12), above the
//! section strip.
//!
//! # Anatomy
//!
//! A row 44 px high (SH-12) whose top is the window's title bar, 12 px in
//! from each side, its items 8 px apart. Left to right:
//!
//! - Hide sidebar (F-036, `sidebar`): first, where "Show sidebar" appears
//!   once the sidebar has gone. The reference has none in an open sidebar
//!   (SH-20).
//! - The brand: the open project's name once the service says it
//!   (`/api/project`), the display name from `branding/app.json` until then,
//!   never the reference's logo or name. It is a heading with no click, so a
//!   press on it drags the window. The product has no mark of its own yet,
//!   so the name stands alone where Hideout draws its mark before it
//!   (`crate::branding`). After it, the project switcher's chevron, disabled
//!   while there is one project (`project.switch`).
//! - The free space, which drags the window.
//! - Settings: the gear opens the settings (`settings`).
//!
//! - While the core's service does not answer, the connection dot
//!   after the brand: the error dot, named "Disconnected", its tooltip
//!   saying why (`content`). Hideout draws its dot on its mark; the
//!   product has no mark, so the dot follows the name.
//!
//! Hideout's header also holds Search (the palette's toggle, in its Chats
//! section) and New chat; the shell has no palette yet and no chats. Under the header, Hideout's
//! list of chats fades its top edge once scrolled; the shell's lists hold
//! nothing to scroll yet.
//!
//! Every button is the design system's ghost icon button: its hover and
//! press washes fade where the reference's swap at once (README, "Better
//! than the original" 1), and its tooltip carries its chord from the
//! command table, where the reference's settings has no tooltip (01-gaps).
//! The title bar's rule holds: the buttons are the app's, every space
//! between them drags the window (`title_bar`).

#[cfg(test)]
mod tests;

use super::Shell;
use super::title_bar::{self, Drags as _, InTitleBar as _};
use crate::commands::{Command, Invocation, Runs as _};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{App, Context, FontWeight, IntoElement, ParentElement as _, Styled as _, div};
use serde_json::{Value, json};
use ui::automation::{Node, Role};
use ui::metrics::SIDEBAR_HEADER;
use ui::tokens::{space, text};
use ui::{ActiveTheme as _, Automation as _, ControlSize, IconButton, IconName};

/// The automation ids of the header and its parts.
pub const HEADER: &str = "sidebar.header";
pub const BRAND: &str = "sidebar.brand";
pub const SETTINGS: &str = "sidebar.settings";
pub const SWITCH: &str = "sidebar.project";

/// What the header names: the open project, once the service says it, else
/// the product.
pub fn brand_name(cx: &App) -> String {
    crate::library::content(cx)
        .project
        .ready()
        .map(|project| project.name.clone())
        .filter(|name| !name.trim().is_empty())
        .unwrap_or_else(|| crate::branding::display_name().to_string())
}

/// What the header keeps between frames.
#[derive(Default)]
pub struct Header {
    /// The settings are open (`settings`).
    pub(super) settings_open: bool,
}

impl Shell {
    /// The header: hide, the brand and settings.
    pub(super) fn sidebar_header(&self, cx: &mut Context<Self>) -> impl IntoElement {
        div()
            .h(SIDEBAR_HEADER)
            .flex_none()
            .flex()
            .items_center()
            .child(title_bar::drag(space::LG))
            .child(self.hide_sidebar_button(cx))
            .child(title_bar::drag(space::MD))
            .child(self.brand(cx))
            // While the service does not answer (`content`, SH-13).
            .children(self.connection_dot(cx))
            .child(div().flex_1().min_w(space::MD).h_full().drags())
            .child(
                IconButton::new(SETTINGS, IconName::Settings, "Settings")
                    .size(ControlSize::Medium)
                    // Pressed while the settings it opened are open.
                    .selected(self.column.header.settings_open)
                    .runs(Command::SettingsOpen, cx)
                    .on_click(cx.listener(|this, _, window, cx| {
                        let _ = this.run(Invocation::new(Command::SettingsOpen), window, cx);
                    }))
                    .in_title_bar(),
            )
            .child(title_bar::drag(space::LG))
            .automation(Node::new(HEADER, Role::Region, "Sidebar header"))
    }

    /// The open project's name, once the service says it; the product's
    /// name until then. The chevron after it is the project switcher, which
    /// waits for a second project (`project.switch`).
    fn brand(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let name = brand_name(cx);
        let reason = self.refusal(Command::ProjectSwitch, cx);
        div()
            .min_w_0()
            .h_full()
            .flex()
            .items_center()
            .gap(space::XS)
            .child(
                div()
                    .min_w_0()
                    .h_full()
                    .flex()
                    .items_center()
                    .drags()
                    .child(
                        div()
                            .min_w_0()
                            .truncate()
                            .text_size(text::LEAD.0)
                            .line_height(text::LEAD.1)
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(cx.theme().colors.text)
                            .child(name.clone()),
                    )
                    .automation(Node::new(BRAND, Role::Heading, name)),
            )
            .child(
                IconButton::new(SWITCH, IconName::ChevronDown, "Switch project")
                    .size(ControlSize::Small)
                    .runs(Command::ProjectSwitch, cx)
                    .disabled(reason.is_some())
                    .when_some(reason, |button, reason| button.note(reason))
                    .on_click(cx.listener(|this, _, window, cx| {
                        let _ = this.run(Invocation::new(Command::ProjectSwitch), window, cx);
                    }))
                    .in_title_bar(),
            )
    }

    /// The header as `state.get` reports it, under `sidebar.header` (see
    /// `super::state`).
    pub(super) fn header_state(&self, cx: &App) -> Value {
        json!({
            "brand": brand_name(cx),
            "settings": { "open": self.column.header.settings_open },
        })
    }
}
