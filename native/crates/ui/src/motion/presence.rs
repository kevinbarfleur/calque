//! Enter and exit for things that come and go: menus, dialogs, toasts, the
//! jump button.
//!
//! A presence keeps its element drawn while it leaves, so the exit can play,
//! and gives the opacity and the offset to draw it with. Two values move: the
//! fade, and the travel from the offset the element enters from to its place.
//! Each has its own timing in each direction, so a dialog's card can fade in
//! 200 ms while it rises in 220 ms. A presence sent back mid-way turns around
//! from where it is (see [`Progress`]).
//!
//! Under reduced motion the fade keeps its timing and the element stays in
//! place: it appears and leaves without moving.
//!
//! The toolkit has a presence of its own, which finishes at once under reduced
//! motion, fade included; this one follows the design system's rule.

use super::progress::{Progress, Timing};
use super::{curve, duration, policy};
use crate::interaction::child_id;
use gpui_kit::{App, ElementId, Pixels, Point, Window, point, px};
use std::time::Instant;

/// How an element arrives and leaves.
#[derive(Clone, Debug)]
pub struct Appearance {
    pub fade_in: Timing,
    pub fade_out: Timing,
    pub move_in: Timing,
    pub move_out: Timing,
    /// Where the element is drawn when it is about to arrive or has just
    /// left, relative to its place, in logical pixels.
    pub offset: Point<Pixels>,
}

impl Appearance {
    /// A fade only, the same both ways.
    pub fn fade(timing: Timing) -> Self {
        Self {
            fade_in: timing.clone(),
            fade_out: timing.clone(),
            move_in: timing.clone(),
            move_out: timing,
            offset: point(px(0.), px(0.)),
        }
    }

    /// Moves in from `offset` with the fade's timing.
    pub fn moving(fade_in: Timing, fade_out: Timing, offset: Point<Pixels>) -> Self {
        Self {
            move_in: fade_in.clone(),
            move_out: fade_out.clone(),
            fade_in,
            fade_out,
            offset,
        }
    }

    pub fn with_offset(mut self, offset: Point<Pixels>) -> Self {
        self.offset = offset;
        self
    }

    /// A menu or popover: 120 ms ease-out both ways (MOT-25), coming 4 px
    /// from the side of its anchor (12-gaps 1). The offset suits a menu
    /// below its trigger; one placed above uses `with_offset(point(px(0.),
    /// px(4.)))`.
    pub fn menu() -> Self {
        let timing = Timing::new(duration::MENU, curve::EASE_OUT);
        Self::moving(timing.clone(), timing, point(px(0.), px(-4.)))
    }

    /// A dialog card: opacity over 200 ms ease-out and a 6 px rise over
    /// 220 ms, reversed on exit (MOT-27). The reference also scales the card
    /// from 0.965; our renderer cannot scale a subtree, so it rises only
    /// (12-gaps 3).
    pub fn dialog() -> Self {
        let fade = Timing::new(duration::DIALOG_FADE, curve::EASE_OUT);
        let rise = Timing::new(duration::DIALOG_MOVE, curve::DIALOG);
        Self {
            fade_in: fade.clone(),
            fade_out: fade,
            move_in: rise.clone(),
            move_out: rise,
            offset: point(px(0.), px(6.)),
        }
    }

    /// The veil behind a dialog: 220 ms ease-out both ways (MOT-27).
    pub fn scrim() -> Self {
        Self::fade(Timing::new(duration::DIALOG_SCRIM, curve::EASE_OUT))
    }

    /// The image viewer, its veil and its chrome: 120 ms ease-out both
    /// ways, in place (09-gaps 11; the reference's viewer motion is the
    /// framework's, not recorded).
    pub fn viewer() -> Self {
        Self::fade(Timing::new(duration::VIEWER_FADE, curve::EASE_OUT))
    }

    /// The jump-to-latest button: 160 ms in, 140 ms out on the reference's
    /// in-out curve (MOT-12), rising 12 px (12-gaps 6; the reference rises 25).
    pub fn jump() -> Self {
        Self::moving(
            Timing::new(duration::JUMP_IN, curve::IN_OUT_QUAD),
            Timing::new(duration::JUMP_OUT, curve::IN_OUT_QUAD),
            point(px(0.), px(12.)),
        )
    }

    /// A toast card: in from 12 px to the right over 200 ms ease-out, out
    /// over 160 ms (12-gaps 4).
    pub fn toast() -> Self {
        Self::moving(
            Timing::new(duration::TOAST_IN, curve::EASE_OUT),
            Timing::new(duration::TOAST_OUT, curve::EASE_OUT),
            point(px(12.), px(0.)),
        )
    }

    /// The undo pill: rises 16 px over 220 ms and leaves over 200 ms
    /// accelerating away (MOT-32).
    pub fn pill_toast() -> Self {
        Self::moving(
            Timing::new(duration::PILL_TOAST_IN, curve::TOAST_IN),
            Timing::new(duration::PILL_TOAST_OUT, curve::EXIT),
            point(px(0.), px(16.)),
        )
    }

