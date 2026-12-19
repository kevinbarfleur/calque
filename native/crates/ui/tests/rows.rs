//! The row family in a window: list rows, grouped rows and tiles, driven by
//! the pointer and the keyboard, read through the automation tree and the
//! painted fills.

use gpui_kit::prelude::*;
use gpui_kit::{
    ClickEvent, Context, IntoElement, Pixels, Point, Render, Rgba, TestAppContext,
    VisualTestContext, Window, div, point, px,
};
use std::time::Duration;
use ui::automation::Role;
use ui::list_row::DIMMED_OPACITY;
use ui::testkit::{Harness, Options, Paint, same_color};
use ui::tile::tile_fill;
use ui::tokens::{row_group, stroke};
use ui::{
    ActiveTheme as _, Colors, DetailRow, EmptyText, IconButton, IconName, ListRow, RowGroup,
    SectionLabel, StatusLine, StatusTone, Tile, TileGrid,
};

fn ms(milliseconds: u64) -> Duration {
    Duration::from_millis(milliseconds)
}

/// Lets every fade finish.
fn settle_motion<V: 'static>(ui: &mut Harness<V>) {
    ui.frame();
    ui.advance(ms(600));
}

fn close(a: f32, b: f32) -> bool {
    (a - b).abs() < 0.004
}

/// `top` over `below`, with straight alpha, as the frame composes them.
fn over(below: Rgba, top: Rgba) -> Rgba {
    let alpha = top.a + below.a * (1. - top.a);
    if alpha <= 0. {
        return Rgba::default();
    }
    let channel = |top_channel: f32, below_channel: f32| {
        (top_channel * top.a + below_channel * below.a * (1. - top.a)) / alpha
    };
    Rgba {
        r: channel(top.r, below.r),
        g: channel(top.g, below.g),
        b: channel(top.b, below.b),
        a: alpha,
    }
}

/// Asserts that the fill at `id` is the ink at `alpha` over what lies under
/// the view, read at an empty `ground` point of the window.
#[track_caller]
fn assert_wash<V: 'static>(ui: &mut Harness<V>, id: &str, ground: Point<Pixels>, alpha: f32) {
    let colors = colors(ui);
    let below = ui.fill_at(ground);
    let expected = over(below, Rgba::from(colors.ink.opacity(alpha)));
    let painted = ui.fill_at(id);
    assert!(
        same_color(painted, expected, 0.004),
        "{id}: painted {painted:?}, expected the ink at {alpha} over {below:?}"
    );
}

fn colors<V: 'static>(ui: &mut Harness<V>) -> Colors {
    ui.read(|_, cx| cx.theme().colors)
}

fn deactivate<V: 'static>(ui: &mut Harness<V>) {
    let window = ui.window();
    VisualTestContext::from_window(window, ui.cx()).deactivate_window();
}

/// The harness opens its window in the background, where selections paint
/// their quieter wash; the fill tests start from an active window.
fn activate<V: 'static>(ui: &mut Harness<V>) {
    let window = ui.window();
    ui.cx()
        .update_window(window, |_, window, _| window.activate_window())
        .unwrap();
    ui.settle();
}

/// Presses Tab until the node `id` has the focus, at most ten times.
#[track_caller]
fn tab_to<V: 'static>(ui: &mut Harness<V>, id: &str) {
    for _ in 0..10 {
        ui.press("tab");
        if ui.find(id).states.focused {
            return;
        }
    }
    panic!("Tab never reached `{id}`");
}

/// A list of rows, with what each one did.
#[derive(Default)]
struct Rows {
    runs: Vec<&'static str>,
    actions: usize,
    expanded: bool,
    toggles: Vec<bool>,
    selected: bool,
}

impl Rows {
    fn run(&mut self, id: &'static str, cx: &mut Context<Self>) {
        self.runs.push(id);
        cx.notify();
    }
}

