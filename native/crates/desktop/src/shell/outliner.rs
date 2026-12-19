//! The Outliner, the upper half of the right panel (`docs/screens.md`,
//! "Right panel"): the open scene's entities.
//!
//! # Anatomy
//!
//! - A line of facts: the scene's file, its count of entities and its
//!   revision, "v06_moulin_pastorale.scene.json · 22 entities ·
//!   rev_7873a68a".
//! - A search field (`outliner.filter`): it keeps the entities whose name or
//!   id holds the text, ignoring case, and shows every match.
//! - The entities by [`Category`], each under a header with a chevron and
//!   its count (`outliner.fold`; the folded groups are remembered in
//!   `crate::state::OUTLINER_FOLDED`). A group of more than
//!   [`SHORT_GROUP`] entities shows its first ones, the selected one, and a
//!   row "N more" (`outliner.more`).
//! - Each row: the entity's name, its `#id` in the monospace face, the id
//!   and author of the last change that touched it ("c5 Main") when the
//!   history names it, and the eye: open while it shows, struck while it is
//!   hidden. Visibility waits for write access (slice 9): the eye is a
//!   state, not a control. An entity a disclosed change touched (`dock`) is
//!   marked with a dot in the accent.
//!
//! A click selects the entity (`outliner.select`), which the Details tab
//! shows (`details`).
//!
//! A zone or a place has no data scene served yet, and a study that is a
//! recipe has none: the Outliner says so.

use super::Shell;
use super::content::{self, counted};
use super::panel::{NOT_SERVED, RECIPE, entity_last_change};
use crate::commands::{Command, Invocation, Runs as _};
use crate::library::{Content, Load};
use crate::navigation::{Item, slug};
use crate::state::OUTLINER_FOLDED;
use crate::store;
use gpui_kit::component::input::{InputEvent, InputState};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use service::model::{Change, Entity as SceneEntity, Outliner};
use ui::automation::{Node, Role};
use ui::tokens::{ControlSize, space, text};
use ui::{ActiveTheme as _, Automation as _, FieldSize, Glyph, IconName, ListRow, TextField};

pub use super::tree::SHORT_GROUP;

/// The automation id of the Outliner's search field.
pub const SEARCH: &str = "panel.outliner.search";

/// A group of the Outliner: the scene's kinds of entity, in English.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Category {
    Buildings,
    Trees,
    Hedges,
    Water,
    Relief,
    Paths,
    Effects,
    Other,
}

impl Category {
    pub const ALL: [Self; 8] = [
        Self::Buildings,
        Self::Trees,
        Self::Hedges,
        Self::Water,
        Self::Relief,
        Self::Paths,
        Self::Effects,
        Self::Other,
    ];

    /// The group of a kind of the core's contract, a French word.
    pub fn of(kind: &str) -> Self {
        match kind {
            "maison" | "moulin" => Self::Buildings,
            "feuillu" | "conifere" => Self::Trees,
            "haie" | "buisson" => Self::Hedges,
            "eau" => Self::Water,
            "montagne" | "rocher" | "bloc" => Self::Relief,
            "chemin" => Self::Paths,
            "fumee" => Self::Effects,
            _ => Self::Other,
        }
    }

    pub fn key(self) -> &'static str {
        match self {
            Self::Buildings => "buildings",
            Self::Trees => "trees",
            Self::Hedges => "hedges",
            Self::Water => "water",
            Self::Relief => "relief",
            Self::Paths => "paths",
            Self::Effects => "effects",
            Self::Other => "other",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Buildings => "Buildings",
            Self::Trees => "Trees",
            Self::Hedges => "Hedges",
            Self::Water => "Water",
            Self::Relief => "Relief",
            Self::Paths => "Paths",
            Self::Effects => "Effects",
            Self::Other => "Other",
        }
    }
}

/// The scene's groups that hold entities, in order, each with its entities
/// in the scene's order.
pub fn groups(scene: &Outliner) -> Vec<(Category, Vec<&SceneEntity>)> {
    Category::ALL
        .into_iter()
        .map(|category| {
            let entities: Vec<&SceneEntity> = scene
                .entities
                .iter()
                .filter(|entity| Category::of(&entity.kind) == category)
                .collect();
            (category, entities)
        })
        .filter(|(_, entities)| !entities.is_empty())
        .collect()
}