    /// A transcript row arriving after the chat opened: fades in as it rises
    /// 6 px over 180 ms (12-gaps 6). The curve is ours: the inventory names
    /// none, and ease-out matches every other arrival.
    pub fn row() -> Self {
        let timing = Timing::new(duration::ROW_ARRIVAL, curve::EASE_OUT);
        Self::moving(timing.clone(), timing, point(px(0.), px(6.)))
    }

    /// The note under a message on its way: its text fades in over 180 ms
    /// ease-out and out over 180 ms ease-in, in place (MOT-17); its height
    /// rides the layout spring ([`super::reveal`]).
    pub fn note() -> Self {
        Self::fade(Timing::new(duration::NOTE_FADE, curve::EASE_OUT))
            .fading_out(Timing::new(duration::NOTE_FADE, curve::EASE_IN))
    }

    /// The same, leaving with another fade.
    pub fn fading_out(mut self, timing: Timing) -> Self {
        self.fade_out = timing.clone();
        self.move_out = timing;
        self
    }

    /// A loader or a skeleton once its delay has passed: a 120 ms fade
    /// (12-gaps 5).
    pub fn loader() -> Self {
        Self::fade(Timing::new(duration::LOADER_FADE, curve::EASE_OUT))
    }
}

/// Where a presence is in its life.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Phase {
    Entering,
    Present,
    Exiting,
    Absent,
}

/// What to draw on this frame.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Frame {
    pub phase: Phase,
    /// Multiply the element's opacity by this.
    pub opacity: f32,
    /// Draw the element this far from its place.
    pub offset: Point<Pixels>,
}

impl Frame {
    /// Whether the element is drawn at all.
    pub fn is_drawn(&self) -> bool {
        self.phase != Phase::Absent
    }

    /// Whether the next frame will differ from this one.
    pub fn is_moving(&self) -> bool {
        matches!(self.phase, Phase::Entering | Phase::Exiting)
    }
}

/// The clock-free state of one presence.
#[derive(Clone, Debug)]
pub struct PresenceState {
    present: bool,
    fade: Progress,
    travel: Progress,
}

impl PresenceState {
    /// Absent, so the first time it is wanted it enters.
    pub fn absent(now: Instant) -> Self {
        Self {
            present: false,
            fade: Progress::at(0., now),
            travel: Progress::at(0., now),
        }
    }

    /// Already in place, without an entrance.
    pub fn present(now: Instant) -> Self {
        Self {
            present: true,
            fade: Progress::at(1., now),
            travel: Progress::at(1., now),
        }
    }

    /// Advances to `now`, heading for `present`, and returns what to draw.
    pub fn update(
        &mut self,
        present: bool,
        appearance: &Appearance,
        reduced: bool,
        now: Instant,
    ) -> Frame {
        let target = if present { 1. } else { 0. };
        let (fade, travel) = if present {
            (&appearance.fade_in, &appearance.move_in)
        } else {
            (&appearance.fade_out, &appearance.move_out)
        };
        self.present = present;
        self.fade.head_for(target, fade, now);
        if reduced {
            // In place for as long as it is drawn.
            self.travel.jump(1., now);
        } else {
            self.travel.head_for(target, travel, now);
        }

        let moving = self.fade.is_moving(now) || self.travel.is_moving(now);
        let phase = match (present, moving) {
            (true, true) => Phase::Entering,
            (true, false) => Phase::Present,
            (false, true) => Phase::Exiting,
            (false, false) => Phase::Absent,
        };
        if phase == Phase::Absent {
            // Gone: the next entrance starts from the offset, even if this
            // exit was made in place.
            self.fade.jump(0., now);
            self.travel.jump(0., now);
        }
        let remaining = 1. - self.travel.value(now);
        Frame {
            phase,
            opacity: self.fade.value(now).clamp(0., 1.),
            offset: point(
                appearance.offset.x * remaining,
                appearance.offset.y * remaining,
            ),
        }
    }
}

