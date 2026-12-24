//! A push button with a label: four looks, an optional leading glyph and a
//! busy state.
//!
//! # Anatomy
//!
//! A row of the button's [`ControlSize`]: its height, the same padding on
//! both sides and the control radius. An optional leading glyph at the size's
//! glyph step ([`ControlSize::glyph`]), the size's gap ([`ControlSize::gap`]),
//! then the label at 13 px, weight 500. At the medium size this is the
//! reference's action button: a 13 px glyph 4 px before a 13 px label in a
//! 28 px button (DSH-34).
//!
//! # Variants
//!
//! - Primary: the one action a view is about. Monochrome: it inverts the
//!   surface, and moves toward its label colour under the pointer and when
//!   pressed.
//! - Secondary: an ordinary action, a plate whose wash deepens under the
//!   pointer and when pressed (DSH-34).
//! - Ghost: a quiet action that shows its plate only under the pointer.
//! - Destructive: an action that deletes or ends something. The danger hue
//!   as a solid fill under the primary label colour (PRM-35: a red fill with a
//!   light label; a destructive primary takes this look only). Under the
//!   pointer and when pressed it moves toward the text colour, so the label
//!   gains contrast in both schemes instead of losing it.
//!
//! # States
//!
//! - Hover and pressed: the variant's fill, timed (quick in, slower out, a
//!   press on the same frame), as every control's.
//! - Focus: a ring outside the button, for keyboard focus only.
//! - Checked or expanded, such as a toggle that is on or the trigger of an
//!   open menu: a ghost button rests on the selection wash and a secondary one
//!   on its pressed plate, as the reference's toolbar button that is on rests
//!   on its pressed fill (CMP-08). Primary and destructive keep their fill.
//! - Disabled: the whole button at the disabled opacity; it takes no input.
//! - Busy, while the action it started runs (SET-32): the button keeps its
//!   look at rest and its place in the focus order, but takes no click. After
//!   the loader's delay, so a quick action never flashes it, a [`Loader`]
//!   crossfades in over the leading glyph on the loader's own fade; a button
//!   without a glyph crossfades its label to a loader centred in its place, so
//!   the button keeps its width.
//!
//! # Automation
//!
//! Role button, named by its label, with hovered, pressed, focused,
//! focus-visible, checked, expanded, disabled and busy, and the command it
//! runs. Once shown, the loader is `<id>.loader`.

use crate::automation::{Automation as _, Node, Role};
use crate::focus;
use crate::icon::{Face, Glyph};
use crate::interaction::{Fill, Interaction, TrackInteraction as _, tracker};
use crate::loader::{self, Loader};
use crate::theme::{ActiveTheme as _, Colors, Status, mix};
use crate::tokens::{self, ControlSize, radius};
use gpui_kit::base::Button as Control;
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{
    AnyElement, App, ClickEvent, ElementId, FontWeight, Hsla, IntoElement, ParentElement as _,
    Pixels, RenderOnce, SharedString, Styled as _, Window, div,
};
use std::rc::Rc;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ButtonVariant {
    /// The one action a view is about. Monochrome: it inverts the surface.
    Primary,
    /// An ordinary action, a visible plate.
    #[default]
    Secondary,
    /// A quiet action that only shows its plate under the pointer.
    Ghost,
    /// An action that deletes or ends something: the danger hue, solid.
    Destructive,
}

impl ButtonVariant {
    pub const ALL: [Self; 4] = [
        Self::Primary,
        Self::Secondary,
        Self::Ghost,
        Self::Destructive,
    ];

    /// Whether the look is a solid fill under the primary label colour.
    pub fn is_solid(self) -> bool {
        matches!(self, Self::Primary | Self::Destructive)
    }
}

/// The fill and the label colour of a button of `variant` whose state reached
/// `fill` (see [`fill_of`]): an opacity of the ink for a plate, a share of
/// the way to the hover colour for a solid.
pub fn colors_of(variant: ButtonVariant, fill: f32, colors: &Colors) -> (Hsla, Hsla) {
    match variant {
        ButtonVariant::Primary => (
            mix(colors.primary, colors.primary_ink, fill),
            colors.primary_ink,
        ),
        ButtonVariant::Destructive => (
            mix(colors.hue(Status::Danger).solid, colors.text, fill),
            colors.primary_ink,
        ),
        ButtonVariant::Secondary | ButtonVariant::Ghost => (colors.wash(fill), colors.text),
    }
}

/// The fill a button of `variant` moves between, `on` or not.
pub fn fill_of(variant: ButtonVariant, on: bool, cx: &App) -> Fill {
    let state = cx.theme().colors.state;
    match variant {
        ButtonVariant::Primary | ButtonVariant::Destructive => Fill::solid(cx),
        ButtonVariant::Secondary if on => Fill::fixed(state.plate_pressed),
        ButtonVariant::Secondary => Fill::plate(cx),
        ButtonVariant::Ghost if on => Fill::fixed(state.selected),
        ButtonVariant::Ghost => Fill::ghost(cx),
    }
}

