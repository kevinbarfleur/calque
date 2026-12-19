//! The application window, laid out as an engine editor around the place
//! (`docs/screens.md`, "Layout"): the sidebar with the project tree, the
//! title bar as a toolbar, the viewport, the right panel (Outliner over the
//! Inspector), the dock under the viewport and the status bar.
//!
//! ```text
//! +-----------+--------------------------------------------------+
//! | sidebar   | toolbar (title bar)                              |
//! | header    +-------------------------------+------------------+
//! | search    | viewport: Board, Live or Map  | Outliner         |
//! | tree      |                               |                  |
//! |           +-------------------------------+ Inspector        |
//! |           | dock: Activity, Changes, ...  |                  |
//! +-----------+-------------------------------+------------------+
//! | status bar                                                   |
//! +--------------------------------------------------------------+
//! ```
//!
//! The project overview and the styles are pages: they take the viewport's
//! place, without the dock, the overview with its own right column.
//!
//! Hideout's window also holds its chats, panes, palette, menus and
//! recovery screen. The shell keeps the frame they live in: the title bar
//! and its buttons, the translucent sidebar with its glide, its edge and its
//! float on a narrow window, the settings dialog, the component gallery,
//! the command table's one dispatch, and the control surface's reach.

mod activity;
mod board;
mod content;
mod deliverables;
mod details;
mod dock;
mod focus;
mod gallery;
mod grip;
mod layout;
mod lists;
pub(crate) mod live;
mod map;
mod outliner;
mod overview;
mod pair;
mod panel;
mod settings;
mod sidebar;
mod sidebar_header;
mod state;
mod status_bar;
mod title_bar;
mod toolbar;
mod tree;
mod verdict;
mod viewport;
mod window_buttons;

pub(crate) use details::{SET_WRITE, param_label};
pub(crate) use toolbar::STYLE_WRITE;
pub use tree::SHORT_GROUP;

use crate::commands::{self, Command, Dispatch, Facts, Invocation, Refusal, RunCommand};
use crate::navigation::{self, Item, ViewportMode};
use crate::state::WindowState;
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use std::collections::HashMap;
use std::rc::Rc;
use ui::automation::{Node, Role};
use ui::gallery::Gallery;
use ui::metrics;
use ui::tokens::text;
use ui::{ActiveTheme as _, AlertHost, Alerts, Automation as _, ToastStack, UndoPillHost};

const TITLE_BAR_HEIGHT: Pixels = metrics::TITLE_BAR;

pub struct Shell {
    /// What the pointer is dragging.
    resizing: Option<Resize>,
    /// The sidebar's width and its collapse (see `sidebar`).
    column: sidebar::Column,
    /// What the window's size allows in the frame being drawn (see `layout`).
    layout: layout::Layout,
    focus: FocusHandle,
    /// Gives the keyboard a place when the control that has it leaves the
    /// window (see `focus`).
    keyboard: focus::Keyboard,
    /// How the views inside the window run commands: through [`Shell::run`].
    dispatch: Dispatch,
    /// The component gallery, made when first opened and kept.
    gallery: Option<Entity<Gallery>>,
    /// Whether the gallery covers the window.
    gallery_open: bool,
    /// The window's alerts, drawn one at a time by its alert host.
    alerts: Entity<Alerts>,
    /// Each study's board, as left (`board`).
    boards: HashMap<String, board::Board>,
    /// The board takes the keyboard once drawn.
    focus_board: bool,
    /// The board's keyboard: its stage is one tab stop (`board`).
    board_focus: FocusHandle,
    /// The blind pair's tab stop, which holds Left, Right, Down and Escape.
    pair_focus: FocusHandle,
    /// The dock's height (`dock`); whether it shows and its tab are store keys.
    dock: dock::Dock,
    /// The right panel: the inspector's tab, the entity selected in each
    /// scene and the changes disclosed in it (`panel`).
    panel: panel::Panel,
    /// Activity: its filter and its feed (`activity`).
    activity: activity::Activity,
    /// The Deliverables page: its filter, the deliverable and station shown,
    /// and the note field (`deliverables`).
    deliverables: deliverables::Deliverables,
    /// The verdict on the render, over the Verdicts tab (`verdict`).
    verdict: verdict::VerdictBand,
    /// The Map's layers and where it last painted (see `map`).
    map: map::MapState,
    /// The lists' keys (`lists`).
    lists: lists::Lists,
    /// The tree shows every place, not only the first ones (`tree`).
    places_unfolded: bool,
    /// Draws again when the service's content changes (`crate::library`).
    _library: Option<Subscription>,
    /// Draws again when the open item or the viewport's mode changes
    /// elsewhere, as the store's keys.
    _navigation: [Subscription; 2],
    /// Reads the system's reduced-motion setting again on activation.
    _motion: Subscription,
}

