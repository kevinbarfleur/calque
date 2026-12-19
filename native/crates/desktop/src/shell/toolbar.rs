//! The title bar as the editor's toolbar (`docs/screens.md`, "Layout"):
//! the way back to a hidden sidebar, Undo and Redo, Render, Walk and Stop,
//! the open scene's style, the open item's name, and the window's buttons
//! at its end (`title_bar::PaneHeader`).
//!
//! Every tool is on screen and runs its command from the table. Undo and
//! Redo act on the open study's scene; their tooltip names the change each
//! would revert. Render, Stop and the style wait for the rest of slice 9,
//! and Walk for Live (slice 7): their rule refuses them, so they are drawn
//! disabled and their tooltip gives the rule's reason. The project switcher
//! waits for a second project.
//!
//! The title bar's rule holds: the tools are the app's, every space
//! between them drags the window (`title_bar`).
//!
//! On a narrow main column the tools give way before they would reach the
//! window's buttons: under [`TOOLBAR_WORDS`] Render, Walk and Stop are
//! icons with their word in the tooltip, and under [`TOOLBAR_STYLE`] the
//! style leaves the toolbar (the inspector's Style tab names it). The title
//! truncates first.

use super::Shell;
use super::title_bar::{self, Drags as _, InTitleBar as _};
use crate::commands::{Command, Invocation, Runs as _};
use crate::library::Content;
use crate::metrics::{TOOLBAR_STYLE, TOOLBAR_WORDS};
use crate::navigation::Item;
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use serde_json::Value;
use service::model::StepKind;
use ui::automation::{Node, Role};
use ui::metrics::PANE_TITLE_TEXT;
use ui::tokens::{ControlSize, dock, space, stroke, text};
use ui::{ActiveTheme as _, Automation as _, IconButton, IconName, Pill, Select, SelectOption};

/// The automation id of the toolbar.
pub const TOOLBAR: &str = "toolbar";

/// The automation id of the style picker.
const STYLE: &str = "toolbar.style";

/// How a style's write is named while it runs (`Content::writing`).
pub(crate) const STYLE_WRITE: &str = "style:";

/// The game's own style, which a scene without one is drawn in.
pub(super) const GAME_STYLE: &str = "jeu";

/// The styles the core knows, by name, the game's own among them.
pub(super) fn style_names(content: &Content) -> Vec<String> {
    let mut names: Vec<String> = content
        .styles
        .ready()
        .map(|styles| styles.iter().map(|style| style.name.clone()).collect())
        .unwrap_or_default();
    if !names.iter().any(|name| name == GAME_STYLE) {
        names.push(GAME_STYLE.to_string());
    }
    names
}

/// The style an item is drawn in: a study's scene style, from its last
/// named change of the style, or the style a zone or a place names.
pub(super) fn style_of(item: &Item, content: &Content) -> Option<String> {
    match item {
        Item::Study(_) => {
            let history = super::tree::history(item, content)?;
            history.iter().rev().find_map(|change| {
                change.ops.iter().rev().find_map(|op| {
                    (op.get("op").and_then(Value::as_str) == Some("scene")
                        && op.get("key").and_then(Value::as_str) == Some("style"))
                    .then(|| op.get("after").and_then(Value::as_str).map(str::to_string))
                    .flatten()
                })
            })
        }
        Item::Zone(key) | Item::Place(key) => content.game_place(key)?.style.clone(),
        Item::Overview | Item::Styles | Item::Deliverables => None,
    }
}

/// What the open study's Undo or Redo would revert, for its tooltip:
/// "c11 « le style « doux » », by Main".
fn step_note(item: &Item, content: &Content, kind: StepKind) -> Option<String> {
    let study = item.study()?;
    let scene = content.places.get(study)?.scene.ready()?.as_ref()?;
    let step = kind.of(scene)?;
    Some(format!("{} « {} », by {}", step.id, step.label, step.actor))
}

