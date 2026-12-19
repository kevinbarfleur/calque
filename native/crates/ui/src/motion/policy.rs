//! Reduced motion, decided once for every primitive.
//!
//! # The rule
//!
//! A motion declares what it changes, its [`Effect`]. Under reduced motion a
//! fade keeps its timing, because it moves nothing; a spatial move adopts its
//! target at once; a repeating motion rests in its still pose.
//!
//! # Where the setting comes from
//!
//! The operating system's preference reaches `App::reduce_motion` through
//! the toolkit: `gpui_kit::init` reads it once, on Windows from the
//! "Animation effects" switch (Accessibility, Visual effects), whose off
//! state asks for reduced motion. On Windows and macOS the toolkit does not
//! follow later changes, so [`follow_system`] reads the preference again
//! whenever a window becomes active: a change made in the system settings
//! applies as soon as the person comes back to the application.
//!
//! An explicit [`Preference`] (a settings choice, a test) overrides the system
//! until it is set back to [`Preference::System`], which resumes the system's
//! last known answer, or keeps the current value until the system gives one.
//! Under the toolkit's test scheduler the system is never read, so tests start
//! with motion allowed, ask for reduced motion with [`Preference::Reduce`] and
//! restore it with [`Preference::Allow`].

use gpui_kit::base::motion::ReducedMotion;
use gpui_kit::base::{
    ReduceMotionPreference, apply_system_reduce_motion, set_reduce_motion_preference,
};
use gpui_kit::{App, Context, Subscription, Window};

/// What a motion changes, which decides how it behaves under reduced motion.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Effect {
    /// Colour or opacity. Moves nothing, so it keeps its timing.
    Fade,
    /// Position, size, rotation or scroll. Adopts its target at once.
    Move,
    /// A motion that repeats on its own, such as a working mark or a sheen.
    /// Rests in its still pose.
    Repeat,
}

impl Effect {
    /// Whether this motion plays when reduced motion is `reduced`.
    pub fn animates_when(self, reduced: bool) -> bool {
        match self {
            Self::Fade => true,
            Self::Move | Self::Repeat => !reduced,
        }
    }

    /// Whether this motion plays now.
    pub fn animates(self, cx: &App) -> bool {
        self.animates_when(reduced(cx))
    }

    /// The toolkit's reduced-motion behaviour for a timed change of this kind.
    pub fn toolkit(self) -> ReducedMotion {
        match self {
            Self::Fade => ReducedMotion::Continue,
            Self::Move | Self::Repeat => ReducedMotion::Finish,
        }
    }
}

/// Whether motion is reduced now: the one question every animation asks.
pub fn reduced(cx: &App) -> bool {
    cx.reduce_motion()
}

/// Who decides whether motion is reduced.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Preference {
    /// The operating system's setting.
    #[default]
    System,
    /// Reduced, whatever the system says.
    Reduce,
    /// Full motion, whatever the system says.
    Allow,
}

impl Preference {
    /// Reads `system`, `reduce` or `allow`, as a setting or a command line
    /// spells them.
    pub fn parse(value: &str) -> Option<Self> {
        match value.trim().to_ascii_lowercase().as_str() {
            "system" => Some(Self::System),
            "reduce" => Some(Self::Reduce),
            "allow" => Some(Self::Allow),
            _ => None,
        }
    }

    pub fn as_str(self) -> &'static str {
        match self {
            Self::System => "system",
            Self::Reduce => "reduce",
            Self::Allow => "allow",
        }
    }
}

/// Sets who decides. Every window redraws when the answer changes, and a
/// motion in flight follows the new answer on its next frame.
pub fn set_preference(preference: Preference, cx: &mut App) {
    let preference = match preference {
        Preference::System => ReduceMotionPreference::System,
        Preference::Reduce => ReduceMotionPreference::Reduce,
        Preference::Allow => ReduceMotionPreference::Allow,
    };
    set_reduce_motion_preference(preference, cx);
}

/// Reads the system's preference again each time `window` becomes active.
/// Call it once per window, from its root view, and keep the subscription
/// for the window's life. An explicit [`Preference`] still wins.
pub fn follow_system<V: 'static>(window: &mut Window, cx: &mut Context<V>) -> Subscription {
    cx.observe_window_activation(window, |_, window, cx| {
        if window.is_window_active() {
            apply_system_reduce_motion(cx);
        }
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fades_keep_their_timing_and_everything_else_rests() {
        assert!(Effect::Fade.animates_when(true));
        assert!(!Effect::Move.animates_when(true));
        assert!(!Effect::Repeat.animates_when(true));
        for effect in [Effect::Fade, Effect::Move, Effect::Repeat] {
            assert!(effect.animates_when(false));
        }
        assert_eq!(Effect::Fade.toolkit(), ReducedMotion::Continue);
        assert_eq!(Effect::Move.toolkit(), ReducedMotion::Finish);
        assert_eq!(Effect::Repeat.toolkit(), ReducedMotion::Finish);
    }

    #[test]
    fn a_preference_reads_back_what_it_writes() {
        for preference in [Preference::System, Preference::Reduce, Preference::Allow] {
            assert_eq!(Preference::parse(preference.as_str()), Some(preference));
        }
        assert_eq!(Preference::parse(" Reduce "), Some(Preference::Reduce));
        assert_eq!(Preference::parse("fast"), None);
    }
}
