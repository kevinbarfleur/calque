//! The rail of files a group of tool calls read or edited (F-103: TRP-24,
//! TRP-25, TRP-26). What a tile says is the caller's (the desktop's model of
//! touched files); how it looks is here.
//!
//! # Anatomy
//!
//! - [`FileRail`]: a row of tiles [`metrics::FILE_RAIL_GAP`] apart, padded
//!   3 above and 6 below, that scrolls sideways with no bar. An edge with
//!   tiles beyond it fades them into the ground over
//!   [`metrics::FILE_RAIL_FADE`] (TRP-24). Only a sideways scroll moves it:
//!   the wheel's vertical turns go on to the transcript around it.
//! - [`FileTile`] (TRP-25): 84 by 92, radius 10, on the ground with a
//!   hairline edge and the small lift. Its body shows changed lines ("+ " in
//!   the added hue, a minus sign and a space in the removed hue), first
//!   lines in the tertiary ink, both in the monospace face at 6.5/8.5 and
//!   fading out toward the footer; or six placeholder bars while it loads;
//!   or a 16 px glyph (an image, code or a page). Its footer, over a
//!   hairline rule, has the file's name at 10.5/13 semibold, then its type
//!   and its counts ("+N" in the added hue, a minus sign and N in the
//!   removed hue) at 9.5/12.
//! - [`MoreTile`] (TRP-26): the same tile, its body naming hidden files at
//!   8.5/11, its footer "N more" over "File" or "Files".
//!
//! # States
//!
//! | State | Tile |
//! | --- | --- |
//! | Rest | the ground |
//! | Hover | the plate's hover wash over it (the reference has none) |
//! | Pressed | the plate's pressed wash, at once |
//! | Focus visible | the focus ring, for keyboard focus only; a tile the keyboard reaches scrolls into view |
//! | Loading | the placeholder bars, busy |
//! | Placeholder | the glyph, described by its reason ("Large diff") |
//!
//! Selected and disabled do not apply: a tile always opens its file. A rail
//! with no tile is not drawn (empty).
//!
//! # Automation
//!
//! The rail is a list `<id>`, named by its caller's label and valued by the
//! number of files. A tile is a button named "Edited <path>" or "Read
//! <path>", valued by its counts ("+2 -1", the minus as a hyphen, or "no
//! changes"), described by its type and, for a placeholder, its reason,
//! busy while it loads, with its command. "N more" is a button named "Show N
//! more files".

use crate::automation::{Automation as _, Node, Role};
use crate::composer_card::Fades;
use crate::focus;
use crate::fonts;
use crate::icon::{Glyph, IconName};
use crate::interaction::{Fill, TrackInteraction as _, child_id, tracker};
use crate::metrics::{
    FILE_RAIL_FADE, FILE_RAIL_GAP, FILE_RAIL_PADDING, FILE_TILE, FILE_TILE_BAR, FILE_TILE_BAR_GAP,
    FILE_TILE_BAR_RADIUS, FILE_TILE_BARS, FILE_TILE_BODY_FADE, FILE_TILE_BODY_GAP,
    FILE_TILE_BODY_PADDING, FILE_TILE_BODY_TEXT, FILE_TILE_COUNTS_GAP, FILE_TILE_FOOTER_GAP,
    FILE_TILE_FOOTER_PADDING, FILE_TILE_GLYPH, FILE_TILE_META, FILE_TILE_META_GAP,
    FILE_TILE_MORE_TEXT, FILE_TILE_NAME, FILE_TILE_RADIUS,
};
use crate::theme::ActiveTheme as _;
use crate::tokens::stroke;
use gpui_kit::base::Button as Control;
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{
    AnyElement, App, ClickEvent, Div, ElementId, FontWeight, Hsla, InteractiveElement as _,
    IntoElement, ParentElement as _, RenderOnce, ScrollHandle, SharedString,
    StatefulInteractiveElement as _, Styled as _, Window, div, linear_color_stop, linear_gradient,
    relative,
};
use std::rc::Rc;

type ClickHandler = Rc<dyn Fn(&ClickEvent, &mut Window, &mut App)>;

/// The minus sign of a removed line and a count of removals.
const MINUS: char = '\u{2212}';

