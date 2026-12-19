//! Blind pairs on the board (`docs/screens.md`, "Review"; the viewport of
//! `docs/mockups/views/review.png`).
//!
//! `pair.start` draws a pair on the open study: the same view under two
//! runs or lights, sides drawn at random by the core (`noyau.next_pair`).
//! The board shows the two images side by side in place of its render,
//! without saying which run or light each one is. Left is better, Can't
//! tell and Right is better answer (`pair.left`, `pair.equal`,
//! `pair.right`, on Left, Down and Right while the pair holds the
//! keyboard); the sides are then told under the buttons and the next pair
//! is drawn. Escape, or Back to the board, returns to the render
//! (`pair.stop`).
//!
//! The core records each answer under the writer's name: the person's as
//! `joueur`; an application an agent drives answers under the agent's name,
//! and says so.

use super::Shell;
use super::board::runs_of;
use crate::commands::{Command, Invocation, PAIR_CONTEXT, Refusal, Runs as _};
use crate::library::{Content, ImageKey, Load, Pairing};
use crate::metrics::MODE_SWITCH_ROOM;
use crate::navigation;
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use serde_json::{Value, json};
use service::model::{BlindPair, PairAnswer, PairSide, Winner};
use ui::automation::{Node, Role};
use ui::tokens::{FOCUS_RING, radius, space, text};
use ui::{ActiveTheme as _, Automation as _, Button, ButtonVariant, IconName, LoadingRegion};

/// The automation ids of the pair's parts.
pub const STAGE: &str = "viewport.pair";
pub const LAST: &str = "viewport.pair.last";

impl Shell {
    /// `pair.start`: the first pair of the open study, the keyboard on it.
    pub(super) fn start_pairs(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(name) = navigation::current(cx).study().map(str::to_string) else {
            return;
        };
        if let Some(library) = crate::library::global(cx) {
            library.update(cx, |library, cx| library.start_pairs(name, cx));
        }
        window.focus(&self.pair_focus, cx);
    }

    /// `pair.stop`: back to the render, the keyboard on the board.
    pub(super) fn stop_pairs(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(library) = crate::library::global(cx) {
            library.update(cx, |library, cx| library.stop_pairs(cx));
        }
        window.focus(&self.board_focus, cx);
    }

    /// `pair.left`, `pair.right` and `pair.equal`: the answer on the pair
    /// shown, with the invocation's note.
    pub(super) fn answer_pair(&mut self, invocation: &Invocation, cx: &mut Context<Self>) {
        let winner = match invocation.command {
            Command::PairLeft => Winner::Left,
            Command::PairRight => Winner::Right,
            _ => Winner::Equal,
        };
        let note = invocation.text_arg("note").unwrap_or_default().to_string();
        if let Some(library) = crate::library::global(cx) {
            library.update(cx, |library, cx| library.answer_pair(winner, note, cx));
        }
    }

    /// The pairs' state, as `state.get` reports it under `pair`: the sides
    /// of the pair shown stay unnamed, as on screen, until it is answered.
    pub(super) fn pair_state(&self, cx: &App) -> Value {
        let content = crate::library::content(cx);
        let Some(pairing) = &content.pairing else {
            return Value::Null;
        };
        let shown = pairing.shown();
        let image = |side: Option<&PairSide>| {
            side.map(|side| {
                content
                    .image(&ImageKey::new(&side.name, &side.run, &side.file))
                    .map_or("wanted", Load::key)
            })
        };
        json!({
            "name": pairing.name,
            "pair": match &pairing.pair {
                Load::Ready(None) => "none",
                other => other.key(),
            },
            "view": shown.map(|pair| pair.left.view.clone()),
            "images": [image(shown.map(|pair| &pair.left)), image(shown.map(|pair| &pair.right))],
            "answered": pairing.answered.len(),
            "last": pairing.answered.last().map(|answer| json!({
                "winner": answer.winner,
                "actor": answer.actor,
                "left": { "run": answer.left.run, "light": answer.left.light },
                "right": { "run": answer.right.run, "light": answer.right.light },
            })),
        })
    }

