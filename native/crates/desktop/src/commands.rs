//! The command table: every action a person can take in the window, in one place.
//!
//! Each [`Command`] has a stable dotted id, a title, its chords, the key
//! context they apply in, the arguments it takes, where it appears, and the
//! rule that says when it can run. The key bindings, the tooltip hints and,
//! later, the palette, the Help sheet, the macOS menu and the control
//! server's `command.run` all read this table, so a command added here is
//! reachable everywhere and no chord is written anywhere else.
//!
//! The table holds the editor's commands (`docs/screens.md`): the sidebar
//! and its project tree, the title bar's tools, the viewport's modes and its
//! board, the Outliner and the inspector's tabs, the dock and its tabs, the
//! component gallery, the appearance and the settings, the list keys, and
//! looking for the service again.
//!
//! # Commands that are not built yet
//!
//! Search, Render, Walk, Stop and the style picker are in the table and on
//! screen, and their rule always refuses them with the reason: they need
//! what the core does not serve yet (write access, slice 9) or a later
//! slice (the palette). Their controls are disabled and say why in their tooltip, from
//! the same rule; nothing pretends to work.
//!
//! # Adding a command
//!
//! 1. Add a variant to [`Command`] and to [`Command::ALL`].
//! 2. Describe it in [`Command::spec`]: id, title, chords, context, params, surfaces.
//! 3. Say when it can run in [`Invocation::check`], from the [`Facts`] snapshot.
//! 4. Give it its effect in `Shell::execute`.
//! 5. Make the control that runs it go through `Shell::run`, and mark it
//!    with [`Runs::runs`] so its automation node records the id and an icon
//!    button's tooltip shows the chord.
//!
//! Every chord arrives as one [`RunCommand`] action and every click as an
//! [`Invocation`], and both end in `Shell::run`, the one dispatch that checks
//! the rule first. The unit tests then check that its id and chords are unique.
//!
//! # Chords
//!
//! Chords are written once, platform-neutral: `mod` is Ctrl on Windows and
//! Linux and Cmd on macOS, as in the reference application. A command may list
//! a different set for macOS. The first chord is the one shown in hints.

use crate::navigation::ViewportMode;
use crate::navigation::{
    ActivityFilter as Filter, DeliverableFilter, DockTab, InspectorTab, Item, ListKind,
    VerdictList, VerdictOn,
};
use gpui_kit::{
    Action, App, KeyBinding, KeyBindingContextPredicate, OperatingSystem, SharedString, Window,
};
use serde::Serialize;
use std::fmt;
use std::rc::Rc;
use ui::gallery::Section;
use ui::{Button, IconButton, ListRow, Pill, Segmented, Select, Tile};

/// The key context of the sidebar open over the detail (F-037).
pub const FLOATING_SIDEBAR_CONTEXT: &str = "FloatingSidebar";
/// The key context of the board: its image and its thumbnails.
pub const BOARD_CONTEXT: &str = "Board";
/// The key context of a list the keyboard walks (`crate::shell::lists`).
pub const LIST_CONTEXT: &str = "List";
/// The key context of a blind pair on the board (`crate::shell::pair`).
pub const PAIR_CONTEXT: &str = "Pair";
/// The key context around a text field: it keeps the chords it edits with
/// (Ctrl+Z is its own Undo), which a command of [`Scope::OutsideText`] leaves
/// to it. Every text field of the window sits in one.
pub const TEXT_CONTEXT: &str = "TextEntry";

/// Where a command's chords apply.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum Scope {
    /// Anywhere in the window except a terminal, which keeps its keys.
    Window,
    /// Anywhere in the window except a terminal or a text field, which keep
    /// their keys: the scene's Undo and Redo, whose chords are a field's.
    OutsideText,
    /// While the sidebar open over the detail holds the keyboard.
    FloatingSidebar,
    /// While the keyboard is on the board.
    Board,
    /// While the keyboard is in a list.
    List,
    /// While the keyboard is on a blind pair.
    Pair,
}

impl Scope {
    /// The key context predicate GPUI matches the chords against.
    pub fn predicate(self) -> &'static str {
        match self {
            Self::Window => "!Terminal",
            Self::OutsideText => "!Terminal && !TextEntry",
            Self::FloatingSidebar => FLOATING_SIDEBAR_CONTEXT,
            Self::Board => BOARD_CONTEXT,
            Self::List => LIST_CONTEXT,
            Self::Pair => PAIR_CONTEXT,
        }
    }
}

/// Where a command is offered to the person.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum Surface {
    /// The application menu.
    Menu,
    /// The command palette and the Help sheet.
    Palette,
    /// The tooltip of the control that runs it, with its chord.
    Tooltip,
}

/// What an argument holds. Hideout's panes, chats, tabs and directories
/// come with the commands that take them.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum Kind {
    /// Any text, such as a gallery section or an appearance.
    Text,
}

/// One argument a command takes.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
pub struct Param {
    pub name: &'static str,
    pub kind: Kind,
    pub required: bool,
    /// What the argument is, and its default when it is optional.
    pub about: &'static str,
}

/// A [`Param`] written as a struct literal, so a list of them is a constant
/// the table can borrow for the whole program.
macro_rules! param {
    ($name:expr, $kind:expr, $required:expr, $about:expr $(,)?) => {
        Param {
            name: $name,
            kind: $kind,
            required: $required,
            about: $about,
        }
    };
}

/// The list a list command walks.
const LIST_PARAM: Param = param!(
    "list",
    Kind::Text,
    false,
    "tree or feed; the list holding the keyboard when omitted",
);

/// The Outliner's group a command folds or unfolds.
/// Why one side of a blind pair reads better, or why neither does.
const PAIR_NOTE: Param = param!("note", Kind::Text, false, "why, in your words");

const OUTLINER_GROUP: Param = param!(
    "group",
    Kind::Text,
    true,
    "buildings, trees, hedges, water, relief, paths, effects or other",
);

/// Chords in neutral notation: modifiers `mod`, `ctrl`, `alt`, `shift`,
/// `cmd`, joined by `-` and followed by the key, such as `mod-shift-\`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
pub struct Keys {
    pub all: &'static [&'static str],
    /// The chords on macOS, when they differ.
    pub mac: Option<&'static [&'static str]>,
}

impl Keys {
    const NONE: Self = Self {
        all: &[],
        mac: None,
    };

    const fn of(all: &'static [&'static str]) -> Self {
        Self { all, mac: None }
    }

    /// The chords that apply on a platform.
    pub fn on(self, platform: Platform) -> &'static [&'static str] {
        match (platform, self.mac) {
            (Platform::Mac, Some(mac)) => mac,
            _ => self.all,
        }
    }
}

/// Everything the table says about one command.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
pub struct Spec {
    pub id: &'static str,
    pub title: &'static str,
    pub keys: Keys,
    pub scope: Scope,
    pub params: &'static [Param],
    pub surfaces: &'static [Surface],
}

/// Every command of the window.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Command {
    SidebarResetWidth,
    SidebarToggle,
    SidebarClose,
    ProjectSwitch,
    SearchOpen,
    TreeOpen,
    TreePlaces,
    TreeFold,
    DeliverablesOpen,
    DeliverablesFilter,
    DeliverablesSelect,
    DeliverableStation,
    DeliverableJudge,
    DeliverablePlay,
    VerdictScope,
    VerdictGive,
    VerdictsShow,
    MapLayer,
    MapGo,
    PairStart,
    PairLeft,
    PairRight,
    PairEqual,
    PairStop,
    SceneUndo,
    SceneRedo,
    RenderStart,
    WalkStart,
    JobStop,
    StyleChoose,
    ViewportBoard,
    ViewportLive,
    ViewportMap,
    LivePlay,
    LiveStop,
    LivePause,
    LiveSpeed,
    LiveMeasure,
    InspectorTab,
    OutlinerSelect,
    OutlinerClear,
    OutlinerFilter,
    OutlinerFold,
    OutlinerMore,
    EntityFrame,
    EntityIsolate,
    EntityRevert,
    EntitySet,
    DockTab,
    DockToggle,
    DockResetHeight,
    ChangesDisclose,
    ChangeDiff,
    ChangeRevert,
    DockWalks,
    DockLog,
    GalleryOpen,
    GalleryClose,
    GallerySection,
    AppearanceSet,
    SettingsOpen,
    BoardNextView,
    BoardPreviousView,
    BoardNextLight,
    BoardPreviousLight,
    BoardShow,
    BoardRun,
    ActivityFilter,
    ActivityOpen,
    ListNext,
    ListPrevious,
    ListFirst,
    ListLast,
    ServiceReconnect,
}

use Surface::{Menu, Palette, Tooltip};

impl Command {
    pub const ALL: &[Command] = &[
        Self::SidebarResetWidth,
        Self::SidebarToggle,
        Self::SidebarClose,
        Self::ProjectSwitch,
        Self::SearchOpen,
        Self::TreeOpen,
        Self::TreePlaces,
        Self::TreeFold,
        Self::DeliverablesOpen,
        Self::DeliverablesFilter,
        Self::DeliverablesSelect,
        Self::DeliverableStation,
        Self::DeliverableJudge,
        Self::DeliverablePlay,
        Self::VerdictScope,
        Self::VerdictGive,
        Self::VerdictsShow,
        Self::MapLayer,
        Self::MapGo,
        Self::PairStart,
        Self::PairLeft,
        Self::PairRight,
        Self::PairEqual,
        Self::PairStop,
        Self::SceneUndo,
        Self::SceneRedo,
        Self::RenderStart,
        Self::WalkStart,
        Self::JobStop,
        Self::StyleChoose,
        Self::ViewportBoard,
        Self::ViewportLive,
        Self::ViewportMap,
        Self::LivePlay,
        Self::LiveStop,
        Self::LivePause,
        Self::LiveSpeed,
        Self::LiveMeasure,
        Self::InspectorTab,
        Self::OutlinerSelect,
        Self::OutlinerClear,
        Self::OutlinerFilter,
        Self::OutlinerFold,
        Self::OutlinerMore,
        Self::EntityFrame,
        Self::EntityIsolate,
        Self::EntityRevert,
        Self::EntitySet,
        Self::DockTab,
        Self::DockToggle,
        Self::DockResetHeight,
        Self::ChangesDisclose,
        Self::ChangeDiff,
        Self::ChangeRevert,
        Self::DockWalks,
        Self::DockLog,
        Self::GalleryOpen,
        Self::GalleryClose,
        Self::GallerySection,
        Self::AppearanceSet,
        Self::SettingsOpen,
        Self::BoardNextView,
        Self::BoardPreviousView,
        Self::BoardNextLight,
        Self::BoardPreviousLight,
        Self::BoardShow,
        Self::BoardRun,
        Self::ActivityFilter,
        Self::ActivityOpen,
        Self::ListNext,
        Self::ListPrevious,
        Self::ListFirst,
        Self::ListLast,
        Self::ServiceReconnect,
    ];

