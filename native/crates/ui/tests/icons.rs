//! The icon pipeline and the glyph atoms, as painted.
//!
//! Glyph documents are rasterised with the toolkit's own SVG renderer, the
//! one the window uses, at several display scales, and their lines measured
//! in pixels. Marks drawn as fills are read from the painted frame.

use gpui_kit::assets::AllAssets;
use gpui_kit::prelude::*;
use gpui_kit::{
    AnyElement, AssetSource as _, Context, IntoElement, Pixels, Render, SvgRenderer,
    TestAppContext, Window, div, px,
};
use std::sync::Arc;
use ui::automation::{Node, Role};
use ui::glyphs::{CheckDisc, CountBadge, Dot, DotKind, check, pie, stop};
use ui::icon::{
    Face, GRID, Glyph, IconButton, IconButtonVariant, IconName, Symbol, document, redrawn,
};
use ui::testkit::{Harness, Options, Paint, same_color};
use ui::tokens::{dot, glyph, stroke};
use ui::{ActiveTheme as _, Automation as _, Colors, Scheme};

const SCALES: [f32; 4] = [1., 1.25, 1.5, 2.];
const SIZES: [Pixels; 5] = [glyph::XS, glyph::SM, glyph::MD, glyph::LG, glyph::XL];

/// An alpha mask, as the renderer draws it: twice the device size.
struct Mask {
    width: usize,
    height: usize,
    alpha: Vec<u8>,
    /// Mask pixels per logical pixel.
    density: f32,
}

impl Mask {
    fn of(document: &[u8], scale: f32) -> Self {
        let renderer = SvgRenderer::new(Arc::new(AllAssets));
        let image = renderer
            .render_single_frame(document, scale)
            .expect("the document renders");
        let size = image.size(0);
        let pixels = image.as_bytes(0).expect("one frame");
        Self {
            width: size.width.0 as usize,
            height: size.height.0 as usize,
            alpha: pixels
                .as_chunks::<4>()
                .0
                .iter()
                .map(|pixel| pixel[3])
                .collect(),
            density: scale * 2.,
        }
    }

    fn at(&self, x: usize, y: usize) -> f32 {
        self.alpha[y * self.width + x] as f32 / 255.
    }

    /// The alpha at a point given in fractions of the mask.
    fn sample(&self, x: f32, y: f32) -> f32 {
        let column = ((x * self.width as f32) as usize).min(self.width - 1);
        let row = ((y * self.height as f32) as usize).min(self.height - 1);
        self.at(column, row)
    }

    /// The ink down the middle column, in logical pixels: the width of a
    /// horizontal line crossing it.
    fn ink_down_the_middle(&self) -> f32 {
        let column = self.width / 2;
        let coverage: f32 = (0..self.height).map(|row| self.at(column, row)).sum();
        coverage / self.density
    }
}

fn close(a: f32, b: f32, tolerance: f32) -> bool {
    (a - b).abs() <= tolerance
}

/// The renderer resolves an edge's coverage in quarters of a mask pixel, so
/// a measured width may be off by up to that much, plus rounding.
const COVERAGE_STEP: f32 = 0.3;

#[test]
fn a_line_keeps_its_pixel_width_at_every_size_and_scale() {
    for line in [
        stroke::COMPOSER_GLYPH,
        stroke::CHIP_GLYPH,
        stroke::GLYPH,
        stroke::CHECK,
    ] {
        for scale in SCALES {
            let mut widths = Vec::new();
            for size in SIZES {
                let bytes = document(IconName::Minus, Glyph::new(size, line)).unwrap();
                let mask = Mask::of(&bytes, scale);
                // Rasterised for this scale: the mask is the device size, twice over.
                let device = (size.as_f32() * scale * 2.) as usize;
                assert_eq!((mask.width, mask.height), (device, device));
                let measured = mask.ink_down_the_middle();
                let step = COVERAGE_STEP / mask.density;
                assert!(
                    close(measured, line.as_f32(), step),
                    "{line:?} at {size:?} and {scale}x measured {measured}"
                );
                widths.push((measured, step));
            }
            // The same line at every size, not 2 units that grow with the glyph.
            let (least, most) = widths.iter().fold((f32::MAX, 0f32), |(low, high), (w, _)| {
                (low.min(*w), high.max(*w))
            });
            assert!(
                most - least <= widths[0].1,
                "{line:?} at {scale}x: {widths:?}"
            );
        }
    }
}

