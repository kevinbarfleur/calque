//! Named durations. Each cites the motion inventory entry it reproduces, or
//! says why the value is ours.
//!
//! How long something waits before it shows is in [`super::delay`]; how fast
//! a spring arrives is in [`super::springs`].

use std::time::Duration;

const fn ms(milliseconds: u64) -> Duration {
    Duration::from_millis(milliseconds)
}

/// The same frame: a press is acknowledged at once.
pub const INSTANT: Duration = Duration::ZERO;

// Pointer and focus feedback. The reference swaps hover and press fills
// instantly (inventory section 4); ours are timed, quick in and slower out,
// so a pointer sweeping a list leaves a soft trail instead of a flicker.

/// A fill appearing under the pointer, short enough to read as immediate.
pub const HOVER_IN: Duration = ms(70);
/// A fill leaving after the pointer.
pub const HOVER_OUT: Duration = ms(160);
/// The focus ring appearing and leaving (MOT-29: the field focus ring).
pub const FOCUS: Duration = ms(120);
/// A colour following a state change, such as a switch turning on.
pub const STATE_COLOR: Duration = ms(160);
/// Two colours trading places, such as a switch thumb against its track:
/// short, so the moment both pass through one tone lasts a frame or two.
pub const SWAP: Duration = ms(70);
/// A width following a value (DSH-12, DSH-18: "animate with the existing
/// colour timing").
pub const WIDTH: Duration = STATE_COLOR;
/// The ring around a composer card that files are dragged over, fading in
/// and out (06-gaps 6: "fading in over 120 ms", better than CMP-02, whose
/// ring swaps with no transition).
pub const DROP_RING: Duration = ms(120);

// Overlays.

/// A menu or popover opening and closing (MOT-25).
pub const MENU: Duration = ms(120);
/// The shared chip popover moving and resizing between chips (MOT-24).
pub const CHIP_GLIDE: Duration = ms(220);
/// The chip popover's previous content fading out (MOT-24).
pub const CHIP_CONTENT_OUT: Duration = ms(160);
/// The chip popover's new content fading in (MOT-24).
pub const CHIP_CONTENT_IN: Duration = ms(220);
/// The dialog's scrim fading in and out (MOT-27).
pub const DIALOG_SCRIM: Duration = ms(220);
/// The dialog card's opacity (MOT-27).
pub const DIALOG_FADE: Duration = ms(200);
/// The dialog card's rise (MOT-27).
pub const DIALOG_MOVE: Duration = ms(220);
/// The refusal shake of a dialog that cannot be dismissed (MOT-28).
pub const SHAKE: Duration = ms(360);
/// A toast card arriving (12-gaps 4; the reference's is the framework's and
/// cannot be read, MOT-33).
pub const TOAST_IN: Duration = ms(200);
/// A toast card leaving (12-gaps 4).
pub const TOAST_OUT: Duration = ms(160);
/// The undo pill arriving (MOT-32).
pub const PILL_TOAST_IN: Duration = ms(220);
/// The undo pill leaving (MOT-32).
pub const PILL_TOAST_OUT: Duration = ms(200);

// Dwells: how long a transient surface stays. They are no motion, so they
// hold under reduced motion; they are kept here with the other timings.

/// How long a toast stays (PRM-51, MOT-33).
pub const TOAST_DWELL: Duration = ms(4000);
/// How long a strong agent alert's toast stays (PRM-52, MOT-33).
pub const TOAST_STRONG_DWELL: Duration = ms(8000);
/// How long the undo pill stays (PRM-53, MOT-32).
pub const PILL_DWELL: Duration = ms(2500);
/// How long the undo pill of a Done or a Snooze in "Needs attention" stays
/// (ROW-27: 6 s, the toast's own default being 2.5 s).
pub const TRIAGE_DWELL: Duration = ms(6000);

// Layout.

