//! The viewport: the open item seen as its Board, Live or Map
//! (`docs/screens.md`, "Viewport").
//!
//! The switch between the three modes floats at the top centre of the
//! viewport, over the render, on the design system's segmented control
//! (`viewport.board`, `viewport.live`, `viewport.map`, on Mod+1 to Mod+3).
//! The mode is remembered across launches and across items.
//!
//! - **Board**: a study's renders (`board`), or blind pairs of them while
//!   the person judges (`pair`). A zone or a place has none:
//!   nothing renders it yet, and the viewport says so.
//! - **Live**: a zone or a place running in Godot inside the window
//!   (`live`); the switch then sits in the strip above the game, since
//!   nothing can be drawn over Godot's window.
//! - **Map**: says that it arrives in slice 10.
//!
//! Nothing in Live or Map pretends to work: their states are text.

use super::Shell;
use crate::commands::Invocation;
use crate::library::Content;
use crate::navigation::{self, Item, ViewportMode};
use gpui_kit::*;
use ui::automation::{Node, Role};
use ui::tokens::{dialog, radius, space, text};
use ui::{ActiveTheme as _, Automation as _, Elevation, Segment, Segmented};

/// The automation id of the viewport.
pub const VIEWPORT: &str = "viewport";
/// The automation id of the mode switch.
pub const MODES: &str = "viewport.modes";

/// Floating chrome over a render: the popover's fill, its hairline and the
/// floating shadow, so it reads in both schemes over any picture.
pub(super) fn floating(cx: &App) -> Div {
    let colors = cx.theme().colors;
    div()
        .flex()
        .items_center()
        .rounded(radius::CARD)
        .bg(colors.overlay)
        .border_1()
        .border_color(colors.hairline())
        .shadow(colors.shadow(Elevation::Floating))
}

impl Shell {
    /// The viewport of `item` in the mode the person chose.
    pub(super) fn viewport(
        &mut self,
        item: &Item,
        content: &Content,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let mode = navigation::viewport(cx);
        let colors = cx.theme().colors;
        super::live::shown_for(item, mode, cx);
        if mode == ViewportMode::Live {
            // Godot's window lies over the game's area: the switch sits in
            // the strip above it, never over the game.
            let switch = self.mode_switch(mode, cx).into_any_element();
            return div()
                .relative()
                .flex_1()
                .min_h_0()
                .w_full()
                .flex()
                .flex_col()
                .overflow_hidden()
                .child(self.live_view(item, content, switch, cx))
                .automation(Node::new(VIEWPORT, Role::Region, "Viewport").value(mode.key()))
                .into_any_element();
        }
        let body: AnyElement = match (mode, item) {
            (ViewportMode::Board, Item::Study(name)) => match content
                .pairing
                .as_ref()
                .filter(|pairing| pairing.name == *name)
            {
                Some(pairing) => self.pair_view(name, pairing, content, window, cx),
                None => self.board_view(name, content, window, cx),
            },
            (ViewportMode::Board, _) => self.viewport_note(
                "viewport.board.empty",
                "Nothing renders this place yet: the Board shows the renders of a study. \
                 Walk it in Live.",
                cx,
            ),
            (ViewportMode::Live, _) => unreachable!("Live is drawn above"),
            (ViewportMode::Map, item) => self.map_view(item, content, cx),
        };
        div()
            .relative()
            .flex_1()
            .min_h_0()
            .w_full()
            .flex()
            .flex_col()
            .overflow_hidden()
            .bg(colors.placeholder())
            .child(body)
            // The switch floats over the render, centred at the top.
            .child(
                div()
                    .absolute()
                    .top(space::LG)
                    .left_0()
                    .right_0()
                    .flex()
                    .justify_center()
                    .child(self.mode_switch(mode, cx)),
            )
            .automation(Node::new(VIEWPORT, Role::Region, "Viewport").value(mode.key()))
            .into_any_element()
    }

    /// Board, Live and Map.
    fn mode_switch(&self, mode: ViewportMode, cx: &mut Context<Self>) -> impl IntoElement {
        let view = cx.entity();
        let segments = ViewportMode::ALL
            .map(|mode| Segment::new(mode.key(), mode.label()).command(mode.command().id()));
        floating(cx).p(space::XS).child(
            Segmented::new(MODES, "Viewport", segments)
                .selected(mode.index())
                .on_change(move |choice, window, cx| {
                    let pick = Invocation::new(ViewportMode::ALL[choice].command());
                    view.update(cx, |this, cx| {
                        let _ = this.run(pick, window, cx);
                    });
                }),
        )
    }

    /// What the viewport says in place of a picture.
    pub(super) fn viewport_note(
        &self,
        id: &'static str,
        note: &'static str,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let colors = cx.theme().colors;
        div()
            .flex_1()
            .min_h_0()
            .flex()
            .items_center()
            .justify_center()
            .px(space::XXL)
            .child(
                div()
                    .w_full()
                    .max_w(dialog::WIDTH)
                    .text_center()
                    .text_size(text::BODY.0)
                    .line_height(text::BODY.1)
                    .text_color(colors.text_secondary)
                    .child(note)
                    .automation(Node::new(id, Role::Status, note)),
            )
            .into_any_element()
    }
}
