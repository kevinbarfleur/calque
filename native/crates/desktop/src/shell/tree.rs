//! The project tree in the sidebar (`docs/screens.md`, "Layout"): the
//! search field, then Project overview, Deliverables, and a group per kind
//! of item the service lists.
//!
//! # Groups
//!
//! Each group has a header (`sidebar.group.<key>`): a chevron, its name in
//! small capitals and how many rows it holds. A click, the chevron, or Left
//! and Right fold and unfold it (`tree.fold`); the folded groups are
//! remembered across launches (`crate::state::TREE_FOLDED`).
//!
//! - **Zones**: one row per zone letter of the regional plan
//!   (`/api/places`), with its short name and the letter at its end. A
//!   letter with several folders opens the one whose folder name is
//!   shortest (`d-moutier` rather than `d-moutier-pose`); a chevron after the
//!   letter lists the others under it as rows of their own, named by their
//!   folder (`tree.fold` with `zone-<letter>`, remembered in
//!   `crate::state::ZONES_OPEN`).
//! - **Places**: the assembled places of the game, by short title, with the
//!   style a place is dressed in. The group shows its first [`SHORT_GROUP`]
//!   places and the open one, then a row "N more" that unfolds the rest
//!   (`tree.places`), as in the mockup, so the studies stay in view.
//! - **Studies**: the vignettes, by their code and place ([`study_title`]),
//!   with their count of runs and the attention dot when the scene has moved
//!   on since its latest render.
//! - **Library**: the styles, with their count.
//!
//! A group shows only once its list holds something; while a list is read,
//! or fails, its status line says so. The semantic maps and biome
//! variations that `/api/places` also lists as studies stay out of the tree
//! for now: they have no runs and no data scene, so opening one would show
//! nothing but "not served".
//!
//! The groups are built from the item lists ([`items`]): a new kind of item
//! is a variant of `navigation::Item`, a list in the library and a group
//! here.
//!
//! # Rows
//!
//! The open item's row is selected and is the list's one tab stop
//! (`lists`). A click opens the item (`tree.open`); Up and Down open the
//! item they reach among the rows shown ([`Shell::shown_items`]) and keep
//! the keyboard on its row. Deliverables counts what waits for the person's
//! verdict, with the attention dot.
//!
//! # Search
//!
//! The search field is drawn, disabled, with its chord: `search.open` is
//! refused until the command palette exists, and its tooltip says why.

use super::Shell;
use super::content;
use crate::commands::{Command, Invocation, LIST_CONTEXT, Runs as _};
use crate::library::Content;
use crate::navigation::{self, Item, ListKind, ViewportMode, item_icon};
use crate::state::{TREE_FOLDED, ZONES_OPEN};
use crate::store;
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use service::model::{Change, Outliner, Place, PlaceKind, Vignette};
use std::sync::Arc;
use ui::automation::{Node, Role};
use ui::list_row::RowMetrics;
use ui::tokens::{ControlSize, field, radius, space, text};
use ui::{ActiveTheme as _, Automation as _, Dot, DotKind, Glyph, IconButton, IconName, ListRow};

/// The automation id of the tree's list.
pub const TREE: &str = "sidebar.tree";
/// The automation id of the search field.
pub const SEARCH: &str = "sidebar.search";
/// The automation id of the row that unfolds or folds the places.
pub const PLACES_MORE: &str = "sidebar.places.more";
/// How many rows a long group shows while folded: the places of the tree,
/// and the entities of a group of the Outliner (`outliner`).
pub const SHORT_GROUP: usize = 4;

/// A group of the tree, by its key in `tree.fold` and the store.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Group {
    Zones,
    Places,
    Studies,
    Library,
}

impl Group {
    pub const ALL: [Self; 4] = [Self::Zones, Self::Places, Self::Studies, Self::Library];

