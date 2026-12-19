//! The coverage rules of the control surface (doc-007) that run on the real
//! window, mounted headless:
//!
//! - In every state a person can reach ([`every_reachable_view_follows_the_tree_rules`]),
//!   each frame follows the rules of the automation tree: no two nodes share
//!   an id or an element, every control has a label, every id is written
//!   from data without stray spaces or empty parts, every command a node
//!   names is in the table, and every control the pointer acts on reports
//!   hover when the pointer is over it.
//! - Every command of the table runs through the control handler's
//!   `command.run`, the path `appctl run` takes, in a state where it is
//!   enabled, and does what it says: one test per command, each in a window
//!   of its own, and [`every_command_runs_through_the_control_surface`]
//!   checks that the table has no command without one.
//!
//! The rule that no element takes input without a node reads the sources,
//! since GPUI keeps its listeners private: `tests/coverage_sources.rs`.
//!
//! Hideout's module also brings the window into every state of its chats
//! (panes, drafts, requests, the first run, the recovery screen) over its
//! scripted agent server. Here the window reads the answers recorded from
//! the core's real service (`crate::library::fixture`): the views are the
//! overview, the styles, a zone and a place, a data scene in each mode of
//! the viewport with each tab of the inspector and of the dock, a recipe,
//! the sidebar collapsed and floating, the settings and the gallery, and
//! the overview while the service does not answer. A command that is not
//! built yet has its case too: refused with its reason, changing nothing.

use crate::commands::{Command, Facts};
use crate::library::fixture::{LATEST, RECIPE, SCENE};
use crate::remote::{Bridge, install_events};
use crate::shell::Shell;
use crate::testing::{facts, mount_shell, mount_unreachable, run};
use control::Handler as _;
use control::api::{CommandListParams, CommandRunParams};
use gpui_kit::{Bounds, Pixels, Point, TestAppContext, point, px, size};
use serde_json::{Value, json};
use std::collections::BTreeSet;
use ui::automation::{Role, Tree, TreeNode};
use ui::gallery::Section;
use ui::testkit::Harness;

/// The roles a person points at and clicks: each must answer hover.
const POINTED: &[Role] = &[
    Role::Button,
    Role::IconButton,
    Role::Row,
    Role::Tab,
    Role::MenuItem,
    Role::Switch,
    Role::SegmentedOption,
    Role::Select,
    Role::Link,
    Role::Splitter,
];

/// Whether a node covers the window while it shows: a dialog, an alert
/// dialog, or anything that holds the keyboard and the pointer.
fn covers(node: &TreeNode) -> bool {
    matches!(node.role, Role::Dialog | Role::AlertDialog) || node.states.modal
}

/// Whether a control of the gallery rests while it is busy: the design
/// system's busy button, select or action row answers no pointer until its
/// work ends (F-020, SET-32), and the gallery shows each of them busy. A
/// busy row still answers. In the window, busy marks work in progress on a
/// control that still answers, so the window's audit points at every busy
/// control.
fn rests(node: &TreeNode) -> bool {
    node.states.busy && node.role != Role::Row
}

/// The window, with a control handler.
struct World {
    ui: Harness<Shell>,
    bridge: Bridge,
}

fn world(cx: &TestAppContext) -> World {
    let hub = cx.update(install_events);
    let mut ui = mount_shell(cx);
    let bridge = cx.update(|cx| Bridge::new(None, hub, cx));
    ui.frame();
    World { ui, bridge }
}

/// Runs a command to arrange a state; a refusal there is a broken fixture.
#[track_caller]
fn arrange(ui: &mut Harness<Shell>, id: &str, args: Value) {
    if let Err(refusal) = run(ui, id, args) {
        panic!("arranging with `{id}`: {refusal}");
    }
}

/// Narrows the window under the width where the sidebar docks, so it
/// floats over the main column (F-037).
fn narrow(ui: &mut Harness<Shell>) {
    let window = ui.window();
    ui.cx()
        .simulate_window_resize(window, size(px(820.), px(860.)));
    ui.frame();
}

// The tree rules.

/// What the audit of the reachable views found.
#[derive(Default)]
struct Audit {
    views: Vec<String>,
    problems: Vec<String>,
    /// Controls whose hover was checked, once each.
    hovered: BTreeSet<String>,
    /// The views are the component gallery's (see [`rests`]).
    gallery: bool,
}

impl Audit {
    fn view(&mut self, view: &str, ui: &mut Harness<Shell>) {
        let tree = ui.frame();
        self.views.push(view.to_string());
        self.rules(view, &tree);
        self.hover(view, ui, &tree);
    }

    fn problem(&mut self, view: &str, problem: String) {
        self.problems.push(format!("{view}: {problem}"));
    }

    fn rules(&mut self, view: &str, tree: &Tree) {
        for conflict in tree.conflicts() {
            self.problem(view, format!("{conflict:?}"));
        }
        for node in &tree.nodes {
            let id = node.id.as_ref();
            if id.is_empty() || id.trim() != id || id.starts_with('.') || id.ends_with('.') {
                self.problem(view, format!("the id `{id}` is not a dotted path"));
            }
            if node.role.is_interactive() && node.label.trim().is_empty() {
                self.problem(view, format!("`{id}` is a control without a label"));
            }
            if let Some(command) = &node.command
                && Command::from_id(command).is_none()
            {
                self.problem(view, format!("`{id}` names `{command}`, not in the table"));
            }
        }
    }

    /// Points at every control not checked yet and reads its hover flag.
    fn hover(&mut self, view: &str, ui: &mut Harness<Shell>, tree: &Tree) {
        for (id, aim) in targets(tree, self.gallery) {
            if !self.hovered.insert(id.clone()) {
                continue;
            }
            ui.hover(aim);
            match ui.frame().get(&id) {
                Some(node) if !node.states.hovered => self.problem(
                    view,
                    format!("`{id}` does not report hover with the pointer over it"),
                ),
                _ => {}
            }
        }
        // Away from everything, so the next view starts without hover.
        ui.hover(point(px(-1.), px(-1.)));
    }
}

fn rect(node: &TreeNode) -> Bounds<Pixels> {
    Bounds::new(
        point(px(node.bounds.x), px(node.bounds.y)),
        size(px(node.bounds.width), px(node.bounds.height)),
    )
}

/// Whether a node is an overlay's surface: drawn at the window's root, above
/// and outside its owner, though it keeps its owner's place in the tree.
fn floats(node: &TreeNode) -> bool {
    covers(node) || node.role == Role::Menu
}

/// The part of a node its ancestors let through, up to the overlay it is
/// drawn in, if any: an overlay is not clipped by its owner.
fn visible(tree: &Tree, node: &TreeNode) -> Option<Bounds<Pixels>> {
    let mut area = rect(node);
    let mut current = node;
    while !floats(current) {
        let Some(ancestor) = current.parent.as_deref().and_then(|id| tree.get(id)) else {
            break;
        };
        area = area.intersect(&rect(ancestor));
        current = ancestor;
    }
    (area.size.width > px(1.) && area.size.height > px(1.)).then_some(area)
}

fn within(tree: &Tree, node: &TreeNode, ancestor: &str) -> bool {
    tree.subtree(ancestor)
        .iter()
        .any(|inside| inside.id == node.id)
}

