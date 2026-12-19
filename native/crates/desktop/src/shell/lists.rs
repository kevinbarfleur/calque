//! The lists from the keyboard: the project tree in the sidebar and the
//! Activity tab's feed in the dock (Hideout's list keys, F-052).
//!
//! # Tab stop
//!
//! Each list is one tab stop: the row of what it has chosen (the open item,
//! the entry last opened), or its first row. Tab enters the list there and
//! the next Tab leaves it.
//!
//! # Keys
//!
//! Up and Down (`list.previous`, `list.next`) go from the row that holds
//! the keyboard, or else from the chosen row, to the row above or below;
//! Home and End (`list.first`, `list.last`) go to the ends. They stop at the
//! ends and keep the keyboard on the row they reach. In the tree, the item
//! reached opens, as Hideout's chats do; in the feed, the row reached only
//! takes the keyboard, since opening an entry changes the open item (see
//! `activity`). Enter and Space on a row run its own command.
//!
//! A row given the keyboard before it is drawn takes it on the frame that
//! draws it, within a couple of frames.
//!
//! # Board
//!
//! A study opened by a click, from the feed or from a verdict gives the
//! keyboard to its board once it shows (`board`).

use super::Shell;
use crate::commands::{Command, Invocation};
use crate::navigation::{self, ListKind, ViewportMode};
use gpui_kit::{App, Context, Window};
use serde_json::{Value, json};

/// How many frames a row given the keyboard waits to be drawn.
const TRIES: u8 = 3;

/// What the list keys keep between frames.
#[derive(Default)]
pub(super) struct Lists {
    /// A row that takes the keyboard once it is drawn, and the frames left.
    pending: Option<(String, u8)>,
    /// The list and row that held the keyboard on the last frame, or that
    /// the keys gave it to since.
    holder: Option<(ListKind, String)>,
}

/// A move along a list.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Move {
    Previous,
    Next,
    First,
    Last,
}

impl Move {
    fn of(command: Command) -> Option<Self> {
        match command {
            Command::ListPrevious => Some(Self::Previous),
            Command::ListNext => Some(Self::Next),
            Command::ListFirst => Some(Self::First),
            Command::ListLast => Some(Self::Last),
            _ => None,
        }
    }
}

/// Where a move from `from` lands in `keys`: none past an end. From no row,
/// the next is the first and the previous the last.
fn neighbour(keys: &[String], from: Option<&str>, by: Move) -> Option<usize> {
    let last = keys.len().checked_sub(1)?;
    let at = from.and_then(|from| keys.iter().position(|key| key == from));
    match (by, at) {
        (Move::First, _) | (Move::Next, None) => Some(0),
        (Move::Last, _) | (Move::Previous, None) => Some(last),
        (Move::Next, Some(at)) => (at < last).then_some(at + 1),
        (Move::Previous, Some(at)) => at.checked_sub(1),
    }
}

impl Shell {
    /// Settles the keyboard as a frame starts: notes the row that holds
    /// it, gives it to a row that waits for it, and to the board a place
    /// opened for.
    pub(super) fn settle_lists(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let focused = ui::automation::focused(window)
            .and_then(|(id, _)| ListKind::of_row(&id).map(|(list, key)| (list, key.to_string())));
        if focused.is_some() || self.lists.pending.is_none() {
            self.lists.holder = focused;
        }
        if let Some((id, tries)) = self.lists.pending.take() {
            match ui::automation::focus_handle(window, &id) {
                Some(handle) => window.focus(&handle, cx),
                None if tries > 0 => {
                    self.lists.pending = Some((id, tries - 1));
                    window.request_animation_frame();
                }
                None => {}
            }
        }
        let board = navigation::current(cx).study().is_some()
            && navigation::viewport(cx) == ViewportMode::Board;
        if self.focus_board && board {
            self.focus_board = false;
            window.focus(&self.board_focus, cx);
        }
    }