/// The placeholder's glyph (TRP-25).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TileGlyph {
    Image,
    Code,
    Page,
}

impl TileGlyph {
    fn icon(self) -> IconName {
        match self {
            Self::Image => IconName::Image,
            Self::Code => IconName::Code,
            Self::Page => IconName::FileText,
        }
    }
}

/// What a tile's body shows.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum TileBody {
    /// Changed lines: true for an added one.
    Changes(Vec<(bool, SharedString)>),
    /// The first lines of the file.
    Source(Vec<SharedString>),
    /// Its call still runs: "Loading preview".
    Loading,
    /// A glyph, and why there are no lines.
    Placeholder(TileGlyph, SharedString),
}

/// The ground a tile stands on and its edge, footer and hover wash.
fn tile_frame(id: ElementId, alpha: f32, cx: &App) -> Control {
    let colors = cx.theme().colors;
    Control::new(id)
        .relative()
        .flex_none()
        .w(FILE_TILE.0)
        .h(FILE_TILE.1)
        .flex()
        .flex_col()
        .items_start()
        .justify_start()
        .overflow_hidden()
        .rounded(FILE_TILE_RADIUS)
        .border(stroke::HAIRLINE)
        .border_color(colors.hairline())
        .bg(colors.surface)
        .shadow(colors.lift())
        .child(
            // The washes lie over the whole tile, its lines included.
            div()
                .absolute()
                .top_0()
                .left_0()
                .size_full()
                .bg(colors.wash(alpha)),
        )
}

/// Where a tile stands in its rail: the rail's scroll and its place.
type InRail = Option<(ScrollHandle, usize)>;

/// A tile the keyboard reaches comes into view: on the frame it takes the
/// focus, its rail scrolls the least that shows it whole.
fn keep_in_view(id: &ElementId, focused: bool, rail: &InRail, window: &mut Window, cx: &mut App) {
    let was = window.use_keyed_state(child_id(id, "in-view"), cx, |_, _| false);
    let before = *was.read(cx);
    if focused != before {
        was.update(cx, |was, _| *was = focused);
        if focused && let Some((scroll, index)) = rail {
            scroll.scroll_to_item(*index);
        }
    }
}

/// The body over the footer: its lines fade out toward the footer.
fn body(content: Div, fill: Hsla) -> Div {
    let mut clear = fill;
    clear.a = 0.;
    div()
        .relative()
        .w_full()
        .flex_1()
        .min_h_0()
        .overflow_hidden()
        .pt(FILE_TILE_BODY_PADDING.0)
        .px(FILE_TILE_BODY_PADDING.1)
        .pb(FILE_TILE_BODY_PADDING.2)
        .child(content)
        .child(
            div()
                .absolute()
                .left_0()
                .bottom_0()
                .w_full()
                .h(relative(1. - FILE_TILE_BODY_FADE))
                .bg(linear_gradient(
                    180.,
                    linear_color_stop(clear, 0.),
                    linear_color_stop(fill, 1.),
                )),
        )
}

/// A line of the body: one line, never wrapped.
fn body_line(text: impl Into<SharedString>, size: (gpui_kit::Pixels, gpui_kit::Pixels)) -> Div {
    div()
        .w_full()
        .flex_none()
        .overflow_hidden()
        .whitespace_nowrap()
        .text_size(size.0)
        .line_height(size.1)
        .child(text.into())
}

/// The footer: the name, then the meta row.
fn footer(name: SharedString, meta: AnyElement, cx: &App) -> Div {
    let colors = cx.theme().colors;
    div()
        .w_full()
        .flex_none()
        .flex()
        .flex_col()
        .gap(FILE_TILE_FOOTER_GAP)
        .pt(FILE_TILE_FOOTER_PADDING.0)
        .px(FILE_TILE_FOOTER_PADDING.1)
        .pb(FILE_TILE_FOOTER_PADDING.2)
        .border_t(stroke::HAIRLINE)
        .border_color(colors.hairline())
        .child(
            div()
                .w_full()
                .truncate()
                .text_size(FILE_TILE_NAME.0)
                .line_height(FILE_TILE_NAME.1)
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(colors.text)
                .child(name),
        )
        .child(meta)
}