/// The controls the pointer can reach in this frame, and where to aim. A
/// dialog covers everything outside it, and a menu what lies under it.
fn targets(tree: &Tree, gallery: bool) -> Vec<(String, Point<Pixels>)> {
    let dialogs: Vec<&TreeNode> = tree.nodes.iter().filter(|node| covers(node)).collect();
    let menus: Vec<&TreeNode> = tree
        .nodes
        .iter()
        .filter(|node| node.role == Role::Menu)
        .collect();
    tree.nodes
        .iter()
        .filter(|node| POINTED.contains(&node.role))
        .filter(|node| !node.states.disabled && !node.states.clipped)
        .filter(|node| !(gallery && rests(node)))
        .filter(|node| dialogs.iter().all(|dialog| within(tree, node, &dialog.id)))
        .filter_map(|node| {
            let area = visible(tree, node)?;
            // A menu that scrolls fades the item cut by its edge, which
            // takes the pointer: only an item shown whole is aimed at.
            // Hideout's menus never scroll in its audit; the run picker's
            // does, with thirteen runs.
            let whole = rect(node);
            let in_menu = menus.iter().any(|menu| within(tree, node, &menu.id));
            if in_menu && area.size.height + px(0.5) < whole.size.height {
                return None;
            }
            let aim = area.center();
            let covered = menus
                .iter()
                .any(|menu| !within(tree, node, &menu.id) && rect(menu).contains(&aim));
            (!covered).then(|| (node.id.to_string(), aim))
        })
        .collect()
}

impl Audit {
    #[track_caller]
    fn assert_clean(&self) {
        assert!(
            self.problems.is_empty(),
            "the views break the coverage rules:\n{}",
            self.problems.join("\n")
        );
    }

    #[track_caller]
    fn assert_pointed(&self, ids: &[&str]) {
        for id in ids {
            assert!(
                self.hovered.contains(*id),
                "the audit never pointed at `{id}`"
            );
        }
    }
}

/// Brings the window into every state a person can reach and audits each
/// frame. The list of views is the coverage: a new view joins it here.
#[gpui_kit::test]
fn every_reachable_view_follows_the_tree_rules(cx: &mut TestAppContext) {
    let mut audit = Audit::default();
    let mut ui = mount_shell(cx);
    ui.frame();
    let study = format!("study:{SCENE}");
    let recipe = format!("study:{RECIPE}");
    let items: Vec<String> = ui.read(|shell, cx| shell.control_state(cx))["navigation"]["items"]
        .as_array()
        .unwrap()
        .iter()
        .map(|item| item.as_str().unwrap().to_string())
        .collect();
    let zone = items
        .iter()
        .find(|item| item.starts_with("zone:"))
        .unwrap()
        .clone();
    let place = items
        .iter()
        .find(|item| item.starts_with("place:"))
        .unwrap()
        .clone();

    for scheme in ["dark", "light"] {
        arrange(&mut ui, "appearance.set", json!({ "appearance": scheme }));
        ui.advance(std::time::Duration::from_millis(400));
        // The pages, a zone and a place.
        for item in ["overview", "styles", zone.as_str(), place.as_str()] {
            arrange(&mut ui, "tree.open", json!({ "item": item }));
            audit.view(&format!("{item}, {scheme}"), &mut ui);
        }
        arrange(&mut ui, "tree.places", json!({}));
        audit.view(&format!("places unfolded, {scheme}"), &mut ui);
        arrange(&mut ui, "tree.places", json!({}));
        arrange(&mut ui, "tree.fold", json!({ "group": "zone-d" }));
        arrange(&mut ui, "tree.fold", json!({ "group": "places" }));
        audit.view(&format!("zone folders, places folded, {scheme}"), &mut ui);
        arrange(&mut ui, "tree.fold", json!({ "group": "places" }));
        arrange(&mut ui, "tree.fold", json!({ "group": "zone-d" }));
        // A data scene in each mode of the viewport, each tab of the
        // inspector and each tab of the dock.
        arrange(&mut ui, "tree.open", json!({ "item": study }));
        for mode in ["board", "live", "map"] {
            arrange(&mut ui, &format!("viewport.{mode}"), json!({}));
            audit.view(&format!("{study} {mode}, {scheme}"), &mut ui);
        }
        arrange(&mut ui, "viewport.board", json!({}));
        arrange(&mut ui, "outliner.select", json!({ "entity": "noyer" }));
        for tab in ["details", "style", "place"] {
            arrange(&mut ui, "inspector.tab", json!({ "tab": tab }));
            audit.view(&format!("{study} inspector {tab}, {scheme}"), &mut ui);
        }
        arrange(&mut ui, "inspector.tab", json!({ "tab": "details" }));
        arrange(&mut ui, "outliner.more", json!({ "group": "trees" }));
        arrange(&mut ui, "outliner.fold", json!({ "group": "buildings" }));
        audit.view(&format!("{study} outliner unfolded, {scheme}"), &mut ui);
        arrange(&mut ui, "outliner.fold", json!({ "group": "buildings" }));
        arrange(&mut ui, "outliner.more", json!({ "group": "trees" }));
        arrange(&mut ui, "outliner.filter", json!({ "text": "haie" }));
        arrange(&mut ui, "outliner.select", json!({ "entity": "moulin" }));
        audit.view(&format!("{study} outliner searched, {scheme}"), &mut ui);
        arrange(&mut ui, "outliner.filter", json!({}));
        arrange(&mut ui, "outliner.select", json!({ "entity": "noyer" }));
        for filter in ["changes", "renders", "styles", "failures", "all"] {
            arrange(&mut ui, "activity.filter", json!({ "filter": filter }));
            audit.view(&format!("activity {filter}, {scheme}"), &mut ui);
        }
        arrange(&mut ui, "dock.tab", json!({ "tab": "changes" }));
        audit.view(&format!("{study} changes, {scheme}"), &mut ui);
        arrange(&mut ui, "changes.disclose", json!({ "change": "c1" }));
        audit.view(&format!("{study} changes, c1 disclosed, {scheme}"), &mut ui);
        arrange(&mut ui, "changes.disclose", json!({ "change": "c1" }));
        for tab in ["runs", "jobs", "verdicts"] {
            arrange(&mut ui, "dock.tab", json!({ "tab": tab }));
            audit.view(&format!("{study} {tab}, {scheme}"), &mut ui);
        }
        arrange(&mut ui, "dock.toggle", json!({}));
        audit.view(&format!("{study} dock hidden, {scheme}"), &mut ui);
        arrange(&mut ui, "dock.toggle", json!({}));
        arrange(&mut ui, "dock.tab", json!({ "tab": "activity" }));
        // A recipe.
        arrange(&mut ui, "tree.open", json!({ "item": recipe }));
        audit.view(&format!("{recipe}, {scheme}"), &mut ui);
    }
    // The run picker's menu open over the board.
    arrange(&mut ui, "tree.open", json!({ "item": study }));
    ui.click("viewport.board.run");
    ui.advance(std::time::Duration::from_millis(400));
    audit.view("run picker open", &mut ui);
    ui.press("escape");
    ui.advance(std::time::Duration::from_millis(400));

    // The sidebar collapsed: the way back in the toolbar.
    arrange(&mut ui, "sidebar.toggle", json!({}));
    ui.advance(ui::motion::duration::GLIDE * 3);
    audit.view("sidebar collapsed", &mut ui);
    arrange(&mut ui, "sidebar.toggle", json!({}));
    ui.advance(ui::motion::duration::GLIDE * 3);

    // The settings over the window.
    arrange(&mut ui, "settings.open", json!({}));
    ui.advance(std::time::Duration::from_millis(400));
    audit.view("settings open", &mut ui);
    ui.press("escape");
    ui.advance(std::time::Duration::from_millis(400));

    // A narrow window: the sidebar away, then open over the main column.
    narrow(&mut ui);
    ui.advance(ui::motion::duration::GLIDE * 3);
    audit.view("narrow window", &mut ui);
    arrange(&mut ui, "sidebar.toggle", json!({}));
    ui.advance(ui::motion::duration::GLIDE * 3);
    audit.view("narrow window, sidebar over the main column", &mut ui);
    arrange(&mut ui, "sidebar.close", json!({}));
    ui.advance(ui::motion::duration::GLIDE * 3);
    arrange(&mut ui, "tree.open", json!({ "item": "overview" }));
    audit.view("narrow window, overview", &mut ui);

    audit.assert_clean();
    let study_row = format!("sidebar.tree.study-{SCENE}");
    // The first card: the data scene's is below the fold at this size.
    let card = "overview.card.study-v01_tour_de_guet";
    let run = format!("dock.runs.{LATEST}");
    audit.assert_pointed(&[
        "sidebar.hide",
        "sidebar.settings",
        "sidebar.edge",
        "sidebar.tree.overview",
        "sidebar.tree.styles",
        "sidebar.places.more",
        "sidebar.group.zones",
        "sidebar.zones.zone-d",
        &study_row,
        "toolbar.sidebar",
        "viewport.modes.live",
        "viewport.board.run",
        "viewport.board.view",
        "viewport.board.strip.matin-de-brume.champs",
        "panel.outliner.noyer",
        "panel.outliner.group.trees",
        "panel.inspector.tabs.style",
        "dock.tabs.changes",
        "dock.toggle",
        "dock.edge",
        "dock.changes.c11",
        &run,
        "dock.activity.filters.renders",
        "dock.activity.feed.39",
        card,
        "settings.appearance.system",
        "settings.action.done",
        "titlebar.close",
    ]);
    println!(
        "{} views audited, {} controls pointed at",
        audit.views.len(),
        audit.hovered.len()
    );
}

