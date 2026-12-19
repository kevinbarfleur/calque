//! Files in the transcript: images as a gallery of tiles, anything else as
//! cards (CMP-40, TRC-33, TRP-27, SHR-14; F-105).
//!
//! # Anatomy
//!
//! An [`AttachmentGroup`] stands [`metrics::ATTACHMENT_GROUP_PADDING_Y`]
//! above and below, at the start of the column, or at its end for the
//! person's own files (beside their message).
//!
//! - A gallery: its [`ImageTile`]s on rows that wrap, 7 apart. A tile is
//!   260 by 180 when it is the group's only image, 150 by 110 each when
//!   there are several ([`TileSize`]); radius 9 and a 1 px hairline edge.
//!   The image fills the tile, cropped ("cover"). The tile's box is set
//!   before the image is read, so nothing moves when it decodes; until then
//!   it shows the placeholder fill.
//! - Cards: [`FileCard`]s in a column, 7 apart. A card is a row at least 220
//!   and at most 360 wide, padded 10 by 13, its parts 10 apart, radius 9, on
//!   the plate with a hairline edge: an icon tile of 30 (radius 7) with a
//!   15 px glyph (a page, or a folder), then the file's name at 13/20
//!   semibold over its kind at 12/18 in the tertiary colour, each on one
//!   line ending in an ellipsis.
//!
//! # States
//!
//! - Tile: loading (the placeholder fill, busy), shown, unavailable (the
//!   placeholder fill with a broken image glyph, described "Preview
//!   unavailable"); under the pointer its image shows at 0.92 opacity and
//!   pressed at 0.85, at once, as the reference's thumbnail does (PRM-70);
//!   keyboard focus rings it. A click opens the image viewer.
//! - Card: the plate's hover and pressed washes, the focus ring; a click
//!   opens the file.
//!
//! # Automation
//!
//! The group is a list `<id>` named by its label. A tile is a button
//! named "View image N full screen" (N its place in the chat's images),
//! valued by the file's name, busy while it loads, described "Preview
//! unavailable" when it cannot be shown. A card is a button named by the
//! file's name, valued by its path, described by its kind. Both carry
//! their command.

use crate::automation::{Automation as _, Node, Role};
use crate::focus;
use crate::icon::{Glyph, IconName};
use crate::image_viewer::{UNAVAILABLE, picture_of};
use crate::interaction::{Fill, TrackInteraction as _, tracker};
use crate::metrics::{
    ATTACHMENT_CARD_GAP, ATTACHMENT_CARD_GLYPH, ATTACHMENT_CARD_ICON, ATTACHMENT_CARD_ICON_RADIUS,
    ATTACHMENT_CARD_KIND, ATTACHMENT_CARD_MAX_WIDTH, ATTACHMENT_CARD_MIN_WIDTH,
    ATTACHMENT_CARD_NAME, ATTACHMENT_CARD_PADDING, ATTACHMENT_CARD_RADIUS, ATTACHMENT_GROUP_GAP,
    ATTACHMENT_GROUP_PADDING_Y, ATTACHMENT_TILE_EDGE, ATTACHMENT_TILE_HOVER_OPACITY,
    ATTACHMENT_TILE_MANY, ATTACHMENT_TILE_ONE, ATTACHMENT_TILE_PRESSED_OPACITY,
    ATTACHMENT_TILE_RADIUS,
};
use crate::theme::ActiveTheme as _;
use crate::tokens::stroke;
use gpui_kit::base::Button as Control;
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{
    AnyElement, App, ClickEvent, ElementId, FontWeight, IntoElement, ObjectFit, ParentElement as _,
    Pixels, RenderOnce, SharedString, StatefulInteractiveElement as _, Styled as _,
    StyledImage as _, Window, div, img,
};
use std::path::PathBuf;
use std::rc::Rc;

type ClickHandler = Rc<dyn Fn(&ClickEvent, &mut Window, &mut App)>;

/// The name of a tile: its place among the chat's images, from 1.
pub fn tile_label(place: usize) -> String {
    format!("View image {place} full screen")
}

/// How large a gallery's tiles are.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TileSize {
    /// The group's only image: 260 by 180.
    One,
    /// One of several: 150 by 110.
    Many,
}

impl TileSize {
    /// For a gallery of `count` images.
    pub fn for_count(count: usize) -> Self {
        if count > 1 { Self::Many } else { Self::One }
    }

    pub fn size(self) -> (Pixels, Pixels) {
        match self {
            Self::One => ATTACHMENT_TILE_ONE,
            Self::Many => ATTACHMENT_TILE_MANY,
        }
    }
}

/// One image of a gallery.
#[derive(IntoElement)]
pub struct ImageTile {
    id: SharedString,
    place: usize,
    name: SharedString,
    path: PathBuf,
    size: TileSize,
    command: Option<SharedString>,
    on_open: Option<ClickHandler>,
}

