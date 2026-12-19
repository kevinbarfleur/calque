//! The loader's comet (MOT-40): how fast its head turns and how its tail
//! breathes.
//!
//! The reference drives its shader with these rates; the unit of its clock
//! is presumed to be seconds, which gives about one turn every 1.2 s. They
//! are rates, not durations: the motion repeats exactly only because 85
//! turns and 42 surges both fit [`super::duration::LOADER_CYCLE`], which a
//! rounded period per turn would lose.

/// Turns of the head per second.
pub const HEAD_SPEED: f64 = 0.85;
/// The surge of the head, in radians.
pub const SURGE: f64 = 0.5;
/// How often the surge comes, per second. The tail breathes on the same beat.
pub const SURGE_RATE: f64 = 0.42;
/// The tail's mean length, in turns.
pub const TAIL_MEAN: f64 = 0.30;
/// How far the tail's length swings either side of its mean, in turns.
pub const TAIL_SWING: f64 = 0.16;
/// How far the tail's breath leads the surge, in radians.
pub const TAIL_LEAD: f64 = 1.2;

#[cfg(test)]
mod tests {
    use super::*;
    use crate::motion::duration::{LOADER_BREATH, LOADER_CYCLE};

    fn close(a: f64, b: f64) -> bool {
        (a - b).abs() < 1e-9
    }

    /// The rates taken over from the loader (task-136), at the values it had.
    #[test]
    fn the_moved_rates_are_kept() {
        assert_eq!((HEAD_SPEED, SURGE, SURGE_RATE), (0.85, 0.5, 0.42), "MOT-40");
        assert_eq!((TAIL_MEAN, TAIL_SWING, TAIL_LEAD), (0.30, 0.16, 1.2));
    }

    #[test]
    fn whole_turns_and_surges_fit_the_cycle() {
        let seconds = LOADER_CYCLE.as_secs_f64();
        assert!(close(HEAD_SPEED * seconds, 85.));
        assert!(close(SURGE_RATE * seconds, 42.));
        // The reduced-motion breath lasts one surge, to the millisecond.
        assert_eq!(
            LOADER_BREATH.as_millis(),
            (1000. / SURGE_RATE).round() as u128
        );
        // The tail stays between 0.14 and 0.46 of a turn.
        assert!(close(TAIL_MEAN - TAIL_SWING, 0.14));
        assert!(close(TAIL_MEAN + TAIL_SWING, 0.46));
    }
}