    pub fn spec(self) -> Spec {
        let spec = |id, title, keys, scope, params, surfaces| Spec {
            id,
            title,
            keys,
            scope,
            params,
            surfaces,
        };
        use Command::*;
        use Scope::{Board, FloatingSidebar, List, OutsideText, Pair, Window};
        match self {
            SidebarResetWidth => spec(
                "sidebar.reset_width",
                "Reset sidebar width",
                Keys::NONE,
                Window,
                &[],
                &[Palette],
            ),
            // The reference's View menu item (SH-20). Its chord, Mod+Alt+S,
            // stays on macOS; off the Mac, Ctrl+Alt is AltGr on layouts
            // such as United States-International, where Ctrl+Alt+S types
            // "ß" in a text field (Hideout's task-306), so the chord is Ctrl+B.
            SidebarToggle => spec(
                "sidebar.toggle",
                "Toggle sidebar",
                Keys {
                    all: &["mod-b"],
                    mac: Some(&["mod-alt-s"]),
                },
                Window,
                &[],
                &[Menu, Palette, Tooltip],
            ),
            // Escape puts away the sidebar open over the detail on a narrow
            // window (F-037); the toggle's entry stands for it in the palette.
            SidebarClose => spec(
                "sidebar.close",
                "Close the sidebar over the detail",
                Keys::of(&["escape"]),
                FloatingSidebar,
                &[],
                &[],
            ),
            // The project's name in the sidebar's header opens the switcher.
            ProjectSwitch => spec(
                "project.switch",
                "Switch project",
                Keys::NONE,
                Window,
                &[],
                &[Palette, Tooltip],
            ),
            // The tree's search field (screens.md: "Search (Ctrl+K)").
            SearchOpen => spec(
                "search.open",
                "Search places, entities and changes",
                Keys::of(&["mod-k"]),
                Window,
                &[],
                &[Palette, Tooltip],
            ),
            // A row of the project tree, a card of the overview, an entry of
            // the feed or a verdict: the item opens in the window.
            TreeOpen => spec(
                "tree.open",
                "Open an item of the project",
                Keys::NONE,
                Window,
                &[param!(
                    "item",
                    Kind::Text,
                    true,
                    "overview, deliverables, styles, study:<vignette>, zone:<family>/<name> \
                     or place:<family>/<name>, such as study:v06_moulin_pastorale",
                )],
                &[Palette],
            ),
            TreePlaces => spec(
                "tree.places",
                "Show every place in the tree, or the first ones",
                Keys::NONE,
                Window,
                &[],
                &[Palette],
            ),
            // A group's header, or the disclosure of a zone's folders.
            TreeFold => spec(
                "tree.fold",
                "Fold or unfold a group of the tree",
                Keys::NONE,
                Window,
                &[param!(
                    "group",
                    Kind::Text,
                    true,
                    "zones, places, studies or library; zone-<letter> for the folders of \
                     a zone, such as zone-d",
                )],
                &[Palette],
            ),
            // What the agents handed over (screens.md, "Deliverables").
            DeliverablesOpen => spec(
                "deliverables.open",
                "Deliverables",
                Keys::NONE,
                Window,
                &[],
                &[Palette],
            ),
            DeliverablesFilter => spec(
                "deliverables.filter",
                "Filter the deliverables",
                Keys::NONE,
                Window,
                &[param!("filter", Kind::Text, true, "waiting, kept or all")],
                &[Palette],
            ),
            DeliverablesSelect => spec(
                "deliverables.select",
                "Show a deliverable",
                Keys::NONE,
                Window,
                &[param!(
                    "deliverable",
                    Kind::Text,
                    true,
                    "the deliverable's id, such as 20261218-085339-c-mine",
                )],
                &[],
            ),
            // A thumbnail of the deliverable's stations.
            DeliverableStation => spec(
                "deliverable.station",
                "Show a station before and after",
                Keys::NONE,
                Window,
                &[param!(
                    "station",
                    Kind::Text,
                    true,
                    "the capture's name, such as 02-recette.png",
                )],
                &[],
            ),
            // Keep, Rework and Reject, with the note field's text.
            DeliverableJudge => spec(
                "deliverable.judge",
                "Give your verdict on the deliverable",
                Keys::NONE,
                Window,
                &[
                    param!("choice", Kind::Text, true, "keep, rework or reject"),
                    param!(
                        "note",
                        Kind::Text,
                        false,
                        "a note for the agent; the note field's text by default",
                    ),
                ],
                &[Tooltip],
            ),
            DeliverablePlay => spec(
                "deliverable.play",
                "Play the delivered place in Live",
                Keys::NONE,
                Window,
                &[],
                &[Palette, Tooltip],
            ),
            // The verdict on the render the open study's board shows, in the
            // dock's Verdicts tab (review.png's right column).
            VerdictScope => spec(
                "verdict.scope",
                "Judge the whole run, or this view and light",
                Keys::NONE,
                Window,
                &[param!("scope", Kind::Text, true, "run or view")],
                &[],
            ),
            VerdictGive => spec(
                "verdict.give",
                "Give your verdict on the render",
                Keys::NONE,
                Window,
                &[
                    param!("choice", Kind::Text, true, "keep, rework or reject"),
                    param!(
                        "note",
                        Kind::Text,
                        false,
                        "what should change, in your words; the note field's text by default",
                    ),
                ],
                &[Tooltip],
            ),
            // The Verdicts tab lists the verdicts or the answers on pairs.
            VerdictsShow => spec(
                "verdicts.show",
                "List the verdicts or the blind pairs",
                Keys::NONE,
                Window,
                &[param!("list", Kind::Text, true, "verdicts or pairs")],
                &[],
            ),
            // The Map's layers: the entities, the views' cones, a 10 m grid.
            MapLayer => spec(
                "map.layer",
                "Show or hide a layer of the Map",
                Keys::NONE,
                Window,
                &[param!(
                    "layer",
                    Kind::Text,
                    true,
                    "entities, views, route or grid"
                )],
                &[Palette],
            ),
            // The running game's walker put on a place of the zone the Map
            // shows, through the game's remote (`POST /teleport`).
            MapGo => spec(
                "map.go",
                "Put the walker on the picked place",
                Keys::NONE,
                Window,
                &[param!(
                    "place",
                    Kind::Text,
                    false,
                    "a place of the zone by its id, such as recette; without it, the place picked on \
                     the Map"
                )],
                &[Palette, Tooltip],
            ),
            // Blind pairs: the board shows one view of the open study under
            // two runs or lights, sides drawn at random, until the person
            // chooses (review.png); Left, Right and Down answer, Escape
            // returns to the render.
            PairStart => spec(
                "pair.start",
                "Judge blind pairs on this study",
                Keys::NONE,
                Window,
                &[],
                &[Palette, Tooltip],
            ),
            PairLeft => spec(
                "pair.left",
                "Left is better",
                Keys::of(&["left"]),
                Pair,
                &[PAIR_NOTE],
                &[Palette, Tooltip],
            ),
            PairRight => spec(
                "pair.right",
                "Right is better",
                Keys::of(&["right"]),
                Pair,
                &[PAIR_NOTE],
                &[Palette, Tooltip],
            ),
            PairEqual => spec(
                "pair.equal",
                "Can't tell them apart",
                Keys::of(&["down"]),
                Pair,
                &[PAIR_NOTE],
                &[Palette, Tooltip],
            ),
            PairStop => spec(
                "pair.stop",
                "Back to the board's render",
                Keys::of(&["escape"]),
                Pair,
                &[],
                &[Palette, Tooltip],
            ),
            // The title bar's tools (screens.md, "Layout"). The open study's
            // scene: Undo reverts its latest live edit, by anyone, and Redo
            // the latest undo, as the core finds them (`scene.steps`). A
            // text field keeps its own Undo: its key context is deeper.
            SceneUndo => spec(
                "scene.undo",
                "Undo",
                Keys::of(&["mod-z"]),
                OutsideText,
                &[],
                &[Menu, Palette, Tooltip],
            ),
            SceneRedo => spec(
                "scene.redo",
                "Redo",
                Keys::of(&["mod-shift-z"]),
                OutsideText,
                &[],
                &[Menu, Palette, Tooltip],
            ),
            RenderStart => spec(
                "render.start",
                "Render",
                Keys::NONE,
                Window,
                &[],
                &[Palette, Tooltip],
            ),
            WalkStart => spec(
                "walk.start",
                "Walk",
                Keys::NONE,
                Window,
                &[],
                &[Palette, Tooltip],
            ),
            JobStop => spec(
                "job.stop",
                "Stop",
                Keys::NONE,
                Window,
                &[],
                &[Palette, Tooltip],
            ),
            StyleChoose => spec(
                "style.choose",
                "Choose the scene's style",
                Keys::NONE,
                Window,
                &[param!(
                    "style",
                    Kind::Text,
                    true,
                    "the style's name, such as doux_fleurs"
                )],
                &[Palette, Tooltip],
            ),
            // The viewport's modes, Mod+1 onwards in the switch's order.
            ViewportBoard => spec(
                "viewport.board",
                "Board",
                Keys::of(&["mod-1"]),
                Window,
                &[],
                &[Menu, Palette, Tooltip],
            ),
            ViewportLive => spec(
                "viewport.live",
                "Live",
                Keys::of(&["mod-2"]),
                Window,
                &[],
                &[Menu, Palette, Tooltip],
            ),
            ViewportMap => spec(
                "viewport.map",
                "Map",
                Keys::of(&["mod-3"]),
                Window,
                &[],
                &[Menu, Palette, Tooltip],
            ),
            // Live: the open zone or place running in Godot in the viewport.
            LivePlay => spec(
                "live.play",
                "Play the place in Live",
                Keys::NONE,
                Window,
                &[],
                &[Palette, Tooltip],
            ),
            LiveStop => spec(
                "live.stop",
                "Stop the game",
                Keys::NONE,
                Window,
                &[],
                &[Palette, Tooltip],
            ),
            // Through the game's remote (`live::remote`).
            LivePause => spec(
                "live.pause",
                "Pause or resume the game",
                Keys::NONE,
                Window,
                &[param!(
                    "paused",
                    Kind::Text,
                    false,
                    "true or false; without it, pause toggles"
                )],
                &[Palette, Tooltip],
            ),
            LiveSpeed => spec(
                "live.speed",
                "Set the game clock's speed",
                Keys::NONE,
                Window,
                &[param!(
                    "scale",
                    Kind::Text,
                    true,
                    "0.25, 0.5, 1 or 2, the game clock against real time"
                )],
                &[Palette],
            ),
            LiveMeasure => spec(
                "live.measure",
                "Measure the frame's cost",
                Keys::NONE,
                Window,
                &[],
                &[Palette, Tooltip],
            ),
            InspectorTab => spec(
                "inspector.tab",
                "Show a tab of the inspector",
                Keys::NONE,
                Window,
                &[param!("tab", Kind::Text, true, "details, style or place")],
                &[Palette],
            ),
            OutlinerSelect => spec(
                "outliner.select",
                "Select an entity",
                Keys::NONE,
                Window,
                &[param!(
                    "entity",
                    Kind::Text,
                    true,
                    "the entity's id in the open scene, such as noyer",
                )],
                &[],
            ),
            // Nothing selected: the Inspector asks for an entity again. A
            // click on bare ground in the Map runs it.
            OutlinerClear => spec(
                "outliner.clear",
                "Clear the selection",
                Keys::NONE,
                Window,
                &[],
                &[Palette],
            ),
            // The Outliner's search field.
            OutlinerFilter => spec(
                "outliner.filter",
                "Search the entities",
                Keys::NONE,
                Window,
                &[param!(
                    "text",
                    Kind::Text,
                    false,
                    "what an entity's name or id holds; every entity when omitted",
                )],
                &[],
            ),
            OutlinerFold => spec(
                "outliner.fold",
                "Fold or unfold a group of the Outliner",
                Keys::NONE,
                Window,
                &[OUTLINER_GROUP],
                &[Palette],
            ),
            OutlinerMore => spec(
                "outliner.more",
                "Show every entity of a group, or the first ones",
                Keys::NONE,
                Window,
                &[OUTLINER_GROUP],
                &[],
            ),
            // The Details tab's buttons.
            EntityFrame => spec(
                "entity.frame",
                "Frame in board",
                Keys::NONE,
                Window,
                &[],
                &[Palette, Tooltip],
            ),
            EntityIsolate => spec(
                "entity.isolate",
                "Isolate",
                Keys::NONE,
                Window,
                &[],
                &[Palette, Tooltip],
            ),
            EntityRevert => spec(
                "entity.revert",
                "Revert the entity's last change",
                Keys::NONE,
                Window,
                &[],
                &[Palette, Tooltip],
            ),
            // A field of the Details tab runs it on Enter.
            EntitySet => spec(
                "entity.set",
                "Set a parameter of the selected entity",
                Keys::NONE,
                Window,
                &[
                    param!(
                        "key",
                        Kind::Text,
                        true,
                        "the parameter's key as the core names it, such as h or at"
                    ),
                    param!(
                        "value",
                        Kind::Text,
                        true,
                        "its value in JSON, such as 12, [6, 36] or \"pierre\""
                    ),
                ],
                &[Palette],
            ),
            DockTab => spec(
                "dock.tab",
                "Show a tab of the dock",
                Keys::NONE,
                Window,
                &[param!(
                    "tab",
                    Kind::Text,
                    true,
                    "activity, changes, runs, jobs, verdicts or cost",
                )],
                &[Palette],
            ),
            DockToggle => spec(
                "dock.toggle",
                "Toggle the dock",
                Keys::of(&["mod-j"]),
                Window,
                &[],
                &[Menu, Palette, Tooltip],
            ),
            DockResetHeight => spec(
                "dock.reset_height",
                "Reset the dock's height",
                Keys::NONE,
                Window,
                &[],
                &[Palette],
            ),
            ChangesDisclose => spec(
                "changes.disclose",
                "Show or hide a change's operations",
                Keys::NONE,
                Window,
                &[param!(
                    "change",
                    Kind::Text,
                    true,
                    "the change's id in the open scene, such as c6",
                )],
                &[],
            ),
            // A change's buttons, in Activity and Changes.
            ChangeDiff => spec(
                "change.diff",
                "Diff",
                Keys::NONE,
                Window,
                &[
                    param!(
                        "change",
                        Kind::Text,
                        true,
                        "the change's id, such as c6, or its revision",
                    ),
                    param!(
                        "scene",
                        Kind::Text,
                        false,
                        "the data scene, by name; the open study's by default",
                    ),
                ],
                &[Tooltip],
            ),
            ChangeRevert => spec(
                "change.revert",
                "Revert a change",
                Keys::NONE,
                Window,
                &[
                    param!(
                        "change",
                        Kind::Text,
                        true,
                        "the change's id, such as c6, or its revision",
                    ),
                    param!(
                        "scene",
                        Kind::Text,
                        false,
                        "the data scene, by name; the open study's by default",
                    ),
                ],
                &[Tooltip],
            ),
            // The dock's tabs whose data is not served yet.
            DockWalks => spec(
                "dock.walks",
                "Walks",
                Keys::NONE,
                Window,
                &[],
                &[Palette, Tooltip],
            ),
            DockLog => spec(
                "dock.log",
                "Log",
                Keys::NONE,
                Window,
                &[],
                &[Palette, Tooltip],
            ),
            GalleryOpen => spec(
                "gallery.open",
                "Open the component gallery",
                Keys::NONE,
                Window,
                &[],
                &[Palette],
            ),
            GalleryClose => spec(
                "gallery.close",
                "Close the component gallery",
                Keys::NONE,
                Window,
                &[],
                &[Palette],
            ),
            GallerySection => spec(
                "gallery.section",
                "Show a section of the gallery",
                Keys::NONE,
                Window,
                &[param!(
                    "section",
                    Kind::Text,
                    true,
                    "the section's key, such as buttons or text_field",
                )],
                &[],
            ),
            // The person's choice of scheme (SKN-01, SET-43): the palette
            // offers each value, and `window.scheme` takes the same path.
            AppearanceSet => spec(
                "appearance.set",
                "Appearance",
                Keys::NONE,
                Window,
                &[param!(
                    "appearance",
                    Kind::Text,
                    true,
                    "system (follow the operating system), light or dark",
                )],
                &[Palette],
            ),
            // The sidebar header's gear (F-059, SH-12) and the chord the
            // settings window will answer (F-168).
            SettingsOpen => spec(
                "settings.open",
                "Settings",
                Keys::of(&["mod-,"]),
                Window,
                &[],
                &[Menu, Palette, Tooltip],
            ),
            // The web Atelier's keys: Left and Right change the view, Up
            // and Down the light, and both wrap around.
            BoardNextView => spec(
                "board.next_view",
                "Next view",
                Keys::of(&["right"]),
                Board,
                &[],
                &[Palette],
            ),
            BoardPreviousView => spec(
                "board.previous_view",
                "Previous view",
                Keys::of(&["left"]),
                Board,
                &[],
                &[Palette],
            ),
            BoardNextLight => spec(
                "board.next_light",
                "Next light",
                Keys::of(&["down"]),
                Board,
                &[],
                &[Palette],
            ),
            BoardPreviousLight => spec(
                "board.previous_light",
                "Previous light",
                Keys::of(&["up"]),
                Board,
                &[],
                &[Palette],
            ),
            // A thumbnail, or the view and light pickers.
            BoardShow => spec(
                "board.show",
                "Show an image of the run",
                Keys::NONE,
                Window,
                &[
                    param!(
                        "light",
                        Kind::Text,
                        true,
                        "the light, such as matin-de-brume"
                    ),
                    param!("view", Kind::Text, true, "the view, such as arrivee"),
                ],
                &[],
            ),
            // The run picker and the Runs tab.
            BoardRun => spec(
                "board.run",
                "Show a run",
                Keys::NONE,
                Window,
                &[param!(
                    "run",
                    Kind::Text,
                    true,
                    "the run's name, such as 20261217-031606-946",
                )],
                &[Palette],
            ),
            ActivityFilter => spec(
                "activity.filter",
                "Filter the activity",
                Keys::NONE,
                Window,
                &[param!(
                    "filter",
                    Kind::Text,
                    true,
                    "all, changes, renders, styles or failures",
                )],
                &[Palette],
            ),
            ActivityOpen => spec(
                "activity.open",
                "Open the study of an activity entry",
                Keys::NONE,
                Window,
                &[param!(
                    "entry",
                    Kind::Text,
                    true,
                    "the entry's number in the feed"
                )],
                &[],
            ),
            // Hideout's list keys (F-052): from the row that holds the
            // keyboard, they stop at the ends.
            ListNext => spec(
                "list.next",
                "Next row",
                Keys::of(&["down"]),
                List,
                &[LIST_PARAM],
                &[],
            ),
            ListPrevious => spec(
                "list.previous",
                "Previous row",
                Keys::of(&["up"]),
                List,
                &[LIST_PARAM],
                &[],
            ),
            ListFirst => spec(
                "list.first",
                "First row",
                Keys::of(&["home"]),
                List,
                &[LIST_PARAM],
                &[],
            ),
            ListLast => spec(
                "list.last",
                "Last row",
                Keys::of(&["end"]),
                List,
                &[LIST_PARAM],
                &[],
            ),
            // Try again, where a view says the service does not answer.
            ServiceReconnect => spec(
                "service.reconnect",
                "Look for the service again",
                Keys::NONE,
                Window,
                &[],
                &[Palette],
            ),
        }
    }