/// The opacity a busy control's loader is drawn with on this frame: 0 while
/// it waits out the loader's delay, then its fade. The loader drawn in the
/// control runs the same delay and fade from the same frame, so the glyph or
/// label it replaces can fade out as it fades in. Call it on every frame of a
/// busy control, and only then: the wait starts again with the next busy.
pub(crate) fn busy_reveal(loader_id: &SharedString, window: &mut Window, cx: &mut App) -> f32 {
    loader::reveal(&ElementId::Name(loader_id.clone()), window, cx).unwrap_or(0.)
}

/// The loader a busy control shows, `side` square, in `ink`.
pub(crate) fn busy_loader(id: SharedString, side: Pixels, ink: Hsla) -> Loader {
    Loader::new(id).label("Working").size(side).ink(ink)
}

/// A glyph slot of `side` that crossfades from `face` to a loader while
/// `busy`, at `shown`, the loader's opacity.
pub(crate) fn glyph_slot(
    face: AnyElement,
    side: Pixels,
    busy: Option<(SharedString, f32)>,
    ink: Hsla,
) -> impl IntoElement {
    let shown = busy.as_ref().map_or(0., |(_, shown)| *shown);
    div()
        .relative()
        .flex_none()
        .size(side)
        .flex()
        .items_center()
        .justify_center()
        .child(div().flex_none().opacity(1. - shown).child(face))
        .when_some(busy, |slot, (id, _)| {
            slot.child(div().absolute().inset_0().child(busy_loader(id, side, ink)))
        })
}

type ClickHandler = Rc<dyn Fn(&ClickEvent, &mut Window, &mut App)>;

#[derive(IntoElement)]
pub struct Button {
    id: SharedString,
    label: SharedString,
    variant: ButtonVariant,
    size: ControlSize,
    icon: Option<Face>,
    disabled: bool,
    busy: bool,
    checked: bool,
    expanded: bool,
    command: Option<SharedString>,
    preview: Option<Interaction>,
    preview_focus: bool,
    on_click: Option<ClickHandler>,
}

impl Button {
    /// `id` is the automation id, a dotted path derived from data. `label` is
    /// drawn and names the button.
    pub fn new(id: impl Into<SharedString>, label: impl Into<SharedString>) -> Self {
        Self {
            id: id.into(),
            label: label.into(),
            variant: ButtonVariant::default(),
            size: ControlSize::default(),
            icon: None,
            disabled: false,
            busy: false,
            checked: false,
            expanded: false,
            command: None,
            preview: None,
            preview_focus: false,
            on_click: None,
        }
    }

    pub fn variant(mut self, variant: ButtonVariant) -> Self {
        self.variant = variant;
        self
    }

    pub fn size(mut self, size: ControlSize) -> Self {
        self.size = size;
        self
    }

    /// A glyph before the label: an [`IconName`](crate::IconName), a
    /// [`Symbol`](crate::Symbol) or a [`Face`].
    pub fn icon(mut self, face: impl Into<Face>) -> Self {
        self.icon = Some(face.into());
        self
    }

    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    /// Marks the action as running: the button takes no click and shows a
    /// loader once the loader's delay has passed.
    pub fn busy(mut self, busy: bool) -> Self {
        self.busy = busy;
        self
    }

    /// Reports the button as a choice that is on, such as a toggle. A ghost
    /// or secondary button shows it.
    pub fn checked(mut self, checked: bool) -> Self {
        self.checked = checked;
        self
    }

    /// Reports that what the button opens, such as a menu, is open. A ghost
    /// or secondary button stays lit meanwhile.
    pub fn expanded(mut self, expanded: bool) -> Self {
        self.expanded = expanded;
        self
    }

    /// The id of the command the button runs, from the application's command table.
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

    /// Draws the button in a fixed pointer state, for the component gallery.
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

impl RenderOnce for Button {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let colors = cx.theme().colors;
        let id = ElementId::Name(self.id.clone());
        let state = tracker(&id, window, cx);
        let interaction = self.preview.unwrap_or(*state.read(cx));
        let enabled = !self.disabled;
        // A busy button rests: it answers no pointer until its work ends.
        let live = enabled && !self.busy;
        let on = self.checked || self.expanded;

        let amount = fill_of(self.variant, on, cx).sample(&id, interaction, live, window, cx);
        let (background, foreground) = colors_of(self.variant, amount, &colors);
        let (font_size, _) = tokens::text::BODY;
        let side = self.size.glyph();
        let busy = self.busy.then(|| {
            let loader_id: SharedString = format!("{}.loader", self.id).into();
            let shown = busy_reveal(&loader_id, window, cx);
            (loader_id, shown)
        });
        let shown = busy.as_ref().map_or(0., |(_, shown)| *shown);