/// The automation id of the window's alert host; its buttons are
/// `alert.action.<key>`. An alert is raised on the shell's `alerts`.
const ALERT_NODE: &str = "alert";

/// What the pointer is dragging: the sidebar's edge or the dock's.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Resize {
    Sidebar,
    Dock,
}

/// Registers the application's keyboard shortcuts, from the command table.
pub fn bind_keys(cx: &mut App) {
    commands::bind_keys(cx);
}

impl Shell {
    pub fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let saved = WindowState::load(cx);
        let dispatch = Self::dispatcher(cx);
        // The window's chords work from the first frame, before anything is clicked.
        let focus = cx.focus_handle();
        window.focus(&focus, cx);
        // And keep working when the control that has the keyboard leaves.
        let keyboard = Self::watch_focus(window, cx);
        crate::remote::register(window.window_handle(), cx.weak_entity(), cx);
        // A change of the system's reduced motion applies when the person
        // comes back to the window.
        let motion = ui::motion::follow_system(window, cx);
        let library =
            crate::library::global(cx).map(|library| cx.observe(&library, |_, _, cx| cx.notify()));
        let navigation = [
            crate::store::observe(&navigation::OPEN_ITEM, cx, |_, _, cx| cx.notify()),
            crate::store::observe(&navigation::VIEWPORT, cx, |_, _, cx| cx.notify()),
        ];
        Self {
            resizing: None,
            column: sidebar::Column::new(saved.sidebar_width, cx),
            // Measured again as each frame starts; the commands that run
            // before the first one read this.
            layout: layout::Layout::new(window.viewport_size(), px(saved.sidebar_width)),
            focus,
            keyboard,
            dispatch,
            gallery: None,
            gallery_open: false,
            alerts: cx.new(|_| Alerts::new()),
            boards: HashMap::new(),
            focus_board: false,
            board_focus: cx.focus_handle(),
            pair_focus: cx.focus_handle(),
            dock: dock::Dock::new(px(saved.dock_height)),
            panel: panel::Panel::default(),
            activity: activity::Activity::default(),
            deliverables: deliverables::Deliverables::default(),
            verdict: verdict::VerdictBand::default(),
            map: map::MapState::default(),
            lists: lists::Lists::default(),
            places_unfolded: false,
            _library: library,
            _navigation: navigation,
            _motion: motion,
        }
    }

    /// Runs commands for the views inside the window, after the event that
    /// asked, so a view never runs a command inside its own update.
    fn dispatcher(cx: &mut Context<Self>) -> Dispatch {
        let shell = cx.weak_entity();
        Rc::new(move |invocation, window, cx| {
            let shell = shell.clone();
            window.defer(cx, move |window, cx| {
                // A refused click changes nothing: the control shows why it is disabled.
                let _ = shell.update(cx, |shell, cx| shell.run(invocation, window, cx));
            });
        })
    }

    fn persist(&self, cx: &mut App) {
        WindowState {
            sidebar_width: self.column.width.as_f32(),
            dock_height: self.dock.height.as_f32(),
        }
        .save(cx);
    }
}