    pub fn key(self) -> &'static str {
        match self {
            Self::Zones => "zones",
            Self::Places => "places",
            Self::Studies => "studies",
            Self::Library => "library",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Zones => "Zones",
            Self::Places => "Places",
            Self::Studies => "Studies",
            Self::Library => "Library",
        }
    }

    /// The group an item's row belongs to.
    fn of(item: &Item) -> Option<Self> {
        match item {
            Item::Overview | Item::Deliverables => None,
            Item::Zone(_) => Some(Self::Zones),
            Item::Place(_) => Some(Self::Places),
            Item::Study(_) => Some(Self::Studies),
            Item::Styles => Some(Self::Library),
        }
    }
}

/// One zone letter of the regional plan: the folder its row opens, and its
/// other folders.
#[derive(Clone, Debug, PartialEq)]
pub struct ZoneRow {
    /// The letter, as the service writes it, such as `D`.
    pub letter: String,
    pub main: Place,
    pub others: Vec<Place>,
}

impl ZoneRow {
    /// The key `tree.fold` takes for its other folders: `zone-d`.
    pub fn group(&self) -> String {
        zone_group(&self.letter)
    }
}

/// The key of a zone letter's folders in `tree.fold`.
pub fn zone_group(letter: &str) -> String {
    format!("zone-{}", letter.to_lowercase())
}

/// A study's title in the tree and the overview: its code and its place,
/// without its epithet, "V02 · Le Moutier de la reculée". The service's
/// short title keeps what follows the first comma ("« la cathédrale de
/// lumière »").
pub fn study_title(vignette: &Vignette) -> &str {
    let short = vignette.short_title();
    short.split(", ").next().unwrap_or(short).trim()
}

/// A study's code, the part of its title before " · ": "V06".
pub fn study_code(vignette: &Vignette) -> &str {
    let short = vignette.short_title();
    short.split(" · ").next().unwrap_or(short).trim()
}

/// Every item the tree lists, top to bottom: the overview, the deliverables,
/// the zones, the places, the studies and the styles.
pub fn items(content: &Content) -> Vec<Item> {
    let mut items = vec![Item::Overview, Item::Deliverables];
    for zone in zone_rows(content) {
        items.push(Item::Zone(zone.main.key()));
        items.extend(zone.others.iter().map(|place| Item::Zone(place.key())));
    }
    items.extend(
        places(content)
            .into_iter()
            .map(|place| Item::Place(place.key())),
    );
    items.extend(study_names(content).into_iter().map(Item::Study));
    if content
        .styles
        .ready()
        .is_some_and(|styles| !styles.is_empty())
    {
        items.push(Item::Styles);
    }
    items
}

/// Whether the person folded a group of the tree.
pub fn folded(group: Group, cx: &App) -> bool {
    store::get(&TREE_FOLDED, cx)
        .iter()
        .any(|key| key == group.key())
}

/// Whether a zone letter lists its other folders.
pub fn zone_open(letter: &str, cx: &App) -> bool {
    let letter = letter.to_lowercase();
    store::get(&ZONES_OPEN, cx).contains(&letter)
}

/// The keys `tree.fold` takes now: the groups drawn, and the letters with
/// several folders.
pub fn fold_keys(content: &Content) -> Vec<String> {
    let drawn = |group: &Group| match group {
        Group::Zones => !zone_rows(content).is_empty(),
        Group::Places => !places(content).is_empty(),
        Group::Studies => !study_names(content).is_empty(),
        Group::Library => items(content).contains(&Item::Styles),
    };
    let mut keys: Vec<String> = Group::ALL
        .iter()
        .filter(|group| drawn(group))
        .map(|group| group.key().to_string())
        .collect();
    keys.extend(
        zone_rows(content)
            .iter()
            .filter(|zone| !zone.others.is_empty())
            .map(ZoneRow::group),
    );
    keys
}