/// Whether an entity matches the search, by name or id, ignoring case.
pub fn matches(entity: &SceneEntity, search: &str) -> bool {
    let search = search.trim().to_lowercase();
    search.is_empty()
        || entity.name.to_lowercase().contains(&search)
        || entity.id.to_lowercase().contains(&search)
}

/// The scene's line of facts: its file, its entities and its revision.
pub fn facts_line(scene: &Outliner) -> String {
    format!(
        "{}.scene.json · {} · {}",
        scene.name,
        counted(scene.entities.len(), "entity", "entities"),
        super::board::short_rev(&scene.rev)
    )
}

/// Who changed an entity last, with the change's id when the history
/// names it: "c5 Main". The change is the last whose operations touch the
/// entity, as the core finds it: its revision may repeat after a revert.
pub(super) fn author(entity: &SceneEntity, history: Option<&[Change]>) -> Option<String> {
    let last = entity.last.as_ref()?;
    let change = history.and_then(|history| entity_last_change(history, &entity.id));
    Some(match change {
        Some(change) => format!("{} {}", change.id, last.actor),
        None => last.actor.clone(),
    })
}

/// Whether the person folded a group of the Outliner.
pub fn folded(category: Category, cx: &App) -> bool {
    store::get(&OUTLINER_FOLDED, cx)
        .iter()
        .any(|key| key == category.key())
}

impl Shell {
    /// Folds or unfolds a group of the Outliner.
    pub(super) fn fold_outliner(&mut self, group: &str, cx: &mut Context<Self>) {
        let mut keys = store::get(&OUTLINER_FOLDED, cx);
        if keys.iter().any(|key| key == group) {
            keys.retain(|key| key != group);
        } else {
            keys.push(group.to_string());
            keys.sort();
        }
        store::set(&OUTLINER_FOLDED, keys, cx);
    }

    /// Shows every entity of a long group, or its first ones again.
    pub(super) fn more_outliner(&mut self, group: &str) {
        if !self.panel.more.remove(group) {
            self.panel.more.insert(group.to_string());
        }
    }

    /// Sets the search, and the field's text when it differs.
    pub(super) fn search_outliner(
        &mut self,
        search: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.panel.search = search.to_string();
        let field = self.panel.field.borrow().clone();
        if let Some(field) = field
            && field.read(cx).value() != search
        {
            let search = search.to_string();
            field.update(cx, |field, cx| field.set_value(search, window, cx));
        }
    }

    /// The search field's state, made with the first frame that draws it.
    /// Each edit runs `outliner.filter`.
    fn outliner_field(&self, window: &mut Window, cx: &mut Context<Self>) -> Entity<InputState> {
        if let Some(field) = self.panel.field.borrow().clone() {
            return field;
        }
        let field = cx.new(|cx| InputState::new(window, cx));
        let edits = cx.subscribe_in(
            &field,
            window,
            |this: &mut Self, field, event: &InputEvent, window, cx| {
                if !matches!(event, InputEvent::Change) {
                    return;
                }
                let value = field.read(cx).value().to_string();
                if value != this.panel.search {
                    let search = Invocation::new(Command::OutlinerFilter).text("text", value);
                    let _ = this.run(search, window, cx);
                }
            },
        );
        self.panel.field.replace(Some(field.clone()));
        self.panel.edits.replace(Some(edits));
        field
    }

    /// The Outliner: its facts and search over its groups.
    pub(super) fn outliner(
        &self,
        item: &Item,
        content: &Content,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let colors = cx.theme().colors;
        let scene = super::tree::scene(item, content);
        let top = scene.as_ref().map(|scene| {
            let facts = facts_line(scene);
            let field = self.outliner_field(window, cx);
            div()
                .flex_none()
                .flex()
                .flex_col()
                .gap(space::SM)
                .px(space::LG)
                .pb(space::SM)
                // The field keeps its editing chords (Ctrl+Z).
                .child(
                    div().key_context(crate::commands::TEXT_CONTEXT).child(
                        TextField::search(SEARCH, "Search entities", &field)
                            .size(FieldSize::Compact)
                            .placeholder("Search entities")
                            .command(Command::OutlinerFilter.id()),
                    ),
                )
                .child(
                    div()
                        .min_w_0()
                        .truncate()
                        .text_size(text::MICRO.0)
                        .line_height(text::MICRO.1)
                        .text_color(colors.text_tertiary)
                        .child(facts.clone())
                        .automation(Node::new("panel.outliner.facts", Role::Text, facts)),
                )
                .into_any_element()
        });
        let body = self.outliner_body(item, content, cx);
        self.half(super::panel::OUTLINER, "Outliner".into(), top, body, cx)
    }

