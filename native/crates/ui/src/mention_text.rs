//! A message's text with its file references as links (CMP-39, F-088).
//!
//! # Anatomy
//!
//! The text as it was written, line by line; words wrap as text does. A
//! reference ([`MentionRun::Link`]) is underlined and keeps the text's own
//! size and colour, as the reference's inline mention; it is never wider
//! than the text and ends in an ellipsis when it would be.
//!
//! # States
//!
//! - Hover: the pointer becomes a hand.
//! - Pressed: the link at 55 % ([`metrics::MENTION_PRESSED_OPACITY`]), as
//!   the reference's mention button.
//! - A click opens what it names ([`MentionText::on_open`]).
//!
//! The links appear with their text, at once.
//!
//! # Automation
//!
//! A link: `link` node `<id>.link.<key>` (`.<n>` after the key when the
//! same key comes again, from 2), named by its key, hovered and pressed,
//! with the owner's command. The text around it is the message's own node.

use crate::automation::{Automation as _, Node, Role};
use crate::interaction::{TrackInteraction as _, tracker};
use crate::metrics::MENTION_PRESSED_OPACITY;
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{
    AnyElement, App, ElementId, InteractiveElement as _, IntoElement, ParentElement as _,
    RenderOnce, SharedString, StatefulInteractiveElement as _, Styled as _, Window, div,
};
use std::collections::HashMap;
use std::rc::Rc;

/// A run of the text.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum MentionRun {
    Text(SharedString),
    /// A reference: what is written, and the key that names what it opens,
    /// such as a file's path.
    Link {
        written: SharedString,
        key: SharedString,
    },
}

type OpenHandler = Rc<dyn Fn(&SharedString, &mut Window, &mut App)>;

/// The text. See the module documentation.
#[derive(IntoElement)]
pub struct MentionText {
    id: SharedString,
    runs: Vec<MentionRun>,
    command: Option<SharedString>,
    on_open: Option<OpenHandler>,
}

/// What a line holds, in order.
enum Item {
    Text(String),
    /// The link at this index of the runs.
    Link(usize),
}

impl MentionText {
    pub fn new(id: impl Into<SharedString>, runs: Vec<MentionRun>) -> Self {
        Self {
            id: id.into(),
            runs,
            command: None,
            on_open: None,
        }
    }

    /// The command a link runs, from the application's command table.
    pub fn command(mut self, command: impl Into<SharedString>) -> Self {
        self.command = Some(command.into());
        self
    }

    /// A click on a link, with its key.
    pub fn on_open(
        mut self,
        handler: impl Fn(&SharedString, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_open = Some(Rc::new(handler));
        self
    }

    /// The text cut into lines, and each line into words that keep the
    /// whitespace after them, so a line wraps between words.
    fn lines(&self) -> Vec<Vec<Item>> {
        let mut lines: Vec<Vec<Item>> = vec![Vec::new()];
        let mut word = String::new();
        let flush = |word: &mut String, lines: &mut Vec<Vec<Item>>| {
            if !word.is_empty()
                && let Some(line) = lines.last_mut()
            {
                line.push(Item::Text(std::mem::take(word)));
            }
        };
        for (index, run) in self.runs.iter().enumerate() {
            match run {
                MentionRun::Text(text) => {
                    for c in text.chars() {
                        if c == '\n' {
                            flush(&mut word, &mut lines);
                            lines.push(Vec::new());
                            continue;
                        }
                        if !c.is_whitespace() && word.ends_with(char::is_whitespace) {
                            flush(&mut word, &mut lines);
                        }
                        word.push(c);
                    }
                    flush(&mut word, &mut lines);
                }
                MentionRun::Link { .. } => {
                    if let Some(line) = lines.last_mut() {
                        line.push(Item::Link(index));
                    }
                }
            }
        }
        lines
    }

    fn link(
        &self,
        link_id: SharedString,
        written: &SharedString,
        key: &SharedString,
        window: &mut Window,
        cx: &mut App,
    ) -> AnyElement {
        let element_id = ElementId::Name(link_id.clone());
        let pointer = tracker(&element_id, window, cx);
        let interaction = *pointer.read(cx);
        let mut node = Node::new(link_id, Role::Link, key.clone())
            .hovered(interaction.hovered)
            .pressed(interaction.is_pressed());
        node.command = self.command.clone();
        let open = self.on_open.clone();
        let key = key.clone();
        div()
            .id(element_id)
            .max_w_full()
            .truncate()
            .underline()
            .cursor_pointer()
            .when(interaction.is_pressed(), |link| {
                link.opacity(MENTION_PRESSED_OPACITY)
            })
            .track_interaction(&pointer)
            // The click is the link's alone: nothing behind a message takes
            // one, and stopping it here would keep the press drawn.
            .on_click(move |_, window, cx| {
                if let Some(open) = &open {
                    open(&key, window, cx);
                }
            })
            .child(written.clone())
            .automation(node)
            .into_any_element()
    }
}

impl RenderOnce for MentionText {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let mut seen: HashMap<SharedString, usize> = HashMap::new();
        let mut rows = Vec::new();
        for line in self.lines() {
            let mut items: Vec<AnyElement> = Vec::new();
            for item in line {
                match item {
                    Item::Text(text) => items.push(div().min_w_0().child(text).into_any_element()),
                    Item::Link(index) => {
                        let MentionRun::Link { written, key } = &self.runs[index] else {
                            continue;
                        };
                        let count = seen.entry(key.clone()).or_default();
                        *count += 1;
                        let link_id: SharedString = match *count {
                            1 => format!("{}.link.{key}", self.id).into(),
                            n => format!("{}.link.{key}.{n}", self.id).into(),
                        };
                        items.push(self.link(link_id, written, key, window, cx));
                    }
                }
            }
            if items.is_empty() {
                // An empty line keeps its height.
                items.push(div().child(" ").into_any_element());
            }
            rows.push(div().flex().flex_wrap().children(items));
        }
        div().flex().flex_col().children(rows)
    }
}
