//! Pills: a labelled control in a capsule, such as a composer chip, and a
//! pill that only shows a value (CMP-08).
//!
//! # Anatomy
//!
//! A capsule [`pill::HEIGHT`] high, padded [`pill::PADDING_X`] on each side,
//! its parts [`pill::GAP`] apart: an optional leading glyph drawn as the
//! composer's tools are ([`Glyph::COMPOSER`]: 16 px, a 1 px line; CMP-08:
//! "stroke 1.5" on the 24 unit grid), the label at [`pill::LABEL`] on a line
//! as tall as the pill, weight 400, tabular digits, on one line that ends in
//! an ellipsis when the pill is narrowed, then an optional trailing mark: a
//! chevron ([`Glyph::MENU`]) on a pill that opens a menu, or a
//! [`CountBadge`].
//!
//! # States of a pill
//!
//! - Rest: no plate; the glyph and the label in the secondary text colour
//!   (CMP-08: `color10`).
//! - Hover and pressed: the ghost washes, timed as every control's; the
//!   glyph and the label move to the text colour while lit, as a ghost icon
//!   button's glyph does.
//! - Selected, or expanded while its menu is open: it rests on the selected
//!   wash, lit, as the reference's toolbar control that is on rests on its
//!   pressed fill (CMP-08).
//! - Focus: a ring around the capsule, for keyboard focus only.
//! - Disabled: the whole pill at the disabled opacity; it takes no input.
//!
//! # Compact pill
//!
//! A pill whose row has no room for its label ([`Pill::compact`], such as
//! the composer's model chip in a narrow pane, CHP-35): its glyph and its
//! trailing mark only. The label stays its accessible name and becomes its
//! tooltip.
//!
//! # Title pill
//!
//! A pane's title that opens a menu ([`Pill::title`]; PAN-23, adapted to a
//! header that keeps a second line under its title). The label is set as
//! the pane's title (`metrics::PANE_TITLE_TEXT`, weight 500) and rests in
//! the text colour, or in the secondary colour when quiet (the pane that
//! does not have the focus), lighting to the text colour like any pill. The
//! plate hugs the title's line: two hairlines above and below it
//! ([`title_height`]), 8 px at the sides, radius 6 (PAN-23: radius 6), and
//! the chevron is the header's 13 px glyph (PAN-23: `ChevronDown` 13 px).
//! It rests without a plate, as every pill does, so the header reads as a
//! title until the pointer reaches it. Its label can carry an automation
//! node of its own ([`Pill::label_node`]), such as the pane's title, and a
//! right press can open another menu ([`Pill::on_secondary_press`]).
//!
//! # Value pill
//!
//! The pill's geometry with no plate in any state and no input, for a pill
//! that only shows a value, such as how long a turn has run (CMP-08:
//! `toolbarStaticPill`). Its glyph and text are in the secondary colour.
//!
//! # Automation
//!
//! - A pill: role button, named by its label, the count as its value when it
//!   shows one, with hovered, pressed, focused, focus-visible, selected,
//!   expanded and disabled, and the command it runs.
//! - A value pill: role status, named by its label, the shown value as its
//!   value.

use crate::automation::{Automation as _, Node, Role};
use crate::focus;
use crate::glyphs::{CountBadge, count_text};
use crate::icon::{Face, Glyph, IconName};
use crate::interaction::{Fill, Interaction, TrackInteraction as _, tracker};
use crate::metrics::PANE_TITLE_TEXT;
use crate::motion;
use crate::theme::{ActiveTheme as _, Colors, mix};
use crate::tokens::{self, pill, radius, space};
use gpui_kit::base::Button as Control;
use gpui_kit::base::motion::transition;
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{
    AnyElement, App, ClickEvent, Div, ElementId, FontFeatures, FontWeight, Hsla,
    InteractiveElement as _, IntoElement, MouseButton, MouseDownEvent, ParentElement as _, Pixels,
    RenderOnce, SharedString, StatefulInteractiveElement as _, Styled as _, Window, div,
};
use std::rc::Rc;
use std::sync::Arc;

