//! The person's message on its way to the agent (F-079: TRC-13, TRC-16,
//! TRP-05, MOT-17): a bubble pinned after the transcript until the agent
//! receives it, and the quiet note that says where it stands.
//!
//! # The bubble
//!
//! The plate of a sent message (the transcript's own: 12 by 8 padding,
//! radius 12, the stage's bubble fill, at most
//! [`BUBBLE_MAX_WIDTH`](crate::metrics::BUBBLE_MAX_WIDTH) of the row),
//! dimmed to [`DIMMED_OPACITY`](crate::tokens::DIMMED_OPACITY) while it
//! waits. The actions the caller gives it (Cancel, Send now) stand before it
//! on its row, undimmed, so they read as available. Its status is not
//! written inside the plate: the note under it says it, once (inventory
//! README, "Better than the original" 43).
//!
//! # The note
//!
//! One 12/16 line under the bubble, 3 px down and 6 px in from the
//! column's edge, at most 82% of the row, in the secondary ink (TRC-16).
//! It comes and goes on a spring: its height rides the layout spring from
//! nothing to its measured height ([`crate::motion::reveal`]) while its
//! text fades in over 180 ms ease-out, and out over 180 ms ease-in
//! ([`Appearance::note`]). A note that leaves keeps its last text until it
//! has gone (TRC-16, the reference's `OutgoingPendingNote`). Under reduced
//! motion the height lands at once and the fade keeps its timing.
//!
//! It waits [`NOTE`](crate::motion::delay::NOTE) (200 ms) before it springs
//! in, as a loader does: a state that passes within a blink, such as an idle
//! chat's message delivered at once, shows no note, so nothing flickers.
//! Draw [`PendingNote`] on every frame, also when it says nothing, so its
//! wait and its spring keep their state.
//!
//! # Automation
//!
//! The bubble is a message node named by its text, with the caller's
//! description and its state as its value (such as `queued`), busy while
//! it is on its way. The note is a status node named by its text while its
//! state holds; a note that leaves shows its last words without a node, so
//! nothing reads a state that is over.

use crate::automation::{Automation as _, Node, Role};
use crate::interaction::child_id;
use crate::metrics::{
    BUBBLE_MAX_WIDTH, PENDING_NOTE_INSET, PENDING_NOTE_MAX_WIDTH, PENDING_NOTE_TEXT,
    PENDING_NOTE_TOP,
};
use crate::motion::{self, Appearance};
use crate::theme::ActiveTheme as _;
use crate::tokens::{DIMMED_OPACITY, radius, space};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{
    AnyElement, App, ElementId, IntoElement, ParentElement as _, RenderOnce, SharedString,
    Styled as _, Window, div, relative,
};

/// A message on its way, pinned after the transcript.
#[derive(IntoElement)]
pub struct OutgoingBubble {
    id: SharedString,
    text: SharedString,
    description: Option<SharedString>,
    state: Option<SharedString>,
    busy: bool,
    dimmed: bool,
    actions: Vec<AnyElement>,
}

impl OutgoingBubble {
    /// `id` is the automation id, such as `pane.1.pending.local-1`; `text`
    /// the message.
    pub fn new(id: impl Into<SharedString>, text: impl Into<SharedString>) -> Self {
        Self {
            id: id.into(),
            text: text.into(),
            description: None,
            state: None,
            busy: false,
            dimmed: true,
            actions: Vec::new(),
        }
    }

    /// Who wrote it, as the transcript's messages say.
    pub fn description(mut self, description: impl Into<SharedString>) -> Self {
        self.description = Some(description.into());
        self
    }

    /// Where it stands, such as `queued`: its node's value.
    pub fn state(mut self, state: impl Into<SharedString>) -> Self {
        self.state = Some(state.into());
        self
    }

    /// On its way to the server, or being withdrawn.
    pub fn busy(mut self, busy: bool) -> Self {
        self.busy = busy;
        self
    }

    /// Dimmed while it waits (the default).
    pub fn dimmed(mut self, dimmed: bool) -> Self {
        self.dimmed = dimmed;
        self
    }

    /// A control before the bubble, such as Cancel.
    pub fn action(mut self, action: impl IntoElement) -> Self {
        self.actions.push(action.into_any_element());
        self
    }
}

impl RenderOnce for OutgoingBubble {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let colors = cx.theme().colors;
        let mut node = Node::new(self.id, Role::Message, self.text.clone()).busy(self.busy);
        if let Some(description) = self.description {
            node = node.description(description);
        }
        if let Some(state) = self.state {
            node = node.value(state);
        }
        div()
            .flex()
            .justify_end()
            .items_center()
            .gap(space::SM)
            .children(self.actions)
            .child(
                div()
                    .max_w(relative(BUBBLE_MAX_WIDTH))
                    .px(space::LG)
                    .py(space::MD)
                    .rounded(radius::OVERLAY)
                    .bg(colors.stage.bubble)
                    .when(self.dimmed, |bubble| bubble.opacity(DIMMED_OPACITY))
                    .child(self.text)
                    .automation(node),
            )
    }
}

