//! Tiles: the clickable cards of an overview grid, such as one per machine or
//! one per server (DSH-11, DSH-13).
//!
//! # Anatomy
//!
//! A [`Tile`] is a column on a plate of ink with the card radius: an
//! optional title line (the title, then a trailing status, such as a dot),
//! the caller's content (a meter, a figure), then an optional one-line
//! caption in tabular figures (DSH-11). It is the control: the whole card
//! runs it. A [`TileGrid`] lays tiles in equal columns; [`columns_for`] says
//! how many fit a width, as the reference's `auto-fill` does.
//!
//! # States
//!
//! The fills follow the reference's ladder (DSH-13), from our state washes:
//!
//! | State | Fill |
//! | --- | --- |
//! | Rest | the plate |
//! | Hover | the plate's hover step |
//! | Pressed | the plate's pressed step |
//! | Selected | the selected wash |
//! | Selected and hover | the selected wash, raised by the plate's hover step |
//! | Selected and pressed | the plate's pressed step |
//! | Selected, window in the background | the plate, raised by the selection's quieter share |
//!
//! Every change fades. Focus visible draws the focus ring; disabled is the
//! disabled opacity, inert and skipped by Tab; busy puts a loader at the
//! end of the title line.
//!
//! # Keyboard
//!
//! The reference's tile has no tab stop and no key handler, so only the
//! pointer reaches it (DSH-13). Ours is a tab stop that Enter and Space run
//! (inventory README, "Better than the original" 109).
//!
//! # Automation
//!
//! A tile is a button node (the reference's `role="button"`): label, caption
//! as description, hovered, pressed, focused, focus visible, selected,
//! disabled, busy, command. A grid is a list.
//!
//! # Tokens
//!
//! The reference's measures, from [`tokens::tile`](crate::tokens::tile): a
//! 9 px radius, 13 px of padding, 7 px between the lines, a caption on an
//! 18 px line, and 10 px between the tiles of a grid (DSH-11, DSH-13). The
//! grid's 220 px least column is the caller's until a metric holds it.

use crate::automation::{Automation as _, Node, Role};
use crate::focus;
use crate::interaction::{Fill, Interaction, TrackInteraction as _, tracker};
use crate::list_row::tabular;
use crate::loader::Loader;
use crate::motion;
use crate::theme::{ActiveTheme as _, StateLadder};
use crate::tokens::{self, glyph, space, text, tile as card};
use gpui_kit::base::Button as Control;
use gpui_kit::base::motion::transition;
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{
    AnyElement, App, ClickEvent, ElementId, FontWeight, IntoElement, ParentElement, Pixels,
    RenderOnce, SharedString, Styled as _, Window, div,
};
use std::rc::Rc;

type ClickHandler = Rc<dyn Fn(&ClickEvent, &mut Window, &mut App)>;

/// The fills a tile moves between (DSH-13). A selected tile still answers
/// the pointer, as the reference's does: its hover rises from the selection
/// by the plate's own hover step, which gives the reference's selected hover
/// in both schemes (0.14 and 0.095).
pub fn tile_fill(state: &StateLadder, selected: bool, window_active: bool) -> Fill {
    let step = state.plate_hover - state.plate;
    match (selected, window_active) {
        (false, _) => Fill {
            rest: state.plate,
            hover: state.plate_hover,
            pressed: state.plate_pressed,
        },
        (true, true) => Fill {
            rest: state.selected,
            hover: state.selected + step,
            pressed: state.plate_pressed,
        },
        (true, false) => {
            // The selection keeps the share of its strength a background
            // window gives every selection, over the plate it rises from.
            let share = state.selected_inactive / state.selected;
            let rest = state.plate + (state.selected - state.plate) * share;
            Fill {
                rest,
                hover: rest + step,
                pressed: state.plate_pressed,
            }
        }
    }
}

/// How many columns of tiles at least `min_tile` wide fit `width` with
/// `gap` between them; never fewer than one.
pub fn columns_for(width: Pixels, min_tile: Pixels, gap: Pixels) -> u16 {
    let fit = ((width + gap) / (min_tile + gap)).floor();
    fit.clamp(1., u16::MAX as f32) as u16
}

/// A clickable card. See the module documentation.
#[derive(IntoElement)]
pub struct Tile {
    id: SharedString,
    label: SharedString,
    title: Option<SharedString>,
    status: Option<AnyElement>,
    caption: Option<SharedString>,
    /// The caller's content, between the title line and the caption.
    children: Vec<AnyElement>,
    selected: bool,
    disabled: bool,
    busy: bool,
    command: Option<SharedString>,
    preview: Option<Interaction>,
    preview_focus: bool,
    preview_background: bool,
    on_click: Option<ClickHandler>,
}