impl Shell {
    /// The items whose rows the tree draws, top to bottom: every item, but
    /// for those of a folded group, a zone's other folders while its letter
    /// is closed, and the places past [`SHORT_GROUP`] while the places are
    /// folded; the open item always shows.
    pub(super) fn shown_items(&self, content: &Content, open: &Item, cx: &App) -> Vec<Item> {
        let mut seen = 0;
        let others: Vec<(Item, String)> = zone_rows(content)
            .into_iter()
            .flat_map(|zone| {
                let letter = zone.letter.clone();
                zone.others
                    .into_iter()
                    .map(move |place| (Item::Zone(place.key()), letter.clone()))
            })
            .collect();
        items(content)
            .into_iter()
            .filter(|item| {
                if item == open {
                    return true;
                }
                if Group::of(item).is_some_and(|group| folded(group, cx)) {
                    return false;
                }
                if let Some((_, letter)) = others.iter().find(|(other, _)| other == item) {
                    return zone_open(letter, cx);
                }
                match item {
                    Item::Place(_) => {
                        seen += 1;
                        self.places_unfolded || seen <= SHORT_GROUP
                    }
                    _ => true,
                }
            })
            .collect()
    }

    /// Unfolds the places' group, or folds it back.
    pub(super) fn toggle_places(&mut self, cx: &mut Context<Self>) {
        self.places_unfolded = !self.places_unfolded;
        cx.notify();
    }

    /// Folds or unfolds a group, or a zone letter's folders.
    pub(super) fn fold_tree(&mut self, group: &str, cx: &mut Context<Self>) {
        let (key, value) = match group.strip_prefix("zone-") {
            Some(letter) => (&ZONES_OPEN, letter.to_string()),
            None => (&TREE_FOLDED, group.to_string()),
        };
        let mut keys = store::get(key, cx);
        if keys.contains(&value) {
            keys.retain(|known| *known != value);
        } else {
            keys.push(value);
            keys.sort();
        }
        store::set(key, keys, cx);
    }
}

/// The vignettes the service lists, by name.
pub fn study_names(content: &Content) -> Vec<String> {
    content
        .vignettes
        .ready()
        .map(|vignettes| {
            vignettes
                .iter()
                .map(|vignette| vignette.name.clone())
                .collect()
        })
        .unwrap_or_default()
}

fn of_kind(content: &Content, kind: PlaceKind) -> Vec<Place> {
    content
        .game_places
        .ready()
        .map(|places| {
            places
                .iter()
                .filter(|place| place.kind == kind)
                .cloned()
                .collect()
        })
        .unwrap_or_default()
}

/// The zones' folders, by letter then folder.
pub fn zones(content: &Content) -> Vec<Place> {
    let mut zones = of_kind(content, PlaceKind::Zone);
    zones.sort_by(|a, b| (&a.zone, &a.name).cmp(&(&b.zone, &b.name)));
    zones
}

/// The zones by letter: each letter's main folder, the one whose name is
/// shortest, and its others by name. A folder without a letter is a zone
/// of its own.
pub fn zone_rows(content: &Content) -> Vec<ZoneRow> {
    let mut rows: Vec<ZoneRow> = Vec::new();
    for place in zones(content) {
        let letter = place.zone.clone().unwrap_or_else(|| place.name.clone());
        match rows.iter_mut().find(|row| row.letter == letter) {
            Some(row) => {
                let shorter =
                    (place.name.len(), &place.name) < (row.main.name.len(), &row.main.name);
                if shorter {
                    let main = std::mem::replace(&mut row.main, place);
                    row.others.push(main);
                } else {
                    row.others.push(place);
                }
                row.others.sort_by(|a, b| a.name.cmp(&b.name));
            }
            None => rows.push(ZoneRow {
                letter,
                main: place,
                others: Vec::new(),
            }),
        }
    }
    rows
}

/// The assembled places, in the service's order.
/// The zone or place the service names `name` (its folder's name,
/// `g-creux-des-verriers`), as the item that opens it, with its short title.
pub fn place_item(content: &Content, name: &str) -> Option<(Item, String)> {
    let places = content.game_places.ready()?;
    let place = places.iter().find(|place| place.name == name)?;
    let item = match place.kind {
        PlaceKind::Zone => Item::Zone(place.key()),
        PlaceKind::Place => Item::Place(place.key()),
        _ => return None,
    };
    Some((item, place.short_title.clone()))
}