    /// Whether the command runs while the component gallery covers the
    /// window. The gallery takes the whole window, so the others wait; the
    /// scheme belongs to the whole application, and the gallery is where
    /// both schemes are reviewed.
    pub fn in_gallery(self) -> bool {
        matches!(
            self,
            Self::GalleryOpen | Self::GalleryClose | Self::GallerySection | Self::AppearanceSet
        )
    }

    /// Why a command that is not built yet never runs, or `None` for a
    /// command that runs when its rule allows it. Its control stays on
    /// screen, disabled, with this reason in its tooltip.
    pub fn not_built(self) -> Option<&'static str> {
        Some(match self {
            Self::SearchOpen => "Search is not built yet: it comes with the command palette.",

            Self::WalkStart => "Walking a place comes with Live, in slice 7.",
            Self::JobStop => {
                "Stopping a job needs write access to the core, which arrives in slice 9."
            }

            Self::ProjectSwitch => {
                "One project is open: switching comes once the service lists a second one."
            }
            Self::EntityFrame => {
                "Framing an entity needs where it sits in each render, which the service does \
                 not serve yet."
            }
            Self::EntityIsolate => "Isolating an entity comes with Live, in slice 7.",
            Self::DockWalks => {
                "Walks are not served yet: the core records no walk before Live, in slice 7."
            }
            Self::DockLog => "The service's log is not served yet.",
            _ => return None,
        })
    }

    pub fn id(self) -> &'static str {
        self.spec().id
    }

    pub fn from_id(id: &str) -> Option<Self> {
        Self::ALL.iter().copied().find(|command| command.id() == id)
    }

    /// The chord shown for the command, such as `Ctrl+B` or `⌘,`.
    pub fn hint(self, platform: Platform) -> Option<String> {
        let chord = self.spec().keys.on(platform).first()?;
        Some(
            Chord::parse(chord)
                .expect("the table's chords parse")
                .hint(platform),
        )
    }
}

/// The keyboard conventions to follow.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Platform {
    Mac,
    Windows,
    Linux,
}

impl Platform {
    pub fn of(os: OperatingSystem) -> Self {
        match os {
            OperatingSystem::Mac | OperatingSystem::Ios => Self::Mac,
            OperatingSystem::Windows => Self::Windows,
            _ => Self::Linux,
        }
    }

    pub fn current(cx: &App) -> Self {
        Self::of(cx.platform_info().os)
    }
}

/// One chord, parsed from the neutral notation.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct Chord {
    /// The platform's main modifier: Ctrl, or Cmd on macOS.
    pub primary: bool,
    pub control: bool,
    pub alt: bool,
    pub shift: bool,
    pub command: bool,
    pub key: &'static str,
}

impl Chord {
    pub fn parse(source: &'static str) -> Result<Self, String> {
        // The key itself may be `-`, as in `mod--`.
        let (modifiers, key) = match source.strip_suffix("--") {
            Some(rest) => (rest, "-"),
            None => match source.rsplit_once('-') {
                Some((modifiers, key)) => (modifiers, key),
                None => ("", source),
            },
        };
        if key.is_empty() {
            return Err(format!("chord `{source}` has no key"));
        }
        let mut chord = Self {
            key,
            ..Self::default()
        };
        for modifier in modifiers.split('-').filter(|part| !part.is_empty()) {
            let flag = match modifier {
                "mod" => &mut chord.primary,
                "ctrl" => &mut chord.control,
                "alt" => &mut chord.alt,
                "shift" => &mut chord.shift,
                "cmd" => &mut chord.command,
                other => {
                    return Err(format!(
                        "chord `{source}` has an unknown modifier `{other}`"
                    ));
                }
            };
            *flag = true;
        }
        Ok(chord)
    }

    /// The modifiers held on a platform, once `mod` is resolved:
    /// control, alt, shift, command.
    fn held(self, platform: Platform) -> (bool, bool, bool, bool) {
        let mac = platform == Platform::Mac;
        (
            self.control || (self.primary && !mac),
            self.alt,
            self.shift,
            self.command || (self.primary && mac),
        )
    }

    /// The chord in GPUI's keystroke syntax, such as `ctrl-shift-\`.
    pub fn binding(self, platform: Platform) -> String {
        let (control, alt, shift, command) = self.held(platform);
        let mut binding = String::new();
        for (held, name) in [
            (control, "ctrl-"),
            (alt, "alt-"),
            (shift, "shift-"),
            (command, "cmd-"),
        ] {
            if held {
                binding.push_str(name);
            }
        }
        binding.push_str(self.key);
        binding
    }

    /// The chord as a person reads it: `Ctrl+Shift+\` off the Mac, and the
    /// Apple glyphs in their fixed order on it, such as `⇧⌘\`.
    pub fn hint(self, platform: Platform) -> String {
        let (control, alt, shift, command) = self.held(platform);
        if platform == Platform::Mac {
            let mut hint = String::new();
            for (held, glyph) in [(control, '⌃'), (alt, '⌥'), (shift, '⇧'), (command, '⌘')]
            {
                if held {
                    hint.push(glyph);
                }
            }
            hint.push_str(&key_name(self.key, true));
            hint
        } else {
            let mut parts: Vec<String> = Vec::new();
            for (held, name) in [(control, "Ctrl"), (alt, "Alt"), (shift, "Shift")] {
                if held {
                    parts.push(name.into());
                }
            }
            if command {
                parts.push(
                    if platform == Platform::Windows {
                        "Win"
                    } else {
                        "Super"
                    }
                    .into(),
                );
            }
            parts.push(key_name(self.key, false));
            parts.join("+")
        }
    }
}

