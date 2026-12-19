//! The life of an overlay its owner opens, switches and closes: what it
//! shows, the content it replaces while that fades out, and where the
//! keyboard goes.
//!
//! An overlay whose content changes while it shows (the owner switches it to
//! another trigger, or opens another content before the last one has faded)
//! glides there instead of starting over, and crossfades: the old content
//! fades out in 160 ms while the new one fades in over 220 ms (MOT-24).

use crate::automation;
use crate::interaction::child_id;
use crate::motion::presence::Frame;
use crate::motion::{Appearance, Progress, Timing, curve, duration, presence};
use gpui_kit::{App, ElementId, FocusHandle, Window};
use std::time::Instant;

/// What changed for an overlay since its last frame.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Change {
    Same,
    Opened,
    /// It shows another content, or it reopened on another content before
    /// the last one had faded out.
    Switched,
    Closed,
}

/// What an overlay shows from frame to frame, and what it replaces.
pub(crate) struct Stage<C> {
    open: bool,
    shown: Option<C>,
    outgoing: Option<(C, Progress)>,
    incoming: Progress,
    moved: bool,
    /// What had the keyboard before the overlay opened.
    previous_focus: Option<FocusHandle>,
    /// What had the keyboard when the overlay was last drawn.
    seen_focus: Option<FocusHandle>,
}

impl<C: Clone> Stage<C> {
    pub fn new(now: Instant) -> Self {
        Self {
            open: false,
            shown: None,
            outgoing: None,
            incoming: Progress::at(1., now),
            moved: false,
            previous_focus: None,
            seen_focus: None,
        }
    }

    /// Takes what the owner shows this frame, `None` when it is closed.
    /// `showing` says whether the overlay could still be seen at this moment
    /// before the change; `same` whether two contents are one.
    pub fn sync(
        &mut self,
        wanted: Option<C>,
        showing: bool,
        same: impl Fn(&C, &C) -> bool,
        now: Instant,
    ) -> Change {
        let was_open = self.open;
        self.open = wanted.is_some();
        self.moved = false;
        let Some(wanted) = wanted else {
            return if was_open {
                Change::Closed
            } else {
                Change::Same
            };
        };
        let replaced = self
            .shown
            .as_ref()
            .filter(|shown| showing && !same(shown, &wanted))
            .cloned();
        let change = match (was_open, replaced) {
            (_, Some(old)) => {
                let mut fading = Progress::at(1., now);
                fading.head_for(
                    0.,
                    &Timing::new(duration::CHIP_CONTENT_OUT, curve::EASE_OUT),
                    now,
                );
                self.outgoing = Some((old, fading));
                self.incoming = Progress::at(0., now);
                self.incoming.head_for(
                    1.,
                    &Timing::new(duration::CHIP_CONTENT_IN, curve::EASE_OUT),
                    now,
                );
                self.moved = true;
                Change::Switched
            }
            (false, None) => {
                self.outgoing = None;
                self.incoming = Progress::at(1., now);
                Change::Opened
            }
            (true, None) => Change::Same,
        };
        self.shown = Some(wanted);
        change
    }

    /// What shows, or what is leaving once the overlay is closed.
    pub fn shown(&self) -> Option<&C> {
        self.shown.as_ref()
    }

    pub fn is_open(&self) -> bool {
        self.open
    }

    /// Whether this frame starts a glide to another content.
    pub fn moved(&self) -> bool {
        self.moved
    }

    /// The opacity of the content at `now`, and the content it replaces with
    /// its own opacity while it fades out.
    pub fn fades(&mut self, now: Instant) -> (f32, Option<(C, f32)>) {
        if self
            .outgoing
            .as_ref()
            .is_some_and(|(_, fading)| !fading.is_moving(now))
        {
            self.outgoing = None;
        }
        let outgoing = self
            .outgoing
            .as_ref()
            .map(|(old, fading)| (old.clone(), fading.value(now)));
        (self.incoming.value(now), outgoing)
    }

    pub fn is_fading(&self, now: Instant) -> bool {
        self.incoming.is_moving(now)
            || self
                .outgoing
                .as_ref()
                .is_some_and(|(_, fading)| fading.is_moving(now))
    }

