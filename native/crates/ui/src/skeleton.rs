//! Skeletons: quiet placeholders that hold the shape of content while it
//! loads (PRM-56, ICO-16).
//!
//! # Anatomy
//!
//! - [`PlaceholderLines`]: a column of bars, each as wide as its share of the
//!   column, 12 high, fully rounded and 10 apart, in the theme's placeholder
//!   fill. The bars stay still. An optional block of the caller's height
//!   follows 2 px further down: a [`LoadingSurface`] with radius 12. The
//!   transcript uses bars of 38, 84 and 66% over an 84 px block, the pending
//!   chat 38, 82 and 62% over a 72 px block, both at most 320 wide (TRC-42,
//!   PAN-60).
//! - [`LoadingSurface`]: fills its box with the placeholder fill, crossed by
//!   one diagonal sheen: a soft band, a little brighter than the fill,
//!   travelling along `0.78 x + 0.22 y` of the box (MOT-41).
//!
//! # States
//!
//! - Waiting: for 200 ms ([`crate::motion::delay::LOADER`], shared with the
//!   loader) the skeleton holds its place but draws nothing and has no
//!   automation node.
//! - Shown: it fades in over 120 ms. The reference appears at once.
//! - Sheen running: the band crosses the surface once every 2.8 s, linear,
//!   from before its start to past its end, and loops.
//! - Resting: off screen, in an inactive window or under reduced motion, the
//!   band holds still across the middle of the surface and no frame is
//!   asked for. The reference has no reduced-motion branch.
//! - Gone: when the caller stops drawing it. [`crate::LoadingRegion`]
//!   crossfades it to its content.
//!
//! # Automation
//!
//! Each skeleton is a region, labelled "Loading" or by the caller, busy. A
//! surface drawn inside the lines belongs to them and has no node of its own.

use crate::automation::{Automation as _, Node, Role};
use crate::interaction::child_id;
use crate::loader::{OnScreen, reveal};
use crate::motion::{Effect, duration, repeat};
use crate::theme::{ActiveTheme as _, Colors};
use crate::tokens::{loading, radius, space};
use gpui_kit::{
    App, Bounds, ElementId, Hsla, IntoElement, ParentElement as _, PathBuilder, Pixels, Point,
    Refineable as _, RenderOnce, SharedString, StyleRefinement, Styled, Window, canvas, div, point,
    px, relative,
};
use std::f32::consts::FRAC_PI_2;

// The sheen (MOT-41). Its period is `duration::SHEEN` and how much it
// brightens the fill is the theme's `sheen`; its geometry is here.

/// The axis the sheen travels along, in shares of the box's width and
/// height: mostly across, a little down.
const SHEEN_AXIS: (f32, f32) = (0.78, 0.22);
/// Where the band's middle starts and ends along the axis, beyond the box on
/// both sides, so it enters and leaves whole.
const SHEEN_FROM: f32 = -0.6;
const SHEEN_TO: f32 = 1.6;
/// The band's falloff: `exp(-d * d / 0.045)` at a distance `d` along the
/// axis.
const SHEEN_SPREAD: f32 = 0.045;
/// Where a resting sheen holds still: across the middle. Ours.
const SHEEN_REST: f32 = 0.5;
/// How far from its middle the band is drawn, along the axis. Beyond it the
/// band adds less than a hundredth of its strength.
const SHEEN_REACH: f32 = 0.45;
/// The band is drawn as stripes this wide along the axis: each step of
/// opacity stays under one level of 8-bit colour.
const STRIPE: f32 = 0.03;
/// Segments per rounded corner of the surface's outline.
const CORNER_STEPS: usize = 6;

/// A column of placeholder bars, with an optional loading surface under
/// them. See the module documentation.
#[derive(IntoElement)]
pub struct PlaceholderLines {
    id: SharedString,
    label: SharedString,
    widths: Vec<f32>,
    bar: Pixels,
    gap: Pixels,
    surface: Option<Pixels>,
    visible: bool,
    style: StyleRefinement,
}

