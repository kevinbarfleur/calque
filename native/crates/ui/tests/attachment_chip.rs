//! Attachment chips and the composer's drop ring, driven as a person drives
//! them: the pointer on a chip and on its cross, files from the file
//! manager dragged over one of two cards and dropped (F-081).

use gpui_kit::component::input::TextareaState;
use gpui_kit::prelude::*;
use gpui_kit::{App, Context, Entity, IntoElement, Render, TestAppContext, Window, div, px};
use std::cell::RefCell;
use std::path::PathBuf;
use std::rc::Rc;
use std::time::Duration;
use ui::attachment_chip::MISSING;
use ui::automation::{Node, Role};
use ui::composer_card;
use ui::metrics::{COMPOSER_DROP_RING, COMPOSER_DROP_RING_GAP, COMPOSER_RADIUS};
use ui::testkit::{Harness, Options};
use ui::{
    ActiveTheme as _, AttachmentChip, AttachmentStrip, ChipKind, ComposerCard, ComposerCardState,
};

/// What the probe heard.
#[derive(Default)]
struct Heard {
    opened: Vec<&'static str>,
    removed: Vec<&'static str>,
    dropped: Vec<(&'static str, Vec<PathBuf>)>,
}

/// Two composer cards side by side; the first holds three chips.
struct Probe {
    texts: [Entity<TextareaState>; 2],
    states: [ComposerCardState; 2],
    heard: Rc<RefCell<Heard>>,
    missing: bool,
}

const CARDS: [&str; 2] = ["probe.left", "probe.right"];

impl Probe {
    fn chips(&self) -> AttachmentStrip {
        let chip = |marker: &'static str, name: &str, position: usize, kind: ChipKind| {
            let (opened, removed) = (self.heard.clone(), self.heard.clone());
            let key = marker.trim_matches(['[', ']']).replace(' ', "_");
            AttachmentChip::new(
                format!("probe.chips.{key}"),
                marker,
                name.to_string(),
                format!("C:/work/{name}"),
                position,
            )
            .kind(kind)
            .commands("attachment.open", "attachment.remove")
            .on_open(move |_, _, _| opened.borrow_mut().opened.push(marker))
            .on_remove(move |_, _, _| removed.borrow_mut().removed.push(marker))
        };
        AttachmentStrip::new("probe.chips")
            .chip(chip(
                "[image 1]",
                "shot.png",
                1,
                ChipKind::Image(PathBuf::from("C:/work/shot.png")),
            ))
            .chip(chip("[file 1]", "notes.md", 2, ChipKind::File).missing(self.missing))
            .chip(chip("[file 2]", "src", 3, ChipKind::Folder))
    }
}

impl Render for Probe {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let mut row = div().flex().gap(px(40.));
        for (index, id) in CARDS.into_iter().enumerate() {
            let heard = self.heard.clone();
            let mut card = ComposerCard::new(id, "Composer", &self.states[index])
                .text(
                    &self.texts[index],
                    Node::new(format!("{id}.input"), Role::TextField, "Message"),
                )
                .on_drop_paths(move |paths, _, _| {
                    heard.borrow_mut().dropped.push((id, paths.to_vec()));
                });
            if index == 0 {
                card = card.above(self.chips());
            }
            row = row.child(div().w(px(380.)).child(card));
        }
        div()
            .size_full()
            .p(px(40.))
            .bg(cx.theme().colors.surface)
            .child(row)
    }
}

fn probe(cx: &TestAppContext) -> Harness<Probe> {
    let mut ui = Harness::mount(cx, Options::new(960., 480.), |window, cx| {
        let text = |window: &mut Window, cx: &mut App| {
            cx.new(|cx| TextareaState::new(window, cx).auto_grow(1, composer_card::MAX_LINES))
        };
        let texts = [text(window, cx), text(window, cx)];
        cx.new(|_| Probe {
            texts,
            states: [ComposerCardState::new(), ComposerCardState::new()],
            heard: Rc::default(),
            missing: false,
        })
    });
    ui.frame();
    ui.frame();
    ui
}

fn heard<R>(ui: &mut Harness<Probe>, read: impl FnOnce(&Heard) -> R) -> R {
    ui.read(|probe, _| read(&probe.heard.borrow()))
}

