//! Gallery section: the composer card (F-076).
//!
//! Four live cards: a chat's composer with room for all its tools (its
//! agent status chip idle, working while the Running switch is on, when
//! the child agents chip counts two sub-agents and the activity chip a
//! running call and a queued message),
//! whose text grows on the spring as lines are typed and whose Running
//! switch brings the stop disc; the same card in a narrow box, whose tools
//! scroll under their edge fades and whose model chip has dropped its
//! effort; in a narrower box, the chip's mark alone; and a new chat's
//! composer, three lines tall, its project chips leading the row. The
//! section is the region `gallery.composer`; a card is the region
//! `gallery.composer.<card>.card` (`chat`, `narrow`, `narrowest`,
//! `new_chat`), its message box `gallery.composer.<card>.input` and its
//! controls `gallery.composer.<card>.<part>`; the Running switch is
//! `gallery.composer.running.toggle`.

use crate::activity_chip::ActivityChip;
use crate::agents_chip::AgentsChip;
use crate::automation::{Automation as _, Node, Role};
use crate::button::Button;
use crate::composer_card::{self, ComposerCard, ComposerCardState, ModelFit};
use crate::icon::{IconButton, IconButtonVariant, IconName, Symbol};
use crate::model_chip::ModelChip;
use crate::pill::Pill;
use crate::status_chip::StatusChip;
use crate::theme::ActiveTheme as _;
use crate::tokens::{space, text};
use crate::working_mark::Activity;
use gpui_kit::component::input::TextareaState;
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{
    AnyElement, App, AppContext as _, ClickEvent, Context, Div, Entity, FontWeight, IntoElement,
    ParentElement as _, Pixels, Render, SharedString, Styled as _, Window, div, px,
};

/// The boxes the cards are drawn in: a pane's column, a narrow pane, a
/// narrower one. Gallery measures, not tokens.
const WIDE: Pixels = px(720.);
const NARROW: Pixels = px(300.);
const NARROWEST: Pixels = px(220.);

/// One card of the section.
struct Card {
    key: &'static str,
    text: Entity<TextareaState>,
    state: ComposerCardState,
}

impl Card {
    fn new(key: &'static str, window: &mut Window, cx: &mut App) -> Self {
        Self {
            key,
            text: cx.new(|cx| {
                TextareaState::new(window, cx)
                    .placeholder("Message the agent")
                    .auto_grow(1, composer_card::MAX_LINES)
            }),
            state: ComposerCardState::new(),
        }
    }

    fn id(&self, part: &str) -> String {
        format!("gallery.composer.{}.{part}", self.key)
    }
}

pub struct ComposerSection {
    chat: Card,
    narrow: Card,
    narrowest: Card,
    new_chat: Card,
    running: bool,
}

impl ComposerSection {
    pub fn new(window: &mut Window, cx: &mut App) -> Entity<Self> {
        let chat = Card::new("chat", window, cx);
        let narrow = Card::new("narrow", window, cx);
        let narrowest = Card::new("narrowest", window, cx);
        let new_chat = Card::new("new_chat", window, cx);
        cx.new(|_| Self {
            chat,
            narrow,
            narrowest,
            new_chat,
            running: false,
        })
    }

    /// The state of a card, for tests.
    pub fn card_state(&self, key: &str) -> Option<&ComposerCardState> {
        [&self.chat, &self.narrow, &self.narrowest, &self.new_chat]
            .into_iter()
            .find(|card| card.key == key)
            .map(|card| &card.state)
    }
}

fn caption(title: &'static str, cx: &App) -> Div {
    div()
        .text_size(text::SMALL.0)
        .line_height(text::SMALL.1)
        .font_weight(FontWeight::MEDIUM)
        .text_color(cx.theme().colors.text_tertiary)
        .child(title)
}

/// A sample model chip (F-080): Claude Sonnet 4.5 at high, without its
/// effort, or its mark.
fn model(id: String) -> impl Fn(ModelFit, &mut Window, &mut App) -> AnyElement + 'static {
    move |fit, _, _| {
        ModelChip::new(
            id.clone(),
            "anthropic",
            "claude-sonnet-4-5",
            "Claude Sonnet 4.5",
        )
        .variant(Some("high"))
        .efforts(["low", "medium", "high", "max"])
        .fit(fit)
        .on_click(|_, _, _| {})
        .into_any_element()
    }
}

