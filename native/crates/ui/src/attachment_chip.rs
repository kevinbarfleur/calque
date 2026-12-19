//! Attachment chips: what is attached to the next message, above the
//! composer's text (CMP-27, F-081).
//!
//! # Anatomy
//!
//! [`AttachmentStrip`] holds the chips on rows that wrap, inset 16 at the
//! sides and 8 above, 4 apart ([`metrics::ATTACHMENT_STRIP_INSET`]). A chip
//! ([`AttachmentChip`]) is a plate padded 2 by 7, its parts 4 apart, rounded
//! 7 for an image and as a pill for a file:
//!
//! 1. an image's thumbnail, 34 by 26, radius 4, cropped to fill; a folder's
//!    glyph; for a file that is no longer there, a warning glyph instead;
//! 2. the marker that stands for it in the text, such as "[image 1]", 12/18
//!    at weight 800 in the secondary colour;
//! 3. the file's name, 12/18 at weight 700, at most 240 wide, ending in an
//!    ellipsis;
//! 4. the remove button: 18 px round, an 11 px cross, named "Remove
//!    attachment N" where N is the chip's place from 1.
//!
//! # States
//!
//! - The chip opens a preview of its file on a click (better than the
//!   reference, whose chips cannot be previewed): its plate takes the plate
//!   hover and pressed washes; keyboard focus rings it.
//! - The remove button shows the ghost washes; its cross lights to the text
//!   colour under the pointer.
//! - Missing: the file is no longer where it was (better than the
//!   reference, which has no such state). The thumbnail gives way to a
//!   warning glyph in the danger colour, the name fades, and the chip's
//!   description and tooltip say so. It still opens (to report the loss)
//!   and still removes.
//!
//! The reference's chips appear and leave at once, as these do.
//!
//! # Automation
//!
//! - The strip: list `<id>`, "Attachments".
//! - A chip: button `<id>`, named by its marker and name, valued by its
//!   path, described "Missing" when its file is gone, with hovered, pressed
//!   and focus; its command when it has one.
//! - Its remove button: icon button `<id>.remove`, "Remove attachment N".

use crate::automation::{Automation as _, Node, Role};
use crate::focus;
use crate::icon::{Glyph, IconName};
use crate::interaction::{Fill, TrackInteraction as _, tracker};
use crate::metrics::{
    ATTACHMENT_CHIP_GAP, ATTACHMENT_CHIP_PADDING_X, ATTACHMENT_CHIP_PADDING_Y,
    ATTACHMENT_IMAGE_RADIUS, ATTACHMENT_MISSING_OPACITY, ATTACHMENT_NAME_MAX, ATTACHMENT_REMOVE,
    ATTACHMENT_REMOVE_GLYPH, ATTACHMENT_STRIP_GAP, ATTACHMENT_STRIP_INSET, ATTACHMENT_STRIP_TOP,
    ATTACHMENT_TEXT, ATTACHMENT_THUMB, ATTACHMENT_THUMB_RADIUS,
};
use crate::motion;
use crate::theme::{ActiveTheme as _, mix};
use crate::tokens::{glyph, radius};
use gpui_kit::base::Button as Control;
use gpui_kit::base::motion::transition;
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{
    AnyElement, App, ClickEvent, Div, ElementId, FontWeight, Hsla, IntoElement, ObjectFit,
    ParentElement as _, RenderOnce, SharedString, StatefulInteractiveElement as _, Styled as _,
    StyledImage as _, Window, div, img,
};
use std::path::PathBuf;
use std::rc::Rc;

/// What a missing chip says, as its description and under its name.
pub const MISSING: &str = "Missing: this file is no longer there";

type ClickHandler = Rc<dyn Fn(&ClickEvent, &mut Window, &mut App)>;

/// What a chip stands for.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ChipKind {
    /// An image, shown as a thumbnail of the file at this path.
    Image(PathBuf),
    /// Any other file.
    File,
    /// A folder.
    Folder,
}

/// One attachment. See the module documentation.
#[derive(IntoElement)]
pub struct AttachmentChip {
    id: SharedString,
    marker: SharedString,
    name: SharedString,
    path: SharedString,
    position: usize,
    kind: ChipKind,
    missing: bool,
    command: Option<SharedString>,
    remove_command: Option<SharedString>,
    on_open: Option<ClickHandler>,
    on_remove: Option<ClickHandler>,
}

