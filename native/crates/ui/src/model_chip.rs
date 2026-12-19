//! The model chip: which model a chat runs and at what effort, beside send,
//! and the trigger of its picker (CHP-19, CHP-20, CHP-25, CHP-26; F-080).
//!
//! # Anatomy
//!
//! The row's shared chip shape ([`tokens::chip`], F-082): a capsule as tall
//! as a pill, 4 px at its sides, its parts a pill's gap apart, its badge
//! filling the chip's mark box ([`tokens::model_chip`]), left to right:
//!
//! - the provider's badge, 18 px: the brand's initial in its colour on a
//!   tint of it, as the model mark draws it ([`crate::model_mark`]), standing
//!   in for the vendor's logo (inventory README, default 49);
//! - the model's name, 14 px at weight 500 in the text colour, on one line
//!   that ends in an ellipsis when the row narrows;
//! - the effort in title case ("Low", "Medium", "High", "XHigh", "Max",
//!   "Ultra"; "Default" when the model offers efforts and none is chosen),
//!   14 px at weight 400 in the secondary colour with tabular digits, then
//!   its pie ([`crate::glyphs::EffortPie`]): one slice per effort the model
//!   offers, filled up to the chosen one (CHP-25);
//! - a 12 px chevron in the secondary colour, when there is a choice to make.
//!
//! # Fits
//!
//! The composer's row gives the chip the room it has ([`ModelFit`]): the
//! effort goes first, then the name, so the narrowest chip is its badge and
//! chevron. The words stay its accessible name and its tooltip.
//!
//! # States
//!
//! - Rest: no plate. Hover and pressed: a pill's ghost washes, on the
//!   system's timing. Expanded while its menu is open: the selected wash.
//! - Focus: a ring around the capsule, for keyboard focus only.
//! - Applying a change (CHP-19): the whole chip at 0.55; it takes no input
//!   until the server answers, and reports busy.
//! - Inert (no choice to make, or the models still being read): no chevron,
//!   no input, the reason in its tooltip and its description.
//!
//! # Automation
//!
//! Role button, named "Model `<name>`, `<effort>` effort" or "Model
//! `<name>`" (CHP-19); its value the model as `<provider>/<model>`; its
//! description the reason it is inert, or "Applying" while a change is
//! applied; hovered, pressed, focused, focus-visible, expanded, disabled
//! (inert or applying) and busy (applying); the command it runs.

use crate::automation::{Automation as _, Node, Role};
use crate::composer_card::ModelFit;
use crate::focus;
use crate::glyphs::EffortPie;
use crate::icon::{Glyph, IconName};
use crate::interaction::{Fill, Interaction, TrackInteraction as _, tracker};
use crate::model_mark::{Facts, effort};
use crate::theme::ActiveTheme as _;
use crate::tokens::{chip, model_chip as geometry, model_mark, pill};
use gpui_kit::base::Button as Control;
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{
    App, ClickEvent, ElementId, FontFeatures, FontWeight, Hsla, IntoElement, ParentElement as _,
    RenderOnce, SharedString, StatefulInteractiveElement as _, Styled as _, Window, div,
};
use std::rc::Rc;
use std::sync::Arc;

/// What the chip says while a change is being applied.
pub const APPLYING: &str = "Applying";

/// The word of a model that offers efforts when none is chosen (PAN-66).
pub const DEFAULT_EFFORT: &str = "Default";

/// The efforts a model offers, lowest first: the known levels in their
/// order ([`effort::LEVELS`]), then any other preset in the server's order.
pub fn ladder<'a>(variants: impl IntoIterator<Item = &'a str>) -> Vec<String> {
    let mut known: Vec<(usize, String)> = Vec::new();
    let mut other: Vec<String> = Vec::new();
    for variant in variants {
        let lower = variant.trim().to_ascii_lowercase();
        let lower = if lower == "med" {
            "medium".into()
        } else {
            lower
        };
        match effort::LEVELS.iter().position(|level| *level == lower) {
            Some(at) => known.push((at, variant.to_string())),
            None => other.push(variant.to_string()),
        }
    }
    known.sort_by_key(|(at, _)| *at);
    known.into_iter().map(|(_, id)| id).chain(other).collect()
}