fn key_name(key: &str, mac: bool) -> String {
    let named = match (key, mac) {
        ("enter", false) => "Enter",
        ("enter", true) => "↩",
        ("escape", false) => "Esc",
        ("escape", true) => "⎋",
        ("up", false) => "Up",
        ("up", true) => "↑",
        ("down", false) => "Down",
        ("down", true) => "↓",
        ("left", false) => "Left",
        ("left", true) => "←",
        ("right", false) => "Right",
        ("right", true) => "→",
        ("tab", false) => "Tab",
        ("tab", true) => "⇥",
        ("backspace", false) => "Backspace",
        ("backspace", true) => "⌫",
        ("delete", false) => "Delete",
        ("delete", true) => "⌦",
        ("space", _) => "Space",
        ("home", false) => "Home",
        ("home", true) => "↖",
        ("end", false) => "End",
        ("end", true) => "↘",
        _ => return key.to_uppercase(),
    };
    named.to_string()
}

/// The GPUI action every chord runs: the command it is bound to, with no
/// arguments, so the window fills them in from where the focus is.
#[derive(Clone, Debug, PartialEq, Action)]
#[action(namespace = command, no_json)]
pub struct RunCommand(pub Command);

/// Binds every chord of the table, for the platform the application runs on.
pub fn bind_keys(cx: &mut App) {
    let bindings = bindings(Platform::current(cx), cx);
    cx.bind_keys(bindings);
}

fn bindings(platform: Platform, cx: &App) -> Vec<KeyBinding> {
    let mut bindings = Vec::new();
    for &command in Command::ALL {
        let spec = command.spec();
        let predicate = Rc::new(
            KeyBindingContextPredicate::parse(spec.scope.predicate())
                .expect("the table's key contexts parse"),
        );
        for chord in spec.keys.on(platform) {
            let chord = Chord::parse(chord).expect("the table's chords parse");
            let binding = KeyBinding::load(
                &chord.binding(platform),
                Box::new(RunCommand(command)),
                Some(predicate.clone()),
                false,
                None,
                cx,
            )
            .expect("the table's chords are valid keystrokes");
            bindings.push(binding);
        }
    }
    bindings
}

/// The chord hint of a command on the platform the application runs on.
pub fn hint(command: Command, cx: &App) -> Option<SharedString> {
    command.hint(Platform::current(cx)).map(Into::into)
}

/// How a view runs a command: through the window's one dispatch.
pub type Dispatch = Rc<dyn Fn(Invocation, &mut Window, &mut App)>;

/// Marks a control with the command it runs: its automation node records the
/// command id, and an icon button's tooltip shows the chord from the table.
pub trait Runs: Sized {
    fn runs(self, command: Command, cx: &App) -> Self;
}

impl Runs for IconButton {
    fn runs(self, command: Command, cx: &App) -> Self {
        self.command(command.id()).shortcut(hint(command, cx))
    }
}

impl Runs for Button {
    fn runs(self, command: Command, _: &App) -> Self {
        self.command(command.id())
    }
}

impl Runs for ListRow {
    fn runs(self, command: Command, _: &App) -> Self {
        self.command(command.id())
    }
}

impl Runs for Segmented {
    fn runs(self, command: Command, _: &App) -> Self {
        self.command(command.id())
    }
}

impl Runs for Select {
    fn runs(self, command: Command, _: &App) -> Self {
        self.command(command.id())
    }
}

impl Runs for Pill {
    fn runs(self, command: Command, _: &App) -> Self {
        self.command(command.id())
    }
}

impl Runs for Tile {
    fn runs(self, command: Command, _: &App) -> Self {
        self.command(command.id())
    }
}

/// A value given for an argument.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Value {
    Text(String),
}

/// A command with its arguments, ready to run.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Invocation {
    pub command: Command,
    args: Vec<(&'static str, Value)>,
}

impl Invocation {
    pub fn new(command: Command) -> Self {
        Self {
            command,
            args: Vec::new(),
        }
    }

    fn with(mut self, name: &'static str, value: Value) -> Self {
        self.args.retain(|(existing, _)| *existing != name);
        self.args.push((name, value));
        self
    }

    pub fn text(self, name: &'static str, text: impl Into<String>) -> Self {
        self.with(name, Value::Text(text.into()))
    }

    fn get(&self, name: &str) -> Option<&Value> {
        self.args
            .iter()
            .find(|(existing, _)| *existing == name)
            .map(|(_, value)| value)
    }

    pub fn text_arg(&self, name: &str) -> Option<&str> {
        match self.get(name) {
            Some(Value::Text(text)) => Some(text),
            None => None,
        }
    }

    /// The arguments as [`Invocation::parse`] reads them back.
    pub fn args_json(&self) -> serde_json::Map<String, serde_json::Value> {
        self.args
            .iter()
            .map(|(name, value)| {
                let value = match value {
                    Value::Text(text) => text.as_str().into(),
                };
                (name.to_string(), value)
            })
            .collect()
    }

    /// Reads a command and its arguments as the control server receives
    /// them: an id, and an object of argument names to strings or numbers.
    pub fn parse(
        id: &str,
        args: &serde_json::Map<String, serde_json::Value>,
    ) -> Result<Self, Refusal> {
        let command = Command::from_id(id).ok_or_else(|| Refusal::Unknown(id.to_string()))?;
        let spec = command.spec();
        let mut invocation = Self::new(command);
        for (name, raw) in args {
            let param = spec
                .params
                .iter()
                .find(|param| param.name == name)
                .ok_or_else(|| Refusal::Arguments(format!("`{id}` takes no argument `{name}`")))?;
            let text = match raw {
                serde_json::Value::String(text) => text.trim().to_string(),
                serde_json::Value::Number(number) => number.to_string(),
                _ => {
                    return Err(Refusal::Arguments(format!(
                        "argument `{name}` must be a string or a number"
                    )));
                }
            };
            if text.is_empty() {
                return Err(Refusal::Arguments(format!("argument `{name}` is empty")));
            }
            let value = match param.kind {
                Kind::Text => Value::Text(text),
            };
            invocation = invocation.with(param.name, value);
        }
        if let Some(missing) = spec
            .params
            .iter()
            .find(|param| param.required && invocation.get(param.name).is_none())
        {
            return Err(Refusal::Arguments(format!(
                "`{id}` needs the argument `{}`",
                missing.name
            )));
        }
        Ok(invocation)
    }
}

/// Why a command did not run.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Refusal {
    /// No command has this id.
    Unknown(String),
    /// An argument is missing, unknown or malformed.
    Arguments(String),
    /// The command cannot run in the current state, and why.
    Disabled(&'static str),
}

impl fmt::Display for Refusal {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Unknown(id) => write!(formatter, "no command `{id}`"),
            Self::Arguments(problem) => formatter.write_str(problem),
            Self::Disabled(reason) => formatter.write_str(reason),
        }
    }
}

/// What the rules read: a snapshot of the window's state.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Facts {
    /// The section the component gallery shows, while it covers the window.
    pub gallery: Option<Section>,
    /// The sidebar does not show, or is on its way: collapsed by the person,
    /// or put away by the layout and not opened over the detail (F-036, F-037).
    pub sidebar_collapsed: bool,
    /// The sidebar is open over the detail on a narrow window (F-037).
    pub sidebar_over: bool,
    /// The open item.
    pub item: Item,
    /// The keys of the items the project tree lists.
    pub items: Vec<String>,
    /// The viewport's mode.
    pub mode: ViewportMode,
    /// The board of the open study.
    pub board: Option<BoardFacts>,
    /// The entities of the open scene, by id.
    pub entities: Vec<String>,
    /// The named changes of the open scene, by id.
    pub changes: Vec<String>,
    /// The named changes read of every data scene, as `(scene, [(id,
    /// revision)])`, oldest change first.
    pub histories: Vec<(String, Vec<(String, String)>)>,
    /// Why the application cannot write now, if it cannot: the service is
    /// not found, it does not believe the person, or a write runs.
    pub write_refusal: Option<&'static str>,
    /// The entity selected in the open scene, and its last named change.
    pub selected: Option<String>,
    pub entity_change: Option<String>,
    /// The selected entity's parameters as the core serves them, once read
    /// (empty before, or for an entity it does not serve).
    pub entity_values: Vec<(String, serde_json::Value)>,
    /// The changes the open study's Undo and Redo would revert, by id, once
    /// its scene is read (`None` before, or for an item without one).
    pub steps: Option<(Option<String>, Option<String>)>,
    /// The feed's entries: each one's number and the item a click opens, by
    /// key (a study, or the place a cost measured).
    pub feed: Vec<(u64, Option<String>)>,
    /// The lists drawn now.
    pub lists: Vec<ListKind>,
    /// The list that holds the keyboard.
    pub list: Option<ListKind>,
    /// The groups of the tree that fold now, by key (`tree.fold`).
    pub tree_groups: Vec<String>,
    /// The Outliner's groups in the open scene, by key, with their count of
    /// entities.
    pub outliner_groups: Vec<(String, usize)>,
    /// Why the open item cannot be played in Live now, if it cannot.
    pub live_refusal: Option<&'static str>,
    /// A game runs, shown or hidden.
    pub live_running: bool,
    /// The running game serves its remote.
    pub live_remote: bool,
    /// The game measures its frame's cost.
    pub live_measuring: bool,
    /// The places of the zone the Map shows that the walker can be put
    /// on, by id, while that zone's game runs; and the one picked there.
    pub map_places: Vec<String>,
    pub map_picked: Option<String>,
    /// The deliverables read, newest first.
    pub deliverables: Vec<DeliverableFacts>,
    /// The deliverable the Deliverables page shows, by id.
    pub deliverable: Option<String>,
    /// What a verdict on the render judges: the run, or the view and light.
    pub verdict_on: VerdictOn,
    /// The blind pairs open on a study, if any.
    pub pairing: Option<PairFacts>,
    /// The studies with a render waiting or under way in the core's queue.
    pub rendering: Vec<String>,
    /// The open study's scene once read: its revision and the style it is
    /// drawn in (`jeu` until a change gives it another).
    pub scene_style: Option<(String, String)>,
    /// The styles the core knows, by name.
    pub styles: Vec<String>,
}

/// What the rules read of the blind pairs open on a study.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct PairFacts {
    pub name: String,
    /// A pair shows: drawn, with two sides.
    pub shown: bool,
}

/// What the rules read of one deliverable.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct DeliverableFacts {
    pub id: String,
    /// Its captures, by name.
    pub stations: Vec<String>,
    /// The item its place opens, by key, when the tree lists it.
    pub place: Option<String>,
}

/// What the rules read of the open study's board.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct BoardFacts {
    pub name: String,
    /// The viewport shows the board.
    pub shown: bool,
    /// Its runs, newest first.
    pub runs: Vec<String>,
    /// The lights and views of the run it shows, once read.
    pub lights: Vec<String>,
    pub views: Vec<String>,
}

/// Whether two values are one parameter's same value: numbers by their
/// value (12 and 12.0 are one), arrays element by element.
pub fn same_value(a: &serde_json::Value, b: &serde_json::Value) -> bool {
    use serde_json::Value;
    match (a, b) {
        (Value::Number(a), Value::Number(b)) => match (a.as_f64(), b.as_f64()) {
            (Some(a), Some(b)) => (a - b).abs() < 1e-9,
            _ => a == b,
        },
        (Value::Array(a), Value::Array(b)) => {
            a.len() == b.len() && a.iter().zip(b).all(|(a, b)| same_value(a, b))
        }
        _ => a == b,
    }
}

impl Invocation {
    /// The value `entity.set` gives, read as JSON.
    pub fn value_arg(&self) -> Option<serde_json::Value> {
        serde_json::from_str(self.text_arg("value")?).ok()
    }

    /// The item the invocation names.
    pub fn item_arg(&self) -> Option<Item> {
        self.text_arg("item").and_then(Item::parse)
    }

    pub fn dock_tab_arg(&self) -> Option<DockTab> {
        self.text_arg("tab").and_then(DockTab::from_key)
    }

    pub fn inspector_tab_arg(&self) -> Option<InspectorTab> {
        self.text_arg("tab").and_then(InspectorTab::from_key)
    }

    pub fn filter_arg(&self) -> Option<Filter> {
        self.text_arg("filter").and_then(Filter::from_key)
    }

    pub fn verdict_list_arg(&self) -> Option<VerdictList> {
        self.text_arg("list").and_then(VerdictList::from_key)
    }

    pub fn verdict_on_arg(&self) -> Option<VerdictOn> {
        self.text_arg("scope").and_then(VerdictOn::from_key)
    }

