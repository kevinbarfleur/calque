//! The loader: a faint ring with a comet of light running around it, shown
//! while something loads for a time nobody can tell.
//!
//! # Anatomy
//!
//! A square box, 20 px by default ([`loading::LOADER`]) and 14 or 16 inside
//! a control (ICO-15), drawn in the theme's loader ink ([`Colors::loader`],
//! the text colour) or, on a solid button, in its label colour
//! ([`Loader::ink`]):
//!
//! - the track, a ring of radius 0.38 and thickness 0.11 of the side, at 12%
//!   of the ink ([`strength::LOADER_TRACK`]);
//! - the comet, an arc trailing behind its head that fades to nothing along
//!   its length on a smoothstep, with a round head and a soft glow around the
//!   head peaking at 22% of the ink ([`strength::LOADER_GLOW`]).
//!
//! [`Colors::loader`]: crate::theme::Colors::loader
//!
//! The ring lands on whole device pixels, so the track and the comet share
//! one centre line at every scale.
//!
//! # States
//!
//! - Waiting: for its first 200 ms ([`delay::LOADER`]) the loader holds its
//!   box but draws nothing and has no automation node, so a quick load never
//!   flashes it. The reference then appears at once; ours fades in over
//!   120 ms ([`Appearance::loader`]).
//! - Running: the head turns 0.85 turn a second with a surge of half a radian
//!   at 0.42 Hz, and the tail breathes between 0.14 and 0.46 of a turn on the
//!   same beat (MOT-40, [`motion::comet`]), so the loader reads as working
//!   rather than stuck.
//! - Resting: off screen, in an inactive window, or where the caller says it
//!   cannot be seen, it draws its still pose (the head at twelve o'clock, the
//!   tail at 0.3 turn) and asks for no frame. Running again starts its cycle
//!   from the beginning.
//! - Reduced motion: the still pose, whose opacity breathes slowly between
//!   0.4 and 1. The breath is a fade, so it keeps going under reduced motion;
//!   it rests when unseen, like the comet. The reference has no such branch.
//! - Gone: the caller stops drawing the loader when loading ends, and it
//!   leaves at once. [`crate::LoadingRegion`] crossfades a placeholder to the
//!   content it stood for.
//!
//! # Automation
//!
//! Once shown: role status, label "Loading" or the caller's, busy. A script
//! that waits for loading to finish reads the busy state of the region around
//! it ([`crate::LoadingRegion`]), which is there from the first frame.

use crate::automation::{Automation as _, Node, Role};
use crate::interaction::child_id;
use crate::motion::comet::{HEAD_SPEED, SURGE, SURGE_RATE, TAIL_LEAD, TAIL_MEAN, TAIL_SWING};
use crate::motion::{self, Appearance, Effect, delay, duration, presence, repeat};
use crate::theme::ActiveTheme as _;
use crate::tokens::{loading, strength};
use gpui_kit::{
    App, BorderStyle, Bounds, Corners, Edges, ElementId, Hsla, IntoElement, ParentElement as _,
    Path, PathBuilder, Pixels, Point, RenderOnce, SharedString, Styled as _, Window, canvas, div,
    point, px, quad, size, transparent_black,
};
use std::cell::Cell;
use std::f64::consts::TAU;
use std::rc::Rc;
use std::time::Duration;

// The drawing, as shares of the box side (ICO-15, PRM-55). Its shares of the
// ink are tokens: `strength::LOADER_TRACK` and `strength::LOADER_GLOW`.

/// The ring's centre line, as a share of the box side.
const RING_RADIUS: f32 = 0.38;
/// The ring's thickness, as a share of the box side: twice the reference's
/// half-thickness of 0.055.
const RING_THICKNESS: f32 = 0.11;
/// How far the glow reaches from the head, in ring thicknesses. Ours: the
/// reference's Gaussian width cannot be read from the inventory.
const GLOW_REACH: f32 = 1.5;
/// Discs the glow is drawn with, one inside the other, which together fall
/// off like the reference's Gaussian.
const GLOW_DISCS: usize = 3;
/// Layers the comet is drawn with. Twelve keeps every step of the fade under
/// a tenth of the ink.
pub const COMET_LAYERS: usize = 12;

