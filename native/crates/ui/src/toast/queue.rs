//! The toasts raised and not yet gone, newest first, and where each one is:
//! shown, waiting for room, or leaving. Clock-free, so every rule runs on
//! synthetic time.
//!
//! # Rules
//!
//! - The newest [`LIMIT`](super::LIMIT) toasts that have not been dismissed
//!   show; an older one waits, not drawn, until a newer one leaves (PRM-51).
//! - A shown toast's dwell counts down unless the stack is held; a waiting
//!   one's holds, so it gets its whole dwell once it shows.
//! - A dismissed toast leaves: it keeps its place while it fades out, then
//!   is forgotten. A waiting toast that is dismissed was never seen, so it
//!   goes at once.
//! - Raising a toast under the id of one that is still there updates it in
//!   place and starts its dwell again.

use super::countdown::Countdown;
use gpui_kit::SharedString;
use std::time::{Duration, Instant};

/// Where a toast is in the stack.
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum Place {
    /// Drawn, its dwell counting down unless the stack is held.
    Shown,
    /// Raised while the stack was full: not drawn, its dwell held.
    Waiting,
    /// Dismissed: drawn while it fades out, then forgotten.
    Leaving,
}

pub(crate) struct Entry<T> {
    pub id: SharedString,
    pub value: T,
    countdown: Countdown,
    /// When it was dismissed, once it is.
    leaving: Option<Instant>,
}

impl<T> Entry<T> {
    pub fn remaining(&self, now: Instant) -> Option<Duration> {
        self.countdown.remaining(now)
    }
}

pub(crate) struct Queue<T> {
    /// Newest first.
    entries: Vec<Entry<T>>,
    limit: usize,
    held: bool,
}

impl<T> Queue<T> {
    pub fn new(limit: usize) -> Self {
        Self {
            entries: Vec::new(),
            limit,
            held: false,
        }
    }

    /// Every entry, newest first, with its place.
    pub fn entries(&self) -> impl Iterator<Item = (&Entry<T>, Place)> {
        let mut active = 0;
        let limit = self.limit;
        self.entries.iter().map(move |entry| {
            let place = if entry.leaving.is_some() {
                Place::Leaving
            } else {
                active += 1;
                if active <= limit {
                    Place::Shown
                } else {
                    Place::Waiting
                }
            };
            (entry, place)
        })
    }

    pub fn place(&self, id: &str) -> Option<Place> {
        self.entries()
            .find(|(entry, _)| entry.id == id)
            .map(|(_, place)| place)
    }

    /// The value of the toast with this id that has not been dismissed.
    pub fn get(&self, id: &str) -> Option<&T> {
        self.entries
            .iter()
            .find(|entry| entry.id == id && entry.leaving.is_none())
            .map(|entry| &entry.value)
    }

    /// The value of the toast with this id, leaving or not.
    pub fn find(&self, id: &str) -> Option<&T> {
        self.entries
            .iter()
            .find(|entry| entry.id == id)
            .map(|entry| &entry.value)
    }

    pub fn is_held(&self) -> bool {
        self.held
    }

    /// Raises a toast at `now`, newest first, with `dwell` to show (`None`
    /// stays until dismissed). A toast with the same id that has not been
    /// dismissed is updated in place, and its value returned; one that is
    /// leaving gives way at once.
    pub fn push(
        &mut self,
        id: SharedString,
        value: T,
        dwell: Option<Duration>,
        now: Instant,
    ) -> Option<T> {
        let replaced = match self.entries.iter().position(|entry| entry.id == id) {
            Some(index) if self.entries[index].leaving.is_none() => {
                let entry = &mut self.entries[index];
                entry.countdown = Countdown::new(dwell);
                Some(std::mem::replace(&mut entry.value, value))
            }
            found => {
                if let Some(index) = found {
                    self.entries.remove(index);
                }
                self.entries.insert(
                    0,
                    Entry {
                        id,
                        value,
                        countdown: Countdown::new(dwell),
                        leaving: None,
                    },
                );
                None
            }
        };
        self.sync(now);
        replaced
    }

    /// Dismisses the toast with this id at `now`. Returns whether it was
    /// there and not already leaving.
    pub fn dismiss(&mut self, id: &str, now: Instant) -> bool {
        let Some(place) = self.place(id) else {
            return false;
        };
        match place {
            Place::Leaving => return false,
            Place::Waiting => self.entries.retain(|entry| entry.id != id),
            Place::Shown => {
                if let Some(entry) = self.entries.iter_mut().find(|entry| entry.id == id) {
                    entry.leaving = Some(now);
                }
            }
        }
        self.sync(now);
        true
    }