    pub fn deliverable_filter_arg(&self) -> Option<DeliverableFilter> {
        self.text_arg("filter")
            .and_then(DeliverableFilter::from_key)
    }

    /// The verdict the invocation gives: keep, rework or reject.
    pub fn choice_arg(&self) -> Option<service::model::Choice> {
        use service::model::Choice;
        match self.text_arg("choice")? {
            "keep" => Some(Choice::Keep),
            "rework" => Some(Choice::Rework),
            "reject" => Some(Choice::Reject),
            _ => None,
        }
    }

    /// The game clock's speed the invocation names, one the strip offers.
    pub fn speed_arg(&self) -> Option<f32> {
        let scale: f32 = self.text_arg("scale")?.trim().parse().ok()?;
        crate::shell::live::SPEEDS
            .iter()
            .copied()
            .find(|known| (known - scale).abs() < 1e-3)
    }

    /// Pause's argument: `Some(true)`, `Some(false)`, or `None` to toggle.
    pub fn paused_arg(&self) -> Option<bool> {
        self.text_arg("paused").and_then(|text| text.parse().ok())
    }

    /// The feed entry the invocation names, by its number.
    pub fn entry_arg(&self) -> Option<u64> {
        self.text_arg("entry")?.parse().ok()
    }

    /// The list the invocation names, or the one holding the keyboard.
    pub fn list_arg(&self, facts: &Facts) -> Option<ListKind> {
        match self.text_arg("list") {
            Some(key) => ListKind::from_key(key),
            None => facts.list,
        }
    }

    /// The data scene a change command names: `scene`, else the open study.
    pub fn scene_arg<'a>(&'a self, facts: &'a Facts) -> Option<&'a str> {
        self.text_arg("scene").or(match &facts.item {
            Item::Study(name) => Some(name.as_str()),
            _ => None,
        })
    }

    /// The change a change command names, as `(scene, id)`: by its id, or
    /// by a revision, meaning the latest change that made it. Revisions are
    /// cut to different lengths in different places, so either may be the
    /// other's start.
    pub fn change_target(&self, facts: &Facts) -> Option<(String, String)> {
        let scene = self.scene_arg(facts)?;
        let asked = self.text_arg("change")?;
        let (_, history) = facts.histories.iter().find(|(name, _)| name == scene)?;
        let found = history.iter().find(|(id, _)| id == asked).or_else(|| {
            history
                .iter()
                .rev()
                .find(|(_, rev)| rev.starts_with(asked) || asked.starts_with(rev.as_str()))
        })?;
        Some((scene.to_string(), found.0.clone()))
    }

    /// Refuses a value no option has.
    fn known(name: &str, value: Option<&str>, known: bool) -> Result<(), Refusal> {
        if known {
            Ok(())
        } else {
            Err(Refusal::Arguments(format!(
                "argument `{name}` names nothing here: `{}`",
                value.unwrap_or_default()
            )))
        }
    }

    fn require(condition: bool, reason: &'static str) -> Result<(), Refusal> {
        if condition {
            Ok(())
        } else {
            Err(Refusal::Disabled(reason))
        }
    }

    /// The rules of the commands that act on the open item and the
    /// service's content.
    fn check_content(&self, facts: &Facts) -> Result<(), Refusal> {
        use Command::*;
        let require = Self::require;
        let viewport = || require(facts.item.has_viewport(), NO_VIEWPORT);
        let board = || {
            let board = facts.board.as_ref().ok_or(Refusal::Disabled(NO_BOARD))?;
            require(board.shown, BOARD_HIDDEN)?;
            require(!board.views.is_empty(), BOARD_LOADING)?;
            Ok::<_, Refusal>(board)
        };
        match self.command {
            TreeOpen => {
                let item = self.item_arg();
                Self::known(
                    "item",
                    self.text_arg("item"),
                    item.is_some_and(|item| facts.items.contains(&item.key())),
                )
            }
            TreePlaces => require(
                facts
                    .items
                    .iter()
                    .filter(|item| item.starts_with("place:"))
                    .count()
                    > crate::shell::SHORT_GROUP,
                FEW_PLACES,
            ),
            TreeFold => Self::known(
                "group",
                self.text_arg("group"),
                self.text_arg("group")
                    .is_some_and(|group| facts.tree_groups.iter().any(|known| known == group)),
            ),
            ViewportBoard | ViewportLive | ViewportMap => viewport(),
            LivePlay => {
                viewport()?;
                facts
                    .live_refusal
                    .map_or(Ok(()), |reason| Err(Refusal::Disabled(reason)))
            }
            // Stopping when no game runs leaves things as they are.
            LiveStop => Ok(()),
            LivePause | LiveSpeed | LiveMeasure => {
                require(facts.live_running, NO_GAME)?;
                require(facts.live_remote, NO_REMOTE)?;
                match self.command {
                    LivePause => Self::known(
                        "paused",
                        self.text_arg("paused"),
                        matches!(self.text_arg("paused"), None | Some("true" | "false")),
                    ),
                    LiveSpeed => {
                        Self::known("scale", self.text_arg("scale"), self.speed_arg().is_some())
                    }
                    _ => require(!facts.live_measuring, MEASURING),
                }
            }
            OutlinerFilter => {
                viewport()?;
                require(!facts.entities.is_empty(), NO_SCENE)
            }
            OutlinerFold | OutlinerMore => {
                viewport()?;
                require(!facts.entities.is_empty(), NO_SCENE)?;
                let group = self.text_arg("group");
                let count = group.and_then(|group| {
                    facts
                        .outliner_groups
                        .iter()
                        .find(|(known, _)| known == group)
                        .map(|(_, count)| *count)
                });
                Self::known("group", group, count.is_some())?;
                if self.command == OutlinerMore {
                    require(
                        count.is_some_and(|count| count > crate::shell::SHORT_GROUP),
                        "Every entity of this group shows already.",
                    )?;
                }
                Ok(())
            }
            InspectorTab => {
                viewport()?;
                Self::known(
                    "tab",
                    self.text_arg("tab"),
                    self.inspector_tab_arg().is_some(),
                )
            }
            OutlinerSelect => {
                viewport()?;
                require(!facts.entities.is_empty(), NO_SCENE)?;
                let entity = self.text_arg("entity");
                Self::known(
                    "entity",
                    entity,
                    entity.is_some_and(|entity| facts.entities.iter().any(|known| known == entity)),
                )
            }
            OutlinerClear => {
                viewport()?;
                require(facts.selected.is_some(), NOTHING_SELECTED)
            }
            DockTab => {
                require(facts.item.has_viewport(), NO_DOCK)?;
                Self::known("tab", self.text_arg("tab"), self.dock_tab_arg().is_some())
            }
            DockToggle | DockResetHeight => require(facts.item.has_viewport(), NO_DOCK),
            ChangesDisclose => {
                require(!facts.changes.is_empty(), NO_CHANGES)?;
                let change = self.text_arg("change");
                Self::known(
                    "change",
                    change,
                    change.is_some_and(|change| facts.changes.iter().any(|known| known == change)),
                )
            }
            ChangeDiff | ChangeRevert => {
                if self.command == ChangeRevert
                    && let Some(reason) = facts.write_refusal
                {
                    return Err(Refusal::Disabled(reason));
                }
                let scene = self.scene_arg(facts).ok_or(Refusal::Disabled(NO_SCENE))?;
                if self.text_arg("scene").is_some() {
                    let study = format!("study:{scene}");
                    Self::known("scene", Some(scene), facts.items.contains(&study))?;
                }
                require(
                    facts.histories.iter().any(|(name, _)| name == scene),
                    HISTORY_UNREAD,
                )?;
                Self::known(
                    "change",
                    self.text_arg("change"),
                    self.change_target(facts).is_some(),
                )
            }
            SceneUndo | SceneRedo => {
                let (undo, redo) = facts.steps.as_ref().ok_or(Refusal::Disabled(NO_STEPS))?;
                if self.command == SceneUndo {
                    require(undo.is_some(), NOTHING_TO_UNDO)?;
                } else {
                    require(redo.is_some(), NOTHING_TO_REDO)?;
                }
                facts
                    .write_refusal
                    .map_or(Ok(()), |reason| Err(Refusal::Disabled(reason)))
            }
            EntityRevert => {
                viewport()?;
                require(facts.selected.is_some(), NO_SELECTION)?;
                require(facts.entity_change.is_some(), ENTITY_UNCHANGED)?;
                facts
                    .write_refusal
                    .map_or(Ok(()), |reason| Err(Refusal::Disabled(reason)))
            }
            // The core checks the key against the entity's kind and refuses
            // a parameter it does not read (`PARAMETRE_INCONNU`).
            EntitySet => {
                viewport()?;
                require(facts.selected.is_some(), NO_SELECTION)?;
                require(facts.scene_style.is_some(), NO_SCENE)?;
                if let Some(reason) = facts.write_refusal {
                    return Err(Refusal::Disabled(reason));
                }
                let Some(key) = self.text_arg("key").filter(|key| !key.is_empty()) else {
                    return Err(Refusal::Arguments("needs the argument `key`".to_string()));
                };
                let Some(text) = self.text_arg("value") else {
                    return Err(Refusal::Arguments("needs the argument `value`".to_string()));
                };
                let Some(value) = self.value_arg() else {
                    return Err(Refusal::Arguments(format!(
                        "argument `value` is JSON, such as 12, [6, 36] or \"pierre\", not `{text}`"
                    )));
                };
                require(
                    !facts
                        .entity_values
                        .iter()
                        .any(|(known, current)| known == key && same_value(current, &value)),
                    VALUE_ALREADY,
                )
            }
            BoardNextView | BoardPreviousView | BoardNextLight | BoardPreviousLight => {
                board().map(|_| ())
            }
            BoardShow => {
                let board = board()?;
                let light = self.text_arg("light");
                Self::known(
                    "light",
                    light,
                    light.is_some_and(|light| board.lights.iter().any(|known| known == light)),
                )?;
                let view = self.text_arg("view");
                Self::known(
                    "view",
                    view,
                    view.is_some_and(|view| board.views.iter().any(|known| known == view)),
                )
            }
            BoardRun => {
                let board = facts.board.as_ref().ok_or(Refusal::Disabled(NO_BOARD))?;
                let run = self.text_arg("run");
                Self::known(
                    "run",
                    run,
                    run.is_some_and(|run| board.runs.iter().any(|known| known == run)),
                )
            }
            ActivityFilter => Self::known(
                "filter",
                self.text_arg("filter"),
                self.filter_arg().is_some(),
            ),
            ActivityOpen => {
                let entry = self.entry_arg();
                let found = entry.and_then(|entry| facts.feed.iter().find(|(n, _)| *n == entry));
                Self::known("entry", self.text_arg("entry"), found.is_some())?;
                let opens = found.and_then(|(_, item)| item.as_deref());
                require(
                    opens.is_some_and(|key| facts.items.iter().any(|item| item == key)),
                    "This entry names no study or place the tree lists.",
                )
            }
            ListNext | ListPrevious | ListFirst | ListLast => {
                if let Some(key) = self.text_arg("list") {
                    Self::known("list", Some(key), ListKind::from_key(key).is_some())?;
                }
                let list = self.list_arg(facts).ok_or(Refusal::Disabled(NO_LIST))?;
                require(facts.lists.contains(&list), LIST_AWAY)
            }
            DeliverablesFilter => {
                require(facts.item == Item::Deliverables, NO_DELIVERABLES)?;
                Self::known(
                    "filter",
                    self.text_arg("filter"),
                    self.deliverable_filter_arg().is_some(),
                )
            }
            DeliverablesSelect => {
                require(facts.item == Item::Deliverables, NO_DELIVERABLES)?;
                let id = self.text_arg("deliverable");
                Self::known(
                    "deliverable",
                    id,
                    id.is_some_and(|id| facts.deliverables.iter().any(|known| known.id == id)),
                )
            }
            DeliverableStation | DeliverableJudge | DeliverablePlay => {
                require(facts.item == Item::Deliverables, NO_DELIVERABLES)?;
                let shown = facts
                    .deliverable
                    .as_ref()
                    .and_then(|id| facts.deliverables.iter().find(|known| known.id == *id))
                    .ok_or(Refusal::Disabled(NO_DELIVERABLE))?;
                match self.command {
                    DeliverableStation => {
                        let station = self.text_arg("station");
                        Self::known(
                            "station",
                            station,
                            station.is_some_and(|station| {
                                shown.stations.iter().any(|known| known == station)
                            }),
                        )
                    }
                    DeliverableJudge => {
                        Self::known(
                            "choice",
                            self.text_arg("choice"),
                            self.choice_arg().is_some(),
                        )?;
                        facts
                            .write_refusal
                            .map_or(Ok(()), |reason| Err(Refusal::Disabled(reason)))
                    }
                    _ => require(
                        shown
                            .place
                            .as_ref()
                            .is_some_and(|place| facts.items.contains(place)),
                        PLACE_GONE,
                    ),
                }
            }
            VerdictScope | VerdictGive => {
                let board = facts
                    .board
                    .as_ref()
                    .filter(|board| !board.runs.is_empty())
                    .ok_or(Refusal::Disabled(NO_RENDER_TO_JUDGE))?;
                if self.command == VerdictScope {
                    return Self::known(
                        "scope",
                        self.text_arg("scope"),
                        self.verdict_on_arg().is_some(),
                    );
                }
                Self::known(
                    "choice",
                    self.text_arg("choice"),
                    self.choice_arg().is_some(),
                )?;
                if facts.verdict_on == VerdictOn::View {
                    require(
                        !board.lights.is_empty() && !board.views.is_empty(),
                        BOARD_LOADING,
                    )?;
                }
                facts
                    .write_refusal
                    .map_or(Ok(()), |reason| Err(Refusal::Disabled(reason)))
            }
            RenderStart => {
                let name = facts
                    .item
                    .study()
                    .ok_or(Refusal::Disabled(NO_STUDY_TO_RENDER))?;
                require(
                    !facts.rendering.iter().any(|study| study == name),
                    RENDER_UNDER_WAY,
                )?;
                facts
                    .write_refusal
                    .map_or(Ok(()), |reason| Err(Refusal::Disabled(reason)))
            }
            StyleChoose => {
                let (_, current) = facts
                    .scene_style
                    .as_ref()
                    .ok_or(Refusal::Disabled(NO_SCENE_STYLE))?;
                if let Some(reason) = facts.write_refusal {
                    return Err(Refusal::Disabled(reason));
                }
                let Some(style) = self.text_arg("style") else {
                    return Err(Refusal::Arguments("needs the argument `style`".to_string()));
                };
                Self::known(
                    "style",
                    Some(style),
                    facts.styles.iter().any(|known| known == style),
                )?;
                require(style != current, STYLE_ALREADY)
            }
            MapLayer => {
                require(facts.mode == ViewportMode::Map, MAP_HIDDEN)?;
                Self::known(
                    "layer",
                    self.text_arg("layer"),
                    self.text_arg("layer")
                        .is_some_and(|layer| MAP_LAYERS.contains(&layer)),
                )
            }
            MapGo => {
                require(facts.mode == ViewportMode::Map, MAP_HIDDEN)?;
                require(facts.live_running, NO_GAME)?;
                require(facts.live_remote, NO_REMOTE)?;
                require(!facts.map_places.is_empty(), NOT_THIS_GAME)?;
                match self.text_arg("place") {
                    Some(place) => Self::known(
                        "place",
                        Some(place),
                        facts.map_places.iter().any(|known| known == place),
                    ),
                    None => require(
                        facts
                            .map_picked
                            .as_ref()
                            .is_some_and(|picked| facts.map_places.contains(picked)),
                        NOTHING_PICKED,
                    ),
                }
            }
            VerdictsShow => Self::known(
                "list",
                self.text_arg("list"),
                self.verdict_list_arg().is_some(),
            ),
            PairStart => {
                let board = board()?;
                require(!board.runs.is_empty(), NO_RENDER_TO_JUDGE)
            }
            PairLeft | PairRight | PairEqual | PairStop => {
                let open = facts
                    .pairing
                    .as_ref()
                    .filter(|pairing| facts.item.study() == Some(pairing.name.as_str()))
                    .ok_or(Refusal::Disabled(NO_PAIR_OPEN))?;
                if self.command == PairStop {
                    return Ok(());
                }
                require(open.shown, NO_PAIR_SHOWN)?;
                facts
                    .write_refusal
                    .map_or(Ok(()), |reason| Err(Refusal::Disabled(reason)))
            }
            ServiceReconnect => Ok(()),
            _ => unreachable!("only the content's commands are checked here"),
        }
    }

