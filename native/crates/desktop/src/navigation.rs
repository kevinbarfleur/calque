//! The editor's navigation model: the item open in the window, how its
//! viewport shows it, and the tabs of the dock and of the inspector
//! (`docs/screens.md`, "Layout").
//!
//! # Items
//!
//! The project tree opens one item at a time ([`Item`]): the project
//! overview, a study (a vignette of the service), a zone or an assembled
//! place of the game (`/api/places`), the library's styles, or the
//! deliverables (`/api/deliverables`). Each item has
//! a stable key, such as `study:v06_moulin_pastorale` or
//! `zone:dedale/c-mine`, which `tree.open` takes and the store keeps, and a
//! slug for automation ids, which hold no dot, colon or slash.
//!
//! The tree is built from the service's lists (`crate::shell::tree`): a new
//! kind of item is a variant here and a group there, nothing else.
//!
//! # Memory
//!
//! The open item is the store's `open_item` key and the viewport's mode its
//! `viewport` key, so a relaunch opens where the person left. The dock's
//! tab, its height and whether it shows are window keys (`crate::state`).

#[cfg(test)]
mod tests;

use crate::commands::Command;
use crate::store::{self, Key};
use gpui_kit::App;
use serde::{Deserialize, Serialize};
use service::model::{ActivityEntry, ActivityKind};
use ui::IconName;

/// What the window shows: the item the project tree opened.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash)]
pub enum Item {
    /// The project's front page: a card per study, and what waits.
    #[default]
    Overview,
    /// A study: a vignette of the service, by its name.
    Study(String),
    /// A zone of the regional plan, by its place key (`<family>/<name>`).
    Zone(String),
    /// An assembled place of the game, by its place key.
    Place(String),
    /// The library's styles.
    Styles,
    /// What the agents handed over, and the person's verdicts on it.
    Deliverables,
}

impl Item {
    /// The item's key in `tree.open`, the store and the control surface.
    pub fn key(&self) -> String {
        match self {
            Self::Overview => "overview".into(),
            Self::Study(name) => format!("study:{name}"),
            Self::Zone(key) => format!("zone:{key}"),
            Self::Place(key) => format!("place:{key}"),
            Self::Styles => "styles".into(),
            Self::Deliverables => "deliverables".into(),
        }
    }

    /// Reads a key back; `None` for anything this build does not know.
    pub fn parse(key: &str) -> Option<Self> {
        let key = key.trim();
        match key {
            "overview" => return Some(Self::Overview),
            "styles" => return Some(Self::Styles),
            "deliverables" => return Some(Self::Deliverables),
            _ => {}
        }
        let (kind, rest) = key.split_once(':')?;
        if rest.is_empty() {
            return None;
        }
        match kind {
            "study" => Some(Self::Study(rest.into())),
            "zone" => Some(Self::Zone(rest.into())),
            "place" => Some(Self::Place(rest.into())),
            _ => None,
        }
    }

    /// The key as an automation id holds it: no dot, colon, slash or space.
    pub fn slug(&self) -> String {
        slug(&self.key())
    }

    /// Whether the item shows in the viewport, with the right panel and
    /// the dock around it. The overview, the styles and the deliverables are
    /// pages.
    pub fn has_viewport(&self) -> bool {
        matches!(self, Self::Study(_) | Self::Zone(_) | Self::Place(_))
    }

    /// The vignette the item is, for a study.
    pub fn study(&self) -> Option<&str> {
        match self {
            Self::Study(name) => Some(name),
            _ => None,
        }
    }
}

/// A text as an automation id's part: dots, colons, slashes and spaces
/// become dashes.
pub fn slug(text: &str) -> String {
    text.chars()
        .map(|c| {
            if matches!(c, '.' | ':' | '/' | '\\') || c.is_whitespace() {
                '-'
            } else {
                c
            }
        })
        .collect()
}

/// How the viewport shows the open item.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ViewportMode {
    /// The selected render, full bleed, with its pickers and thumbnails.
    #[default]
    Board,
    /// The place running in Godot inside the window (slice 7).
    Live,
    /// The plan of the place seen from above (slice 10).
    Map,
}

impl ViewportMode {
    pub const ALL: [Self; 3] = [Self::Board, Self::Live, Self::Map];