pub fn places(content: &Content) -> Vec<Place> {
    of_kind(content, PlaceKind::Place)
}

/// An item's name, as the toolbar and the window's state give it.
pub fn title(item: &Item, content: &Content) -> String {
    match item {
        Item::Overview => "Project overview".into(),
        Item::Styles => "Styles".into(),
        Item::Deliverables => "Deliverables".into(),
        Item::Study(name) => content.vignette(name).map_or_else(
            || name.clone(),
            |vignette| vignette.short_title().to_string(),
        ),
        Item::Zone(key) | Item::Place(key) => match content.game_place(key) {
            Some(place) => match &place.zone {
                Some(letter) => format!("{letter} · {}", place.short_title),
                None => place.short_title.clone(),
            },
            None => key.clone(),
        },
    }
}

/// An item's name on its row: a study by [`study_title`], a zone or a place
/// by its short title, a zone's other folder by its folder.
fn row_title(item: &Item, content: &Content, other: bool) -> String {
    match item {
        Item::Study(name) => content.vignette(name).map_or_else(
            || name.clone(),
            |vignette| study_title(vignette).to_string(),
        ),
        Item::Zone(key) | Item::Place(key) => match content.game_place(key) {
            Some(place) if other => place.name.clone(),
            Some(place) => place.short_title.clone(),
            None => key.clone(),
        },
        _ => title(item, content),
    }
}

/// The scene of an item, when it is a study that is a data scene.
pub fn scene(item: &Item, content: &Content) -> Option<Arc<Outliner>> {
    let name = item.study()?;
    content.place(name)?.scene.ready()?.clone()
}

/// The named changes of an item, when it is a study that is a data scene.
pub fn history(item: &Item, content: &Content) -> Option<Arc<Vec<Change>>> {
    let name = item.study()?;
    let place = content.place(name)?;
    if !matches!(place.scene.ready(), Some(Some(_))) {
        return None;
    }
    place.history.ready().cloned()
}

/// The metrics of a group's header: a compact row whose title is small
/// semibold capitals.
fn header_metrics() -> RowMetrics {
    let mut metrics = RowMetrics::of(ControlSize::Small);
    metrics.kind.title = text::MICRO;
    metrics.kind.title_weight = FontWeight::SEMIBOLD;
    metrics.kind.second = text::MICRO;
    metrics
}

impl Shell {
    /// The open item's data scene.
    pub(super) fn scene_of(&self, item: &Item, content: &Content) -> Option<Arc<Outliner>> {
        scene(item, content)
    }

    /// The open item's named changes.
    pub(super) fn history_of(&self, item: &Item, content: &Content) -> Option<Arc<Vec<Change>>> {
        history(item, content)
    }

    /// Asks the library for what the open item shows: a study's runs,
    /// scene, changes, board run and images, the selected entity and the
    /// thumbnails of its activity; the overview's pictures. Asked again
    /// every frame, which asks nothing already asked.
    pub(super) fn want_open_item(&mut self, cx: &mut Context<Self>) {
        let Some(library) = crate::library::global(cx) else {
            return;
        };
        match navigation::current(cx) {
            Item::Study(name) => {
                library.update(cx, |library, cx| library.want_place(&name, cx));
                self.want_board(&name, cx);
                self.want_entity(&name, cx);
                self.want_thumbnails(cx);
            }
            Item::Deliverables => self.want_deliverables(cx),
            Item::Overview => {
                let pictures = super::overview::pictures(library.read(cx).content());
                library.update(cx, |library, cx| {
                    for key in &pictures {
                        library.want_image(key, cx);
                    }
                });
            }
            _ => {}
        }
    }