/// One touched file. See the module documentation.
#[derive(IntoElement)]
pub struct FileTile {
    id: SharedString,
    label: SharedString,
    name: SharedString,
    kind: SharedString,
    added: usize,
    removed: usize,
    body: TileBody,
    command: Option<SharedString>,
    on_open: Option<ClickHandler>,
    rail: InRail,
}

impl FileTile {
    /// `label` names it ("Edited src/lib.rs"); `name` is drawn in its
    /// footer over its `kind` ("Rust").
    pub fn new(
        id: impl Into<SharedString>,
        label: impl Into<SharedString>,
        name: impl Into<SharedString>,
        kind: impl Into<SharedString>,
        body: TileBody,
    ) -> Self {
        Self {
            id: id.into(),
            label: label.into(),
            name: name.into(),
            kind: kind.into(),
            added: 0,
            removed: 0,
            body,
            command: None,
            on_open: None,
            rail: None,
        }
    }

    /// Its counts of added and removed lines.
    pub fn counts(mut self, added: usize, removed: usize) -> Self {
        self.added = added;
        self.removed = removed;
        self
    }

    pub fn command(mut self, command: impl Into<SharedString>) -> Self {
        self.command = Some(command.into());
        self
    }

    /// A click, Enter or Space: open the file's changes.
    pub fn on_open(
        mut self,
        handler: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_open = Some(Rc::new(handler));
        self
    }

    /// Its counts as read aloud: "+2 -1", or "no changes".
    pub fn counts_value(added: usize, removed: usize) -> String {
        let mut parts = Vec::new();
        if added > 0 {
            parts.push(format!("+{added}"));
        }
        if removed > 0 {
            parts.push(format!("-{removed}"));
        }
        if parts.is_empty() {
            "no changes".to_string()
        } else {
            parts.join(" ")
        }
    }
}

impl RenderOnce for FileTile {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let colors = cx.theme().colors;
        let stage = cx.theme().colors.stage;
        let id = ElementId::Name(self.id.clone());
        let state = tracker(&id, window, cx);
        let interaction = *state.read(cx);
        let alpha = Fill::ghost(cx).sample(&id, interaction, true, window, cx);
        let focus_handle = focus::handle(&id, window, cx);
        keep_in_view(&id, focus_handle.is_focused(window), &self.rail, window, cx);
        let ring = focus::ring(
            &id,
            focus::is_visible(&focus_handle, window),
            FILE_TILE_RADIUS,
            window,
            cx,
        );
        let lines = |column: Div| {
            column
                .flex()
                .flex_col()
                .gap(FILE_TILE_BODY_GAP)
                .font_family(fonts::MONO)
        };
        let (content, busy, reason) = match &self.body {
            TileBody::Changes(changed) => (
                lines(div()).children(changed.iter().map(|(added, text)| {
                    let (sign, ink) = if *added {
                        ('+', stage.added)
                    } else {
                        (MINUS, stage.removed)
                    };
                    body_line(format!("{sign} {text}"), FILE_TILE_BODY_TEXT).text_color(ink)
                })),
                false,
                None,
            ),
            TileBody::Source(first) => (
                lines(div()).children(first.iter().map(|text| {
                    body_line(text.clone(), FILE_TILE_BODY_TEXT).text_color(colors.text_tertiary)
                })),
                false,
                None,
            ),
            TileBody::Loading => (
                div()
                    .w_full()
                    .flex()
                    .flex_col()
                    .gap(FILE_TILE_BAR_GAP)
                    .pt(FILE_TILE_BODY_GAP)
                    .children(FILE_TILE_BARS.iter().map(|width| {
                        div()
                            .h(FILE_TILE_BAR)
                            .w(relative(*width))
                            .rounded(FILE_TILE_BAR_RADIUS)
                            .bg(colors.placeholder())
                    })),
                true,
                None,
            ),
            TileBody::Placeholder(glyph, reason) => (
                div()
                    .size_full()
                    .flex()
                    .items_center()
                    .justify_center()
                    .child(
                        Glyph::ROW
                            .at(FILE_TILE_GLYPH)
                            .icon(glyph.icon(), colors.text_tertiary),
                    ),
                false,
                Some(reason.clone()),
            ),
        };
        let counts = div()
            .flex()
            .flex_none()
            .gap(FILE_TILE_COUNTS_GAP)
            .font_weight(FontWeight::SEMIBOLD)
            .when(self.added > 0, |row| {
                row.child(
                    div()
                        .text_color(stage.added)
                        .child(format!("+{}", self.added)),
                )
            })
            .when(self.removed > 0, |row| {
                row.child(
                    div()
                        .text_color(stage.removed)
                        .child(format!("{MINUS}{}", self.removed)),
                )
            });
        let meta = div()
            .w_full()
            .flex()
            .justify_between()
            .gap(FILE_TILE_META_GAP)
            .text_size(FILE_TILE_META.0)
            .line_height(FILE_TILE_META.1)
            .child(
                div()
                    .min_w_0()
                    .truncate()
                    .text_color(colors.text_secondary)
                    .child(self.kind.clone()),
            )
            .child(counts)
            .into_any_element();
        let description = match &reason {
            Some(reason) => format!("{}, {reason}", self.kind),
            None if busy => format!("{}, Loading preview", self.kind),
            None => self.kind.to_string(),
        };
        let mut node = Node::new(self.id.clone(), Role::Button, self.label.clone())
            .value(Self::counts_value(self.added, self.removed))
            .description(description)
            .busy(busy)
            .hovered(interaction.hovered)
            .pressed(interaction.is_pressed())
            .focus(&focus_handle, window);
        node.command = self.command;
        let on_open = self.on_open;
        tile_frame(id, alpha, cx)
            .accessibility_label(self.label.clone())
            .track_focus(&focus_handle)
            .cursor_pointer()
            .track_interaction(&state)
            .tooltip(crate::tooltip::tooltip(self.label.clone()))
            .when_some(on_open, |control, handler| {
                control.on_click(move |event, window, cx| handler(event, window, cx))
            })
            .child(body(content, colors.surface))
            .child(footer(self.name, meta, cx))
            .child(ring)
            .automation(node)
    }
}

