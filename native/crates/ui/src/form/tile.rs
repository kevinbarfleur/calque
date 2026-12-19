//! The small tile that carries a glyph before a row or a page title
//! (SET-25, 11-gaps 2).

use crate::icon::{Face, Glyph};
use crate::theme::ActiveTheme as _;
use crate::tokens::form;
use gpui_kit::{
    App, IntoElement, ParentElement as _, Pixels, RenderOnce, Styled as _, Window, div,
};

/// Where a tile is drawn, which sets its side and its glyph.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum TileSize {
    /// Before a row's title: 22 px with a 13 px glyph (SET-25).
    #[default]
    Row,
    /// Before a page title: 26 px with a 14 px glyph (11-gaps 2).
    Header,
}

impl TileSize {
    /// The tile's side and its glyph's.
    pub fn measures(self) -> (Pixels, Pixels) {
        match self {
            Self::Row => (form::TILE, form::TILE_GLYPH),
            Self::Header => (form::HEADER_TILE, form::HEADER_TILE_GLYPH),
        }
    }
}

/// A square tile with rounded corners carrying one glyph: the plate of ink
/// under the glyph in the primary ink. The reference fills it with a hue;
/// ours stays monochrome, as the palette keeps hue for state, and it is built
/// from its glyph, so it is never drawn empty (SET-25). Display only: the
/// row or title it leads names it.
#[derive(IntoElement)]
pub struct IconTile {
    face: Face,
    size: TileSize,
}

impl IconTile {
    /// `face` is an [`IconName`](crate::IconName), a
    /// [`Symbol`](crate::Symbol) or a [`Face`].
    pub fn new(face: impl Into<Face>) -> Self {
        Self {
            face: face.into(),
            size: TileSize::Row,
        }
    }

    pub fn size(mut self, size: TileSize) -> Self {
        self.size = size;
        self
    }
}

impl RenderOnce for IconTile {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let colors = cx.theme().colors;
        let (side, glyph) = self.size.measures();
        div()
            .flex_none()
            .size(side)
            .flex()
            .items_center()
            .justify_center()
            .rounded(form::TILE_RADIUS)
            .bg(colors.wash(colors.state.plate))
            .child(Glyph::CONTROL.at(glyph).face(self.face, colors.text))
    }
}