    /// The search field: drawn with its chord, disabled until the palette
    /// exists.
    pub(super) fn search_field(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let colors = cx.theme().colors;
        let reason = self
            .refusal(Command::SearchOpen, cx)
            .unwrap_or("Search is not built yet.");
        let hint = crate::commands::hint(Command::SearchOpen, cx).unwrap_or_default();
        let placeholder = "Places, entities, changes";
        div().flex_none().px(space::LG).pb(space::MD).child(
            div()
                .id(SEARCH)
                .h(field::HEIGHT)
                .flex()
                .items_center()
                .gap(space::SM)
                .px(space::MD)
                .rounded(radius::CONTROL)
                .bg(colors.wash(colors.state.plate))
                .opacity(ui::tokens::DISABLED_OPACITY)
                .text_size(text::SMALL.0)
                .line_height(text::SMALL.1)
                .text_color(colors.text_tertiary)
                .tooltip(ui::tooltip(format!("Search  {hint}\n{reason}")))
                .child(Glyph::ROW.icon(IconName::Search, colors.text_tertiary))
                .child(div().flex_1().min_w_0().truncate().child(placeholder))
                .child(div().flex_none().child(hint.clone()))
                .automation(
                    Node::new(SEARCH, Role::TextField, "Search")
                        .value(placeholder)
                        .description(reason)
                        .disabled(true)
                        .command(Command::SearchOpen.id()),
                ),
        )
    }

    /// The tree: the overview, Deliverables and the groups.
    pub(super) fn tree_list(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let content = crate::library::content(cx);
        let open = navigation::current(cx);
        let shown = self.shown_items(&content, &open, cx);
        let stop = if shown.contains(&open) {
            open.clone()
        } else {
            Item::Overview
        };
        let mut rows: Vec<AnyElement> = Vec::new();
        rows.push(
            self.item_row(&Item::Overview, &content, &open, &stop, false, cx)
                .into_any_element(),
        );
        rows.push(
            self.item_row(&Item::Deliverables, &content, &open, &stop, false, cx)
                .into_any_element(),
        );

        // The places' groups, or why they are not there.
        let zones = zone_rows(&content);
        let places = places(&content);
        match content::waiting_on(&content, &content.game_places) {
            Some(waiting) => rows.push(
                content::list_status("sidebar.places.status", &waiting, "Reading the places")
                    .into_any_element(),
            ),
            None => {
                if !zones.is_empty() {
                    rows.push(self.group_header(Group::Zones, zones.len(), cx));
                }
                for zone in &zones {
                    let item = Item::Zone(zone.main.key());
                    if shown.contains(&item) {
                        rows.push(self.zone_row(zone, &content, &open, &stop, cx));
                    }
                    for other in &zone.others {
                        let item = Item::Zone(other.key());
                        if shown.contains(&item) {
                            rows.push(
                                self.item_row(&item, &content, &open, &stop, true, cx)
                                    .into_any_element(),
                            );
                        }
                    }
                }
                if !places.is_empty() {
                    rows.push(self.group_header(Group::Places, places.len(), cx));
                }
                for place in &places {
                    let item = Item::Place(place.key());
                    if shown.contains(&item) {
                        rows.push(
                            self.item_row(&item, &content, &open, &stop, false, cx)
                                .into_any_element(),
                        );
                    }
                }
                if places.len() > SHORT_GROUP && !folded(Group::Places, cx) {
                    rows.push(self.places_more(places.len(), cx).into_any_element());
                }
            }
        }

        // The studies.
        match content.vignettes.ready() {
            None => {
                if let Some(waiting) = content::waiting_on(&content, &content.vignettes) {
                    rows.push(
                        content::list_status(
                            "sidebar.studies.status",
                            &waiting,
                            "Reading the studies",
                        )
                        .into_any_element(),
                    );
                }
            }
            Some(vignettes) => {
                if let Some(line) = content::stale_line("sidebar.studies.status", &content) {
                    rows.push(line.into_any_element());
                }
                if !vignettes.is_empty() {
                    rows.push(self.group_header(Group::Studies, vignettes.len(), cx));
                }
                for vignette in vignettes.iter() {
                    let item = Item::Study(vignette.name.clone());
                    if shown.contains(&item) {
                        rows.push(
                            self.item_row(&item, &content, &open, &stop, false, cx)
                                .into_any_element(),
                        );
                    }
                }
            }
        }

        // The library.
        if items(&content).contains(&Item::Styles) {
            rows.push(self.group_header(Group::Library, 1, cx));
            if shown.contains(&Item::Styles) {
                rows.push(
                    self.item_row(&Item::Styles, &content, &open, &stop, false, cx)
                        .into_any_element(),
                );
            }
        }

        div()
            .id(TREE)
            .flex_1()
            .min_h_0()
            .px(space::SM)
            .pb(space::MD)
            .flex()
            .flex_col()
            .overflow_y_scroll()
            .key_context(LIST_CONTEXT)
            .children(rows)
            .automation(Node::new(TREE, Role::List, "Project tree"))
    }