/// The window while the service does not answer, in both schemes: what
/// failed and Try again, never an empty list that looks normal.
#[gpui_kit::test]
fn the_unreachable_views_follow_the_tree_rules(cx: &mut TestAppContext) {
    let mut audit = Audit::default();
    let mut ui = mount_unreachable(cx);
    ui.frame();
    for scheme in ["dark", "light"] {
        arrange(&mut ui, "appearance.set", json!({ "appearance": scheme }));
        ui.advance(std::time::Duration::from_millis(400));
        audit.view(&format!("overview unreachable, {scheme}"), &mut ui);
    }
    audit.assert_clean();
    audit.assert_pointed(&["overview.cards.service.retry"]);
}

/// Audits the gallery's page from its top down, a screen at a time, until
/// the section's region stops moving.
fn audit_page(audit: &mut Audit, view: &str, region: &str, ui: &mut Harness<Shell>) {
    for screen in 0..12 {
        audit.view(&format!("{view}, screen {}", screen + 1), ui);
        let top = |ui: &mut Harness<Shell>| ui.frame().get(region).map(|node| node.bounds.y);
        let before = top(ui);
        ui.scroll("gallery.page", point(px(0.), px(-600.)));
        if top(ui) == before {
            break;
        }
    }
}

/// The component gallery: every section in both schemes, from its top to its
/// end, then the surfaces its live sections open (a menu, a dialog, an
/// alert, toasts and the undo pill), under the same rules.
#[gpui_kit::test]
fn the_gallery_follows_the_tree_rules(cx: &mut TestAppContext) {
    let mut audit = Audit {
        gallery: true,
        ..Audit::default()
    };
    let mut ui = mount_shell(cx);
    arrange(&mut ui, "gallery.open", json!({}));
    for scheme in [ui::Scheme::Dark, ui::Scheme::Light] {
        cx.update(|cx| crate::appearance::apply(scheme, cx));
        for section in Section::ALL {
            arrange(
                &mut ui,
                "gallery.section",
                json!({ "section": section.key() }),
            );
            // Past the loaders' delay, so they are drawn.
            ui.advance(std::time::Duration::from_millis(400));
            let view = format!("gallery {}, {scheme:?}", section.key());
            audit_page(
                &mut audit,
                &view,
                &format!("gallery.{}", section.key()),
                &mut ui,
            );
        }
    }

    arrange(&mut ui, "gallery.section", json!({ "section": "overlay" }));
    ui.click("gallery.overlay.actions");
    ui.advance(std::time::Duration::from_millis(400));
    audit.view("gallery menu open", &mut ui);
    ui.press("escape");
    arrange(&mut ui, "gallery.section", json!({ "section": "dialogs" }));
    ui.click("gallery.dialogs.settings");
    ui.advance(std::time::Duration::from_millis(400));
    audit.view("gallery dialog open", &mut ui);
    ui.click("gallery.dialogs.settings.dialog.action.cancel");
    ui.advance(std::time::Duration::from_millis(400));
    ui.click("gallery.dialogs.confirm");
    ui.advance(std::time::Duration::from_millis(400));
    audit.view("gallery alert open", &mut ui);
    ui.press("escape");
    ui.advance(std::time::Duration::from_millis(400));
    arrange(&mut ui, "gallery.section", json!({ "section": "toast" }));
    ui.click("gallery.toast.warning");
    ui.click("gallery.toast.delete");
    ui.advance(std::time::Duration::from_millis(400));
    audit.view("gallery toast and pill", &mut ui);

    audit.assert_clean();
    // The audit reached what it is about: a section's live controls, the
    // window's toast stack and pill, a dialog and an alert.
    audit.assert_pointed(&[
        "gallery.nav.buttons",
        "gallery.scheme.light",
        "gallery.close",
        "gallery.buttons.busy.toggle",
        "gallery.choices.machine",
        "gallery.overlay.actions",
        "gallery.overlay.menu.actions.item.open",
        "gallery.dialogs.settings.dialog.action.save",
        "gallery.dialogs.alert.action.delete",
        "undo-pill.undo",
    ]);
    println!(
        "{} gallery views audited, {} controls pointed at",
        audit.views.len(),
        audit.hovered.len()
    );
}

// The command rule.

/// What a command changes, read before and after it runs.
struct Seen {
    facts: Facts,
    state: Value,
    tree: Tree,
}

async fn seen(world: &mut World) -> Seen {
    let state = world.bridge.state().await.unwrap();
    Seen {
        facts: facts(&mut world.ui),
        state,
        tree: world.ui.frame(),
    }
}

type Arrange = fn(&mut World);
type Effect = fn(&Seen, &Seen) -> bool;

/// One command, the state it runs in, and what it must change. A command
/// that is not built yet is refused with its reason and changes nothing.
struct Case {
    command: Command,
    args: Value,
    arrange: Arrange,
    effect: Effect,
    refused: bool,
}

fn case(command: Command, args: Value, arrange: Arrange, effect: Effect) -> Case {
    Case {
        command,
        args,
        arrange,
        effect,
        refused: false,
    }
}

/// A command that is not built: in the real context where it would run,
/// listed disabled with its reason, refused, and nothing changes.
fn refused(command: Command) -> Case {
    Case {
        command,
        args: json!({}),
        arrange: open_scene,
        effect: |before, after| {
            before.state["navigation"] == after.state["navigation"]
                && before.state["board"] == after.state["board"]
                && before.state["dock"] == after.state["dock"]
        },
        refused: true,
    }
}

fn nothing(_: &mut World) {}

fn gallery_open(world: &mut World) {
    arrange(&mut world.ui, "gallery.open", json!({}));
}

/// The data scene open, on its board.
fn open_scene(world: &mut World) {
    arrange(
        &mut world.ui,
        "tree.open",
        json!({ "item": format!("study:{SCENE}") }),
    );
    world.ui.frame();
}

/// The data scene open, the application writing as the person: what the
/// service's discovery gives an application the person started. The test's
/// library has no service, so a write stays under way.
fn open_scene_writing(world: &mut World) {
    open_scene(world);
    world.ui.update(|_, _, cx| {
        let library = crate::library::global(cx).expect("the test's library");
        library.update(cx, |library, cx| {
            library.set_writes(crate::library::Writes::As("joueur".into()));
            cx.notify();
        });
    });
    world.ui.frame();
}