/// The send disc, quiet while the box is empty.
fn send(card: &Card, cx: &App) -> IconButton {
    let empty = card.text.read(cx).value().trim().is_empty();
    IconButton::new(card.id("send"), Symbol::Send, "Send")
        .variant(IconButtonVariant::Solid)
        .disabled(empty)
}

/// A chat's tools: attach, the terminal, the agent status chip (F-082),
/// working while the Running switch is on, and three chips.
fn chat_tools(card: &Card, running: bool, composer: ComposerCard) -> ComposerCard {
    let activity = if running {
        Activity::Working
    } else {
        Activity::Idle
    };
    composer
        .leading(
            IconButton::new(card.id("attach"), IconName::Paperclip, "Attach files")
                .variant(IconButtonVariant::Round),
        )
        .leading(
            IconButton::new(card.id("terminal"), IconName::Terminal, "Terminal")
                .variant(IconButtonVariant::Round),
        )
        .leading(
            StatusChip::new(card.id("status"), activity)
                .elapsed(Some(if running { "now" } else { "32m" }))
                .on_click(|_, _, _| {}),
        )
        .leading(Pill::new(card.id("throttle"), "1m").icon(IconName::Funnel))
        .leading(Pill::new(card.id("tasks"), "Tasks").icon(IconName::ListChecks))
        .leading(Pill::new(card.id("files"), "Files").count(1))
        // Only while sub-agents work (F-089) and something runs (F-086),
        // the activity chip last of the row.
        .when(running, |composer| {
            composer
                .leading(AgentsChip::new(card.id("agents"), 2).on_click(|_, _, _| {}))
                .leading(ActivityChip::new(card.id("activity"), 1, 1).on_click(|_, _, _| {}))
        })
}

impl ComposerSection {
    fn chat_card(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let card = &self.chat;
        let mut composer = ComposerCard::new(card.id("card"), "Composer", &card.state).text(
            &card.text,
            Node::new(card.id("input"), Role::TextField, "Message the agent")
                .value(card.text.read(cx).value()),
        );
        composer = chat_tools(card, self.running, composer).model(model(card.id("model")));
        if self.running {
            composer = composer.action(
                IconButton::new(card.id("stop"), Symbol::Stop, "Stop")
                    .variant(IconButtonVariant::Solid),
            );
        }
        composer.action(send(card, cx))
    }

    fn narrow_card(&self, card: &Card, cx: &mut Context<Self>) -> impl IntoElement {
        let composer = ComposerCard::new(card.id("card"), "Composer", &card.state).text(
            &card.text,
            Node::new(card.id("input"), Role::TextField, "Message the agent")
                .value(card.text.read(cx).value()),
        );
        chat_tools(card, false, composer)
            .model(model(card.id("model")))
            .action(send(card, cx))
    }

    fn new_chat_card(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let card = &self.new_chat;
        ComposerCard::new(card.id("card"), "Composer", &card.state)
            .min_lines(3)
            .text(
                &card.text,
                Node::new(card.id("input"), Role::TextField, "Message the agent")
                    .value(card.text.read(cx).value()),
            )
            .leading(
                Pill::new(card.id("project"), "atlas")
                    .icon(IconName::Folder)
                    .chevron(),
            )
            .leading(
                Pill::new(card.id("checkout"), "main")
                    .icon(IconName::GitBranch)
                    .chevron(),
            )
            .model(model(card.id("model")))
            .action(send(card, cx))
    }
}

