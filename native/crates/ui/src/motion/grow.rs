//! A height that follows its content on the layout spring when the content
//! changes for a reason the caller names: a message opened or folded, an
//! event's detail shown, a reply's text growing as it streams (MOT-10, its
//! `layoutKey`).
//!
//! The content is laid out at its own height and measured on every frame.
//! While nothing changed the box is laid out as any other element, so a
//! window that resizes reflows its text at once. When the caller's `key`
//! changes, the box rides the reference spring ([`super::fold::spring`])
//! from the height it showed to the content's new height for a settling
//! time ([`super::fold::settle_time`]), clipping the content while it
//! moves; a key that changes again meanwhile redirects it from where it
//! is. The content is measured on the frame its key changes, where the box
//! still shows its old height, so the move sets off on the next frame.
//!
//! The first frame takes its height at once, so a transcript that opens or
//! catches up paints settled (MOT-09), and under reduced motion every
//! change lands at once.

use super::{Effect, fold, settle};
use crate::interaction::child_id;
use gpui_kit::base::motion as toolkit;
use gpui_kit::{
    AnyElement, App, ElementId, IntoElement as _, ParentElement as _, Pixels, Styled as _, Window,
    div,
};
use std::time::{Duration, Instant};

/// What a box keeps between frames.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Growth {
    /// The caller's key on the last frame.
    key: Option<u64>,
    /// When the key last changed after the first frame.
    changed: Option<Instant>,
    /// The content's own height on the last frame.
    measured: Option<Pixels>,
}

impl Growth {
    /// Takes the frame's `key` at `now`: a key other than the last one's,
    /// after the first frame, starts a move.
    pub fn observe(&mut self, key: u64, now: Instant) {
        if self.key.is_some_and(|last| last != key) {
            self.changed = Some(now);
        }
        self.key = Some(key);
    }

    /// Whether the box moves at `now`: within the settling time of its
    /// key's last change.
    pub fn moving(&self, now: Instant, settling: Duration) -> bool {
        self.changed
            .is_some_and(|changed| now.saturating_duration_since(changed) < settling)
    }

    /// The content's height as last measured.
    pub fn measured(&self) -> Option<Pixels> {
        self.measured
    }
}

/// The content in a box whose height follows it (see the module
/// documentation). Call it on every frame the content is drawn; `id` names
/// one box, `key` says what the content shows.
pub fn grow(
    id: impl Into<ElementId>,
    key: u64,
    window: &mut Window,
    cx: &mut App,
    content: AnyElement,
) -> AnyElement {
    let id = id.into();
    let now = cx.background_executor().now();
    let state = window.use_keyed_state(child_id(&id, "grow"), cx, |_, _| Growth::default());
    // A transcript draws many boxes at rest: only a new key is written.
    if state.read(cx).key != Some(key) {
        state.update(cx, |growth, _| growth.observe(key, now));
    }
    let growth = *state.read(cx);
    let travels = growth.moving(now, fold::settle_time()) && Effect::Move.animates(cx);
    // At rest the spring is not asked: the next move starts it at the
    // height the box shows then.
    let shown = growth
        .measured
        .filter(|_| travels)
        .map(|target| toolkit::spring(child_id(&id, "grow-height"), target, settle(), window, cx));
    if travels {
        // Until its settling time is over, even at rest on its target.
        window.request_animation_frame();
    }
    let measure = state.clone();
    let body = div()
        .w_full()
        .flex()
        .flex_col()
        .on_children_prepainted(move |bounds, _, cx| {
            let measured = bounds.first().map(|bounds| bounds.size.height);
            if measure.read(cx).measured != measured {
                measure.update(cx, |growth, _| growth.measured = measured);
            }
        })
        .child(div().flex_none().w_full().child(content));
    match shown {
        Some(height) => body.h(height).overflow_hidden().into_any_element(),
        None => body.into_any_element(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use gpui_kit::px;

    fn ms(milliseconds: u64) -> Duration {
        Duration::from_millis(milliseconds)
    }

    #[test]
    fn the_first_key_moves_nothing() {
        let t0 = Instant::now();
        let mut growth = Growth::default();
        growth.observe(1, t0);
        assert!(!growth.moving(t0, ms(600)));
        growth.observe(1, t0 + ms(16));
        assert!(!growth.moving(t0 + ms(16), ms(600)));
    }

    #[test]
    fn a_new_key_moves_for_the_settling_time_then_rests() {
        let t0 = Instant::now();
        let mut growth = Growth::default();
        growth.observe(1, t0);
        growth.observe(2, t0 + ms(100));
        assert!(growth.moving(t0 + ms(100), ms(600)));
        assert!(growth.moving(t0 + ms(699), ms(600)));
        assert!(!growth.moving(t0 + ms(700), ms(600)));
        // Another change starts the time again.
        growth.observe(3, t0 + ms(650));
        assert!(growth.moving(t0 + ms(1000), ms(600)));
    }

    #[test]
    fn the_measured_height_is_kept_for_the_next_frame() {
        let mut growth = Growth::default();
        assert_eq!(growth.measured(), None);
        growth.measured = Some(px(120.));
        assert_eq!(growth.measured(), Some(px(120.)));
    }
}
