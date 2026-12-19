//! The line of an action the agent took on another agent: a sub-agent it
//! started (F-108: TRC-29). What it says is the caller's (the desktop's
//! reading of OpenCode's `task` calls); how it looks is here.
//!
//! # Anatomy
//!
//! The frame of a group's header ([`crate::ActivityHeader`]): at least
//! [`ACTIVITY_ROW`] high, the 18 px lead, 8 px, then on one baseline 4 px
//! apart: the action ("Started") in the secondary ink, the chat it started
//! in the link ink, as a mention of that chat, and what kind of agent it is
//! in the tertiary ink at the small size. The lead holds the bot glyph at
//! the row size (13 px): quiet at rest, a step brighter while the sub-agent
//! works, the alert circle in the danger hue once it failed, the action and
//! the chat then in the danger hue too.
//!
//! # States
//!
//! | State | Line |
//! | --- | --- |
//! | Rest | no fill |
//! | Hover | the ghost hover wash; the action a step brighter (the reference has none) |
//! | Pressed | the ghost pressed wash, at once |
//! | Focus visible | the focus ring, for keyboard focus only |
//! | Working | the glyph a step brighter, busy, described "In progress" |
//! | Failed | the alert circle and the danger hue, valued by the error |
//!
//! Selected and disabled do not apply: a line always opens something, the
//! chat it started or, when that chat is not known, the call's detail.
//!
//! # Keyboard and pointer
//!
//! Tab reaches it; a click, Enter or Space opens.
//!
//! # Automation
//!
//! A button with its caller's id, named by the whole sentence ("Started
//! Review the rows"), described by the agent's kind (and "In progress"
//! while it works), valued by its error, with its command.

use crate::activity_row::lead;
use crate::automation::{Automation as _, Node, Role};
use crate::focus;
use crate::icon::{Glyph, IconName};
use crate::interaction::{Fill, TrackInteraction as _, tracker};
use crate::list_row::emphasis;
use crate::metrics::{ACTIVITY_ROW, READING_TEXT};
use crate::theme::ActiveTheme as _;
use crate::tokens::{radius, space, text};
use gpui_kit::base::Button as Control;
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{
    App, ClickEvent, ElementId, IntoElement, ParentElement as _, RenderOnce, SharedString,
    Styled as _, Window, div,
};
use std::rc::Rc;

type ClickHandler = Rc<dyn Fn(&ClickEvent, &mut Window, &mut App)>;

/// How the sub-agent stands.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum AgentLineState {
    Rest,
    /// Its call runs: the sub-agent works.
    Working,
    /// Its call failed, with what the tool said.
    Failed(SharedString),
}

/// What a working line adds to its description (TRC-29: "In progress").
pub const IN_PROGRESS: &str = "In progress";

/// The line. See the module documentation.
#[derive(IntoElement)]
pub struct AgentLine {
    id: SharedString,
    action: SharedString,
    chat: Option<SharedString>,
    kind: Option<SharedString>,
    state: AgentLineState,
    command: Option<SharedString>,
    on_open: Option<ClickHandler>,
}

impl AgentLine {
    /// `action` says what was done ("Started"); [`AgentLine::chat`] names
    /// the chat it started, when known.
    pub fn new(id: impl Into<SharedString>, action: impl Into<SharedString>) -> Self {
        Self {
            id: id.into(),
            action: action.into(),
            chat: None,
            kind: None,
            state: AgentLineState::Rest,
            command: None,
            on_open: None,
        }
    }

    pub fn chat(mut self, chat: Option<SharedString>) -> Self {
        self.chat = chat;
        self
    }

    /// What kind of agent it is, or what it was asked, after the chat.
    pub fn kind(mut self, kind: Option<SharedString>) -> Self {
        self.kind = kind;
        self
    }

    pub fn state(mut self, state: AgentLineState) -> Self {
        self.state = state;
        self
    }

    pub fn command(mut self, command: impl Into<SharedString>) -> Self {
        self.command = Some(command.into());
        self
    }

    pub fn on_open(
        mut self,
        handler: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_open = Some(Rc::new(handler));
        self
    }

    /// The sentence it reads as: the action, then the chat.
    pub fn sentence(action: &str, chat: Option<&str>) -> String {
        match chat {
            Some(chat) => format!("{action} {chat}"),
            None => action.to_string(),
        }
    }
}

impl RenderOnce for AgentLine {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let colors = cx.theme().colors;
        let id = ElementId::Name(self.id.clone());
        let state = tracker(&id, window, cx);
        let interaction = *state.read(cx);
        let alpha = Fill::ghost(cx).sample(&id, interaction, true, window, cx);
        let lit = emphasis(&id, "lit", interaction.hovered, window, cx);
        let (action_ink, _) = crate::disclosure::inks(&colors, lit);
        let focus_handle = focus::handle(&id, window, cx);
        let ring_visible = focus::is_visible(&focus_handle, window);
        let ring = focus::ring(&id, ring_visible, radius::CONTROL, window, cx);
        let failed = match &self.state {
            AgentLineState::Failed(error) => Some(error.clone()),
            _ => None,
        };
        let working = self.state == AgentLineState::Working;
        let (glyph, glyph_ink) = match &self.state {
            AgentLineState::Rest => (IconName::Bot, colors.text_tertiary),
            AgentLineState::Working => (IconName::Bot, colors.text_secondary),
            AgentLineState::Failed(_) => (IconName::CircleAlert, colors.danger),
        };
        let (action_ink, chat_ink) = if failed.is_some() {
            (colors.danger, colors.danger)
        } else {
            (action_ink, colors.stage.link)
        };
        let sentence = Self::sentence(&self.action, self.chat.as_deref());
        let description = match (&self.kind, working) {
            (Some(kind), true) => Some(format!("{kind}, {IN_PROGRESS}")),
            (None, true) => Some(IN_PROGRESS.to_string()),
            (Some(kind), false) => Some(kind.to_string()),
            (None, false) => None,
        };
        let mut node = Node::new(self.id.clone(), Role::Button, sentence.clone())
            .busy(working)
            .hovered(interaction.hovered)
            .pressed(interaction.is_pressed())
            .focus(&focus_handle, window);
        node.description = description.map(Into::into);
        node.value = failed;
        node.command = self.command;
        Control::new(id)
            .relative()
            .w_full()
            .flex_none()
            .min_h(ACTIVITY_ROW)
            .justify_start()
            .gap(space::SM)
            // The lead stays on the column's edge; the end clears the wash.
            .pr(space::XS)
            .rounded(radius::CONTROL)
            .bg(colors.wash(alpha))
            .accessibility_label(sentence)
            .track_focus(&focus_handle)
            .cursor_pointer()
            .track_interaction(&state)
            .when_some(self.on_open, |line, open| {
                line.on_click(move |event, window, cx| open(event, window, cx))
            })
            .child(lead(Glyph::ROW.icon(glyph, glyph_ink)))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .flex()
                    .items_baseline()
                    .gap(space::XS)
                    .text_size(READING_TEXT.0)
                    .line_height(READING_TEXT.1)
                    .child(div().flex_none().text_color(action_ink).child(self.action))
                    .when_some(self.chat, |line, chat| {
                        line.child(div().min_w_0().truncate().text_color(chat_ink).child(chat))
                    })
                    .when_some(self.kind, |line, kind| {
                        line.child(
                            div()
                                .min_w_0()
                                .truncate()
                                .text_size(text::SMALL.0)
                                .line_height(text::SMALL.1)
                                .text_color(colors.text_tertiary)
                                .child(kind),
                        )
                    }),
            )
            .child(ring)
            .automation(node)
    }
}
