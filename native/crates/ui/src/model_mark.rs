//! The model mark: which model a chat runs, at what effort, for which agent,
//! in 18 px at the end of its row (ROW-07, ROW-45, CHP-24, CHP-26, ICO-18).
//!
//! # Anatomy
//!
//! Left to right, 25.22 px wide ([`tokens::model_mark`]):
//!
//! - the provider's badge, 14.5 px square, 0.55 px in: the brand's initial
//!   in its colour on a tint of it, standing in for the vendor's logo until
//!   a licence review clears logos (inventory README, default 49);
//! - 1.67 px after it, a stack 8.5 px wide and 16 px high, raised by
//!   0.75 px: the model's initial (9 on 9) over the effort pie (7.5 px), or
//!   the initial alone, centred, when the effort is unknown.
//!
//! The badge, the initial and the pie share one ink: the brand's colour,
//! moved toward the text colour only as far as it needs to stand 3:1 from
//! the ground, or the text colour for a black or white brand
//! ([`brand::ink`]). The rules that read a session's provider, model and
//! variant are [`brand`] and [`effort`]; [`Facts`] holds what they decide.
//!
//! The reference draws the logo with an account's initial over its corner;
//! a single local server has one account, so the mark has no account letter
//! (12-gaps, ICO-18). The reference condenses a W or an M to 75 percent;
//! this mark draws them as the face does.
//!
//! # States
//!
//! The mark is not a control: a press on it is the row's. It has no state
//! of its own but hover, which shows its tooltip, and it keeps its ink on a
//! hovered, pressed, selected, unread or working row. There is no mark at
//! all for a chat whose model is unknown (ROW-07); the caller leaves it out.
//!
//! # Words
//!
//! The tooltip ([`crate::tooltip`]) and the accessible label are the same
//! words, model then effort then agent, joined by commas: "Opus 5, High,
//! Plan agent" ([`Facts::label`]). The model reads by the rule the
//! composer's chip follows ([`name`], D-045): the server's name for it when
//! the caller has one ([`ModelMark::name`]), else its identifier made
//! readable ("Opus"), never the identifier itself. They name no chord: the
//! mark runs nothing.
//!
//! # Automation
//!
//! A text node with the caller's id (`<row>.model` in the sidebar): its
//! label the words above, its value the model as `<provider>/<model>`, its
//! description the effort as reported, and the hovered state.

pub mod brand;
pub mod effort;
pub mod name;

use crate::automation::{Automation as _, Node, Role};
use crate::glyphs::EffortPie;
use crate::interaction::tracker;
use crate::theme::ActiveTheme as _;
use crate::tokens::model_mark as geometry;
use brand::Brand;
use effort::Steps;
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{
    App, ElementId, FontWeight, Hsla, InteractiveElement as _, IntoElement, ParentElement as _,
    RenderOnce, SharedString, StatefulInteractiveElement as _, Styled as _, Window, div,
};

/// What a mark shows and says, decided from a session's provider, model,
/// variant and agent alone.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Facts {
    /// The brand it wears, `None` for a provider no brand claims.
    pub brand: Option<Brand>,
    /// The badge's letter.
    pub badge: char,
    /// The colour of the badge, the initial and the pie, before it is made
    /// legible on the scheme's ground; `None` for the text colour.
    pub color: Option<u32>,
    /// The model's initial.
    pub initial: char,
    /// The pie, `None` when the effort is unknown.
    pub steps: Option<Steps>,
    /// The words: model, effort, agent.
    pub label: String,
}

impl Facts {
    /// Reads the mark of a session running `model` of `provider` with the
    /// variant `variant` for the agent `agent`, the model named by its
    /// identifier made readable.
    pub fn new(provider: &str, model: &str, variant: Option<&str>, agent: Option<&str>) -> Self {
        Self::named(provider, model, None, variant, agent)
    }

    /// As [`Facts::new`], the model named `listed`, the server's name for
    /// it, when the caller has one ([`name::model`]).
    pub fn named(
        provider: &str,
        model: &str,
        listed: Option<&str>,
        variant: Option<&str>,
        agent: Option<&str>,
    ) -> Self {
        let brand = brand::resolve(provider, model);
        let (badge, color) = match brand {
            Some(brand) => (brand.initial(), brand.color()),
            None => (
                brand::provider_initial(provider),
                Some(brand::fallback_color(provider)),
            ),
        };
        let parts = [
            Some(name::model(model, listed)),
            effort::word(variant),
            agent
                .map(str::trim)
                .filter(|agent| !agent.is_empty())
                .map(|agent| format!("{} agent", effort::capitalized(agent))),
        ];
        Self {
            brand,
            badge,
            color,
            initial: model_initial(brand, model),
            steps: effort::steps(brand, variant),
            label: parts.into_iter().flatten().collect::<Vec<_>>().join(", "),
        }
    }

    /// The ink of the badge, the initial and the pie in the scheme of
    /// `colors`.
    pub fn ink(&self, colors: &crate::theme::Colors) -> Hsla {
        brand::ink(self.color, colors)
    }
}

