//! Springs, described by how they feel and turned into the toolkit's policy.
//!
//! A spring has no end to schedule, so it is described by its response (the
//! period of one undamped oscillation) and its damping ratio, from which the
//! toolkit integrates it analytically: the motion does not depend on the
//! frame rate, and a spring redirected mid-flight keeps both its position and
//! its velocity. Every spring here is critically damped (ratio 1): it arrives
//! as fast as it can without passing its target.
//!
//! A timed role such as the sidebar glide is given as the moment the spring
//! has all but [`ARRIVAL`] of its travel behind it, which is when the eye
//! reads it as arrived; the remainder settles within the tolerance, in the
//! animated value's own units, and then the spring stops asking for frames.

use super::duration;
use gpui_kit::base::motion::Spring;
use gpui_kit::{SpringConfig, SpringState};
use std::f32::consts::TAU;
use std::time::Duration;

/// The share of its travel a spring has left when it counts as arrived.
pub const ARRIVAL: f32 = 0.01;

/// `ω t` at which a critically damped spring released from rest has
/// [`ARRIVAL`] of its travel left: the root of `(1 + x) e^-x = 0.01`.
const CRITICAL_ARRIVAL: f32 = 6.638_352;

/// The toolkit's default tolerance, for values that move between 0 and 1.
pub const UNIT_TOLERANCE: f32 = 0.001;

/// The tolerance for a value in logical pixels. A tenth of a pixel is below
/// one device pixel even at 200% scale, so the final adoption of the target
/// never shows, and the frames a sub-pixel tail would ask for are spared.
/// Chosen here: the inventory gives no rest threshold (section 9).
pub const PIXEL_TOLERANCE: f32 = 0.1;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SpringSpec {
    response: Duration,
    damping_ratio: f32,
    tolerance: f32,
}

impl SpringSpec {
    /// From the physical parameters a motion tool writes: stiffness `k`,
    /// damping coefficient `c` and mass `m`.
    pub fn physical(stiffness: f32, damping: f32, mass: f32) -> Self {
        let frequency = (stiffness / mass).sqrt();
        Self {
            response: Duration::from_secs_f32(TAU / frequency),
            damping_ratio: damping / (2. * (stiffness * mass).sqrt()),
            tolerance: UNIT_TOLERANCE,
        }
    }

    /// A critically damped spring that, released from rest, has all but
    /// [`ARRIVAL`] of its travel behind it after `arrival`: the spring
    /// counterpart of a timed change of that duration.
    pub fn arriving_in(arrival: Duration) -> Self {
        let frequency = CRITICAL_ARRIVAL / arrival.as_secs_f32();
        Self {
            response: Duration::from_secs_f32(TAU / frequency),
            damping_ratio: 1.,
            tolerance: UNIT_TOLERANCE,
        }
    }

    /// The settling tolerance, in the animated value's own units.
    pub fn tolerance(mut self, tolerance: f32) -> Self {
        self.tolerance = tolerance;
        self
    }

    /// For a value in logical pixels.
    pub fn in_pixels(self) -> Self {
        self.tolerance(PIXEL_TOLERANCE)
    }

    pub fn response(self) -> Duration {
        self.response
    }

    pub fn damping_ratio(self) -> f32 {
        self.damping_ratio
    }

    pub fn settling_tolerance(self) -> f32 {
        self.tolerance
    }

    /// The natural angular frequency, in radians per second.
    pub fn frequency(self) -> f32 {
        TAU / self.response.as_secs_f32()
    }

    /// The physics the toolkit integrates for this spring, on a unit mass,
    /// derived exactly as the toolkit derives it from the same policy.
    pub fn config(self) -> SpringConfig {
        let frequency = self.frequency();
        SpringConfig::new(
            frequency * frequency,
            2. * self.damping_ratio * frequency,
            1.,
        )
    }

    /// Where a spring released from rest at `from` stands after `elapsed`
    /// on its way to `to`.
    pub fn position(self, from: f32, to: f32, elapsed: Duration) -> f32 {
        let start = SpringState {
            position: from,
            velocity: 0.,
        };
        self.config()
            .step(start, to, elapsed.as_secs_f32())
            .position
    }

    /// How long a spring released from rest `travel` units from its target
    /// takes to come within its tolerance and stay there.
    pub fn settle_time(self, travel: f32) -> Duration {
        let start = SpringState {
            position: travel,
            velocity: 0.,
        };
        self.config().settle_time(start, 0., self.tolerance)
    }

    /// The toolkit's policy for this spring.
    pub fn policy(self) -> Spring {
        Spring::new(self.response)
            .with_damping(self.damping_ratio)
            .with_epsilon(self.tolerance)
    }
}

