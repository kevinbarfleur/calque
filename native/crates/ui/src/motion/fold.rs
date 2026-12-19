//! The list's fold: one motion for every fold in a list (F-054; ROW-37,
//! LST-11, MOT-04).
//!
//! A project's group, a branch of sub-agent chats, the rows a project's
//! preview leaves out and the Archived group fold the same way. The rows
//! that leave close to nothing and the rows that come open to their measured
//! height ([`super::reveal`]); the rows below are laid out after that moving
//! height, so they glide to their new place instead of jumping; and the
//! fold's chevron turns with it ([`turning`]). All of it rides one spring,
//! the reference's layout spring ([`spring`]: stiffness 225, damping 30,
//! mass 1, critically damped with a response of about 0.42 s), so a chevron
//! and its rows set off on the same frame and arrive together, and a fold
//! sent back mid-way turns from where it stands, keeping its speed.
//!
//! Only the person's fold moves. A fold drawn for the first time starts at
//! its target, so the list's first build, a branch that appears and a group
//! that comes back land at once; what the server changes inside or around a
//! fold (a chat that arrives, leaves, or takes another place when the held
//! order lets go) is laid out at once as well: the reference animates a
//! toggle, never data (LST-11, its `STILL_MOTION`). Under reduced motion
//! every fold lands at once, where the reference has no check (inventory
//! README, "Better than the original" 17).
//!
//! # Toggles
//!
//! A fold that only the person changes, such as a disclosure, moves on every
//! change ([`Moves::Always`]). A list also folds rows because of what a fold
//! did elsewhere, and because of data: a project's preview draws more rows
//! once a branch inside it folds, and fewer once a chat arrives above them.
//! Such a fold moves only for a change made on the first frame after the
//! person folded something ([`Moves::OnToggle`]): the list's owner calls
//! [`toggle`] whenever the person folds or unfolds, and every fold of the
//! list that changes on the next frame moves with it, as the reference
//! moves every row of the commit in which its collapsed set changed. A
//! change on any other frame lands at once, even one that turns a moving
//! fold around.
//!
//! A fold asks for frames only while it moves: for [`settle_time`] after the
//! toggle at most, then none.

use super::Effect;
use super::springs::{self, SpringSpec};
use crate::interaction::child_id;
use gpui_kit::base::motion::{self as toolkit, TransitionId};
use gpui_kit::{App, ElementId, Global, SpringState, Window};
use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::f32::consts::FRAC_PI_2;
use std::time::{Duration, Instant};

/// The spring every fold of a list rides: the reference's layout spring
/// (LST-11: `settle(1)`, stiffness 225, damping 30, mass 1), over a fold's
/// progress from 0 to 1.
pub fn spring() -> SpringSpec {
    springs::reference()
}

/// Where a fold heads: 1 open, 0 folded.
pub fn target(open: bool) -> f32 {
    if open { 1. } else { 0. }
}

/// When a change of a fold's target moves (see the module documentation).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Moves {
    /// On every change: a fold only the person changes, such as a disclosure.
    Always,
    /// On a change made on the first frame after a [`toggle`]: a fold of a
    /// list that data may change too. Any other change lands at once.
    OnToggle,
}

/// How many times the person folded something, for [`Moves::OnToggle`].
#[derive(Clone, Copy, Debug, Default)]
struct Toggles(u64);

impl Global for Toggles {}

/// The person folded or unfolded something in a list: the folds that change
/// on the next frame move with it. The list's owner calls it from each
/// command that folds, whatever reached it (a click, a key, the control
/// surface).
pub fn toggle(cx: &mut App) {
    cx.default_global::<Toggles>().0 += 1;
}

fn toggles(cx: &App) -> u64 {
    cx.try_global::<Toggles>().map_or(0, |toggles| toggles.0)
}

/// What a fold keeps between frames.
#[derive(Clone, Copy)]
struct Course {
    /// The target it heads for.
    open: bool,
    /// The toggles counted on its last frame.
    seen: u64,
    /// Whether its last change of target moves, or landed at once.
    travels: bool,
}

/// Whether a fold's course moves after this frame: a new target moves as
/// `moves` says (`toggled`: the person folded something since the fold's
/// last frame); the same target keeps the course it had.
fn course_after(moves: Moves, changed: bool, toggled: bool, travels: bool) -> bool {
    match (changed, moves) {
        (false, _) => travels,
        (true, Moves::Always) => true,
        (true, Moves::OnToggle) => toggled,
    }
}