impl Tile {
    /// `id` is the automation id, a dotted path derived from data, such as
    /// `status.server.<id>`. `label` names the tile: what it stands for and
    /// a summary, such as "Work laptop, 3 of 5 active" (DSH-11).
    pub fn new(id: impl Into<SharedString>, label: impl Into<SharedString>) -> Self {
        Self {
            id: id.into(),
            label: label.into(),
            title: None,
            status: None,
            caption: None,
            children: Vec::new(),
            selected: false,
            disabled: false,
            busy: false,
            command: None,
            preview: None,
            preview_focus: false,
            preview_background: false,
            on_click: None,
        }
    }

    /// The first line, such as a machine's name.
    pub fn title(mut self, title: impl Into<SharedString>) -> Self {
        self.title = Some(title.into());
        self
    }

    /// A mark at the end of the title line, such as a presence dot.
    pub fn status(mut self, status: impl IntoElement) -> Self {
        self.status = Some(status.into_any_element());
        self
    }

    /// The last line, such as "2 of 5 active".
    pub fn caption(mut self, caption: impl Into<SharedString>) -> Self {
        self.caption = Some(caption.into());
        self
    }

    pub fn selected(mut self, selected: bool) -> Self {
        self.selected = selected;
        self
    }

    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    /// Reports work in progress: a loader takes the status's place.
    pub fn busy(mut self, busy: bool) -> Self {
        self.busy = busy;
        self
    }

    /// The id of the command the tile runs, from the application's command table.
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

    /// Draws the tile in a pointer state, for the gallery.
    pub fn preview(mut self, interaction: Interaction) -> Self {
        self.preview = Some(interaction);
        self
    }

    /// Draws the tile with keyboard focus, for the gallery.
    pub fn preview_focus(mut self) -> Self {
        self.preview_focus = true;
        self
    }

    /// Draws the tile as in a window in the background, for the gallery.
    pub fn preview_background(mut self) -> Self {
        self.preview_background = true;
        self
    }
}

impl ParentElement for Tile {
    fn extend(&mut self, elements: impl IntoIterator<Item = AnyElement>) {
        self.children.extend(elements);
    }
}

impl RenderOnce for Tile {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let colors = cx.theme().colors;
        let id = ElementId::Name(self.id.clone());
        let state = tracker(&id, window, cx);
        let interaction = self.preview.unwrap_or(*state.read(cx));
        let enabled = !self.disabled;
        let window_active = window.is_window_active() && !self.preview_background;
        let alpha = tile_fill(&colors.state, self.selected, window_active).sample(
            &id,
            interaction,
            enabled,
            window,
            cx,
        );
        let opacity = transition(
            (id.clone(), "opacity"),
            if enabled {
                1.
            } else {
                tokens::DISABLED_OPACITY
            },
            motion::state_color(),
            window,
            cx,
        );
        let focus_handle = focus::handle(&id, window, cx);
        let ring_visible = self.preview_focus || focus::is_visible(&focus_handle, window);
        let ring = focus::ring(&id, ring_visible, card::RADIUS, window, cx);
        let mut node = Node::new(self.id.clone(), Role::Button, self.label.clone())
            .hovered(enabled && interaction.hovered)
            .pressed(enabled && interaction.is_pressed())
            .focused(self.preview_focus || focus_handle.is_focused(window))
            .focus_visible(ring_visible)
            .focusable(&focus_handle)
            .selected(self.selected)
            .disabled(self.disabled)
            .busy(self.busy);
        node.description = self.caption.clone();
        node.command = self.command;

        let status = if self.busy {
            Some(
                Loader::new(format!("{}.loader", self.id))
                    .size(glyph::MD)
                    .into_any_element(),
            )
        } else {
            self.status
        };
        let (title_size, title_line) = text::LEAD;
        let title_line = (self.title.is_some() || status.is_some()).then(|| {
            div()
                .flex()
                .items_center()
                .gap(space::XS)
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .truncate()
                        .text_size(title_size)
                        .line_height(title_line)
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(colors.text)
                        .when_some(self.title, |title, text| title.child(text)),
                )
                .when_some(status, |line, status| {
                    line.child(div().flex_none().flex().items_center().child(status))
                })
        });
        let (caption_size, caption_line) = (text::SMALL.0, card::CAPTION_LINE);

        Control::new(id)
            .relative()
            .min_w_0()
            .flex_col()
            .items_stretch()
            .justify_start()
            .gap(card::GAP)
            .p(card::PADDING)
            .rounded(card::RADIUS)
            .bg(colors.wash(alpha))
            .opacity(opacity)
            .accessibility_label(self.label)
            .selected(self.selected)
            .disabled(self.disabled)
            .track_focus(&focus_handle)
            .when(enabled, |control| {
                control.cursor_pointer().track_interaction(&state)
            })
            .when_some(self.on_click, |control, handler| {
                control.on_click(move |event, window, cx| handler(event, window, cx))
            })
            .when_some(title_line, |control, line| control.child(line))
            .children(self.children)
            .when_some(self.caption, |control, caption| {
                control.child(
                    div()
                        .truncate()
                        .text_size(caption_size)
                        .line_height(caption_line)
                        .font_features(tabular())
                        .text_color(colors.text_secondary)
                        .child(caption),
                )
            })
            .child(ring)
            .automation(node)
    }
}