impl ImageTile {
    /// `place` is the image's place among the chat's images, from 1;
    /// `name` its file's name; `path` where it is read from.
    pub fn new(
        id: impl Into<SharedString>,
        place: usize,
        name: impl Into<SharedString>,
        path: impl Into<PathBuf>,
    ) -> Self {
        Self {
            id: id.into(),
            place,
            name: name.into(),
            path: path.into(),
            size: TileSize::One,
            command: None,
            on_open: None,
        }
    }

    pub fn size(mut self, size: TileSize) -> Self {
        self.size = size;
        self
    }

    pub fn command(mut self, command: impl Into<SharedString>) -> Self {
        self.command = Some(command.into());
        self
    }

    /// A click: open the image viewer here.
    pub fn on_open(
        mut self,
        handler: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_open = Some(Rc::new(handler));
        self
    }
}

impl RenderOnce for ImageTile {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let colors = cx.theme().colors;
        let id = ElementId::Name(self.id.clone());
        let state = tracker(&id, window, cx);
        let interaction = *state.read(cx);
        let (width, height) = self.size.size();
        let picture = picture_of(&self.path, window, cx);
        // PRM-70: the thumbnail's states change at once.
        let opacity = if interaction.is_pressed() {
            ATTACHMENT_TILE_PRESSED_OPACITY
        } else if interaction.hovered {
            ATTACHMENT_TILE_HOVER_OPACITY
        } else {
            1.
        };
        let inner = ATTACHMENT_TILE_RADIUS - ATTACHMENT_TILE_EDGE;
        let content: Option<AnyElement> = match &picture {
            None => None,
            Some(Ok(image)) => Some(
                img(image.clone())
                    .size_full()
                    .rounded(inner)
                    .object_fit(ObjectFit::Cover)
                    .opacity(opacity)
                    .into_any_element(),
            ),
            Some(Err(())) => Some(
                div()
                    .size_full()
                    .flex()
                    .items_center()
                    .justify_center()
                    .child(
                        Glyph::ROW
                            .at(ATTACHMENT_CARD_GLYPH)
                            .icon(IconName::ImageOff, colors.text_tertiary),
                    )
                    .into_any_element(),
            ),
        };
        let focus_handle = focus::handle(&id, window, cx);
        let ring = focus::ring(
            &id,
            focus::is_visible(&focus_handle, window),
            ATTACHMENT_TILE_RADIUS,
            window,
            cx,
        );
        let mut node = Node::new(self.id.clone(), Role::Button, tile_label(self.place))
            .value(self.name.clone())
            .busy(picture.is_none())
            .hovered(interaction.hovered)
            .pressed(interaction.is_pressed())
            .focus(&focus_handle, window);
        if matches!(picture, Some(Err(()))) {
            node = node.description(UNAVAILABLE);
        }
        node.command = self.command;
        let on_open = self.on_open;
        Control::new(id)
            .relative()
            .flex_none()
            .w(width)
            .h(height)
            .rounded(ATTACHMENT_TILE_RADIUS)
            .border(ATTACHMENT_TILE_EDGE)
            .border_color(colors.hairline())
            .bg(colors.placeholder())
            .track_focus(&focus_handle)
            .cursor_pointer()
            .track_interaction(&state)
            .when_some(on_open, |control, handler| {
                control.on_click(move |event, window, cx| handler(event, window, cx))
            })
            .children(content)
            .child(ring)
            .automation(node)
    }
}

/// A file that is not an image.
#[derive(IntoElement)]
pub struct FileCard {
    id: SharedString,
    name: SharedString,
    kind: SharedString,
    path: SharedString,
    folder: bool,
    command: Option<SharedString>,
    on_open: Option<ClickHandler>,
}

impl FileCard {
    /// `name` is drawn and names the card; `kind` says what it is, such as
    /// "PDF"; `path` is its value and tooltip.
    pub fn new(
        id: impl Into<SharedString>,
        name: impl Into<SharedString>,
        kind: impl Into<SharedString>,
        path: impl Into<SharedString>,
    ) -> Self {
        Self {
            id: id.into(),
            name: name.into(),
            kind: kind.into(),
            path: path.into(),
            folder: false,
            command: None,
            on_open: None,
        }
    }

    /// A folder: its glyph is a folder's.
    pub fn folder(mut self, folder: bool) -> Self {
        self.folder = folder;
        self
    }

    pub fn command(mut self, command: impl Into<SharedString>) -> Self {
        self.command = Some(command.into());
        self
    }

    /// A click: open the file.
    pub fn on_open(
        mut self,
        handler: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_open = Some(Rc::new(handler));
        self
    }
}