    fn outliner_body(&self, item: &Item, content: &Content, cx: &mut Context<Self>) -> AnyElement {
        let Some(name) = item.study() else {
            return self.panel_note("panel.outliner.empty", NOT_SERVED, cx);
        };
        let scene = content
            .place(name)
            .map_or(Load::Loading, |place| place.scene.clone());
        if let Some(waiting) = content::waiting_on(content, &scene) {
            return self.detail_waiting(
                "panel.outliner",
                &waiting,
                "Reading the scene",
                content,
                cx,
            );
        }
        let Some(Some(scene)) = scene.ready().cloned() else {
            return self.panel_note("panel.outliner.empty", RECIPE, cx);
        };
        let history = super::tree::history(item, content);
        let history = history.as_deref().map(Vec::as_slice);
        let marked = self.marked(item, history);
        let selected = self.panel.selected_in(name).map(str::to_string);
        let search = self.panel.search.trim().to_string();
        let searching = !search.is_empty();
        let reveal = self.panel.reveal.take();
        let mut revealed = None;
        let mut rows: Vec<AnyElement> = Vec::new();
        for (category, entities) in groups(&scene) {
            let found: Vec<&SceneEntity> = entities
                .iter()
                .copied()
                .filter(|entity| matches(entity, &search))
                .collect();
            if found.is_empty() {
                continue;
            }
            // A search shows every match, folded or not.
            let open = searching || !folded(category, cx);
            rows.push(self.outliner_group(category, found.len(), open, cx));
            if !open {
                continue;
            }
            let long = !searching && found.len() > SHORT_GROUP;
            let unfolded = self.panel.more.contains(category.key());
            for (index, entity) in found.iter().enumerate() {
                let chosen = selected.as_deref() == Some(entity.id.as_str());
                if long && !unfolded && index >= SHORT_GROUP && !chosen {
                    continue;
                }
                if reveal.as_deref() == Some(entity.id.as_str()) {
                    revealed = Some(rows.len());
                }
                rows.push(self.entity_row(
                    entity,
                    history,
                    chosen,
                    marked.contains(&entity.id),
                    cx,
                ));
            }
            if long {
                rows.push(self.outliner_more(category, found.len(), unfolded, cx));
            }
        }
        if rows.is_empty() {
            rows.push(
                ui::EmptyText::new(
                    "panel.outliner.none",
                    format!("No entity holds “{search}”."),
                )
                .into_any_element(),
            );
        }
        if let Some(index) = revealed {
            self.panel.scroll.scroll_to_item(index);
        }
        div()
            .id("panel.outliner.list")
            .flex_1()
            .min_h_0()
            .flex()
            .flex_col()
            .px(space::SM)
            .pb(space::SM)
            .overflow_y_scroll()
            .track_scroll(&self.panel.scroll)
            .children(rows)
            .automation(Node::new("panel.outliner.list", Role::List, "Entities"))
            .into_any_element()
    }

    /// A group's header: its chevron, its name and its count.
    fn outliner_group(
        &self,
        category: Category,
        count: usize,
        open: bool,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let view = cx.entity();
        ListRow::new(
            format!("panel.outliner.group.{}", category.key()),
            category.label(),
        )
        .size(ControlSize::Small)
        .disclosure(open)
        .on_toggle(move |_, window, cx| {
            let fold = Invocation::new(Command::OutlinerFold).text("group", category.key());
            view.update(cx, |this, cx| {
                let _ = this.run(fold, window, cx);
            });
        })
        .count(count)
        .runs(Command::OutlinerFold, cx)
        .on_click(cx.listener(move |this, _, window, cx| {
            let fold = Invocation::new(Command::OutlinerFold).text("group", category.key());
            let _ = this.run(fold, window, cx);
        }))
        .into_any_element()
    }