impl Shell {
    /// The toolbar's content, between the header's drag spaces.
    pub(super) fn toolbar(
        &self,
        item: &Item,
        content: &Content,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let colors = cx.theme().colors;
        let title: SharedString = super::tree::title(item, content).into();
        let room = self.detail_width();
        let words = room >= TOOLBAR_WORDS;
        // A study whose scene is read and never given a style is drawn in
        // the game's own.
        let style = style_of(item, content)
            .or_else(|| {
                let study = item.study()?;
                let scene = content.places.get(study)?.scene.ready()?.as_ref()?;
                Some(scene).map(|_| GAME_STYLE.to_string())
            })
            .filter(|_| room >= TOOLBAR_STYLE);
        let rule = || {
            div()
                .flex_none()
                .w(stroke::DIVIDER)
                .h(dock::DIVIDER)
                .bg(colors.hairline())
        };
        div()
            .flex_1()
            .min_w_0()
            .h_full()
            .flex()
            .items_center()
            // While the sidebar is away, the way back (`sidebar`).
            .children(self.collapsed_bar(cx))
            .child(self.tool_icon(
                "toolbar.undo",
                IconName::Undo2,
                "Undo",
                Command::SceneUndo,
                step_note(item, content, StepKind::Undo),
                cx,
            ))
            .child(title_bar::drag(space::XS))
            .child(self.tool_icon(
                "toolbar.redo",
                IconName::Redo2,
                "Redo",
                Command::SceneRedo,
                step_note(item, content, StepKind::Redo),
                cx,
            ))
            .child(title_bar::drag(space::MD))
            .child(rule().in_title_bar())
            .child(title_bar::drag(space::MD))
            .child(self.tool(
                "toolbar.render",
                IconName::Play,
                "Render",
                Command::RenderStart,
                words,
                cx,
            ))
            .child(title_bar::drag(space::XS))
            .child(self.tool(
                "toolbar.walk",
                IconName::Footprints,
                "Walk",
                Command::WalkStart,
                words,
                cx,
            ))
            .child(title_bar::drag(space::XS))
            .child(self.tool(
                "toolbar.stop",
                IconName::Square,
                "Stop",
                Command::JobStop,
                words,
                cx,
            ))
            .when_some(style, |row, style| {
                row.child(title_bar::drag(space::MD))
                    .child(rule().in_title_bar())
                    .child(title_bar::drag(space::MD))
                    .when(words, |row| {
                        row.child(
                            div()
                                .h_full()
                                .flex()
                                .items_center()
                                .drags()
                                .text_size(text::SMALL.0)
                                .text_color(colors.text_tertiary)
                                .child("Style"),
                        )
                        .child(title_bar::drag(space::SM))
                    })
                    .child(self.style_picker(item, &style, content, cx))
            })
            .child(title_bar::drag(space::XL))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .h_full()
                    .flex()
                    .items_center()
                    .justify_center()
                    .drags()
                    .child(
                        div()
                            .min_w_0()
                            .truncate()
                            .text_size(PANE_TITLE_TEXT.0)
                            .line_height(PANE_TITLE_TEXT.1)
                            .font_weight(FontWeight::MEDIUM)
                            .text_color(colors.text_secondary)
                            .child(title.clone())
                            .automation(Node::new("toolbar.title", Role::Heading, title)),
                    ),
            )
            .child(title_bar::drag(space::XL))
            .automation(Node::new(TOOLBAR, Role::Region, "Toolbar"))
    }

    /// An icon tool: disabled with the rule's reason while it cannot run,
    /// else with `note`, what it would do, under its name.
    fn tool_icon(
        &self,
        id: &'static str,
        icon: IconName,
        label: &'static str,
        command: Command,
        note: Option<String>,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let reason = self.refusal(command, cx);
        let disabled = reason.is_some();
        IconButton::new(id, icon, label)
            .size(ControlSize::Medium)
            .runs(command, cx)
            .disabled(disabled)
            .when_some(reason.map(str::to_string).or(note), |button, note| {
                button.note(note)
            })
            .on_click(cx.listener(move |this, _, window, cx| {
                let _ = this.run(Invocation::new(command), window, cx);
            }))
            .in_title_bar()
    }

    /// A tool with its word, or its icon alone on a narrow column.
    fn tool(
        &self,
        id: &'static str,
        icon: IconName,
        label: &'static str,
        command: Command,
        words: bool,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        if words {
            self.tool_pill(id, icon, label, command, cx)
                .into_any_element()
        } else {
            self.tool_icon(id, icon, label, command, None, cx)
                .into_any_element()
        }
    }

    /// A tool with its word: disabled with the rule's reason while it
    /// cannot run.
    fn tool_pill(
        &self,
        id: &'static str,
        icon: IconName,
        label: &'static str,
        command: Command,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let reason = self.refusal(command, cx);
        Pill::new(id, label)
            .icon(icon)
            .disabled(reason.is_some())
            .when_some(reason, |pill, reason| {
                pill.tooltip(format!("{label}\n{reason}"))
            })
            .runs(command, cx)
            .on_click(cx.listener(move |this, _, window, cx| {
                let _ = this.run(Invocation::new(command), window, cx);
            }))
            .in_title_bar()
    }

    /// The open study's style, as a picker of the styles the core knows
    /// (`style.choose`). A zone or a place shows its style, disabled with
    /// the reason: it takes the style of the study it is dressed from.
    fn style_picker(
        &self,
        item: &Item,
        style: &str,
        content: &Content,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let reason = self.refusal(Command::StyleChoose, cx);
        let label = style.to_string();
        // While it cannot run, the style shows as a pill with the reason in
        // its tooltip: a zone or a place, a scene not read, another write.
        if item.study().is_none() || reason.is_some() {
            return Pill::new(STYLE, label.clone())
                .chevron()
                .disabled(reason.is_some())
                .when_some(reason, |pill, reason| {
                    pill.tooltip(format!("Style {label}\n{reason}"))
                })
                .runs(Command::StyleChoose, cx)
                .in_title_bar()
                .into_any_element();
        }
        let titles: Vec<(String, Option<String>)> = content
            .styles
            .ready()
            .map(|styles| {
                styles
                    .iter()
                    .map(|style| (style.name.clone(), style.title.clone()))
                    .collect()
            })
            .unwrap_or_default();
        let options: Vec<SelectOption> = style_names(content)
            .into_iter()
            .map(|name| {
                let title = titles
                    .iter()
                    .find(|(known, _)| *known == name)
                    .and_then(|(_, title)| title.clone());
                let option = SelectOption::new(name.clone(), name.clone());
                match title.filter(|title| *title != name) {
                    Some(title) => option.subtitle(title),
                    None if name == GAME_STYLE => option.subtitle("The game's own"),
                    None => option,
                }
            })
            .collect();
        let view = cx.entity();
        Select::new(STYLE, "Style", options)
            .selected(label)
            .runs(Command::StyleChoose, cx)
            .on_change(move |picked, window, cx| {
                let pick = Invocation::new(Command::StyleChoose).text("style", picked.to_string());
                view.update(cx, |this, cx| {
                    let _ = this.run(pick, window, cx);
                });
            })
            .in_title_bar()
            .into_any_element()
    }
}