impl PlaceholderLines {
    /// `id` is the automation id. Each width is a bar's share of the
    /// column, from 0 to 1.
    pub fn new(id: impl Into<SharedString>, widths: impl IntoIterator<Item = f32>) -> Self {
        Self {
            id: id.into(),
            label: "Loading".into(),
            widths: widths.into_iter().collect(),
            bar: loading::BAR,
            gap: loading::BAR_GAP,
            surface: None,
            visible: true,
            style: StyleRefinement::default(),
        }
    }

    /// Names what loads, such as "Loading the conversation".
    pub fn label(mut self, label: impl Into<SharedString>) -> Self {
        self.label = label.into();
        self
    }

    /// Adds a loading surface of this height under the bars.
    pub fn surface(mut self, height: Pixels) -> Self {
        self.surface = Some(height);
        self
    }

    /// The height of each bar. They stay fully rounded.
    pub fn bar_height(mut self, height: Pixels) -> Self {
        self.bar = height;
        self
    }

    /// The space between the bars, and above the surface.
    pub fn gap(mut self, gap: Pixels) -> Self {
        self.gap = gap;
        self
    }

    /// Whether the caller knows it can be seen; see [`LoadingSurface::visible`].
    pub fn visible(mut self, visible: bool) -> Self {
        self.visible = visible;
        self
    }
}

impl Styled for PlaceholderLines {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.style
    }
}

impl RenderOnce for PlaceholderLines {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let id = ElementId::Name(self.id.clone());
        let opacity = reveal(&id, window, cx);
        let fill = cx.theme().colors.placeholder();
        let bar = self.bar;
        let surface_id: SharedString = format!("{}.surface", self.id).into();

        let mut column = div().flex().flex_col().w_full().gap(self.gap);
        column.style().refine(&self.style);
        let column = column
            .children(self.widths.iter().map(|width| {
                div()
                    .flex_none()
                    .h(bar)
                    .w(relative(width.clamp(0., 1.)))
                    .rounded(radius::PILL)
                    .bg(fill)
            }))
            .children(self.surface.map(|height| {
                div().flex_none().mt(space::HAIR).w_full().h(height).child(
                    LoadingSurface::new(surface_id)
                        .part()
                        .visible(self.visible)
                        .size_full(),
                )
            }));
        match opacity {
            None => column.invisible().into_any_element(),
            Some(opacity) => column
                .opacity(opacity)
                .automation(Node::new(self.id, Role::Region, self.label).busy(true))
                .into_any_element(),
        }
    }
}

/// A box of placeholder fill crossed by a slow diagonal sheen. See the
/// module documentation. Size it like any element, such as `.h(..)`.
#[derive(IntoElement)]
pub struct LoadingSurface {
    id: SharedString,
    label: SharedString,
    radius: Pixels,
    visible: bool,
    /// Drawn inside a larger placeholder, which owns the delay and the node.
    part: bool,
    style: StyleRefinement,
}

impl LoadingSurface {
    /// `id` is the automation id.
    pub fn new(id: impl Into<SharedString>) -> Self {
        Self {
            id: id.into(),
            label: "Loading".into(),
            radius: radius::OVERLAY,
            visible: true,
            part: false,
            style: StyleRefinement::default(),
        }
    }

    pub fn label(mut self, label: impl Into<SharedString>) -> Self {
        self.label = label.into();
        self
    }

    /// The corner radius, 12 by default, such as a card's own.
    pub fn radius(mut self, radius: Pixels) -> Self {
        self.radius = radius;
        self
    }

    /// Whether the caller knows it can be seen, such as a card inside the
    /// visible range of a list. A surface also rests on its own when it is
    /// scrolled out of view.
    pub fn visible(mut self, visible: bool) -> Self {
        self.visible = visible;
        self
    }

    fn part(mut self) -> Self {
        self.part = true;
        self
    }
}

impl Styled for LoadingSurface {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.style
    }
}