    pub fn key(self) -> &'static str {
        match self {
            Self::Board => "board",
            Self::Live => "live",
            Self::Map => "map",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Board => "Board",
            Self::Live => "Live",
            Self::Map => "Map",
        }
    }

    pub fn command(self) -> Command {
        match self {
            Self::Board => Command::ViewportBoard,
            Self::Live => Command::ViewportLive,
            Self::Map => Command::ViewportMap,
        }
    }

    pub fn of(command: Command) -> Option<Self> {
        Self::ALL.into_iter().find(|mode| mode.command() == command)
    }

    pub fn index(self) -> usize {
        Self::ALL
            .iter()
            .position(|mode| *mode == self)
            .expect("every mode is listed")
    }
}

/// A tab of the dock under the viewport.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum DockTab {
    #[default]
    Activity,
    Changes,
    Runs,
    Jobs,
    Verdicts,
    /// The places' frame cost, measured at every station.
    Cost,
}

impl DockTab {
    pub const ALL: [Self; 6] = [
        Self::Activity,
        Self::Changes,
        Self::Runs,
        Self::Jobs,
        Self::Verdicts,
        Self::Cost,
    ];

    pub fn key(self) -> &'static str {
        match self {
            Self::Activity => "activity",
            Self::Changes => "changes",
            Self::Runs => "runs",
            Self::Jobs => "jobs",
            Self::Verdicts => "verdicts",
            Self::Cost => "cost",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Activity => "Activity",
            Self::Changes => "Changes",
            Self::Runs => "Runs",
            Self::Jobs => "Jobs",
            Self::Verdicts => "Verdicts",
            Self::Cost => "Cost",
        }
    }

    pub fn from_key(key: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|tab| tab.key() == key)
    }
}

/// A tab of the inspector, under the Outliner.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum InspectorTab {
    #[default]
    Details,
    Style,
    Place,
}

impl InspectorTab {
    pub const ALL: [Self; 3] = [Self::Details, Self::Style, Self::Place];

    pub fn key(self) -> &'static str {
        match self {
            Self::Details => "details",
            Self::Style => "style",
            Self::Place => "place",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Details => "Details",
            Self::Style => "Style",
            Self::Place => "Place",
        }
    }

    pub fn from_key(key: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|tab| tab.key() == key)
    }

    pub fn index(self) -> usize {
        Self::ALL
            .iter()
            .position(|tab| *tab == self)
            .expect("every tab is listed")
    }
}

/// Which entries the Activity tab shows.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum ActivityFilter {
    #[default]
    All,
    /// Named changes of data scenes.
    Changes,
    /// Renders, started and ended.
    Renders,
    /// Styles applied to places.
    Styles,
    /// Renders that failed.
    Failures,
}

impl ActivityFilter {
    pub const ALL: [Self; 5] = [
        Self::All,
        Self::Changes,
        Self::Renders,
        Self::Styles,
        Self::Failures,
    ];

    pub fn key(self) -> &'static str {
        match self {
            Self::All => "all",
            Self::Changes => "changes",
            Self::Renders => "renders",
            Self::Styles => "styles",
            Self::Failures => "failures",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::All => "All",
            Self::Changes => "Changes",
            Self::Renders => "Renders",
            Self::Styles => "Styles",
            Self::Failures => "Failures",
        }
    }

    pub fn from_key(key: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|filter| filter.key() == key)
    }

    /// Whether the filter keeps `entry`.
    pub fn keeps(self, entry: &ActivityEntry) -> bool {
        use ActivityKind::*;
        let kind = entry.kind();
        match self {
            Self::All => true,
            Self::Changes => kind == Change,
            Self::Renders => matches!(kind, Render | RenderStart),
            Self::Styles => kind == Style,
            Self::Failures => kind == Render && entry.ok == Some(false),
        }
    }
}

/// Which deliverables the Deliverables page lists: by default those that
/// wait for the person's verdict (`docs/screens.md`, "Deliverables").
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum DeliverableFilter {
    #[default]
    Waiting,
    Kept,
    All,
}

impl DeliverableFilter {
    pub const ALL: [Self; 3] = [Self::Waiting, Self::Kept, Self::All];