        let focus_handle = focus::handle(&id, window, cx);
        let ring_visible = self.preview_focus || focus::is_visible(&focus_handle, window);
        let ring = focus::ring(&id, ring_visible, radius::CONTROL, window, cx);
        let mut node = Node::new(self.id, Role::Button, self.label.clone())
            .hovered(live && interaction.hovered)
            .pressed(live && interaction.is_pressed())
            .focused(self.preview_focus || focus_handle.is_focused(window))
            .focus_visible(ring_visible)
            .focusable(&focus_handle)
            .checked(self.checked)
            .expanded(self.expanded)
            .disabled(self.disabled)
            .busy(self.busy);
        node.command = self.command;

        let (leading, centred, label_opacity) = match self.icon {
            Some(face) => {
                let glyph = Glyph::CONTROL.at(side).face(face, foreground);
                (Some(glyph_slot(glyph, side, busy, foreground)), None, 1.)
            }
            // No glyph to stand in for: the label gives way to a centred
            // loader, so the button keeps its width.
            None => (
                None,
                busy.map(|(loader_id, _)| {
                    div()
                        .absolute()
                        .inset_0()
                        .flex()
                        .items_center()
                        .justify_center()
                        .child(busy_loader(loader_id, side, foreground))
                }),
                1. - shown,
            ),
        };

        Control::new(id)
            .relative()
            .h(self.size.height())
            .px(self.size.padding())
            .gap(self.size.gap())
            .flex_none()
            .rounded(radius::CONTROL)
            .bg(background)
            .text_color(foreground)
            .text_size(font_size)
            .font_weight(FontWeight::MEDIUM)
            .accessibility_label(self.label.clone())
            .disabled(self.disabled)
            .track_focus(&focus_handle)
            .when(live, |control| {
                control.cursor_pointer().track_interaction(&state)
            })
            .when(!enabled, |control| {
                control.opacity(tokens::DISABLED_OPACITY)
            })
            .when_some(self.on_click.filter(|_| live), |control, handler| {
                control.on_click(move |event, window, cx| handler(event, window, cx))
            })
            .children(leading)
            .child(div().opacity(label_opacity).child(self.label))
            .children(centred)
            .child(ring)
            .automation(node)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Equal within rounding: mixing passes through RGB.
    fn near(a: Hsla, b: Hsla) -> bool {
        let (a, b) = (gpui_kit::Rgba::from(a), gpui_kit::Rgba::from(b));
        [(a.r, b.r), (a.g, b.g), (a.b, b.b), (a.a, b.a)]
            .iter()
            .all(|(a, b)| (a - b).abs() < 0.005)
    }

    #[test]
    fn a_destructive_button_keeps_its_label_readable_in_every_state() {
        fn luminance(color: Hsla) -> f32 {
            let rgba = gpui_kit::Rgba::from(color);
            let channel = |value: f32| {
                if value <= 0.03928 {
                    value / 12.92
                } else {
                    ((value + 0.055) / 1.055).powf(2.4)
                }
            };
            0.2126 * channel(rgba.r) + 0.7152 * channel(rgba.g) + 0.0722 * channel(rgba.b)
        }
        let contrast = |a: Hsla, b: Hsla| {
            let (a, b) = (luminance(a), luminance(b));
            (a.max(b) + 0.05) / (a.min(b) + 0.05)
        };
        for colors in [Colors::dark(), Colors::light()] {
            let state = colors.state;
            let mut previous = 0.;
            for amount in [0., state.solid_hover, state.solid_pressed] {
                let (fill, label) = colors_of(ButtonVariant::Destructive, amount, &colors);
                let ratio = contrast(fill, label);
                assert!(ratio >= 4.5, "{amount}: {ratio}");
                // Hover and press move away from the label, never toward it.
                assert!(ratio >= previous, "{amount}: {ratio} after {previous}");
                previous = ratio;
            }
            let (rest, _) = colors_of(ButtonVariant::Destructive, 0., &colors);
            assert!(near(rest, colors.hue(Status::Danger).solid));
        }
    }

    #[test]
    fn each_variant_takes_its_colour_roles() {
        for colors in [Colors::dark(), Colors::light()] {
            let (plate, label) = colors_of(ButtonVariant::Ghost, colors.state.selected, &colors);
            assert_eq!(plate, colors.wash(colors.state.selected));
            assert_eq!(label, colors.text);
            let (primary, ink) = colors_of(ButtonVariant::Primary, 0., &colors);
            assert!(near(primary, colors.primary) && ink == colors.primary_ink);
            // A solid moves toward its label colour under the pointer.
            let (hovered, _) = colors_of(ButtonVariant::Primary, 1., &colors);
            assert!(near(hovered, colors.primary_ink));
        }
        assert!(ButtonVariant::Primary.is_solid() && ButtonVariant::Destructive.is_solid());
        assert!(!ButtonVariant::Ghost.is_solid() && !ButtonVariant::Secondary.is_solid());
    }
}