    /// The gallery section the invocation names, once checked by
    /// [`Invocation::check`].
    pub fn section_arg(&self) -> Option<Section> {
        self.text_arg("section").and_then(Section::from_key)
    }

    /// The appearance the invocation names, once checked by
    /// [`Invocation::check`].
    pub fn appearance_arg(&self) -> Option<crate::appearance::Preference> {
        self.text_arg("appearance")
            .and_then(crate::appearance::Preference::parse)
    }

    /// Whether the command can run now. A command that cannot says why.
    pub fn check(&self, facts: &Facts) -> Result<(), Refusal> {
        use Command::*;
        let require = Self::require;
        if facts.gallery.is_some() && !self.command.in_gallery() {
            return Err(Refusal::Disabled(GALLERY_OPEN));
        }
        if let Some(reason) = self.command.not_built() {
            return Err(Refusal::Disabled(reason));
        }
        match self.command {
            SidebarResetWidth | SidebarToggle => Ok(()),
            SidebarClose => require(
                facts.sidebar_over,
                "The sidebar is not open over the detail.",
            ),
            GalleryOpen => Ok(()),
            GalleryClose => require(facts.gallery.is_some(), GALLERY_CLOSED),
            GallerySection => {
                require(facts.gallery.is_some(), GALLERY_CLOSED)?;
                require(
                    self.section_arg().is_some(),
                    "The gallery has no section with this key.",
                )
            }
            AppearanceSet => match self.appearance_arg() {
                Some(_) => Ok(()),
                None => Err(Refusal::Arguments(format!(
                    "argument `appearance` is system, light or dark, not `{}`",
                    self.text_arg("appearance").unwrap_or_default()
                ))),
            },
            // Opening what is open already leaves it as it is.
            SettingsOpen | DeliverablesOpen => Ok(()),
            SearchOpen | WalkStart | JobStop | ProjectSwitch | EntityFrame | EntityIsolate
            | DockWalks | DockLog => {
                unreachable!("refused above as not built")
            }
            SceneUndo | SceneRedo | TreeOpen | TreePlaces | TreeFold | ViewportBoard
            | ViewportLive | ViewportMap | LivePlay | LiveStop | LivePause | LiveSpeed
            | LiveMeasure | InspectorTab | OutlinerSelect | OutlinerClear | OutlinerFilter
            | OutlinerFold | OutlinerMore | DockTab | DockToggle | DockResetHeight
            | ChangesDisclose | ChangeDiff | ChangeRevert | EntityRevert | EntitySet
            | BoardNextView | BoardPreviousView | BoardNextLight | BoardPreviousLight
            | BoardShow | BoardRun | ActivityFilter | ActivityOpen | ListNext | ListPrevious
            | ListFirst | ListLast | ServiceReconnect | DeliverablesFilter | DeliverablesSelect
            | DeliverableStation | DeliverableJudge | DeliverablePlay | VerdictScope
            | VerdictGive | VerdictsShow | RenderStart | StyleChoose | MapLayer | MapGo
            | PairStart | PairLeft | PairRight | PairEqual | PairStop => self.check_content(facts),
        }
    }
}

const GALLERY_OPEN: &str = "The component gallery covers the window: close it first.";
const GALLERY_CLOSED: &str = "The component gallery is not open.";
const NO_VIEWPORT: &str = "The open item has no viewport: open a study, a zone or a place.";
const NO_DOCK: &str = "The open item has no dock: open a study, a zone or a place.";
const NO_BOARD: &str = "The open item has no board: only a study has renders.";
const BOARD_HIDDEN: &str = "The viewport does not show the board.";
const BOARD_LOADING: &str = "The run's images are not listed yet.";
const NO_SCENE: &str = "The open item has no data scene.";
const NO_CHANGES: &str = "The open item has no named change.";
const HISTORY_UNREAD: &str = "This scene's changes are not read yet: open its study.";
const NO_SELECTION: &str = "No entity is selected: select one in the Outliner.";
const ENTITY_UNCHANGED: &str = "No named change touched the selected entity.";
const VALUE_ALREADY: &str = "The entity has this value already.";
const NO_STEPS: &str = "Undo and Redo act on a study's data scene: open one.";
const NOTHING_TO_UNDO: &str = "This scene has no change left to undo.";
const NOTHING_TO_REDO: &str =
    "Nothing to redo: no change was undone, or a change came after the last undo.";
/// Why the application cannot write, as `Facts::write_refusal` says it.
pub const WRITES_UNKNOWN: &str = "The service is not found yet.";
pub const WRITES_NOT_BELIEVED: &str = "This service was not started by the application (it \
     is named by the environment): it does not take the application's writes as yours.";
pub const WRITING: &str = "A write to the core is under way.";
const FEW_PLACES: &str = "Every place shows in the tree already.";
const NO_LIST: &str = "No list holds the keyboard.";
const NO_GAME: &str = "No game runs: Play first.";
const NO_REMOTE: &str = "The game runs without its remote: Restart it.";
const MEASURING: &str = "A measure is under way.";
const LIST_AWAY: &str = "That list is not shown.";
const NO_SCENE_STYLE: &str = "Open a study drawn from a data scene to choose its style: a place takes the style of the study it is dressed from.";
const STYLE_ALREADY: &str = "The scene is drawn in this style already.";
const NOTHING_SELECTED: &str = "No entity is selected.";
const MAP_HIDDEN: &str = "The viewport does not show the Map.";
const NOT_THIS_GAME: &str = "The Map does not show the zone whose game runs: open it, or Play it.";
const NOTHING_PICKED: &str = "Pick a place on the Map first.";
/// The Map's layers, by key (`map.layer`).
pub const MAP_LAYERS: [&str; 4] = ["entities", "views", "route", "grid"];
const NO_STUDY_TO_RENDER: &str = "Open a study to render it: a zone or a place is walked in Live.";
const RENDER_UNDER_WAY: &str =
    "A render of this study is waiting or under way: the board shows it once it ends.";
const NO_PAIR_OPEN: &str = "No blind pair is open: start with Judge blind pairs on a study.";
const NO_PAIR_SHOWN: &str = "No blind pair shows yet: it is being drawn, or none is left.";
const NO_RENDER_TO_JUDGE: &str = "No render to judge: open a study that has a run.";
const NO_DELIVERABLES: &str = "The Deliverables page is not open: open Deliverables.";
const NO_DELIVERABLE: &str = "No deliverable is shown: choose one in the list.";
const PLACE_GONE: &str = "This deliverable's place is not in the project tree any more.";

#[cfg(test)]
mod tests {
    // The toolkit exports its own `test` attribute, so nothing is imported wholesale here.
    use super::{BoardFacts, Chord, Command, Facts, Invocation, Platform, Refusal, Scope};
    use crate::navigation::{Item, ViewportMode};
    use std::collections::{HashMap, HashSet};

    const PLATFORMS: [Platform; 3] = [Platform::Windows, Platform::Linux, Platform::Mac];

    fn check(invocation: Invocation, facts: &Facts) -> Result<(), Refusal> {
        invocation.check(facts)
    }

