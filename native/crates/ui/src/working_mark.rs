//! The working mark: a small dot that says what the agent behind a chat is
//! doing, wherever that matters (a sidebar row, a pane header, the working
//! line under the transcript, the composer's status chip).
//!
//! # Anatomy
//!
//! One round dot, its own box, so it lines up with text like a glyph. Its
//! diameter depends on the [`Place`] and comes from
//! [`tokens::dot`](crate::tokens::dot). The mark takes no pointer or keyboard
//! input: the row, header or chip that hosts it is the control, and carries
//! hover, press, focus and selection.
//!
//! # States
//!
//! | [`Activity`] | Row, header, line | Chip | Motion |
//! | --- | --- | --- | --- |
//! | Working | success hue | full ink | breathes |
//! | Waiting for you | waiting hue | waiting hue | still |
//! | Idle | ink at [`IDLE_STRENGTH`] | ink at [`IDLE_STRENGTH`] | still |
//! | Failed | danger hue | danger hue | still |
//!
//! The row's green working and amber waiting dots are the reference's sidebar
//! dot (ROW-05, ICO-25); the chip's full ink while working and quiet ink when
//! idle are the reference's status chip (CHP-03), as F-082 adopts it; failed
//! takes the danger hue of the reference's offline bar (ICO-14). A change of
//! state fades the colour over [`motion::state_color`].
//!
//! # Motion
//!
//! Our own mark replaces the reference's turning 2 by 2 grid (inventory
//! README, default 48 and conflict C7), and keeps the grid's beat as its
//! timing: in every [`BEAT`] the dot breathes during [`BREATH`], the first
//! 52 percent of the beat as the grid's turn (MOT-19, CHP-06), then rests. A
//! breath fades the dot to [`TROUGH_STRENGTH`] of its colour and back along a
//! raised cosine ([`depth`]), so it leaves and reaches its rest with no jolt.
//!
//! The dot breathes in strength, not in size: layout and quads snap to device
//! pixels, so a dot of 5 to 7 px that grew and shrank would step a whole pixel
//! at a time on a standard display, while its strength changes smoothly at
//! any scale.
//!
//! Every mark breathes on one clock, so several working chats in a list
//! breathe in step. A mark that starts working mid-beat waits at rest for the
//! next beat instead of jumping into a breath halfway.
//!
//! A working mark rests, drawing its full dot and asking for nothing, when its
//! window is inactive, under reduced motion, when the caller says it cannot be
//! seen ([`WorkingMark::visible`], such as under an overlay), and when it was
//! painted outside the visible area, such as scrolled out of its list, which
//! it notices itself. The gating is [`motion::repeat::runs`]. A mark stopped
//! mid-breath, for one of these reasons or because the turn ended, returns to
//! its full colour over [`motion::state_color`], a fade, rather than flash
//! back.
//!
//! # Cost
//!
//! An animation frame redraws the view that hosts the mark, so the mark does
//! not ask for one on every display refresh. It wakes its view on timers
//! aligned to the shared beat: every [`TICK`] during a breath, and once at the
//! end of the rest. Marks of one view wake at the same instants, so they cost
//! one redraw together.
//!
//! # Automation
//!
//! A [`Role::Status`] node with the caller's id, labelled with the state's name
//! ([`Activity::name`]) unless the caller names it more precisely, with the
//! state's stable key ([`Activity::key`]) as its value, and `busy` while the
//! agent works.
//!
//! # Tokens
//!
//! Its timing is [`motion::duration`]'s: [`BEAT`] is `MARK_BEAT`, [`BREATH`]
//! `MARK_BREATH` and [`TICK`] `MARK_TICK`. Its strengths are
//! [`tokens::strength`](crate::tokens::strength)'s: [`TROUGH_STRENGTH`] is
//! `MARK_TROUGH` and [`IDLE_STRENGTH`] `MARK_IDLE`. The short names stay
//! here for the mark's callers.

use crate::automation::{Automation as _, Node, Role};
use crate::interaction::child_id;
use crate::motion::{self, Effect, repeat};
use crate::theme::{ActiveTheme as _, Colors, Status};
use crate::tokens::{dot, radius};
use gpui_kit::base::motion::transition;
use gpui_kit::{
    App, Bounds, ElementId, Entity, Global, Hsla, IntoElement, ParentElement as _, Pixels, Point,
    RenderOnce, SharedString, Styled as _, Task, Window, canvas, div, px,
};
use std::cell::Cell;
use std::f32::consts::PI;
use std::rc::Rc;
use std::time::{Duration, Instant};

