//! Icons, the uses they are drawn for, and the button that carries one.
//!
//! # Pipeline
//!
//! Icons come from the bundled Lucide set: a 24 unit grid, round caps and
//! joins, and a 2 unit stroke written into every file. Left as it is, that
//! stroke grows and shrinks with the glyph: 1.0 px at 12, 1.5 px at 18.
//! Each use is a [`Glyph`] instead: a size from [`tokens::glyph`] and a line
//! from [`tokens::stroke`] in pixels, and the glyph is drawn from a document
//! rewritten for that line (see [`document`]), so a line stays the same
//! width at every size. The few glyphs we draw ourselves ([`redrawn`]) take
//! the place of the bundled file of the same name, through the same rewrite.
//!
//! The toolkit rasterises a document into an alpha mask at twice the
//! element's size in device pixels, draws it at that size, and tints it with
//! the colour given. Nothing is resampled from another scale: at 150 percent
//! a 1 px line is a 1.5 device pixel line.
//!
//! [`Symbol`] names what a glyph means, so a meaning keeps one drawing
//! everywhere, and [`Face`] is what a glyph slot shows: a bundled glyph or a
//! mark of our own, such as the filled stop square.
//!
//! # Icon button
//!
//! A square or round control of a [`ControlSize`] (24, 28, 32 or 38),
//! showing one face at its [`Glyph`] (by default [`Glyph::CONTROL`]). Its
//! label is the tooltip and the accessible name, never drawn.
//!
//! - Ghost: a square with no plate at rest, the hover and press washes, the
//!   selected wash; the glyph moves from the secondary to the primary text
//!   colour while lit. Disabled: the whole control at the disabled opacity.
//! - Round: the ghost as a circle, the composer's toolbar button (CMP-08: 28
//!   by 28, radius 14, transparent at rest); one that is on rests on the
//!   selected wash.
//! - Floating: a circle on the floating surface, over scrolling content, such
//!   as the jump to the latest message (PRM-23): the overlay fill, a hairline
//!   edge and the floating shadow ([`Elevation::Floating`]), the ghost's
//!   washes laid over the fill and its glyph colours.
//! - Solid: the primary disc and its ink, moving toward the ink under the
//!   pointer and when pressed. Disabled: a quiet plate with a tertiary
//!   glyph, so an unavailable Send reads as quiet, not as a faded bright disc.
//! - Busy, in every variant: the button rests and takes no click, and a
//!   loader crossfades in over its glyph after the loader's delay (see
//!   [`crate::button`]).
//! - All: a focus ring for keyboard focus only; selected, disabled, busy,
//!   hovered and pressed in the automation tree, with the command it runs.
//! - A note, when the owner gives one: a second line of the tooltip under
//!   the label, such as why the button is unavailable or what its right
//!   click offers, and the node's description.
//! - A right click asks the owner for the button's menu when it gives one
//!   (`on_secondary_click`, such as the send button's delivery choices,
//!   CMP-18); a resting button asks nothing.

pub(crate) mod document;
pub mod redrawn;
mod registry;

pub use document::{GRID, document, line_units};
pub use registry::{Face, Symbol};

use crate::automation::{Automation as _, Node, Role};
use crate::button;
use crate::focus;
use crate::glyphs::stop_mark;
use crate::interaction::{Fill, Interaction, TrackInteraction as _, tracker};
use crate::motion;
use crate::theme::{ActiveTheme as _, Elevate as _, Elevation, mix, over};
use crate::tokens::{self, ControlSize, glyph, radius, stroke};
use gpui_kit::base::Button as Control;
use gpui_kit::base::motion::transition;
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{
    AnyElement, App, ClickEvent, ElementId, Hsla, InteractiveElement as _, IntoElement,
    MouseButton, ParentElement as _, Pixels, RenderOnce, SharedString,
    StatefulInteractiveElement as _, Styled as _, Svg, Window, svg,
};
use std::rc::Rc;

