//! Repeating motion, such as a working mark breathing or a skeleton's sheen,
//! that rests whenever nobody can see it.
//!
//! A repeating motion runs only while its element is on screen and its window
//! is active. Under reduced motion a decorative repeat ([`Effect::Repeat`],
//! such as a turning or breathing mark) rests too, while a calm pulse that
//! replaces a spinner under reduced motion declares itself a fade
//! ([`Effect::Fade`]) and keeps going. At rest it draws its still pose and
//! asks for no frame, so an inactive window costs nothing. It starts again
//! from the beginning of its cycle when it may run again.

use super::Effect;
use crate::interaction::child_id;
use gpui_kit::{App, ElementId, Window};
use std::time::{Duration, Instant};

/// Whether a repeating motion of kind `effect` may run, given whether its
/// element is `visible`, its window `active` and motion `reduced`.
pub fn runs_when(effect: Effect, visible: bool, active: bool, reduced: bool) -> bool {
    visible && active && effect.animates_when(reduced)
}

/// Whether a repeating motion of kind `effect` may run in `window` now.
/// `visible` is the caller's knowledge that its element is on screen, such as
/// a row inside the visible range of a list.
pub fn runs(effect: Effect, visible: bool, window: &Window, cx: &App) -> bool {
    runs_when(
        effect,
        visible,
        window.is_window_active(),
        super::policy::reduced(cx),
    )
}

/// The position in its cycle, from 0 to 1, of a repeating motion that takes
/// `period` per cycle, if it may `run` now. `None` means rest: draw the
/// still pose. While it runs it asks for the next frame.
pub fn cycle(
    id: impl Into<ElementId>,
    period: Duration,
    run: bool,
    window: &mut Window,
    cx: &mut App,
) -> Option<f32> {
    let now = cx.background_executor().now();
    let state = window.use_keyed_state(child_id(&id.into(), "cycle"), cx, |_, _| None::<Instant>);
    let started = state.update(cx, |started, _| {
        *started = if run {
            Some(started.unwrap_or(now))
        } else {
            None
        };
        *started
    })?;
    window.request_animation_frame();
    Some(phase(now.saturating_duration_since(started), period))
}

/// Where in a cycle of `period` the motion is after `elapsed`.
pub fn phase(elapsed: Duration, period: Duration) -> f32 {
    if period.is_zero() {
        return 0.;
    }
    let period = period.as_secs_f64();
    (elapsed.as_secs_f64().rem_euclid(period) / period) as f32
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn it_runs_only_when_seen_in_an_active_window_with_motion_allowed() {
        let repeat = Effect::Repeat;
        assert!(runs_when(repeat, true, true, false));
        assert!(!runs_when(repeat, false, true, false), "off screen");
        assert!(!runs_when(repeat, true, false, false), "inactive window");
        assert!(!runs_when(repeat, true, true, true), "reduced motion");
    }

    #[test]
    fn a_calm_pulse_keeps_going_under_reduced_motion_but_not_unseen() {
        let pulse = Effect::Fade;
        assert!(runs_when(pulse, true, true, true));
        assert!(!runs_when(pulse, false, true, true), "off screen");
        assert!(!runs_when(pulse, true, false, true), "inactive window");
    }

    #[test]
    fn the_phase_wraps_every_period() {
        let period = Duration::from_millis(1600);
        assert_eq!(phase(Duration::ZERO, period), 0.);
        assert!((phase(Duration::from_millis(400), period) - 0.25).abs() < 1e-6);
        assert!((phase(Duration::from_millis(2000), period) - 0.25).abs() < 1e-6);
        assert_eq!(phase(Duration::from_millis(500), Duration::ZERO), 0.);
    }
}