/// The files beyond those shown. See the module documentation.
#[derive(IntoElement)]
pub struct MoreTile {
    id: SharedString,
    hidden: usize,
    next: usize,
    names: Vec<SharedString>,
    command: Option<SharedString>,
    on_reveal: Option<ClickHandler>,
    rail: InRail,
}

impl MoreTile {
    /// `hidden` files are not shown, `names` some of them; a press shows
    /// the `next` of them.
    pub fn new(
        id: impl Into<SharedString>,
        hidden: usize,
        next: usize,
        names: Vec<SharedString>,
    ) -> Self {
        Self {
            id: id.into(),
            hidden,
            next,
            names,
            command: None,
            on_reveal: None,
            rail: None,
        }
    }

    pub fn command(mut self, command: impl Into<SharedString>) -> Self {
        self.command = Some(command.into());
        self
    }

    pub fn on_reveal(
        mut self,
        handler: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_reveal = Some(Rc::new(handler));
        self
    }

    /// Its name: "Show N more files".
    pub fn label(hidden: usize) -> String {
        if hidden == 1 {
            "Show 1 more file".to_string()
        } else {
            format!("Show {hidden} more files")
        }
    }
}

impl RenderOnce for MoreTile {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let colors = cx.theme().colors;
        let id = ElementId::Name(self.id.clone());
        let state = tracker(&id, window, cx);
        let interaction = *state.read(cx);
        let alpha = Fill::ghost(cx).sample(&id, interaction, true, window, cx);
        let focus_handle = focus::handle(&id, window, cx);
        keep_in_view(&id, focus_handle.is_focused(window), &self.rail, window, cx);
        let ring = focus::ring(
            &id,
            focus::is_visible(&focus_handle, window),
            FILE_TILE_RADIUS,
            window,
            cx,
        );
        let label = Self::label(self.hidden);
        let mut node = Node::new(self.id.clone(), Role::Button, label.clone())
            .value(self.next.to_string())
            .hovered(interaction.hovered)
            .pressed(interaction.is_pressed())
            .focus(&focus_handle, window);
        node.command = self.command;
        let names =
            div()
                .flex()
                .flex_col()
                .children(self.names.into_iter().map(|name| {
                    body_line(name, FILE_TILE_MORE_TEXT).text_color(colors.text_secondary)
                }));
        let meta = div()
            .text_size(FILE_TILE_META.0)
            .line_height(FILE_TILE_META.1)
            .text_color(colors.text_secondary)
            .child(if self.hidden == 1 { "File" } else { "Files" })
            .into_any_element();
        tile_frame(id, alpha, cx)
            .accessibility_label(label)
            .track_focus(&focus_handle)
            .cursor_pointer()
            .track_interaction(&state)
            .when_some(self.on_reveal, |control, handler| {
                control.on_click(move |event, window, cx| handler(event, window, cx))
            })
            .child(body(names, colors.surface))
            .child(footer(format!("{} more", self.hidden).into(), meta, cx))
            .child(ring)
            .automation(node)
    }
}