/// The data scene open and writing, its last change undone: the core names
/// the undo its Redo reverts (the recordings have none).
fn open_scene_undone(world: &mut World) {
    open_scene_writing(world);
    world.ui.update(|_, _, cx| {
        let library = crate::library::global(cx).expect("the test's library");
        library.update(cx, |library, cx| {
            let place = library
                .content_mut()
                .places
                .get_mut(SCENE)
                .expect("the scene is recorded");
            if let crate::library::Load::Ready(Some(scene)) = &mut place.scene {
                let scene = std::sync::Arc::make_mut(scene);
                scene.undo = None;
                scene.redo = Some(service::model::Step {
                    id: "c12".into(),
                    label: "annule « le style « doux_fleurs » »".into(),
                    actor: "joueur".into(),
                });
            }
            cx.notify();
        });
    });
    world.ui.frame();
}

/// The deliverables recorded, newest first: both wait for a verdict.
const MINE_DELIVERABLE: &str = "20261218-085450-c-mine";
const CREUX_DELIVERABLE: &str = "20261218-085446-g-creux-des-verriers";

/// The Deliverables page open, the mine's deliverable shown.
fn open_deliverables(world: &mut World) {
    arrange(&mut world.ui, "deliverables.open", json!({}));
    world.ui.frame();
}

/// The Deliverables page open, the application writing as the person.
fn open_deliverables_writing(world: &mut World) {
    open_deliverables(world);
    world.ui.update(|_, _, cx| {
        let library = crate::library::global(cx).expect("the test's library");
        library.update(cx, |library, cx| {
            library.set_writes(crate::library::Writes::As("joueur".into()));
            cx.notify();
        });
    });
    world.ui.frame();
}

/// The data scene open, a blind pair of its latest run drawn: the
/// arrival under its two lights.
fn open_pair(world: &mut World) {
    open_scene(world);
    world.ui.update(|_, _, cx| {
        let library = crate::library::global(cx).expect("the test's library");
        library.update(cx, |library, cx| {
            let side = |light: &str| service::model::PairSide {
                name: SCENE.into(),
                run: LATEST.into(),
                light: light.into(),
                view: "arrivee".into(),
                file: format!("{light}__arrivee.png"),
            };
            library.content_mut().pairing = Some(crate::library::Pairing {
                name: SCENE.into(),
                pair: crate::library::Load::Ready(Some(service::model::BlindPair {
                    left: side("matin-de-brume"),
                    right: side("fin-d-apres-midi"),
                })),
                answered: Vec::new(),
            });
            cx.notify();
        });
    });
    world.ui.frame();
}

/// A blind pair drawn, the application writing as the person.
fn open_pair_writing(world: &mut World) {
    open_pair(world);
    world.ui.update(|_, _, cx| {
        let library = crate::library::global(cx).expect("the test's library");
        library.update(cx, |library, cx| {
            library.set_writes(crate::library::Writes::As("joueur".into()));
            cx.notify();
        });
    });
    world.ui.frame();
}

/// An answer on the pair stays under way: the test's library has no service.
fn answering(before: &Seen, after: &Seen) -> bool {
    before.state["service"]["judging"] == Value::Null
        && after.state["service"]["judging"] == json!(format!("pair:{SCENE}"))
        && after.facts.write_refusal == Some(crate::commands::WRITING)
        && after.state["pair"]["view"] == json!("arrivee")
}

/// The data scene open on its board, the dock on Verdicts.
fn open_verdicts(world: &mut World) {
    open_scene(world);
    arrange(&mut world.ui, "dock.tab", json!({ "tab": "verdicts" }));
    world.ui.frame();
}

/// The first zone open: nothing renders it.
fn open_zone(world: &mut World) {
    let zone = item(&world.ui.read(|shell, cx| shell.control_state(cx)), "zone:");
    arrange(&mut world.ui, "tree.open", json!({ "item": zone }));
    world.ui.frame();
}