    /// The pair in place of the board's render.
    pub(super) fn pair_view(
        &mut self,
        name: &str,
        pairing: &Pairing,
        content: &Content,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let colors = cx.theme().colors;
        let body: AnyElement = match &pairing.pair {
            Load::Loading => {
                LoadingRegion::new("viewport.pair.loading", "Drawing a blind pair", true)
                    .centered()
                    .into_any_element()
            }
            Load::Failed(why) => self.pair_note(
                "viewport.pair.failed",
                format!("The pair could not be drawn: {why}"),
                colors.danger,
                cx,
            ),
            Load::Ready(None) => self.pair_note(
                "viewport.pair.none",
                "No pair is left to judge on this study: every view has been answered, \
                 or none has two runs or lights."
                    .to_string(),
                colors.text_secondary,
                cx,
            ),
            Load::Ready(Some(pair)) => self.pair_sides(pair, content, cx),
        };
        let focused = self.pair_focus.is_focused(window);
        let ring = focused && window.last_input_was_keyboard();
        let focus = self.pair_focus.clone();
        let count = pairing.answered.len();
        let heading = match count {
            0 => "Blind pair".to_string(),
            1 => "Blind pair, 1 answered".to_string(),
            count => format!("Blind pair, {count} answered"),
        };
        let numbered = numbered_runs(name, content);
        let last = pairing
            .answered
            .last()
            .map(|answer| told(answer, &numbered));
        div()
            .id(STAGE)
            .relative()
            .flex_1()
            .min_h_0()
            .flex()
            .flex_col()
            .items_center()
            .gap(space::MD)
            .px(space::XL)
            .pt(space::LG + MODE_SWITCH_ROOM + space::SM)
            .pb(space::LG)
            .key_context(PAIR_CONTEXT)
            .track_focus(&self.pair_focus)
            .on_mouse_down(MouseButton::Left, move |_, window, cx| {
                window.focus(&focus, cx);
            })
            .child(
                div()
                    .flex_none()
                    .flex()
                    .flex_col()
                    .items_center()
                    .gap(space::XS)
                    .child(
                        div()
                            .text_size(text::SMALL.0)
                            .line_height(text::SMALL.1)
                            .text_color(colors.text_tertiary)
                            .child(heading),
                    )
                    .child(
                        div()
                            .text_size(text::HEADLINE.0)
                            .line_height(text::HEADLINE.1)
                            .font_weight(FontWeight::SEMIBOLD)
                            .child("Which reads better?"),
                    )
                    .children(pairing.shown().map(|pair| {
                        div()
                            .text_size(text::BODY.0)
                            .line_height(text::BODY.1)
                            .text_color(colors.text_secondary)
                            .child(format!(
                                "The same view, {}. Which run and light each side shows stays \
                                 hidden until you choose.",
                                pair.left.view
                            ))
                    })),
            )
            .child(body)
            .child(self.pair_buttons(cx))
            .children(last.map(|last| {
                div()
                    .flex_none()
                    .max_w_full()
                    .text_size(text::BODY.0)
                    .line_height(text::BODY.1)
                    .text_color(colors.text_secondary)
                    .child(last.clone())
                    .automation(Node::new(LAST, Role::Text, last))
            }))
            .when(ring, |stage| {
                stage.child(
                    div()
                        .absolute()
                        .inset_0()
                        .border(FOCUS_RING)
                        .border_color(colors.focus_ring),
                )
            })
            .automation(
                Node::new(STAGE, Role::Region, "Blind pair")
                    .value(
                        pairing
                            .shown()
                            .map(|pair| pair.left.view.clone())
                            .unwrap_or_default(),
                    )
                    .focus(&self.pair_focus, window),
            )
            .into_any_element()
    }