    /// The reference's table of the application's commands
    /// (`docs/reference/data/app-commands.json`, read by
    /// `scripts/reference.py`) is this table: a command added, renamed or
    /// given another argument without its reference fails here.
    /// `LEVELSMITH_BLESS=1` writes it again.
    #[test]
    fn the_reference_lists_every_command_as_it_is() {
        let table: Vec<serde_json::Value> = Command::ALL
            .iter()
            .map(|command| {
                let spec = command.spec();
                serde_json::json!({
                    "id": spec.id,
                    "title": spec.title,
                    "keys": spec.keys.all,
                    "keys_mac": spec.keys.mac,
                    "scope": spec.scope,
                    "params": spec.params,
                    "surfaces": spec.surfaces,
                })
            })
            .collect();
        let text = serde_json::to_string_pretty(&table).expect("the table as JSON") + "\n";
        let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../../docs/reference/data/app-commands.json");
        if std::env::var_os("LEVELSMITH_BLESS").is_some() {
            std::fs::create_dir_all(path.parent().expect("a folder")).expect("the folder");
            std::fs::write(&path, &text).expect("the reference's table");
        }
        let written = std::fs::read_to_string(&path)
            .unwrap_or_default()
            .replace("\r\n", "\n");
        assert!(
            written == text,
            "docs/reference/data/app-commands.json is not the command table: from native, run \
             `$env:LEVELSMITH_BLESS=1; .\\build.ps1 test -p desktop --bin desktop the_reference_lists`, \
             then `python -X utf8 -B scripts/reference.py` from the repository"
        );
    }

    #[test]
    fn every_command_has_a_unique_dotted_id_and_a_title() {
        let mut ids = HashSet::new();
        for &command in Command::ALL {
            let spec = command.spec();
            assert!(ids.insert(spec.id), "two commands use `{}`", spec.id);
            assert!(
                spec.id.contains('.') && !spec.id.contains(char::is_whitespace),
                "`{}` is not a dotted id",
                spec.id
            );
            assert!(!spec.title.trim().is_empty(), "`{}` has no title", spec.id);
            assert_eq!(Command::from_id(spec.id), Some(command));
            let names: HashSet<_> = spec.params.iter().map(|param| param.name).collect();
            assert_eq!(
                names.len(),
                spec.params.len(),
                "`{}` repeats an argument",
                spec.id
            );
        }
        assert_eq!(Command::from_id("section.places"), None);
    }

    #[test]
    fn every_chord_parses_and_is_unique_where_it_applies() {
        for platform in PLATFORMS {
            let mut taken: HashMap<(Scope, String), &str> = HashMap::new();
            for &command in Command::ALL {
                let spec = command.spec();
                for chord in spec.keys.on(platform) {
                    let binding = Chord::parse(chord).unwrap().binding(platform);
                    if let Some(other) = taken.insert((spec.scope, binding.clone()), spec.id) {
                        panic!(
                            "`{other}` and `{}` share {binding} on {platform:?}",
                            spec.id
                        );
                    }
                }
            }
            // A window chord applies everywhere, so no other scope may reuse it.
            for ((scope, binding), id) in &taken {
                for wide in [Scope::Window, Scope::OutsideText] {
                    if *scope != wide
                        && let Some(window) = taken.get(&(wide, binding.clone()))
                    {
                        panic!("`{id}` reuses the window chord {binding} of `{window}`");
                    }
                }
            }
        }
    }

    #[test]
    fn mod_is_control_off_the_mac_and_command_on_it() {
        let chord = Chord::parse("mod-shift-\\").unwrap();
        assert_eq!(chord.binding(Platform::Windows), "ctrl-shift-\\");
        assert_eq!(chord.binding(Platform::Linux), "ctrl-shift-\\");
        assert_eq!(chord.binding(Platform::Mac), "shift-cmd-\\");
        assert_eq!(Chord::parse("mod--").unwrap().key, "-");
        assert!(Chord::parse("hyper-k").is_err());
        assert!(Chord::parse("mod-").is_err());
    }

    #[test]
    fn hints_read_as_each_platform_writes_shortcuts() {
        let hint = |command: Command, platform| command.hint(platform).unwrap();
        assert_eq!(hint(Command::ViewportBoard, Platform::Windows), "Ctrl+1");
        assert_eq!(hint(Command::ViewportBoard, Platform::Linux), "Ctrl+1");
        assert_eq!(hint(Command::ViewportBoard, Platform::Mac), "⌘1");
        assert_eq!(hint(Command::SettingsOpen, Platform::Windows), "Ctrl+,");
        assert_eq!(hint(Command::SettingsOpen, Platform::Mac), "⌘,");
        assert_eq!(hint(Command::SidebarClose, Platform::Windows), "Esc");
        assert_eq!(hint(Command::SidebarClose, Platform::Mac), "⎋");
        assert_eq!(hint(Command::DockToggle, Platform::Windows), "Ctrl+J");
        assert_eq!(hint(Command::SearchOpen, Platform::Windows), "Ctrl+K");
        assert_eq!(Command::GalleryOpen.hint(Platform::Windows), None);
        // Modifiers keep the fixed Apple order: control, option, shift, command.
        let chord = Chord::parse("shift-alt-ctrl-mod-o").unwrap();
        assert_eq!(chord.hint(Platform::Mac), "⌃⌥⇧⌘O");
        assert_eq!(chord.hint(Platform::Windows), "Ctrl+Alt+Shift+O");
    }

    /// A study open on its board, with one run of two lights and two views.
    fn on_a_board() -> Facts {
        Facts {
            item: Item::Study("v06".into()),
            items: vec!["overview".into(), "study:v06".into()],
            board: Some(BoardFacts {
                name: "v06".into(),
                shown: true,
                runs: vec!["r2".into(), "r1".into()],
                lights: vec!["dawn".into(), "dusk".into()],
                views: vec!["arrival".into(), "farm".into()],
            }),
            entities: vec!["noyer".into()],
            changes: vec!["c1".into()],
            ..Facts::default()
        }
    }

    /// A change is named by its id or a revision, in the open study or in
    /// a scene whose changes are read; a revert needs a writer and one
    /// write at a time.
    #[test]
    fn a_change_is_found_by_id_or_revision_and_reverted_one_at_a_time() {
        let mut facts = on_a_board();
        facts.items.push("study:v02".into());
        facts.histories = vec![(
            "v06".into(),
            vec![
                ("c1".into(), "rev_aaaa1111".into()),
                ("c2".into(), "rev_bbbb2222cccc".into()),
                // A revert brings a revision back.
                ("c3".into(), "rev_aaaa1111".into()),
            ],
        )];
        let revert = |change: &str| Invocation::new(Command::ChangeRevert).text("change", change);
        let target = |invocation: Invocation, facts: &Facts| invocation.change_target(facts);
        assert_eq!(
            target(revert("c2"), &facts),
            Some(("v06".into(), "c2".into()))
        );
        // A revision is its latest change, and may be cut shorter or longer.
        assert_eq!(
            target(revert("rev_aaaa1111"), &facts),
            Some(("v06".into(), "c3".into()))
        );
        assert_eq!(
            target(revert("rev_bbbb2222"), &facts),
            Some(("v06".into(), "c2".into()))
        );
        assert_eq!(check(revert("c2"), &facts), Ok(()));
        assert!(matches!(
            check(revert("c9"), &facts),
            Err(Refusal::Arguments(_))
        ));
        facts.write_refusal = Some(super::WRITING);
        assert_eq!(
            check(revert("c2"), &facts),
            Err(Refusal::Disabled(super::WRITING))
        );
        // A diff only reads.
        let diff = Invocation::new(Command::ChangeDiff).text("change", "c2");
        assert_eq!(check(diff, &facts), Ok(()));
        // Another scene: listed, and its changes read.
        let elsewhere = Invocation::new(Command::ChangeDiff)
            .text("scene", "v02")
            .text("change", "c1");
        assert_eq!(
            check(elsewhere, &facts),
            Err(Refusal::Disabled(super::HISTORY_UNREAD))
        );
        let unknown = Invocation::new(Command::ChangeDiff)
            .text("scene", "v99")
            .text("change", "c1");
        assert!(matches!(check(unknown, &facts), Err(Refusal::Arguments(_))));
    }

    /// Undo and Redo need a read scene, a change the core names for each,
    /// and a writer; Ctrl+Z and Ctrl+Shift+Z run them.
    #[test]
    fn undo_and_redo_need_what_the_core_names_and_a_writer() {
        let undo = || Invocation::new(Command::SceneUndo);
        let redo = || Invocation::new(Command::SceneRedo);
        let mut facts = on_a_board();
        assert_eq!(
            check(undo(), &facts),
            Err(Refusal::Disabled(super::NO_STEPS))
        );
        facts.steps = Some((Some("c11".into()), None));
        assert_eq!(check(undo(), &facts), Ok(()));
        assert_eq!(
            check(redo(), &facts),
            Err(Refusal::Disabled(super::NOTHING_TO_REDO))
        );
        facts.steps = Some((None, Some("c12".into())));
        assert_eq!(
            check(undo(), &facts),
            Err(Refusal::Disabled(super::NOTHING_TO_UNDO))
        );
        assert_eq!(check(redo(), &facts), Ok(()));
        facts.write_refusal = Some(super::WRITES_NOT_BELIEVED);
        assert_eq!(
            check(redo(), &facts),
            Err(Refusal::Disabled(super::WRITES_NOT_BELIEVED))
        );
        assert_eq!(
            Command::SceneUndo.hint(Platform::Windows).as_deref(),
            Some("Ctrl+Z")
        );
        assert_eq!(
            Command::SceneRedo.hint(Platform::Mac).as_deref(),
            Some("⇧⌘Z")
        );
    }

    #[test]
    fn a_parameter_is_set_on_a_selected_entity_of_a_read_scene_to_another_json_value() {
        use serde_json::json;
        let set = |key: &str, value: &str| {
            Invocation::new(Command::EntitySet)
                .text("key", key)
                .text("value", value)
        };
        let mut facts = on_a_board();
        assert_eq!(
            check(set("h", "12"), &facts),
            Err(Refusal::Disabled(super::NO_SELECTION))
        );
        facts.selected = Some("noyer".into());
        assert_eq!(
            check(set("h", "12"), &facts),
            Err(Refusal::Disabled(super::NO_SCENE))
        );
        facts.scene_style = Some(("rev_7873a68a".into(), "jeu".into()));
        assert_eq!(check(set("h", "12"), &facts), Ok(()));
        // The value is JSON; a bare word is refused with what to write.
        let Err(Refusal::Arguments(said)) = check(set("matiere", "pierre"), &facts) else {
            panic!("a bare word is refused");
        };
        assert!(said.contains("\"pierre\""), "{said}");
        assert_eq!(check(set("matiere", "\"pierre\""), &facts), Ok(()));
        assert!(matches!(
            check(
                Invocation::new(Command::EntitySet).text("value", "1"),
                &facts
            ),
            Err(Refusal::Arguments(_))
        ));
        // Once its parameters are read, the value it has already is refused,
        // a number by its value and a position by its axes.
        facts.entity_values = vec![("h".into(), json!(11)), ("at".into(), json!([6.0, 36.0]))];
        assert_eq!(
            check(set("h", "11.0"), &facts),
            Err(Refusal::Disabled(super::VALUE_ALREADY))
        );
        assert_eq!(
            check(set("at", "[6, 36]"), &facts),
            Err(Refusal::Disabled(super::VALUE_ALREADY))
        );
        assert_eq!(check(set("at", "[6, 37.5]"), &facts), Ok(()));
        facts.write_refusal = Some(super::WRITING);
        assert_eq!(
            check(set("h", "12"), &facts),
            Err(Refusal::Disabled(super::WRITING))
        );
    }

    #[test]
    fn a_style_needs_a_read_scene_a_writer_and_a_known_other_style() {
        let choose = |style: &str| Invocation::new(Command::StyleChoose).text("style", style);
        let mut facts = on_a_board();
        facts.styles = vec!["doux".into(), "doux_fleurs".into(), "jeu".into()];
        assert_eq!(
            check(choose("doux"), &facts),
            Err(Refusal::Disabled(super::NO_SCENE_STYLE))
        );
        facts.scene_style = Some(("rev_7873a68a9ba5".into(), "doux_fleurs".into()));
        assert_eq!(check(choose("doux"), &facts), Ok(()));
        assert_eq!(check(choose("jeu"), &facts), Ok(()));
        assert_eq!(
            check(choose("doux_fleurs"), &facts),
            Err(Refusal::Disabled(super::STYLE_ALREADY))
        );
        assert!(matches!(
            check(choose("nulle_part"), &facts),
            Err(Refusal::Arguments(_))
        ));
        // Without a style the picker stays open to choose one.
        assert!(matches!(
            check(Invocation::new(Command::StyleChoose), &facts),
            Err(Refusal::Arguments(_))
        ));
        facts.write_refusal = Some(super::WRITING);
        assert_eq!(
            check(choose("doux"), &facts),
            Err(Refusal::Disabled(super::WRITING))
        );
    }