impl RenderOnce for LoadingSurface {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let id = ElementId::Name(self.id.clone());
        let opacity = if self.part {
            Some(1.)
        } else {
            reveal(&id, window, cx)
        };
        let mut root = div().relative();
        root.style().refine(&self.style);
        let Some(opacity) = opacity else {
            return root.invisible().into_any_element();
        };

        let on_screen = OnScreen::track(&id, window, cx);
        let seen = self.visible && on_screen.was_seen();
        let sweeping = repeat::runs(Effect::Repeat, seen, window, cx);
        let front = repeat::cycle(
            child_id(&id, "sheen"),
            duration::SHEEN,
            sweeping,
            window,
            cx,
        )
        .map_or(SHEEN_REST, sheen_front);
        let colors = cx.theme().colors;
        let sheen = Sheen {
            ink: colors.ink,
            base: colors.placeholder,
            strength: sheen_strength(&colors),
            front,
        };
        let corner = self.radius;

        let root = root.opacity(opacity).child(
            canvas(
                |_, _, _| {},
                move |bounds, (), window, _| {
                    on_screen.record(bounds, window);
                    paint(bounds, corner, sheen, window);
                },
            )
            .size_full(),
        );
        if self.part {
            root.into_any_element()
        } else {
            root.automation(Node::new(self.id, Role::Region, self.label).busy(true))
                .into_any_element()
        }
    }
}

/// Where the band's middle is along the axis at `phase` of its crossing.
pub fn sheen_front(phase: f32) -> f32 {
    SHEEN_FROM + (SHEEN_TO - SHEEN_FROM) * phase
}

/// How much the band moves the fill's opacity at its middle: the theme's
/// `sheen`, brighter in both schemes, so it adds a light ink and takes away a
/// dark one.
pub fn sheen_strength(colors: &Colors) -> f32 {
    colors.sheen
}

/// What one frame of a surface paints.
#[derive(Clone, Copy, Debug)]
struct Sheen {
    ink: Hsla,
    base: f32,
    strength: f32,
    front: f32,
}

/// A piece of the surface's outline and the fill's opacity there.
#[derive(Clone, Debug, PartialEq)]
pub struct Stripe {
    /// A convex polygon, relative to the box's top left corner.
    pub points: Vec<Point<f32>>,
    pub alpha: f32,
}

/// The surface of a box `width` by `height` with corners of `corner`, cut
/// into stripes across the sheen's axis, the band's middle at `front`. The
/// fill has opacity `base`, and `strength` more at the band's middle.
///
/// The stripes tile the outline exactly, each painted once at its own
/// opacity, so the band is right on any ground: a band laid over the fill
/// could only add ink, while the light scheme's band takes some away.
pub fn stripes(
    width: f32,
    height: f32,
    corner: f32,
    base: f32,
    strength: f32,
    front: f32,
) -> Vec<Stripe> {
    if width <= 0. || height <= 0. {
        return Vec::new();
    }
    let outline = rounded_rect(width, height, corner);
    let along = |at: Point<f32>| SHEEN_AXIS.0 * at.x / width + SHEEN_AXIS.1 * at.y / height;
    // Over the box the axis runs from 0, top left, to 1, bottom right.
    let low = (front - SHEEN_REACH).max(0.);
    let high = (front + SHEEN_REACH).min(1.);
    let mut cuts = vec![0.];
    if low < high {
        let count = ((high - low) / STRIPE).ceil().max(1.) as usize;
        cuts.extend((0..=count).map(|step| low + (high - low) * step as f32 / count as f32));
    }
    cuts.push(1.);
    cuts.dedup_by(|next, previous| *next - *previous < 1e-6);

    let mut stripes = Vec::with_capacity(cuts.len());
    for pair in cuts.windows(2) {
        let (start, end) = (pair[0], pair[1]);
        let in_band = low < high && start >= low && end <= high;
        let alpha = if in_band {
            base + strength * band((start + end) / 2. - front)
        } else {
            base
        };
        let points = clip(&clip(&outline, |at| along(at) - start), |at| {
            end - along(at)
        });
        if points.len() >= 3 {
            stripes.push(Stripe { points, alpha });
        }
    }
    stripes
}

