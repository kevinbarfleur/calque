//! The rail of touched files, driven as a person drives it (F-103): tiles
//! of 84 by 92 8 apart with their names, types, counts and previews; a
//! tile that loads, one with a placeholder; the pointer's hover and press,
//! the keyboard's ring, a press opening a tile; "N more"; the edges fading
//! only where tiles lie beyond them, and a vertical wheel over the rail
//! leaving it in place.

use gpui_kit::prelude::*;
use gpui_kit::{Context, IntoElement, Render, TestAppContext, Window, div, point, px};
use std::cell::RefCell;
use std::rc::Rc;
use ui::automation::Role;
use ui::metrics::{FILE_RAIL_GAP, FILE_TILE};
use ui::testkit::{Harness, Options};
use ui::{ActiveTheme as _, FileRail, FileTile, MoreTile, TileBody, TileGlyph};

const COLUMN: f32 = 400.;

struct Probe {
    tiles: usize,
    opened: Rc<RefCell<Vec<String>>>,
}

impl Probe {
    fn tile(&self, index: usize) -> FileTile {
        let opened = self.opened.clone();
        let key = format!("tile{index}");
        let body = match index {
            0 => TileBody::Changes(vec![
                (false, "fn b() {}".into()),
                (true, "fn c() {}".into()),
            ]),
            1 => TileBody::Loading,
            2 => TileBody::Placeholder(TileGlyph::Image, "Image".into()),
            _ => TileBody::Source(vec!["use std::io;".into()]),
        };
        let counts = if index == 0 { (1, 1) } else { (0, 0) };
        FileTile::new(
            format!("probe.{key}"),
            format!("Edited src/f{index}.rs"),
            format!("f{index}.rs"),
            "Rust",
            body,
        )
        .counts(counts.0, counts.1)
        .command("tool.detail")
        .on_open(move |_, _, _| opened.borrow_mut().push(key.clone()))
    }
}

impl Render for Probe {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let opened = self.opened.clone();
        let more = MoreTile::new("probe.more", 3, 3, vec!["a.rs".into(), "b.rs".into()])
            .command("tools.files")
            .on_reveal(move |_, _, _| opened.borrow_mut().push("more".into()));
        div()
            .size_full()
            .p(px(40.))
            .bg(cx.theme().colors.surface)
            .child(
                div().w(px(COLUMN)).child(
                    FileRail::new("probe.rail", "7 files touched", 7)
                        .tiles((0..self.tiles).map(|index| self.tile(index)))
                        .more(Some(more)),
                ),
            )
    }
}

fn probe(cx: &TestAppContext, tiles: usize) -> Harness<Probe> {
    let mut ui = Harness::mount(cx, Options::new(800., 400.), move |_, cx| {
        cx.new(|_| Probe {
            tiles,
            opened: Rc::default(),
        })
    });
    ui.settle();
    ui.frame();
    ui
}

#[gpui_kit::test]
fn tiles_are_84_by_92_and_8_apart_with_what_they_say(cx: &mut TestAppContext) {
    let mut ui = probe(cx, 4);
    let rail = ui.find("probe.rail");
    assert_eq!(rail.role, Role::List);
    assert_eq!(rail.label.as_ref(), "7 files touched");
    assert_eq!(rail.value.as_deref(), Some("7"));
    let first = ui.find("probe.tile0");
    assert_eq!(first.role, Role::Button);
    assert_eq!(first.label.as_ref(), "Edited src/f0.rs");
    assert_eq!(first.value.as_deref(), Some("+1 -1"));
    assert_eq!(first.description.as_deref(), Some("Rust"));
    assert_eq!(first.command.as_deref(), Some("tool.detail"));
    assert_eq!(
        (first.bounds.width, first.bounds.height),
        (FILE_TILE.0.as_f32(), FILE_TILE.1.as_f32())
    );
    let second = ui.find("probe.tile1").bounds;
    assert_eq!(
        second.x - (first.bounds.x + first.bounds.width),
        FILE_RAIL_GAP.as_f32()
    );
    // Loading: busy, said in its description.
    let loading = ui.find("probe.tile1");
    assert!(loading.states.busy);
    assert_eq!(
        loading.description.as_deref(),
        Some("Rust, Loading preview")
    );
    // A placeholder says why.
    let image = ui.find("probe.tile2");
    assert!(!image.states.busy);
    assert_eq!(image.description.as_deref(), Some("Rust, Image"));
    assert_eq!(image.value.as_deref(), Some("no changes"));
    let more = ui.find("probe.more");
    assert_eq!(more.role, Role::Button);
    assert_eq!(more.label.as_ref(), "Show 3 more files");
    assert_eq!(more.command.as_deref(), Some("tools.files"));
}

#[gpui_kit::test]
fn the_pointer_washes_presses_and_opens_a_tile(cx: &mut TestAppContext) {
    let mut ui = probe(cx, 2);
    let rest = ui.fill_at("probe.tile0");
    ui.hover("probe.tile0");
    ui.advance(std::time::Duration::from_millis(300));
    let tile = ui.find("probe.tile0");
    assert!(tile.states.hovered);
    let hovered = ui.fill_at("probe.tile0");
    assert_ne!(rest, hovered, "the hover wash shows");
    ui.mouse_down("probe.tile0", gpui_kit::MouseButton::Left);
    assert!(ui.find("probe.tile0").states.pressed);
    ui.mouse_up("probe.tile0", gpui_kit::MouseButton::Left);
    ui.click("probe.more");
    let opened = ui.read(|probe, _| probe.opened.borrow().clone());
    assert_eq!(opened, ["tile0", "more"]);
}

#[gpui_kit::test]
fn the_keyboard_rings_a_tile_and_opens_it(cx: &mut TestAppContext) {
    let mut ui = probe(cx, 2);
    ui.press("tab");
    let tile = ui.find("probe.tile0");
    assert!(tile.states.focused && tile.states.focus_visible);
    ui.press("enter");
    ui.press("tab");
    assert!(ui.find("probe.tile1").states.focus_visible);
    ui.press("space");
    let opened = ui.read(|probe, _| probe.opened.borrow().clone());
    assert_eq!(opened, ["tile0", "tile1"]);
}

#[gpui_kit::test]
fn a_rail_wider_than_its_column_scrolls_sideways_only(cx: &mut TestAppContext) {
    // Four tiles and "N more": 5 by 84 and 4 gaps of 8, wider than 400.
    let mut ui = probe(cx, 4);
    let start = ui.find("probe.tile0").bounds.x;
    // A vertical turn of the wheel leaves the rail where it is.
    ui.scroll("probe.rail", point(px(0.), px(-200.)));
    ui.frame();
    assert_eq!(ui.find("probe.tile0").bounds.x, start);
    // A sideways one moves it.
    ui.scroll("probe.rail", point(px(-200.), px(0.)));
    ui.frame();
    assert!(ui.find("probe.tile0").bounds.x < start);
}

#[gpui_kit::test]
fn the_keyboard_reaching_a_tile_out_of_view_brings_it_in(cx: &mut TestAppContext) {
    let mut ui = probe(cx, 4);
    for _ in 0..5 {
        ui.press("tab");
    }
    assert!(ui.find("probe.more").states.focused);
    ui.frame();
    ui.frame();
    let more = ui.find("probe.more").bounds;
    assert!(more.x + more.width <= 40. + COLUMN + 0.5, "{more:?}");
}