impl Render for Rows {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let this = cx.entity();
        div()
            .w(px(280.))
            .flex()
            .flex_col()
            .gap(px(4.))
            .p(px(8.))
            .child(
                ListRow::new("list.plain", "Plain")
                    .icon(IconName::Folder)
                    .count(3)
                    .selected(self.selected)
                    .on_click(cx.listener(|rows, _: &ClickEvent, _, cx| rows.run("plain", cx))),
            )
            .child(
                ListRow::new("list.locked", "Locked")
                    .disabled(true)
                    .on_click(cx.listener(|rows, _: &ClickEvent, _, cx| rows.run("locked", cx))),
            )
            .child(
                ListRow::new("list.closed", "Closed")
                    .dimmed(true)
                    .trailing("Off")
                    .on_click(cx.listener(|rows, _: &ClickEvent, _, cx| rows.run("closed", cx))),
            )
            .child(
                ListRow::new("list.parent", "Parent")
                    .disclosure(self.expanded)
                    .on_toggle(move |open, _, cx| {
                        this.update(cx, |rows, cx| {
                            rows.expanded = open;
                            rows.toggles.push(open);
                            cx.notify();
                        })
                    })
                    .on_click(cx.listener(|rows, _: &ClickEvent, _, cx| rows.run("parent", cx))),
            )
            .child(
                ListRow::new("list.tools", "Tools")
                    .trailing("5m")
                    .actions(
                        IconButton::new("list.tools.run", IconName::Play, "Run").on_click(
                            cx.listener(|rows, _: &ClickEvent, _, cx| {
                                rows.actions += 1;
                                cx.notify();
                            }),
                        ),
                    )
                    .on_click(cx.listener(|rows, _: &ClickEvent, _, cx| rows.run("tools", cx))),
            )
    }
}

/// An empty point of the rows' window, where only the ground shows.
const ROWS_GROUND: Point<Pixels> = point(px(390.), px(390.));

fn mount_rows(cx: &TestAppContext) -> Harness<Rows> {
    let mut ui = Harness::mount(cx, Options::new(400., 400.), |_, cx| {
        cx.new(|_| Rows::default())
    });
    activate(&mut ui);
    ui
}

#[gpui_kit::test]
fn a_row_fades_its_hover_and_shows_its_press_at_once(cx: &mut TestAppContext) {
    let mut ui = mount_rows(cx);
    let state = colors(&mut ui).state;
    let resting = ui.fill_at("list.plain");
    assert_wash(&mut ui, "list.plain", ROWS_GROUND, 0.);

    ui.hover("list.plain");
    assert!(ui.find("list.plain").states.hovered);
    // The wash eases in on the scheduler's clock rather than swapping.
    assert!(same_color(ui.fill_at("list.plain"), resting, 0.002));
    settle_motion(&mut ui);
    assert_wash(&mut ui, "list.plain", ROWS_GROUND, state.hover);

    ui.mouse_down("list.plain", gpui_kit::MouseButton::Left);
    assert!(ui.find("list.plain").states.pressed);
    ui.frame();
    ui.advance(ms(16));
    assert_wash(&mut ui, "list.plain", ROWS_GROUND, state.pressed);
    ui.mouse_up("list.plain", gpui_kit::MouseButton::Left);
    assert_eq!(ui.read(|rows, _| rows.runs.clone()), ["plain"]);

    ui.hover(ROWS_GROUND);
    settle_motion(&mut ui);
    assert_wash(&mut ui, "list.plain", ROWS_GROUND, 0.);
}

#[gpui_kit::test]
fn a_selected_row_holds_its_wash_and_quiets_in_a_background_window(cx: &mut TestAppContext) {
    let mut ui = mount_rows(cx);
    let state = colors(&mut ui).state;
    ui.update(|rows, _, cx| {
        rows.selected = true;
        cx.notify();
    });
    settle_motion(&mut ui);
    let row = ui.find("list.plain");
    assert!(row.states.selected);
    assert_eq!(row.value.as_deref(), Some("3"));
    assert_wash(&mut ui, "list.plain", ROWS_GROUND, state.selected);

    // The pointer does not move a selection.
    ui.hover("list.plain");
    settle_motion(&mut ui);
    assert_wash(&mut ui, "list.plain", ROWS_GROUND, state.selected);

    deactivate(&mut ui);
    settle_motion(&mut ui);
    assert_wash(&mut ui, "list.plain", ROWS_GROUND, state.selected_inactive);
}

#[gpui_kit::test]
fn tab_reaches_a_row_with_a_ring_and_enter_runs_it(cx: &mut TestAppContext) {
    let mut ui = mount_rows(cx);
    ui.press("tab");
    let row = ui.find("list.plain");
    assert!(row.states.focused && row.states.focus_visible);
    ui.press("enter");
    ui.press("space");
    assert_eq!(ui.read(|rows, _| rows.runs.clone()), ["plain", "plain"]);

    // The disabled row is skipped: the next stop is the dimmed one.
    ui.press("tab");
    let tree = ui.frame();
    assert!(!tree.expect("list.locked").states.focused);
    assert!(tree.expect("list.closed").states.focus_visible);
}

