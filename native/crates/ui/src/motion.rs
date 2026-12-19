//! Named motion. Controls ask for a role, never for a number.
//!
//! # Reduced motion
//!
//! Reduced motion is decided here, once, by what a motion changes (its
//! [`Effect`]): colour and opacity changes keep their timing because they move
//! nothing, while every spatial movement (position, size, scroll) adopts its
//! target at once, and repeating motion rests. The setting comes from the
//! operating system through the toolkit and can be overridden for tests and
//! settings; see [`policy`].
//!
//! Every role below declares its effect. The timed roles return the toolkit's
//! [`Transition`], which carries the declaration as its reduced-motion
//! behaviour. The spring roles return the toolkit's [`Spring`], which has no
//! such field: the toolkit's own `spring` adopts its target whenever
//! `App::reduce_motion` is set, and [`spring`] below asks the policy itself,
//! so a spring of ours stops travelling under reduced motion whichever one a
//! control calls. Both are pinned by tests.
//!
//! # Where the numbers come from
//!
//! Durations, curves and springs reproduce the reference application's
//! motion ledger (`docs/hideout-2/inventory/14-motion.md`, entries `MOT-nn`),
//! or the adopted defaults of the inventory README. Each value cites its
//! source in [`duration`], [`curve`], [`delay`] and [`springs`]; a value of our
//! own says why.
//!
//! # Pieces
//!
//! - [`presence`]: enter and exit for overlays, with a fade and a travel.
//! - [`reveal`]: a body opening to its measured height.
//! - [`grow`]: a height following its content on the layout spring when
//!   the content changes for a named reason.
//! - [`fold`]: the one motion of every fold in a list, its rows and its
//!   chevron on one spring.
//! - [`scroll`]: a short glide to a scroll position, or a jump.
//! - [`delay`]: things that wait before they show, and actions that wait for
//!   a hover to settle.
//! - [`repeat`]: repeating motion that rests when it cannot be seen.
//! - [`comet`]: the rates of the loader's comet.
//! - [`shake`]: the keyframes of the refusal shake.

pub mod comet;
pub mod curve;
pub mod delay;
pub mod duration;
pub mod fold;
pub mod grow;
pub mod policy;
pub mod presence;
pub mod progress;
pub mod repeat;
pub mod reveal;
pub mod scroll;
pub mod shake;
pub mod springs;

pub use grow::grow;
pub use policy::{Effect, Preference, follow_system, reduced, set_preference};
pub use presence::{Appearance, Phase, presence};
pub use progress::{Progress, Timing};
pub use reveal::reveal;
pub use springs::SpringSpec;

use gpui_kit::base::motion::{self as toolkit, Easing, Spring, Transition, TransitionId};
use gpui_kit::{App, SpringTarget, Window};
use std::time::Duration;

/// A timed change of `duration` paced by `curve`, behaving under reduced
/// motion as its `effect` says.
pub fn timed(duration: Duration, curve: Easing, effect: Effect) -> Transition {
    Transition::new(duration)
        .easing(curve)
        .reduced_motion(effect.toolkit())
}

fn fade(duration: Duration) -> Transition {
    timed(duration, curve::EASE_OUT, Effect::Fade)
}

/// A fill appearing under the pointer. Short enough to read as immediate.
pub fn hover_in() -> Transition {
    fade(duration::HOVER_IN)
}

/// A fill leaving after the pointer. Slower than the entry, so a pointer
/// sweeping across a list leaves a soft trail instead of a flicker.
pub fn hover_out() -> Transition {
    fade(duration::HOVER_OUT)
}

/// A press is acknowledged on the same frame.
pub fn press_in() -> Transition {
    fade(duration::INSTANT)
}

/// The focus ring appearing and leaving.
pub fn focus() -> Transition {
    fade(duration::FOCUS)
}

/// A menu, popover or search panel appearing and leaving. Prefer
/// [`presence`] with [`Appearance::menu`], which also keeps the element
/// drawn while it leaves.
pub fn overlay() -> Transition {
    fade(duration::MENU)
}

/// A colour that follows a state change, such as a switch turning on.
pub fn state_color() -> Transition {
    fade(duration::STATE_COLOR)
}

/// The ring around a composer card that files are dragged over.
pub fn drop_ring() -> Transition {
    fade(duration::DROP_RING)
}

/// Two colours trading places, such as a switch thumb against its track. Kept
/// short so the moment where both pass through the same tone lasts a frame or two.
pub fn swap() -> Transition {
    fade(duration::SWAP)
}

/// A bar or a box whose width follows a value, such as a usage meter. It
/// moves, so under reduced motion it adopts its new width at once.
pub fn width() -> Transition {
    timed(duration::WIDTH, curve::EASE_OUT, Effect::Move)
}

/// A surface sliding along a fixed course that nothing redirects. A
/// movement that can change its mind mid-flight, such as the sidebar
/// collapsing, uses [`glide`] instead.
pub fn slide() -> Transition {
    timed(duration::GLIDE, curve::GLIDE, Effect::Move)
}

/// Layout moves in pixels: rows making room, a height following its content.
/// The reference spring, critically damped (see [`springs::reference`]).
pub fn settle() -> Spring {
    springs::reference().in_pixels().policy()
}

/// A column or a pane edge moving to its new place, such as the sidebar
/// collapsing. Critically damped: it arrives without overshoot in about
/// [`duration::GLIDE`] and can be redirected mid-flight without losing its
/// speed. Over pixels.
pub fn glide() -> Spring {
    springs::glide().policy()
}

/// The selection indicator of a segmented control or a section strip
/// gliding to the chosen option, in about [`duration::PILL`]. Over pixels.
pub fn pill() -> Spring {
    springs::pill().policy()
}

/// The thumb of a switch, travelling from 0 (off) to 1 (on).
pub fn thumb() -> Spring {
    springs::thumb().policy()
}

/// The current value of a spring travelling toward `target`, under the
/// reduced-motion rule: a spring moves something, so with reduced motion it
/// adopts its target at once. Prefer this to the toolkit's `spring`.
///
/// Call it while rendering, on every frame, as the toolkit's keyed motion
/// requires; the id names one value of one element.
pub fn spring<T: SpringTarget>(
    id: impl Into<TransitionId>,
    target: T,
    policy: Spring,
    window: &mut Window,
    cx: &mut App,
) -> T::Output {
    let policy = policy.with_travel(Effect::Move.animates(cx));
    toolkit::spring(id, target, policy, window, cx)
}