pub use crate::motion::duration::{MARK_BEAT as BEAT, MARK_BREATH as BREATH, MARK_TICK as TICK};
pub use crate::tokens::strength::{MARK_IDLE as IDLE_STRENGTH, MARK_TROUGH as TROUGH_STRENGTH};

/// What the agent behind a mark is doing.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Activity {
    /// The agent is taking a turn.
    Working,
    /// The agent waits for the person: an answer or an approval.
    Waiting,
    /// Nothing runs.
    Idle,
    /// The turn or the connection failed.
    Failed,
}

impl Activity {
    pub const ALL: [Self; 4] = [Self::Working, Self::Waiting, Self::Idle, Self::Failed];

    /// The state as a person reads it, the mark's label by default.
    pub fn name(self) -> &'static str {
        match self {
            Self::Working => "Working",
            Self::Waiting => "Waiting for you",
            Self::Idle => "Idle",
            Self::Failed => "Failed",
        }
    }

    /// A stable key for scripts and tests, the node's value.
    pub fn key(self) -> &'static str {
        match self {
            Self::Working => "working",
            Self::Waiting => "waiting",
            Self::Idle => "idle",
            Self::Failed => "failed",
        }
    }

    /// Whether the agent is at work: the node is busy and the mark breathes.
    /// Waiting for the person is not work in progress.
    pub fn is_busy(self) -> bool {
        self == Self::Working
    }
}

/// Where a mark is drawn, which sets its size and its colours.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum Place {
    /// The status line of a sidebar row (ROW-05: a 5 px dot).
    #[default]
    Row,
    /// A pane header, before the chat's title.
    Header,
    /// The working line under the transcript.
    Line,
    /// The composer's status chip, before the elapsed time (CHP-03).
    Chip,
}

impl Place {
    pub const ALL: [Self; 4] = [Self::Row, Self::Header, Self::Line, Self::Chip];

    /// The dot's diameter. The row's is the reference's (ROW-05); the header
    /// and the line keep our 6 px dot; the chip's is ours, the largest dot,
    /// since the reference's 10.5 px grid box (ICO-13) held four discs, not
    /// one.
    pub fn diameter(self) -> Pixels {
        match self {
            Self::Row => dot::SMALL,
            Self::Header | Self::Line => dot::MEDIUM,
            Self::Chip => dot::LARGE,
        }
    }

    /// Whether the mark takes the ink of the label beside it rather than a
    /// status hue while working, as the chip's glyph and label share one
    /// colour (CHP-03).
    pub fn is_inked(self) -> bool {
        self == Self::Chip
    }

    pub fn name(self) -> &'static str {
        match self {
            Self::Row => "Sidebar row",
            Self::Header => "Pane header",
            Self::Line => "Working line",
            Self::Chip => "Status chip",
        }
    }

    /// A stable key for ids, such as a gallery's.
    pub fn key(self) -> &'static str {
        match self {
            Self::Row => "row",
            Self::Header => "header",
            Self::Line => "line",
            Self::Chip => "chip",
        }
    }
}

/// The colour of a mark at rest: the role of `activity` in `place`.
pub fn ink(activity: Activity, place: Place, colors: &Colors) -> Hsla {
    match activity {
        Activity::Working if place.is_inked() => colors.text,
        Activity::Working => colors.hue(Status::Success).solid,
        Activity::Waiting => colors.hue(Status::Waiting).solid,
        Activity::Idle => colors.text.opacity(IDLE_STRENGTH),
        Activity::Failed => colors.hue(Status::Danger).solid,
    }
}

/// How deep into its breath the dot is `into` the breath, from 0 at rest to
/// 1 at its faintest. A raised cosine: it leaves its rest and comes back to
/// it with no speed, so neither end shows a jolt. 0 outside the breath.
pub fn depth(into: Duration) -> f32 {
    if into >= BREATH {
        return 0.;
    }
    let share = into.as_secs_f32() / BREATH.as_secs_f32();
    (PI * share).sin().powi(2)
}

/// The share of its colour's strength a dot shows at a breath's `depth`:
/// 1 at rest, [`TROUGH_STRENGTH`] at the deepest.
pub fn strength(depth: f32) -> f32 {
    1. - (1. - TROUGH_STRENGTH) * depth.clamp(0., 1.)
}

/// A point on the shared clock: which beat, and how far into it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Moment {
    pub beat: u64,
    pub into: Duration,
}

impl Moment {
    /// The moment `elapsed` after the shared clock started.
    pub fn after(elapsed: Duration) -> Self {
        let (elapsed, beat) = (elapsed.as_nanos(), BEAT.as_nanos());
        Self {
            beat: (elapsed / beat) as u64,
            into: Duration::from_nanos((elapsed % beat) as u64),
        }
    }