impl Mask {
    /// The ink along the middle row, in logical pixels: the width of a
    /// vertical line crossing it.
    fn ink_across_the_middle(&self) -> f32 {
        let row = self.height / 2;
        let coverage: f32 = (0..self.width).map(|column| self.at(column, row)).sum();
        coverage / self.density
    }

    /// The lowest row with ink in the columns between two fractions of the
    /// mask's width, in logical pixels from the top.
    fn lowest_ink(&self, from: f32, to: f32) -> f32 {
        let columns = (from * self.width as f32) as usize..(to * self.width as f32) as usize;
        let row = (0..self.height)
            .rev()
            .find(|row| columns.clone().any(|column| self.at(column, *row) > 0.25))
            .expect("the columns have ink");
        (row + 1) as f32 / self.density
    }
}

/// The uses the chat bubble is drawn at: a pane tab or an "ask" action at
/// 13, a row at 14, a control at 16.
const BUBBLE_USES: [Glyph; 3] = [Glyph::HEADER, Glyph::ROW, Glyph::CONTROL];

#[test]
fn the_reviewed_set_is_the_chat_bubble() {
    // Each redrawn glyph has its measurements below; a new one adds its own.
    let names: Vec<IconName> = redrawn::names().collect();
    assert_eq!(names, [IconName::MessageSquare]);
    assert_eq!(Symbol::Chat.icon(), Some(IconName::MessageSquare));
}

#[test]
fn the_chat_bubble_keeps_the_use_line_at_every_size_and_scale() {
    for use_ in BUBBLE_USES {
        for scale in SCALES {
            let bytes = document(IconName::MessageSquare, use_).unwrap();
            let mask = Mask::of(&bytes, scale);
            let device = (use_.size.as_f32() * scale * 2.) as usize;
            assert_eq!((mask.width, mask.height), (device, device));
            let step = COVERAGE_STEP / mask.density;
            // The middle column crosses the top and bottom of the body, the
            // middle row its two sides: two lines each, nothing else.
            for (axis, ink) in [
                ("column", mask.ink_down_the_middle()),
                ("row", mask.ink_across_the_middle()),
            ] {
                assert!(
                    close(ink / 2., use_.line.as_f32(), step),
                    "{axis} at {use_:?} and {scale}x measured {ink}"
                );
            }
        }
    }
}

#[test]
fn the_chat_bubble_tail_reads_at_a_pane_tab_size() {
    // How far the tail drops below the body: the lowest ink at the left,
    // where the tail is, against the lowest ink down the middle.
    let drop = |bytes: &[u8], scale: f32| {
        let mask = Mask::of(bytes, scale);
        mask.lowest_ink(0., 0.3) - mask.lowest_ink(0.45, 0.55)
    };
    for use_ in BUBBLE_USES {
        for scale in SCALES {
            let ours = document(IconName::MessageSquare, use_).unwrap();
            let bundled = redrawn::bundled(IconName::MessageSquare, use_).unwrap();
            // 4.5 units: 2.4 px at 13. The bundled 3 units are 1.6 px there,
            // which reads as the box's corner rather than a tail.
            let expected = 4.5 * use_.size.as_f32() / GRID;
            let tolerance = 1. / (scale * 2.);
            let (ours, bundled) = (drop(&ours, scale), drop(&bundled, scale));
            assert!(
                close(ours, expected, tolerance),
                "{use_:?} at {scale}x: {ours} for {expected}"
            );
            assert!(ours >= 2., "{use_:?} at {scale}x: {ours}");
            if use_.size.as_f32() <= glyph::MD.as_f32() {
                assert!(bundled < 2., "{use_:?} at {scale}x: bundled {bundled}");
            }
        }
    }
}