/// The band's share of its strength at `distance` from its middle.
pub fn band(distance: f32) -> f32 {
    (-distance * distance / SHEEN_SPREAD).exp()
}

/// A rounded rectangle as a convex polygon, clockwise from the top edge.
fn rounded_rect(width: f32, height: f32, corner: f32) -> Vec<Point<f32>> {
    let corner = corner.clamp(0., width.min(height) / 2.);
    let centers = [
        (width - corner, corner),
        (width - corner, height - corner),
        (corner, height - corner),
        (corner, corner),
    ];
    let mut points = Vec::with_capacity(4 * (CORNER_STEPS + 1));
    for (quarter, (x, y)) in centers.into_iter().enumerate() {
        let start = (quarter as f32 - 1.) * FRAC_PI_2;
        for step in 0..=CORNER_STEPS {
            let angle = start + FRAC_PI_2 * step as f32 / CORNER_STEPS as f32;
            points.push(point(x + corner * angle.cos(), y + corner * angle.sin()));
        }
    }
    points.dedup();
    points
}

/// The part of a convex polygon where `side` is not negative.
fn clip(polygon: &[Point<f32>], side: impl Fn(Point<f32>) -> f32) -> Vec<Point<f32>> {
    let mut kept = Vec::with_capacity(polygon.len() + 2);
    for (index, &current) in polygon.iter().enumerate() {
        let next = polygon[(index + 1) % polygon.len()];
        let (here, there) = (side(current), side(next));
        if here >= 0. {
            kept.push(current);
        }
        if (here >= 0.) != (there >= 0.) {
            let share = here / (here - there);
            kept.push(point(
                current.x + (next.x - current.x) * share,
                current.y + (next.y - current.y) * share,
            ));
        }
    }
    kept
}