#[gpui_kit::test]
fn a_disabled_row_is_inert_and_a_dimmed_one_still_runs(cx: &mut TestAppContext) {
    let mut ui = mount_rows(cx);
    ui.click("list.locked");
    ui.hover("list.locked");
    let locked = ui.find("list.locked");
    assert!(locked.states.disabled && !locked.states.hovered);
    ui.click("list.closed");
    assert_eq!(ui.read(|rows, _| rows.runs.clone()), ["closed"]);

    // The dimmed row fades its whole self, so its fill reads through it.
    ui.hover("list.closed");
    settle_motion(&mut ui);
    let state = colors(&mut ui).state;
    assert_wash(
        &mut ui,
        "list.closed",
        ROWS_GROUND,
        state.hover * DIMMED_OPACITY,
    );
}

#[gpui_kit::test]
fn actions_show_for_the_pointer_and_the_keyboard_and_run_alone(cx: &mut TestAppContext) {
    let mut ui = mount_rows(cx);
    let tree = ui.frame();
    assert!(!tree.contains("list.tools.actions"));
    assert_eq!(tree.expect("list.tools").value.as_deref(), Some("5m"));

    ui.hover("list.tools");
    let tree = ui.frame();
    let actions = tree.expect("list.tools.actions");
    assert_eq!(actions.role, Role::Region);
    assert_eq!(actions.parent.as_deref(), Some("list.tools"));
    assert!(tree.contains("list.tools.run"));
    // Over its action the row stays lit.
    ui.hover("list.tools.run");
    settle_motion(&mut ui);
    assert!(ui.find("list.tools").states.hovered);

    ui.click("list.tools.run");
    assert_eq!(ui.read(|rows, _| rows.actions), 1);
    assert!(
        ui.read(|rows, _| rows.runs.is_empty()),
        "the row did not run"
    );
    assert!(!ui.find("list.tools").states.pressed);

    // Leaving hides them, after their fade.
    ui.hover(point(px(390.), px(390.)));
    settle_motion(&mut ui);
    assert!(!ui.frame().contains("list.tools.actions"));

    // The keyboard reveals them on the focused row and reaches them.
    tab_to(&mut ui, "list.tools");
    assert!(ui.find("list.tools").states.focus_visible);
    assert!(ui.frame().contains("list.tools.run"));
    ui.press("tab");
    let tree = ui.frame();
    assert!(tree.expect("list.tools.run").states.focused);
    assert!(
        tree.contains("list.tools.actions"),
        "still shown from the action"
    );
    ui.press("enter");
    assert_eq!(ui.read(|rows, _| rows.actions), 2);
    assert!(ui.read(|rows, _| rows.runs.is_empty()));
}

#[gpui_kit::test]
fn a_folding_row_toggles_from_its_chevron_and_the_arrow_keys(cx: &mut TestAppContext) {
    let mut ui = mount_rows(cx);
    let tree = ui.frame();
    let chevron = tree.expect("list.parent.disclosure");
    assert_eq!(chevron.role, Role::Button);
    assert_eq!(chevron.label.as_ref(), "Expand Parent");
    assert!(!tree.expect("list.parent").states.expanded);

    // The chevron folds without running the row (ROW-11).
    ui.click("list.parent.disclosure");
    assert_eq!(ui.read(|rows, _| rows.toggles.clone()), [true]);
    assert!(ui.read(|rows, _| rows.runs.is_empty()));
    let tree = ui.frame();
    assert!(tree.expect("list.parent").states.expanded);
    assert_eq!(
        tree.expect("list.parent.disclosure").label.as_ref(),
        "Collapse Parent"
    );

    // On the focused row, Left closes and Right opens; a key that changes
    // nothing does nothing.
    tab_to(&mut ui, "list.parent");
    ui.press("right");
    ui.press("left");
    ui.press("left");
    ui.press("right");
    assert_eq!(ui.read(|rows, _| rows.toggles.clone()), [true, false, true]);
    assert!(ui.read(|rows, _| rows.runs.is_empty()));
    ui.press("enter");
    assert_eq!(ui.read(|rows, _| rows.runs.clone()), ["parent"]);
}

/// A card of detail rows and a grid of tiles.
#[derive(Default)]
struct Cards {
    runs: Vec<&'static str>,
}

/// A handler that records `id` as run.
fn run(
    id: &'static str,
    cx: &mut Context<Cards>,
) -> impl Fn(&ClickEvent, &mut Window, &mut gpui_kit::App) + 'static {
    cx.listener(move |cards: &mut Cards, _: &ClickEvent, _, cx| {
        cards.runs.push(id);
        cx.notify();
    })
}