pub use gpui_kit::assets::IconName;

/// The size of an icon inside a control.
pub const ICON_SIZE: Pixels = Glyph::CONTROL.size;

/// One use of a glyph: the size it is drawn at and the width of its line,
/// both in logical pixels. The line does not follow the size.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Glyph {
    pub size: Pixels,
    pub line: Pixels,
}

impl Glyph {
    /// Buttons, docks and pane controls, and the send arrow.
    pub const CONTROL: Self = Self::new(glyph::LG, stroke::GLYPH);
    /// The composer's tools, such as attach and terminal: lighter than the
    /// controls around them, as the reference draws them.
    pub const COMPOSER: Self = Self::new(glyph::LG, stroke::COMPOSER_GLYPH);
    /// A chip's glyph. A chip glyph drawn smaller keeps this line.
    pub const CHIP: Self = Self::new(glyph::MD, stroke::CHIP_GLYPH);
    /// Small actions in a header.
    pub const HEADER: Self = Self::new(glyph::SM, stroke::GLYPH);
    /// A transcript row's glyph and its disclosure.
    pub const ROW: Self = Self::new(glyph::MD, stroke::GLYPH);
    /// Disclosure chevrons in menus and select triggers.
    pub const MENU: Self = Self::new(glyph::XS, stroke::GLYPH);
    /// The check inside a selection disc.
    pub const DISC_CHECK: Self = Self::new(glyph::XS, stroke::CHECK);
    /// A bare confirmation check, such as a single choice.
    pub const CHECK: Self = Self::new(glyph::LG, stroke::CHECK);
    /// A toast's or a task's status glyph.
    pub const STATUS: Self = Self::new(glyph::XL, stroke::GLYPH);
    /// The window's own minimize, maximize, restore and close buttons, at
    /// the 14 px the toolkit's title bar draws them. Their bundled shapes
    /// are filled, so the line only matters to a stroked glyph.
    pub const WINDOW: Self = Self::new(glyph::MD, stroke::GLYPH);

    pub const fn new(size: Pixels, line: Pixels) -> Self {
        Self { size, line }
    }

    /// The same line at another size.
    pub const fn at(self, size: Pixels) -> Self {
        Self { size, ..self }
    }

    /// `name` drawn for this use, in `color`.
    pub fn icon(self, name: IconName, color: Hsla) -> Svg {
        let element = svg().size(self.size).flex_none().text_color(color);
        match document(name, self) {
            Some(document) => element.data(&document),
            // A file that cannot be rewritten is still shown, at its own stroke.
            None => element.path(name.path()),
        }
    }

    /// A face drawn for this use, in `color`.
    pub fn face(self, face: impl Into<Face>, color: Hsla) -> AnyElement {
        match face.into() {
            Face::Icon(name) => self.icon(name, color).into_any_element(),
            Face::Stop => stop_mark(color).into_any_element(),
        }
    }
}