    /// Holds every dwell while `held`, such as while the pointer rests on
    /// the stack, and lets the shown ones run again when it is not.
    pub fn hold(&mut self, held: bool, now: Instant) {
        self.held = held;
        self.sync(now);
    }

    /// Dismisses the shown toasts whose dwell has run out at `now`, and
    /// returns their ids. A waiting toast that takes a freed place starts
    /// its dwell from `now`.
    pub fn expire(&mut self, now: Instant) -> Vec<SharedString> {
        let over: Vec<SharedString> = self
            .entries()
            .filter(|(entry, place)| *place == Place::Shown && entry.countdown.is_over(now))
            .map(|(entry, _)| entry.id.clone())
            .collect();
        for id in &over {
            self.dismiss(id, now);
        }
        over
    }

    /// Forgets the toasts that have been leaving for `exit`, and returns
    /// their ids.
    pub fn purge(&mut self, now: Instant, exit: Duration) -> Vec<SharedString> {
        let mut gone = Vec::new();
        self.entries.retain(|entry| match entry.leaving {
            Some(since) if now.saturating_duration_since(since) >= exit => {
                gone.push(entry.id.clone());
                false
            }
            _ => true,
        });
        gone
    }

    /// How long until something changes on its own at `now`: a dwell runs
    /// out or a leaving toast is to be forgotten. `None` when nothing will.
    pub fn due_in(&self, now: Instant, exit: Duration) -> Option<Duration> {
        self.entries
            .iter()
            .filter_map(|entry| match entry.leaving {
                Some(since) => Some(exit.saturating_sub(now.saturating_duration_since(since))),
                None => entry.countdown.due_in(now),
            })
            .min()
    }

