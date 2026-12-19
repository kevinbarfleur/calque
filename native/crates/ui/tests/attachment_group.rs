//! Files in the transcript, driven as a person drives them: a gallery of
//! one image and one of several, cards at the end of the column, a tile
//! whose image cannot be read, the pointer and the keyboard on them
//! (F-105).

use gpui_kit::prelude::*;
use gpui_kit::{Context, IntoElement, Render, TestAppContext, Window, div, px};
use std::cell::RefCell;
use std::path::PathBuf;
use std::rc::Rc;
use ui::automation::Role;
use ui::metrics::{ATTACHMENT_GROUP_GAP, ATTACHMENT_TILE_MANY, ATTACHMENT_TILE_ONE};
use ui::testkit::{Harness, Options};
use ui::{ActiveTheme as _, AttachmentGroup, FileCard, ImageTile, TileSize};

/// A 4 by 2 image.
const WIDE: &[u8] = &[
    137, 80, 78, 71, 13, 10, 26, 10, 0, 0, 0, 13, 73, 72, 68, 82, 0, 0, 0, 4, 0, 0, 0, 2, 8, 2, 0,
    0, 0, 240, 202, 234, 52, 0, 0, 0, 16, 73, 68, 65, 84, 120, 156, 99, 56, 161, 161, 1, 71, 12,
    200, 28, 0, 118, 218, 8, 193, 244, 186, 253, 80, 0, 0, 0, 0, 73, 69, 78, 68, 174, 66, 96, 130,
];

const COLUMN: f32 = 720.;

fn folder(test: &str) -> PathBuf {
    let folder = std::env::temp_dir().join(format!("ui-group-{}-{test}", std::process::id()));
    std::fs::create_dir_all(&folder).unwrap();
    std::fs::write(folder.join("shot.png"), WIDE).unwrap();
    std::fs::write(folder.join("broken.png"), b"not an image").unwrap();
    folder
}

struct Probe {
    folder: PathBuf,
    opened: Rc<RefCell<Vec<String>>>,
}

impl Probe {
    fn tile(&self, key: &str, place: usize, file: &str, size: TileSize) -> ImageTile {
        let opened = self.opened.clone();
        let key = key.to_string();
        ImageTile::new(
            format!("probe.{key}"),
            place,
            file.to_string(),
            self.folder.join(file),
        )
        .size(size)
        .command("image.open")
        .on_open(move |_, _, _| opened.borrow_mut().push(key.clone()))
    }
}

impl Render for Probe {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let opened = self.opened.clone();
        let card = FileCard::new("probe.card", "report.pdf", "PDF", "C:/work/report.pdf")
            .command("file.open")
            .on_open(move |_, _, _| opened.borrow_mut().push("card".into()));
        div()
            .size_full()
            .p(px(40.))
            .bg(cx.theme().colors.surface)
            .child(
                div()
                    .w(px(COLUMN))
                    .flex()
                    .flex_col()
                    .child(AttachmentGroup::gallery(
                        "probe.one",
                        "Attachments",
                        vec![self.tile("alone", 1, "shot.png", TileSize::One)],
                    ))
                    .child(
                        AttachmentGroup::gallery(
                            "probe.many",
                            "Attachments",
                            (0..5)
                                .map(|index| {
                                    let file = if index == 4 { "broken.png" } else { "shot.png" };
                                    self.tile(
                                        &format!("many{index}"),
                                        index + 2,
                                        file,
                                        TileSize::Many,
                                    )
                                })
                                .collect(),
                        )
                        .end(true),
                    )
                    .child(
                        AttachmentGroup::cards("probe.cards", "Attachments", vec![card]).end(true),
                    ),
            )
    }
}

fn probe(cx: &TestAppContext, test: &str) -> Harness<Probe> {
    let folder = folder(test);
    let mut ui = Harness::mount(cx, Options::new(960., 900.), move |_, cx| {
        cx.new(|_| Probe {
            folder,
            opened: Rc::default(),
        })
    });
    ui.settle();
    ui.frame();
    ui
}