    /// The lists drawn now: the tree while the sidebar shows, the feed
    /// while the dock shows the Activity tab.
    pub(super) fn shown_lists(&self, item: &navigation::Item, cx: &App) -> Vec<ListKind> {
        let mut lists = Vec::new();
        if self.sidebar_shows(cx) && self.gallery_section(cx).is_none() {
            lists.push(ListKind::Tree);
        }
        if item.has_viewport()
            && super::dock::shown(cx)
            && super::dock::tab(cx) == crate::navigation::DockTab::Activity
            && self.gallery_section(cx).is_none()
        {
            lists.push(ListKind::Feed);
        }
        lists
    }

    /// The list that holds the keyboard.
    pub(super) fn list_holder(&self) -> Option<ListKind> {
        self.lists.holder.as_ref().map(|(list, _)| *list)
    }

    /// The row of `list` that holds the keyboard, by its key.
    pub(super) fn lists_holder_key(&self, list: ListKind) -> Option<String> {
        self.lists
            .holder
            .as_ref()
            .filter(|(held, _)| *held == list)
            .map(|(_, key)| key.clone())
    }

    /// The keys of a list's rows, top to bottom.
    fn list_keys(&self, list: ListKind, cx: &App) -> Vec<String> {
        let content = crate::library::content(cx);
        match list {
            ListKind::Tree => self
                .shown_items(&content, &navigation::current(cx), cx)
                .iter()
                .map(|item| item.slug())
                .collect(),
            ListKind::Feed => self
                .shown_entries(&content)
                .iter()
                .map(|entry| entry.n.to_string())
                .collect(),
        }
    }

    /// The row a list has chosen, by its key.
    fn list_choice(&self, list: ListKind, cx: &App) -> Option<String> {
        match list {
            ListKind::Tree => Some(navigation::current(cx).slug()),
            ListKind::Feed => self.activity.opened.map(|n| n.to_string()),
        }
    }

    /// Runs a list key.
    pub(super) fn walk_list(
        &mut self,
        invocation: &Invocation,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let facts = self.facts(cx);
        let Some(list) = invocation.list_arg(&facts) else {
            return;
        };
        let Some(by) = Move::of(invocation.command) else {
            return;
        };
        let keys = self.list_keys(list, cx);
        let from = self
            .lists_holder_key(list)
            .or_else(|| self.list_choice(list, cx));
        let Some(index) = neighbour(&keys, from.as_deref(), by) else {
            return;
        };
        let key = keys[index].clone();
        match list {
            ListKind::Tree => {
                let content = crate::library::content(cx);
                let shown = self.shown_items(&content, &navigation::current(cx), cx);
                if let Some(item) = shown.get(index).cloned() {
                    self.open_item(&item, window, cx);
                }
            }
            ListKind::Feed => self.activity.scroll.scroll_to_item(index),
        }
        self.lists.holder = Some((list, key.clone()));
        self.lists.pending = Some((format!("{}.{key}", list.prefix()), TRIES));
    }

    /// The lists as `state.get` reports them.
    pub(super) fn lists_state(&self) -> Value {
        json!({
            "holder": self.lists.holder.as_ref().map(|(list, key)| json!({
                "list": list.key(),
                "row": format!("{}.{key}", list.prefix()),
            })),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::{Move, neighbour};

    #[test]
    fn the_keys_stop_at_the_ends() {
        let keys: Vec<String> = ["a", "b", "c"].map(String::from).to_vec();
        assert_eq!(neighbour(&keys, Some("a"), Move::Next), Some(1));
        assert_eq!(neighbour(&keys, Some("c"), Move::Next), None);
        assert_eq!(neighbour(&keys, Some("a"), Move::Previous), None);
        assert_eq!(neighbour(&keys, None, Move::Next), Some(0));
        assert_eq!(neighbour(&keys, None, Move::Previous), Some(2));
        assert_eq!(neighbour(&keys, Some("b"), Move::Last), Some(2));
        assert_eq!(neighbour(&keys, Some("b"), Move::First), Some(0));
        assert_eq!(neighbour(&[], None, Move::Next), None);
    }
}
