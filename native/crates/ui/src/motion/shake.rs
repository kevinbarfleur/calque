//! The refusal shake's keyframes: a surface moving sideways once when what the
//! person did is refused, such as Escape on a dialog that must be answered.
//!
//! The reference's dialog refusal (PRM-38, MOT-28): -2 px at 15% and 85% of
//! the time, +4 px at 30% and 70%, -6 px at 45%, +6 px at 60%, and back to
//! its place at both ends, over 360 ms ([`super::duration::SHAKE`]). The
//! curve [`curve::SHAKE`] paces each step between two keyframes, as a CSS
//! animation's timing function does.
//!
//! Under reduced motion the shake does not play: it moves something. The
//! edge of the refused surface flashes the danger colour instead (12-gaps 3),
//! starting at full strength and fading over the shake's duration on the
//! same curve, since a colour change keeps its timing.
//!
//! [`crate::refusal`] plays these frames for any control: a text field, the
//! dialog card.

use super::curve;

/// The shake's keyframes: the share of the duration, then the sideways
/// offset in logical pixels (PRM-38, MOT-28).
pub const KEYFRAMES: [(f32, f32); 8] = [
    (0., 0.),
    (0.15, -2.),
    (0.30, 4.),
    (0.45, -6.),
    (0.60, 6.),
    (0.70, 4.),
    (0.85, -2.),
    (1., 0.),
];

/// The sideways offset, in logical pixels, at `progress` (0 to 1) through the
/// shake.
pub fn offset_at(progress: f32) -> f32 {
    let progress = progress.clamp(0., 1.);
    for pair in KEYFRAMES.windows(2) {
        let ((start, from), (end, to)) = (pair[0], pair[1]);
        if progress <= end {
            let step = (progress - start) / (end - start);
            return from + (to - from) * curve::SHAKE.sample(step);
        }
    }
    0.
}

/// The strength of the reduced-motion edge flash at `progress` (0 to 1)
/// through it: full at the start, gone at the end.
pub fn flash_at(progress: f32) -> f32 {
    1. - curve::SHAKE.sample(progress.clamp(0., 1.))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn close(a: f32, b: f32) -> bool {
        (a - b).abs() < 1e-3
    }

    #[test]
    fn the_keyframes_are_the_reference_offsets() {
        let offsets: Vec<f32> = KEYFRAMES.iter().map(|(_, offset)| *offset).collect();
        assert_eq!(offsets, [0., -2., 4., -6., 6., 4., -2., 0.]);
        // The keyframes run forward from the start to the end of the shake.
        assert!(KEYFRAMES.windows(2).all(|pair| pair[0].0 < pair[1].0));
        assert_eq!((KEYFRAMES[0].0, KEYFRAMES[7].0), (0., 1.));
    }

    #[test]
    fn the_shake_passes_through_every_keyframe() {
        for (at, offset) in KEYFRAMES {
            assert!(close(offset_at(at), offset), "{at}: {}", offset_at(at));
        }
        // Outside the shake, the surface is in its place.
        assert_eq!(offset_at(-1.), 0.);
        assert_eq!(offset_at(2.), 0.);
    }

    #[test]
    fn each_step_is_paced_by_the_reference_curve() {
        // Halfway between -6 at 45% and +6 at 60%, the curve decides where
        // the surface is: not the straight line's 0.
        let middle = offset_at(0.525);
        let expected = -6. + 12. * curve::SHAKE.sample(0.5);
        assert!(close(middle, expected), "{middle} against {expected}");
        // The offsets never leave the keyframes' range.
        for step in 0..=360 {
            let offset = offset_at(step as f32 / 360.);
            assert!((-6.001..=6.001).contains(&offset), "{offset} at {step}");
        }
    }

    #[test]
    fn the_flash_starts_full_and_fades_out() {
        assert_eq!(flash_at(0.), 1.);
        assert!(flash_at(1.).abs() < 1e-4);
        let mut previous = 1.;
        for step in 1..=20 {
            let flash = flash_at(step as f32 / 20.);
            assert!(flash <= previous, "{flash} after {previous}");
            previous = flash;
        }
    }
}