/// The frame of the presence named `id`, heading for `present`. Call it on
/// every frame, also while the element is absent, so its state lives on, and
/// draw the element only when [`Frame::is_drawn`].
pub fn presence(
    id: impl Into<ElementId>,
    present: bool,
    appearance: &Appearance,
    window: &mut Window,
    cx: &mut App,
) -> Frame {
    let now = cx.background_executor().now();
    let reduced = policy::reduced(cx);
    let state = window.use_keyed_state(child_id(&id.into(), "presence"), cx, |_, _| {
        PresenceState::absent(now)
    });
    let frame = state.update(cx, |state, _| {
        state.update(present, appearance, reduced, now)
    });
    if frame.is_moving() {
        window.request_animation_frame();
    }
    frame
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;

    fn ms(milliseconds: u64) -> Duration {
        Duration::from_millis(milliseconds)
    }

    #[test]
    fn an_overlay_enters_from_its_offset_and_settles_in_place() {
        let t0 = Instant::now();
        let menu = Appearance::menu();
        let mut state = PresenceState::absent(t0);
        let first = state.update(true, &menu, false, t0);
        assert_eq!(first.phase, Phase::Entering);
        assert_eq!(first.opacity, 0.);
        assert_eq!(first.offset, point(px(0.), px(-4.)));
        let midway = state.update(true, &menu, false, t0 + ms(60));
        assert!(midway.opacity > 0.5 && midway.opacity < 1.);
        assert!(midway.offset.y > px(-4.) && midway.offset.y < px(0.));
        let settled = state.update(true, &menu, false, t0 + ms(120));
        assert_eq!(settled.phase, Phase::Present);
        assert_eq!(settled.opacity, 1.);
        assert_eq!(settled.offset, point(px(0.), px(0.)));
    }

    #[test]
    fn an_exit_stays_drawn_until_it_has_played() {
        let t0 = Instant::now();
        let jump = Appearance::jump();
        let mut state = PresenceState::present(t0);
        let leaving = state.update(false, &jump, false, t0);
        assert_eq!(leaving.phase, Phase::Exiting);
        assert!(leaving.is_drawn());
        let before_end = state.update(false, &jump, false, t0 + ms(139));
        assert!(before_end.is_drawn());
        let gone = state.update(false, &jump, false, t0 + ms(140));
        assert_eq!(gone.phase, Phase::Absent);
        assert!(!gone.is_drawn());
    }

    #[test]
    fn the_entrance_and_the_exit_keep_their_own_timings() {
        let t0 = Instant::now();
        let jump = Appearance::jump();
        let mut state = PresenceState::absent(t0);
        state.update(true, &jump, false, t0);
        assert_eq!(
            state.update(true, &jump, false, t0 + ms(159)).phase,
            Phase::Entering
        );
        assert_eq!(
            state.update(true, &jump, false, t0 + ms(160)).phase,
            Phase::Present
        );
        // A dialog's card fades in 200 ms while it rises in 220 ms.
        let dialog = Appearance::dialog();
        let mut card = PresenceState::absent(t0);
        card.update(true, &dialog, false, t0);
        let faded = card.update(true, &dialog, false, t0 + ms(200));
        assert_eq!(faded.opacity, 1.);
        assert!(faded.offset.y > px(0.));
        assert_eq!(faded.phase, Phase::Entering);
        assert_eq!(
            card.update(true, &dialog, false, t0 + ms(220)).phase,
            Phase::Present
        );
    }

    #[test]
    fn closing_mid_entrance_turns_back_from_where_it_is() {
        let t0 = Instant::now();
        let menu = Appearance::menu();
        let mut state = PresenceState::absent(t0);
        state.update(true, &menu, false, t0);
        let at_turn = state.update(true, &menu, false, t0 + ms(40));
        let turned = state.update(false, &menu, false, t0 + ms(40));
        assert_eq!(turned.opacity, at_turn.opacity);
        assert_eq!(turned.offset, at_turn.offset);
        assert_eq!(turned.phase, Phase::Exiting);
        // It had come part of the way, so it leaves in less than a full exit.
        let gone = state.update(false, &menu, false, t0 + ms(40 + 120));
        assert_eq!(gone.phase, Phase::Absent);
    }

    #[test]
    fn under_reduced_motion_it_fades_in_place() {
        let t0 = Instant::now();
        let dialog = Appearance::dialog();
        let mut state = PresenceState::absent(t0);
        let first = state.update(true, &dialog, true, t0);
        assert_eq!(first.offset, point(px(0.), px(0.)));
        assert_eq!(first.opacity, 0.);
        assert_eq!(first.phase, Phase::Entering);
        let midway = state.update(true, &dialog, true, t0 + ms(100));
        assert!(midway.opacity > 0. && midway.opacity < 1.);
        assert_eq!(midway.offset, point(px(0.), px(0.)));
        state.update(true, &dialog, true, t0 + ms(200));
        let leaving = state.update(false, &dialog, true, t0 + ms(300));
        assert_eq!(leaving.offset, point(px(0.), px(0.)));
        assert_eq!(leaving.phase, Phase::Exiting);
        let gone = state.update(false, &dialog, true, t0 + ms(500));
        assert_eq!(gone.phase, Phase::Absent);
        // With motion allowed again, the next entrance travels.
        let again = state.update(true, &dialog, false, t0 + ms(600));
        assert_eq!(again.offset, point(px(0.), px(6.)));
    }

    #[test]
    fn reduced_motion_arriving_mid_flight_puts_it_in_place() {
        let t0 = Instant::now();
        let toast = Appearance::toast();
        let mut state = PresenceState::absent(t0);
        state.update(true, &toast, false, t0);
        let moving = state.update(true, &toast, false, t0 + ms(50));
        assert!(moving.offset.x > px(0.));
        let reduced = state.update(true, &toast, true, t0 + ms(60));
        assert_eq!(reduced.offset, point(px(0.), px(0.)));
        assert!(reduced.opacity > moving.opacity && reduced.opacity < 1.);
    }
}