/// The note under a message on its way; see the module documentation.
#[derive(IntoElement)]
pub struct PendingNote {
    id: SharedString,
    text: Option<SharedString>,
    scope: Option<SharedString>,
}

impl PendingNote {
    /// `id` is the automation id, such as `pane.1.pending.note`; `text`
    /// what it says, or `None` while it says nothing.
    pub fn new(id: impl Into<SharedString>, text: Option<SharedString>) -> Self {
        Self {
            id: id.into(),
            text,
            scope: None,
        }
    }

    /// What the note belongs to, such as a chat: another scope starts a
    /// note of its own, so the last chat's note does not leave in this one.
    pub fn scope(mut self, scope: impl Into<SharedString>) -> Self {
        self.scope = Some(scope.into());
        self
    }
}

/// What a note shows on this frame: what it says now, else what it said
/// last while it leaves.
pub fn shown_text(now: Option<&SharedString>, last: Option<&SharedString>) -> Option<SharedString> {
    now.or(last).cloned()
}

impl RenderOnce for PendingNote {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let colors = cx.theme().colors;
        let element = match &self.scope {
            Some(scope) => ElementId::Name(format!("{}#{scope}", self.id).into()),
            None => ElementId::Name(self.id.clone()),
        };
        // A note wanted for less than its delay never shows (`delay::NOTE`).
        let open = motion::delay::appear_after(
            child_id(&element, "delay"),
            self.text.is_some(),
            motion::delay::NOTE,
            window,
            cx,
        ) && self.text.is_some();
        let now = self.text.filter(|_| open);
        let last =
            window.use_keyed_state(child_id(&element, "text"), cx, |_, _| None::<SharedString>);
        let text = shown_text(now.as_ref(), last.read(cx).as_ref());
        if now.is_some() && last.read(cx).as_ref() != now.as_ref() {
            let now = now.clone();
            last.update(cx, |last, _| *last = now);
        }
        let fade = motion::presence(
            child_id(&element, "fade"),
            open,
            &Appearance::note(),
            window,
            cx,
        );
        let id = self.id;
        let (size, line) = PENDING_NOTE_TEXT;
        let body = motion::reveal(
            child_id(&element, "height"),
            open,
            window,
            cx,
            move |_, _| {
                let text = text.unwrap_or_default();
                let line = div()
                    .max_w(relative(PENDING_NOTE_MAX_WIDTH))
                    .text_size(size)
                    .line_height(line)
                    .text_color(colors.text_secondary)
                    .child(text.clone());
                // Leaving, it says what was: no status node any more.
                let line = if open {
                    line.automation(Node::new(id, Role::Status, text))
                        .into_any_element()
                } else {
                    line.into_any_element()
                };
                div()
                    .w_full()
                    .flex()
                    .justify_end()
                    .pt(PENDING_NOTE_TOP)
                    .pr(PENDING_NOTE_INSET)
                    .child(line)
                    .into_any_element()
            },
        );
        div()
            .w_full()
            .flex_none()
            .opacity(fade.opacity)
            .children(body)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::motion::presence::{Phase, PresenceState};
    use std::time::{Duration, Instant};

    #[test]
    fn the_note_fades_in_easing_out_and_out_easing_in_over_180_ms() {
        let ms = Duration::from_millis;
        let note = Appearance::note();
        let t0 = Instant::now();
        let mut state = PresenceState::absent(t0);
        assert_eq!(state.update(true, &note, false, t0).opacity, 0.);
        // Ease-out: past the straight line halfway.
        let rising = state.update(true, &note, false, t0 + ms(90)).opacity;
        assert!(rising > 0.5 && rising < 1., "{rising}");
        let shown = state.update(true, &note, false, t0 + ms(180));
        assert_eq!((shown.phase, shown.opacity), (Phase::Present, 1.));
        // Ease-in: still above the straight line halfway out.
        let t1 = t0 + ms(400);
        state.update(false, &note, false, t1);
        let falling = state.update(false, &note, false, t1 + ms(90)).opacity;
        assert!(falling > 0.5 && falling < 1., "{falling}");
        let gone = state.update(false, &note, false, t1 + ms(180));
        assert_eq!(gone.phase, Phase::Absent);
        // In place: a note does not travel.
        assert_eq!(
            note.offset,
            gpui_kit::point(gpui_kit::px(0.), gpui_kit::px(0.))
        );
        // Reduced motion keeps the fade's timing.
        let mut reduced = PresenceState::absent(t0);
        reduced.update(true, &note, true, t0);
        assert!(reduced.update(true, &note, true, t0 + ms(90)).opacity < 1.);
    }

    #[test]
    fn a_leaving_note_keeps_its_last_text() {
        let queued = SharedString::from("Queued: sent when the turn ends.");
        assert_eq!(shown_text(Some(&queued), None), Some(queued.clone()));
        // It says nothing now: the last text stays while it leaves.
        assert_eq!(shown_text(None, Some(&queued)), Some(queued.clone()));
        // A new text replaces the old one at once.
        let sending = SharedString::from("Sending");
        assert_eq!(shown_text(Some(&sending), Some(&queued)), Some(sending));
        assert_eq!(shown_text(None, None), None);
    }
}
