//! The events of `events.subscribe`: tree changes, notices, agent events,
//! command runs and log records.
//!
//! Producers on any thread hand events to the [`Hub`], which copies each one
//! to the subscriptions that asked for its topic. A subscription is a
//! bounded channel filled with `try_send`: a client that stops reading loses
//! events instead of holding the app back. Producers ask [`Hub::wants`]
//! first, so nobody builds an event no one listens to.
//!
//! Tree and notice events come from a check that runs a short while after a
//! frame is painted, at most once per [`THROTTLE`] for each window: a burst of
//! frames (streaming text, an animation) yields one tree event.

use super::windows::window_id;
use control::EventStream;
use control::api::{Event, NoticeLevel, SubscribeParams, Topic};
use control::wire::Tree;
use gpui_kit::{App, Global, Window};
use std::collections::{HashMap, HashSet};
use std::sync::{Arc, Mutex};
use std::time::Duration;
use tokio::sync::mpsc;

/// Events waiting for a slow subscriber before new ones are dropped.
const BACKLOG: usize = 1024;
/// The least time between two checks of a window's tree.
pub const THROTTLE: Duration = Duration::from_millis(100);

struct Subscriber {
    topics: SubscribeParams,
    sender: mpsc::Sender<Event>,
}

/// The subscriptions of every connection.
#[derive(Default)]
pub struct Hub {
    subscribers: Mutex<Vec<Subscriber>>,
}

impl Hub {
    pub fn subscribe(&self, topics: SubscribeParams) -> EventStream {
        let (sender, receiver) = mpsc::channel(BACKLOG);
        self.lock().push(Subscriber { topics, sender });
        receiver
    }

    /// Whether a live subscription follows this topic.
    pub fn wants(&self, topic: Topic) -> bool {
        self.lock()
            .iter()
            .any(|subscriber| !subscriber.sender.is_closed() && subscriber.topics.wants(topic))
    }

    pub fn emit(&self, event: Event) {
        let topic = event.topic();
        let mut subscribers = self.lock();
        subscribers.retain(|subscriber| !subscriber.sender.is_closed());
        for subscriber in subscribers.iter() {
            if subscriber.topics.wants(topic) {
                let _ = subscriber.sender.try_send(event.clone());
            }
        }
    }

    fn lock(&self) -> std::sync::MutexGuard<'_, Vec<Subscriber>> {
        self.subscribers
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
    }
}

/// The application's hub, for the views that produce events.
pub struct Events(pub Arc<Hub>);

impl Global for Events {}

/// The hub when the control surface runs and someone follows `topic`.
pub fn listening(topic: Topic, cx: &App) -> Option<Arc<Hub>> {
    let Events(hub) = cx.try_global::<Events>()?;
    hub.wants(topic).then(|| hub.clone())
}

/// What the last check of each window saw.
#[derive(Default)]
struct Watched {
    trees: HashMap<u64, Tree>,
    notices: HashMap<u64, HashSet<(String, String)>>,
    pending: HashSet<u64>,
}

impl Global for Watched {}

/// After a frame: schedules a check of the window's tree and notices, unless
/// one is pending or nobody follows them.
pub fn frame_painted(window: &Window, cx: &mut App) {
    let Some(Events(hub)) = cx.try_global::<Events>() else {
        return;
    };
    if !(hub.wants(Topic::Tree) || hub.wants(Topic::Notice)) {
        return;
    }
    let hub = hub.clone();
    let handle = window.window_handle();
    let id = window_id(handle);
    if !cx.default_global::<Watched>().pending.insert(id) {
        return;
    }
    cx.spawn(async move |cx| {
        cx.background_executor().timer(THROTTLE).await;
        let _ = handle.update(cx, |_, window, cx| check(&hub, id, window, cx));
        cx.update(|cx| cx.default_global::<Watched>().pending.remove(&id));
    })
    .detach();
}

/// Compares the window's last frame and notices with what the previous
/// check saw, and reports what changed.
fn check(hub: &Hub, id: u64, window: &mut Window, cx: &mut App) {
    if hub.wants(Topic::Tree) {
        let tree = super::input::wire_tree(window);
        let watched = cx.default_global::<Watched>();
        if watched.trees.get(&id) != Some(&tree) {
            watched.trees.insert(id, tree);
            hub.emit(Event::Tree {
                window: control::api::WindowId(id),
            });
        }
    }
    if hub.wants(Topic::Notice) {
        let notices = super::windows::shell_of(window, cx)
            .map(|shell| shell.read(cx).notices(cx))
            .unwrap_or_default();
        let current: HashSet<(String, String)> = notices
            .iter()
            .map(|notice| (notice.id.clone(), notice.text.clone()))
            .collect();
        let watched = cx.default_global::<Watched>();
        let seen = watched.notices.entry(id).or_default();
        for notice in notices {
            if !seen.contains(&(notice.id.clone(), notice.text.clone())) {
                hub.emit(Event::Notice {
                    id: Some(notice.id),
                    level: notice.level,
                    text: notice.text,
                });
            }
        }
        *seen = current;
    }
}

/// A notice the window shows: an error or a warning a person can read.
#[derive(Clone, Debug, PartialEq)]
pub struct Notice {
    /// The automation id of the element that shows it.
    pub id: String,
    pub level: NoticeLevel,
    pub text: String,
}

/// Reports a command run, or its refusal, to the subscriptions of `command`.
pub fn command_ran(invocation: &crate::commands::Invocation, refused: Option<String>, cx: &App) {
    if let Some(hub) = listening(Topic::Command, cx) {
        hub.emit(Event::Command {
            id: invocation.command.id().to_string(),
            args: invocation.args_json(),
            refused,
        });
    }
}

#[cfg(test)]
mod tests {
    use super::Hub;
    use control::api::{Event, NoticeLevel, SubscribeParams, Topic};

    fn notice(text: &str) -> Event {
        Event::Notice {
            id: None,
            level: NoticeLevel::Info,
            text: text.into(),
        }
    }

    #[test]
    fn events_reach_the_subscriptions_of_their_topic_only() {
        let hub = Hub::default();
        assert!(!hub.wants(Topic::Notice));
        let mut notices = hub.subscribe(SubscribeParams {
            topics: vec![Topic::Notice],
        });
        let mut everything = hub.subscribe(SubscribeParams::default());
        assert!(hub.wants(Topic::Notice) && hub.wants(Topic::Log));

        hub.emit(notice("Saved"));
        hub.emit(Event::Tree {
            window: control::api::WindowId(1),
        });
        assert_eq!(notices.try_recv().unwrap(), notice("Saved"));
        assert!(notices.try_recv().is_err());
        assert_eq!(everything.try_recv().unwrap(), notice("Saved"));
        assert_eq!(everything.try_recv().unwrap().topic(), Topic::Tree);

        // A subscription whose client left is forgotten.
        drop(notices);
        drop(everything);
        assert!(!hub.wants(Topic::Notice));
        hub.emit(notice("Nobody"));
    }

    #[test]
    fn a_subscriber_that_does_not_read_loses_events_not_the_app() {
        let hub = Hub::default();
        let mut slow = hub.subscribe(SubscribeParams::default());
        for index in 0..super::BACKLOG + 10 {
            hub.emit(notice(&index.to_string()));
        }
        let mut received = 0;
        while slow.try_recv().is_ok() {
            received += 1;
        }
        assert_eq!(received, super::BACKLOG);
    }
}