// The motion (MOT-40): its rates are in `motion::comet`, its periods
// (`LOADER_CYCLE`, after which it repeats exactly, and the reduced-motion
// `LOADER_BREATH`) in `motion::duration`, and the breath's floor is
// `strength::LOADER_BREATH_FLOOR`.

/// The loader. See the module documentation.
#[derive(IntoElement)]
pub struct Loader {
    id: SharedString,
    label: SharedString,
    size: Pixels,
    visible: bool,
    ink: Option<Hsla>,
}

impl Loader {
    /// `id` is the automation id, a dotted path derived from data. The
    /// loader shows while it is drawn: draw it only while something loads.
    pub fn new(id: impl Into<SharedString>) -> Self {
        Self {
            id: id.into(),
            label: "Loading".into(),
            size: loading::LOADER,
            visible: true,
            ink: None,
        }
    }

    /// The colour it is drawn in, such as the label colour of the solid
    /// button it sits in, where the theme's loader ink would match the fill.
    pub fn ink(mut self, ink: Hsla) -> Self {
        self.ink = Some(ink);
        self
    }

    /// Names what loads, such as "Loading chats".
    pub fn label(mut self, label: impl Into<SharedString>) -> Self {
        self.label = label.into();
        self
    }

    /// The side of its box, such as a glyph size inside a button.
    pub fn size(mut self, size: Pixels) -> Self {
        self.size = size;
        self
    }

    /// Whether the caller knows it can be seen, such as a row inside the
    /// visible range of a list. A loader also rests on its own when it is
    /// scrolled out of view.
    pub fn visible(mut self, visible: bool) -> Self {
        self.visible = visible;
        self
    }
}

impl RenderOnce for Loader {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let id = ElementId::Name(self.id.clone());
        let holder = div().flex_none().size(self.size);
        let Some(opacity) = reveal(&id, window, cx) else {
            return holder.into_any_element();
        };

        let on_screen = OnScreen::track(&id, window, cx);
        let seen = self.visible && on_screen.was_seen();
        let turning = repeat::runs(Effect::Repeat, seen, window, cx);
        let cycle = duration::LOADER_CYCLE;
        let pose = repeat::cycle(child_id(&id, "comet"), cycle, turning, window, cx)
            .map_or(Pose::REST, |phase| Pose::at(cycle.mul_f32(phase)));
        // Under reduced motion the still pose breathes instead.
        let breathed = if motion::reduced(cx) {
            let breathing = repeat::runs(Effect::Fade, seen, window, cx);
            repeat::cycle(
                child_id(&id, "breath"),
                duration::LOADER_BREATH,
                breathing,
                window,
                cx,
            )
            .map_or(1., breath)
        } else {
            1.
        };
        let ink = self.ink.unwrap_or(cx.theme().colors.loader);

        holder
            .opacity(opacity * breathed)
            .child(
                canvas(
                    |_, _, _| {},
                    move |bounds, (), window, _| {
                        on_screen.record(bounds, window);
                        paint(bounds, pose, ink, window);
                    },
                )
                .size_full(),
            )
            .automation(Node::new(self.id, Role::Status, self.label).busy(true))
            .into_any_element()
    }
}

/// Where the comet is: its head, in turns clockwise from twelve o'clock, and
/// its length, in turns.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Pose {
    pub head: f32,
    pub tail: f32,
}

impl Pose {
    /// The still pose: the head at twelve o'clock, the tail at its mean
    /// length. Ours: the reference never stops.
    pub const REST: Self = Self {
        head: 0.,
        tail: TAIL_MEAN as f32,
    };