/// Whether a course that `travels` moves now: never under reduced motion.
fn moving(travels: bool, reduced: bool) -> bool {
    travels && Effect::Move.animates_when(reduced)
}

/// How far the fold named `id` is open now: 0 folded, 1 open, in between
/// while it moves. It starts at its first target; a change of `open` moves
/// as `moves` says; under reduced motion it adopts its target at once.
///
/// Call it while rendering, on every frame, as the toolkit's keyed motion
/// requires; the id names one fold within the nearest enclosing element
/// that has an id.
pub fn progress(
    id: impl Into<ElementId>,
    open: bool,
    moves: Moves,
    window: &mut Window,
    cx: &mut App,
) -> f32 {
    let id = id.into();
    let toggles = toggles(cx);
    let course = window.use_keyed_state(child_id(&id, "fold"), cx, |_, _| Course {
        open,
        seen: toggles,
        travels: true,
    });
    let Course {
        open: was_open,
        seen,
        travels,
    } = *course.read(cx);
    let travels = course_after(moves, open != was_open, seen != toggles, travels);
    if open != was_open || seen != toggles {
        course.update(cx, |course, _| {
            *course = Course {
                open,
                seen: toggles,
                travels,
            }
        });
    }
    let policy = spring()
        .policy()
        .with_travel(moving(travels, super::reduced(cx)));
    toolkit::spring(
        TransitionId::from(child_id(&id, "spring")),
        target(open),
        policy,
        window,
        cx,
    )
}

/// The folds of one long list, kept by the list's owner rather than in the
/// window's element state (F-057): a list of thousands of chats has a fold
/// for each project, each unit past a preview and each branch, and each
/// costs one map lookup per draw here instead of two keyed states. Each
/// fold behaves as [`progress`]'s: it starts at its first target, a change
/// moves as its [`Moves`] says, on the same spring, redirected from where it
/// stands with its speed, and at once under reduced motion.
///
/// Call [`Self::begin`] as the list starts describing its content, then
/// [`Self::progress`] for every fold it holds, then [`Self::end`], which
/// forgets the folds that draw did not ask for, as the window forgets the
/// state of an element it does not draw.
#[derive(Default)]
pub struct Folds {
    kept: RefCell<HashMap<u64, Kept>>,
    draw: Cell<u64>,
}

/// What [`Folds`] keeps of one fold.
#[derive(Clone, Copy)]
struct Kept {
    course: Course,
    state: SpringState,
    /// The target of the frame `state` was stepped to.
    target: f32,
    updated_at: Instant,
    /// The draw that last asked for it.
    draw: u64,
}

impl Folds {
    /// A draw of the list starts.
    pub fn begin(&self) {
        self.draw.set(self.draw.get().wrapping_add(1));
    }

    /// The draw ends: the folds it did not ask for are forgotten.
    pub fn end(&self) {
        let draw = self.draw.get();
        self.kept.borrow_mut().retain(|_, kept| kept.draw == draw);
    }

    /// How many folds are kept.
    pub fn len(&self) -> usize {
        self.kept.borrow().len()
    }

    /// Whether no fold is kept.
    pub fn is_empty(&self) -> bool {
        self.kept.borrow().is_empty()
    }

    /// How far the fold known by `key` is open now: 0 folded, 1 open, in
    /// between while it moves (see [`progress`]). Asks the window for the
    /// next frame while it moves.
    pub fn progress(
        &self,
        key: u64,
        open: bool,
        moves: Moves,
        window: &mut Window,
        cx: &App,
    ) -> f32 {
        let now = cx.background_executor().now();
        let toggles = toggles(cx);
        let target = target(open);
        let draw = self.draw.get();
        let mut kept = self.kept.borrow_mut();
        let kept = kept.entry(key).or_insert(Kept {
            course: Course {
                open,
                seen: toggles,
                travels: true,
            },
            state: SpringState {
                position: target,
                velocity: 0.,
            },
            target,
            updated_at: now,
            draw,
        });
        kept.draw = draw;
        let Course {
            open: was_open,
            seen,
            travels,
        } = kept.course;
        let travels = course_after(moves, open != was_open, seen != toggles, travels);
        kept.course = Course {
            open,
            seen: toggles,
            travels,
        };
        // At rest on its target: a read and two comparisons, as the
        // toolkit's spring.
        if kept.state.position == target && kept.state.velocity == 0. {
            return target;
        }
        let settle = |kept: &mut Kept| {
            kept.state = SpringState {
                position: target,
                velocity: 0.,
            };
            kept.target = target;
            kept.updated_at = now;
            target
        };
        if !moving(travels, super::reduced(cx)) {
            return settle(kept);
        }
        // Over the frame that just elapsed, which the previous target
        // governed, then toward the new one.
        let elapsed = now.saturating_duration_since(kept.updated_at);
        let config = spring().config();
        let stepped = config.step(kept.state, kept.target, elapsed.as_secs_f32());
        if config.is_settled(stepped, target, spring().settling_tolerance()) {
            return settle(kept);
        }
        kept.state = stepped;
        kept.target = target;
        kept.updated_at = now;
        window.request_animation_frame();
        stepped.position
    }
}