/// What a pill shows after its label.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Trailing {
    #[default]
    None,
    /// A chevron: the pill opens a menu.
    Chevron,
    /// A count badge, hidden at zero.
    Count(usize),
}

/// The label of a pill or a value pill: one line as tall as the pill, with
/// tabular digits so a changing number keeps its width.
fn label(text: SharedString, color: Hsla) -> Div {
    div()
        .min_w_0()
        .text_size(pill::LABEL)
        .line_height(pill::HEIGHT)
        .font_weight(FontWeight::NORMAL)
        .font_features(FontFeatures(Arc::new(vec![("tnum".into(), 1)])))
        .text_color(color)
        .truncate()
        .child(text)
}

/// The colour of a pill's glyph and label, `lit` from 0 at rest to 1 while
/// hovered, selected or open.
pub fn ink(lit: f32, colors: &Colors) -> Hsla {
    mix(colors.text_secondary, colors.text, lit)
}

/// A title pill's height: the title's line with a hairline above and below.
pub fn title_height() -> Pixels {
    PANE_TITLE_TEXT.1 + space::HAIR * 2.
}

/// A title pill's sides.
const TITLE_PADDING_X: Pixels = space::MD;

/// The glyph of a title pill's chevron.
const TITLE_CHEVRON: Glyph = Glyph::HEADER;

/// How far a title pill's label starts from its edge.
pub fn title_inset() -> Pixels {
    TITLE_PADDING_X
}

/// What a title pill takes besides its label: its sides, the gap and the
/// chevron. A header that fits its title adds it to the title's width.
pub fn title_chrome() -> Pixels {
    TITLE_PADDING_X * 2. + pill::GAP + TITLE_CHEVRON.size
}

/// The label of a title pill: one line set as the pane's title.
fn title_label(text: SharedString, color: Hsla) -> Div {
    let (size, line) = PANE_TITLE_TEXT;
    div()
        .min_w_0()
        .text_size(size)
        .line_height(line)
        .font_weight(FontWeight::MEDIUM)
        .text_color(color)
        .truncate()
        .child(text)
}

type ClickHandler = Rc<dyn Fn(&ClickEvent, &mut Window, &mut App)>;
type PressHandler = Rc<dyn Fn(&MouseDownEvent, &mut Window, &mut App)>;

/// A labelled pill. See the module documentation.
#[derive(IntoElement)]
pub struct Pill {
    id: SharedString,
    label: SharedString,
    icon: Option<Face>,
    trailing: Trailing,
    selected: bool,
    expanded: bool,
    disabled: bool,
    command: Option<SharedString>,
    tooltip: Option<SharedString>,
    preview: Option<Interaction>,
    preview_focus: bool,
    on_click: Option<ClickHandler>,
    /// `Some` for a title pill, with whether it is quiet.
    title: Option<bool>,
    label_node: Option<Node>,
    on_secondary_press: Option<PressHandler>,
    compact: bool,
}

impl Pill {
    /// `id` is the automation id, a dotted path derived from data. `label` is
    /// drawn and names the pill.
    pub fn new(id: impl Into<SharedString>, label: impl Into<SharedString>) -> Self {
        Self {
            id: id.into(),
            label: label.into(),
            icon: None,
            trailing: Trailing::None,
            selected: false,
            expanded: false,
            disabled: false,
            command: None,
            tooltip: None,
            preview: None,
            preview_focus: false,
            on_click: None,
            title: None,
            label_node: None,
            on_secondary_press: None,
            compact: false,
        }
    }

    /// Draws the glyph and the trailing mark only (see the module): the
    /// label names the pill and shows as its tooltip.
    pub fn compact(mut self, compact: bool) -> Self {
        self.compact = compact;
        self
    }

    /// Draws the pill as a pane's title that opens a menu, with its chevron
    /// (see the module). A `quiet` title rests in the secondary colour.
    pub fn title(mut self, quiet: bool) -> Self {
        self.title = Some(quiet);
        self.trailing = Trailing::Chevron;
        self
    }

