//! The image viewer driven as a person drives it: opened from a button, the
//! arrow keys page through three images, Escape and the veil close it and
//! the keyboard goes back to the button; an image that cannot be read says
//! so (F-104).

use gpui_kit::prelude::*;
use gpui_kit::{Context, IntoElement, Render, TestAppContext, Window, div, px};
use std::path::PathBuf;
use std::time::Duration;
use ui::automation::Role;
use ui::image_viewer::UNAVAILABLE;
use ui::metrics::VIEWER_INSET;
use ui::testkit::{Harness, Options};
use ui::{ActiveTheme as _, Button, ImageViewer, ViewerImage};

/// A 4 by 2 red image and a 2 by 4 blue one.
const WIDE: &[u8] = &[
    137, 80, 78, 71, 13, 10, 26, 10, 0, 0, 0, 13, 73, 72, 68, 82, 0, 0, 0, 4, 0, 0, 0, 2, 8, 2, 0,
    0, 0, 240, 202, 234, 52, 0, 0, 0, 16, 73, 68, 65, 84, 120, 156, 99, 56, 161, 161, 1, 71, 12,
    200, 28, 0, 118, 218, 8, 193, 244, 186, 253, 80, 0, 0, 0, 0, 73, 69, 78, 68, 174, 66, 96, 130,
];
const TALL: &[u8] = &[
    137, 80, 78, 71, 13, 10, 26, 10, 0, 0, 0, 13, 73, 72, 68, 82, 0, 0, 0, 2, 0, 0, 0, 4, 8, 2, 0,
    0, 0, 43, 141, 121, 110, 0, 0, 0, 16, 73, 68, 65, 84, 120, 156, 99, 208, 8, 56, 1, 68, 12, 216,
    40, 0, 135, 28, 10, 1, 132, 55, 78, 158, 0, 0, 0, 0, 73, 69, 78, 68, 174, 66, 96, 130,
];

const WIDTH: f32 = 960.;
const HEIGHT: f32 = 640.;

/// The three images, in a folder of their own: wide, tall, and one that is
/// not an image.
fn images(test: &str) -> Vec<ViewerImage> {
    let folder = std::env::temp_dir().join(format!("ui-viewer-{}-{test}", std::process::id()));
    std::fs::create_dir_all(&folder).unwrap();
    let write = |name: &str, bytes: &[u8]| -> PathBuf {
        let path = folder.join(name);
        std::fs::write(&path, bytes).unwrap();
        path
    };
    vec![
        ViewerImage::new(write("wide.png", WIDE), "wide.png"),
        ViewerImage::new(write("tall.png", TALL), "tall.png"),
        ViewerImage::new(write("broken.png", b"not an image"), "broken.png"),
    ]
}

struct Probe {
    images: Vec<ViewerImage>,
    open: Option<usize>,
    closes: usize,
}

impl Render for Probe {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let entity = cx.entity();
        let total = self.images.len();
        let mut viewer = ImageViewer::new("probe.viewer")
            .trigger("probe.open")
            .commands("image.close", "image.previous", "image.next");
        if let Some(index) = self.open {
            viewer = viewer.showing(self.images[index].clone(), index, total);
        }
        let (close, previous, next) = (entity.clone(), entity.clone(), entity.clone());
        let viewer = viewer
            .on_close(move |_, cx| {
                close.update(cx, |probe, cx| {
                    probe.open = None;
                    probe.closes += 1;
                    cx.notify();
                })
            })
            .on_previous(move |_, cx| {
                previous.update(cx, |probe, cx| {
                    probe.open = probe.open.map(|index| index.saturating_sub(1));
                    cx.notify();
                })
            })
            .on_next(move |_, cx| {
                next.update(cx, |probe, cx| {
                    probe.open = probe.open.map(|index| (index + 1).min(2));
                    cx.notify();
                })
            });
        let open = entity.clone();
        div()
            .size_full()
            .p(px(40.))
            .bg(cx.theme().colors.surface)
            .child(Button::new("probe.open", "Open").on_click(move |_, _, cx| {
                open.update(cx, |probe, cx| {
                    probe.open = Some(0);
                    cx.notify();
                })
            }))
            .child(viewer)
    }
}

fn probe(cx: &TestAppContext, test: &str) -> Harness<Probe> {
    let images = images(test);
    let mut ui = Harness::mount(cx, Options::new(WIDTH, HEIGHT), move |_, cx| {
        cx.new(|_| Probe {
            images,
            open: None,
            closes: 0,
        })
    });
    ui.frame();
    ui
}

fn opened(cx: &TestAppContext, test: &str) -> Harness<Probe> {
    let mut ui = probe(cx, test);
    ui.click("probe.open");
    ui.settle();
    ui.advance(Duration::from_millis(200));
    ui.frame();
    ui
}

fn index(ui: &mut Harness<Probe>) -> Option<usize> {
    ui.read(|probe, _| probe.open)
}

