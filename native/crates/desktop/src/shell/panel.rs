//! The right panel (`docs/screens.md`, "Right panel"): the Outliner
//! (`outliner`) over the Inspector, in two equal halves.
//!
//! # Inspector
//!
//! Three tabs on the design system's segmented control
//! (`inspector.tab`):
//!
//! - **Details**: the selected entity, its parameters and its last change
//!   (`details`).
//! - **Style**: the open scene's style, its chain of bases with each one's
//!   reason (`/api/styles`), and the named changes that set it.
//! - **Place**: the facts the service serves about the open item: a study's
//!   title, personality, source, runs, lights and views; a zone's or a
//!   place's family, letter, style, stations, intention and scene file.

use super::Shell;
use super::content::counted;
use crate::commands::{Command, Invocation};
use crate::library::Content;
use crate::metrics::{FIELD_LABEL, RIGHT_PANEL};
use crate::navigation::{self, InspectorTab, Item, slug};
use gpui_kit::component::input::InputState;
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use serde_json::{Value, json};
use service::model::{Change, Outliner, Source};
use std::cell::RefCell;
use std::collections::{BTreeSet, HashMap};
use std::sync::Arc;
use ui::automation::{Node, Role};
use ui::tokens::{space, text};
use ui::{ActiveTheme as _, Automation as _, SectionLabel, Segment, Segmented};

/// What a recipe's Outliner and Changes say.
pub const RECIPE: &str =
    "This study is a recipe, not a data scene: it has no Outliner and no named change.";
/// What a zone's or a place's Outliner says.
pub const NOT_SERVED: &str = "No data scene is served for this place yet.";

/// The automation ids of the panel's parts.
pub const PANEL: &str = "panel";
pub const OUTLINER: &str = "panel.outliner";
pub const INSPECTOR: &str = "panel.inspector";

/// What the window keeps of the right panel.
#[derive(Default)]
pub(super) struct Panel {
    /// The inspector's tab.
    pub tab: InspectorTab,
    /// The entity selected in each study's scene.
    selected: HashMap<String, String>,
    /// The changes disclosed in each study's Changes tab.
    disclosed: HashMap<String, BTreeSet<String>>,
    /// The Outliner's search (`outliner`).
    pub search: String,
    /// The Outliner's long groups that show every entity, by key.
    pub more: BTreeSet<String>,
    /// The search field's text, made with the first frame that draws it.
    pub field: RefCell<Option<Entity<InputState>>>,
    /// Runs `outliner.filter` on each edit of the field.
    pub edits: RefCell<Option<Subscription>>,
    /// The Outliner's scroll.
    pub scroll: ScrollHandle,
    /// The entity whose row the next frame scrolls into view: one selected
    /// from elsewhere (`outliner.select`) may be out of sight.
    pub reveal: RefCell<Option<String>>,
    /// The Changes tab's scroll (`dock`).
    pub changes_scroll: ScrollHandle,
    /// The change whose operations the next frame scrolls into view, once
    /// unfolded: it may be the last row of the tab.
    pub reveal_change: RefCell<Option<String>>,
    /// The Details tab's number fields, by `<study>/<entity>/<key>/<index>`,
    /// each with the text the core last served for it: a new value served
    /// replaces what the field holds.
    pub params: RefCell<HashMap<String, (Entity<InputState>, String)>>,
    /// Why a number field's last Enter wrote nothing, by the same slot.
    pub param_errors: RefCell<HashMap<String, String>>,
}

impl Panel {
    /// The changes disclosed in a study.
    pub fn disclosed_in(&self, study: &str) -> BTreeSet<String> {
        self.disclosed.get(study).cloned().unwrap_or_default()
    }

    /// The entity selected in a study.
    pub fn selected_in(&self, study: &str) -> Option<&str> {
        self.selected.get(study).map(String::as_str)
    }
}