/// The reference spring: stiffness 225, damping 30, mass 1. Critically damped
/// (30 = 2 sqrt(225)), with a response of about 0.42 s. The reference moves
/// every desktop layout on it: list rows, heights, the pending note (MOT-04,
/// MOT-09, MOT-10, MOT-17).
pub fn reference() -> SpringSpec {
    SpringSpec::physical(225., 30., 1.)
}

/// The sidebar and the panes gliding to their new place: arrives in
/// [`duration::GLIDE`], over pixels (MOT-01; README, conflict C8).
pub fn glide() -> SpringSpec {
    SpringSpec::arriving_in(duration::GLIDE).in_pixels()
}

/// A selection indicator gliding to the chosen option: arrives in
/// [`duration::PILL`], over pixels (MOT-03).
pub fn pill() -> SpringSpec {
    SpringSpec::arriving_in(duration::PILL).in_pixels()
}

/// The thumb of a switch, from 0 to 1. The reference's plain switch motion
/// belongs to its framework and cannot be read; a switch thumb is a
/// selection moving, so it takes the reference's selection timing, the
/// pill's 220 ms (MOT-03, also MOT-05 and MOT-24).
pub fn thumb() -> SpringSpec {
    SpringSpec::arriving_in(duration::PILL)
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

    #[test]
    fn the_arrival_constant_solves_its_equation() {
        let x = CRITICAL_ARRIVAL;
        assert!(close((1. + x) * (-x).exp(), ARRIVAL, 1e-6));
    }

    #[test]
    fn the_reference_spring_is_critically_damped_with_a_042_second_response() {
        let spring = reference();
        assert!(close(spring.damping_ratio(), 1., 1e-6));
        assert!(close(spring.frequency(), 15., 1e-3));
        assert!(close(spring.response().as_secs_f32(), 0.4189, 1e-3));
        // The toolkit integrates the same physics as the reference's numbers.
        let (frequency, ratio) = spring.config().canonical();
        let (expected_frequency, expected_ratio) = SpringConfig::new(225., 30., 1.).canonical();
        assert!(close(frequency, expected_frequency, 1e-3));
        assert!(close(ratio, expected_ratio, 1e-5));
    }

    #[test]
    fn a_role_arrives_when_its_duration_says() {
        for (spring, arrival) in [(glide(), ms(240)), (pill(), ms(220)), (thumb(), ms(220))] {
            let at_arrival = spring.position(0., 1., arrival);
            assert!(close(at_arrival, 1. - ARRIVAL, 1e-4), "{at_arrival}");
            // Not before: a tenth earlier it is still visibly on its way.
            assert!(spring.position(0., 1., arrival.mul_f32(0.9)) < 0.985);
            assert!(close(spring.damping_ratio(), 1., 1e-6));
        }
    }

    #[test]
    fn a_critically_damped_spring_never_passes_its_target() {
        for spring in [reference(), glide(), pill(), thumb()] {
            let mut previous = 0.;
            for step in 0..=200 {
                let position = spring.position(0., 1., ms(step * 5));
                assert!(position <= 1. + 1e-5, "overshoot at {} ms", step * 5);
                assert!(
                    position >= previous - 1e-6,
                    "turned back at {} ms",
                    step * 5
                );
                previous = position;
            }
        }
    }

    #[test]
    fn a_redirected_spring_keeps_its_speed_and_turns_smoothly() {
        // Halfway to 300 px, the glide is sent back to 0. It keeps moving
        // forward for a moment, slows, and turns: velocity is continuous.
        let config = glide().config();
        let start = SpringState {
            position: 0.,
            velocity: 0.,
        };
        let midway = config.step(start, 300., 0.06);
        assert!(midway.velocity > 0.);
        let after = config.step(midway, 0., 0.004);
        assert!(after.position > midway.position, "it reversed on the spot");
        assert!(after.velocity < midway.velocity, "it did not start slowing");
        let settled = config.step(midway, 0., 1.);
        assert!(close(settled.position, 0., 0.1));
    }

    #[test]
    fn a_pixel_spring_stops_asking_for_frames_soon_after_it_arrives() {
        // Over 300 px a glide comes within a tenth of a pixel in about 380 ms;
        // at the toolkit's unit tolerance it would run far longer.
        let pixels = glide().settle_time(300.);
        assert!(pixels < ms(420), "{pixels:?}");
        let unit = glide().tolerance(UNIT_TOLERANCE).settle_time(300.);
        assert!(unit > pixels);
    }

    #[test]
    fn the_toolkit_policy_carries_the_spec() {
        let spec = glide();
        assert_eq!(spec.policy().epsilon(), PIXEL_TOLERANCE);
        assert_eq!(thumb().policy().epsilon(), UNIT_TOLERANCE);
    }
}