#[gpui_kit::test]
fn the_viewer_opens_over_the_window_on_the_image_contained(cx: &mut TestAppContext) {
    let mut ui = opened(cx, "opens");
    let viewer = ui.find("probe.viewer");
    assert_eq!(viewer.role, Role::Dialog);
    assert_eq!(viewer.label.as_ref(), "Image viewer");
    assert!(viewer.states.modal);
    let scrim = ui.find("probe.viewer.scrim").bounds;
    assert_eq!(
        (scrim.x, scrim.y, scrim.width, scrim.height),
        (0., 0., WIDTH, HEIGHT)
    );

    let image = ui.find("probe.viewer.image");
    assert_eq!(image.label.as_ref(), "Image 1 of 3");
    assert_eq!(image.value.as_deref(), Some("wide.png"));
    assert!(!image.states.busy, "read once settled");
    // 4 by 2, in a stage of the window less the insets: as wide as the
    // stage, half as high, centred.
    let (sides, _) = VIEWER_INSET;
    let room = WIDTH - sides.as_f32() * 2.;
    assert_eq!(image.bounds.width, room);
    assert_eq!(image.bounds.height, room / 2.);
    assert_eq!(image.bounds.x, sides.as_f32());
    assert_eq!(image.bounds.y, (HEIGHT - room / 2.) / 2.);
    assert_eq!(
        ui.find("probe.viewer.counter").label.as_ref(),
        "Image 1 of 3"
    );
    let close = ui.find("probe.viewer.close");
    assert_eq!(close.role, Role::IconButton);
    assert_eq!(close.command.as_deref(), Some("image.close"));
    let previous = ui.find("probe.viewer.previous");
    assert!(previous.states.disabled, "nothing before the first image");
    assert!(!ui.find("probe.viewer.next").states.disabled);
    assert!(
        ui.find("probe.viewer").states.focused
            || ui
                .frame()
                .nodes
                .iter()
                .any(|node| node.states.focused && node.id.starts_with("probe.viewer")),
        "the viewer holds the keyboard"
    );
}

#[gpui_kit::test]
fn the_arrows_page_through_the_set_and_stop_at_its_ends(cx: &mut TestAppContext) {
    let mut ui = opened(cx, "keys");
    ui.press("left");
    assert_eq!(index(&mut ui), Some(0), "nothing before the first");
    ui.press("right");
    ui.settle();
    ui.frame();
    assert_eq!(index(&mut ui), Some(1));
    let image = ui.find("probe.viewer.image");
    assert_eq!(image.label.as_ref(), "Image 2 of 3");
    // 2 by 4: as high as the stage, half as wide.
    let (_, ends) = VIEWER_INSET;
    let room = HEIGHT - ends.as_f32() * 2.;
    assert_eq!((image.bounds.width, image.bounds.height), (room / 2., room));
    ui.click("probe.viewer.next");
    ui.settle();
    ui.frame();
    assert_eq!(index(&mut ui), Some(2));
    assert!(ui.find("probe.viewer.next").states.disabled);
    ui.press("right");
    assert_eq!(index(&mut ui), Some(2), "nothing after the last");
    ui.click("probe.viewer.previous");
    assert_eq!(index(&mut ui), Some(1));
}

#[gpui_kit::test]
fn an_image_that_cannot_be_read_says_so_and_paging_goes_on(cx: &mut TestAppContext) {
    let mut ui = opened(cx, "broken");
    ui.press("right");
    ui.press("right");
    ui.settle();
    ui.frame();
    let image = ui.find("probe.viewer.image");
    assert_eq!(image.label.as_ref(), "Image 3 of 3");
    assert!(!image.states.busy);
    let description = image.description.clone().unwrap_or_default();
    assert!(description.starts_with(UNAVAILABLE), "{description}");
    // The stage keeps its whole box: nothing to contain.
    let (sides, ends) = VIEWER_INSET;
    assert_eq!(
        (image.bounds.width, image.bounds.height),
        (WIDTH - sides.as_f32() * 2., HEIGHT - ends.as_f32() * 2.)
    );
    ui.press("left");
    assert_eq!(index(&mut ui), Some(1));
}

#[gpui_kit::test]
fn escape_closes_and_the_keyboard_goes_back_to_the_button(cx: &mut TestAppContext) {
    let mut ui = opened(cx, "escape");
    ui.press("escape");
    ui.settle();
    let tree = ui.frame();
    assert!(!tree.contains("probe.viewer"), "no node while it leaves");
    assert_eq!(ui.read(|probe, _| probe.closes), 1);
    ui.advance(Duration::from_millis(200));
    ui.frame();
    assert!(ui.find("probe.open").states.focused, "back to its trigger");
}

#[gpui_kit::test]
fn a_press_on_the_veil_closes_and_one_on_the_image_does_not(cx: &mut TestAppContext) {
    let mut ui = opened(cx, "veil");
    ui.click("probe.viewer.image");
    assert_eq!(ui.read(|probe, _| probe.closes), 0);
    ui.click(gpui_kit::point(px(8.), px(HEIGHT - 8.)));
    assert_eq!(ui.read(|probe, _| probe.closes), 1);
}

#[gpui_kit::test]
fn the_viewer_fades_in_and_out_over_120_ms(cx: &mut TestAppContext) {
    let mut ui = probe(cx, "fade");
    let veil = |ui: &mut Harness<Probe>| {
        let scrim = ui.read(|_, cx| cx.theme().colors.viewer_scrim);
        ui.paint()
            .into_iter()
            .filter(|paint| paint.bounds.width == WIDTH && paint.bounds.height == HEIGHT)
            .filter_map(|paint| paint.fill)
            // The veil, not the ground under it.
            .filter(|fill| (fill.l - scrim.l).abs() < 0.01 && (fill.s - scrim.s).abs() < 0.01)
            .map(|fill| fill.a / scrim.a)
            .fold(0., f32::max)
    };
    ui.click("probe.open");
    ui.frame();
    let first = veil(&mut ui);
    assert!(first < 0.99, "fading in: {first}");
    ui.advance(Duration::from_millis(130));
    ui.frame();
    let open = veil(&mut ui);
    assert!(open > 0.99, "in after 120 ms: {open}");
    ui.press("escape");
    ui.advance(Duration::from_millis(60));
    ui.frame();
    let leaving = veil(&mut ui);
    assert!(leaving > 0. && leaving < 0.99, "fading out: {leaving}");
    ui.advance(Duration::from_millis(100));
    ui.frame();
    assert_eq!(veil(&mut ui), 0., "gone");
}