#[test]
fn the_bundled_stroke_alone_drifts_with_the_size() {
    // What the pipeline replaces: 2 units are 1.0 px at 12 and 1.5 px at 18.
    let source = AllAssets
        .load(&IconName::Minus.path())
        .unwrap()
        .expect("the bundled file");
    let at = |size: f32| Mask::of(&source, size / 24.).ink_down_the_middle() * size / 24.;
    assert!(close(at(12.), 1.0, 0.06), "{}", at(12.));
    assert!(close(at(18.), 1.5, 0.06), "{}", at(18.));
    let ours = |size: Pixels| {
        let bytes = document(IconName::Minus, Glyph::CONTROL.at(size)).unwrap();
        Mask::of(&bytes, 1.).ink_down_the_middle()
    };
    assert!(close(ours(glyph::XS), ours(glyph::XL), 0.06));
}

#[test]
fn the_disc_check_is_heavier_than_a_control_glyph() {
    // The check inside a selection disc: 3 units at 12 px, a 1.5 px line.
    let check = document(IconName::Check, Glyph::DISC_CHECK).unwrap();
    let text = String::from_utf8(check.to_vec()).unwrap();
    assert!(text.contains(" stroke-width=\"3\""), "{text}");
    let control = document(IconName::Check, Glyph::CONTROL.at(glyph::XS)).unwrap();
    let ink = |bytes: &[u8]| -> f32 {
        let mask = Mask::of(bytes, 2.);
        mask.alpha.iter().map(|alpha| *alpha as f32 / 255.).sum()
    };
    assert!(ink(&check) > ink(&control) * 1.05);
}

#[test]
fn the_effort_pie_fills_the_chosen_levels_and_keeps_its_gaps() {
    let (levels, chosen) = (4, 2);
    let bytes = pie::document(levels, chosen, px(7.5));
    // A large scale, so a sample lands well inside a sector or a gap.
    let mask = Mask::of(bytes.as_bytes(), 8.);
    for sector in pie::sectors(levels, chosen) {
        let middle = (sector.start + sector.end) / 2.;
        let inside = (
            sector.apex.0 + 0.6 * sector.radius * middle.sin(),
            sector.apex.1 - 0.6 * sector.radius * middle.cos(),
        );
        let alpha = mask.sample(inside.0 / pie::GRID, inside.1 / pie::GRID);
        let expected = if sector.filled { 1. } else { pie::UNFILLED };
        assert!(close(alpha, expected, 0.03), "{sector:?}: {alpha}");
        // Halfway out along the boundary after this sector lies the gap.
        let gap = (
            pie::GRID / 2. + 2.5 * sector.end.sin(),
            pie::GRID / 2. - 2.5 * sector.end.cos(),
        );
        let alpha = mask.sample(gap.0 / pie::GRID, gap.1 / pie::GRID);
        assert!(alpha < 0.05, "gap after {sector:?}: {alpha}");
    }
}

/// A view that draws what its closure builds, on the surface colour.
struct Scene {
    build: Box<dyn Fn() -> AnyElement>,
}

impl Render for Scene {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        div()
            .size_full()
            .p(px(20.))
            .flex()
            .items_start()
            .gap(px(12.))
            .bg(cx.theme().colors.surface)
            .child((self.build)())
    }
}

fn scene(cx: &TestAppContext, build: impl Fn() -> AnyElement + 'static) -> Harness<Scene> {
    Harness::mount(cx, Options::new(400., 300.), |_, cx| {
        cx.new(|_| Scene {
            build: Box::new(build),
        })
    })
}

fn set_scale(ui: &mut Harness<Scene>, scale: f32) {
    ui.update(|_, window, _| window.set_scale_factor(scale));
}

/// A mark wrapped in a node, so its bounds can be read.
fn probe(id: &'static str, mark: impl IntoElement) -> AnyElement {
    div()
        .flex_none()
        .child(mark)
        .automation(Node::new(id, Role::Text, id))
        .into_any_element()
}

fn colors(ui: &mut Harness<Scene>) -> Colors {
    ui.read(|_, cx| cx.theme().colors)
}

