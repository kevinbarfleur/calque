//! The chip body every chip of the composer's control row shares (CHP-02,
//! F-082): one shape, so the row reads evenly, and a width measured from
//! the label's own text.
//!
//! # Anatomy
//!
//! A capsule [`chip::HEIGHT`] high ([`chip::RADIUS`]), left to right:
//!
//! - its side, [`chip::PADDING_X`];
//! - its leading mark, centred in a box of [`chip::LEAD`]: the status
//!   chip's working mark, an activity glyph (the model chip's badge fills
//!   the same box, `crate::model_chip`);
//! - [`chip::GAP`], then its label: 13 on 16 at weight 500 with tabular
//!   digits, on one line, in the chip's ink;
//! - [`chip::END`] after the label, then its side.
//!
//! # Width
//!
//! The chip's width is set from its label's text measured in the label's
//! face ([`measure`], [`width`]), so it is known up front, before layout,
//! where the reference summed a table of hand-measured glyph widths that
//! counted any unknown character as a digit (CHP-02; inventory README,
//! "better than the original" 67). Tabular digits keep "12m" and "18m" the
//! same width, so a running time never shifts its neighbours. A chip with
//! no label is at least as wide as it is tall.
//!
//! # States
//!
//! - Rest: no plate. Hover and pressed: the ghost washes, on the system's
//!   timing. Expanded while its menu is open: the selected wash.
//! - Focus: a ring around the capsule, for keyboard focus only.
//! - Disabled: at [`DISABLED_OPACITY`], no input, its reason in its tooltip
//!   and its description.
//!
//! # Automation
//!
//! Role button with the caller's id and accessible name, its value and
//! description when given, hovered, pressed, focused, focus-visible,
//! expanded, disabled and busy, and the command it runs. Its mark's own
//! node, when it has one, sits under it.

use crate::automation::{Automation as _, Node, Role};
use crate::focus;
use crate::fonts;
use crate::interaction::{Fill, Interaction, OnHover, TrackInteraction as _, tracker};
use crate::theme::ActiveTheme as _;
use crate::tokens::{DISABLED_OPACITY, chip};
use gpui_kit::base::Button as Control;
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{
    AnyElement, App, ClickEvent, ElementId, Font, FontFeatures, FontWeight, Hsla, IntoElement,
    ParentElement as _, Pixels, RenderOnce, SharedString, StatefulInteractiveElement as _,
    Styled as _, TextRun, Window, div, font,
};
use std::rc::Rc;
use std::sync::Arc;

/// The face of a chip's label: the interface's sans at weight 500, with
/// tabular digits.
pub fn label_font() -> Font {
    Font {
        weight: FontWeight::MEDIUM,
        features: tabular(),
        ..font(fonts::SANS)
    }
}

fn tabular() -> FontFeatures {
    FontFeatures(Arc::new(vec![("tnum".into(), 1)]))
}

/// The width `text` takes on one line in a chip's label.
pub fn measure(text: &str, window: &mut Window) -> Pixels {
    let text = SharedString::from(text.to_string());
    let run = TextRun {
        len: text.len(),
        font: label_font(),
        color: Hsla::default(),
        background_color: None,
        underline: None,
        strikethrough: None,
    };
    window
        .text_system()
        .shape_line(text, chip::LABEL.0, &[run], None)
        .width
}

/// A chip's width from its label's measured width (`None` without a
/// label): its sides, its mark's box, and the label with its gap and end,
/// rounded up to a whole pixel; never narrower than it is tall.
pub fn width(label: Option<Pixels>) -> Pixels {
    let mut width = chip::PADDING_X * 2. + chip::LEAD;
    if let Some(label) = label {
        width += chip::GAP + label + chip::END;
    }
    width.max(chip::HEIGHT).ceil()
}

type ClickHandler = Rc<dyn Fn(&ClickEvent, &mut Window, &mut App)>;

/// A chip of the composer's row. See the module documentation.
#[derive(IntoElement)]
pub struct Chip {
    id: SharedString,
    name: SharedString,
    lead: Option<AnyElement>,
    label: Option<SharedString>,
    ink: Option<Hsla>,
    value: Option<SharedString>,
    description: Option<SharedString>,
    tooltip: Option<SharedString>,
    expanded: bool,
    busy: bool,
    disabled: Option<SharedString>,
    command: Option<SharedString>,
    on_click: Option<ClickHandler>,
    on_hover: Option<OnHover>,
    preview: Option<Interaction>,
    preview_focus: bool,
}

impl Chip {
    /// `id` is the automation id, `name` the accessible name.
    pub fn new(id: impl Into<SharedString>, name: impl Into<SharedString>) -> Self {
        Self {
            id: id.into(),
            name: name.into(),
            lead: None,
            label: None,
            ink: None,
            value: None,
            description: None,
            tooltip: None,
            expanded: false,
            busy: false,
            disabled: None,
            command: None,
            on_click: None,
            on_hover: None,
            preview: None,
            preview_focus: false,
        }
    }

    /// Its leading mark, centred in the mark's box.
    pub fn lead(mut self, lead: impl IntoElement) -> Self {
        self.lead = Some(lead.into_any_element());
        self
    }

    /// Its label, such as "3m"; none draws the mark alone.
    pub fn label(mut self, label: Option<impl Into<SharedString>>) -> Self {
        self.label = label.map(Into::into);
        self
    }

    /// The label's colour: the text colour unless given.
    pub fn ink(mut self, ink: Hsla) -> Self {
        self.ink = Some(ink);
        self
    }