/// The rail's state between frames: where it is scrolled.
struct RailState {
    scroll: ScrollHandle,
}

/// The rail. See the module documentation.
#[derive(IntoElement)]
pub struct FileRail {
    id: SharedString,
    label: SharedString,
    total: usize,
    tiles: Vec<FileTile>,
    more: Option<MoreTile>,
}

impl FileRail {
    /// `label` names it; `total` is the number of files it stands for.
    pub fn new(id: impl Into<SharedString>, label: impl Into<SharedString>, total: usize) -> Self {
        Self {
            id: id.into(),
            label: label.into(),
            total,
            tiles: Vec::new(),
            more: None,
        }
    }

    pub fn tiles(mut self, tiles: impl IntoIterator<Item = FileTile>) -> Self {
        self.tiles.extend(tiles);
        self
    }

    pub fn more(mut self, more: Option<MoreTile>) -> Self {
        self.more = more;
        self
    }
}

/// A fade over one edge of the rail, from the ground to clear.
fn edge_fade(fill: Hsla, before: bool) -> Div {
    let mut clear = fill;
    clear.a = 0.;
    let fade = div().absolute().top_0().bottom_0().w(FILE_RAIL_FADE);
    if before {
        fade.left_0().bg(linear_gradient(
            90.,
            linear_color_stop(fill, 0.),
            linear_color_stop(clear, 1.),
        ))
    } else {
        fade.right_0().bg(linear_gradient(
            90.,
            linear_color_stop(clear, 0.),
            linear_color_stop(fill, 1.),
        ))
    }
}

impl RenderOnce for FileRail {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let colors = cx.theme().colors;
        let id = ElementId::Name(self.id.clone());
        let state = window.use_keyed_state(child_id(&id, "rail"), cx, |_, _| RailState {
            scroll: ScrollHandle::new(),
        });
        let scroll = state.read(cx).scroll.clone();
        let tiles: Vec<FileTile> = self
            .tiles
            .into_iter()
            .enumerate()
            .map(|(index, mut tile)| {
                tile.rail = Some((scroll.clone(), index));
                tile
            })
            .collect();
        let count = tiles.len();
        let more = self.more.map(|mut more| {
            more.rail = Some((scroll.clone(), count));
            more
        });
        let fades = Fades::of(scroll.offset().x, scroll.max_offset().x);
        let (before, after) = (fades.before(), fades.after());
        let node = Node::new(self.id.clone(), Role::List, self.label.clone())
            .value(self.total.to_string());
        div()
            .relative()
            .w_full()
            .min_w_0()
            .child(
                div()
                    .id(child_id(&id, "tiles"))
                    .w_full()
                    .flex()
                    .gap(FILE_RAIL_GAP)
                    .pt(FILE_RAIL_PADDING.0)
                    .pb(FILE_RAIL_PADDING.1)
                    .overflow_x_scroll()
                    // The wheel's vertical turns scroll the transcript.
                    .restrict_scroll_to_axis()
                    .track_scroll(&scroll)
                    .children(tiles)
                    .children(more),
            )
            .when(before, |rail| rail.child(edge_fade(colors.surface, true)))
            .when(after, |rail| rail.child(edge_fade(colors.surface, false)))
            .automation(node)
    }
}