    /// An automation node for the label itself, such as the pane's title
    /// inside the pill that picks its chat.
    pub fn label_node(mut self, node: Node) -> Self {
        self.label_node = Some(node);
        self
    }

    /// What a right press on the pill does. The press and its release go no
    /// further, so nothing under the pill answers them too.
    pub fn on_secondary_press(
        mut self,
        handler: impl Fn(&MouseDownEvent, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_secondary_press = Some(Rc::new(handler));
        self
    }

    /// A glyph before the label.
    pub fn icon(mut self, face: impl Into<Face>) -> Self {
        self.icon = Some(face.into());
        self
    }

    /// A chevron after the label, for a pill that opens a menu.
    pub fn chevron(mut self) -> Self {
        self.trailing = Trailing::Chevron;
        self
    }

    /// A count after the label, hidden at zero.
    pub fn count(mut self, count: usize) -> Self {
        self.trailing = Trailing::Count(count);
        self
    }

    /// Marks the pill as the active choice, such as a filter that is on.
    pub fn selected(mut self, selected: bool) -> Self {
        self.selected = selected;
        self
    }

    /// Reports that the menu the pill opens is open. The pill stays lit.
    pub fn expanded(mut self, expanded: bool) -> Self {
        self.expanded = expanded;
        self
    }

    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    /// The id of the command the pill runs, from the application's command table.
    pub fn command(mut self, command: impl Into<SharedString>) -> Self {
        self.command = Some(command.into());
        self
    }

    /// Words shown under the pointer, such as the whole of a label the pill
    /// may cut short.
    pub fn tooltip(mut self, tooltip: impl Into<SharedString>) -> Self {
        self.tooltip = Some(tooltip.into());
        self
    }

    pub fn on_click(
        mut self,
        handler: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_click = Some(Rc::new(handler));
        self
    }

    /// Draws the pill in a fixed pointer state, for the component gallery.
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

impl RenderOnce for Pill {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let colors = cx.theme().colors;
        let id = ElementId::Name(self.id.clone());
        let state = tracker(&id, window, cx);
        let interaction = self.preview.unwrap_or(*state.read(cx));
        let enabled = !self.disabled;
        let on = self.selected || self.expanded;

        let fill = if on {
            Fill::fixed(colors.state.selected)
        } else {
            Fill::ghost(cx)
        };
        let alpha = fill.sample(&id, interaction, enabled, window, cx);
        let lit = on || (enabled && interaction.hovered);
        let emphasis = transition(
            (id.clone(), "ink"),
            if lit { 1. } else { 0. },
            if lit {
                motion::hover_in()
            } else {
                motion::hover_out()
            },
            window,
            cx,
        );
        let color = ink(emphasis, &colors);
        let (height, padding, corner) = match self.title {
            Some(_) => (title_height(), TITLE_PADDING_X, radius::CONTROL),
            None => (pill::HEIGHT, pill::PADDING_X, radius::PILL),
        };

        let focus_handle = focus::handle(&id, window, cx);
        let ring_visible = self.preview_focus || focus::is_visible(&focus_handle, window);
        let ring = focus::ring(&id, ring_visible, corner, window, cx);
        let mut node = Node::new(self.id, Role::Button, self.label.clone())
            .hovered(enabled && interaction.hovered)
            .pressed(enabled && interaction.is_pressed())
            .focused(self.preview_focus || focus_handle.is_focused(window))
            .focus_visible(ring_visible)
            .focusable(&focus_handle)
            .selected(self.selected)
            .expanded(self.expanded)
            .disabled(self.disabled);
        if let Trailing::Count(count) = self.trailing
            && let Some(text) = count_text(count)
        {
            node = node.value(text);
        }
        node.command = self.command;

        let trailing = match self.trailing {
            Trailing::None => None,
            Trailing::Chevron => Some(
                if self.title.is_some() {
                    TITLE_CHEVRON
                } else {
                    Glyph::MENU
                }
                .icon(IconName::ChevronDown, color)
                .into_any_element(),
            ),
            // Zero shows nothing, and takes no gap either.
            Trailing::Count(count) => {
                count_text(count).map(|_| CountBadge::new(count).into_any_element())
            }
        };

        // A compact pill shows its label under the pointer instead.
        let tooltip = self
            .tooltip
            .or_else(|| self.compact.then(|| self.label.clone()));
        // A title rests in the text colour, or the secondary one when quiet.
        let label: AnyElement = match self.title {
            Some(quiet) => {
                let rest = if quiet {
                    colors.text_secondary
                } else {
                    colors.text
                };
                let label = title_label(self.label.clone(), mix(rest, colors.text, emphasis));
                match self.label_node {
                    Some(node) => label.automation(node).into_any_element(),
                    None => label.into_any_element(),
                }
            }
            None if self.compact => div().into_any_element(),
            None => label(self.label.clone(), color).into_any_element(),
        };

        Control::new(id)
            .relative()
            .h(height)
            .min_w_0()
            .px(padding)
            .gap(pill::GAP)
            .rounded(corner)
            .bg(colors.wash(alpha))
            .accessibility_label(self.label)
            .disabled(self.disabled)
            .track_focus(&focus_handle)
            .when_some(tooltip, |control, tooltip| {
                control.tooltip(crate::tooltip::tooltip(tooltip))
            })
            .when(enabled, |control| {
                control.cursor_pointer().track_interaction(&state)
            })
            .when(!enabled, |control| {
                control.opacity(tokens::DISABLED_OPACITY)
            })
            .when_some(self.on_click.filter(|_| enabled), |control, handler| {
                control.on_click(move |event, window, cx| handler(event, window, cx))
            })
            .when_some(
                self.on_secondary_press.filter(|_| enabled),
                |control, handler| {
                    control
                        .on_mouse_down(MouseButton::Right, move |event, window, cx| {
                            cx.stop_propagation();
                            handler(event, window, cx);
                        })
                        .on_mouse_up(MouseButton::Right, |_, _, cx| cx.stop_propagation())
                },
            )
            .children(self.icon.map(|face| Glyph::COMPOSER.face(face, color)))
            .child(label)
            .children(trailing)
            .child(ring)
            .automation(node)
    }
}

/// A pill that only shows a value. See the module documentation.
#[derive(IntoElement)]
pub struct ValuePill {
    id: SharedString,
    label: SharedString,
    value: SharedString,
    icon: Option<Face>,
}

impl ValuePill {
    /// `id` is the automation id. `label` names what the value is, such as
    /// "Elapsed"; `value` is drawn, such as "1m 20s".
    pub fn new(
        id: impl Into<SharedString>,
        label: impl Into<SharedString>,
        value: impl Into<SharedString>,
    ) -> Self {
        Self {
            id: id.into(),
            label: label.into(),
            value: value.into(),
            icon: None,
        }
    }