fn on_device_pixels(value: f32, scale: f32) -> bool {
    close(value * scale, (value * scale).round(), 0.01)
}

/// The shapes filled with `color`. The toolkit paints a rounded quad as a
/// few clipped strips of one shape, so strips of one shape count once.
fn filled_with(paints: Vec<Paint>, color: gpui_kit::Hsla) -> Vec<Paint> {
    let mut shapes: Vec<Paint> = Vec::new();
    for paint in paints {
        let matches = paint.fill.is_some_and(|fill| same_color(fill, color, 0.01));
        if matches && !shapes.iter().any(|shape| shape.bounds == paint.bounds) {
            shapes.push(paint);
        }
    }
    shapes
}

/// A border width as the toolkit snaps it: whole device pixels, half
/// rounded down, never under one.
fn snapped(width: Pixels, scale: f32) -> f32 {
    let device = width.as_f32() * scale;
    let whole = if device.fract() == 0.5 {
        device.floor()
    } else {
        device.round()
    };
    whole.max(1.) / scale
}

#[gpui_kit::test]
fn a_glyph_lays_out_at_its_use_size_at_every_scale(cx: &mut TestAppContext) {
    let mut ui = scene(cx, || {
        div()
            .flex()
            .items_start()
            .child(probe(
                "chip",
                Glyph::CHIP.icon(IconName::Funnel, gpui_kit::Hsla::white()),
            ))
            .child(probe(
                "menu",
                Glyph::MENU.icon(IconName::ChevronDown, gpui_kit::Hsla::white()),
            ))
            .into_any_element()
    });
    for scale in SCALES {
        set_scale(&mut ui, scale);
        let tree = ui.frame();
        for (id, use_) in [("chip", Glyph::CHIP), ("menu", Glyph::MENU)] {
            let bounds = tree.expect(id).bounds;
            assert!(
                close(bounds.width, use_.size.as_f32(), 0.5),
                "{id} at {scale}x: {bounds:?}"
            );
            assert!(
                close(bounds.height, use_.size.as_f32(), 0.5),
                "{id} at {scale}x: {bounds:?}"
            );
        }
    }
}

fn stop_button() -> AnyElement {
    IconButton::new("composer.stop", Symbol::Stop, "Stop")
        .variant(IconButtonVariant::Solid)
        .into_any_element()
}

/// D-066: an outline square in the disc leaves its centre empty, which reads
/// as an unchecked box. This is the face the composer used.
#[gpui_kit::test]
fn an_outline_square_leaves_the_stop_disc_empty(cx: &mut TestAppContext) {
    let mut ui = scene(cx, || {
        IconButton::new("composer.stop", IconName::Square, "Stop")
            .variant(IconButtonVariant::Solid)
            .into_any_element()
    });
    let colors = colors(&mut ui);
    assert!(same_color(
        ui.fill_at("composer.stop"),
        colors.primary,
        0.01
    ));
    assert!(filled_with(ui.paint_within("composer.stop"), colors.primary_ink).is_empty());
}

#[gpui_kit::test]
fn stop_is_a_filled_square_on_device_pixels_at_every_scale(cx: &mut TestAppContext) {
    let mut ui = scene(cx, stop_button);
    let colors = colors(&mut ui);
    for scale in SCALES {
        set_scale(&mut ui, scale);
        let node = ui.find("composer.stop");
        assert_eq!((node.role, &*node.label), (Role::IconButton, "Stop"));
        assert!(
            same_color(ui.fill_at("composer.stop"), colors.primary_ink, 0.01),
            "{scale}x"
        );
        let squares = filled_with(ui.paint_within("composer.stop"), colors.primary_ink);
        assert_eq!(squares.len(), 1, "{scale}x: {squares:?}");
        let square = &squares[0];
        let bounds = &square.bounds;
        for edge in [
            bounds.x,
            bounds.y,
            bounds.x + bounds.width,
            bounds.y + bounds.height,
        ] {
            assert!(on_device_pixels(edge, scale), "{scale}x: {bounds:?}");
        }
        // Within one device pixel of 10 px, and of the disc's centre.
        let device = 1. / scale;
        assert!(
            close(bounds.width, stop::side().as_f32(), device),
            "{scale}x"
        );
        assert!(
            close(bounds.height, stop::side().as_f32(), device),
            "{scale}x"
        );
        let (inner, outer) = (bounds.center(), node.bounds.center());
        assert!(
            close(inner.x.as_f32(), outer.x.as_f32(), device),
            "{scale}x"
        );
        assert!(
            close(inner.y.as_f32(), outer.y.as_f32(), device),
            "{scale}x"
        );
        // Its strips carry the rounded corners.
        let corners = ui
            .paint_within("composer.stop")
            .into_iter()
            .filter(|paint| paint.bounds == square.bounds)
            .flat_map(|paint| paint.corner_radii)
            .fold(0f32, f32::max);
        assert_eq!(corners, stop::CORNER.as_f32(), "{scale}x");
    }
}