/// The last named change whose operations touch the entity `id`: the one
/// `entity.revert` undoes.
pub(super) fn entity_last_change<'a>(history: &'a [Change], id: &str) -> Option<&'a Change> {
    history.iter().rev().find(|change| {
        change
            .ops
            .iter()
            .any(|op| op.get("id").and_then(serde_json::Value::as_str) == Some(id))
    })
}

/// The styles from `name` down to its root, each followed by its base.
pub(super) fn style_chain(name: &str, content: &Content) -> Vec<service::model::Style> {
    let mut chain = Vec::new();
    let mut next = Some(name.to_string());
    while let Some(name) = next.take() {
        let Some(style) = content.style(&name) else {
            break;
        };
        if chain
            .iter()
            .any(|known: &service::model::Style| known.name == style.name)
        {
            break;
        }
        next = style.base.clone();
        chain.push(style.clone());
    }
    chain
}

impl Shell {
    /// Selects an entity of the open study's scene.
    pub(super) fn select_entity(&mut self, entity: &str, cx: &App) {
        if let Some(study) = navigation::current(cx).study() {
            self.panel
                .selected
                .insert(study.to_string(), entity.to_string());
            self.panel.reveal.replace(Some(entity.to_string()));
        }
    }

    /// Clears the selection in the open study (`outliner.clear`).
    pub(super) fn clear_selection(&mut self, cx: &App) {
        if let Some(study) = navigation::current(cx).study() {
            self.panel.selected.remove(study);
        }
    }

    /// Unfolds a change of the open study, or folds it.
    pub(super) fn disclose_change(&mut self, change: &str, cx: &App) {
        if let Some(study) = navigation::current(cx).study() {
            let disclosed = self.panel.disclosed.entry(study.to_string()).or_default();
            if !disclosed.remove(change) {
                disclosed.insert(change.to_string());
                self.panel.reveal_change.replace(Some(change.to_string()));
            }
        }
    }

    /// Shows a change of `scene` (`change.diff`): opens its study if
    /// another item is open, then the Changes tab with the change unfolded
    /// and scrolled into view, its entities marked in the Outliner.
    pub(super) fn show_change(
        &mut self,
        scene: &str,
        change: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let study = Item::Study(scene.to_string());
        if navigation::current(cx) != study {
            self.open_item(&study, window, cx);
        }
        self.panel
            .disclosed
            .entry(scene.to_string())
            .or_default()
            .insert(change.to_string());
        self.panel.reveal_change.replace(Some(change.to_string()));
        self.show_dock_tab(crate::navigation::DockTab::Changes, cx);
    }

    /// Reverts a change (`change.revert`, `entity.revert`) through the
    /// library, which says how it ended in a toast.
    pub(super) fn revert(&mut self, scene: String, change: String, cx: &mut Context<Self>) {
        if let Some(library) = crate::library::global(cx) {
            library.update(cx, |library, cx| library.revert(scene, change, cx));
        }
    }

    /// The scene's Undo or Redo (`scene.undo`, `scene.redo`) through the
    /// library, which says how it ended in a toast.
    pub(super) fn step(
        &mut self,
        scene: String,
        kind: service::model::StepKind,
        cx: &mut Context<Self>,
    ) {
        if let Some(library) = crate::library::global(cx) {
            library.update(cx, |library, cx| library.step(scene, kind, cx));
        }
    }

    /// The entities the disclosed changes of the open study touched.
    pub(super) fn marked(&self, item: &Item, history: Option<&[Change]>) -> BTreeSet<String> {
        let (Some(study), Some(history)) = (item.study(), history) else {
            return BTreeSet::new();
        };
        let disclosed = self.panel.disclosed_in(study);
        history
            .iter()
            .filter(|change| disclosed.contains(&change.id))
            .flat_map(|change| super::dock::touched(change).map(str::to_string))
            .collect()
    }

