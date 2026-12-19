//! A refusal: a control shaking once when what the person did is refused,
//! such as a form submitted with a required field empty.
//!
//! The owner of the control keeps a [`Refusal`] and raises it each time it
//! refuses; the control passes it to [`shake`] while it renders and draws
//! itself at the [`Shake`] it gets back. Raising it again during a shake
//! restarts the shake from the beginning, as the reference does (MOT-28).
//!
//! # Motion
//!
//! The reference's dialog refusal (PRM-38, MOT-28): the surface moves
//! sideways over 360 ms ([`duration::SHAKE`]); the keyframes and their curve
//! are in [`crate::motion::shake`], with the motion they belong to.
//!
//! # Reduced motion
//!
//! The reference does not handle it. Ours follows the design system's rule: a
//! shake moves something, so it does not play; the control's edge flashes
//! instead (12-gaps 3: "a border flash instead of the shake"). The flash is a
//! colour, so it keeps the shake's 360 ms: it starts at full strength and
//! fades on the same curve.
//!
//! # Users
//!
//! The text field shakes its box ([`crate::text_field`]); the dialog shakes
//! its card ([`crate::dialog`]).

use crate::interaction::child_id;
use crate::motion::{Effect, duration};
use gpui_kit::{App, ElementId, Pixels, Window, px};
use std::time::Instant;

pub use crate::motion::shake::{KEYFRAMES, flash_at, offset_at};

/// How many times the owner of a control has refused what the person did.
/// Raise it on each refusal; every new raise plays the refusal once.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Refusal(u32);

impl Refusal {
    pub fn raise(&mut self) {
        self.0 = self.0.wrapping_add(1);
    }

    /// How many refusals were raised.
    pub fn count(self) -> u32 {
        self.0
    }

    /// One refusal that is raised whenever either of two is, such as a
    /// dialog's own (Escape on a dialog that must be answered) and its
    /// owner's (a value it cannot accept). Both only ever grow, so their sum
    /// changes whenever one of them does.
    pub fn and(self, other: Refusal) -> Refusal {
        Refusal(self.0.wrapping_add(other.0))
    }
}

/// How to draw a refused control on this frame.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Shake {
    /// Draw the control this far from its place, sideways.
    pub offset: Pixels,
    /// How far the control's edge moves toward the danger colour, from 0 to
    /// 1. Only under reduced motion, in place of the shake.
    pub flash: f32,
    /// Whether the next frame differs from this one.
    pub moving: bool,
}

impl Shake {
    /// A control that is not being refused.
    pub const REST: Self = Self {
        offset: px(0.),
        flash: 0.,
        moving: false,
    };
}

/// The clock-free state of one control's refusal.
#[derive(Clone, Debug)]
pub struct ShakeState {
    /// The last refusal count this control has answered.
    seen: u32,
    started: Option<Instant>,
}

impl ShakeState {
    /// A control drawn for the first time does not replay a refusal raised
    /// before it existed.
    pub fn new(refusal: Refusal) -> Self {
        Self {
            seen: refusal.count(),
            started: None,
        }
    }

    /// Advances to `now`, starting over if `refusal` was raised since the
    /// last frame, and returns what to draw.
    pub fn update(&mut self, refusal: Refusal, reduced: bool, now: Instant) -> Shake {
        if refusal.count() != self.seen {
            self.seen = refusal.count();
            self.started = Some(now);
        }
        let Some(started) = self.started else {
            return Shake::REST;
        };
        let length = duration::SHAKE.as_secs_f32();
        let progress = now.saturating_duration_since(started).as_secs_f32() / length;
        if progress >= 1. {
            self.started = None;
            return Shake::REST;
        }
        if Effect::Move.animates_when(reduced) {
            Shake {
                offset: px(offset_at(progress)),
                flash: 0.,
                moving: true,
            }
        } else {
            Shake {
                offset: px(0.),
                flash: flash_at(progress),
                moving: true,
            }
        }
    }
}