    /// The pose `elapsed` after the motion started.
    pub fn at(elapsed: Duration) -> Self {
        let seconds = elapsed.as_secs_f64();
        let beat = TAU * SURGE_RATE * seconds;
        let head = HEAD_SPEED * seconds + SURGE * beat.sin() / TAU;
        let tail = TAIL_MEAN + TAIL_SWING * (beat + TAIL_LEAD).sin();
        Self {
            head: head.rem_euclid(1.) as f32,
            tail: tail as f32,
        }
    }
}

/// The opacity of the reduced-motion breath at `phase` of its cycle: from 1
/// down to the floor and back, on a cosine.
pub fn breath(phase: f32) -> f32 {
    let floor = strength::LOADER_BREATH_FLOOR;
    let wave = 0.5 + 0.5 * (std::f32::consts::TAU * phase).cos();
    floor + (1. - floor) * wave
}

fn smoothstep(edge: f32) -> f32 {
    let edge = edge.clamp(0., 1.);
    edge * edge * (3. - 2. * edge)
}

/// One layer of the comet: an arc from `from`, in turns, to the head, and
/// its opacity.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Layer {
    pub from: f32,
    pub alpha: f32,
}

/// The comet of `pose` as layers, longest first, for an ink of opacity `ink`.
///
/// The tail fades from the ink at the head to nothing at its end. Drawn as
/// pieces side by side, every boundary would show a seam where two
/// antialiased edges meet; so every layer runs from the head back to its own
/// length instead, the layers overlap toward the head, and their opacities
/// compose to the fade.
pub fn comet(pose: Pose, ink: f32) -> [Layer; COMET_LAYERS] {
    let count = COMET_LAYERS as f32;
    // The opacity wanted in the stretch covered by layers `reach..` and
    // over, sampled at its middle.
    let wanted = |reach: usize| ink * (1. - smoothstep((reach as f32 - 0.5) / count));
    std::array::from_fn(|index| {
        let reach = COMET_LAYERS - index;
        let alpha = if reach == COMET_LAYERS {
            wanted(reach)
        } else {
            1. - (1. - wanted(reach)) / (1. - wanted(reach + 1))
        };
        Layer {
            from: pose.head - pose.tail * reach as f32 / count,
            alpha: alpha.clamp(0., 1.),
        }
    })
}

/// The glow as discs centred on the head: each radius, and the opacity of
/// every disc, for a ring of `thickness` and an ink of opacity `ink`.
pub fn glow(thickness: f32, ink: f32) -> [(f32, f32); GLOW_DISCS] {
    let reach = GLOW_REACH * thickness;
    let count = GLOW_DISCS as f32;
    // Where all the discs overlap, at the head, they compose to the peak.
    let alpha = 1. - (1. - strength::LOADER_GLOW * ink).powf(1. / count);
    std::array::from_fn(|index| (reach * (index + 1) as f32 / count, alpha))
}

/// The ring as painted in a box, in logical pixels.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Ring {
    pub center: Point<f32>,
    /// The radius of the centre line.
    pub radius: f32,
    pub thickness: f32,
}

impl Ring {
    /// The ring of a box of `side` at `origin`, at `scale` device pixels to
    /// the logical pixel. The track is a quad, whose border and edges the
    /// renderer rounds to device pixels; the comet follows the same line, so
    /// the thickness and the outer edge are rounded here first.
    pub fn fit(origin: Point<f32>, side: f32, scale: f32) -> Self {
        let device = |logical: f32| (logical * scale).round();
        let thickness = device(side * RING_THICKNESS).max(1.) / scale;
        let outer = device(side * RING_RADIUS + thickness / 2.) / scale;
        let edge = |middle: f32| device(middle - outer) / scale + outer;
        Self {
            center: point(edge(origin.x + side / 2.), edge(origin.y + side / 2.)),
            radius: outer - thickness / 2.,
            thickness,
        }
    }

    /// The point of the centre line at `turns` clockwise from twelve o'clock.
    pub fn at(&self, turns: f32) -> Point<f32> {
        let angle = std::f32::consts::TAU * turns;
        point(
            self.center.x + self.radius * angle.sin(),
            self.center.y - self.radius * angle.cos(),
        )
    }

