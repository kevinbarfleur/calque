//! The application's one undo pill: what it says, its dwell, how it ended,
//! and the events the control surface can stream.

use super::UndoPill;
use crate::motion::Appearance;
use crate::toast::countdown::Countdown;
use gpui_kit::{App, AppContext as _, Context, Entity, EventEmitter, Global, SharedString, Task};
use serde::Serialize;
use std::time::{Duration, Instant};

/// Why the pill ended. A caller that holds back a reversible action until
/// the pill ends carries it out on every end but its undo.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum PillEnd {
    /// Its dwell ran out.
    Timeout,
    /// The person pressed one of its actions.
    Action,
    /// Another pill took its place.
    Replaced,
    /// The application dismissed it.
    Dismissed,
}

/// What happens to the pill, for the control surface to stream.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(tag = "event", rename_all = "kebab-case")]
pub enum PillEvent {
    Shown {
        message: SharedString,
    },
    Acted {
        message: SharedString,
        action: SharedString,
    },
    Ended {
        message: SharedString,
        reason: PillEnd,
    },
}

/// The pill as the control surface reads it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct PillState {
    pub message: SharedString,
    pub actions: Vec<SharedString>,
    /// What is left of its dwell; `None` stays until it ends otherwise.
    pub remaining: Option<Duration>,
    /// Whether it is leaving.
    pub leaving: bool,
}

pub(crate) struct Current {
    /// Counts the pills shown, so a replacement enters afresh.
    pub serial: u64,
    pub pill: UndoPill,
    countdown: Countdown,
    leaving: Option<Instant>,
}

impl Current {
    pub fn is_leaving(&self) -> bool {
        self.leaving.is_some()
    }
}

pub struct Pills {
    current: Option<Current>,
    held: bool,
    serial: u64,
    wake: Option<Task<()>>,
}

struct Center(Entity<Pills>);

impl Global for Center {}

impl EventEmitter<PillEvent> for Pills {}

/// How long a leaving pill is drawn: its exit (MOT-32: 200 ms).
fn exit() -> Duration {
    let appearance = Appearance::pill_toast();
    appearance
        .fade_out
        .duration
        .max(appearance.move_out.duration)
}

impl Pills {
    /// The application's pill store, made on first use.
    pub fn global(cx: &mut App) -> Entity<Self> {
        if let Some(center) = cx.try_global::<Center>() {
            return center.0.clone();
        }
        let store = cx.new(|_| Self {
            current: None,
            held: false,
            serial: 0,
            wake: None,
        });
        cx.set_global(Center(store.clone()));
        store
    }

    /// Shows `pill` at once in place of the one showing, which ends as
    /// replaced and leaves without an exit (PRM-53, MOT-32).
    pub fn show(&mut self, pill: UndoPill, cx: &mut Context<Self>) {
        let now = cx.background_executor().now();
        if let Some(old) = self.current.take().filter(|old| !old.is_leaving()) {
            Self::ended(&old.pill, PillEnd::Replaced, cx);
        }
        self.serial += 1;
        let mut countdown = Countdown::new(pill.dwell);
        countdown.set_running(!self.held, now);
        cx.emit(PillEvent::Shown {
            message: pill.message.clone(),
        });
        self.current = Some(Current {
            serial: self.serial,
            pill,
            countdown,
            leaving: None,
        });
        self.changed(cx);
    }

    /// Ends the pill for `reason`; it leaves with its exit. Returns whether
    /// one was showing.
    pub fn dismiss(&mut self, reason: PillEnd, cx: &mut Context<Self>) -> bool {
        let now = cx.background_executor().now();
        let Some(current) = self
            .current
            .as_mut()
            .filter(|current| !current.is_leaving())
        else {
            return false;
        };
        current.leaving = Some(now);
        current.countdown.set_running(false, now);
        let pill = current.pill.clone();
        Self::ended(&pill, reason, cx);
        self.changed(cx);
        true
    }

    /// Records that the person pressed one of the pill's actions.
    pub(crate) fn acted(&mut self, action: SharedString, cx: &mut Context<Self>) {
        if let Some(current) = &self.current {
            cx.emit(PillEvent::Acted {
                message: current.pill.message.clone(),
                action,
            });
        }
    }

    /// Holds the dwell while `held` (see [`crate::toast::layer::holds`]).
    pub(crate) fn hold(&mut self, held: bool, cx: &mut Context<Self>) {
        if self.held == held {
            return;
        }
        self.held = held;
        let now = cx.background_executor().now();
        if let Some(current) = self
            .current
            .as_mut()
            .filter(|current| !current.is_leaving())
        {
            current.countdown.set_running(!held, now);
        }
        self.schedule(cx);
    }

    pub fn is_held(&self) -> bool {
        self.held
    }

    pub(crate) fn current(&self) -> Option<&Current> {
        self.current.as_ref()
    }

    /// The pill showing or leaving, if any.
    pub fn state(&self, cx: &App) -> Option<PillState> {
        let now = cx.background_executor().now();
        self.current.as_ref().map(|current| PillState {
            message: current.pill.message.clone(),
            actions: current
                .pill
                .actions
                .iter()
                .map(|action| action.label.clone())
                .collect(),
            remaining: current.countdown.remaining(now),
            leaving: current.is_leaving(),
        })
    }

    fn tick(&mut self, cx: &mut Context<Self>) {
        let now = cx.background_executor().now();
        let over = self
            .current
            .as_ref()
            .is_some_and(|current| !current.is_leaving() && current.countdown.is_over(now));
        if over {
            self.dismiss(PillEnd::Timeout, cx);
            return;
        }
        let gone = self.current.as_ref().is_some_and(|current| {
            current
                .leaving
                .is_some_and(|since| now.saturating_duration_since(since) >= exit())
        });
        if gone {
            self.current = None;
        }
        self.changed(cx);
    }

    fn changed(&mut self, cx: &mut Context<Self>) {
        self.schedule(cx);
        cx.notify();
    }

    fn schedule(&mut self, cx: &mut Context<Self>) {
        let now = cx.background_executor().now();
        let due = self
            .current
            .as_ref()
            .and_then(|current| match current.leaving {
                Some(since) => Some(exit().saturating_sub(now.saturating_duration_since(since))),
                None => current.countdown.due_in(now),
            });
        self.wake = due.map(|delay| {
            cx.spawn(async move |store, cx| {
                cx.background_executor().timer(delay).await;
                store.update(cx, |store, cx| store.tick(cx)).ok();
            })
        });
    }

    /// Tells the stream, and the pill's owner once the store is updated.
    fn ended(pill: &UndoPill, reason: PillEnd, cx: &mut Context<Self>) {
        cx.emit(PillEvent::Ended {
            message: pill.message.clone(),
            reason,
        });
        if let Some(on_end) = pill.on_end.clone() {
            cx.defer(move |cx| on_end(reason, cx));
        }
    }
}

/// Shows `pill` in place of any other.
pub fn show(pill: UndoPill, cx: &mut App) {
    Pills::global(cx).update(cx, |pills, cx| pills.show(pill, cx));
}

/// Ends the pill showing, if any.
pub fn dismiss(cx: &mut App) -> bool {
    Pills::global(cx).update(cx, |pills, cx| pills.dismiss(PillEnd::Dismissed, cx))
}