/// The model's own part of its id: after an aggregator's `vendor/` prefix.
fn bare(model: &str) -> &str {
    model.rsplit('/').next().unwrap_or(model)
}

/// A word that only numbers a model: `5`, `4o`, `20241022`, `v4`.
fn is_version(word: &str) -> bool {
    word.starts_with(|c: char| c.is_ascii_digit())
        || word
            .strip_prefix('v')
            .is_some_and(|rest| !rest.is_empty() && rest.chars().all(|c| c.is_ascii_digit()))
}

/// The model's initial (CHP-24): the first letter of the first word of its
/// name that neither repeats its brand nor numbers it (`S` for
/// `claude-sonnet-4-5` and `gpt-6.2-sol`, `O` for `opus`); else its first
/// letter or digit once the brand's words are gone; else `M`.
pub fn model_initial(brand: Option<Brand>, model: &str) -> char {
    let words: Vec<String> = brand::words(bare(model))
        .filter(|word| !brand.is_some_and(|brand| brand.claims(word)))
        .collect();
    words
        .iter()
        .find(|word| !is_version(word))
        .or_else(|| words.first())
        .and_then(|word| word.chars().next())
        .map(|c| c.to_ascii_uppercase())
        .unwrap_or('M')
}

/// The mark of a chat's model; see the module documentation.
#[derive(IntoElement)]
pub struct ModelMark {
    id: SharedString,
    provider: SharedString,
    model: SharedString,
    name: Option<SharedString>,
    variant: Option<SharedString>,
    agent: Option<SharedString>,
}

impl ModelMark {
    /// `id` is the automation id; `provider` and `model` name the model as
    /// the server does.
    pub fn new(
        id: impl Into<SharedString>,
        provider: impl Into<SharedString>,
        model: impl Into<SharedString>,
    ) -> Self {
        Self {
            id: id.into(),
            provider: provider.into(),
            model: model.into(),
            name: None,
            variant: None,
            agent: None,
        }
    }

    /// The server's name for the model, when the caller has it; without one
    /// the mark makes the identifier readable ([`name`]).
    pub fn name(mut self, name: Option<impl Into<SharedString>>) -> Self {
        self.name = name.map(Into::into);
        self
    }

    /// The variant the server reports, usually an effort level.
    pub fn variant(mut self, variant: Option<impl Into<SharedString>>) -> Self {
        self.variant = variant.map(Into::into);
        self
    }

    /// The agent the chat runs.
    pub fn agent(mut self, agent: Option<impl Into<SharedString>>) -> Self {
        self.agent = agent.map(Into::into);
        self
    }

    /// What the mark shows and says.
    pub fn facts(&self) -> Facts {
        Facts::named(
            &self.provider,
            &self.model,
            self.name.as_deref(),
            self.variant.as_deref(),
            self.agent.as_deref(),
        )
    }
}

impl RenderOnce for ModelMark {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let facts = self.facts();
        let ink = facts.ink(&cx.theme().colors);
        let id = ElementId::Name(self.id.clone());
        let state = tracker(&id, window, cx);
        let hovered = state.read(cx).hovered;

        let badge = div()
            .flex_none()
            .ml(geometry::BADGE_INSET)
            .size(geometry::BADGE)
            .rounded(geometry::BADGE_RADIUS)
            .bg(Hsla {
                a: ink.a * geometry::PLATE,
                ..ink
            })
            .flex()
            .items_center()
            .justify_center()
            .text_size(geometry::BADGE_LETTER)
            .line_height(geometry::BADGE)
            .font_weight(FontWeight::SEMIBOLD)
            .text_color(ink)
            .child(SharedString::from(facts.badge.to_string()));
        let stack = div()
            .flex_none()
            .relative()
            .top(-geometry::STACK_RAISE)
            .w(geometry::STACK_WIDTH)
            .h(geometry::STACK_HEIGHT)
            .flex()
            .flex_col()
            .items_center()
            .map(|stack| match facts.steps {
                Some(_) => stack.justify_between(),
                None => stack.justify_center(),
            })
            .child(
                div()
                    .text_size(geometry::INITIAL)
                    .line_height(geometry::INITIAL)
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(ink)
                    .child(SharedString::from(facts.initial.to_string())),
            )
            .children(
                facts
                    .steps
                    .map(|steps| EffortPie::new(steps.levels, steps.filled, ink)),
            );

        let mut node = Node::new(self.id, Role::Text, facts.label.clone())
            .value(format!("{}/{}", self.provider, self.model))
            .hovered(hovered);
        node.description = self.variant;
        let update = state.clone();
        div()
            .id(id)
            .flex_none()
            .h(geometry::HEIGHT)
            .flex()
            .items_center()
            .gap(geometry::GAP)
            .on_hover(move |hovered, _, cx| {
                update.update(cx, |state, cx| {
                    if state.hovered != *hovered {
                        state.hovered = *hovered;
                        cx.notify();
                    }
                })
            })
            .tooltip(crate::tooltip::tooltip(facts.label))
            .child(badge)
            .child(stack)
            .automation(node)
    }
}

#[cfg(test)]
mod tests;