    fn arc(&self, from: f32, to: f32) -> Option<Path> {
        let mut builder = PathBuilder::stroke(px(self.thickness));
        builder.move_to(logical(self.at(from)));
        builder.arc_to(
            point(px(self.radius), px(self.radius)),
            px(0.),
            to - from > 0.5,
            true,
            logical(self.at(to)),
        );
        builder.build().ok()
    }
}

fn logical(at: Point<f32>) -> Point<Pixels> {
    point(px(at.x), px(at.y))
}

fn disc(center: Point<f32>, radius: f32) -> Option<Path> {
    let mut builder = PathBuilder::fill();
    let radii = point(px(radius), px(radius));
    builder.move_to(logical(point(center.x + radius, center.y)));
    builder.arc_to(
        radii,
        px(0.),
        false,
        true,
        logical(point(center.x - radius, center.y)),
    );
    builder.arc_to(
        radii,
        px(0.),
        false,
        true,
        logical(point(center.x + radius, center.y)),
    );
    builder.close();
    builder.build().ok()
}

fn paint(bounds: Bounds<Pixels>, pose: Pose, ink: Hsla, window: &mut Window) {
    let side = bounds.size.width.min(bounds.size.height).as_f32();
    if side <= 0. {
        return;
    }
    let middle = bounds.center();
    let origin = point(middle.x.as_f32() - side / 2., middle.y.as_f32() - side / 2.);
    let ring = Ring::fit(origin, side, window.scale_factor());

    let outer = ring.radius + ring.thickness / 2.;
    window.paint_quad(quad(
        Bounds::centered_at(logical(ring.center), size(px(2. * outer), px(2. * outer))),
        Corners::all(px(outer)),
        transparent_black(),
        Edges::all(px(ring.thickness)),
        ink.opacity(strength::LOADER_TRACK),
        BorderStyle::Solid,
    ));

    // The glow's discs are quads: a soft glow hides the device-pixel
    // rounding of their edges, and a test can find the head by them.
    let head = ring.at(pose.head);
    for (radius, alpha) in glow(ring.thickness, ink.a) {
        window.paint_quad(quad(
            Bounds::centered_at(logical(head), size(px(2. * radius), px(2. * radius))),
            Corners::all(px(radius)),
            Hsla { a: alpha, ..ink },
            Edges::all(px(0.)),
            transparent_black(),
            BorderStyle::Solid,
        ));
    }
    for layer in comet(pose, ink.a) {
        if let Some(arc) = ring.arc(layer.from, pose.head) {
            window.paint_path(
                arc,
                Hsla {
                    a: layer.alpha,
                    ..ink
                },
            );
        }
    }
    if let Some(cap) = disc(head, ring.thickness / 2.) {
        window.paint_path(cap, ink);
    }
}

/// The opacity a delayed placeholder draws with on this frame, or `None`
/// while it waits out [`delay::LOADER`]. Call it on every frame the
/// placeholder is drawn: the wait starts on the first one.
pub(crate) fn reveal(id: &ElementId, window: &mut Window, cx: &mut App) -> Option<f32> {
    let shows = delay::appear_after(id.clone(), true, delay::LOADER, window, cx);
    let frame = presence(id.clone(), shows, &Appearance::loader(), window, cx);
    frame.is_drawn().then_some(frame.opacity)
}

/// Whether an element showed any of itself when it last painted, so that its
/// repeating motion rests while it is scrolled out of view.
#[derive(Clone)]
pub(crate) struct OnScreen(Rc<Cell<bool>>);

impl OnScreen {
    /// The record kept for the element named `id`. Until it first paints it
    /// counts as seen.
    pub(crate) fn track(id: &ElementId, window: &mut Window, cx: &mut App) -> Self {
        window
            .use_keyed_state(child_id(id, "on-screen"), cx, |_, _| {
                Self(Rc::new(Cell::new(true)))
            })
            .read(cx)
            .clone()
    }