#[gpui_kit::test]
fn one_image_is_260_by_180_and_several_150_by_110_wrapping_7_apart(cx: &mut TestAppContext) {
    let mut ui = probe(cx, "sizes");
    let alone = ui.find("probe.alone");
    assert_eq!(alone.role, Role::Button);
    assert_eq!(alone.label.as_ref(), "View image 1 full screen");
    assert_eq!(alone.value.as_deref(), Some("shot.png"));
    assert_eq!(alone.command.as_deref(), Some("image.open"));
    let (width, height) = ATTACHMENT_TILE_ONE;
    assert_eq!(
        (alone.bounds.width, alone.bounds.height),
        (width.as_f32(), height.as_f32())
    );
    let (width, height) = ATTACHMENT_TILE_MANY;
    let first = ui.find("probe.many0").bounds;
    let second = ui.find("probe.many1").bounds;
    assert_eq!(
        (first.width, first.height),
        (width.as_f32(), height.as_f32())
    );
    assert_eq!(
        second.x - (first.x + first.width),
        ATTACHMENT_GROUP_GAP.as_f32()
    );
    // Five of 150 and four gaps of 7 do not fit 720: the row wraps, 7 apart.
    let last = ui.find("probe.many4").bounds;
    assert_eq!(
        last.y - (first.y + first.height),
        ATTACHMENT_GROUP_GAP.as_f32()
    );
    assert_eq!(ui.find("probe.many").role, Role::List);
}

#[gpui_kit::test]
fn the_person_s_files_stand_at_the_end_of_the_column(cx: &mut TestAppContext) {
    let mut ui = probe(cx, "end");
    let column_end = 40. + COLUMN;
    let alone = ui.find("probe.alone").bounds;
    assert_eq!(alone.x, 40., "the agent's files start the column");
    let first_row_end = ui.find("probe.many3").bounds;
    assert!(
        (first_row_end.x + first_row_end.width - column_end).abs() < 0.5,
        "{first_row_end:?} ends at {column_end}"
    );
    let card = ui.find("probe.card");
    assert!((card.bounds.x + card.bounds.width - column_end).abs() < 0.5);
    assert_eq!(card.label.as_ref(), "report.pdf");
    assert_eq!(card.description.as_deref(), Some("PDF"));
    assert_eq!(card.value.as_deref(), Some("C:/work/report.pdf"));
    assert!(card.bounds.width >= 220.);
}

#[gpui_kit::test]
fn a_tile_whose_image_cannot_be_read_says_so_and_keeps_its_box(cx: &mut TestAppContext) {
    let mut ui = probe(cx, "broken");
    let broken = ui.find("probe.many4");
    assert_eq!(broken.description.as_deref(), Some("Preview unavailable"));
    assert!(!broken.states.busy);
    let (width, height) = ATTACHMENT_TILE_MANY;
    assert_eq!(
        (broken.bounds.width, broken.bounds.height),
        (width.as_f32(), height.as_f32())
    );
    assert!(!ui.find("probe.many0").states.busy, "read");
}

#[gpui_kit::test]
fn a_click_or_the_keyboard_opens_a_tile_and_a_card(cx: &mut TestAppContext) {
    let mut ui = probe(cx, "open");
    ui.hover("probe.many1");
    assert!(ui.find("probe.many1").states.hovered);
    ui.click("probe.many1");
    ui.click("probe.card");
    // The keyboard reaches a tile and runs it.
    ui.press("tab");
    let focused = ui
        .frame()
        .nodes
        .iter()
        .find(|node| node.states.focused)
        .map(|node| node.id.to_string());
    assert!(focused.is_some(), "a tab stop");
    ui.press("enter");
    let opened = ui.read(|probe, _| probe.opened.borrow().clone());
    assert_eq!(&opened[..2], ["many1", "card"]);
    assert_eq!(opened.len(), 3, "{opened:?} after {focused:?}");
}