/// The shake of the control named `id` for `refusal`. Call it on every frame
/// the control renders; it asks for the next frame while it plays.
pub fn shake(id: &ElementId, refusal: Refusal, window: &mut Window, cx: &mut App) -> Shake {
    let now = cx.background_executor().now();
    let reduced = crate::motion::reduced(cx);
    let state =
        window.use_keyed_state(child_id(id, "refusal"), cx, |_, _| ShakeState::new(refusal));
    let shake = state.update(cx, |state, _| state.update(refusal, reduced, now));
    if shake.moving {
        window.request_animation_frame();
    }
    shake
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;

    fn ms(milliseconds: u64) -> Duration {
        Duration::from_millis(milliseconds)
    }

    fn close(a: f32, b: f32) -> bool {
        (a - b).abs() < 1e-3
    }

    #[test]
    fn a_refusal_plays_once_for_its_duration() {
        let t0 = Instant::now();
        let mut refusal = Refusal::default();
        let mut state = ShakeState::new(refusal);
        assert_eq!(state.update(refusal, false, t0), Shake::REST);
        refusal.raise();
        let first = state.update(refusal, false, t0);
        assert!(first.moving);
        assert_eq!(first.offset, px(0.));
        // 162 ms is 45% of 360 ms: the deepest swing to the left.
        let deepest = state.update(refusal, false, t0 + ms(162));
        assert!(close(deepest.offset.as_f32(), -6.), "{deepest:?}");
        assert_eq!(deepest.flash, 0.);
        let done = state.update(refusal, false, t0 + ms(360));
        assert_eq!(done, Shake::REST);
        // Nothing more without a new refusal.
        assert_eq!(state.update(refusal, false, t0 + ms(400)), Shake::REST);
    }

    #[test]
    fn a_new_refusal_during_a_shake_starts_it_over() {
        let t0 = Instant::now();
        let mut refusal = Refusal::default();
        let mut state = ShakeState::new(refusal);
        refusal.raise();
        state.update(refusal, false, t0);
        refusal.raise();
        let restarted = state.update(refusal, false, t0 + ms(300));
        assert_eq!(restarted.offset, px(0.));
        assert!(restarted.moving);
        // It runs a full 360 ms from the second refusal.
        assert!(state.update(refusal, false, t0 + ms(650)).moving);
        assert_eq!(state.update(refusal, false, t0 + ms(660)), Shake::REST);
    }

    #[test]
    fn a_control_drawn_after_the_refusal_does_not_replay_it() {
        let mut refusal = Refusal::default();
        refusal.raise();
        let mut state = ShakeState::new(refusal);
        assert_eq!(state.update(refusal, false, Instant::now()), Shake::REST);
    }

    #[test]
    fn under_reduced_motion_the_edge_flashes_in_place() {
        let t0 = Instant::now();
        let mut refusal = Refusal::default();
        let mut state = ShakeState::new(refusal);
        refusal.raise();
        let start = state.update(refusal, true, t0);
        assert_eq!(start.offset, px(0.));
        assert_eq!(start.flash, 1.);
        let mut previous = start.flash;
        for elapsed in (20..360).step_by(20) {
            let frame = state.update(refusal, true, t0 + ms(elapsed));
            assert_eq!(frame.offset, px(0.), "it never moves");
            assert!(frame.flash <= previous && frame.flash > 0., "{frame:?}");
            previous = frame.flash;
        }
        assert_eq!(state.update(refusal, true, t0 + ms(360)), Shake::REST);
    }

    #[test]
    fn the_count_wraps_instead_of_overflowing() {
        let mut refusal = Refusal(u32::MAX);
        refusal.raise();
        assert_eq!(refusal.count(), 0);
    }

    #[test]
    fn a_combined_refusal_plays_when_either_side_is_raised() {
        let t0 = Instant::now();
        let (mut own, mut owner) = (Refusal::default(), Refusal::default());
        let mut state = ShakeState::new(own.and(owner));
        own.raise();
        assert!(state.update(own.and(owner), false, t0).moving);
        assert_eq!(
            state.update(own.and(owner), false, t0 + ms(360)),
            Shake::REST
        );
        owner.raise();
        assert!(state.update(own.and(owner), false, t0 + ms(400)).moving);
        // Near the end of the count, the sum wraps and still changes.
        let mut high = Refusal(u32::MAX);
        let before = high.and(owner);
        high.raise();
        assert_ne!(high.and(owner), before);
    }
}