impl Render for Cards {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        div()
            .w(px(600.))
            .flex()
            .flex_col()
            .gap(px(16.))
            .p(px(8.))
            .child(SectionLabel::new("card.label", "Machines"))
            .child(EmptyText::new("card.empty_text", "No chats yet"))
            .child(
                StatusLine::new("card.failed", "Could not load changes").tone(StatusTone::Danger),
            )
            .child(
                RowGroup::new("card.people", "People")
                    .titled()
                    .row(
                        DetailRow::new("card.people.first", "Port the sidebar")
                            .caption("On it now, 5m")
                            .value("5m")
                            .on_click(run("first", cx)),
                    )
                    .row(DetailRow::new("card.people.static", "Filed it").value("2h"))
                    .row(
                        DetailRow::new("card.people.saving", "Saving")
                            .busy(true)
                            .on_click(run("saving", cx)),
                    ),
            )
            .child(RowGroup::new("card.subtasks", "Subtasks").empty("None"))
            .child(
                TileGrid::new("card.tiles", "Machines")
                    .columns(2)
                    .tile(
                        Tile::new("card.tile.a", "Laptop, 2 of 5 active")
                            .title("Laptop")
                            .caption("2 of 5 active")
                            .on_click(run("tile-a", cx)),
                    )
                    .tile(
                        Tile::new("card.tile.b", "Desktop, offline")
                            .title("Desktop")
                            .selected(true)
                            .on_click(run("tile-b", cx)),
                    ),
            )
    }
}

/// An empty point of the cards' window, where only the ground shows.
const CARDS_GROUND: Point<Pixels> = point(px(690.), px(790.));

fn mount_cards(cx: &TestAppContext) -> Harness<Cards> {
    let mut ui = Harness::mount(cx, Options::new(700., 800.), |_, cx| {
        cx.new(|_| Cards::default())
    });
    activate(&mut ui);
    ui
}

#[gpui_kit::test]
fn the_text_parts_say_what_they_are(cx: &mut TestAppContext) {
    let mut ui = mount_cards(cx);
    let tree = ui.frame();
    let label = tree.expect("card.label");
    assert_eq!(
        (label.role, label.label.as_ref()),
        (Role::Heading, "Machines")
    );
    assert_eq!(tree.expect("card.empty_text").role, Role::Text);
    let failed = tree.expect("card.failed");
    assert_eq!(failed.role, Role::Status);
    assert_eq!(failed.value.as_deref(), Some(StatusTone::Danger.key()));
}

#[gpui_kit::test]
fn grouped_rows_are_rows_or_text_and_hairlines_part_them(cx: &mut TestAppContext) {
    let mut ui = mount_cards(cx);
    let tree = ui.frame();
    tree.assert_no_conflicts();
    let group = tree.expect("card.people");
    assert_eq!((group.role, group.label.as_ref()), (Role::List, "People"));
    let first = tree.expect("card.people.first");
    assert_eq!(first.role, Role::Row);
    assert_eq!(first.value.as_deref(), Some("5m"));
    assert_eq!(first.description.as_deref(), Some("On it now, 5m"));
    assert_eq!(first.parent.as_deref(), Some("card.people"));
    assert_eq!(tree.expect("card.people.static").role, Role::Text);
    assert!(tree.expect("card.people.saving").states.busy);
    // An empty group says so in a muted row.
    assert_eq!(tree.expect("card.subtasks.empty").label.as_ref(), "None");

    // A busy row's loader appears once its wait is over.
    ui.wait_until("the pending row's loader", |tree| {
        tree.contains("card.people.saving.loader")
    });

    // Two hairlines part three rows, inset from the card's sides.
    let colors = colors(&mut ui);
    let card = ui.find("card.people.first").bounds;
    let hairlines: Vec<Paint> = ui
        .paint()
        .into_iter()
        .filter(|paint| {
            paint.fill == Some(colors.hairline())
                && close(paint.bounds.height, stroke::HAIRLINE.as_f32())
                && paint.bounds.y > card.y
        })
        .collect();
    assert_eq!(hairlines.len(), 2, "{hairlines:?}");
    for hairline in &hairlines {
        assert!(hairline.bounds.x > card.x);
        assert!(hairline.bounds.width < card.width);
    }

    // The first row rounds the card's top corners only.
    ui.hover("card.people.first");
    settle_motion(&mut ui);
    // The frame slices a rounded quad: a square middle, and edge strips that
    // carry the radii.
    let bounds = ui.find("card.people.first").bounds;
    let radii: Vec<[f32; 4]> = ui
        .paint()
        .into_iter()
        .filter(|paint| paint.bounds == bounds && paint.fill.is_some_and(|fill| fill.a > 0.))
        .map(|paint| paint.corner_radii)
        .filter(|radii| radii.iter().any(|radius| *radius > 0.))
        .collect();
    // SH-44: a 9 px card.
    let card_radius = row_group::RADIUS.as_f32();
    assert_eq!(card_radius, 9.);
    assert!(!radii.is_empty(), "the hovered row paints its wash");
    assert!(
        radii
            .iter()
            .all(|radii| *radii == [card_radius, card_radius, 0., 0.]),
        "{radii:?}"
    );

    ui.click("card.people.first");
    ui.click("card.people.static");
    assert_eq!(ui.read(|cards, _| cards.runs.clone()), ["first"]);
}