fn files() -> Vec<PathBuf> {
    vec![
        PathBuf::from("C:/work/a.png"),
        PathBuf::from("C:/work/b.txt"),
    ]
}

/// The ring's quad around `card`: a border as wide as the ring, as far
/// outside the card as the ring's gap and width.
fn ring(ui: &mut Harness<Probe>, card: &str) -> Option<(f32, gpui_kit::Hsla)> {
    let bounds = ui.find(card).bounds;
    let offset = (COMPOSER_DROP_RING_GAP + COMPOSER_DROP_RING).as_f32();
    ui.paint().into_iter().find_map(|paint| {
        let around = (paint.bounds.x - (bounds.x - offset)).abs() < 0.6
            && (paint.bounds.width - (bounds.width + offset * 2.)).abs() < 0.6
            && (paint.border_widths[0] - COMPOSER_DROP_RING.as_f32()).abs() < 0.01;
        around.then_some((paint.corner_radii[0], paint.border_color))
    })
}

#[gpui_kit::test]
fn a_chip_shows_its_marker_its_name_and_a_cross_named_by_its_place(cx: &mut TestAppContext) {
    let mut ui = probe(cx);
    let strip = ui.find("probe.chips");
    assert_eq!(
        (strip.role, strip.label.as_ref()),
        (Role::List, "Attachments")
    );
    let image = ui.find("probe.chips.image_1");
    assert_eq!(image.role, Role::Button);
    assert_eq!(image.label.as_ref(), "[image 1] shot.png");
    assert_eq!(image.value.as_deref(), Some("C:/work/shot.png"));
    assert_eq!(image.command.as_deref(), Some("attachment.open"));
    let remove = ui.find("probe.chips.file_1.remove");
    assert_eq!(remove.role, Role::IconButton);
    assert_eq!(remove.label.as_ref(), "Remove attachment 2");
    assert_eq!(remove.command.as_deref(), Some("attachment.remove"));
    assert_eq!(
        ui.find("probe.chips.file_2.remove").label.as_ref(),
        "Remove attachment 3"
    );
    // The strip sits above the text, inside the card.
    let card = ui.find(CARDS[0]).bounds;
    let input = ui.find("probe.left.input").bounds;
    assert!(strip.bounds.y >= card.y && strip.bounds.y + strip.bounds.height <= input.y);
}

#[gpui_kit::test]
fn an_image_chip_is_rounded_7_and_a_file_chip_is_a_pill(cx: &mut TestAppContext) {
    let mut ui = probe(cx);
    // The corners of the filled quads drawn over the whole chip.
    let radii = |ui: &mut Harness<Probe>, id: &str| -> Vec<f32> {
        let bounds = ui.find(id).bounds;
        ui.paint()
            .into_iter()
            .filter(|paint| {
                paint.fill.is_some_and(|fill| fill.a > 0.)
                    && (paint.bounds.x - bounds.x).abs() < 0.6
                    && (paint.bounds.width - bounds.width).abs() < 0.6
                    && (paint.bounds.height - bounds.height).abs() < 0.6
            })
            .map(|paint| paint.corner_radii[0])
            .collect()
    };
    ui.hover("probe.chips.image_1");
    ui.advance(Duration::from_millis(400));
    let image = radii(&mut ui, "probe.chips.image_1");
    assert!(image.contains(&7.), "{image:?}");
    ui.hover("probe.chips.file_1");
    ui.advance(Duration::from_millis(400));
    let file = radii(&mut ui, "probe.chips.file_1");
    let height = ui.find("probe.chips.file_1").bounds.height;
    assert!(
        file.iter().any(|radius| *radius >= height / 2. - 0.5),
        "a pill: {file:?} for {height}"
    );
}
#[gpui_kit::test]
fn a_click_opens_the_chip_and_its_cross_only_removes(cx: &mut TestAppContext) {
    let mut ui = probe(cx);
    ui.hover("probe.chips.image_1");
    assert!(ui.find("probe.chips.image_1").states.hovered);
    ui.click("probe.chips.image_1");
    assert_eq!(heard(&mut ui, |heard| heard.opened.clone()), ["[image 1]"]);

    ui.hover("probe.chips.file_1.remove");
    let remove = ui.find("probe.chips.file_1.remove");
    assert!(remove.states.hovered);
    ui.click("probe.chips.file_1.remove");
    assert_eq!(heard(&mut ui, |heard| heard.removed.clone()), ["[file 1]"]);
    // The chip under the cross did not open as well.
    assert_eq!(heard(&mut ui, |heard| heard.opened.len()), 1);
}