/// The effort in words: its title-case word, or [`DEFAULT_EFFORT`] for a
/// model that offers efforts when none is chosen; `None` when there is no
/// effort to speak of.
pub fn effort_word(variant: Option<&str>, ladder: &[String]) -> Option<String> {
    effort::word(variant).or_else(|| (!ladder.is_empty()).then(|| DEFAULT_EFFORT.to_string()))
}

/// The pie of `variant`: its place on the model's own `ladder` when it has
/// one, else on its brand's (CHP-25). `None` for no effort, or the default.
pub fn pie(facts: &Facts, variant: Option<&str>, ladder: &[String]) -> Option<(usize, usize)> {
    let variant = variant?;
    if ladder.is_empty() {
        return facts.steps.map(|steps| (steps.filled, steps.levels));
    }
    let at = ladder
        .iter()
        .position(|known| known.eq_ignore_ascii_case(variant))?;
    Some((at + 1, ladder.len()))
}

/// The chip's words (CHP-26): "Fable 5, High", or the name alone.
pub fn words(name: &str, effort: Option<&str>) -> String {
    match effort {
        Some(effort) => format!("{name}, {effort}"),
        None => name.to_string(),
    }
}

/// The chip's accessible name (CHP-19): "Model Fable 5, High effort".
pub fn label(name: &str, effort: Option<&str>) -> String {
    match effort {
        Some(effort) => format!("Model {name}, {effort} effort"),
        None => format!("Model {name}"),
    }
}

type ClickHandler = Rc<dyn Fn(&ClickEvent, &mut Window, &mut App)>;

/// The model chip. See the module documentation.
#[derive(IntoElement)]
pub struct ModelChip {
    id: SharedString,
    provider: SharedString,
    model: SharedString,
    name: SharedString,
    variant: Option<SharedString>,
    ladder: Vec<String>,
    fit: ModelFit,
    expanded: bool,
    applying: bool,
    inert: Option<SharedString>,
    command: Option<SharedString>,
    on_click: Option<ClickHandler>,
    preview: Option<Interaction>,
    preview_focus: bool,
}

impl ModelChip {
    /// `id` is the automation id; `provider` and `model` name the model as
    /// the server does, `name` as a person reads it.
    pub fn new(
        id: impl Into<SharedString>,
        provider: impl Into<SharedString>,
        model: impl Into<SharedString>,
        name: impl Into<SharedString>,
    ) -> Self {
        Self {
            id: id.into(),
            provider: provider.into(),
            model: model.into(),
            name: name.into(),
            variant: None,
            ladder: Vec::new(),
            fit: ModelFit::Full,
            expanded: false,
            applying: false,
            inert: None,
            command: None,
            on_click: None,
            preview: None,
            preview_focus: false,
        }
    }

    /// The variant the chat runs at, usually an effort level.
    pub fn variant(mut self, variant: Option<impl Into<SharedString>>) -> Self {
        self.variant = variant.map(Into::into);
        self
    }