#[gpui_kit::test]
fn rows_and_tiles_take_the_reference_geometry(cx: &mut TestAppContext) {
    // SH-43: a sidebar row is 30 px high.
    let mut rows = mount_rows(cx);
    assert_eq!(rows.find("list.plain").bounds.height, 30.);
    // DSH-11: tiles 10 px apart.
    let mut ui = mount_cards(cx);
    let tree = ui.frame();
    let (a, b) = (
        tree.expect("card.tile.a").bounds,
        tree.expect("card.tile.b").bounds,
    );
    assert_eq!(b.x - (a.x + a.width), 10.);
    // DSH-13: a 9 px tile.
    ui.hover("card.tile.a");
    settle_motion(&mut ui);
    let radius = ui
        .paint()
        .into_iter()
        .filter(|paint| paint.bounds == a && paint.fill.is_some_and(|fill| fill.a > 0.))
        .flat_map(|paint| paint.corner_radii)
        .fold(0f32, f32::max);
    assert_eq!(radius, 9.);
}

#[gpui_kit::test]
fn a_tile_is_reached_with_tab_and_run_with_the_keyboard(cx: &mut TestAppContext) {
    let mut ui = mount_cards(cx);
    let tree = ui.frame();
    let tile = tree.expect("card.tile.a");
    assert_eq!(tile.role, Role::Button);
    assert_eq!(tile.description.as_deref(), Some("2 of 5 active"));
    assert_eq!(tile.parent.as_deref(), Some("card.tiles"));
    assert!(tree.expect("card.tile.b").states.selected);

    tab_to(&mut ui, "card.tile.a");
    assert!(ui.find("card.tile.a").states.focus_visible);
    ui.press("enter");
    ui.press("space");
    assert_eq!(ui.read(|cards, _| cards.runs.clone()), ["tile-a", "tile-a"]);
}

#[gpui_kit::test]
fn a_tile_moves_through_the_reference_fills(cx: &mut TestAppContext) {
    let mut ui = mount_cards(cx);
    let colors = colors(&mut ui);
    let plain = tile_fill(&colors.state, false, true);
    let selected = tile_fill(&colors.state, true, true);
    settle_motion(&mut ui);
    assert_wash(&mut ui, "card.tile.a", CARDS_GROUND, plain.rest);
    assert_wash(&mut ui, "card.tile.b", CARDS_GROUND, selected.rest);

    ui.hover("card.tile.a");
    settle_motion(&mut ui);
    assert_wash(&mut ui, "card.tile.a", CARDS_GROUND, plain.hover);

    // A selected tile still answers the pointer, at the reference's steps.
    ui.hover("card.tile.b");
    settle_motion(&mut ui);
    assert_wash(&mut ui, "card.tile.b", CARDS_GROUND, selected.hover);
    ui.mouse_down("card.tile.b", gpui_kit::MouseButton::Left);
    ui.frame();
    ui.advance(ms(16));
    assert_wash(&mut ui, "card.tile.b", CARDS_GROUND, selected.pressed);
    ui.mouse_up("card.tile.b", gpui_kit::MouseButton::Left);
    assert_eq!(ui.read(|cards, _| cards.runs.clone()), ["tile-b"]);

    ui.hover(CARDS_GROUND);
    deactivate(&mut ui);
    settle_motion(&mut ui);
    let background = tile_fill(&colors.state, true, false);
    assert_wash(&mut ui, "card.tile.b", CARDS_GROUND, background.rest);
}