/// Commands: the one way keys, clicks and the control server act on the window.
impl Shell {
    /// What the command rules read about the window now.
    pub fn facts(&self, cx: &App) -> Facts {
        let content = crate::library::content(cx);
        let item = navigation::current(cx);
        let mode = navigation::viewport(cx);
        let scene = self.scene_of(&item, &content);
        let game = live::facts(cx);
        let map_go = self.map_go_facts(cx);
        let (deliverables, deliverable) = self.deliverable_facts(&item, &content);
        Facts {
            gallery: self.gallery_section(cx),
            // What the person sees: a sidebar the layout put away is collapsed.
            sidebar_collapsed: !self.sidebar_shows(cx),
            sidebar_over: self.layout.floats && self.column.open_over,
            items: tree::items(&content).iter().map(Item::key).collect(),
            board: self.board_facts(&item, mode, &content),
            entities: scene
                .as_ref()
                .map(|scene| {
                    scene
                        .entities
                        .iter()
                        .map(|entity| entity.id.clone())
                        .collect()
                })
                .unwrap_or_default(),
            changes: self
                .history_of(&item, &content)
                .map(|history| history.iter().map(|change| change.id.clone()).collect())
                .unwrap_or_default(),
            histories: content
                .places
                .iter()
                .filter_map(|(name, place)| {
                    let history = place.history.ready()?;
                    let changes = history
                        .iter()
                        .map(|change| (change.id.clone(), change.rev.clone()));
                    Some((name.clone(), changes.collect()))
                })
                .collect(),
            write_refusal: content.write_refusal(),
            selected: item
                .study()
                .and_then(|study| self.panel.selected_in(study))
                .map(str::to_string),
            entity_change: item
                .study()
                .and_then(|study| self.panel.selected_in(study))
                .and_then(|entity| {
                    let history = self.history_of(&item, &content)?;
                    panel::entity_last_change(&history, entity).map(|change| change.id.clone())
                }),
            entity_values: item
                .study()
                .and_then(|study| {
                    let id = self.panel.selected_in(study)?;
                    let detail = content.entity(study, id)?.ready()?;
                    let values = detail.params.iter();
                    Some(
                        values
                            .map(|(key, value)| (key.clone(), value.clone()))
                            .collect(),
                    )
                })
                .unwrap_or_default(),
            steps: item.study().and(scene.as_ref()).map(|scene| {
                let id =
                    |step: &Option<service::model::Step>| step.as_ref().map(|step| step.id.clone());
                (id(&scene.undo), id(&scene.redo))
            }),
            feed: content
                .feed
                .iter()
                .map(|entry| {
                    let opens = activity::entry_item(entry, &content);
                    (entry.n, opens.map(|item| item.key()))
                })
                .collect(),
            lists: self.shown_lists(&item, cx),
            list: self.list_holder(),
            tree_groups: tree::fold_keys(&content),
            outliner_groups: scene
                .as_ref()
                .map(|scene| {
                    outliner::groups(scene)
                        .into_iter()
                        .map(|(category, entities)| (category.key().to_string(), entities.len()))
                        .collect()
                })
                .unwrap_or_default(),
            live_refusal: live::cannot_play(&item, &content),
            live_running: game.running.is_some(),
            live_remote: game.remote,
            live_measuring: game.measuring,
            map_places: map_go.0,
            map_picked: map_go.1,
            deliverables,
            deliverable,
            verdict_on: self.verdict.on,
            pairing: content
                .pairing
                .as_ref()
                .map(|pairing| crate::commands::PairFacts {
                    name: pairing.name.clone(),
                    shown: pairing.shown().is_some(),
                }),
            rendering: content
                .jobs
                .ready()
                .into_iter()
                .flat_map(|jobs| jobs.iter())
                .filter(|job| {
                    matches!(
                        job.state,
                        service::model::JobState::Waiting | service::model::JobState::Rendering
                    )
                })
                .map(|job| job.name.clone())
                .chain(content.queueing.clone())
                .collect(),
            scene_style: item.study().and(scene.as_ref()).map(|scene| {
                let style = toolbar::style_of(&item, &content)
                    .unwrap_or_else(|| toolbar::GAME_STYLE.to_string());
                (scene.rev.clone(), style)
            }),
            styles: toolbar::style_names(&content),
            item,
            mode,
        }
    }