    #[test]
    fn render_needs_a_study_no_render_of_it_under_way_and_a_writer() {
        let render = || Invocation::new(Command::RenderStart);
        let mut facts = on_a_board();
        assert_eq!(check(render(), &facts), Ok(()));
        facts.rendering = vec!["v05".into()];
        assert_eq!(check(render(), &facts), Ok(()));
        facts.rendering.push("v06".into());
        assert_eq!(
            check(render(), &facts),
            Err(Refusal::Disabled(super::RENDER_UNDER_WAY))
        );
        facts.rendering.clear();
        facts.write_refusal = Some(super::WRITES_NOT_BELIEVED);
        assert_eq!(
            check(render(), &facts),
            Err(Refusal::Disabled(super::WRITES_NOT_BELIEVED))
        );
        facts.write_refusal = None;
        facts.item = Item::Overview;
        assert_eq!(
            check(render(), &facts),
            Err(Refusal::Disabled(super::NO_STUDY_TO_RENDER))
        );
    }

    #[test]
    fn the_viewport_modes_go_by_their_chords_and_need_a_viewport() {
        for (mode, id, title, hint) in [
            (ViewportMode::Board, "viewport.board", "Board", "Ctrl+1"),
            (ViewportMode::Live, "viewport.live", "Live", "Ctrl+2"),
            (ViewportMode::Map, "viewport.map", "Map", "Ctrl+3"),
        ] {
            let command = mode.command();
            assert_eq!(command.id(), id);
            assert_eq!(command.spec().title, title);
            assert_eq!(command.hint(Platform::Windows).as_deref(), Some(hint));
            assert_eq!(ViewportMode::of(command), Some(mode));
            assert_eq!(check(Invocation::new(command), &on_a_board()), Ok(()));
            // The overview is a page, without a viewport.
            assert!(matches!(
                check(Invocation::new(command), &Facts::default()),
                Err(Refusal::Disabled(_))
            ));
        }
    }

    #[test]
    fn what_is_not_built_is_always_refused_with_its_reason() {
        let facts = on_a_board();
        let refused: Vec<Command> = Command::ALL
            .iter()
            .copied()
            .filter(|command| command.not_built().is_some())
            .collect();
        assert_eq!(
            refused,
            [
                Command::ProjectSwitch,
                Command::SearchOpen,
                Command::WalkStart,
                Command::JobStop,
                Command::EntityFrame,
                Command::EntityIsolate,
                Command::DockWalks,
                Command::DockLog,
            ]
        );
        for command in refused {
            let reason = command.not_built().unwrap();
            assert!(reason.ends_with('.'), "{reason}");
            assert_eq!(
                check(Invocation::new(command), &facts),
                Err(Refusal::Disabled(reason))
            );
        }
    }

    #[test]
    fn the_open_item_and_its_parts_are_checked_by_name() {
        let facts = on_a_board();
        let open = |item: &str| Invocation::new(Command::TreeOpen).text("item", item);
        assert_eq!(check(open("study:v06"), &facts), Ok(()));
        assert_eq!(check(open("overview"), &facts), Ok(()));
        assert!(matches!(
            check(open("study:v07"), &facts),
            Err(Refusal::Arguments(_))
        ));
        assert!(matches!(
            check(open("nonsense"), &facts),
            Err(Refusal::Arguments(_))
        ));
        let select = |entity: &str| Invocation::new(Command::OutlinerSelect).text("entity", entity);
        assert_eq!(check(select("noyer"), &facts), Ok(()));
        assert!(matches!(
            check(select("saule"), &facts),
            Err(Refusal::Arguments(_))
        ));
        let disclose =
            |change: &str| Invocation::new(Command::ChangesDisclose).text("change", change);
        assert_eq!(check(disclose("c1"), &facts), Ok(()));
        assert!(check(disclose("c2"), &facts).is_err());
        let show = |light: &str, view: &str| {
            Invocation::new(Command::BoardShow)
                .text("light", light)
                .text("view", view)
        };
        assert_eq!(check(show("dusk", "farm"), &facts), Ok(()));
        assert!(check(show("noon", "farm"), &facts).is_err());

        // Off the board, its keys wait; a run is still chosen.
        let mut live = facts.clone();
        live.board.as_mut().unwrap().shown = false;
        assert_eq!(
            check(Invocation::new(Command::BoardNextView), &live),
            Err(Refusal::Disabled("The viewport does not show the board."))
        );
        assert_eq!(
            check(Invocation::new(Command::BoardRun).text("run", "r1"), &live),
            Ok(())
        );
        // The tree folds the groups it draws.
        let mut groups = facts.clone();
        groups.tree_groups = vec!["zones".into(), "zone-d".into()];
        let fold = |group: &str| Invocation::new(Command::TreeFold).text("group", group);
        assert_eq!(check(fold("zone-d"), &groups), Ok(()));
        assert!(matches!(
            check(fold("zone-q"), &groups),
            Err(Refusal::Arguments(_))
        ));
        // The Outliner's groups fold, and a long one shows its other rows.
        groups.outliner_groups = vec![("trees".into(), 9), ("water".into(), 1)];
        let group = |command: Command, group: &str| Invocation::new(command).text("group", group);
        assert_eq!(
            check(group(Command::OutlinerFold, "water"), &groups),
            Ok(())
        );
        assert_eq!(
            check(group(Command::OutlinerMore, "trees"), &groups),
            Ok(())
        );
        assert_eq!(
            check(group(Command::OutlinerMore, "water"), &groups),
            Err(Refusal::Disabled(
                "Every entity of this group shows already."
            ))
        );
        assert!(matches!(
            check(group(Command::OutlinerFold, "relief"), &groups),
            Err(Refusal::Arguments(_))
        ));
        assert_eq!(
            check(
                Invocation::new(Command::OutlinerFilter).text("text", "saule"),
                &groups
            ),
            Ok(())
        );
        assert!(matches!(
            check(Invocation::new(Command::OutlinerFilter), &Facts::default()),
            Err(Refusal::Disabled(_))
        ));
        // The overview has no dock.
        assert!(matches!(
            check(Invocation::new(Command::DockToggle), &Facts::default()),
            Err(Refusal::Disabled(_))
        ));
        assert_eq!(check(Invocation::new(Command::DockToggle), &facts), Ok(()));
    }

    #[test]
    fn the_gallery_covers_the_window_while_it_is_open() {
        use ui::gallery::Section;
        let mut state = Facts::default();
        let section = |key: &str| Invocation::new(Command::GallerySection).text("section", key);
        assert_eq!(check(Invocation::new(Command::GalleryOpen), &state), Ok(()));
        assert_eq!(
            check(Invocation::new(Command::GalleryClose), &state),
            Err(Refusal::Disabled("The component gallery is not open."))
        );
        assert!(check(section("buttons"), &state).is_err());

        state.gallery = Some(Section::Tokens);
        assert_eq!(
            check(Invocation::new(Command::GalleryClose), &state),
            Ok(())
        );
        assert_eq!(check(section("text_field"), &state), Ok(()));
        assert_eq!(
            section("text_field").section_arg(),
            Some(Section::TextField)
        );
        assert_eq!(
            check(section("nothing"), &state),
            Err(Refusal::Disabled(
                "The gallery has no section with this key."
            ))
        );
        // Every other command waits until the gallery closes, chords included.
        for &command in Command::ALL {
            if !command.in_gallery() {
                let refused = check(Invocation::new(command), &state);
                assert_eq!(
                    refused,
                    Err(Refusal::Disabled(
                        "The component gallery covers the window: close it first."
                    )),
                    "{command:?}"
                );
            }
        }
        // The argument reads back as the control server sends it.
        let args = section("toast").args_json();
        assert_eq!(
            Invocation::parse("gallery.section", &args),
            Ok(section("toast"))
        );
        assert!(matches!(
            Invocation::parse("gallery.section", &serde_json::Map::new()),
            Err(Refusal::Arguments(_))
        ));
    }

    fn parse(id: &str, json: serde_json::Value) -> Result<Invocation, Refusal> {
        Invocation::parse(id, json.as_object().unwrap())
    }

    #[test]
    fn arguments_are_read_typed_and_checked() {
        let dark = parse(
            "appearance.set",
            serde_json::json!({"appearance": " dark "}),
        )
        .unwrap();
        assert_eq!(dark.command, Command::AppearanceSet);
        assert_eq!(dark.text_arg("appearance"), Some("dark"));
        assert_eq!(
            dark.appearance_arg(),
            Some(crate::appearance::Preference::Dark)
        );
        assert_eq!(check(dark, &Facts::default()), Ok(()));
        let numbered = parse("gallery.section", serde_json::json!({"section": 7})).unwrap();
        assert_eq!(numbered.text_arg("section"), Some("7"));

        assert_eq!(
            parse("section.fly", serde_json::json!({})),
            Err(Refusal::Unknown("section.fly".into()))
        );
        for (id, args) in [
            ("appearance.set", serde_json::json!({})),
            (
                "appearance.set",
                serde_json::json!({"appearance": "dark", "color": "red"}),
            ),
            ("appearance.set", serde_json::json!({"appearance": ""})),
            (
                "appearance.set",
                serde_json::json!({"appearance": ["dark"]}),
            ),
            ("viewport.board", serde_json::json!({"pane": 1})),
            ("tree.open", serde_json::json!({})),
        ] {
            assert!(
                matches!(parse(id, args.clone()), Err(Refusal::Arguments(_))),
                "{id} {args} should be refused"
            );
        }
        // A value the rule does not know is refused as an argument.
        let sepia = parse("appearance.set", serde_json::json!({"appearance": "sepia"})).unwrap();
        assert!(matches!(
            check(sepia, &Facts::default()),
            Err(Refusal::Arguments(_))
        ));
    }

    #[test]
    fn the_sidebar_toggle_has_its_chord() {
        use super::{GALLERY_OPEN, Surface};
        use ui::gallery::Section;
        let toggle = Command::SidebarToggle;
        assert_eq!(Command::from_id("sidebar.toggle"), Some(toggle));
        assert_eq!(toggle.hint(Platform::Windows).as_deref(), Some("Ctrl+B"));
        assert_eq!(toggle.hint(Platform::Linux).as_deref(), Some("Ctrl+B"));
        assert_eq!(toggle.hint(Platform::Mac).as_deref(), Some("⌥⌘S"));
        // Ctrl+Alt is AltGr on some layouts (Hideout's task-306): no chord
        // off the Mac holds both.
        for &command in Command::ALL {
            for platform in [Platform::Windows, Platform::Linux] {
                for chord in command.spec().keys.on(platform) {
                    let chord = Chord::parse(chord).unwrap();
                    let (control, alt, _, _) = chord.held(platform);
                    assert!(!(control && alt), "`{}` on {platform:?}", command.id());
                }
            }
        }
        assert_eq!(toggle.spec().scope, Scope::Window);
        assert!(toggle.spec().surfaces.contains(&Surface::Tooltip));

        // Either way.
        let mut state = Facts::default();
        assert_eq!(check(Invocation::new(toggle), &state), Ok(()));
        state.sidebar_collapsed = true;
        assert_eq!(check(Invocation::new(toggle), &state), Ok(()));
        // Escape closes only the sidebar open over the detail.
        assert_eq!(
            check(Invocation::new(Command::SidebarClose), &state),
            Err(Refusal::Disabled(
                "The sidebar is not open over the detail."
            ))
        );
        state.sidebar_over = true;
        assert_eq!(
            check(Invocation::new(Command::SidebarClose), &state),
            Ok(())
        );

        // The gallery covers the window, sidebar included.
        state.gallery = Some(Section::Tokens);
        assert_eq!(
            check(Invocation::new(toggle), &state),
            Err(Refusal::Disabled(GALLERY_OPEN))
        );
    }
}