impl RenderOnce for FileCard {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let colors = cx.theme().colors;
        let id = ElementId::Name(self.id.clone());
        let state = tracker(&id, window, cx);
        let interaction = *state.read(cx);
        let alpha = Fill::plate(cx).sample(&id, interaction, true, window, cx);
        let focus_handle = focus::handle(&id, window, cx);
        let ring = focus::ring(
            &id,
            focus::is_visible(&focus_handle, window),
            ATTACHMENT_CARD_RADIUS,
            window,
            cx,
        );
        let glyph = if self.folder {
            IconName::Folder
        } else {
            IconName::FileText
        };
        let line = |content: SharedString, (size, height): (Pixels, Pixels)| {
            div()
                .min_w_0()
                .truncate()
                .text_size(size)
                .line_height(height)
                .child(content)
        };
        let mut node = Node::new(self.id.clone(), Role::Button, self.name.clone())
            .value(self.path.clone())
            .description(self.kind.clone())
            .hovered(interaction.hovered)
            .pressed(interaction.is_pressed())
            .focus(&focus_handle, window);
        node.command = self.command;
        let on_open = self.on_open;
        Control::new(id)
            .relative()
            .flex()
            .items_center()
            .min_w(ATTACHMENT_CARD_MIN_WIDTH)
            .max_w(ATTACHMENT_CARD_MAX_WIDTH)
            .gap(ATTACHMENT_CARD_GAP)
            .py(ATTACHMENT_CARD_PADDING.0)
            .px(ATTACHMENT_CARD_PADDING.1)
            .rounded(ATTACHMENT_CARD_RADIUS)
            .border(stroke::HAIRLINE)
            .border_color(colors.hairline())
            .bg(colors.wash(alpha))
            .track_focus(&focus_handle)
            .cursor_pointer()
            .track_interaction(&state)
            .tooltip(crate::tooltip::tooltip(self.path.clone()))
            .when_some(on_open, |control, handler| {
                control.on_click(move |event, window, cx| handler(event, window, cx))
            })
            .child(
                div()
                    .flex_none()
                    .size(ATTACHMENT_CARD_ICON)
                    .rounded(ATTACHMENT_CARD_ICON_RADIUS)
                    .bg(colors.placeholder())
                    .flex()
                    .items_center()
                    .justify_center()
                    .child(
                        Glyph::ROW
                            .at(ATTACHMENT_CARD_GLYPH)
                            .icon(glyph, colors.text_secondary),
                    ),
            )
            .child(
                div()
                    .flex()
                    .flex_col()
                    .min_w_0()
                    .flex_1()
                    .child(
                        line(self.name, ATTACHMENT_CARD_NAME)
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(colors.text),
                    )
                    .child(line(self.kind, ATTACHMENT_CARD_KIND).text_color(colors.text_tertiary)),
            )
            .child(ring)
            .automation(node)
    }
}

/// What a group holds.
enum Items {
    Gallery(Vec<ImageTile>),
    Cards(Vec<FileCard>),
}

/// One group of files: a gallery or cards. See the module documentation.
#[derive(IntoElement)]
pub struct AttachmentGroup {
    id: SharedString,
    label: SharedString,
    end: bool,
    items: Items,
}

impl AttachmentGroup {
    pub fn gallery(
        id: impl Into<SharedString>,
        label: impl Into<SharedString>,
        tiles: Vec<ImageTile>,
    ) -> Self {
        Self {
            id: id.into(),
            label: label.into(),
            end: false,
            items: Items::Gallery(tiles),
        }
    }

    pub fn cards(
        id: impl Into<SharedString>,
        label: impl Into<SharedString>,
        cards: Vec<FileCard>,
    ) -> Self {
        Self {
            id: id.into(),
            label: label.into(),
            end: false,
            items: Items::Cards(cards),
        }
    }

    /// At the end of the column: the person's own files.
    pub fn end(mut self, end: bool) -> Self {
        self.end = end;
        self
    }
}

impl RenderOnce for AttachmentGroup {
    fn render(self, _: &mut Window, _: &mut App) -> impl IntoElement {
        let end = self.end;
        let items = match self.items {
            Items::Gallery(tiles) => div()
                .flex()
                .flex_wrap()
                .gap(ATTACHMENT_GROUP_GAP)
                .when(end, |row| row.justify_end())
                .children(tiles),
            Items::Cards(cards) => div()
                .flex()
                .flex_col()
                .gap(ATTACHMENT_GROUP_GAP)
                .when(end, |column| column.items_end())
                .when(!end, |column| column.items_start())
                .children(cards),
        };
        div()
            .flex()
            .flex_col()
            .max_w_full()
            .py(ATTACHMENT_GROUP_PADDING_Y)
            .when(end, |group| group.items_end())
            .child(items)
            .automation(Node::new(self.id, Role::List, self.label))
    }
}