/// Tiles in equal columns. See the module documentation.
#[derive(IntoElement)]
pub struct TileGrid {
    id: SharedString,
    label: SharedString,
    columns: u16,
    tiles: Vec<AnyElement>,
}

impl TileGrid {
    /// `id` is the automation id, such as `status.servers`; `label` names
    /// the grid, such as "Servers".
    pub fn new(id: impl Into<SharedString>, label: impl Into<SharedString>) -> Self {
        Self {
            id: id.into(),
            label: label.into(),
            columns: 1,
            tiles: Vec::new(),
        }
    }

    /// How many columns, such as [`columns_for`] the grid's width.
    pub fn columns(mut self, columns: u16) -> Self {
        self.columns = columns.max(1);
        self
    }

    pub fn tile(mut self, tile: Tile) -> Self {
        self.tiles.push(tile.into_any_element());
        self
    }

    pub fn tiles(mut self, tiles: impl IntoIterator<Item = Tile>) -> Self {
        self.tiles
            .extend(tiles.into_iter().map(IntoElement::into_any_element));
        self
    }
}

impl RenderOnce for TileGrid {
    fn render(self, _: &mut Window, _: &mut App) -> impl IntoElement {
        div()
            .grid()
            .grid_cols(self.columns)
            .gap(card::GRID_GAP)
            .children(self.tiles)
            .automation(Node::new(self.id, Role::List, self.label))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::theme::Colors;
    use gpui_kit::px;

    fn close(a: f32, b: f32) -> bool {
        (a - b).abs() < 1e-4
    }

    #[test]
    fn a_tile_rests_on_the_plate_and_rises_with_the_pointer() {
        for colors in [Colors::dark(), Colors::light()] {
            let state = colors.state;
            let fill = tile_fill(&state, false, true);
            assert_eq!(fill.rest, state.plate);
            assert!(fill.rest < fill.hover && fill.hover < fill.pressed);
            // An inactive window changes nothing for a tile that is not selected.
            assert_eq!(tile_fill(&state, false, false), fill);
        }
    }

    #[test]
    fn a_selected_tile_hovers_at_the_reference_step() {
        // DSH-13: selected hover is 0.14 in dark and 0.095 in light.
        let dark = tile_fill(&Colors::dark().state, true, true);
        assert!(close(dark.hover, 0.14), "{dark:?}");
        let light = tile_fill(&Colors::light().state, true, true);
        assert!(close(light.hover, 0.095), "{light:?}");
        for colors in [Colors::dark(), Colors::light()] {
            let state = colors.state;
            let selected = tile_fill(&state, true, true);
            assert_eq!(selected.rest, state.selected);
            assert!(selected.rest > state.plate, "selection outranks the plate");
            assert!(selected.hover > selected.rest);
            // Selected and pressed is the pressed step (DSH-13).
            assert_eq!(selected.pressed, state.plate_pressed);
        }
    }

    #[test]
    fn a_background_window_keeps_a_quieter_selection_above_the_plate() {
        for colors in [Colors::dark(), Colors::light()] {
            let state = colors.state;
            let active = tile_fill(&state, true, true);
            let background = tile_fill(&state, true, false);
            assert!(state.plate < background.rest && background.rest < active.rest);
            assert!(background.hover > background.rest);
        }
    }

    #[test]
    fn columns_fill_the_width_and_never_drop_below_one() {
        let (min, gap) = (px(220.), card::GRID_GAP);
        assert_eq!(gap, px(10.));
        assert_eq!(columns_for(px(100.), min, gap), 1);
        assert_eq!(columns_for(px(220.), min, gap), 1);
        assert_eq!(columns_for(px(449.), min, gap), 1);
        assert_eq!(columns_for(px(450.), min, gap), 2);
        assert_eq!(columns_for(px(932.), min, gap), 4);
        assert_eq!(columns_for(px(0.), min, gap), 1);
    }
}
