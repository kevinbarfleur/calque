//! Named curves, each the reference's own (motion inventory, section 2.3).
//!
//! A curve maps the share of a duration that has passed to the share of the
//! change that is done. Bézier curves are written with their control points as
//! CSS writes them, so they can be compared with the source.

use gpui_kit::base::motion::Easing;

const fn bezier(x1: f32, y1: f32, x2: f32, y2: f32) -> Easing {
    Easing::CubicBezier { x1, y1, x2, y2 }
}

/// CSS `ease-out`: menus and popovers, the dialog's opacity and scrim, the
/// field focus ring, the disclosure chevron (MOT-25, MOT-27, MOT-29).
pub const EASE_OUT: Easing = Easing::EaseOut;

/// CSS `ease-in`: the pending note under a sent message leaving (MOT-17).
pub const EASE_IN: Easing = Easing::EaseIn;

/// CSS `ease-in-out`: the select-mode slide and the mentions strip (MOT-05,
/// MOT-23).
pub const EASE_IN_OUT: Easing = Easing::EaseInOut;

/// CSS `ease`: the streaming block fade and the sheet backdrop (MOT-16,
/// MOT-30).
pub const EASE: Easing = Easing::Ease;

/// The reference's general timing helper, an ease-in-out quad: the
/// jump-to-latest button and the transcript tail following the composer
/// (MOT-12, MOT-15).
pub const IN_OUT_QUAD: Easing = bezier(0.455, 0.03, 0.515, 0.955);

/// Starts gently and lands softly: the sidebar content glide (MOT-01).
pub const GLIDE: Easing = bezier(0.2, 0., 0., 1.);

/// Ease-out cubic, `1 - (1 - t)^3`: the section pill (MOT-03).
pub const OUT_CUBIC: Easing = bezier(0.33, 1., 0.68, 1.);

/// Ease-out quint: the chip popover gliding between chips, the pending note
/// fading in (MOT-24, MOT-17).
pub const OUT_QUINT: Easing = bezier(0.22, 1., 0.36, 1.);

/// The dialog card rising into place (MOT-27).
pub const DIALOG: Easing = bezier(0.2, 0.9, 0.3, 1.);

/// The dialog's refusal shake (MOT-28).
pub const SHAKE: Easing = bezier(0.36, 0.07, 0.19, 0.97);

/// The pill toast arriving (MOT-32).
pub const TOAST_IN: Easing = bezier(0.2, 0.85, 0.35, 1.);

/// An exit that accelerates away: the pill toast leaving, the pending note
/// fading out (MOT-32, MOT-17).
pub const EXIT: Easing = bezier(0.4, 0., 1., 1.);

#[cfg(test)]
mod tests {
    use super::*;

    fn named() -> [(&'static str, Easing); 12] {
        [
            ("EASE_OUT", EASE_OUT),
            ("EASE_IN_OUT", EASE_IN_OUT),
            ("EASE", EASE),
            ("IN_OUT_QUAD", IN_OUT_QUAD),
            ("GLIDE", GLIDE),
            ("OUT_CUBIC", OUT_CUBIC),
            ("OUT_QUINT", OUT_QUINT),
            ("DIALOG", DIALOG),
            ("SHAKE", SHAKE),
            ("TOAST_IN", TOAST_IN),
            ("EXIT", EXIT),
            ("LINEAR", Easing::Linear),
        ]
    }

    #[test]
    fn every_curve_starts_at_rest_and_ends_on_its_target() {
        for (name, curve) in named() {
            assert!(curve.sample(0.).abs() < 1e-4, "{name} at 0");
            assert!((curve.sample(1.) - 1.).abs() < 1e-4, "{name} at 1");
        }
    }

    #[test]
    fn no_curve_overshoots_or_turns_back() {
        // A fade or a slide that passed its target would flash or bounce;
        // none of the reference's curves does.
        for (name, curve) in named() {
            let mut previous = 0.;
            for step in 0..=200 {
                let value = curve.sample(step as f32 / 200.);
                assert!(value >= previous - 1e-4, "{name} turns back at {step}/200");
                assert!((-1e-4..=1. + 1e-4).contains(&value), "{name} leaves 0..1");
                previous = value;
            }
        }
    }

    #[test]
    fn the_pill_curve_is_ease_out_cubic() {
        // The reference hands the pill's position over mid-flight with the
        // formula `1 - (1 - t)^3`, which this Bézier approximates.
        for step in 0..=20 {
            let t = step as f32 / 20.;
            let formula = 1. - (1. - t).powi(3);
            assert!(
                (OUT_CUBIC.sample(t) - formula).abs() < 0.02,
                "at {t}: {} against {formula}",
                OUT_CUBIC.sample(t)
            );
        }
    }

    #[test]
    fn decelerating_curves_lead_and_the_exit_lags() {
        for (name, curve) in [
            ("EASE_OUT", EASE_OUT),
            ("GLIDE", GLIDE),
            ("OUT_CUBIC", OUT_CUBIC),
            ("OUT_QUINT", OUT_QUINT),
            ("DIALOG", DIALOG),
            ("TOAST_IN", TOAST_IN),
        ] {
            assert!(curve.sample(0.5) > 0.6, "{name} is not decelerating");
        }
        assert!(EXIT.sample(0.5) < 0.4, "the exit should start slowly");
        // The in-out curves cross the middle near half time; the reference's
        // quad is a Bézier approximation, slightly ahead there.
        for (name, curve) in [("EASE_IN_OUT", EASE_IN_OUT), ("IN_OUT_QUAD", IN_OUT_QUAD)] {
            let half = curve.sample(0.5);
            assert!((half - 0.5).abs() < 0.03, "{name} at half time: {half}");
        }
    }

    #[test]
    fn the_glide_lands_most_of_its_travel_in_its_first_half() {
        // cubic-bezier(0.2, 0, 0, 1) is about 88% done at half time.
        let half = GLIDE.sample(0.5);
        assert!((0.85..0.91).contains(&half), "{half}");
    }
}