    pub fn key(self) -> &'static str {
        match self {
            Self::Waiting => "waiting",
            Self::Kept => "kept",
            Self::All => "all",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Waiting => "Waiting",
            Self::Kept => "Kept",
            Self::All => "All",
        }
    }

    pub fn from_key(key: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|filter| filter.key() == key)
    }

    /// Whether the filter keeps a deliverable in this state.
    pub fn keeps(self, state: service::model::DeliverableState) -> bool {
        use service::model::DeliverableState::{Kept, Waiting};
        match self {
            Self::Waiting => state == Waiting,
            Self::Kept => state == Kept,
            Self::All => true,
        }
    }
}

/// What a verdict on a render judges: the whole run, or the light and the
/// view the board shows (`docs/mockups/views/review.png`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum VerdictOn {
    #[default]
    Run,
    View,
}

impl VerdictOn {
    pub const ALL: [Self; 2] = [Self::Run, Self::View];

    pub fn key(self) -> &'static str {
        match self {
            Self::Run => "run",
            Self::View => "view",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Run => "Whole run",
            Self::View => "This view and light",
        }
    }

    pub fn from_key(key: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|on| on.key() == key)
    }
}

/// What the dock's Verdicts tab lists: the verdicts on the runs, or the
/// answers on blind pairs (`verdicts.show`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum VerdictList {
    #[default]
    Verdicts,
    Pairs,
}

impl VerdictList {
    pub const ALL: [Self; 2] = [Self::Verdicts, Self::Pairs];

    pub fn key(self) -> &'static str {
        match self {
            Self::Verdicts => "verdicts",
            Self::Pairs => "pairs",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Verdicts => "Verdicts",
            Self::Pairs => "Blind pairs",
        }
    }

    pub fn from_key(key: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|list| list.key() == key)
    }
}

/// A list the keyboard walks with Up, Down, Home and End (`crate::shell::lists`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum ListKind {
    /// The project tree in the sidebar.
    Tree,
    /// The Activity tab's feed.
    Feed,
}

impl ListKind {
    pub const ALL: [Self; 2] = [Self::Tree, Self::Feed];

    pub fn key(self) -> &'static str {
        match self {
            Self::Tree => "tree",
            Self::Feed => "feed",
        }
    }

    pub fn from_key(key: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|list| list.key() == key)
    }

    /// The automation id its rows start with, followed by `.<row's key>`;
    /// nothing else of the window is under it.
    pub fn prefix(self) -> &'static str {
        match self {
            Self::Tree => "sidebar.tree",
            Self::Feed => "dock.activity.feed",
        }
    }

    /// The list a row with automation id `id` belongs to, and the row's key.
    pub fn of_row(id: &str) -> Option<(Self, &str)> {
        Self::ALL.into_iter().find_map(|list| {
            let key = id.strip_prefix(list.prefix())?.strip_prefix('.')?;
            (!key.is_empty() && !key.contains('.')).then_some((list, key))
        })
    }
}

/// The open item, remembered across launches by its key. A key this build
/// does not read is refused, and reads as the overview.
pub const OPEN_ITEM: Key<String> = Key::new("open_item", || Item::Overview.key())
    .repaired(|key| Item::parse(&key).map(|item| item.key()));

/// The viewport's mode, remembered across launches.
pub const VIEWPORT: Key<ViewportMode> = Key::new("viewport", ViewportMode::default);

/// The open item. An item the service no longer lists still reads back: the
/// views say it is gone.
pub fn current(cx: &App) -> Item {
    Item::parse(&store::get(&OPEN_ITEM, cx)).unwrap_or_default()
}

/// Opens `item`; the answer is whether anything changed.
pub fn open(item: &Item, cx: &mut App) -> bool {
    if current(cx) == *item {
        return false;
    }
    store::set(&OPEN_ITEM, item.key(), cx);
    true
}

/// The viewport's mode.
pub fn viewport(cx: &App) -> ViewportMode {
    store::get(&VIEWPORT, cx)
}

/// Sets the viewport's mode.
pub fn set_viewport(mode: ViewportMode, cx: &mut App) {
    if viewport(cx) != mode {
        store::set(&VIEWPORT, mode, cx);
    }
}

/// Glyphs of the tree's rows, from the design system's icon set.
pub fn item_icon(item: &Item) -> IconName {
    match item {
        Item::Overview => IconName::House,
        Item::Study(_) => IconName::Image,
        Item::Zone(_) => IconName::Map,
        Item::Place(_) => IconName::MapPin,
        Item::Styles => IconName::Palette,
        Item::Deliverables => IconName::Inbox,
    }
}