    /// Moves the keyboard for `change`: into `focus` as the overlay opens or
    /// switches, and back to the trigger as it closes unless the person put
    /// it elsewhere meanwhile. Focus moves after the frame, once the overlay
    /// is drawn.
    ///
    /// An opening takes the keyboard from the trigger, from nothing, or from
    /// what held it at the last frame. It leaves it with something that
    /// claimed it since, such as a dialog opened in the same moment.
    pub fn follow_focus(
        &mut self,
        change: Change,
        focus: &FocusHandle,
        trigger: Option<gpui_kit::SharedString>,
        window: &mut Window,
        cx: &mut App,
    ) {
        let focused = window.focused(cx);
        match change {
            Change::Opened | Change::Switched => {
                if change == Change::Opened {
                    self.previous_focus = focused.clone();
                }
                let trigger = trigger
                    .as_deref()
                    .and_then(|id| automation::focus_handle(window, id));
                let free = focused.is_none()
                    || focused == self.seen_focus
                    || (trigger.is_some() && focused == trigger);
                if free && !focus.contains_focused(window, cx) {
                    let focus = focus.clone();
                    window.defer(cx, move |window, cx| window.focus(&focus, cx));
                }
            }
            Change::Closed => {
                if focus.contains_focused(window, cx) || window.focused(cx).is_none() {
                    let previous = self.previous_focus.clone();
                    window.defer(cx, move |window, cx| {
                        give_back(trigger.as_deref(), previous.as_ref(), window, cx)
                    });
                }
            }
            Change::Same => {}
        }
        self.seen_focus = focused;
    }

    pub fn previous_focus(&self) -> Option<&FocusHandle> {
        self.previous_focus.as_ref()
    }
}

/// Gives the keyboard back to the trigger, found by its automation id, or
/// else to what had it before the overlay opened.
pub(crate) fn give_back(
    trigger: Option<&str>,
    previous: Option<&FocusHandle>,
    window: &mut Window,
    cx: &mut App,
) {
    let target = trigger
        .and_then(|id| automation::focus_handle(window, id))
        .or_else(|| previous.cloned());
    match target {
        Some(target) => window.focus(&target, cx),
        None => window.blur(cx),
    }
}

/// The presence of the overlay named `id` heading for `open`, and whether it
/// could be seen at this moment before the change: open, or leaving and not
/// yet transparent.
pub(crate) fn appear(
    id: &ElementId,
    was_open: bool,
    open: bool,
    window: &mut Window,
    cx: &mut App,
) -> (Frame, bool) {
    let id = child_id(id, "appear");
    let menu = Appearance::menu();
    let before = presence(id.clone(), was_open, &menu, window, cx);
    let frame = presence(id, open, &menu, window, cx);
    (frame, before.is_drawn() && before.opacity > 0.)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;

    fn ms(milliseconds: u64) -> Duration {
        Duration::from_millis(milliseconds)
    }

    fn same(a: &&str, b: &&str) -> bool {
        a == b
    }

    #[test]
    fn an_overlay_opens_stays_and_closes_keeping_what_leaves() {
        let t0 = Instant::now();
        let mut stage = Stage::new(t0);
        assert_eq!(stage.sync(None, false, same, t0), Change::Same);
        assert_eq!(stage.sync(Some("model"), false, same, t0), Change::Opened);
        assert!(!stage.moved());
        assert_eq!(
            stage.fades(t0),
            (1., None),
            "a fresh opening does not crossfade"
        );
        assert_eq!(stage.sync(Some("model"), true, same, t0), Change::Same);
        assert_eq!(stage.sync(None, true, same, t0), Change::Closed);
        assert_eq!(stage.shown(), Some(&"model"), "kept for the exit");
        assert!(!stage.is_open());
    }

    #[test]
    fn switching_while_it_shows_glides_and_crossfades() {
        let t0 = Instant::now();
        let mut stage = Stage::new(t0);
        stage.sync(Some("model"), false, same, t0);
        assert_eq!(stage.sync(Some("effort"), true, same, t0), Change::Switched);
        assert!(stage.moved());
        let (incoming, outgoing) = stage.fades(t0);
        assert_eq!(incoming, 0.);
        assert_eq!(outgoing, Some(("model", 1.)));
        // The old content is gone after 160 ms, the new one in after 220 ms.
        let (incoming, outgoing) = stage.fades(t0 + ms(100));
        assert!(incoming > 0. && incoming < 1.);
        assert!(outgoing.is_some_and(|(_, alpha)| alpha > 0. && alpha < 1.));
        assert_eq!(stage.fades(t0 + ms(160)).1, None);
        assert!(stage.is_fading(t0 + ms(200)));
        assert_eq!(stage.fades(t0 + ms(220)).0, 1.);
        assert!(!stage.is_fading(t0 + ms(220)));
        // The glide starts on the switching frame only.
        stage.sync(Some("effort"), true, same, t0 + ms(16));
        assert!(!stage.moved());
    }

    #[test]
    fn reopening_on_another_content_glides_only_while_the_last_one_shows() {
        let t0 = Instant::now();
        let mut stage = Stage::new(t0);
        stage.sync(Some("model"), false, same, t0);
        stage.sync(None, true, same, t0);
        // Pressed on the other trigger: closed, then opened at once.
        assert_eq!(stage.sync(Some("effort"), true, same, t0), Change::Switched);
        stage.sync(None, true, same, t0);
        // Opened after the last one has faded out: a fresh opening.
        assert_eq!(stage.sync(Some("model"), false, same, t0), Change::Opened);
        assert!(!stage.moved());
    }
}