impl AttachmentChip {
    /// `id` is the automation id; `marker` stands for the file in the text,
    /// such as "[image 1]"; `name` is drawn; `path` is the whole path, its
    /// value and tooltip; `position` is its place among the chips, from 1.
    pub fn new(
        id: impl Into<SharedString>,
        marker: impl Into<SharedString>,
        name: impl Into<SharedString>,
        path: impl Into<SharedString>,
        position: usize,
    ) -> Self {
        Self {
            id: id.into(),
            marker: marker.into(),
            name: name.into(),
            path: path.into(),
            position,
            kind: ChipKind::File,
            missing: false,
            command: None,
            remove_command: None,
            on_open: None,
            on_remove: None,
        }
    }

    pub fn kind(mut self, kind: ChipKind) -> Self {
        self.kind = kind;
        self
    }

    /// The file is no longer where it was.
    pub fn missing(mut self, missing: bool) -> Self {
        self.missing = missing;
        self
    }

    /// The commands the chip and its remove button run, from the
    /// application's command table.
    pub fn commands(
        mut self,
        open: impl Into<SharedString>,
        remove: impl Into<SharedString>,
    ) -> Self {
        self.command = Some(open.into());
        self.remove_command = Some(remove.into());
        self
    }

    /// A click on the chip: open its file.
    pub fn on_open(
        mut self,
        handler: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_open = Some(Rc::new(handler));
        self
    }

    /// A click on its remove button.
    pub fn on_remove(
        mut self,
        handler: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_remove = Some(Rc::new(handler));
        self
    }

    /// The accessible name of its remove button.
    pub fn remove_label(position: usize) -> String {
        format!("Remove attachment {position}")
    }
}

/// A line of the chip's text: 12/18 at `weight`.
fn text(content: SharedString, weight: FontWeight, color: Hsla) -> Div {
    let (size, line) = ATTACHMENT_TEXT;
    div()
        .flex_none()
        .text_size(size)
        .line_height(line)
        .font_weight(weight)
        .text_color(color)
        .child(content)
}

impl RenderOnce for AttachmentChip {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let colors = cx.theme().colors;
        let id = ElementId::Name(self.id.clone());
        let state = tracker(&id, window, cx);
        let interaction = *state.read(cx);
        let alpha = Fill::plate(cx).sample(&id, interaction, true, window, cx);

        let remove_name: SharedString = format!("{}.remove", self.id).into();
        let remove_id = ElementId::Name(remove_name.clone());
        let remove_state = tracker(&remove_id, window, cx);
        let remove_interaction = *remove_state.read(cx);
        let remove_alpha = Fill::ghost(cx).sample(&remove_id, remove_interaction, true, window, cx);
        let lit = transition(
            (remove_id.clone(), "ink"),
            if remove_interaction.hovered { 1. } else { 0. },
            if remove_interaction.hovered {
                motion::hover_in()
            } else {
                motion::hover_out()
            },
            window,
            cx,
        );
        let cross = mix(colors.text_tertiary, colors.text, lit);

        let corner = match self.kind {
            ChipKind::Image(_) => ATTACHMENT_IMAGE_RADIUS,
            ChipKind::File | ChipKind::Folder => radius::PILL,
        };
        let lead: Option<AnyElement> = match (&self.kind, self.missing) {
            (_, true) => Some(
                Glyph::ROW
                    .at(glyph::MD)
                    .icon(IconName::TriangleAlert, colors.danger)
                    .into_any_element(),
            ),
            (ChipKind::Image(path), false) => {
                let (width, height) = ATTACHMENT_THUMB;
                Some(
                    img(path.clone())
                        .flex_none()
                        .w(width)
                        .h(height)
                        .rounded(ATTACHMENT_THUMB_RADIUS)
                        .bg(colors.placeholder())
                        .object_fit(ObjectFit::Cover)
                        .into_any_element(),
                )
            }
            (ChipKind::Folder, false) => Some(
                Glyph::ROW
                    .at(glyph::MD)
                    .icon(IconName::Folder, colors.text_secondary)
                    .into_any_element(),
            ),
            (ChipKind::File, false) => None,
        };
        let name = text(self.name.clone(), FontWeight::BOLD, colors.text)
            .min_w_0()
            .max_w(ATTACHMENT_NAME_MAX)
            .truncate()
            .when(self.missing, |name| {
                name.opacity(ATTACHMENT_MISSING_OPACITY)
            });
        let label = format!("{} {}", self.marker, self.name);
        let tooltip: SharedString = if self.missing {
            format!("{}\n{MISSING}", self.path).into()
        } else {
            self.path.clone()
        };

