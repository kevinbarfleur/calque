//! The status bar along the window's bottom edge (`docs/screens.md`,
//! "Status bar"): facts only, each once the service has said it.
//!
//! Left to right:
//!
//! - the service: its address and whether it answers, with a dot in the
//!   success hue while it answers, the waiting hue while it is looked for
//!   and the danger hue while it does not answer;
//! - the game's Godot version (`/api/engine`);
//! - the open study's render state against its scene's revision: "Render 3
//!   changes behind" in the waiting hue, or "Render up to date";
//! - the jobs waiting or rendering in the service's queue;
//! - at the far end, the game repository's commit, and "modified" while its
//!   tracked files differ from it (`/api/project`).
//!
//! The agents at work, Live updates and Follow agent are in the design; the
//! core serves none of them yet, so the bar does not show them.

use super::Shell;
use super::board::render_fact;
use super::content::counted;
use crate::library::{Content, Status};
use crate::metrics::STATUS_BAR;
use crate::navigation;
use gpui_kit::*;
use ui::automation::{Node, Role};
use ui::tokens::{dot as dot_size, space, text};
use ui::{ActiveTheme as _, Automation as _, Status as Hue};

/// The automation id of the status bar.
pub const STATUS: &str = "status";

/// A status dot of any hue, at the size of a dot beside a word.
pub(super) fn dot(color: Hsla) -> impl IntoElement {
    div()
        .flex_none()
        .size(dot_size::SMALL)
        .rounded_full()
        .bg(color)
}

/// The game repository's commit, at the bar's end: "Game repository
/// 8a1a2d7, modified" while tracked files differ from it.
pub(super) fn repository(content: &Content) -> Option<String> {
    let project = content.project.ready()?;
    let commit = project.commit.as_deref()?;
    Some(match project.modified {
        Some(true) => format!("Game repository {commit}, modified"),
        _ => format!("Game repository {commit}"),
    })
}

impl Shell {
    /// The status bar.
    pub(super) fn status_bar(&self, cx: &mut Context<Self>) -> AnyElement {
        let colors = cx.theme().colors;
        let content = crate::library::content(cx);
        let facts = self.status_facts(&content, cx);
        div()
            .h(STATUS_BAR)
            .w_full()
            .flex_none()
            .flex()
            .items_center()
            .gap(space::XL)
            .px(space::LG)
            .border_t_1()
            .border_color(colors.hairline())
            .bg(colors.sidebar_tint)
            .text_size(text::SMALL.0)
            .line_height(text::SMALL.1)
            .text_color(colors.text_secondary)
            .children(facts.into_iter().map(|(id, hue, said)| {
                div()
                    .flex_none()
                    .flex()
                    .items_center()
                    .gap(space::SM)
                    .children(hue.map(dot))
                    .child(said.clone())
                    .automation(Node::new(format!("{STATUS}.{id}"), Role::Status, said))
            }))
            .child(div().flex_1())
            // On a narrow window the commit gives way first, cut short.
            .children(repository(&content).map(|said| {
                div()
                    .min_w_0()
                    .truncate()
                    .child(said.clone())
                    .automation(Node::new(
                        format!("{STATUS}.repository"),
                        Role::Status,
                        said,
                    ))
            }))
            .automation(Node::new(STATUS, Role::Region, "Status bar"))
            .into_any_element()
    }

    /// The bar's facts: an id, the hue of its dot if any, and what it says.
    fn status_facts(
        &self,
        content: &Content,
        cx: &App,
    ) -> Vec<(&'static str, Option<Hsla>, String)> {
        let colors = cx.theme().colors;
        let address = content.address.as_deref().unwrap_or("its address");
        let mut facts = vec![match &content.status {
            Status::Live => (
                "service",
                Some(colors.hue(Hue::Success).solid),
                format!("Service {address}"),
            ),
            Status::Starting => (
                "service",
                Some(colors.hue(Hue::Waiting).solid),
                "Looking for the service".to_string(),
            ),
            Status::Unreachable { .. } => (
                "service",
                Some(colors.hue(Hue::Danger).solid),
                "The service does not answer".to_string(),
            ),
        }];
        if let Some(version) = content
            .engine
            .ready()
            .and_then(|engine| engine.version.clone())
        {
            facts.push(("godot", None, format!("Godot {version}")));
        }
        if let Some(state) = navigation::current(cx)
            .study()
            .and_then(|name| content.vignette(name))
            .and_then(|vignette| vignette.render_state.as_ref())
        {
            facts.push(match (render_fact(state), state.behind) {
                (None, _) => (
                    "render",
                    Some(colors.hue(Hue::Success).solid),
                    "Render up to date".to_string(),
                ),
                (Some(_), Some(behind)) => (
                    "render",
                    Some(colors.hue(Hue::Waiting).solid),
                    format!(
                        "Render {} behind",
                        counted(behind as usize, "change", "changes")
                    ),
                ),
                (Some(_), None) => (
                    "render",
                    Some(colors.hue(Hue::Waiting).solid),
                    "Render of an unknown revision".to_string(),
                ),
            });
        }
        if content.jobs.ready().is_some() {
            let active = content.active_jobs();
            facts.push(match active {
                0 => ("jobs", None, "No job running".to_string()),
                count => (
                    "jobs",
                    Some(colors.hue(Hue::Progress).solid),
                    format!("{} waiting or running", counted(count, "job", "jobs")),
                ),
            });
        }
        facts
    }

    /// The bar as `state.get` reports it, under `status`.
    pub(super) fn status_state(&self, cx: &App) -> serde_json::Value {
        let content = crate::library::content(cx);
        let mut facts: serde_json::Map<String, serde_json::Value> = self
            .status_facts(&content, cx)
            .into_iter()
            .map(|(id, _, said)| (id.to_string(), said.into()))
            .collect();
        if let Some(said) = repository(&content) {
            facts.insert("repository".into(), said.into());
        }
        serde_json::Value::Object(facts)
    }
}