    /// The right panel.
    pub(super) fn right_panel(
        &self,
        item: &Item,
        content: &Content,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let colors = cx.theme().colors;
        div()
            .flex_none()
            .w(RIGHT_PANEL)
            .h_full()
            .flex()
            .flex_col()
            .border_l_1()
            .border_color(colors.hairline())
            .bg(colors.sidebar_tint)
            .child(self.outliner(item, content, window, cx))
            .child(self.inspector(item, content, window, cx))
            .automation(Node::new(PANEL, Role::Region, "Outliner and Inspector"))
            .into_any_element()
    }

    /// A half of the panel, under its title.
    pub(super) fn half(
        &self,
        id: &'static str,
        title: SharedString,
        top: Option<AnyElement>,
        body: AnyElement,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let colors = cx.theme().colors;
        div()
            .flex_1()
            .min_h_0()
            .flex()
            .flex_col()
            .when(id == INSPECTOR, |half| {
                half.border_t_1().border_color(colors.hairline())
            })
            .child(
                div()
                    .flex_none()
                    .pt(space::MD)
                    .px(space::SM)
                    .child(SectionLabel::new(format!("{id}.title"), title)),
            )
            .children(top)
            .child(body)
            .automation(Node::new(id, Role::Region, id))
            .into_any_element()
    }

    /// The Inspector.
    fn inspector(
        &self,
        item: &Item,
        content: &Content,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let view = cx.entity();
        let tabs = InspectorTab::ALL
            .map(|tab| Segment::new(tab.key(), tab.label()).command(Command::InspectorTab.id()));
        let switch = div()
            .flex_none()
            .px(space::LG)
            .pb(space::MD)
            .child(
                Segmented::new("panel.inspector.tabs", "Inspector", tabs)
                    .stretch(true)
                    .selected(self.panel.tab.index())
                    .on_change(move |choice, window, cx| {
                        let show = Invocation::new(Command::InspectorTab)
                            .text("tab", InspectorTab::ALL[choice].key());
                        view.update(cx, |this, cx| {
                            let _ = this.run(show, window, cx);
                        });
                    }),
            )
            .into_any_element();
        let fields: Vec<AnyElement> = match self.panel.tab {
            InspectorTab::Details => self.details(item, content, window, cx),
            InspectorTab::Style => self.style_fields(item, content, cx),
            InspectorTab::Place => self.place_fields(item, content, cx),
        };
        let body = div()
            .id("panel.inspector.body")
            .flex_1()
            .min_h_0()
            .flex()
            .flex_col()
            .gap(space::XS)
            .px(space::LG)
            .pb(space::LG)
            .overflow_y_scroll()
            .children(fields)
            .automation(Node::new(
                "panel.inspector.body",
                Role::Region,
                self.panel.tab.label(),
            ))
            .into_any_element();
        self.half(INSPECTOR, "Inspector".into(), Some(switch), body, cx)
    }