    /// The row under a long group: "N more", or "Fewer" once unfolded.
    fn outliner_more(
        &self,
        category: Category,
        count: usize,
        unfolded: bool,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let label = if unfolded {
            "Fewer".to_string()
        } else {
            format!("{} more", count - SHORT_GROUP)
        };
        ListRow::new(
            format!("panel.outliner.group.{}.more", category.key()),
            label,
        )
        .size(ControlSize::Small)
        .indent(space::XL)
        .dimmed(true)
        .expanded(unfolded)
        .runs(Command::OutlinerMore, cx)
        .on_click(cx.listener(move |this, _, window, cx| {
            let more = Invocation::new(Command::OutlinerMore).text("group", category.key());
            let _ = this.run(more, window, cx);
        }))
        .into_any_element()
    }

    /// An entity's row.
    fn entity_row(
        &self,
        entity: &SceneEntity,
        history: Option<&[Change]>,
        selected: bool,
        marked: bool,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let colors = cx.theme().colors;
        let id = entity.id.clone();
        let (eye, seen) = if entity.hidden {
            (IconName::EyeOff, "Hidden")
        } else {
            (IconName::Eye, "Shown")
        };
        let ends = div()
            .flex_none()
            .flex()
            .items_center()
            .gap(space::SM)
            .text_size(text::SMALL.0)
            .line_height(text::SMALL.1)
            .text_color(colors.text_tertiary)
            .child(
                div()
                    .flex_none()
                    .font_family(ui::fonts::MONO)
                    .child(format!("#{}", entity.id)),
            )
            .children(author(entity, history).map(|author| div().flex_none().child(author)))
            .child(
                div()
                    .flex_none()
                    .child(Glyph::ROW.icon(eye, colors.text_tertiary))
                    .automation(Node::new(
                        format!("panel.outliner.{}.eye", slug(&entity.id)),
                        Role::Status,
                        seen,
                    )),
            );
        ListRow::new(
            format!("panel.outliner.{}", slug(&entity.id)),
            entity.name.clone(),
        )
        .size(ControlSize::Small)
        .indent(space::XL)
        .value(format!("#{}", entity.id))
        .selected(selected)
        .dimmed(entity.hidden)
        .when(marked, |row| {
            row.leading(super::status_bar::dot(colors.primary))
        })
        .accessory(ends)
        .runs(Command::OutlinerSelect, cx)
        .on_click(cx.listener(move |this, _, window, cx| {
            let select = Invocation::new(Command::OutlinerSelect).text("entity", id.clone());
            if this.run(select, window, cx).is_ok() {
                let _ = this.run(
                    Invocation::new(Command::InspectorTab).text("tab", "details"),
                    window,
                    cx,
                );
            }
        }))
        .into_any_element()
    }
}

#[cfg(test)]
mod tests {
    use super::{Category, facts_line, groups, matches};
    use crate::library::fixture;

    #[test]
    fn the_scene_reads_by_english_groups() {
        let content = fixture::recorded_content();
        let scene = content
            .place(fixture::SCENE)
            .unwrap()
            .scene
            .ready()
            .unwrap()
            .clone()
            .unwrap();
        let counts: Vec<(&str, usize)> = groups(&scene)
            .into_iter()
            .map(|(category, entities)| (category.key(), entities.len()))
            .collect();
        assert_eq!(
            counts,
            [
                ("buildings", 4),
                ("trees", 9),
                ("hedges", 3),
                ("water", 1),
                ("relief", 3),
                ("paths", 1),
                ("effects", 1),
            ]
        );
        assert_eq!(Category::of("conifere"), Category::Trees);
        assert_eq!(Category::of("statue"), Category::Other);
        assert_eq!(
            facts_line(&scene),
            "v06_moulin_pastorale.scene.json · 22 entities · rev_7873a68a"
        );
        let noyer = scene.entities.iter().find(|e| e.id == "noyer").unwrap();
        assert!(matches(noyer, "NOY"));
        assert!(matches(noyer, "vieux"));
        assert!(matches(noyer, " "));
        assert!(!matches(noyer, "saule"));
    }
}