    pub(crate) fn was_seen(&self) -> bool {
        self.0.get()
    }

    /// Records, while painting at `bounds`, whether any of it shows. Coming
    /// back into view asks for one frame, in which its motion starts again.
    pub(crate) fn record(&self, bounds: Bounds<Pixels>, window: &mut Window) {
        let viewport = Bounds::new(Point::default(), window.viewport_size());
        let shown = bounds
            .intersect(&window.content_mask().bounds)
            .intersect(&viewport);
        let seen = shown.size.width > px(0.) && shown.size.height > px(0.);
        if seen && !self.0.get() {
            window.request_animation_frame();
        }
        self.0.set(seen);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ms(milliseconds: u64) -> Duration {
        Duration::from_millis(milliseconds)
    }

    fn close(a: f32, b: f32, tolerance: f32) -> bool {
        (a - b).abs() <= tolerance
    }

    /// The distance from `a` forward to `b`, in turns.
    fn ahead(a: f32, b: f32) -> f32 {
        (b - a).rem_euclid(1.)
    }

    #[test]
    fn the_comet_starts_at_twelve_and_turns_at_the_reference_rate() {
        let start = Pose::at(Duration::ZERO);
        assert_eq!(start.head, 0.);
        // 0.3 + 0.16 sin(1.2): the tail leads the surge.
        assert!(close(start.tail, 0.449, 1e-3), "{}", start.tail);
        // Over whole surges the sine cancels: 0.85 turn a second on average.
        let surge = Duration::from_secs_f64(1. / SURGE_RATE);
        let after = Pose::at(surge * 10);
        let expected = (HEAD_SPEED * 10. / SURGE_RATE).rem_euclid(1.) as f32;
        assert!(close(after.head, expected, 1e-4), "{}", after.head);
        // A quarter second in: 0.2125 turn plus the surge.
        let quarter = Pose::at(ms(250));
        let surge_part = (SURGE * (TAU * SURGE_RATE * 0.25).sin() / TAU) as f32;
        assert!(close(quarter.head, 0.2125 + surge_part, 1e-5));
    }

    #[test]
    fn the_head_always_moves_forward_and_the_tail_breathes_within_its_range() {
        let mut previous = Pose::at(Duration::ZERO);
        let (mut shortest, mut longest) = (f32::MAX, f32::MIN);
        for step in 1..=24_000 {
            let pose = Pose::at(ms(step));
            let moved = ahead(previous.head, pose.head);
            // At least 0.64 turn a second, at most 1.06: never backwards.
            assert!(moved > 0.0005 && moved < 0.0012, "{moved} at {step} ms");
            shortest = shortest.min(pose.tail);
            longest = longest.max(pose.tail);
            previous = pose;
        }
        assert!(close(shortest, 0.14, 1e-3), "{shortest}");
        assert!(close(longest, 0.46, 1e-3), "{longest}");
    }

    #[test]
    fn the_motion_repeats_exactly_after_its_cycle() {
        for millis in [0, 137, 1_250, 47_900] {
            let first = Pose::at(ms(millis));
            let again = Pose::at(ms(millis) + duration::LOADER_CYCLE);
            let drift = ahead(first.head, again.head).min(ahead(again.head, first.head));
            assert!(drift < 1e-4, "{drift} at {millis} ms");
            assert!(close(first.tail, again.tail, 1e-5));
        }
    }

    #[test]
    fn the_comet_layers_compose_to_a_smoothstep_fade() {
        for ink in [1., 0.9] {
            let layers = comet(Pose::REST, ink);
            // Longest first, all ending at the head.
            for pair in layers.windows(2) {
                assert!(pair[0].from < pair[1].from);
            }
            assert!(close(layers[0].from, -0.3, 1e-6));
            // In the stretch where layers `reach..` overlap, they compose to
            // the fade sampled there.
            for reach in 1..=COMET_LAYERS {
                let covering = &layers[..=COMET_LAYERS - reach];
                let composed = 1.
                    - covering
                        .iter()
                        .map(|layer| 1. - layer.alpha)
                        .product::<f32>();
                let middle = (reach as f32 - 0.5) / COMET_LAYERS as f32;
                let wanted = ink * (1. - smoothstep(middle));
                assert!(close(composed, wanted, 1e-4), "{composed} at {reach}");
            }
        }
        let layers = comet(Pose::REST, 1.);
        let head = 1. - layers.iter().map(|layer| 1. - layer.alpha).product::<f32>();
        assert!(head > 0.99, "the head is the ink: {head}");
        assert!(layers[0].alpha < 0.01, "the tail's end fades out");
    }

    #[test]
    fn the_glow_peaks_at_the_head_and_reaches_one_and_a_half_thicknesses() {
        let discs = glow(2., 1.);
        assert_eq!(discs.len(), 3);
        assert!(close(discs[2].0, 3., 1e-6));
        let peak = 1. - discs.iter().map(|(_, alpha)| 1. - alpha).product::<f32>();
        assert!(close(peak, strength::LOADER_GLOW, 1e-5), "{peak}");
        let faint = glow(2., 0.5);
        let peak = 1. - faint.iter().map(|(_, alpha)| 1. - alpha).product::<f32>();
        assert!(close(peak, strength::LOADER_GLOW * 0.5, 1e-5), "{peak}");
    }

    #[test]
    fn the_ring_lands_on_device_pixels_at_every_scale() {
        // At 20 px: a radius of 7.6 and a thickness of 2.2, rounded so the
        // outer edge and the line are whole device pixels.
        let one = Ring::fit(point(0., 0.), 20., 1.);
        assert_eq!(
            (one.center, one.radius, one.thickness),
            (point(10., 10.), 8., 2.)
        );
        let two = Ring::fit(point(0., 0.), 20., 2.);
        assert_eq!(
            (two.center, two.radius, two.thickness),
            (point(10., 10.), 7.5, 2.)
        );
        for scale in [1., 1.25, 1.5, 2., 3.] {
            for origin in [point(0., 0.), point(13.3, 7.7)] {
                for side in [14., 16., 20.] {
                    let ring = Ring::fit(origin, side, scale);
                    let outer = ring.radius + ring.thickness / 2.;
                    for value in [
                        ring.thickness,
                        ring.center.x - outer,
                        ring.center.x + outer,
                        ring.center.y - outer,
                    ] {
                        let device = value * scale;
                        assert!(close(device, device.round(), 1e-3), "{value} at {scale}");
                    }
                    // Within a device pixel of the reference's geometry.
                    assert!((ring.radius - side * RING_RADIUS).abs() <= 1. / scale + 1e-4);
                    let middle = origin.x + side / 2.;
                    assert!((ring.center.x - middle).abs() <= 0.5 / scale + 1e-4);
                }
            }
        }
    }

    #[test]
    fn the_ring_is_walked_clockwise_from_twelve() {
        let ring = Ring::fit(point(0., 0.), 20., 1.);
        let top = ring.at(0.);
        assert!(close(top.x, 10., 1e-5) && close(top.y, 2., 1e-5));
        let right = ring.at(0.25);
        assert!(close(right.x, 18., 1e-5) && close(right.y, 10., 1e-5));
        let bottom = ring.at(0.5);
        assert!(close(bottom.y, 18., 1e-5));
    }

    #[test]
    fn a_breath_falls_to_its_floor_and_comes_back() {
        let floor = strength::LOADER_BREATH_FLOOR;
        assert_eq!(breath(0.), 1.);
        assert!(close(breath(0.5), floor, 1e-6));
        assert!(close(breath(1.), 1., 1e-6));
        assert!(close(breath(0.25), 0.7, 1e-6));
        for step in 0..=100 {
            let value = breath(step as f32 / 100.);
            assert!((floor..=1.).contains(&value));
        }
    }

    #[test]
    fn the_default_side_is_twenty_pixels() {
        assert_eq!(Loader::new("loader").size, px(20.));
    }
}