    /// A field of the inspector: its label in a column, its value after.
    fn field(
        &self,
        scope: &str,
        key: &str,
        label: impl Into<SharedString>,
        value: impl Into<SharedString>,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let colors = cx.theme().colors;
        let label: SharedString = label.into();
        let value: SharedString = value.into();
        div()
            .flex()
            .items_start()
            .gap(space::MD)
            .text_size(text::SMALL.0)
            .line_height(text::SMALL.1)
            .child(
                div()
                    .flex_none()
                    .w(FIELD_LABEL)
                    .truncate()
                    .text_color(colors.text_secondary)
                    .child(label.clone()),
            )
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .text_color(colors.text)
                    .child(value.clone()),
            )
            .automation(Node::new(format!("{scope}.{}", slug(key)), Role::Text, label).value(value))
            .into_any_element()
    }

    /// A line of the inspector that is not a field.
    pub(super) fn panel_line(
        &self,
        id: String,
        said: impl Into<SharedString>,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let colors = cx.theme().colors;
        let said: SharedString = said.into();
        div()
            .pt(space::SM)
            .text_size(text::SMALL.0)
            .line_height(text::SMALL.1)
            .text_color(colors.text_secondary)
            .child(said.clone())
            .automation(Node::new(id, Role::Text, said))
            .into_any_element()
    }

    /// What a half says in place of its content.
    pub(super) fn panel_note(
        &self,
        id: &'static str,
        note: &'static str,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let colors = cx.theme().colors;
        div()
            .flex_1()
            .min_h_0()
            .px(space::LG)
            .py(space::MD)
            .text_size(text::SMALL.0)
            .line_height(text::SMALL.1)
            .text_color(colors.text_secondary)
            .child(note)
            .automation(Node::new(id, Role::Status, note))
            .into_any_element()
    }

    /// Style: the open scene's style and its chain.
    fn style_fields(
        &self,
        item: &Item,
        content: &Content,
        cx: &mut Context<Self>,
    ) -> Vec<AnyElement> {
        const SCOPE: &str = "panel.style";
        let Some(style) = super::toolbar::style_of(item, content) else {
            return vec![self.panel_line(
                format!("{SCOPE}.empty"),
                "No style is named for this item.",
                cx,
            )];
        };
        let mut fields = vec![self.field(SCOPE, "name", "Style", style.clone(), cx)];
        for (index, link) in style_chain(&style, content).iter().enumerate() {
            let mut said = link.title.clone().unwrap_or_else(|| link.name.clone());
            if let Some(reason) = &link.reason {
                said.push_str(&format!(": {reason}"));
            }
            let label = if index == 0 {
                link.name.clone()
            } else {
                format!("over {}", link.name)
            };
            fields.push(self.field(&format!("{SCOPE}.chain"), &link.name, label, said, cx));
        }
        if let Some(history) = super::tree::history(item, content) {
            for change in history.iter() {
                for op in &change.ops {
                    if op.get("op").and_then(Value::as_str) == Some("scene")
                        && op.get("key").and_then(Value::as_str) == Some("style")
                    {
                        fields.push(self.field(
                            &format!("{SCOPE}.change"),
                            &change.id,
                            format!("{}, {}", change.id, change.actor),
                            super::dock::op_line(op),
                            cx,
                        ));
                    }
                }
            }
        }
        fields
    }

    /// Place: what the service serves about the open item.
    fn place_fields(
        &self,
        item: &Item,
        content: &Content,
        cx: &mut Context<Self>,
    ) -> Vec<AnyElement> {
        const SCOPE: &str = "panel.place";
        let mut fields = Vec::new();
        match item {
            Item::Study(name) => {
                let Some(vignette) = content.vignette(name) else {
                    return vec![self.panel_line(
                        format!("{SCOPE}.empty"),
                        "Reading the study.",
                        cx,
                    )];
                };
                fields.push(self.field(SCOPE, "title", "Title", vignette.title.clone(), cx));
                fields.push(self.field(SCOPE, "name", "Name", vignette.name.clone(), cx));
                fields.push(self.field(
                    SCOPE,
                    "personality",
                    "Personality",
                    vignette.personality.clone(),
                    cx,
                ));
                let source = match vignette.source {
                    Source::Scene => "Data scene",
                    Source::Recipe => "Code recipe",
                    Source::Other => "Unknown",
                };
                fields.push(self.field(SCOPE, "source", "Source", source, cx));
                if let Some(scene) = super::tree::scene(item, content) {
                    fields.push(self.field(SCOPE, "rev", "Revision", scene.rev.clone(), cx));
                }
                fields.push(self.field(
                    SCOPE,
                    "runs",
                    "Runs",
                    counted(super::board::runs_of(name, content).len(), "run", "runs"),
                    cx,
                ));
                if let Some(board) = self.board_facts(item, navigation::viewport(cx), content) {
                    if !board.lights.is_empty() {
                        fields.push(self.field(
                            SCOPE,
                            "lights",
                            "Lights",
                            board.lights.join(", "),
                            cx,
                        ));
                    }
                    if !board.views.is_empty() {
                        fields.push(self.field(
                            SCOPE,
                            "views",
                            "Views",
                            board.views.join(", "),
                            cx,
                        ));
                    }
                }
            }
            Item::Zone(key) | Item::Place(key) => {
                let Some(place) = content.game_place(key) else {
                    return vec![self.panel_line(
                        format!("{SCOPE}.empty"),
                        "The service no longer lists this place.",
                        cx,
                    )];
                };
                fields.push(self.field(SCOPE, "title", "Title", place.title.clone(), cx));
                fields.push(self.field(SCOPE, "family", "Family", place.family.clone(), cx));
                fields.push(self.field(SCOPE, "folder", "Folder", place.name.clone(), cx));
                if let Some(zone) = &place.zone {
                    fields.push(self.field(SCOPE, "zone", "Zone", zone.clone(), cx));
                }
                if let Some(style) = &place.style {
                    fields.push(self.field(SCOPE, "style", "Style", style.clone(), cx));
                }
                fields.push(self.field(
                    SCOPE,
                    "stations",
                    "Stations",
                    counted(place.stations as usize, "station", "stations"),
                    cx,
                ));
                if let Some(intention) = &place.intention {
                    fields.push(self.field(SCOPE, "intention", "Intention", intention.clone(), cx));
                }
                fields.push(self.field(SCOPE, "scene", "Scene file", place.scene.clone(), cx));
            }
            Item::Overview | Item::Styles | Item::Deliverables => {}
        }
        fields
    }

    /// The panel as `state.get` reports it.
    pub(super) fn panel_state(&self, cx: &App) -> Value {
        let item = navigation::current(cx);
        let content = crate::library::content(cx);
        let scene: Option<Arc<Outliner>> = super::tree::scene(&item, &content);
        let history = super::tree::history(&item, &content);
        let marked = self.marked(&item, history.as_deref().map(Vec::as_slice));
        let groups: Vec<Value> = scene
            .as_ref()
            .map(|scene| {
                super::outliner::groups(scene)
                    .into_iter()
                    .map(|(category, entities)| {
                        json!({
                            "group": category.key(),
                            "entities": entities.len(),
                            "folded": super::outliner::folded(category, cx),
                            "more": self.panel.more.contains(category.key()),
                        })
                    })
                    .collect()
            })
            .unwrap_or_default();
        json!({
            "shown": self.layout.panel_shows() && item.has_viewport(),
            "tab": self.panel.tab.key(),
            "entities": scene.as_ref().map(|scene| scene.entities.len()),
            "search": self.panel.search,
            "groups": groups,
            "selected": item.study().and_then(|study| self.panel.selected_in(study)),
            "details": self.details_state(cx),
            "disclosed": item.study().map(|study| self.panel.disclosed_in(study)),
            "marked": marked,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::entity_last_change;
    use serde_json::json;
    use service::model::Change;

    /// An entity's last change is the last whose operations touch it, not
    /// one found by revision: a revert brings an older revision back.
    #[test]
    fn an_entity_last_change_is_found_by_its_operations() {
        let change = |id: &str, rev: &str, entity: &str| Change {
            id: id.into(),
            rev: rev.into(),
            parent: None,
            t: None,
            actor: "Main".into(),
            label: String::new(),
            ops: vec![json!({ "op": "set", "id": entity, "key": "h" })],
            reverts: None,
        };
        let history = vec![
            change("c1", "rev_a", "noyer"),
            change("c2", "rev_b", "noyer"),
            change("c3", "rev_c", "moulin"),
            // The revert of c3: the scene is back at c2's revision.
            change("c4", "rev_b", "moulin"),
        ];
        assert_eq!(entity_last_change(&history, "noyer").unwrap().id, "c2");
        assert_eq!(entity_last_change(&history, "moulin").unwrap().id, "c4");
        assert!(entity_last_change(&history, "grange").is_none());
    }
}
