//! Waiting before showing, so a short wait shows nothing.
//!
//! A loader that appeared and vanished within a blink would read as a flicker,
//! so it waits [`LOADER`] before it shows. A hover that only passes over a
//! row should not start work, so a preload waits [`HOVER_PRELOAD`] for the
//! pointer to settle. Delays are not motion: they hold under reduced motion.
//!
//! [`appear_after`] answers, while rendering, whether an element has waited
//! long enough, and wakes its view when it has: no frame is drawn while it
//! waits. [`Pending`] runs an action after a delay unless it is cancelled
//! first. [`Gate`] is the clock-free core of both.

use crate::interaction::child_id;
use gpui_kit::{App, Context, ElementId, Task, Window};
use std::time::{Duration, Instant};

/// A loader or a skeleton stays hidden this long (MOT-40, MOT-41: desktop).
pub const LOADER: Duration = Duration::from_millis(200);

/// The note under a sent message waits this long before it springs in, so
/// a state that passes within a blink, such as an idle chat's message
/// delivered at once, shows no note at all (ours, as the loader's: the
/// reference animates every note, MOT-17).
pub const NOTE: Duration = LOADER;

/// A pointer resting on a row this long starts preloading it (inventory
/// section 5: hover preload, mouse only, cancelled on leave).
pub const HOVER_PRELOAD: Duration = Duration::from_millis(50);

/// A wait this long adds a notice that it is taking longer than usual
/// (MOT-42).
pub const SLOW_NOTICE: Duration = Duration::from_secs(20);

/// A transient condition, such as a reconnect, lasts this long before its
/// connection notice shows: "a reconnect that settles this fast is not worth
/// a notice" (PLT-30). Urgent conditions show at once.
pub const NOTICE_GRACE: Duration = Duration::from_millis(2500);

/// Since when something has been wanted, if it is.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Gate {
    since: Option<Instant>,
}

impl Gate {
    /// Records whether the thing is wanted at `now`. The wait starts when it
    /// becomes wanted and is forgotten when it no longer is.
    pub fn update(&mut self, wanted: bool, now: Instant) {
        match (wanted, self.since) {
            (true, None) => self.since = Some(now),
            (false, Some(_)) => self.since = None,
            _ => {}
        }
    }

    /// How much of `delay` is left at `now`: `None` when nothing is wanted,
    /// zero once the delay has passed.
    pub fn remaining(&self, delay: Duration, now: Instant) -> Option<Duration> {
        let since = self.since?;
        Some(delay.saturating_sub(now.saturating_duration_since(since)))
    }

    /// Whether the thing has been wanted for at least `delay` at `now`.
    pub fn is_open(&self, delay: Duration, now: Instant) -> bool {
        self.remaining(delay, now) == Some(Duration::ZERO)
    }
}

struct Waiting {
    gate: Gate,
    /// Wakes the view when the delay ends. Dropping it cancels the wake.
    wake: Option<Task<()>>,
}

/// Whether the element named `id`, wanted since `wanted` last became true,
/// has waited `delay`. Call it on every frame while rendering, also while it
/// is not wanted. While it waits, the view is woken once, when the delay ends.
pub fn appear_after(
    id: impl Into<ElementId>,
    wanted: bool,
    delay: Duration,
    window: &mut Window,
    cx: &mut App,
) -> bool {
    let now = cx.background_executor().now();
    let state = window.use_keyed_state(child_id(&id.into(), "delay"), cx, |_, _| Waiting {
        gate: Gate::default(),
        wake: None,
    });
    let (open, remaining, waking) = state.update(cx, |waiting, _| {
        waiting.gate.update(wanted, now);
        let open = waiting.gate.is_open(delay, now);
        if open || !wanted {
            waiting.wake = None;
        }
        (
            open,
            waiting.gate.remaining(delay, now),
            waiting.wake.is_some(),
        )
    });
    if let Some(remaining) = remaining.filter(|_| !open && !waking) {
        let view = window.current_view();
        let wake = window.spawn(cx, async move |cx| {
            cx.background_executor().timer(remaining).await;
            cx.update(|_, cx| cx.notify(view)).ok();
        });
        state.update(cx, |waiting, _| waiting.wake = Some(wake));
    }
    open
}

/// An action that runs after a delay unless it is cancelled first, such as a
/// preload started by a hover. Scheduling again restarts the wait.
#[derive(Default)]
pub struct Pending {
    task: Option<Task<()>>,
}

impl Pending {
    /// Runs `run` on the view after `delay`, unless [`Self::cancel`] is
    /// called or this is dropped before then.
    pub fn schedule<V: 'static>(
        &mut self,
        delay: Duration,
        cx: &mut Context<V>,
        run: impl FnOnce(&mut V, &mut Context<V>) + 'static,
    ) {
        self.task = Some(cx.spawn(async move |view, cx| {
            cx.background_executor().timer(delay).await;
            view.update(cx, run).ok();
        }));
    }

    pub fn cancel(&mut self) {
        self.task = None;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ms(milliseconds: u64) -> Duration {
        Duration::from_millis(milliseconds)
    }

    #[test]
    fn a_gate_opens_once_its_delay_has_passed() {
        let t0 = Instant::now();
        let mut gate = Gate::default();
        assert_eq!(gate.remaining(LOADER, t0), None);
        assert!(!gate.is_open(LOADER, t0));
        gate.update(true, t0);
        assert_eq!(gate.remaining(LOADER, t0), Some(ms(200)));
        assert!(!gate.is_open(LOADER, t0 + ms(199)));
        assert_eq!(gate.remaining(LOADER, t0 + ms(150)), Some(ms(50)));
        assert!(gate.is_open(LOADER, t0 + ms(200)));
        assert!(gate.is_open(LOADER, t0 + ms(5000)));
    }

    #[test]
    fn staying_wanted_keeps_the_first_moment() {
        let t0 = Instant::now();
        let mut gate = Gate::default();
        gate.update(true, t0);
        gate.update(true, t0 + ms(120));
        assert!(gate.is_open(LOADER, t0 + ms(200)));
    }

    #[test]
    fn a_wait_that_ends_early_starts_again_from_zero() {
        let t0 = Instant::now();
        let mut gate = Gate::default();
        gate.update(true, t0);
        gate.update(false, t0 + ms(150));
        assert_eq!(gate.remaining(LOADER, t0 + ms(150)), None);
        gate.update(true, t0 + ms(160));
        assert!(!gate.is_open(LOADER, t0 + ms(300)));
        assert!(gate.is_open(LOADER, t0 + ms(360)));
    }

    #[test]
    fn the_delays_take_the_reference_values() {
        assert_eq!(LOADER, ms(200));
        assert_eq!(HOVER_PRELOAD, ms(50));
        assert_eq!(NOTICE_GRACE, ms(2500));
        assert_eq!(SLOW_NOTICE, ms(20_000));
        // A notice that waits out its grace has long passed the loader's
        // delay, and comes well before the slow notice.
        assert!(LOADER < NOTICE_GRACE && NOTICE_GRACE < SLOW_NOTICE);
    }

    #[test]
    fn a_zero_delay_opens_at_once() {
        let t0 = Instant::now();
        let mut gate = Gate::default();
        gate.update(true, t0);
        assert!(gate.is_open(Duration::ZERO, t0));
    }
}
