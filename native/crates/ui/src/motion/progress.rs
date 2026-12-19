//! A value from 0 to 1 that can change direction at any moment.
//!
//! [`Progress`] is the clock-free core of presence and of any motion that
//! goes in and out: it is driven by the instants it is given, so tests run it
//! on synthetic time. A change of direction starts from the value as it is at
//! that instant, never from an end, and covers the remaining distance at the
//! pace a full change would have: reversing halfway takes half the time.

use gpui_kit::base::motion::Easing;
use std::time::{Duration, Instant};

/// How long a full change takes and how it is paced.
#[derive(Clone, Debug)]
pub struct Timing {
    pub duration: Duration,
    pub curve: Easing,
}

impl Timing {
    pub const fn new(duration: Duration, curve: Easing) -> Self {
        Self { duration, curve }
    }

    /// No time at all: the value adopts its target.
    pub const fn instant() -> Self {
        Self::new(Duration::ZERO, Easing::Linear)
    }
}

#[derive(Clone, Debug)]
pub struct Progress {
    from: f32,
    to: f32,
    start: Instant,
    /// The time this leg takes, already shortened by its distance.
    duration: Duration,
    curve: Easing,
}

impl Progress {
    /// At rest on `value`.
    pub fn at(value: f32, now: Instant) -> Self {
        Self {
            from: value,
            to: value,
            start: now,
            duration: Duration::ZERO,
            curve: Easing::Linear,
        }
    }

    /// The share of this leg that has passed at `now`, from 0 to 1.
    fn elapsed(&self, now: Instant) -> f32 {
        if self.duration.is_zero() {
            return 1.;
        }
        let elapsed = now.saturating_duration_since(self.start);
        (elapsed.as_secs_f32() / self.duration.as_secs_f32()).min(1.)
    }

    /// The value at `now`.
    pub fn value(&self, now: Instant) -> f32 {
        let elapsed = self.elapsed(now);
        if elapsed >= 1. {
            return self.to;
        }
        self.from + (self.to - self.from) * self.curve.sample(elapsed)
    }

    /// Where the value is heading.
    pub fn target(&self) -> f32 {
        self.to
    }

    /// Whether the value is still on its way at `now`.
    pub fn is_moving(&self, now: Instant) -> bool {
        self.from != self.to && self.elapsed(now) < 1.
    }

    /// Heads for `target` from the value it has at `now`. A change across
    /// the whole range takes `timing.duration`; a shorter one takes its share
    /// of it, so the pace is the same whichever end the value starts from.
    pub fn head_for(&mut self, target: f32, timing: &Timing, now: Instant) {
        if target == self.to {
            return;
        }
        let current = self.value(now);
        let distance = (target - current).abs().min(1.);
        *self = Self {
            from: current,
            to: target,
            start: now,
            duration: timing.duration.mul_f32(distance),
            curve: timing.curve.clone(),
        };
    }

    /// Adopts `value` at once.
    pub fn jump(&mut self, value: f32, now: Instant) {
        *self = Self::at(value, now);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ms(milliseconds: u64) -> Duration {
        Duration::from_millis(milliseconds)
    }

    fn linear(milliseconds: u64) -> Timing {
        Timing::new(ms(milliseconds), Easing::Linear)
    }

    fn close(a: f32, b: f32) -> bool {
        (a - b).abs() < 1e-4
    }

    #[test]
    fn a_change_follows_its_curve_and_lands_on_its_target() {
        let t0 = Instant::now();
        let mut progress = Progress::at(0., t0);
        assert!(!progress.is_moving(t0));
        progress.head_for(1., &Timing::new(ms(100), super::super::curve::EASE_OUT), t0);
        assert!(progress.is_moving(t0));
        assert_eq!(progress.value(t0), 0.);
        let quarter = progress.value(t0 + ms(25));
        assert!(quarter > 0.25, "ease-out leads a linear change: {quarter}");
        assert_eq!(progress.value(t0 + ms(100)), 1.);
        assert!(!progress.is_moving(t0 + ms(100)));
        assert_eq!(progress.value(t0 + ms(500)), 1.);
    }

    #[test]
    fn a_reversal_starts_from_the_current_value_and_takes_its_share_of_the_time() {
        let t0 = Instant::now();
        let mut progress = Progress::at(0., t0);
        progress.head_for(1., &linear(200), t0);
        let reversed_at = t0 + ms(50);
        assert!(close(progress.value(reversed_at), 0.25));
        progress.head_for(0., &linear(200), reversed_at);
        // No jump at the reversal.
        assert!(close(progress.value(reversed_at), 0.25));
        // A quarter of the range at the full pace: 50 ms.
        assert!(close(progress.value(reversed_at + ms(25)), 0.125));
        assert_eq!(progress.value(reversed_at + ms(50)), 0.);
        assert!(!progress.is_moving(reversed_at + ms(50)));
    }

    #[test]
    fn repeated_reversals_never_jump() {
        let t0 = Instant::now();
        let mut progress = Progress::at(0., t0);
        let mut now = t0;
        let mut target = 1.;
        for _ in 0..12 {
            let before = progress.value(now);
            progress.head_for(target, &linear(120), now);
            assert!(close(progress.value(now), before));
            now += ms(17);
            target = 1. - target;
        }
    }

    #[test]
    fn heading_for_the_current_target_keeps_the_running_change() {
        let t0 = Instant::now();
        let mut progress = Progress::at(0., t0);
        progress.head_for(1., &linear(100), t0);
        progress.head_for(1., &linear(1000), t0 + ms(40));
        assert!(close(progress.value(t0 + ms(50)), 0.5));
    }

    #[test]
    fn an_instant_timing_and_a_jump_adopt_the_target() {
        let t0 = Instant::now();
        let mut progress = Progress::at(0., t0);
        progress.head_for(1., &Timing::instant(), t0);
        assert_eq!(progress.value(t0), 1.);
        assert!(!progress.is_moving(t0));
        progress.head_for(0., &linear(100), t0);
        progress.jump(0.6, t0 + ms(10));
        assert_eq!(progress.value(t0 + ms(10)), 0.6);
        assert!(!progress.is_moving(t0 + ms(10)));
    }
}