    /// A glyph before the value.
    pub fn icon(mut self, face: impl Into<Face>) -> Self {
        self.icon = Some(face.into());
        self
    }
}

impl RenderOnce for ValuePill {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let color = cx.theme().colors.text_secondary;
        div()
            .flex()
            .items_center()
            .h(pill::HEIGHT)
            .min_w_0()
            .px(pill::PADDING_X)
            .gap(pill::GAP)
            .children(self.icon.map(|face| Glyph::COMPOSER.face(face, color)))
            .child(label(self.value.clone(), color))
            .automation(Node::new(self.id, Role::Status, self.label).value(self.value))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_pill_lights_from_the_secondary_to_the_text_colour() {
        // Equal within rounding: mixing passes through RGB.
        let near = |a: Hsla, b: Hsla| {
            let (a, b) = (gpui_kit::Rgba::from(a), gpui_kit::Rgba::from(b));
            [(a.r, b.r), (a.g, b.g), (a.b, b.b)]
                .iter()
                .all(|(a, b)| (a - b).abs() < 0.005)
        };
        for colors in [Colors::dark(), Colors::light()] {
            assert!(near(ink(0., &colors), colors.text_secondary));
            assert!(near(ink(1., &colors), colors.text));
        }
        assert_eq!(Trailing::default(), Trailing::None);
    }
}