    /// The efforts the model offers, in the server's order ([`ladder`]
    /// orders them).
    pub fn efforts<'a>(mut self, efforts: impl IntoIterator<Item = &'a str>) -> Self {
        self.ladder = ladder(efforts);
        self
    }

    /// How much of the chip the row has room for.
    pub fn fit(mut self, fit: ModelFit) -> Self {
        self.fit = fit;
        self
    }

    /// Reports that the picker is open: the chip stays lit.
    pub fn expanded(mut self, expanded: bool) -> Self {
        self.expanded = expanded;
        self
    }

    /// A change is being applied: dimmed, and no input.
    pub fn applying(mut self, applying: bool) -> Self {
        self.applying = applying;
        self
    }

    /// The chip opens nothing, for this reason.
    pub fn inert(mut self, reason: Option<impl Into<SharedString>>) -> Self {
        self.inert = reason.map(Into::into);
        self
    }

    /// The id of the command the chip runs, from the application's table.
    pub fn command(mut self, command: impl Into<SharedString>) -> Self {
        self.command = Some(command.into());
        self
    }

    pub fn on_click(
        mut self,
        handler: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_click = Some(Rc::new(handler));
        self
    }

    /// Draws the chip in a fixed pointer state, for the component gallery.
    pub fn preview(mut self, interaction: Interaction) -> Self {
        self.preview = Some(interaction);
        self
    }

    /// Draws the focus ring regardless of focus, for the component gallery.
    pub fn preview_focus(mut self) -> Self {
        self.preview_focus = true;
        self
    }

    /// The effort's word, as the chip shows it.
    pub fn effort_word(&self) -> Option<String> {
        effort_word(self.variant.as_deref(), &self.ladder)
    }
}

/// The provider's badge: its initial in the brand's ink on a tint of it.
fn badge(facts: &Facts, ink: Hsla) -> impl IntoElement {
    div()
        .flex_none()
        .size(geometry::BADGE)
        .rounded(geometry::BADGE_RADIUS)
        .bg(Hsla {
            a: ink.a * model_mark::PLATE,
            ..ink
        })
        .flex()
        .items_center()
        .justify_center()
        .text_size(geometry::BADGE_LETTER)
        .line_height(geometry::BADGE)
        .font_weight(FontWeight::SEMIBOLD)
        .text_color(ink)
        .child(SharedString::from(facts.badge.to_string()))
}

impl RenderOnce for ModelChip {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let colors = cx.theme().colors;
        let id = ElementId::Name(self.id.clone());
        let state = tracker(&id, window, cx);
        let interaction = self.preview.unwrap_or(*state.read(cx));
        let choice = self.inert.is_none();
        let enabled = choice && !self.applying && self.on_click.is_some();

        let facts = Facts::new(&self.provider, &self.model, self.variant.as_deref(), None);
        let ink = facts.ink(&colors);
        let effort = self.effort_word();
        let pie = pie(&facts, self.variant.as_deref(), &self.ladder);
        let words = words(&self.name, effort.as_deref());

        let fill = if self.expanded {
            Fill::fixed(colors.state.selected)
        } else {
            Fill::ghost(cx)
        };
        let alpha = fill.sample(&id, interaction, enabled, window, cx);
        let focus_handle = focus::handle(&id, window, cx);
        let ring_visible = self.preview_focus || focus::is_visible(&focus_handle, window);
        let ring = focus::ring(&id, ring_visible, chip::RADIUS, window, cx);

        let mut node = Node::new(
            self.id.clone(),
            Role::Button,
            label(&self.name, effort.as_deref()),
        )
        .value(format!("{}/{}", self.provider, self.model))
        .hovered(enabled && interaction.hovered)
        .pressed(enabled && interaction.is_pressed())
        .focused(self.preview_focus || focus_handle.is_focused(window))
        .focus_visible(ring_visible)
        .focusable(&focus_handle)
        .expanded(self.expanded)
        .disabled(!enabled)
        .busy(self.applying);
        node.description = if self.applying {
            Some(APPLYING.into())
        } else {
            self.inert.clone()
        };
        node.command = self.command;