    /// The first beat a mark that starts breathing now takes part in: this
    /// one only if it is just beginning, so no mark starts halfway through a
    /// breath.
    pub fn first_beat(self) -> u64 {
        if self.into.is_zero() {
            self.beat
        } else {
            self.beat + 1
        }
    }
}

/// What a working mark that breathes from beat `joined` draws at `moment`,
/// its [`strength`], and how long until it must be drawn again: the next tick
/// during a breath, the next beat during a rest or while it waits to join.
pub fn plan(moment: Moment, joined: u64) -> (f32, Duration) {
    if moment.beat >= joined && moment.into < BREATH {
        let tick = TICK.as_nanos();
        let next = ((moment.into.as_nanos() / tick + 1) * tick).min(BREATH.as_nanos());
        let next = Duration::from_nanos(next as u64);
        (strength(depth(moment.into)), next - moment.into)
    } else {
        (1., BEAT - moment.into)
    }
}

/// When the shared clock started: the first time any mark breathed.
#[derive(Default)]
struct Clock(Option<Instant>);

impl Global for Clock {}

/// What a mark keeps between frames.
struct Breathing {
    /// The beat this mark breathes from, while it may breathe.
    joined: Option<u64>,
    /// When the view is next woken, and the timer that wakes it. Dropping
    /// the timer cancels the wake.
    wake: Option<(Instant, Task<()>)>,
    /// Whether any of the mark showed in the last frame that painted it.
    seen: Rc<Cell<bool>>,
}

impl Default for Breathing {
    fn default() -> Self {
        Self {
            joined: None,
            wake: None,
            seen: Rc::new(Cell::new(true)),
        }
    }
}

/// A dot that says what an agent is doing; see the module documentation.
#[derive(IntoElement)]
pub struct WorkingMark {
    id: SharedString,
    activity: Activity,
    place: Place,
    label: Option<SharedString>,
    visible: bool,
    hue: Option<Status>,
}

impl WorkingMark {
    /// `id` is the automation id, a dotted path derived from data, such as
    /// `sidebar.row.<session>.mark`.
    pub fn new(id: impl Into<SharedString>, activity: Activity) -> Self {
        Self {
            id: id.into(),
            activity,
            place: Place::default(),
            label: None,
            visible: true,
            hue: None,
        }
    }

    /// Draws the dot in this status hue instead of its activity's, such as
    /// a chat's reason for needing the person (F-048,
    /// [`tokens::attention`](crate::tokens::attention)). The activity still
    /// decides whether it breathes and what it says.
    pub fn hue(mut self, hue: Option<Status>) -> Self {
        self.hue = hue;
        self
    }

    /// Where the mark is drawn; a sidebar row by default.
    pub fn place(mut self, place: Place) -> Self {
        self.place = place;
        self
    }

    /// A more precise name for the state than [`Activity::name`], such as
    /// "Waiting for approval".
    pub fn label(mut self, label: impl Into<SharedString>) -> Self {
        self.label = Some(label.into());
        self
    }

    /// Whether the mark can be seen, as far as the caller knows: false under
    /// an overlay or in a hidden tab. A mark scrolled out of view notices it
    /// by itself.
    pub fn visible(mut self, visible: bool) -> Self {
        self.visible = visible;
        self
    }

    /// The strength of a mark that may breathe now, after arranging its next
    /// wake.
    fn breathe(state: &Entity<Breathing>, window: &mut Window, cx: &mut App) -> f32 {
        let now = cx.background_executor().now();
        let epoch = *cx.default_global::<Clock>().0.get_or_insert(now);
        let moment = Moment::after(now.saturating_duration_since(epoch));
        let (strength, wake_in) = state.update(cx, |breathing, _| {
            plan(moment, *breathing.joined.get_or_insert(moment.first_beat()))
        });
        let at = now + wake_in;
        let pending = state
            .read(cx)
            .wake
            .as_ref()
            .is_some_and(|(when, _)| *when == at);
        if !pending {
            let view = window.current_view();
            let task = window.spawn(cx, async move |cx| {
                cx.background_executor().timer(wake_in).await;
                cx.update(|_, cx| cx.notify(view)).ok();
            });
            state.update(cx, |breathing, _| breathing.wake = Some((at, task)));
        }
        strength
    }
}