#[gpui_kit::test]
fn an_unavailable_send_is_a_quiet_plate_not_a_faded_disc(cx: &mut TestAppContext) {
    let mut ui = scene(cx, || {
        div()
            .flex()
            .gap(px(12.))
            .child(
                IconButton::new("send.off", Symbol::Send, "Send")
                    .variant(IconButtonVariant::Solid)
                    .disabled(true),
            )
            .child(
                IconButton::new("send.on", Symbol::Send, "Send").variant(IconButtonVariant::Solid),
            )
            .into_any_element()
    });
    let colors = colors(&mut ui);
    let disc = |ui: &mut Harness<Scene>, id: &str| {
        let area = ui.find(id).bounds;
        ui.paint_within(id)
            .into_iter()
            .find(|paint| paint.bounds == area)
            .and_then(|paint| paint.fill)
            .expect("the disc is painted")
    };
    let off = ui.find("send.off");
    assert!(off.states.disabled);
    assert_eq!(off.label, "Send");
    let quiet = disc(&mut ui, "send.off");
    assert!(
        same_color(quiet, colors.wash(colors.state.plate), 0.01),
        "{quiet:?}"
    );
    // The pointer changes nothing on an unavailable control.
    ui.hover("send.off");
    assert!(same_color(disc(&mut ui, "send.off"), quiet, 0.01));
    assert!(same_color(disc(&mut ui, "send.on"), colors.primary, 0.01));
}

#[gpui_kit::test]
fn the_check_disc_is_a_ring_until_picked(cx: &mut TestAppContext) {
    let mut ui = scene(cx, || {
        div()
            .flex()
            .gap(px(12.))
            .child(probe("off", CheckDisc::new(false)))
            .child(probe("on", CheckDisc::new(true)))
            .into_any_element()
    });
    let colors = colors(&mut ui);
    for scale in [1., 2.] {
        set_scale(&mut ui, scale);
        // The disc's strips: the one with the border, and any fill among them.
        let disc = |ui: &mut Harness<Scene>, id: &str| {
            let area = ui.find(id).bounds;
            let strips: Vec<Paint> = ui
                .paint_within(id)
                .into_iter()
                .filter(|paint| paint.bounds == area)
                .collect();
            let edge = strips
                .iter()
                .find(|paint| paint.border_widths.iter().any(|width| *width > 0.))
                .cloned()
                .expect("the ring is painted");
            let fill = strips
                .iter()
                .filter_map(|paint| paint.fill)
                .find(|fill| fill.a > 0.);
            (edge, fill)
        };
        let (off, fill) = disc(&mut ui, "off");
        assert_eq!(off.bounds.width, check::disc().as_f32());
        assert!(same_color(
            off.border_color,
            colors.wash(colors.state.track),
            0.01
        ));
        // The check line, on whole device pixels: 1 at 1x, 1.5 at 2x.
        let width = snapped(stroke::CHECK, scale);
        assert!(
            off.border_widths
                .iter()
                .all(|edge| close(*edge, width, 0.001))
        );
        assert_eq!(fill, None);
        let (on, fill) = disc(&mut ui, "on");
        assert!(same_color(on.border_color, colors.primary, 0.01));
        assert!(same_color(
            fill.expect("a picked disc is filled"),
            colors.primary,
            0.01
        ));
    }
}