/// The chevron's turn, in radians, at a fold's `progress`: pointing right
/// while folded (0), turned a quarter down while open.
pub fn angle(progress: f32) -> f32 {
    FRAC_PI_2 * progress
}

/// The turn of the chevron of the fold named `id`, in radians. It rides the
/// fold's own spring from the same frame, so it turns in step with the rows
/// it folds, whichever element keeps it.
pub fn turning(
    id: impl Into<ElementId>,
    open: bool,
    moves: Moves,
    window: &mut Window,
    cx: &mut App,
) -> f32 {
    angle(progress(id, open, moves, window, cx))
}

/// How long a fold moves after the toggle before it rests: the spring,
/// released from rest over its whole travel, within its tolerance. After it
/// the fold asks for no frame.
pub fn settle_time() -> Duration {
    spring().settle_time(1.)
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
    fn every_fold_rides_the_reference_spring() {
        // LST-11: stiffness 225, damping 30, mass 1, critically damped.
        assert_eq!(spring(), springs::reference());
        assert!(close(spring().damping_ratio(), 1., 1e-6));
        assert!(close(spring().response().as_secs_f32(), 0.4189, 1e-3));
        assert_eq!(spring().settling_tolerance(), springs::UNIT_TOLERANCE);
    }

    #[test]
    fn a_fold_glides_without_passing_its_target() {
        let at = |elapsed| spring().position(0., 1., ms(elapsed));
        // Barely under way after a frame, about half there at 120 ms, and
        // read as arrived by 450 ms.
        assert!(at(16) > 0. && at(16) < 0.05, "{}", at(16));
        assert!(close(at(120), 0.54, 0.02), "{}", at(120));
        assert!(at(450) > 1. - springs::ARRIVAL);
        let mut previous = 0.;
        for step in 0..=100 {
            let position = at(step * 10);
            assert!(position >= previous && position <= 1. + 1e-5);
            previous = position;
        }
    }

    #[test]
    fn a_fold_stops_asking_for_frames_soon_after_it_arrives() {
        // About 0.6 s: at 60 frames a second, under forty frames a fold.
        let settle = settle_time();
        assert!(settle > ms(500) && settle < ms(700), "{settle:?}");
    }

    #[test]
    fn the_chevron_turns_a_quarter_in_step_with_the_fold() {
        assert_eq!(angle(0.), 0.);
        assert_eq!(angle(1.), FRAC_PI_2);
        assert_eq!(angle(target(true)), crate::disclosure::angle(true));
        assert_eq!(angle(target(false)), crate::disclosure::angle(false));
        // Mid-way, the chevron has turned the share of its quarter the rows
        // have travelled.
        let half = spring().position(0., 1., ms(100));
        assert!(close(angle(half) / FRAC_PI_2, half, 1e-6));
    }

    #[test]
    fn reduced_motion_lands_a_fold_at_once() {
        // The window-level check is in `tests/fold.rs`.
        assert!(!moving(true, true));
        assert!(!moving(false, true));
        assert!(moving(true, false));
        assert!(!moving(false, false));
    }

    #[test]
    fn only_a_toggle_moves_a_fold_of_a_list() {
        // A disclosure moves on every change.
        assert!(course_after(Moves::Always, true, false, false));
        // A list's fold moves when the person just folded something ...
        assert!(course_after(Moves::OnToggle, true, true, false));
        // ... and lands at once when data changed it, even mid-way.
        assert!(!course_after(Moves::OnToggle, true, false, true));
        // Unchanged, it keeps its course, moving or not.
        assert!(course_after(Moves::OnToggle, false, false, true));
        assert!(!course_after(Moves::OnToggle, false, true, false));
    }
}