/// Records whether any of the mark shows, as the frame clipped it, and asks
/// for a frame when that changes for a mark that wants to breathe, so it
/// stops or starts on the next frame.
fn watch(bounds: Bounds<Pixels>, seen: &Cell<bool>, wanted: bool, window: &mut Window) {
    let viewport = Bounds::new(Point::default(), window.viewport_size());
    let shown = bounds
        .intersect(&window.content_mask().bounds)
        .intersect(&viewport);
    let shown = shown.size.width > px(0.) && shown.size.height > px(0.);
    if seen.replace(shown) != shown && wanted {
        window.request_animation_frame();
    }
}

impl RenderOnce for WorkingMark {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let colors = cx.theme().colors;
        let id = ElementId::Name(self.id.clone());
        let state =
            window.use_keyed_state(child_id(&id, "breathing"), cx, |_, _| Breathing::default());
        let seen = state.read(cx).seen.clone();
        // Everything but being on screen, which the last paint reported.
        let wanted =
            self.activity.is_busy() && repeat::runs(Effect::Repeat, self.visible, window, cx);
        let breathing = wanted && seen.get();
        let strength = if breathing {
            Self::breathe(&state, window, cx)
        } else {
            state.update(cx, |breathing, _| {
                breathing.joined = None;
                breathing.wake = None;
            });
            1.
        };
        // The strength follows the beat exactly while the mark breathes. A
        // mark stopped mid-breath, such as by the end of a turn, returns to
        // its full colour as a colour change does, instead of flashing back.
        let settle = if breathing {
            motion::timed(
                motion::duration::INSTANT,
                motion::curve::EASE_OUT,
                Effect::Fade,
            )
        } else {
            motion::state_color()
        };
        let strength = transition((id.clone(), "strength"), strength, settle, window, cx);
        let color = transition(
            (id, "ink"),
            match self.hue {
                Some(hue) => colors.hue(hue).solid,
                None => ink(self.activity, self.place, &colors),
            },
            motion::state_color(),
            window,
            cx,
        );
        let label = self.label.unwrap_or_else(|| self.activity.name().into());
        let node = Node::new(self.id, Role::Status, label)
            .value(self.activity.key())
            .busy(self.activity.is_busy());

        div()
            .relative()
            .flex_none()
            .size(self.place.diameter())
            .rounded(radius::PILL)
            .bg(color.opacity(strength))
            .child(
                canvas(
                    |_, _, _| {},
                    move |bounds, _, window, _| watch(bounds, &seen, wanted, window),
                )
                .absolute()
                .size_full(),
            )
            .automation(node)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ms(milliseconds: u64) -> Duration {
        Duration::from_millis(milliseconds)
    }

    fn close(a: f32, b: f32) -> bool {
        (a - b).abs() < 1e-4
    }

    #[test]
    fn the_beat_keeps_the_reference_timing() {
        assert_eq!(BEAT, ms(1600));
        // The turn of the reference grid reached its end at 52 percent.
        assert_eq!(BREATH.as_nanos() * 100, BEAT.as_nanos() * 52);
        // Ticks land on the end of the breath and of the beat.
        assert_eq!(BREATH.as_nanos() % TICK.as_nanos(), 0);
        assert_eq!(BEAT.as_nanos() % TICK.as_nanos(), 0);
    }

    #[test]
    fn a_breath_leaves_and_returns_to_rest_smoothly() {
        assert_eq!(depth(Duration::ZERO), 0.);
        assert!(close(depth(BREATH / 2), 1.));
        assert_eq!(depth(BREATH), 0.);
        assert_eq!(depth(BEAT), 0.);
        // Near either end it barely moves: no jolt into or out of the rest.
        assert!(depth(ms(8)) < 0.001);
        assert!(depth(BREATH - ms(8)) < 0.001);
        // In, then out, symmetric about the middle.
        let mut previous = 0.;
        for step in 1..=26 {
            let value = depth(TICK * step);
            if step <= 13 {
                assert!(value > previous, "fading at tick {step}");
            } else {
                assert!(value < previous, "returning at tick {step}");
            }
            assert!((0. ..=1.).contains(&value));
            assert!(close(value, depth(BREATH - TICK * step)));
            previous = value;
        }
    }

    #[test]
    fn a_tick_changes_the_strength_by_little() {
        let mut previous = strength(depth(Duration::ZERO));
        for step in 1..=26 {
            let next = strength(depth(TICK * step));
            assert!((next - previous).abs() < 0.061, "tick {step}");
            previous = next;
        }
    }

    #[test]
    fn the_strength_follows_the_depth_between_rest_and_trough() {
        assert_eq!(strength(0.), 1.);
        assert_eq!(strength(1.), TROUGH_STRENGTH);
        assert!(close(strength(0.5), (1. + TROUGH_STRENGTH) / 2.));
        assert_eq!(strength(2.), TROUGH_STRENGTH);
        assert_eq!(strength(-1.), 1.);
    }