        let name = (self.fit != ModelFit::Mark).then(|| {
            div()
                .min_w_0()
                .text_size(pill::LABEL)
                .line_height(pill::HEIGHT)
                .font_weight(FontWeight::MEDIUM)
                .text_color(colors.text)
                .truncate()
                .child(self.name.clone())
        });
        let effort =
            effort.filter(|_| self.fit == ModelFit::Full).map(|word| {
                div()
                    .flex_none()
                    .flex()
                    .items_center()
                    .gap(geometry::PIE_GAP)
                    .text_size(pill::LABEL)
                    .line_height(pill::HEIGHT)
                    .font_weight(FontWeight::NORMAL)
                    .font_features(FontFeatures(Arc::new(vec![("tnum".into(), 1)])))
                    .text_color(colors.text_secondary)
                    .child(word)
                    .children(pie.map(|(filled, levels)| {
                        EffortPie::new(levels, filled, colors.text_secondary)
                    }))
            });
        let chevron = choice.then(|| {
            Glyph::MENU
                .icon(IconName::ChevronDown, colors.text_secondary)
                .into_any_element()
        });
        let tooltip = match &self.inert {
            Some(reason) => format!("{words}. {reason}"),
            None => words,
        };

        Control::new(id)
            .relative()
            .flex_none()
            // The row's shared chip shape (`crate::chip`, F-082).
            .h(chip::HEIGHT)
            .min_w_0()
            .px(geometry::PADDING_X)
            .gap(chip::GAP)
            .rounded(chip::RADIUS)
            .bg(colors.wash(alpha))
            .disabled(!enabled)
            .track_focus(&focus_handle)
            .tooltip(crate::tooltip::tooltip(tooltip))
            .when(self.applying, |control| control.opacity(geometry::APPLYING))
            .when(enabled, |control| {
                control.cursor_pointer().track_interaction(&state)
            })
            .when_some(self.on_click.filter(|_| enabled), |control, handler| {
                control.on_click(move |event, window, cx| handler(event, window, cx))
            })
            .child(badge(&facts, ink))
            .children(name)
            .children(effort)
            .children(chevron)
            .child(ring)
            .automation(node)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model_mark::Facts;

    #[test]
    fn efforts_climb_in_their_order_and_presets_follow() {
        assert_eq!(
            ladder(["high", "low", "max", "medium"]),
            ["low", "medium", "high", "max"]
        );
        assert_eq!(
            ladder(["fast", "HIGH", "minimal", "custom"]),
            ["minimal", "HIGH", "fast", "custom"]
        );
        assert!(ladder([]).is_empty());
    }

    #[test]
    fn the_effort_reads_in_title_case_or_default() {
        let efforts = ladder(["low", "high"]);
        assert_eq!(effort_word(Some("high"), &efforts).as_deref(), Some("High"));
        assert_eq!(effort_word(Some("xhigh"), &[]).as_deref(), Some("XHigh"));
        // A model that offers efforts, none chosen.
        assert_eq!(effort_word(None, &efforts).as_deref(), Some("Default"));
        assert_eq!(
            effort_word(Some("none"), &efforts).as_deref(),
            Some("Default")
        );
        // No efforts at all: nothing to say.
        assert_eq!(effort_word(None, &[]), None);
    }

    #[test]
    fn the_pie_climbs_the_model_s_own_efforts() {
        let facts = Facts::new("anthropic", "claude-opus", Some("high"), None);
        let efforts = ladder(["low", "medium", "high"]);
        assert_eq!(pie(&facts, Some("high"), &efforts), Some((3, 3)));
        assert_eq!(pie(&facts, Some("low"), &efforts), Some((1, 3)));
        assert_eq!(pie(&facts, None, &efforts), None);
        // Unknown to the model: no pie.
        assert_eq!(pie(&facts, Some("max"), &efforts), None);
        // A model whose efforts are not listed: its brand's ladder.
        assert_eq!(pie(&facts, Some("high"), &[]), Some((3, 5)));
    }

    #[test]
    fn the_words_name_the_model_then_the_effort() {
        assert_eq!(words("Fable 5", Some("High")), "Fable 5, High");
        assert_eq!(label("Fable 5", Some("High")), "Model Fable 5, High effort");
        assert_eq!(label("Fable 5", None), "Model Fable 5");
    }
}