#[gpui_kit::test]
fn a_missing_file_says_so(cx: &mut TestAppContext) {
    let mut ui = probe(cx);
    assert_eq!(ui.find("probe.chips.file_1").description, None);
    ui.update(|probe, _, cx| {
        probe.missing = true;
        cx.notify();
    });
    let chip = ui.find("probe.chips.file_1");
    assert_eq!(chip.description.as_deref(), Some(MISSING));
    // It still opens, to report the loss, and still removes.
    ui.click("probe.chips.file_1");
    ui.click("probe.chips.file_1.remove");
    assert_eq!(heard(&mut ui, |heard| heard.opened.clone()), ["[file 1]"]);
    assert_eq!(heard(&mut ui, |heard| heard.removed.clone()), ["[file 1]"]);
}

#[gpui_kit::test]
fn files_dragged_over_one_card_ring_it_alone_and_fade_in(cx: &mut TestAppContext) {
    let mut ui = probe(cx);
    assert!(ring(&mut ui, CARDS[0]).is_none(), "no ring at rest");

    ui.drag_files_over(CARDS[1], &files());
    let dropping =
        |ui: &mut Harness<Probe>, index: usize| ui.read(|probe, _| probe.states[index].dropping());
    assert!(dropping(&mut ui, 1));
    assert!(!dropping(&mut ui, 0), "only the card under the pointer");
    assert_eq!(ui.find(CARDS[1]).value.as_deref(), Some("dropping"));
    assert_eq!(ui.find(CARDS[0]).value, None);
    assert_eq!(
        ui.read(|probe, _| probe.states[1].control_state()["dropping"].clone()),
        serde_json::json!(true)
    );

    // The ring fades in over 120 ms, 1.5 px wide, 1.5 px outside the card,
    // in the secondary text colour.
    ui.advance(Duration::from_millis(40));
    let colors = ui.cx().update(|cx| cx.theme().colors);
    let (radius, early) = ring(&mut ui, CARDS[1]).expect("the ring shows");
    assert!(
        early.a > 0.05 && early.a < colors.text_secondary.a - 0.05,
        "partway: {}",
        early.a
    );
    let offset = (COMPOSER_DROP_RING_GAP + COMPOSER_DROP_RING).as_f32();
    assert!((radius - (COMPOSER_RADIUS.as_f32() + offset)).abs() < 0.01);
    ui.advance(Duration::from_millis(200));
    let (_, full) = ring(&mut ui, CARDS[1]).unwrap();
    assert!((full.a - colors.text_secondary.a).abs() < 0.02);
    assert!(ring(&mut ui, CARDS[0]).is_none());

    // Moving over the other card moves the ring with the pointer.
    ui.drag_files_to(CARDS[0]);
    assert!(dropping(&mut ui, 0) && !dropping(&mut ui, 1));

    // Leaving the window takes it away, fading.
    ui.files_leave();
    assert!(!dropping(&mut ui, 0));
    ui.advance(Duration::from_millis(300));
    assert!(ring(&mut ui, CARDS[0]).is_none());
    assert!(heard(&mut ui, |heard| heard.dropped.is_empty()));
}

#[gpui_kit::test]
fn files_dropped_on_a_card_reach_it_alone(cx: &mut TestAppContext) {
    let mut ui = probe(cx);
    ui.drop_files(CARDS[0], &files());
    assert_eq!(
        heard(&mut ui, |heard| heard.dropped.clone()),
        [(CARDS[0], files())]
    );
    assert!(!ui.read(|probe, _| probe.states[0].dropping()));
    // A drop beside the cards reaches neither.
    ui.drop_files(gpui_kit::point(px(20.), px(20.)), &files());
    assert_eq!(heard(&mut ui, |heard| heard.dropped.len()), 1);
}