    /// The row under the places: "N more" while folded, "Fewer" once open.
    fn places_more(&self, count: usize, cx: &mut Context<Self>) -> ListRow {
        let label = if self.places_unfolded {
            "Fewer".to_string()
        } else {
            format!("{} more", count - SHORT_GROUP)
        };
        ListRow::new(PLACES_MORE, label)
            .size(ControlSize::Medium)
            .dimmed(true)
            .expanded(self.places_unfolded)
            .runs(Command::TreePlaces, cx)
            .on_click(cx.listener(|this, _, window, cx| {
                let _ = this.run(Invocation::new(Command::TreePlaces), window, cx);
            }))
    }

    /// A group's header: its chevron, its name and how many rows it holds;
    /// it folds the group.
    fn group_header(&self, group: Group, count: usize, cx: &mut Context<Self>) -> AnyElement {
        let expanded = !folded(group, cx);
        let view = cx.entity();
        ListRow::new(
            format!("sidebar.group.{}", group.key()),
            group.label().to_uppercase(),
        )
        .metrics(header_metrics())
        .announce(group.label())
        .disclosure(expanded)
        .on_toggle(move |_, window, cx| {
            let fold = Invocation::new(Command::TreeFold).text("group", group.key());
            view.update(cx, |this, cx| {
                let _ = this.run(fold, window, cx);
            });
        })
        .count(count)
        .runs(Command::TreeFold, cx)
        .on_click(cx.listener(move |this, _, window, cx| {
            let fold = Invocation::new(Command::TreeFold).text("group", group.key());
            let _ = this.run(fold, window, cx);
        }))
        .into_any_element()
    }

    /// A zone letter's row: its main folder's short name, the letter, and a
    /// chevron that lists its other folders when it has some.
    fn zone_row(
        &self,
        zone: &ZoneRow,
        content: &Content,
        open: &Item,
        stop: &Item,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let item = Item::Zone(zone.main.key());
        let others = !zone.others.is_empty();
        let opened = zone_open(&zone.letter, cx);
        let group = zone.group();
        let (icon, label) = if opened {
            (
                IconName::ChevronDown,
                format!("Hide the other folders of zone {}", zone.letter),
            )
        } else {
            (
                IconName::ChevronRight,
                format!("Show the other folders of zone {}", zone.letter),
            )
        };
        let folders = others.then(|| {
            div()
                .flex_none()
                .pl(space::XS)
                // The chevron is its own target: pressing it does not open
                // the zone.
                .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                .child(
                    IconButton::new(format!("sidebar.zones.{group}"), icon, label)
                        .size(ControlSize::Small)
                        .runs(Command::TreeFold, cx)
                        .on_click(cx.listener(move |this, _, window, cx| {
                            let fold =
                                Invocation::new(Command::TreeFold).text("group", group.clone());
                            let _ = this.run(fold, window, cx);
                        })),
                )
        });
        self.item_row(&item, content, open, stop, false, cx)
            .trailing(zone.letter.clone())
            .when_some(folders, |row, folders| row.accessory(folders))
            .into_any_element()
    }