    /// Runs a command if its rule allows it now, and says why when it does not.
    /// A refused command changes nothing.
    pub fn run(
        &mut self,
        invocation: Invocation,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Result<(), Refusal> {
        let checked = invocation.check(&self.facts(cx));
        crate::remote::events::command_ran(
            &invocation,
            checked.as_ref().err().map(ToString::to_string),
            cx,
        );
        checked?;
        self.execute(invocation, window, cx);
        Ok(())
    }

    /// Runs a command named by its id, with arguments as the control server
    /// receives them.
    pub fn run_by_id(
        &mut self,
        id: &str,
        args: &serde_json::Map<String, serde_json::Value>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Result<(), Refusal> {
        self.run(Invocation::parse(id, args)?, window, cx)
    }

    /// Runs a chord's command. A refused chord goes on to the next handler.
    fn run_chord(&mut self, command: Command, window: &mut Window, cx: &mut Context<Self>) {
        if self.run(Invocation::new(command), window, cx).is_err() {
            cx.propagate();
        }
    }

    /// Why `command` cannot run now with its default arguments, for the
    /// tooltip of a control that stays on screen disabled.
    fn refusal(&self, command: Command, cx: &App) -> Option<&'static str> {
        match Invocation::new(command).check(&self.facts(cx)) {
            Err(Refusal::Disabled(reason)) => Some(reason),
            _ => None,
        }
    }

    fn execute(&mut self, invocation: Invocation, window: &mut Window, cx: &mut Context<Self>) {
        use Command::*;
        match invocation.command {
            SidebarResetWidth => {
                self.column.width = px(WindowState::default().sidebar_width);
                self.persist(cx);
            }
            SidebarToggle => self.toggle_sidebar(window, cx),
            SidebarClose => self.close_floating_sidebar(window, cx),
            TreeOpen => {
                if let Some(item) = invocation.item_arg() {
                    self.open_item(&item, window, cx);
                }
            }
            // Refused by their rule: nothing reaches here.
            SearchOpen | WalkStart | JobStop | ProjectSwitch | EntityFrame | EntityIsolate
            | DockWalks | DockLog => {}
            SceneUndo | SceneRedo => {
                let kind = if invocation.command == SceneUndo {
                    service::model::StepKind::Undo
                } else {
                    service::model::StepKind::Redo
                };
                if let Item::Study(scene) = navigation::current(cx) {
                    self.step(scene, kind, cx);
                }
            }
            TreeFold => {
                if let Some(group) = invocation.text_arg("group") {
                    self.fold_tree(group, cx);
                }
            }
            OutlinerFilter => {
                let search = invocation.text_arg("text").unwrap_or_default().to_string();
                self.search_outliner(&search, window, cx);
            }
            OutlinerFold => {
                if let Some(group) = invocation.text_arg("group") {
                    self.fold_outliner(group, cx);
                }
            }
            OutlinerMore => {
                if let Some(group) = invocation.text_arg("group") {
                    self.more_outliner(group);
                }
            }
            ViewportBoard | ViewportLive | ViewportMap => {
                if let Some(mode) = ViewportMode::of(invocation.command) {
                    navigation::set_viewport(mode, cx);
                    self.focus_board = mode == ViewportMode::Board;
                }
            }
            LivePlay => {
                navigation::set_viewport(ViewportMode::Live, cx);
                self.focus_board = false;
                let item = navigation::current(cx);
                let content = crate::library::content(cx);
                if let Err(error) = live::play(&item, &content, window, cx) {
                    log::warn!("live: {error}");
                    live::failed(&item, error, cx);
                }
            }
            LiveStop => live::stop(cx),
            LivePause => live::pause(invocation.paused_arg(), cx),
            LiveSpeed => {
                if let Some(scale) = invocation.speed_arg() {
                    live::speed(scale, cx);
                }
            }
            LiveMeasure => live::measure(cx),
            InspectorTab => {
                if let Some(tab) = invocation.inspector_tab_arg() {
                    self.panel.tab = tab;
                }
            }
            OutlinerSelect => {
                if let Some(entity) = invocation.text_arg("entity") {
                    self.select_entity(entity, cx);
                }
            }
            OutlinerClear => self.clear_selection(cx),
            DockTab => {
                if let Some(tab) = invocation.dock_tab_arg() {
                    self.show_dock_tab(tab, cx);
                }
            }
            DockToggle => self.toggle_dock(window, cx),
            DockResetHeight => {
                self.dock.height = px(WindowState::default().dock_height);
                self.persist(cx);
            }
            ChangesDisclose => {
                if let Some(change) = invocation.text_arg("change") {
                    self.disclose_change(change, cx);
                }
            }
            ChangeRevert => {
                if let Some((scene, change)) = invocation.change_target(&self.facts(cx)) {
                    self.revert(scene, change, cx);
                }
            }
            EntityRevert => {
                let facts = self.facts(cx);
                if let (Item::Study(scene), Some(change)) = (&facts.item, facts.entity_change) {
                    self.revert(scene.clone(), change, cx);
                }
            }
            EntitySet => {
                let facts = self.facts(cx);
                if let (Item::Study(scene), Some(entity), Some((rev, _)), Some(key), Some(value)) = (
                    &facts.item,
                    facts.selected.clone(),
                    facts.scene_style.clone(),
                    invocation.text_arg("key").map(str::to_string),
                    invocation.value_arg(),
                ) && let Some(library) = crate::library::global(cx)
                {
                    let scene = scene.clone();
                    library.update(cx, |library, cx| {
                        library.set_param(scene, entity, key, value, rev, cx)
                    });
                }
            }
            ChangeDiff => {
                if let Some((scene, change)) = invocation.change_target(&self.facts(cx)) {
                    self.show_change(&scene, &change, window, cx);
                }
            }
            TreePlaces => self.toggle_places(cx),
            GalleryOpen => self.open_gallery(cx),
            GalleryClose => self.close_gallery(window, cx),
            GallerySection => {
                if let Some(section) = invocation.section_arg() {
                    self.show_gallery_section(section, cx);
                }
            }
            AppearanceSet => {
                if let Some(preference) = invocation.appearance_arg() {
                    crate::appearance::choose(preference, cx);
                }
            }
            SettingsOpen => self.open_settings(cx),
            BoardNextView | BoardPreviousView | BoardNextLight | BoardPreviousLight | BoardShow
            | BoardRun => {
                self.move_board(&invocation, cx);
                self.want_open_item(cx);
            }
            ActivityFilter => {
                if let Some(filter) = invocation.filter_arg() {
                    self.activity.filter = filter;
                }
            }
            ActivityOpen => {
                if let Some(entry) = invocation.entry_arg() {
                    self.open_entry(entry, window, cx);
                }
            }
            ListNext | ListPrevious | ListFirst | ListLast => {
                self.walk_list(&invocation, window, cx)
            }
            ServiceReconnect => self.reconnect_service(cx),
            DeliverablesOpen => self.open_item(&Item::Deliverables, window, cx),
            DeliverablesFilter => {
                if let Some(filter) = invocation.deliverable_filter_arg() {
                    self.deliverables.filter = filter;
                    self.deliverables.chosen = None;
                    self.want_deliverables(cx);
                }
            }
            DeliverablesSelect => {
                if let Some(id) = invocation.text_arg("deliverable") {
                    self.select_deliverable(id);
                    self.want_deliverables(cx);
                }
            }
            DeliverableStation => {
                if let Some(station) = invocation.text_arg("station") {
                    self.show_station(station, cx);
                    self.want_deliverables(cx);
                }
            }
            DeliverableJudge => self.judge_deliverable(&invocation, window, cx),
            DeliverablePlay => self.play_deliverable(window, cx),
            VerdictScope => {
                if let Some(on) = invocation.verdict_on_arg() {
                    self.verdict.on = on;
                }
            }
            VerdictGive => self.give_verdict(&invocation, window, cx),
            VerdictsShow => {
                if let Some(list) = invocation.verdict_list_arg() {
                    self.verdict.list = list;
                }
            }
            MapLayer => {
                if let Some(layer) = invocation.text_arg("layer") {
                    self.map.toggle(layer);
                }
            }
            MapGo => self.map_go(invocation.text_arg("place"), cx),
            StyleChoose => {
                let facts = self.facts(cx);
                if let (Some(name), Some(style), Some((rev, _))) = (
                    navigation::current(cx).study().map(str::to_string),
                    invocation.text_arg("style").map(str::to_string),
                    facts.scene_style,
                ) && let Some(library) = crate::library::global(cx)
                {
                    library.update(cx, |library, cx| library.choose_style(name, style, rev, cx));
                }
            }
            RenderStart => {
                if let Some(name) = navigation::current(cx).study().map(str::to_string)
                    && let Some(library) = crate::library::global(cx)
                {
                    library.update(cx, |library, cx| library.render(name, cx));
                }
            }
            PairStart => self.start_pairs(window, cx),
            PairLeft | PairRight | PairEqual => self.answer_pair(&invocation, cx),
            PairStop => self.stop_pairs(window, cx),
        }
        cx.notify();
    }

    /// Opens `item` in the window. Hideout's floating sidebar closes when a
    /// chat opens from it; so does this one.
    fn open_item(&mut self, item: &Item, window: &mut Window, cx: &mut Context<Self>) {
        navigation::open(item, cx);
        if self.layout.floats && self.column.open_over {
            self.close_floating_sidebar(window, cx);
        }
        self.want_open_item(cx);
    }
}

impl Shell {
    /// The sidebar: its header, the search field and the project tree.
    fn sidebar(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let colors = cx.theme().colors;
        div()
            .w_full()
            .h_full()
            .flex_none()
            .flex()
            .flex_col()
            .bg(colors.sidebar_tint)
            // The brand and settings (`sidebar_header`).
            .child(self.sidebar_header(cx))
            .child(self.search_field(cx))
            .child(self.tree_list(cx))
            .automation(Node::new("sidebar", Role::Region, "Project"))
    }