    /// Runs the dwell of every shown toast unless the stack is held, and
    /// holds every other one.
    fn sync(&mut self, now: Instant) {
        let running: Vec<bool> = self
            .entries()
            .map(|(_, place)| place == Place::Shown && !self.held)
            .collect();
        for (entry, running) in self.entries.iter_mut().zip(running) {
            entry.countdown.set_running(running, now);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ms(milliseconds: u64) -> Duration {
        Duration::from_millis(milliseconds)
    }

    const DWELL: Option<Duration> = Some(Duration::from_millis(4000));
    const EXIT: Duration = Duration::from_millis(160);

    fn places(queue: &Queue<&'static str>) -> Vec<(String, Place)> {
        queue
            .entries()
            .map(|(entry, place)| (entry.id.to_string(), place))
            .collect()
    }

    fn raise(queue: &mut Queue<&'static str>, id: &'static str, now: Instant) {
        queue.push(id.into(), id, DWELL, now);
    }

    #[test]
    fn the_newest_four_show_and_older_ones_wait_with_their_dwell_held() {
        let t0 = Instant::now();
        let mut queue = Queue::new(4);
        for id in ["a", "b", "c", "d", "e"] {
            raise(&mut queue, id, t0);
        }
        assert_eq!(
            places(&queue),
            [
                ("e".into(), Place::Shown),
                ("d".into(), Place::Shown),
                ("c".into(), Place::Shown),
                ("b".into(), Place::Shown),
                ("a".into(), Place::Waiting),
            ]
        );
        // The waiting one keeps its whole dwell.
        let a = queue
            .entries()
            .find(|(entry, _)| entry.id == "a")
            .unwrap()
            .0;
        assert_eq!(a.remaining(t0 + ms(3000)), Some(ms(4000)));
    }

    #[test]
    fn a_waiting_toast_takes_a_freed_place_with_its_whole_dwell() {
        let t0 = Instant::now();
        let mut queue = Queue::new(4);
        for id in ["a", "b", "c", "d", "e"] {
            raise(&mut queue, id, t0);
        }
        assert!(queue.dismiss("c", t0 + ms(1000)));
        assert_eq!(queue.place("c"), Some(Place::Leaving));
        assert_eq!(queue.place("a"), Some(Place::Shown));
        let a = queue
            .entries()
            .find(|(entry, _)| entry.id == "a")
            .unwrap()
            .0;
        assert_eq!(a.remaining(t0 + ms(1000)), Some(ms(4000)));
        assert_eq!(a.remaining(t0 + ms(2000)), Some(ms(3000)));
    }

    #[test]
    fn dwells_run_out_in_order_and_a_leaving_toast_is_forgotten_after_its_exit() {
        let t0 = Instant::now();
        let mut queue = Queue::new(4);
        raise(&mut queue, "a", t0);
        raise(&mut queue, "b", t0 + ms(500));
        assert_eq!(queue.due_in(t0, EXIT), Some(ms(4000)));
        assert!(queue.expire(t0 + ms(3999)).is_empty());
        assert_eq!(queue.expire(t0 + ms(4000)), ["a"]);
        assert_eq!(queue.place("a"), Some(Place::Leaving));
        // The leaving one is due to be forgotten before b runs out.
        assert_eq!(queue.due_in(t0 + ms(4000), EXIT), Some(EXIT));
        assert!(queue.purge(t0 + ms(4159), EXIT).is_empty());
        assert_eq!(queue.purge(t0 + ms(4160), EXIT), ["a"]);
        assert_eq!(queue.place("a"), None);
        assert_eq!(queue.expire(t0 + ms(4500)), ["b"]);
    }

    #[test]
    fn holding_the_stack_holds_every_dwell() {
        let t0 = Instant::now();
        let mut queue = Queue::new(4);
        raise(&mut queue, "a", t0);
        queue.hold(true, t0 + ms(1000));
        assert!(queue.is_held());
        assert_eq!(queue.due_in(t0 + ms(1000), EXIT), None, "nothing is due");
        assert!(queue.expire(t0 + ms(60_000)).is_empty());
        queue.hold(false, t0 + ms(60_000));
        assert_eq!(queue.due_in(t0 + ms(60_000), EXIT), Some(ms(3000)));
        assert_eq!(queue.expire(t0 + ms(63_000)), ["a"]);
    }

    #[test]
    fn dismissing_a_waiting_toast_removes_it_at_once_and_leaving_is_final() {
        let t0 = Instant::now();
        let mut queue = Queue::new(1);
        raise(&mut queue, "a", t0);
        raise(&mut queue, "b", t0);
        assert_eq!(queue.place("a"), Some(Place::Waiting));
        assert!(queue.dismiss("a", t0));
        assert_eq!(queue.place("a"), None);
        assert!(queue.dismiss("b", t0));
        assert!(!queue.dismiss("b", t0), "already leaving");
        assert!(!queue.dismiss("missing", t0));
        assert_eq!(queue.get("b"), None, "a leaving toast is no longer there");
        assert_eq!(queue.find("b"), Some(&"b"));
    }

    #[test]
    fn the_same_id_updates_in_place_and_starts_its_dwell_again() {
        let t0 = Instant::now();
        let mut queue = Queue::new(4);
        raise(&mut queue, "copy", t0);
        raise(&mut queue, "other", t0);
        let replaced = queue.push("copy".into(), "copied again", DWELL, t0 + ms(3000));
        assert_eq!(replaced, Some("copy"));
        assert_eq!(
            places(&queue),
            [
                ("other".into(), Place::Shown),
                ("copy".into(), Place::Shown)
            ],
            "it keeps its place"
        );
        assert_eq!(queue.get("copy"), Some(&"copied again"));
        let copy = queue
            .entries()
            .find(|(entry, _)| entry.id == "copy")
            .unwrap()
            .0;
        assert_eq!(copy.remaining(t0 + ms(3000)), Some(ms(4000)));
        // Raised again while it leaves: a new toast, newest first.
        queue.dismiss("copy", t0 + ms(3500));
        assert_eq!(
            queue.push("copy".into(), "third", DWELL, t0 + ms(3600)),
            None
        );
        assert_eq!(queue.entries().next().unwrap().0.id, "copy");
        assert_eq!(queue.place("copy"), Some(Place::Shown));
    }

    #[test]
    fn a_toast_without_a_dwell_stays_until_dismissed() {
        let t0 = Instant::now();
        let mut queue = Queue::new(4);
        queue.push("sticky".into(), "sticky", None, t0);
        assert_eq!(queue.due_in(t0, EXIT), None);
        assert!(queue.expire(t0 + ms(3_600_000)).is_empty());
        assert_eq!(queue.place("sticky"), Some(Place::Shown));
    }
}