impl Render for ComposerSection {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let toggle = cx.listener(|section, _: &ClickEvent, _, cx| {
            section.running = !section.running;
            cx.notify();
        });
        let label: SharedString = if self.running {
            "Stop the turn".into()
        } else {
            "Start a turn".into()
        };
        div()
            .flex()
            .flex_col()
            .gap(space::XXL)
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(space::MD)
                    .child(caption("A chat: type lines to grow it", cx))
                    .child(div().w(WIDE).child(self.chat_card(cx)))
                    .child(div().flex().child(
                        Button::new("gallery.composer.running.toggle", label).on_click(toggle),
                    )),
            )
            .child(
                div()
                    .flex()
                    .gap(space::XXL)
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap(space::MD)
                            .child(caption("Narrow: the tools scroll, the effort drops", cx))
                            .child(div().w(NARROW).child(self.narrow_card(&self.narrow, cx))),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap(space::MD)
                            .child(caption("Narrower: the model's mark", cx))
                            .child(
                                div()
                                    .w(NARROWEST)
                                    .child(self.narrow_card(&self.narrowest, cx)),
                            ),
                    ),
            )
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(space::MD)
                    .child(caption("A new chat: three lines, its project first", cx))
                    .child(div().w(WIDE).child(self.new_chat_card(cx))),
            )
            .automation(Node::new("gallery.composer", Role::Region, "Composer"))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testkit::{Harness, Options};
    use gpui_kit::TestAppContext;
    use std::time::Duration;

    fn section(cx: &TestAppContext) -> Harness<ComposerSection> {
        let mut ui = Harness::mount(cx, Options::new(1100., 900.), ComposerSection::new);
        // A width is measured on one frame and followed on the next.
        ui.frame();
        ui.frame();
        ui
    }

    #[gpui_kit::test]
    fn each_card_shows_its_width_at_its_fit(cx: &mut TestAppContext) {
        let mut ui = section(cx);
        let tree = ui.frame();
        tree.assert_no_conflicts();
        let fit = |card: &str| {
            tree.expect(&format!("gallery.composer.{card}.card.trailing"))
                .value
                .clone()
                .unwrap_or_default()
        };
        assert_eq!(fit("chat"), "full");
        assert_eq!(fit("narrow"), "name");
        assert_eq!(fit("narrowest"), "mark");
        assert_eq!(fit("new_chat"), "full");
        // The narrow cards' tools run past their end and fade there.
        for card in ["narrow", "narrowest"] {
            let leading = tree.expect(&format!("gallery.composer.{card}.card.leading"));
            assert_eq!(leading.value.as_deref(), Some("after"), "{card}");
        }
        let leading = tree.expect("gallery.composer.chat.card.leading");
        assert_eq!(leading.value.as_deref(), Some("none"));
        // The new chat's text keeps three lines.
        let chat = tree.expect("gallery.composer.chat.card").bounds.height;
        let new_chat = tree.expect("gallery.composer.new_chat.card").bounds.height;
        assert_eq!(
            new_chat - chat,
            crate::metrics::COMPOSER_TEXT.1.as_f32() * 2.
        );
    }

    #[gpui_kit::test]
    fn typed_lines_grow_the_card_and_a_turn_brings_stop(cx: &mut TestAppContext) {
        let mut ui = section(cx);
        let before = ui.find("gallery.composer.chat.card").bounds.height;
        assert!(ui.find("gallery.composer.chat.send").states.disabled);
        ui.click("gallery.composer.chat.input");
        assert!(ui.insert_text("One\nTwo"));
        ui.frame();
        ui.advance(Duration::from_millis(1000));
        let after = ui.find("gallery.composer.chat.card").bounds.height;
        assert_eq!(after - before, crate::metrics::COMPOSER_TEXT.1.as_f32());
        assert!(!ui.find("gallery.composer.chat.send").states.disabled);
        assert!(!ui.frame().contains("gallery.composer.chat.stop"));
        let status = ui.find("gallery.composer.chat.status");
        assert_eq!(status.value.as_deref(), Some("idle"));
        assert_eq!(status.description.as_deref(), Some("32m"));
        ui.click("gallery.composer.running.toggle");
        assert!(ui.frame().contains("gallery.composer.chat.stop"));
        // The status chip turns to the turn (F-082).
        let status = ui.find("gallery.composer.chat.status");
        assert_eq!(status.value.as_deref(), Some("working"));
        assert_eq!(status.description.as_deref(), Some("now"));
        // The activity chip shows with the turn, last of the row (F-086).
        let activity = ui.find("gallery.composer.chat.activity");
        assert_eq!(&*activity.label, "1 running, 1 queued");
        assert!(status.bounds.x < activity.bounds.x);
        // The child agents chip before it (F-089).
        let agents = ui.find("gallery.composer.chat.agents");
        assert_eq!(&*agents.label, "2 agents");
        assert!(status.bounds.x < agents.bounds.x && agents.bounds.x < activity.bounds.x);
        ui.click("gallery.composer.running.toggle");
        assert!(!ui.frame().contains("gallery.composer.chat.activity"));
        assert!(!ui.frame().contains("gallery.composer.chat.agents"));
        ui.click("gallery.composer.running.toggle");
        let state = ui.read(|section, _| section.card_state("chat").cloned());
        assert_eq!(
            state.map(|state| state.control_state()["fit"].clone()),
            Some(serde_json::json!("full"))
        );
    }
}