    /// Everything above the status bar: the sidebar and the main column,
    /// with the sidebar's edge and its float over the main column.
    fn frame(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let main = self.main_column(window, cx);
        div()
            .relative()
            .flex_1()
            .min_h_0()
            .w_full()
            .flex()
            .children(self.sidebar_column(cx))
            .child(main)
            // The sidebar's edge is dragged to resize it (see `sidebar`).
            .children(self.sidebar_edge(window, cx))
            // Over the main column, while the window has no room for the sidebar.
            .children(self.floating_sidebar(cx))
    }

    /// The toolbar over the open item's view.
    fn main_column(&mut self, window: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        let colors = cx.theme().colors;
        let item = navigation::current(cx);
        let content = crate::library::content(cx);
        let title = tree::title(&item, &content);
        let body = match &item {
            Item::Overview => self.overview_page(&content, window, cx),
            Item::Styles => self.styles_page(&content, cx),
            Item::Deliverables => self.deliverables_page(&content, window, cx),
            _ => self.editor(&item, &content, window, cx),
        };
        div()
            .relative()
            .flex_1()
            .min_w_0()
            .h_full()
            .flex()
            .flex_col()
            .bg(colors.surface)
            .when(self.column.glide.drawn(), |area| area.border_l_1())
            .border_color(colors.hairline())
            // A press beside the floating sidebar puts it away (`sidebar`).
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|this, _, window, cx| this.close_floating_sidebar(window, cx)),
            )
            .child(title_bar::PaneHeader::new(
                self.toolbar(&item, &content, cx),
                true,
            ))
            .child(body)
            .automation(Node::new("main", Role::Region, title))
            .into_any_element()
    }

    /// A study, a zone or a place: the viewport and the dock, beside the
    /// right panel.
    fn editor(
        &mut self,
        item: &Item,
        content: &crate::library::Content,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let centre = div()
            .relative()
            .flex_1()
            .min_w_0()
            .h_full()
            .flex()
            .flex_col()
            .child(self.viewport(item, content, window, cx))
            .child(self.dock_view(item, content, window, cx));
        div()
            .flex_1()
            .min_h_0()
            .flex()
            .child(centre)
            .when(self.layout.panel_shows(), |row| {
                row.child(self.right_panel(item, content, window, cx))
            })
            .into_any_element()
    }
}

