//! The application's toasts: one store, so code outside any view can raise
//! one (PRM-51), with the timer that ends their dwell and the events the
//! control surface can stream.

use super::queue::{Place, Queue};
use super::{LIMIT, Toast, ToastKind};
use crate::motion::Appearance;
use gpui_kit::{App, AppContext as _, Context, Entity, EventEmitter, Global, SharedString, Task};
use serde::Serialize;
use std::time::Duration;

/// Why a toast ended.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum ToastEnd {
    /// Its dwell ran out.
    Timeout,
    /// The person pressed its close button.
    Closed,
    /// The person pressed its action.
    Action,
    /// The person pressed its body.
    Pressed,
    /// A toast raised under its id took its place.
    Replaced,
    /// The application dismissed it.
    Dismissed,
}

/// What happens to toasts, for the control surface to stream.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(tag = "event", rename_all = "kebab-case")]
pub enum ToastEvent {
    Raised {
        id: SharedString,
        kind: ToastKind,
        title: SharedString,
    },
    /// Its action was pressed; an action that dismisses also ends it.
    Acted {
        id: SharedString,
    },
    Ended {
        id: SharedString,
        reason: ToastEnd,
    },
}

/// One toast as the control surface reads it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct ToastState {
    pub id: SharedString,
    pub kind: ToastKind,
    pub title: SharedString,
    pub place: Place,
    /// What is left of its dwell; `None` stays until dismissed.
    pub remaining: Option<Duration>,
}

pub struct Toasts {
    queue: Queue<Toast>,
    next: u64,
    /// Wakes the store when a dwell runs out or a leaving toast is gone.
    wake: Option<Task<()>>,
}

struct Center(Entity<Toasts>);

impl Global for Center {}

impl EventEmitter<ToastEvent> for Toasts {}

/// How long a leaving toast is drawn: its fade out (12-gaps 4: 160 ms).
fn exit() -> Duration {
    Appearance::toast().fade_out.duration
}

impl Toasts {
    /// The application's store, made on first use.
    pub fn global(cx: &mut App) -> Entity<Self> {
        if let Some(center) = cx.try_global::<Center>() {
            return center.0.clone();
        }
        let store = cx.new(|_| Self {
            queue: Queue::new(LIMIT),
            next: 0,
            wake: None,
        });
        cx.set_global(Center(store.clone()));
        store
    }

    /// Raises `toast` and returns its id.
    pub fn show(&mut self, toast: Toast, cx: &mut Context<Self>) -> SharedString {
        let now = cx.background_executor().now();
        let id = toast.id.clone().unwrap_or_else(|| {
            self.next += 1;
            self.next.to_string().into()
        });
        let raised = ToastEvent::Raised {
            id: id.clone(),
            kind: toast.kind,
            title: toast.title.clone(),
        };
        let dwell = toast.dwell;
        if let Some(old) = self.queue.push(id.clone(), toast, dwell, now) {
            Self::ended(&id, &old, ToastEnd::Replaced, cx);
        }
        cx.emit(raised);
        self.changed(cx);
        id
    }

    /// Dismisses the toast with this id for `reason`. Returns whether it was
    /// there and not already leaving.
    pub fn dismiss(&mut self, id: &str, reason: ToastEnd, cx: &mut Context<Self>) -> bool {
        let now = cx.background_executor().now();
        let Some(toast) = self.queue.get(id).cloned() else {
            return false;
        };
        if !self.queue.dismiss(id, now) {
            return false;
        }
        Self::ended(&SharedString::from(id.to_string()), &toast, reason, cx);
        self.changed(cx);
        true
    }

    /// Records that the person pressed a toast's action.
    pub(crate) fn acted(&mut self, id: &str, cx: &mut Context<Self>) {
        cx.emit(ToastEvent::Acted { id: id.into() });
    }

    /// Holds every dwell while `held` (see [`super::layer::holds`]). Nothing
    /// is redrawn: only the timer moves.
    pub(crate) fn hold(&mut self, held: bool, cx: &mut Context<Self>) {
        if self.queue.is_held() != held {
            let now = cx.background_executor().now();
            self.queue.hold(held, now);
            self.schedule(cx);
        }
    }

    pub fn is_held(&self) -> bool {
        self.queue.is_held()
    }

    /// Every toast not yet gone, newest first.
    pub fn list(&self, cx: &App) -> Vec<ToastState> {
        let now = cx.background_executor().now();
        self.queue
            .entries()
            .map(|(entry, place)| ToastState {
                id: entry.id.clone(),
                kind: entry.value.kind,
                title: entry.value.title.clone(),
                place,
                remaining: entry.remaining(now),
            })
            .collect()
    }

    /// The toasts to draw, newest first: shown and leaving, and the waiting
    /// ones, which a stack still draws while they fade out.
    pub(crate) fn drawn(&self) -> Vec<(SharedString, Toast, Place)> {
        self.queue
            .entries()
            .map(|(entry, place)| (entry.id.clone(), entry.value.clone(), place))
            .collect()
    }

    /// Ends dwells that ran out and forgets toasts that have left.
    fn tick(&mut self, cx: &mut Context<Self>) {
        let now = cx.background_executor().now();
        for id in self.queue.expire(now) {
            if let Some(toast) = self.queue.find(&id).cloned() {
                Self::ended(&id, &toast, ToastEnd::Timeout, cx);
            }
        }
        self.queue.purge(now, exit());
        self.changed(cx);
    }

    fn changed(&mut self, cx: &mut Context<Self>) {
        self.schedule(cx);
        cx.notify();
    }

    fn schedule(&mut self, cx: &mut Context<Self>) {
        let now = cx.background_executor().now();
        self.wake = self.queue.due_in(now, exit()).map(|delay| {
            cx.spawn(async move |store, cx| {
                cx.background_executor().timer(delay).await;
                store.update(cx, |store, cx| store.tick(cx)).ok();
            })
        });
    }

    /// Tells the stream, and the toast's owner after the store is updated,
    /// so the owner may raise another toast from its callback.
    fn ended(id: &SharedString, toast: &Toast, reason: ToastEnd, cx: &mut Context<Self>) {
        cx.emit(ToastEvent::Ended {
            id: id.clone(),
            reason,
        });
        if let Some(on_dismiss) = toast.on_dismiss.clone() {
            cx.defer(move |cx| on_dismiss(reason, cx));
        }
    }
}

/// Raises `toast` in the application's store and returns its id.
pub fn show(toast: Toast, cx: &mut App) -> SharedString {
    Toasts::global(cx).update(cx, |toasts, cx| toasts.show(toast, cx))
}

/// Dismisses the toast with this id, if it is still there.
pub fn dismiss(id: &str, cx: &mut App) -> bool {
    Toasts::global(cx).update(cx, |toasts, cx| toasts.dismiss(id, ToastEnd::Dismissed, cx))
}
