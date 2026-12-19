//! Animated scrolling: a short glide to a scroll position, or a jump.
//!
//! A jump to the end of a transcript glides there in [`duration::SCROLL`], so
//! the reader sees where the content went. A distance of more than
//! [`MAX_SCREENS`] viewports jumps instead, since a glide that fast would only
//! blur the text, and so does every scroll under reduced motion. A scroll the
//! person makes while a glide runs wins: the glide stops where they took over.

use super::progress::Timing;
use super::{Effect, curve, duration};
use gpui_kit::{App, Pixels, Point, ScrollHandle, Window, point};
use std::time::Instant;

/// Beyond this many viewports, a scroll jumps. Chosen here: 12-gaps 6 asks
/// for a jump "beyond a few screens" without a number.
pub const MAX_SCREENS: f32 = 3.;

/// Below this distance in logical pixels there is nothing to animate.
const NEGLIGIBLE: f32 = 0.5;

/// How a scroll of `distance` pixels in a viewport of `viewport` pixels
/// goes: a glide with this timing, or a jump (`None`).
///
/// The curve is ours: the reference's animated scroll belongs to its
/// framework (MOT-13). Ease-out cubic starts at full speed and lands softly,
/// as a wheel scroll does.
pub fn plan(distance: f32, viewport: f32, reduced: bool) -> Option<Timing> {
    let glides = !reduced
        && viewport > 0.
        && distance.abs() > NEGLIGIBLE
        && distance.abs() <= viewport * MAX_SCREENS;
    glides.then(|| Timing::new(duration::SCROLL, curve::OUT_CUBIC))
}

struct Glide {
    from: Point<Pixels>,
    to: Point<Pixels>,
    start: Instant,
    timing: Timing,
    /// The offset this glide set last, to notice a scroll made meanwhile.
    last: Point<Pixels>,
}

/// A scroll position gliding to a target, kept by the view that owns the
/// scroll handle.
#[derive(Default)]
pub struct ScrollMotion {
    glide: Option<Glide>,
}

impl ScrollMotion {
    /// Moves `handle` to `offset`, in the toolkit's convention (zero at the
    /// top, more negative further down), gliding or jumping as [`plan`]
    /// decides. Notify the view afterwards so it renders, and call
    /// [`Self::drive`] from its render.
    pub fn scroll_to(&mut self, handle: &ScrollHandle, offset: Point<Pixels>, cx: &App) {
        let from = handle.offset();
        let across = (offset.x - from.x).as_f32().abs();
        let along = (offset.y - from.y).as_f32().abs();
        let viewport = handle.bounds().size;
        let (distance, viewport) = if along >= across {
            (along, viewport.height)
        } else {
            (across, viewport.width)
        };
        match plan(distance, viewport.as_f32(), !Effect::Move.animates(cx)) {
            Some(timing) => {
                self.glide = Some(Glide {
                    from,
                    to: offset,
                    start: cx.background_executor().now(),
                    timing,
                    last: from,
                });
            }
            None => {
                self.glide = None;
                handle.set_offset(offset);
            }
        }
    }

    /// Advances a running glide. Call it on every render of the view that
    /// owns `handle`, before the scrolled element is drawn.
    pub fn drive(&mut self, handle: &ScrollHandle, window: &mut Window, cx: &App) {
        let Some(glide) = &mut self.glide else {
            return;
        };
        if handle.offset() != glide.last {
            // The person scrolled: their scroll wins.
            self.glide = None;
            return;
        }
        let elapsed = cx
            .background_executor()
            .now()
            .saturating_duration_since(glide.start);
        let share = if glide.timing.duration.is_zero() {
            1.
        } else {
            (elapsed.as_secs_f32() / glide.timing.duration.as_secs_f32()).min(1.)
        };
        let eased = glide.timing.curve.sample(share);
        let position = point(
            glide.from.x + (glide.to.x - glide.from.x) * eased,
            glide.from.y + (glide.to.y - glide.from.y) * eased,
        );
        handle.set_offset(position);
        glide.last = position;
        if share >= 1. {
            self.glide = None;
        } else {
            window.request_animation_frame();
        }
    }

    pub fn is_running(&self) -> bool {
        self.glide.is_some()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_scroll_of_a_few_screens_glides() {
        let timing = plan(-600., 400., false).expect("a glide");
        assert_eq!(timing.duration, duration::SCROLL);
        assert!(plan(1200., 400., false).is_some());
    }

    #[test]
    fn far_negligible_and_reduced_scrolls_jump() {
        assert!(plan(1201., 400., false).is_none(), "beyond three screens");
        assert!(plan(0.3, 400., false).is_none(), "nothing to animate");
        assert!(plan(600., 400., true).is_none(), "reduced motion");
        assert!(plan(600., 0., false).is_none(), "no viewport yet");
    }
}