/// `name` at `size` with the interface line; [`Glyph::icon`] names other uses.
pub fn icon(name: IconName, size: Pixels, color: Hsla) -> Svg {
    Glyph::CONTROL.at(size).icon(name, color)
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum IconButtonVariant {
    /// A quiet square that shows its plate under the pointer.
    #[default]
    Ghost,
    /// A round, solid button for the one action of a surface, such as sending.
    Solid,
    /// The ghost as a circle, such as the composer's tools.
    Round,
    /// A circle on the floating surface, over scrolling content.
    Floating,
}

impl IconButtonVariant {
    pub const ALL: [Self; 4] = [Self::Ghost, Self::Round, Self::Floating, Self::Solid];
}

type ClickHandler = Rc<dyn Fn(&ClickEvent, &mut Window, &mut App)>;
type MenuHandler = Rc<dyn Fn(&mut Window, &mut App)>;

#[derive(IntoElement)]
pub struct IconButton {
    id: SharedString,
    face: Face,
    glyph: Glyph,
    label: SharedString,
    note: Option<SharedString>,
    on_secondary_click: Option<MenuHandler>,
    variant: IconButtonVariant,
    size: ControlSize,
    selected: bool,
    disabled: bool,
    busy: bool,
    command: Option<SharedString>,
    shortcut: Option<SharedString>,
    preview: Option<Interaction>,
    on_click: Option<ClickHandler>,
}

impl IconButton {
    /// `id` is the automation id, a dotted path derived from data. `face` is
    /// an [`IconName`], a [`Symbol`] or a [`Face`]. `label` names the action:
    /// it is the tooltip and the accessible name, not drawn.
    pub fn new(
        id: impl Into<SharedString>,
        face: impl Into<Face>,
        label: impl Into<SharedString>,
    ) -> Self {
        Self {
            id: id.into(),
            face: face.into(),
            glyph: Glyph::CONTROL,
            label: label.into(),
            note: None,
            on_secondary_click: None,
            variant: IconButtonVariant::default(),
            size: ControlSize::default(),
            selected: false,
            disabled: false,
            busy: false,
            command: None,
            shortcut: None,
            preview: None,
            on_click: None,
        }
    }

    /// Marks the action as running: the button takes no click and shows a
    /// loader in place of its glyph once the loader's delay has passed.
    pub fn busy(mut self, busy: bool) -> Self {
        self.busy = busy;
        self
    }

    pub fn variant(mut self, variant: IconButtonVariant) -> Self {
        self.variant = variant;
        self
    }

    pub fn size(mut self, size: ControlSize) -> Self {
        self.size = size;
        self
    }

    /// The use the face is drawn for, such as [`Glyph::COMPOSER`] for a tool.
    pub fn glyph(mut self, glyph: Glyph) -> Self {
        self.glyph = glyph;
        self
    }

    /// Marks the button as the active choice, such as an open panel's toggle.
    pub fn selected(mut self, selected: bool) -> Self {
        self.selected = selected;
        self
    }

    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    /// The id of the command the button runs, from the application's command table.
    pub fn command(mut self, command: impl Into<SharedString>) -> Self {
        self.command = Some(command.into());
        self
    }

    /// The chord that runs the same command, shown after the label in the
    /// tooltip, such as `New chat  Ctrl+N`. The accessible name stays the label.
    pub fn shortcut(mut self, shortcut: Option<SharedString>) -> Self {
        self.shortcut = shortcut;
        self
    }

    pub fn on_click(
        mut self,
        handler: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_click = Some(Rc::new(handler));
        self
    }

    pub fn preview(mut self, interaction: Interaction) -> Self {
        self.preview = Some(interaction);
        self
    }

    /// A second line of the tooltip, such as why the button is unavailable
    /// or what its right click offers; also the node's description.
    pub fn note(mut self, note: impl Into<SharedString>) -> Self {
        self.note = Some(note.into());
        self
    }

    /// Asked on a right click, for the button's menu. A disabled or busy
    /// button asks nothing.
    pub fn on_secondary_click(mut self, handler: impl Fn(&mut Window, &mut App) + 'static) -> Self {
        self.on_secondary_click = Some(Rc::new(handler));
        self
    }

    /// The tooltip text: the label, then the shortcut after two spaces, and
    /// the note on a line of its own.
    pub fn tooltip_text(&self) -> SharedString {
        let first = match &self.shortcut {
            Some(shortcut) => format!("{}  {shortcut}", self.label),
            None => self.label.to_string(),
        };
        match &self.note {
            Some(note) => format!("{first}\n{note}").into(),
            None => first.into(),
        }
    }
}

impl RenderOnce for IconButton {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let colors = cx.theme().colors;
        let id = ElementId::Name(self.id.clone());
        let state = tracker(&id, window, cx);
        let interaction = self.preview.unwrap_or(*state.read(cx));
        let enabled = !self.disabled;
        // A busy button rests: it answers no pointer until its work ends.
        let live = enabled && !self.busy;
        let side = self.size.height();
        let floating = self.variant == IconButtonVariant::Floating;

        let (background, foreground, corner) = match self.variant {
            IconButtonVariant::Ghost | IconButtonVariant::Round | IconButtonVariant::Floating => {
                let fill = if self.selected {
                    Fill::fixed(colors.state.selected)
                } else {
                    Fill::ghost(cx)
                };
                let alpha = fill.sample(&id, interaction, live, window, cx);
                let lit = self.selected || (live && interaction.hovered);
                let emphasis = transition(
                    (id.clone(), "icon"),
                    if lit { 1. } else { 0. },
                    if lit {
                        motion::hover_in()
                    } else {
                        motion::hover_out()
                    },
                    window,
                    cx,
                );
                let wash = colors.wash(alpha);
                let (background, corner) = match self.variant {
                    // The wash laid over the floating fill, which is opaque.
                    IconButtonVariant::Floating => (over(wash, colors.overlay), radius::PILL),
                    IconButtonVariant::Round => (wash, radius::PILL),
                    _ => (wash, radius::CONTROL),
                };
                (
                    background,
                    mix(colors.text_secondary, colors.text, emphasis),
                    corner,
                )
            }
            IconButtonVariant::Solid if enabled => {
                let amount = Fill::solid(cx).sample(&id, interaction, live, window, cx);
                (
                    mix(colors.primary, colors.primary_ink, amount),
                    colors.primary_ink,
                    radius::PILL,
                )
            }
            // Quiet colours rather than a faded disc (ICO-05, ICO-23).
            IconButtonVariant::Solid => (
                colors.wash(colors.state.plate),
                colors.text_tertiary,
                radius::PILL,
            ),
        };
        let focus_handle = focus::handle(&id, window, cx);
        let ring_visible = focus::is_visible(&focus_handle, window);
        let ring = focus::ring(&id, ring_visible, corner, window, cx);
        let tooltip = self.tooltip_text();
        let busy = self.busy.then(|| {
            let loader_id: SharedString = format!("{}.loader", self.id).into();
            let shown = button::busy_reveal(&loader_id, window, cx);
            (loader_id, shown)
        });
        let mut node = Node::new(self.id, Role::IconButton, self.label.clone())
            .hovered(live && interaction.hovered)
            .pressed(live && interaction.is_pressed())
            .focus(&focus_handle, window)
            .selected(self.selected)
            .disabled(self.disabled)
            .busy(self.busy);
        if let Some(note) = &self.note {
            node = node.description(note.clone());
        }
        node.command = self.command;
        let faded = !enabled && self.variant != IconButtonVariant::Solid;
        let face = self.glyph.face(self.face, foreground);

        Control::new(id)
            .relative()
            .size(side)
            .flex_none()
            .rounded(corner)
            .when(floating, |control| {
                control.elevated(Elevation::Floating, &colors)
            })
            .bg(background)
            .accessibility_label(self.label)
            .tooltip(crate::tooltip::tooltip(tooltip))
            .selected(self.selected)
            .disabled(self.disabled)
            .track_focus(&focus_handle)
            .when(live, |control| {
                control.cursor_pointer().track_interaction(&state)
            })
            .when(faded, |control| control.opacity(tokens::DISABLED_OPACITY))
            .when_some(self.on_click.filter(|_| live), |control, handler| {
                control.on_click(move |event, window, cx| handler(event, window, cx))
            })
            .when_some(self.on_secondary_click.filter(|_| live), |control, open| {
                control.on_mouse_down(MouseButton::Right, move |_, window, cx| {
                    cx.stop_propagation();
                    open(window, cx);
                })
            })
            .child(button::glyph_slot(face, self.glyph.size, busy, foreground))
            .child(ring)
            .automation(node)
    }
}