    /// The two images side by side, each with its side's word.
    fn pair_sides(
        &self,
        pair: &BlindPair,
        content: &Content,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let side = |key: &'static str, word: &'static str, side: &PairSide, cx: &App| {
            let colors = cx.theme().colors;
            let picture: AnyElement =
                match content.image(&ImageKey::new(&side.name, &side.run, &side.file)) {
                    Some(Load::Ready(image)) => img(image.clone())
                        .size_full()
                        .object_fit(ObjectFit::Cover)
                        .into_any_element(),
                    Some(Load::Failed(why)) => div()
                        .text_color(colors.danger)
                        .child(format!("This image could not be read: {why}"))
                        .into_any_element(),
                    _ => LoadingRegion::new(
                        SharedString::from(format!("{STAGE}.{key}.loading")),
                        "Loading the image",
                        true,
                    )
                    .centered()
                    .into_any_element(),
                };
            // The picture's own 16:9, its word on a plate over its corner.
            div()
                .relative()
                .flex_1()
                .min_w_0()
                .max_h_full()
                .aspect_ratio(16. / 9.)
                .flex()
                .items_center()
                .justify_center()
                .overflow_hidden()
                .rounded(radius::CARD)
                .bg(colors.placeholder())
                .child(picture)
                .child(
                    div()
                        .absolute()
                        .top(space::MD)
                        .left(space::MD)
                        .px(space::MD)
                        .py(space::HAIR)
                        .rounded(radius::CONTROL)
                        .bg(colors.overlay)
                        .text_size(text::SMALL.0)
                        .line_height(text::SMALL.1)
                        .font_weight(FontWeight::SEMIBOLD)
                        .child(word),
                )
                .automation(Node::new(
                    format!("{STAGE}.{key}"),
                    Role::Card,
                    format!("{word} image"),
                ))
        };
        div()
            .flex_1()
            .min_h_0()
            .w_full()
            .flex()
            .items_center()
            .gap(space::LG)
            .child(side("left", "Left", &pair.left, cx))
            .child(side("right", "Right", &pair.right, cx))
            .into_any_element()
    }

    /// What the pair says in place of its images.
    fn pair_note(
        &self,
        id: &'static str,
        said: String,
        color: Hsla,
        _cx: &mut Context<Self>,
    ) -> AnyElement {
        div()
            .flex_1()
            .min_h_0()
            .flex()
            .items_center()
            .justify_center()
            .text_color(color)
            .child(said.clone())
            .automation(Node::new(id, Role::Status, said))
            .into_any_element()
    }

    /// Left is better, Can't tell, Right is better, and Back to the board,
    /// each disabled with its reason while its rule refuses it.
    fn pair_buttons(&self, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let colors = cx.theme().colors;
        let facts = self.facts(cx);
        let button = |command: Command,
                      label: &'static str,
                      glyph: IconName,
                      variant: ButtonVariant,
                      cx: &mut Context<Self>| {
            let refused = match Invocation::new(command).check(&facts) {
                Err(Refusal::Disabled(reason)) => Some(reason),
                _ => None,
            };
            let id = command.spec().id;
            div()
                .id(SharedString::from(format!("{STAGE}.{id}.tip")))
                .flex_none()
                .when_some(refused, |slot, reason| {
                    slot.tooltip(ui::tooltip(format!("{label}\n{reason}")))
                })
                .child(
                    Button::new(format!("{STAGE}.{id}"), label)
                        .variant(variant)
                        .icon(glyph)
                        .disabled(refused.is_some())
                        .runs(command, cx)
                        .on_click(cx.listener(move |this, _, window, cx| {
                            let _ = this.run(Invocation::new(command), window, cx);
                        })),
                )
        };
        div()
            .flex_none()
            .flex()
            .flex_col()
            .items_center()
            .gap(space::SM)
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(space::SM)
                    .child(button(
                        Command::PairLeft,
                        "Left is better",
                        IconName::ArrowLeft,
                        ButtonVariant::Secondary,
                        cx,
                    ))
                    .child(button(
                        Command::PairEqual,
                        "Can't tell",
                        IconName::Equal,
                        ButtonVariant::Secondary,
                        cx,
                    ))
                    .child(button(
                        Command::PairRight,
                        "Right is better",
                        IconName::ArrowRight,
                        ButtonVariant::Secondary,
                        cx,
                    ))
                    .child(button(
                        Command::PairStop,
                        "Back to the board",
                        IconName::X,
                        ButtonVariant::Ghost,
                        cx,
                    )),
            )
            .child(
                div()
                    .text_size(text::SMALL.0)
                    .line_height(text::SMALL.1)
                    .text_color(colors.text_tertiary)
                    .child("Keys: Left, Right, Down for can't tell, Esc for the board."),
            )
    }
}