        let focus_handle = focus::handle(&id, window, cx);
        let ring_visible = focus::is_visible(&focus_handle, window);
        let ring = focus::ring(&id, ring_visible, corner, window, cx);
        let mut node = Node::new(self.id.clone(), Role::Button, label)
            .value(self.path.clone())
            .hovered(interaction.hovered)
            .pressed(interaction.is_pressed())
            .focus(&focus_handle, window);
        if self.missing {
            node = node.description(MISSING);
        }
        node.command = self.command;

        let remove_focus = focus::handle(&remove_id, window, cx);
        let remove_ring = focus::ring(
            &remove_id,
            focus::is_visible(&remove_focus, window),
            radius::PILL,
            window,
            cx,
        );
        let remove_label = Self::remove_label(self.position);
        let mut remove_node = Node::new(remove_name, Role::IconButton, remove_label.clone())
            .hovered(remove_interaction.hovered)
            .pressed(remove_interaction.is_pressed())
            .focus(&remove_focus, window);
        remove_node.command = self.remove_command;
        let on_remove = self.on_remove;
        let remove = Control::new(remove_id)
            .relative()
            .flex_none()
            .size(ATTACHMENT_REMOVE)
            .rounded(radius::PILL)
            .bg(colors.wash(remove_alpha))
            .track_focus(&remove_focus)
            .cursor_pointer()
            .track_interaction(&remove_state)
            .tooltip(crate::tooltip::tooltip(remove_label))
            .when_some(on_remove, |control, handler| {
                control.on_click(move |event, window, cx| {
                    // The chip under the button does not open as well.
                    cx.stop_propagation();
                    handler(event, window, cx);
                })
            })
            .child(
                Glyph::MENU
                    .at(ATTACHMENT_REMOVE_GLYPH)
                    .icon(IconName::X, cross),
            )
            .child(remove_ring)
            .automation(remove_node);

        let on_open = self.on_open;
        Control::new(id)
            .relative()
            .flex()
            .items_center()
            .max_w_full()
            .min_w_0()
            .gap(ATTACHMENT_CHIP_GAP)
            .py(ATTACHMENT_CHIP_PADDING_Y)
            .px(ATTACHMENT_CHIP_PADDING_X)
            .rounded(corner)
            .bg(colors.wash(alpha))
            .track_focus(&focus_handle)
            .cursor_pointer()
            .track_interaction(&state)
            .tooltip(crate::tooltip::tooltip(tooltip))
            .when_some(on_open, |control, handler| {
                control.on_click(move |event, window, cx| handler(event, window, cx))
            })
            .children(lead)
            .child(text(
                self.marker,
                FontWeight::EXTRA_BOLD,
                colors.text_secondary,
            ))
            .child(name)
            .child(remove)
            .child(ring)
            .automation(node)
    }
}

/// The chips above the composer's text. See the module documentation.
#[derive(IntoElement)]
pub struct AttachmentStrip {
    id: SharedString,
    chips: Vec<AnyElement>,
}

impl AttachmentStrip {
    pub fn new(id: impl Into<SharedString>) -> Self {
        Self {
            id: id.into(),
            chips: Vec::new(),
        }
    }

    pub fn chip(mut self, chip: AttachmentChip) -> Self {
        self.chips.push(chip.into_any_element());
        self
    }
}

impl RenderOnce for AttachmentStrip {
    fn render(self, _: &mut Window, _: &mut App) -> impl IntoElement {
        div()
            .flex()
            .flex_wrap()
            .items_center()
            .gap(ATTACHMENT_STRIP_GAP)
            .px(ATTACHMENT_STRIP_INSET)
            .pt(ATTACHMENT_STRIP_TOP)
            .children(self.chips)
            .automation(Node::new(self.id, Role::List, "Attachments"))
    }
}