/// The sidebar and the panes gliding to their new place (MOT-01); the
/// target arrival of the glide spring (README, conflict C8).
pub const GLIDE: Duration = ms(240);
/// The selection pill gliding to a new section (MOT-03).
pub const PILL: Duration = ms(220);
/// A transcript row that arrives after the chat opened, fading in as it
/// rises (12-gaps 6, adapting MOT-09).
pub const ROW_ARRIVAL: Duration = ms(180);
/// The disclosure chevron turning (MOT-29).
pub const CHEVRON: Duration = ms(160);
/// The pending note under a sent message fading (MOT-17).
pub const NOTE_FADE: Duration = ms(180);
/// The transcript's end following the composer's height (MOT-15).
pub const COMPOSER_RESERVE: Duration = ms(200);
/// An animated scroll, such as the jump to the end (12-gaps 6: "about
/// 250 ms"; the reference's is the framework's, MOT-13).
pub const SCROLL: Duration = ms(250);
/// The jump-to-latest button arriving (MOT-12).
pub const JUMP_IN: Duration = ms(160);
/// The jump-to-latest button leaving (MOT-12).
pub const JUMP_OUT: Duration = ms(140);

// Loading and appearance.

/// A loader fading in once its delay has passed (12-gaps 5).
pub const LOADER_FADE: Duration = ms(120);
/// The image viewer and its veil fading in and out (09-gaps 11: 120 ms).
pub const VIEWER_FADE: Duration = ms(120);
/// A skeleton giving way to its content (12-gaps 5).
pub const CROSSFADE: Duration = ms(160);
/// Every colour of the theme crossfading on a scheme change (README,
/// default 47 and conflict C9).
pub const SCHEME: Duration = ms(240);

// Repeating motion: periods of things that loop while they can be seen.

/// One beat of the working mark, a breath then a rest: the reference grid's
/// beat (MOT-19, CHP-06), kept as the timing of our mark (README, conflict
/// C7).
pub const MARK_BEAT: Duration = ms(1600);
/// The breathing part of a mark's beat: 52 percent of it, as long as the
/// grid's turn (MOT-19: the turn reaches 360 degrees at 52 percent of the
/// loop).
pub const MARK_BREATH: Duration = ms(832);
/// How often a breathing mark wakes its view. Ours: about 31 frames a
/// second, about 6 percent of strength at most from one to the next, at half
/// the redraws of a 60 Hz display. It divides the breath (26 ticks) and the
/// beat (50), so ticks land on both ends.
pub const MARK_TICK: Duration = ms(32);
/// After this long the loader's comet repeats exactly, 85 turns and 42
/// surges later (MOT-40; the rates are in [`super::comet`]), so a repeating
/// cycle of this period plays it without a seam.
pub const LOADER_CYCLE: Duration = Duration::from_secs(100);
/// One breath of the reduced-motion loader: one surge of the full motion,
/// 1 / 0.42 s. Ours: the reference has no reduced-motion branch.
pub const LOADER_BREATH: Duration = ms(2381);
/// One crossing of a loading surface's sheen, linear, looping (MOT-41).
pub const SHEEN: Duration = ms(2800);

#[cfg(test)]
mod tests {
    use super::*;

    /// The periods taken over from the working mark, the loader and the
    /// skeleton (task-136), at the values those modules had.
    #[test]
    fn the_moved_periods_are_kept() {
        assert_eq!(MARK_BEAT, ms(1600));
        assert_eq!(MARK_BREATH, ms(832));
        assert_eq!(MARK_BREATH.as_nanos() * 100, MARK_BEAT.as_nanos() * 52);
        assert_eq!(MARK_TICK, ms(32));
        assert_eq!(MARK_BREATH.as_nanos() % MARK_TICK.as_nanos(), 0);
        assert_eq!(MARK_BEAT.as_nanos() % MARK_TICK.as_nanos(), 0);
        assert_eq!(LOADER_CYCLE, Duration::from_secs(100));
        assert_eq!(LOADER_BREATH, ms(2381));
        assert_eq!(SHEEN, ms(2800));
    }

    /// The dwells taken over from the toast and the undo pill (task-143).
    #[test]
    fn the_moved_dwells_are_kept() {
        assert_eq!(TOAST_DWELL, ms(4000));
        assert_eq!(TOAST_STRONG_DWELL, ms(8000));
        assert_eq!(TOAST_STRONG_DWELL, TOAST_DWELL * 2);
        assert_eq!(PILL_DWELL, ms(2500));
        assert_eq!(TRIAGE_DWELL, ms(6000));
        // A pill offers to take something back: it goes sooner than a toast.
        assert!(PILL_DWELL < TOAST_DWELL);
    }
}