/// The first zone open in Live, a stand-in game running with a stand-in
/// remote that answers pause, speed and the measure.
fn game_running(world: &mut World) {
    open_zone(world);
    arrange(&mut world.ui, "viewport.live", json!({}));
    let (remote, _) = live::remote::fake::serve(vec![
        ("/pause", r#"{"ok":true,"paused":true}"#.into()),
        ("/speed", r#"{"ok":true,"scale":0.5}"#.into()),
        ("/perf", crate::shell::live::tests::PERF.into()),
    ]);
    let zone = item(&world.ui.read(|shell, cx| shell.control_state(cx)), "zone:");
    world.ui.update(|_, _, cx| {
        crate::shell::live::attach_stand_in(zone, Some(remote), cx);
    });
    world.ui.frame();
}

/// The mine running in Live with a stand-in remote that puts the walker
/// down, and its Map shown.
fn mine_mapped(world: &mut World) {
    const MINE: &str = "zone:dedale/c-mine";
    arrange(&mut world.ui, "tree.open", json!({ "item": MINE }));
    world.ui.frame();
    arrange(&mut world.ui, "viewport.live", json!({}));
    let (remote, _) = live::remote::fake::serve(vec![(
        "/teleport",
        r#"{"ok":true,"on_floor":true,"walker":{"feet":[-26.0,14.0,-8.0],"heading_deg":0.0}}"#
            .into(),
    )]);
    world.ui.update(|_, _, cx| {
        crate::shell::live::attach_stand_in(MINE.to_string(), Some(remote), cx);
    });
    arrange(&mut world.ui, "viewport.map", json!({}));
    world.ui.frame();
    let state = world.ui.read(|shell, cx| shell.control_state(cx));
    let at = &state["map"]["entities"]["recette"];
    let (x, y) = (at[0].as_f64().unwrap(), at[1].as_f64().unwrap());
    world.ui.click(point(px(x as f32), px(y as f32)));
    world.ui.frame();
}

/// A click on Go there runs `map.go` on the picked place: the press does
/// not reach the Map under the button, which would take it for bare ground
/// and clear the pick before the release (seen on the mine, 18 December
/// 2026). A click on a layer's chip keeps the pick too.
#[gpui_kit::test]
fn a_click_on_go_there_keeps_the_pick_and_goes(cx: &mut TestAppContext) {
    let mut world = world(cx);
    mine_mapped(&mut world);
    let picked = |world: &mut World| {
        world.ui.read(|shell, cx| shell.control_state(cx))["map"]["selected"].clone()
    };
    assert_eq!(picked(&mut world), json!("recette"));
    world.ui.click("viewport.map.layers.grid");
    world.ui.frame();
    assert_eq!(
        picked(&mut world),
        json!("recette"),
        "a layer's chip cleared the pick"
    );
    world.ui.click("viewport.map.go");
    world.ui.frame();
    assert_eq!(
        picked(&mut world),
        json!("recette"),
        "Go there cleared the pick"
    );
    // The stand-in remote's answer puts the walker where it says.
    cx.run_until_parked();
    world.ui.frame();
    let live = world.ui.read(|shell, cx| shell.control_state(cx))["live"].clone();
    assert_eq!(live["walker"]["feet"], json!([-26.0, 14.0, -8.0]), "{live}");
}

/// The first item of the tree whose key starts with `prefix`.
fn item(state: &Value, prefix: &str) -> String {
    state["navigation"]["items"]
        .as_array()
        .unwrap()
        .iter()
        .filter_map(Value::as_str)
        .find(|item| item.starts_with(prefix))
        .unwrap()
        .to_string()
}

/// A field of the open study's board, as state.get reports it.
fn board(seen: &Seen, field: &str) -> Value {
    seen.state["board"][field].clone()
}

/// A group of the Outliner, as state.get reports it.
fn outliner_group(seen: &Seen, key: &str) -> Value {
    seen.state["panel"]["groups"]
        .as_array()
        .and_then(|groups| groups.iter().find(|group| group["group"] == json!(key)))
        .cloned()
        .unwrap_or(Value::Null)
}

fn opened(seen: &Seen) -> Value {
    seen.state["navigation"]["item"].clone()
}

fn listed(seen: &Seen, index: usize) -> Value {
    seen.state["navigation"]["items"][index].clone()
}

/// The tree's item at `index` open, its row holding the keyboard.
fn hold_row(world: &mut World, index: usize) {
    let items = world.ui.read(|shell, cx| shell.control_state(cx))["navigation"]["items"].clone();
    let key = items[index].as_str().unwrap().to_string();
    arrange(&mut world.ui, "tree.open", json!({ "item": key }));
    world.ui.frame();
    let row = format!("sidebar.tree.{}", crate::navigation::slug(&key));
    world.ui.update(|_, window, cx| {
        let handle = ui::automation::focus_handle(window, &row).unwrap();
        window.focus(&handle, cx);
    });
    world.ui.frame();
    world.ui.frame();
    assert_eq!(
        world.ui.read(|shell, cx| shell.control_state(cx))["lists"]["holder"]["row"],
        json!(row),
        "the row holds the keyboard"
    );
}

fn cases() -> Vec<Case> {
    use Command::*;
    vec![
        case(
            SidebarResetWidth,
            json!({}),
            |world| world.ui.drag("sidebar.edge", point(px(360.), px(400.))),
            |before, after| {
                let default = json!(ui::metrics::SIDEBAR_WIDTH.as_f32());
                before.state["sidebar"]["width"] != default
                    && after.state["sidebar"]["width"] == default
            },
        ),
        case(SidebarToggle, json!({}), nothing, |before, after| {
            before.state["sidebar"]["collapsed"] == json!(false)
                && after.state["sidebar"]["collapsed"] == json!(true)
                && after.facts.sidebar_collapsed
        }),
        // F-037: on a narrow window the sidebar opens over the main column.
        case(
            SidebarClose,
            json!({}),
            |world| {
                narrow(&mut world.ui);
                arrange(&mut world.ui, "sidebar.toggle", json!({}));
            },
            |before, after| before.facts.sidebar_over && !after.facts.sidebar_over,
        ),
        refused(SearchOpen),
        case(
            TreeOpen,
            json!({ "item": format!("study:{SCENE}") }),
            nothing,
            |before, after| {
                opened(before) == json!("overview")
                    && opened(after) == json!(format!("study:{SCENE}"))
                    && board(after, "run") == json!(LATEST)
                    && board(after, "view") == json!("arrivee")
                    && after.tree.contains("viewport.board.stage")
                    && after.tree.contains("panel.outliner.list")
                    && after
                        .tree
                        .get(&format!("sidebar.tree.study-{SCENE}"))
                        .is_some_and(|row| row.states.selected)
            },
        ),
        case(TreePlaces, json!({}), nothing, |before, after| {
            let shown = |seen: &Seen| seen.state["navigation"]["shown"].as_array().unwrap().len();
            before.state["navigation"]["places_unfolded"] == json!(false)
                && after.state["navigation"]["places_unfolded"] == json!(true)
                && shown(after) > shown(before)
                && after
                    .tree
                    .get("sidebar.places.more")
                    .is_some_and(|row| row.label == "Fewer")
        }),
        refused(ProjectSwitch),
        case(
            TreeFold,
            json!({ "group": "studies" }),
            nothing,
            |before, after| {
                before.state["navigation"]["folded"] == json!([])
                    && after.state["navigation"]["folded"] == json!(["studies"])
                    && after
                        .tree
                        .get("sidebar.group.studies")
                        .is_some_and(|header| !header.states.expanded)
                    && !after.tree.contains(&format!("sidebar.tree.study-{SCENE}"))
            },
        ),
        case(DeliverablesOpen, json!({}), nothing, |before, after| {
            opened(before) == json!("overview")
                && opened(after) == json!("deliverables")
                && after.state["deliverables"]["shown"]["id"] == json!(MINE_DELIVERABLE)
                && after.tree.contains("deliverables.detail.judge")
                && after
                    .tree
                    .get("sidebar.tree.deliverables")
                    .is_some_and(|row| row.states.selected)
        }),
        case(
            DeliverablesFilter,
            json!({ "filter": "kept" }),
            open_deliverables,
            |before, after| {
                before.state["deliverables"]["filter"] == json!("waiting")
                    && before.state["deliverables"]["listed"]
                        == json!([MINE_DELIVERABLE, CREUX_DELIVERABLE])
                    && after.state["deliverables"]["filter"] == json!("kept")
                    && after.state["deliverables"]["listed"] == json!([])
                    && after.tree.contains("deliverables.list.empty")
                    && after
                        .tree
                        .get("deliverables.filters.kept")
                        .is_some_and(|chip| chip.states.selected)
            },
        ),
        case(
            DeliverablesSelect,
            json!({ "deliverable": CREUX_DELIVERABLE }),
            open_deliverables,
            |before, after| {
                before.state["deliverables"]["shown"]["id"] == json!(MINE_DELIVERABLE)
                    && after.state["deliverables"]["shown"]["id"] == json!(CREUX_DELIVERABLE)
                    && after.state["deliverables"]["shown"]["station"]
                        == json!("00-sables-retour.png")
                    && after
                        .tree
                        .get(&format!("deliverables.list.{CREUX_DELIVERABLE}"))
                        .is_some_and(|row| row.states.selected)
            },
        ),
        case(
            DeliverableStation,
            json!({ "station": "00-camp.png" }),
            open_deliverables,
            |before, after| {
                before.state["deliverables"]["shown"]["station"] == json!("02-recette-back.png")
                    && after.state["deliverables"]["shown"]["station"] == json!("00-camp.png")
                    && after
                        .tree
                        .get("deliverables.detail.station.00-camp")
                        .is_some_and(|tile| tile.states.selected)
            },
        ),
        // The test's library has no service: the verdict stays under way,
        // and the note field empties.
        case(
            DeliverableJudge,
            json!({ "choice": "keep", "note": "Le carrefour se lit." }),
            open_deliverables_writing,
            |before, after| {
                before.state["service"]["judging"] == Value::Null
                    && after.state["service"]["judging"] == json!(MINE_DELIVERABLE)
                    && after.facts.write_refusal == Some(crate::commands::WRITING)
                    && after.state["deliverables"]["note"] == json!("")
            },
        ),
        // The band judges the light and view the board shows.
        case(
            VerdictScope,
            json!({ "scope": "view" }),
            open_verdicts,
            |before, after| {
                before.state["verdict"]["on"] == json!("run")
                    && before.state["verdict"]["target"]["view"] == Value::Null
                    && after.state["verdict"]["on"] == json!("view")
                    && after.state["verdict"]["target"]["view"] == json!("arrivee")
                    && after
                        .tree
                        .get("dock.verdicts.give.target")
                        .is_some_and(|line| line.label.starts_with("On arrivee"))
            },
        ),
        // The test's library has no service: the verdict stays under way.
        case(
            VerdictGive,
            json!({ "choice": "rework", "note": "La brume mange le moulin." }),
            |world| {
                open_scene_writing(world);
                arrange(&mut world.ui, "dock.tab", json!({ "tab": "verdicts" }));
                world.ui.frame();
            },
            |before, after| {
                before.state["service"]["judging"] == Value::Null
                    && after.state["service"]["judging"] == json!(format!("{SCENE}/{LATEST}"))
                    && after.facts.write_refusal == Some(crate::commands::WRITING)
                    && after.state["verdict"]["note"] == json!("")
            },
        ),
        // The Inspector asks for an entity again.
        case(
            OutlinerClear,
            json!({}),
            |world| {
                open_scene(world);
                arrange(
                    &mut world.ui,
                    "outliner.select",
                    json!({ "entity": "noyer" }),
                );
                world.ui.frame();
            },
            |before, after| {
                before.state["panel"]["selected"] == json!("noyer")
                    && after.state["panel"]["selected"].is_null()
                    && !after.tree.contains("panel.details.id")
            },
        ),
        // The Map of the open study shows its grid; the recorded plan is
        // drawn with its layers' chips.
        case(
            MapLayer,
            json!({ "layer": "grid" }),
            |world| {
                open_scene(world);
                arrange(&mut world.ui, "viewport.map", json!({}));
                world.ui.frame();
            },
            |before, after| {
                before.state["map"]["layers"]["grid"] == json!(false)
                    && after.state["map"]["layers"]["grid"] == json!(true)
                    && after.state["map"]["plan"]["state"] == json!("ready")
                    && after.tree.contains("viewport.map.layers.grid")
                    && after.tree.contains("viewport.map")
            },
        ),
        // The mine runs with a stand-in remote, its Map shows and the
        // Recette is picked by a click, so Go there shows beside the
        // header; given another place, the walker goes there and that
        // place is picked.
        case(
            MapGo,
            json!({ "place": "chantier-haut" }),
            mine_mapped,
            |before, after| {
                before.state["map"]["selected"] == json!("recette")
                    && before.tree.contains("viewport.map.go")
                    && after.state["map"]["selected"] == json!("chantier-haut")
                    && after.state["live"]["state"] == json!("running")
            },
        ),
        // The tab lists the answers on blind pairs: none were recorded.
        case(
            VerdictsShow,
            json!({ "list": "pairs" }),
            open_verdicts,
            |before, after| {
                before.state["verdict"]["list"] == json!("verdicts")
                    && after.state["verdict"]["list"] == json!("pairs")
                    && after.tree.contains("dock.pairs.empty")
                    && !after.tree.contains("dock.verdicts.empty")
            },
        ),
        // The board shows the pair in place of its render; the test's
        // library has no service, so the pair is still being drawn.
        case(PairStart, json!({}), open_scene, |before, after| {
            before.state["pair"] == Value::Null
                && after.state["pair"]["name"] == json!(SCENE)
                && after.state["pair"]["pair"] == json!("loading")
                && after.tree.contains("viewport.pair")
                && !after.tree.contains("viewport.board.stage")
        }),
        case(
            PairLeft,
            json!({ "note": "La brume lit le moulin." }),
            open_pair_writing,
            answering,
        ),
        case(PairRight, json!({}), open_pair_writing, answering),
        case(PairEqual, json!({}), open_pair_writing, answering),
        case(PairStop, json!({}), open_pair, |before, after| {
            before.tree.contains("viewport.pair.left")
                && after.state["pair"] == Value::Null
                && after.tree.contains("viewport.board.stage")
        }),
        case(
            DeliverablePlay,
            json!({}),
            open_deliverables,
            |before, after| {
                opened(before) == json!("deliverables")
                    && opened(after) == json!("zone:dedale/c-mine")
                    && after.state["navigation"]["mode"] == json!("live")
            },
        ),
        // The test's library has no service: the write stays under way,
        // named by the change it reverts.
        case(SceneUndo, json!({}), open_scene_writing, |before, after| {
            before.facts.steps == Some((Some("c11".into()), None))
                && after.state["service"]["writing"] == json!({ "scene": SCENE, "change": "c11" })
                && after.facts.write_refusal == Some(crate::commands::WRITING)
                && after
                    .tree
                    .get("toolbar.undo")
                    .is_some_and(|button| button.states.disabled)
        }),
        case(SceneRedo, json!({}), open_scene_undone, |before, after| {
            before
                .tree
                .get("toolbar.undo")
                .is_some_and(|button| button.states.disabled)
                && after.state["service"]["writing"] == json!({ "scene": SCENE, "change": "c12" })
        }),
        // The test's library has no service: the render stays being
        // queued, which disables Render and every other write.
        case(
            RenderStart,
            json!({}),
            open_scene_writing,
            |before, after| {
                before.state["service"]["queueing"] == Value::Null
                    && after.state["service"]["queueing"] == json!(SCENE)
                    && after.facts.rendering == vec![SCENE.to_string()]
                    && after.facts.write_refusal == Some(crate::commands::WRITING)
                    && after
                        .tree
                        .get("toolbar.render")
                        .is_some_and(|button| button.states.disabled)
            },
        ),
        refused(WalkStart),
        refused(JobStop),
        // The test's library has no service: the style stays being
        // written, named by its style, the picker busy.
        case(
            StyleChoose,
            json!({ "style": "doux" }),
            open_scene_writing,
            |before, after| {
                before
                    .facts
                    .scene_style
                    .as_ref()
                    .map(|(_, style)| style.as_str())
                    == Some("doux_fleurs")
                    && after.state["service"]["writing"]
                        == json!({ "scene": SCENE, "change": "style:doux" })
                    && after.facts.write_refusal == Some(crate::commands::WRITING)
                    && after.tree.contains("toolbar.style")
            },
        ),
        case(
            ViewportBoard,
            json!({}),
            |world| {
                open_scene(world);
                arrange(&mut world.ui, "viewport.map", json!({}));
            },
            |before, after| {
                before.state["navigation"]["mode"] == json!("map")
                    && after.state["navigation"]["mode"] == json!("board")
                    && after.tree.contains("viewport.board.stage")
            },
        ),
        case(ViewportLive, json!({}), open_scene, |_, after| {
            after.state["navigation"]["mode"] == json!("live")
                && after.tree.contains(crate::shell::live::GAME)
                && !after.tree.contains("viewport.board.stage")
        }),
        // A test window has no system handle: Play reaches Live and says why
        // the game could not start, and no Godot is launched.
        case(LivePlay, json!({}), open_zone, |before, after| {
            before.state["navigation"]["mode"] == json!("board")
                && after.state["navigation"]["mode"] == json!("live")
                && after
                    .tree
                    .get(crate::shell::live::GAME)
                    .is_some_and(|game| game.value.as_deref() == Some("stopped"))
                && !after.facts.live_running
        }),
        case(LiveStop, json!({}), open_zone, |_, after| {
            !after.facts.live_running
        }),
        // A stand-in game with a stand-in remote: the commands reach the
        // remote and the state says what it answered.
        case(LivePause, json!({}), game_running, |before, after| {
            before.state["live"]["paused"] == json!(false)
                && after.state["live"]["paused"] == json!(true)
                && after.tree.contains("live.pause")
        }),
        case(
            LiveSpeed,
            json!({ "scale": "0.5" }),
            game_running,
            |before, after| {
                before.state["live"]["speed"] == json!(1.0)
                    && after.state["live"]["speed"] == json!(0.5)
            },
        ),
        case(LiveMeasure, json!({}), game_running, |before, after| {
            before.state["live"]["measure"].is_null()
                && after.state["live"]["measure"] == json!("measuring")
                && after.facts.live_measuring
        }),
        case(ViewportMap, json!({}), open_scene, |_, after| {
            after.state["navigation"]["mode"] == json!("map") && after.tree.contains("viewport.map")
        }),
        case(
            InspectorTab,
            json!({ "tab": "style" }),
            open_scene,
            |before, after| {
                before.state["panel"]["tab"] == json!("details")
                    && after.state["panel"]["tab"] == json!("style")
                    && after.tree.contains("panel.style.name")
            },
        ),
        case(
            OutlinerSelect,
            json!({ "entity": "noyer" }),
            open_scene,
            |before, after| {
                before.state["panel"]["selected"].is_null()
                    && after.state["panel"]["selected"] == json!("noyer")
                    && after
                        .tree
                        .get("panel.outliner.noyer")
                        .is_some_and(|row| row.states.selected)
                    && after.tree.contains("panel.details.id")
            },
        ),
        case(
            OutlinerFilter,
            json!({ "text": "saule" }),
            open_scene,
            |before, after| {
                before.tree.contains("panel.outliner.noyer")
                    && after.state["panel"]["search"] == json!("saule")
                    && !after.tree.contains("panel.outliner.noyer")
            },
        ),
        case(
            OutlinerFold,
            json!({ "group": "trees" }),
            open_scene,
            |before, after| {
                outliner_group(before, "trees")["folded"] == json!(false)
                    && outliner_group(after, "trees")["folded"] == json!(true)
                    && !after.tree.contains("panel.outliner.noyer")
            },
        ),
        case(
            OutlinerMore,
            json!({ "group": "trees" }),
            open_scene,
            |before, after| {
                outliner_group(before, "trees")["more"] == json!(false)
                    && before.tree.contains("panel.outliner.group.trees.more")
                    && outliner_group(after, "trees")["more"] == json!(true)
            },
        ),
        refused(EntityFrame),
        refused(EntityIsolate),
        case(
            ChangeRevert,
            json!({ "change": "c11" }),
            open_scene_writing,
            |before, after| {
                before.state["service"]["writing"].is_null()
                    && after.state["service"]["writing"]
                        == json!({ "scene": SCENE, "change": "c11" })
                    && after.facts.write_refusal == Some(crate::commands::WRITING)
            },
        ),
        case(
            EntityRevert,
            json!({}),
            |world| {
                open_scene_writing(world);
                arrange(
                    &mut world.ui,
                    "outliner.select",
                    json!({ "entity": "noyer" }),
                );
            },
            |before, after| {
                before.facts.entity_change.as_deref() == Some("c5")
                    && after.state["service"]["writing"]
                        == json!({ "scene": SCENE, "change": "c5" })
            },
        ),
        // The test's library has no service: the parameter stays being
        // written, named by its entity and key.
        case(
            EntitySet,
            json!({ "key": "h", "value": "12" }),
            |world| {
                open_scene_writing(world);
                arrange(
                    &mut world.ui,
                    "outliner.select",
                    json!({ "entity": "noyer" }),
                );
            },
            |before, after| {
                before.state["service"]["writing"].is_null()
                    && after.state["service"]["writing"]
                        == json!({ "scene": SCENE, "change": "set:noyer.h" })
                    && after.facts.write_refusal == Some(crate::commands::WRITING)
            },
        ),
        case(
            ChangeDiff,
            // A revision, as the feed names a change, cut shorter than the
            // history's.
            json!({ "scene": SCENE, "change": "rev_bc73a3c0" }),
            open_scene,
            |before, after| {
                before.state["dock"]["tab"] != json!("changes")
                    && after.state["dock"]["tab"] == json!("changes")
                    && after.state["panel"]["disclosed"] == json!(["c2"])
                    && after.tree.contains("dock.changes.c2.op.0")
            },
        ),
        refused(DockWalks),
        refused(DockLog),
        case(
            DockTab,
            json!({ "tab": "changes" }),
            open_scene,
            |before, after| {
                before.state["dock"]["tab"] == json!("activity")
                    && after.state["dock"]["tab"] == json!("changes")
                    && after.tree.contains("dock.changes.c11")
                    && !after.tree.contains("dock.activity.feed")
            },
        ),
        case(DockToggle, json!({}), open_scene, |before, after| {
            before.state["dock"]["shown"] == json!(true)
                && after.state["dock"]["shown"] == json!(false)
                && after.tree.contains("dock.tabs")
                && !after.tree.contains("dock.activity.feed")
        }),
        case(
            DockResetHeight,
            json!({}),
            |world| {
                open_scene(world);
                let edge = world.ui.find("dock.edge").bounds.center();
                world.ui.drag("dock.edge", point(edge.x, edge.y - px(80.)));
            },
            |before, after| {
                let default = json!(crate::metrics::DOCK_HEIGHT.as_f32());
                before.state["dock"]["height"] != default
                    && after.state["dock"]["height"] == default
            },
        ),
        case(
            ChangesDisclose,
            json!({ "change": "c1" }),
            |world| {
                open_scene(world);
                arrange(&mut world.ui, "dock.tab", json!({ "tab": "changes" }));
            },
            |before, after| {
                before.state["panel"]["disclosed"] == json!([])
                    && after.state["panel"]["disclosed"] == json!(["c1"])
                    && after.tree.contains("dock.changes.c1.op.0")
                    && after.state["panel"]["marked"]
                        == json!(["haie-nord", "haie-ouest", "haie-sud"])
            },
        ),
        case(GalleryOpen, json!({}), nothing, |before, after| {
            before.facts.gallery.is_none()
                && after.facts.gallery == Some(Section::Tokens)
                && after.tree.contains("gallery.page")
                && !after.tree.contains("sidebar")
        }),
        case(GalleryClose, json!({}), gallery_open, |_, after| {
            after.facts.gallery.is_none()
                && after.state["gallery"].is_null()
                && after.tree.contains("sidebar")
                && !after.tree.contains("gallery")
        }),
        case(
            GallerySection,
            json!({ "section": "buttons" }),
            gallery_open,
            |_, after| {
                after.facts.gallery == Some(Section::Buttons)
                    && after.state["gallery"]["section"] == json!("buttons")
                    && after.tree.contains("gallery.buttons")
            },
        ),
        case(
            AppearanceSet,
            json!({ "appearance": "light" }),
            nothing,
            |before, after| {
                before.state["settings"]["scheme"] == json!("dark")
                    && after.state["settings"]["appearance"] == json!("light")
                    && after.state["settings"]["scheme"] == json!("light")
            },
        ),
        // F-059: the header's gear opens the settings, and its gear shows pressed.
        case(SettingsOpen, json!({}), nothing, |before, after| {
            let open = |seen: &Seen| seen.state["sidebar"]["header"]["settings"]["open"].clone();
            open(before) == json!(false)
                && open(after) == json!(true)
                && after.tree.contains("settings.appearance.system")
                && after
                    .tree
                    .get("sidebar.settings")
                    .is_some_and(|gear| gear.states.selected)
        }),
        case(BoardNextView, json!({}), open_scene, |before, after| {
            board(before, "view") == json!("arrivee")
                && board(after, "view") == json!("la-ferme")
                && board(after, "light") == board(before, "light")
        }),
        // Wraps from the first view to the last.
        case(BoardPreviousView, json!({}), open_scene, |before, after| {
            board(before, "view") == json!("arrivee") && board(after, "view") == json!("champs")
        }),
        case(BoardNextLight, json!({}), open_scene, |before, after| {
            board(before, "light") == json!("fin-d-apres-midi")
                && board(after, "light") == json!("matin-de-brume")
                && board(after, "view") == board(before, "view")
        }),
        // Wraps from the first light to the last.
        case(
            BoardPreviousLight,
            json!({}),
            open_scene,
            |before, after| {
                board(before, "light") == json!("fin-d-apres-midi")
                    && board(after, "light") == json!("matin-de-brume")
            },
        ),
        case(
            BoardShow,
            json!({ "light": "matin-de-brume", "view": "champs" }),
            open_scene,
            |_, after| {
                board(after, "light") == json!("matin-de-brume")
                    && board(after, "view") == json!("champs")
                    && after
                        .tree
                        .get("viewport.board.strip.matin-de-brume.champs")
                        .is_some_and(|tile| tile.states.selected)
                    && after.state["board"]["image"]["file"] == json!("matin-de-brume__champs.png")
            },
        ),
        // From the Runs tab while Live shows: the board comes back with the run.
        case(
            BoardRun,
            json!({ "run": "20261217-023423-422" }),
            |world| {
                open_scene(world);
                arrange(&mut world.ui, "viewport.live", json!({}));
                arrange(&mut world.ui, "dock.tab", json!({ "tab": "runs" }));
            },
            |before, after| {
                board(before, "run") == json!(LATEST)
                    && board(after, "run") == json!("20261217-023423-422")
                    && board(after, "detail") == json!("ready")
                    && after.state["navigation"]["mode"] == json!("board")
                    && after
                        .tree
                        .get("dock.runs.20261217-023423-422")
                        .is_some_and(|row| row.states.selected)
            },
        ),
        case(
            ActivityFilter,
            json!({ "filter": "renders" }),
            open_scene,
            |before, after| {
                before.state["activity"]["shown"] == json!(40)
                    && after.state["activity"]["filter"] == json!("renders")
                    && after.state["activity"]["shown"] == json!(24)
                    && after
                        .tree
                        .get("dock.activity.filters.renders")
                        .is_some_and(|segment| segment.states.selected)
            },
        ),
        // Entry 4 is a change of the scene; the zone open has no board.
        case(
            ActivityOpen,
            json!({ "entry": "4" }),
            open_zone,
            |before, after| {
                opened(before)
                    .as_str()
                    .is_some_and(|item| item.starts_with("zone:"))
                    && opened(after) == json!(format!("study:{SCENE}"))
                    && after.state["activity"]["opened"] == json!(4)
                    && after.tree.contains("viewport.board.stage")
            },
        ),
        case(
            ListNext,
            json!({}),
            |world| hold_row(world, 0),
            |before, after| {
                opened(before) == listed(before, 0) && opened(after) == listed(after, 1)
            },
        ),
        case(
            ListPrevious,
            json!({}),
            |world| hold_row(world, 1),
            |before, after| {
                opened(before) == listed(before, 1) && opened(after) == listed(after, 0)
            },
        ),
        case(
            ListFirst,
            json!({}),
            |world| hold_row(world, 5),
            |before, after| {
                opened(before) == listed(before, 5) && opened(after) == json!("overview")
            },
        ),
        case(
            ListLast,
            json!({}),
            |world| hold_row(world, 0),
            |before, after| opened(before) == json!("overview") && opened(after) == json!("styles"),
        ),
        case(ServiceReconnect, json!({}), nothing, |before, after| {
            before.state["service"]["reconnects"] == json!(0)
                && after.state["service"]["reconnects"] == json!(1)
        }),
    ]
}

/// Arranges the case of `command` in a window of its own, runs the command
/// through the control handler, and checks what it did.
async fn runs_through_the_control_surface(cx: &mut TestAppContext, command: Command) {
    let id = command.id();
    let case = cases()
        .into_iter()
        .find(|case| case.command == command)
        .unwrap_or_else(|| panic!("`{id}` has no case"));
    let mut world = world(cx);
    (case.arrange)(&mut world);

    // `command.list` agrees that it can run, for a command that needs no
    // argument (one that does is listed as needing it); a command that is
    // not built is listed disabled, with its reason.
    if !command.spec().params.iter().any(|param| param.required) {
        let listed = world
            .bridge
            .command_list(CommandListParams::default())
            .await
            .unwrap();
        let entry = listed.commands.iter().find(|entry| entry.id == id).unwrap();
        if case.refused {
            assert!(!entry.enabled, "`command.list` reports `{id}` enabled");
            assert_eq!(entry.reason.as_deref(), command.not_built(), "`{id}`");
        } else {
            assert!(
                entry.enabled,
                "`command.list` reports `{id}` disabled in its case: {:?}",
                entry.reason
            );
        }
    }

    let before = seen(&mut world).await;
    let ran = world
        .bridge
        .command_run(CommandRunParams {
            window: None,
            id: id.to_string(),
            args: case.args.as_object().cloned().unwrap_or_default(),
        })
        .await;
    match (ran, case.refused) {
        (Err(error), false) => panic!("`command.run` refused `{id}` in its case: {error}"),
        (Ok(_), true) => panic!("`command.run` ran `{id}`, which is not built"),
        (Err(error), true) => assert_eq!(error.code, control::ErrorCode::Disabled, "`{id}`"),
        (Ok(_), false) => {}
    }
    world.ui.settle();
    let after = seen(&mut world).await;
    assert!(
        (case.effect)(&before, &after),
        "`{id}` ran, but its effect is not there"
    );
}

/// One test per command, each with its own window, so they run side by
/// side. [`TESTED`] lists them for the completeness check.
macro_rules! command_tests {
    ($($test:ident: $command:ident),* $(,)?) => {
        const TESTED: &[Command] = &[$(Command::$command),*];
        $(
            #[gpui_kit::test]
            async fn $test(cx: &mut TestAppContext) {
                runs_through_the_control_surface(cx, Command::$command).await;
            }
        )*
    };
}

command_tests! {
    command_sidebar_reset_width: SidebarResetWidth,
    command_sidebar_toggle: SidebarToggle,
    command_sidebar_close: SidebarClose,
    command_search_open: SearchOpen,
    command_tree_open: TreeOpen,
    command_tree_places: TreePlaces,
    command_project_switch: ProjectSwitch,
    command_tree_fold: TreeFold,
    command_outliner_filter: OutlinerFilter,
    command_outliner_fold: OutlinerFold,
    command_outliner_more: OutlinerMore,
    command_entity_frame: EntityFrame,
    command_entity_isolate: EntityIsolate,
    command_entity_revert: EntityRevert,
    command_entity_set: EntitySet,
    command_change_diff: ChangeDiff,
    command_change_revert: ChangeRevert,
    command_dock_walks: DockWalks,
    command_dock_log: DockLog,
    command_deliverables_open: DeliverablesOpen,
    command_deliverables_filter: DeliverablesFilter,
    command_deliverables_select: DeliverablesSelect,
    command_deliverable_station: DeliverableStation,
    command_deliverable_judge: DeliverableJudge,
    command_deliverable_play: DeliverablePlay,
    command_verdict_scope: VerdictScope,
    command_verdict_give: VerdictGive,
    command_verdicts_show: VerdictsShow,
    command_map_layer: MapLayer,
    command_map_go: MapGo,
    command_pair_start: PairStart,
    command_pair_left: PairLeft,
    command_pair_right: PairRight,
    command_pair_equal: PairEqual,
    command_pair_stop: PairStop,
    command_scene_undo: SceneUndo,
    command_scene_redo: SceneRedo,
    command_render_start: RenderStart,
    command_walk_start: WalkStart,
    command_job_stop: JobStop,
    command_style_choose: StyleChoose,
    command_viewport_board: ViewportBoard,
    command_viewport_live: ViewportLive,
    command_viewport_map: ViewportMap,
    command_live_play: LivePlay,
    command_live_stop: LiveStop,
    command_live_pause: LivePause,
    command_live_speed: LiveSpeed,
    command_live_measure: LiveMeasure,
    command_inspector_tab: InspectorTab,
    command_outliner_select: OutlinerSelect,
    command_outliner_clear: OutlinerClear,
    command_dock_tab: DockTab,
    command_dock_toggle: DockToggle,
    command_dock_reset_height: DockResetHeight,
    command_changes_disclose: ChangesDisclose,
    command_gallery_open: GalleryOpen,
    command_gallery_close: GalleryClose,
    command_gallery_section: GallerySection,
    command_appearance_set: AppearanceSet,
    command_settings_open: SettingsOpen,
    command_board_next_view: BoardNextView,
    command_board_previous_view: BoardPreviousView,
    command_board_next_light: BoardNextLight,
    command_board_previous_light: BoardPreviousLight,
    command_board_show: BoardShow,
    command_board_run: BoardRun,
    command_activity_filter: ActivityFilter,
    command_activity_open: ActivityOpen,
    command_list_next: ListNext,
    command_list_previous: ListPrevious,
    command_list_first: ListFirst,
    command_list_last: ListLast,
    command_service_reconnect: ServiceReconnect,
}

/// Every command of the table has exactly one case and one test: adding a
/// command without them fails here.
#[test]
fn every_command_runs_through_the_control_surface() {
    let cases = cases();
    for &command in Command::ALL {
        let id = command.id();
        let count = cases.iter().filter(|case| case.command == command).count();
        assert_eq!(count, 1, "`{id}` needs exactly one case, not {count}");
        let tests = TESTED.iter().filter(|tested| **tested == command).count();
        assert_eq!(
            tests, 1,
            "`{id}` needs exactly one test in `command_tests!`"
        );
        assert_eq!(
            cases
                .iter()
                .find(|case| case.command == command)
                .is_some_and(|case| case.refused),
            command.not_built().is_some(),
            "`{id}` is refused exactly when it is not built"
        );
    }
    assert_eq!(TESTED.len(), Command::ALL.len());
}