    #[test]
    fn the_clock_counts_beats() {
        assert_eq!(
            Moment::after(Duration::ZERO),
            Moment {
                beat: 0,
                into: Duration::ZERO
            }
        );
        assert_eq!(
            Moment::after(ms(2000)),
            Moment {
                beat: 1,
                into: ms(400)
            }
        );
        assert_eq!(Moment::after(ms(3200)).beat, 2);
        assert_eq!(Moment::after(ms(3200)).into, Duration::ZERO);
    }

    #[test]
    fn a_mark_joins_the_beat_that_is_beginning_or_else_the_next() {
        assert_eq!(Moment::after(ms(3200)).first_beat(), 2);
        assert_eq!(Moment::after(ms(3201)).first_beat(), 3);
        assert_eq!(Moment::after(ms(4000)).first_beat(), 3, "mid-breath");
        assert_eq!(Moment::after(ms(4700)).first_beat(), 3, "resting");
    }

    #[test]
    fn a_breath_wakes_on_every_tick_and_a_rest_once_at_the_next_beat() {
        // At the start of a breath: the first tick.
        assert_eq!(plan(Moment::after(Duration::ZERO), 0), (1., TICK));
        // Between ticks: the rest of the tick.
        let (fading, wake) = plan(Moment::after(ms(410)), 0);
        assert!(fading < 1.);
        assert_eq!(wake, ms(416 - 410));
        // The last tick lands on the end of the breath.
        assert_eq!(plan(Moment::after(ms(820)), 0).1, ms(12));
        // Resting: once, at the next beat.
        assert_eq!(plan(Moment::after(BREATH), 0), (1., ms(768)));
        assert_eq!(plan(Moment::after(ms(1500)), 0), (1., ms(100)));
        // Every beat after the first breathes the same way.
        assert_eq!(
            plan(Moment::after(BEAT * 3 + ms(410)), 0),
            plan(Moment::after(ms(410)), 0)
        );
    }

    #[test]
    fn a_mark_waiting_to_join_rests_until_its_beat() {
        let moment = Moment::after(ms(2000));
        assert_eq!(plan(moment, moment.first_beat()), (1., ms(1200)));
        let joined = Moment::after(ms(3200 + 416));
        let (deepest, _) = plan(joined, moment.first_beat());
        assert!(close(deepest, TROUGH_STRENGTH));
    }

    #[test]
    fn each_state_takes_its_colour_role() {
        for colors in [Colors::dark(), Colors::light()] {
            for place in Place::ALL {
                assert_eq!(
                    ink(Activity::Waiting, place, &colors),
                    colors.hue(Status::Waiting).solid
                );
                assert_eq!(
                    ink(Activity::Failed, place, &colors),
                    colors.hue(Status::Danger).solid
                );
                let idle = ink(Activity::Idle, place, &colors);
                assert_eq!(Hsla { a: 1., ..idle }, colors.text);
                assert!(close(idle.a, IDLE_STRENGTH));
            }
            for place in [Place::Row, Place::Header, Place::Line] {
                assert_eq!(
                    ink(Activity::Working, place, &colors),
                    colors.hue(Status::Success).solid
                );
            }
            assert_eq!(ink(Activity::Working, Place::Chip, &colors), colors.text);
        }
    }

    #[test]
    fn each_place_draws_its_dot_size() {
        assert_eq!(Place::Row.diameter(), dot::SMALL);
        assert_eq!(Place::Header.diameter(), dot::MEDIUM);
        assert_eq!(Place::Line.diameter(), dot::MEDIUM);
        assert_eq!(Place::Chip.diameter(), dot::LARGE);
        assert_eq!(Place::default(), Place::Row);
        assert!(
            Place::ALL
                .iter()
                .filter(|place| place.is_inked())
                .eq([&Place::Chip])
        );
    }

    #[test]
    fn only_work_is_busy_and_every_state_has_its_own_name_and_key() {
        let busy: Vec<_> = Activity::ALL
            .into_iter()
            .filter(|activity| activity.is_busy())
            .collect();
        assert_eq!(busy, [Activity::Working]);
        for (index, activity) in Activity::ALL.iter().enumerate() {
            for other in &Activity::ALL[index + 1..] {
                assert_ne!(activity.name(), other.name());
                assert_ne!(activity.key(), other.key());
            }
        }
        for (index, place) in Place::ALL.iter().enumerate() {
            for other in &Place::ALL[index + 1..] {
                assert_ne!(place.key(), other.key());
                assert_ne!(place.name(), other.name());
            }
        }
    }
}