    /// The row of one item. `other` is a zone's other folder, indented under
    /// its letter.
    fn item_row(
        &self,
        item: &Item,
        content: &Content,
        open: &Item,
        stop: &Item,
        other: bool,
        cx: &mut Context<Self>,
    ) -> ListRow {
        // A study's runs and its attention dot, a place's style, the count
        // of styles.
        let (trailing, waiting) = match item {
            Item::Study(name) => match content.vignette(name) {
                Some(vignette) => (
                    Some(vignette.runs.len().to_string()),
                    vignette
                        .render_state
                        .as_ref()
                        .and_then(|state| state.behind)
                        .is_some_and(|behind| behind > 0),
                ),
                None => (None, false),
            },
            Item::Place(key) => (
                content
                    .game_place(key)
                    .and_then(|place| place.style.clone()),
                false,
            ),
            Item::Styles => (
                content
                    .styles
                    .ready()
                    .map(|styles| styles.len().to_string()),
                false,
            ),
            // How many wait for the person's verdict, with the attention dot.
            Item::Deliverables => {
                let waiting = super::deliverables::waiting(content);
                ((waiting > 0).then(|| waiting.to_string()), waiting > 0)
            }
            Item::Zone(_) | Item::Overview => (None, false),
        };
        let key = item.key();
        let study = item.study().is_some();
        ListRow::new(
            format!("{}.{}", ListKind::Tree.prefix(), item.slug()),
            row_title(item, content, other),
        )
        .size(ControlSize::Medium)
        .icon(item_icon(item))
        .when(other, |row| row.indent(space::XL))
        .selected(open == item)
        .tab_stop(stop == item)
        .when(waiting, |row| row.accessory(Dot::new(DotKind::Waiting)))
        .when_some(trailing, |row, trailing| row.trailing(trailing))
        .runs(Command::TreeOpen, cx)
        .on_click(cx.listener(move |this, _, window, cx| {
            let open = Invocation::new(Command::TreeOpen).text("item", key.clone());
            if this.run(open, window, cx).is_ok() {
                // As Hideout's row gives the keyboard to its chat.
                this.focus_board = study && navigation::viewport(cx) == ViewportMode::Board;
            }
        }))
    }
}

#[cfg(test)]
mod tests {
    use super::{Group, zone_rows};
    use crate::library::fixture;

    #[test]
    fn a_zone_letter_opens_its_shortest_folder_and_lists_the_others() {
        let content = fixture::recorded_content();
        let rows: Vec<(String, String, Vec<String>)> = zone_rows(&content)
            .into_iter()
            .map(|row| {
                (
                    row.letter,
                    row.main.name,
                    row.others.into_iter().map(|place| place.name).collect(),
                )
            })
            .collect();
        let row = |letter: &str, main: &str, others: &[&str]| {
            (
                letter.to_string(),
                main.to_string(),
                others.iter().map(|other| other.to_string()).collect(),
            )
        };
        assert_eq!(
            rows,
            [
                row("C", "c-mine", &[]),
                row("D", "d-moutier", &["d-moutier-pose"]),
                row("F", "f-pas-de-l-arche", &["f-arche-roche-essai"]),
                row("G", "g-creux-des-verriers", &[]),
            ]
        );
        assert_eq!(
            Group::ALL.map(Group::key),
            ["zones", "places", "studies", "library"]
        );
    }

    #[test]
    fn a_study_goes_by_its_code_and_place() {
        let content = fixture::recorded_content();
        let titles: Vec<&str> = content
            .vignettes
            .ready()
            .unwrap()
            .iter()
            .map(super::study_title)
            .collect();
        assert_eq!(titles[0], "V01 · Tour de guet au bout du chemin");
        assert_eq!(titles[1], "V02 · Le Moutier de la reculée");
        assert_eq!(titles[5], "V06 · Le moulin de la Basse-Vive");
    }
}