#[gpui_kit::test]
fn dots_take_their_hue_and_size(cx: &mut TestAppContext) {
    let mut ui = scene(cx, || {
        div()
            .flex()
            .gap(px(8.))
            .child(probe(
                "working",
                Dot::new(DotKind::Working).size(dot::SMALL),
            ))
            .child(probe("waiting", Dot::new(DotKind::Waiting)))
            .child(probe("unread", Dot::new(DotKind::Unread).size(dot::LARGE)))
            .child(probe("error", Dot::new(DotKind::Error)))
            .into_any_element()
    });
    let colors = colors(&mut ui);
    for (id, kind, size) in [
        ("working", DotKind::Working, dot::SMALL),
        ("waiting", DotKind::Waiting, dot::MEDIUM),
        ("unread", DotKind::Unread, dot::LARGE),
        ("error", DotKind::Error, dot::MEDIUM),
    ] {
        let paints = filled_with(ui.paint_within(id), kind.color(&colors));
        assert_eq!(paints.len(), 1, "{id}");
        assert_eq!(
            (paints[0].bounds.width, paints[0].bounds.height),
            (size.as_f32(), size.as_f32())
        );
    }
}

#[gpui_kit::test]
fn a_count_badge_grows_with_its_text_and_hides_at_zero(cx: &mut TestAppContext) {
    let mut ui = scene(cx, || {
        div()
            .flex()
            .items_start()
            .gap(px(8.))
            .child(probe("none", CountBadge::new(0)))
            .child(probe("one", CountBadge::new(3)))
            .child(probe("many", CountBadge::new(120)))
            .into_any_element()
    });
    let colors = colors(&mut ui);
    let plate = colors.wash(colors.state.track);
    assert!(filled_with(ui.paint_within("one"), plate).len() == 1);
    let tree = ui.frame();
    let (none, one, many) = (
        tree.expect("none").bounds,
        tree.expect("one").bounds,
        tree.expect("many").bounds,
    );
    assert_eq!((none.width, none.height), (0., 0.));
    assert_eq!(one.height, 18.);
    assert!(one.width >= 18.);
    assert!(many.width > one.width);
}

#[gpui_kit::test]
fn a_face_from_the_registry_is_drawn_in_a_glyph_slot(cx: &mut TestAppContext) {
    let mut ui = scene(cx, || {
        div()
            .flex()
            .child(probe(
                "stop",
                Glyph::CONTROL.face(Face::Stop, gpui_kit::Hsla::white()),
            ))
            .child(probe(
                "step",
                Glyph::ROW.face(Symbol::StepDone, gpui_kit::Hsla::white()),
            ))
            .into_any_element()
    });
    let tree = ui.frame();
    // The stop mark takes a control glyph's room, so swapping it for an icon moves nothing.
    assert_eq!(
        tree.expect("stop").bounds.width,
        Glyph::CONTROL.size.as_f32()
    );
    assert_eq!(tree.expect("step").bounds.width, Glyph::ROW.size.as_f32());
}

#[gpui_kit::test]
fn every_atom_paints_in_the_light_scheme_too(cx: &mut TestAppContext) {
    ui::testkit::init(cx, Scheme::Light);
    let mut ui = Harness::mount(
        cx,
        Options::new(400., 300.).scheme(Scheme::Light),
        |_, cx| {
            cx.new(|_| Scene {
                build: Box::new(|| {
                    div()
                        .flex()
                        .gap(px(8.))
                        .child(stop_button())
                        .child(CheckDisc::new(true))
                        .child(Dot::new(DotKind::Unread))
                        .into_any_element()
                }),
            })
        },
    );
    let colors = colors(&mut ui);
    assert_eq!(colors, Colors::light());
    let fills: Vec<_> = ui
        .paint()
        .into_iter()
        .filter_map(|paint| paint.fill)
        .collect();
    for color in [colors.primary_ink, colors.primary, colors.progress] {
        assert!(fills.iter().any(|fill| same_color(*fill, color, 0.01)));
    }
}
