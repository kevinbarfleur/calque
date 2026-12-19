//! A dwell that runs, holds and resumes on the instants it is given, so
//! tests drive it on synthetic time.
//!
//! A notice counts its dwell down only while it can be read: it holds while
//! the pointer rests on it, while the keyboard is in it, while its window is
//! in the background, and while it waits for room. Holding keeps what is
//! left; running again resumes from there, never from the start.

use std::time::{Duration, Instant};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Countdown {
    /// What was left when it last stopped; `None` never runs out.
    left: Option<Duration>,
    /// Since when it has been running, if it is.
    since: Option<Instant>,
}

impl Countdown {
    /// A held countdown of `dwell`. No dwell, or a zero one, never runs out
    /// (PRM-53: a non-positive duration never dismisses on its own).
    pub fn new(dwell: Option<Duration>) -> Self {
        Self {
            left: dwell.filter(|dwell| !dwell.is_zero()),
            since: None,
        }
    }

    /// What is left at `now`; `None` for a countdown that never runs out.
    pub fn remaining(&self, now: Instant) -> Option<Duration> {
        let left = self.left?;
        Some(match self.since {
            Some(since) => left.saturating_sub(now.saturating_duration_since(since)),
            None => left,
        })
    }

    #[cfg(test)]
    fn is_running(&self) -> bool {
        self.since.is_some()
    }

    /// Whether it has run out at `now`.
    pub fn is_over(&self, now: Instant) -> bool {
        self.remaining(now) == Some(Duration::ZERO)
    }

    /// Runs when `running`, holds otherwise. Asked for the state it is in,
    /// nothing changes, so a running countdown keeps its start.
    pub fn set_running(&mut self, running: bool, now: Instant) {
        match (running, self.since) {
            (true, None) => self.since = Some(now),
            (false, Some(_)) => {
                self.left = self.remaining(now);
                self.since = None;
            }
            _ => {}
        }
    }

    /// How long until it runs out, while it runs and can.
    pub fn due_in(&self, now: Instant) -> Option<Duration> {
        self.since?;
        self.remaining(now)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ms(milliseconds: u64) -> Duration {
        Duration::from_millis(milliseconds)
    }

    #[test]
    fn a_running_countdown_runs_out_after_its_dwell() {
        let t0 = Instant::now();
        let mut countdown = Countdown::new(Some(ms(4000)));
        assert!(!countdown.is_running());
        assert_eq!(countdown.due_in(t0), None, "a held countdown is never due");
        countdown.set_running(true, t0);
        assert_eq!(countdown.due_in(t0), Some(ms(4000)));
        assert!(!countdown.is_over(t0 + ms(3999)));
        assert!(countdown.is_over(t0 + ms(4000)));
        assert_eq!(countdown.remaining(t0 + ms(9000)), Some(Duration::ZERO));
    }

    #[test]
    fn holding_keeps_what_is_left_and_running_again_resumes_from_there() {
        let t0 = Instant::now();
        let mut countdown = Countdown::new(Some(ms(4000)));
        countdown.set_running(true, t0);
        countdown.set_running(false, t0 + ms(1000));
        assert_eq!(countdown.remaining(t0 + ms(60_000)), Some(ms(3000)));
        countdown.set_running(true, t0 + ms(60_000));
        assert_eq!(countdown.due_in(t0 + ms(61_000)), Some(ms(2000)));
        assert!(countdown.is_over(t0 + ms(63_000)));
    }

    #[test]
    fn asking_for_the_current_state_keeps_the_running_start() {
        let t0 = Instant::now();
        let mut countdown = Countdown::new(Some(ms(2500)));
        countdown.set_running(true, t0);
        countdown.set_running(true, t0 + ms(2000));
        assert_eq!(countdown.remaining(t0 + ms(2000)), Some(ms(500)));
        countdown.set_running(false, t0 + ms(2100));
        countdown.set_running(false, t0 + ms(2400));
        assert_eq!(countdown.remaining(t0 + ms(2400)), Some(ms(400)));
    }

    #[test]
    fn no_dwell_or_a_zero_one_never_runs_out() {
        let t0 = Instant::now();
        for dwell in [None, Some(Duration::ZERO)] {
            let mut countdown = Countdown::new(dwell);
            countdown.set_running(true, t0);
            assert_eq!(countdown.remaining(t0 + ms(3_600_000)), None);
            assert!(!countdown.is_over(t0 + ms(3_600_000)));
            assert_eq!(countdown.due_in(t0), None);
        }
    }
}