fn paint(bounds: Bounds<Pixels>, corner: Pixels, sheen: Sheen, window: &mut Window) {
    let origin = bounds.origin;
    let pieces = stripes(
        bounds.size.width.as_f32(),
        bounds.size.height.as_f32(),
        corner.as_f32(),
        sheen.base,
        sheen.strength,
        sheen.front,
    );
    for stripe in pieces {
        let corners: Vec<Point<Pixels>> = stripe
            .points
            .iter()
            .map(|at| point(origin.x + px(at.x), origin.y + px(at.y)))
            .collect();
        let mut builder = PathBuilder::fill();
        builder.add_polygon(&corners, true);
        if let Ok(path) = builder.build() {
            window.paint_path(
                path,
                Hsla {
                    a: stripe.alpha,
                    ..sheen.ink
                },
            );
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn area(polygon: &[Point<f32>]) -> f32 {
        let twice: f32 = (0..polygon.len())
            .map(|index| {
                let (a, b) = (polygon[index], polygon[(index + 1) % polygon.len()]);
                a.x * b.y - b.x * a.y
            })
            .sum();
        twice.abs() / 2.
    }

    fn close(a: f32, b: f32, tolerance: f32) -> bool {
        (a - b).abs() <= tolerance
    }

    #[test]
    fn the_sheen_crosses_from_before_the_box_to_past_it() {
        assert_eq!(sheen_front(0.), -0.6);
        assert!(close(sheen_front(0.5), 0.5, 1e-6));
        assert!(close(sheen_front(1.), 1.6, 1e-6));
    }

    #[test]
    fn the_band_brightens_the_fill_in_both_schemes() {
        let dark = Colors::dark();
        let light = Colors::light();
        // Dark adds white ink: 0.065 up to about 0.097 at the middle.
        assert!(close(
            dark.placeholder + sheen_strength(&dark),
            0.097,
            0.002
        ));
        // Light takes black ink away: 0.055 down to about 0.030.
        assert!(close(
            light.placeholder + sheen_strength(&light),
            0.030,
            0.002
        ));
        assert_eq!(band(0.), 1.);
        assert!(band(SHEEN_REACH) < 0.012);
        assert!(close(band(0.15), (-0.5f32).exp(), 1e-6));
    }

    #[test]
    fn the_stripes_tile_the_rounded_surface_exactly() {
        for (width, height, corner) in [(320., 84., 12.), (240., 120., 10.), (50., 50., 0.)] {
            let outline = area(&rounded_rect(width, height, corner));
            for front in [-0.6, 0., 0.3, 0.5, 1.2, 1.6] {
                let pieces = stripes(width, height, corner, 0.065, 0.03, front);
                let covered: f32 = pieces.iter().map(|stripe| area(&stripe.points)).sum();
                assert!(
                    close(covered, outline, outline * 1e-4),
                    "{covered} against {outline} at {front}"
                );
                for stripe in &pieces {
                    for at in &stripe.points {
                        assert!(at.x >= -1e-3 && at.x <= width + 1e-3);
                        assert!(at.y >= -1e-3 && at.y <= height + 1e-3);
                    }
                }
            }
        }
        // A rounded corner is cut off the box: a quarter circle's worth at
        // each corner, plus the slivers its six segments leave (about 1.3).
        let square = 320. * 84.;
        let rounded = area(&rounded_rect(320., 84., 12.));
        let corners = (4. - std::f32::consts::PI) * 144.;
        let cut = square - rounded;
        assert!(cut > corners && cut < corners + 6., "{cut}");
    }

    #[test]
    fn the_band_is_brightest_at_its_middle_and_the_fill_elsewhere() {
        let base = 0.055;
        let strength = -0.026;
        let pieces = stripes(320., 84., 12., base, strength, 0.5);
        let faintest = pieces
            .iter()
            .map(|stripe| stripe.alpha)
            .fold(f32::MAX, f32::min);
        assert!(close(faintest, base + strength, 0.001), "{faintest}");
        // The outer pieces are the plain fill.
        assert_eq!(pieces.first().unwrap().alpha, base);
        assert_eq!(pieces.last().unwrap().alpha, base);
        // Neighbouring stripes step by less than one level of 8-bit colour.
        for pair in pieces.windows(2) {
            assert!((pair[0].alpha - pair[1].alpha).abs() < 1. / 255.);
        }
        // Out of the box, the band leaves the plain fill in one piece.
        let away = stripes(320., 84., 12., base, strength, -0.6);
        assert_eq!(away.len(), 1);
        assert_eq!(away[0].alpha, base);
    }

    #[test]
    fn a_stripe_follows_the_diagonal_axis() {
        // On a wide box, `0.78 x / w + 0.22 y / h` runs about diagonally: a
        // stripe's edge drops to the left as it goes down.
        let pieces = stripes(320., 84., 0., 0.065, 0.03, 0.5);
        let middle = &pieces[pieces.len() / 2];
        let top = middle
            .points
            .iter()
            .filter(|at| at.y < 1e-3)
            .map(|at| at.x)
            .fold(f32::MAX, f32::min);
        let bottom = middle
            .points
            .iter()
            .filter(|at| at.y > 84. - 1e-3)
            .map(|at| at.x)
            .fold(f32::MAX, f32::min);
        let drop = top - bottom;
        // 0.22 / 0.78 of the width over the full height: about 90 px.
        assert!(close(drop, 320. * 0.22 / 0.78, 1.), "{drop}");
    }

    #[test]
    fn clipping_keeps_the_side_asked_for() {
        let square = vec![
            point(0., 0.),
            point(10., 0.),
            point(10., 10.),
            point(0., 10.),
        ];
        let left = clip(&square, |at| 4. - at.x);
        assert!(close(area(&left), 40., 1e-4));
        let none = clip(&square, |at| -1. - at.x);
        assert!(none.len() < 3);
        let all = clip(&square, |at| at.x + 1.);
        assert_eq!(all, square);
    }
}