impl Render for Shell {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        crate::remote::perf::frame_started(window, cx);
        self.note_the_keyboard(window, cx);
        // The rows and the board that wait for the keyboard (`lists`), and
        // what the open item shows, asked of the library.
        self.settle_lists(window, cx);
        self.want_open_item(cx);
        // What the window's size allows in this frame (see `layout`).
        self.measure_layout(window);
        // Where the sidebar column stands in this frame (see `sidebar`).
        self.glide_sidebar(window, cx);
        self.measure_panel();
        let colors = cx.theme().colors;
        // The gallery covers the whole window while it shows.
        let gallery = self.gallery_view(cx);
        let covered = gallery.is_some();
        let frame = (!covered).then(|| self.frame(window, cx).into_any_element());
        let status = (!covered).then(|| self.status_bar(cx));
        let pill = match self.pill_anchor(cx) {
            Some(anchor) => UndoPillHost::new().over(&anchor),
            None => UndoPillHost::new(),
        };

        div()
            .relative()
            .size_full()
            .flex()
            .flex_col()
            .track_focus(&self.focus)
            // Every chord of the command table arrives here.
            .on_action(cx.listener(|this, action: &RunCommand, window, cx| {
                this.run_chord(action.0, window, cx)
            }))
            // An edge is dragged from anywhere once grabbed, so the whole window listens.
            .on_mouse_move(cx.listener(|this, event: &MouseMoveEvent, _, cx| {
                let Some(resize) = this.resizing else { return };
                if event.pressed_button != Some(MouseButton::Left) {
                    // The release went somewhere the window did not see.
                    this.end_resize(cx);
                } else {
                    match resize {
                        Resize::Sidebar => {
                            // Stops where the main column would fall under its minimum.
                            let room = this.layout.sidebar_room();
                            this.column.width = sidebar::clamp_width(event.position.x.min(room));
                        }
                        Resize::Dock => this.drag_dock(event.position.y),
                    }
                }
                cx.notify();
            }))
            .on_mouse_up(
                MouseButton::Left,
                cx.listener(|this, _, _, cx| this.end_resize(cx)),
            )
            .text_color(colors.text)
            .font_family(ui::fonts::SANS)
            .text_size(text::BODY.0)
            .line_height(text::BODY.1)
            .children(gallery)
            .children(frame)
            .children(status)
            // The window's transient surfaces, drawn above everything else
            // in their overlay layers; toasts keep clear of the title bar.
            .child(ToastStack::new().below(TITLE_BAR_HEIGHT))
            .child(pill)
            .child(AlertHost::new(ALERT_NODE, &self.alerts))
            // Opened by the header's gear and its chord (`settings`).
            .child(self.settings_dialog(cx))
            // Paints after everything else: the end of the frame's measurement.
            .child(crate::remote::perf::frame_probe())
    }
}

/// View tests: the real window, read through its automation tree.
///
/// The tests change the window's state through its commands; no store file
/// is written unless a test installs a profile.
#[cfg(test)]
mod tests;