/// The last pair's view and sides, told once it is answered: "Last pair,
/// arrivee: You chose the right, matin-de-brume of run 13, over
/// fin-d-apres-midi of run 12."
fn told(answer: &PairAnswer, runs: &[(String, usize)]) -> String {
    let (left, right) = (
        side_said(&answer.left, runs),
        side_said(&answer.right, runs),
    );
    let who = if answer.actor == service::PERSON {
        "You".to_string()
    } else {
        answer.actor.clone()
    };
    let view = &answer.left.view;
    match answer.winner {
        Winner::Left => format!("Last pair, {view}: {who} chose the left, {left}, over {right}."),
        Winner::Right => {
            format!("Last pair, {view}: {who} chose the right, {right}, over {left}.")
        }
        _ => format!("Last pair, {view}: {who} could not tell {left} from {right}."),
    }
}

/// The study's runs, each with its number among them, the first 1.
pub(super) fn numbered_runs(name: &str, content: &Content) -> Vec<(String, usize)> {
    let runs = runs_of(name, content);
    runs.iter()
        .enumerate()
        .map(|(index, run)| (run.clone(), runs.len() - index))
        .collect()
}

/// One side by its light and its run's number: "matin-de-brume of run 13".
fn side_said(side: &PairSide, runs: &[(String, usize)]) -> String {
    match runs.iter().find(|(run, _)| *run == side.run) {
        Some((_, number)) => format!("{} of run {number}", side.light),
        None => format!("{} of run {}", side.light, side.run),
    }
}

/// What an answer chose, without its side: "preferred matin-de-brume of run
/// 13 over fin-d-apres-midi of run 12", or "could not tell … from …".
pub(super) fn choice_said(answer: &PairAnswer, runs: &[(String, usize)]) -> String {
    let (left, right) = (
        side_said(&answer.left, runs),
        side_said(&answer.right, runs),
    );
    match answer.winner {
        Winner::Left => format!("preferred {left} over {right}"),
        Winner::Right => format!("preferred {right} over {left}"),
        _ => format!("could not tell {left} from {right}"),
    }
}

#[cfg(test)]
mod tests {
    use super::{choice_said, told};
    use service::model::{PairAnswer, PairSide, Winner};

    fn side(run: &str, light: &str) -> PairSide {
        PairSide {
            name: "v06".into(),
            run: run.into(),
            light: light.into(),
            view: "arrivee".into(),
            file: format!("{light}__arrivee.png"),
        }
    }

    #[test]
    fn an_answer_tells_both_sides_by_their_run_number() {
        let runs = vec![("r13".to_string(), 13), ("r12".to_string(), 12)];
        let mut answer = PairAnswer {
            t: None,
            actor: service::PERSON.into(),
            left: side("r13", "matin-de-brume"),
            right: side("r12", "fin-d-apres-midi"),
            winner: Winner::Right,
            note: String::new(),
        };
        assert_eq!(
            told(&answer, &runs),
            "Last pair, arrivee: You chose the right, fin-d-apres-midi of run 12, over \
             matin-de-brume of run 13."
        );
        answer.winner = Winner::Equal;
        answer.actor = "Fil de l'outil".into();
        assert_eq!(
            told(&answer, &runs),
            "Last pair, arrivee: Fil de l'outil could not tell matin-de-brume of run 13 from \
             fin-d-apres-midi of run 12."
        );
        answer.winner = Winner::Left;
        assert_eq!(
            choice_said(&answer, &runs),
            "preferred matin-de-brume of run 13 over fin-d-apres-midi of run 12"
        );
    }
}