    /// Its node's value, such as a state's key.
    pub fn value(mut self, value: impl Into<SharedString>) -> Self {
        self.value = Some(value.into());
        self
    }

    /// Its node's description.
    pub fn description(mut self, description: Option<impl Into<SharedString>>) -> Self {
        self.description = description.map(Into::into);
        self
    }

    /// What its tooltip says: its accessible name unless given.
    pub fn tooltip(mut self, tooltip: impl Into<SharedString>) -> Self {
        self.tooltip = Some(tooltip.into());
        self
    }

    /// Its menu is open: the chip stays lit.
    pub fn expanded(mut self, expanded: bool) -> Self {
        self.expanded = expanded;
        self
    }

    /// Reports work in progress, such as an agent's turn.
    pub fn busy(mut self, busy: bool) -> Self {
        self.busy = busy;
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

    /// Hears the pointer enter (`true`) and leave the chip, such as to hand
    /// an open popover over from a neighbouring chip (CHP-16).
    pub fn on_hover(mut self, handler: Option<OnHover>) -> Self {
        self.on_hover = handler;
        self
    }

    /// The click handler a chip built on this body was given, if any.
    pub(crate) fn handler(mut self, handler: Option<ClickHandler>) -> Self {
        self.on_click = handler;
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

impl RenderOnce for Chip {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let colors = cx.theme().colors;
        let id = ElementId::Name(self.id.clone());
        let state = tracker(&id, window, cx);
        let interaction = self.preview.unwrap_or(*state.read(cx));
        let enabled = self.disabled.is_none() && self.on_click.is_some();

        let fill = if self.expanded {
            Fill::fixed(colors.state.selected)
        } else {
            Fill::ghost(cx)
        };
        let alpha = fill.sample(&id, interaction, enabled, window, cx);
        let focus_handle = focus::handle(&id, window, cx);
        let ring_visible = self.preview_focus || focus::is_visible(&focus_handle, window);
        let ring = focus::ring(&id, ring_visible, chip::RADIUS, window, cx);

        let measured = self.label.as_ref().map(|label| measure(label, window));
        let width = width(measured);

        let mut node = Node::new(self.id.clone(), Role::Button, self.name.clone())
            .hovered(enabled && interaction.hovered)
            .pressed(enabled && interaction.is_pressed())
            .focused(self.preview_focus || focus_handle.is_focused(window))
            .focus_visible(ring_visible)
            .focusable(&focus_handle)
            .expanded(self.expanded)
            .disabled(!enabled)
            .busy(self.busy);
        if let Some(value) = &self.value {
            node = node.value(value.clone());
        }
        node.description = self.disabled.clone().or(self.description.clone());
        node.command = self.command;

        let tooltip = self.tooltip.unwrap_or_else(|| self.name.clone());
        let tooltip = match &self.disabled {
            Some(reason) => format!("{tooltip}. {reason}"),
            None => tooltip.to_string(),
        };
        let ink = self.ink.unwrap_or(colors.text);
        let (size, line) = chip::LABEL;
        // A mark alone stands in the middle of its square.
        let alone = self.label.is_none();
        let label = self.label.map(|label| {
            div()
                .flex_none()
                .font_family(fonts::SANS)
                .text_size(size)
                .line_height(line)
                .font_weight(FontWeight::MEDIUM)
                .font_features(tabular())
                .whitespace_nowrap()
                .text_color(ink)
                .child(label)
        });
        let lead = div()
            .flex_none()
            .size(chip::LEAD)
            .flex()
            .items_center()
            .justify_center()
            .children(self.lead);

        Control::new(id)
            .relative()
            .flex()
            .flex_none()
            .items_center()
            .w(width)
            .h(chip::HEIGHT)
            .when(alone, |control| control.justify_center())
            // The control centres its content by default: a chip with a
            // label starts at its side, its end is what its width leaves.
            .when(!alone, |control| {
                control.justify_start().pl(chip::PADDING_X)
            })
            .gap(chip::GAP)
            .rounded(chip::RADIUS)
            .bg(colors.wash(alpha))
            .disabled(!enabled)
            .track_focus(&focus_handle)
            .tooltip(crate::tooltip::tooltip(tooltip))
            .when(self.disabled.is_some(), |control| {
                control.opacity(DISABLED_OPACITY)
            })
            .when(enabled, |control| {
                control
                    .cursor_pointer()
                    .track_interaction_and(&state, self.on_hover.clone())
            })
            .when_some(self.on_click.filter(|_| enabled), |control, handler| {
                control.on_click(move |event, window, cx| handler(event, window, cx))
            })
            .child(lead)
            .children(label)
            .child(ring)
            .automation(node)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use gpui_kit::px;

    #[test]
    fn a_chip_is_as_wide_as_its_measured_label_and_its_frame() {
        // 4 + 18 + 6 + label + 6 + 4.
        assert_eq!(width(Some(px(24.))), px(62.));
        // Rounded up to a whole pixel.
        assert_eq!(width(Some(px(24.2))), px(63.));
        // A wider label, a wider chip, by as much.
        assert_eq!(width(Some(px(40.))) - width(Some(px(24.))), px(16.));
    }

    #[test]
    fn a_chip_without_a_label_is_at_least_as_wide_as_it_is_tall() {
        assert_eq!(width(None), chip::HEIGHT);
        assert!(width(Some(px(0.))) >= chip::HEIGHT);
    }
}
