//! The service's content in the editor, over the recorded service and
//! while it does not answer.

use crate::library::fixture::{RECIPE, SCENE};
use crate::shell::Shell;
use crate::testing::{mount_shell, mount_unreachable, reveal, run};
use gpui_kit::TestAppContext;
use serde_json::{Value, json};
use ui::testkit::Harness;

fn state(ui: &mut Harness<Shell>) -> Value {
    ui.read(|shell, cx| shell.control_state(cx))
}

fn board(ui: &mut Harness<Shell>, field: &str) -> Value {
    state(ui)["board"][field].clone()
}

fn open(ui: &mut Harness<Shell>, item: &str) {
    run(ui, "tree.open", json!({ "item": item })).unwrap();
    ui.frame();
}

/// The index of a node in the tree's drawing order.
fn order(ui: &mut Harness<Shell>, id: &str) -> usize {
    ui.frame()
        .nodes
        .iter()
        .position(|node| node.id.as_ref() == id)
        .unwrap_or_else(|| panic!("no node `{id}`"))
}

#[gpui_kit::test]
fn a_click_on_a_study_opens_its_board_on_the_arrival_view(cx: &mut TestAppContext) {
    let mut ui = mount_shell(cx);
    let tree = ui.frame();
    assert!(
        tree.contains("overview"),
        "a first launch opens the overview"
    );
    let row = tree.expect(&format!("sidebar.tree.study-{SCENE}"));
    // The title up to its colon.
    assert!(row.label.starts_with("V06"), "{}", row.label);
    assert!(!row.label.contains(':'));

    ui.click(format!("sidebar.tree.study-{SCENE}"));
    ui.frame();
    let tree = ui.frame();
    assert_eq!(
        tree.expect("viewport.board.stage").value.as_deref(),
        Some("fin-d-apres-midi, arrivee")
    );
    assert!(
        tree.expect("viewport.board.stage").states.focused,
        "the board takes the keyboard"
    );
    assert!(
        tree.expect("viewport.board.strip.fin-d-apres-midi.arrivee")
            .states
            .selected
    );
    assert_eq!(
        tree.expect("viewport.board.render_state").label.as_ref(),
        "Rendered at rev_2ee5d3d9, scene is 3 changes ahead"
    );
    assert!(tree.expect("viewport.board.render").states.disabled);
    assert_eq!(
        tree.expect("status.render").label.as_ref(),
        "Render 3 changes behind"
    );
    assert_eq!(board(&mut ui, "image")["state"], json!("ready"));
    assert_eq!(board(&mut ui, "render_state")["behind"], json!(3));
}

#[gpui_kit::test]
fn the_arrows_walk_the_board_and_wrap_around(cx: &mut TestAppContext) {
    let mut ui = mount_shell(cx);
    ui.frame();
    ui.click(format!("sidebar.tree.study-{SCENE}"));
    ui.frame();
    ui.frame();
    ui.press("right");
    assert_eq!(board(&mut ui, "view"), json!("la-ferme"));
    ui.press("left");
    ui.press("left");
    assert_eq!(
        board(&mut ui, "view"),
        json!("champs"),
        "Left wraps to the last view"
    );
    ui.press("down");
    assert_eq!(board(&mut ui, "light"), json!("matin-de-brume"));
    ui.press("down");
    assert_eq!(
        board(&mut ui, "light"),
        json!("fin-d-apres-midi"),
        "Down wraps to the first light"
    );
    ui.press("up");
    assert_eq!(board(&mut ui, "light"), json!("matin-de-brume"));
    assert_eq!(board(&mut ui, "view"), json!("champs"));
    // A thumbnail shows its image.
    ui.click("viewport.board.strip.fin-d-apres-midi.du-moulin");
    assert_eq!(board(&mut ui, "light"), json!("fin-d-apres-midi"));
    assert_eq!(board(&mut ui, "view"), json!("du-moulin"));
}

#[gpui_kit::test]
fn live_and_map_say_when_they_arrive(cx: &mut TestAppContext) {
    let mut ui = mount_shell(cx);
    open(&mut ui, &format!("study:{SCENE}"));
    run(&mut ui, "viewport.live", json!({})).unwrap();
    let tree = ui.frame();
    // Live draws the game's frame (`live`), as the ViewportLive case expects.
    assert!(tree.contains(crate::shell::live::GAME));
    assert!(!tree.contains("viewport.board.stage"));
    run(&mut ui, "viewport.map", json!({})).unwrap();
    // The Map draws the study's recorded plan, its entities counted.
    let map = ui.frame();
    let summary = map.expect(crate::shell::map::MAP).value.clone();
    assert!(summary.is_some_and(|value| value.contains("entities")));
    assert!(map.contains("viewport.map.layers.entities"));
    // Board keys wait while the board is away.
    assert!(run(&mut ui, "board.next_view", json!({})).is_err());
    run(&mut ui, "viewport.board", json!({})).unwrap();
    assert!(ui.frame().contains("viewport.board.stage"));
}

/// A zone of the dedale has its plan on the Map, from its graph: its
/// places and links by id, the game's stations as views; a place without a
/// zone.json says it has none.
#[gpui_kit::test]
fn the_map_draws_a_zone_from_its_graph(cx: &mut TestAppContext) {
    let mut ui = mount_shell(cx);
    open(&mut ui, "zone:dedale/c-mine");
    run(&mut ui, "viewport.map", json!({})).unwrap();
    let map = ui.frame();
    let summary = map.expect(crate::shell::map::MAP).value.clone();
    assert!(summary.is_some_and(|value| value.contains("13 views") && value.contains("zone_")));
    let now = state(&mut ui);
    assert_eq!(now["map"]["plan"]["state"], json!("ready"));
    assert!(now["map"]["entities"]["camp"].is_array());
    assert!(now["map"]["selected"].is_null());
    // The layers toggle on a zone as on a study; the route the built place
    // measured shows by default, and hides like the others.
    run(&mut ui, "map.layer", json!({ "layer": "views" })).unwrap();
    assert_eq!(state(&mut ui)["map"]["layers"]["views"], json!(false));
    assert_eq!(state(&mut ui)["map"]["layers"]["route"], json!(true));
    run(&mut ui, "map.layer", json!({ "layer": "route" })).unwrap();
    assert_eq!(state(&mut ui)["map"]["layers"]["route"], json!(false));
    assert!(ui.frame().contains("viewport.map.layers.route"));
}

/// The mine is built as its zone says: the Map's header gives its main
/// route and no station to build. Once its zone moves three stations (the
/// plan read again says they are not built), the header counts them.
#[gpui_kit::test]
fn the_map_says_the_stations_a_changed_zone_has_not_built(cx: &mut TestAppContext) {
    let mut ui = mount_shell(cx);
    open(&mut ui, "zone:dedale/c-mine");
    run(&mut ui, "viewport.map", json!({})).unwrap();
    let map = ui.frame();
    let header = map.expect(crate::shell::map::MEASURES).label.clone();
    assert!(header.contains("Main route 292.7 m"), "{header}");
    assert!(!header.contains("not built"), "{header}");
    ui.update(|_, _, cx| {
        let library = crate::library::global(cx).expect("the test's library");
        library.update(cx, |library, _| {
            let read = library
                .content_mut()
                .place_plans
                .get_mut("c-mine")
                .expect("the mine's plan is recorded");
            if let crate::library::Load::Ready(plan) = &mut read.plan {
                let plan = std::sync::Arc::make_mut(plan);
                for view in plan.views.iter_mut().take(3) {
                    view.built = false;
                }
            }
        });
    });
    let map = ui.frame();
    let header = map.expect(crate::shell::map::MEASURES).label.clone();
    assert!(header.contains("3 stations not built"), "{header}");
}

/// A click on Play runs `live.play`, not only the command: the test window
/// has no system handle, so the game's area says why the game did not start,
/// and no Godot is launched.
#[gpui_kit::test]
fn a_click_on_play_runs_the_place(cx: &mut TestAppContext) {
    let mut ui = mount_shell(cx);
    let state = ui.read(|shell, cx| shell.control_state(cx));
    let zone = state["navigation"]["items"]
        .as_array()
        .unwrap()
        .iter()
        .filter_map(Value::as_str)
        .find(|item| item.starts_with("zone:"))
        .unwrap()
        .to_string();
    open(&mut ui, &zone);
    run(&mut ui, "viewport.live", json!({})).unwrap();
    ui.frame();
    ui.click("live.play");
    let tree = ui.frame();
    let game = tree.expect(crate::shell::live::GAME);
    assert_eq!(game.value.as_deref(), Some("stopped"));
    assert!(
        game.description
            .as_deref()
            .is_some_and(|note| note.starts_with("Play failed")),
        "{:?}",
        game.description
    );
}

#[gpui_kit::test]
fn a_recipe_says_it_is_not_a_data_scene(cx: &mut TestAppContext) {
    let mut ui = mount_shell(cx);
    open(&mut ui, &format!("study:{RECIPE}"));
    let tree = ui.frame();
    assert_eq!(
        tree.expect("panel.outliner.empty").label.as_ref(),
        super::super::panel::RECIPE
    );
    run(&mut ui, "dock.tab", json!({ "tab": "changes" })).unwrap();
    assert_eq!(
        ui.frame().expect("dock.changes.empty").label.as_ref(),
        super::super::panel::RECIPE
    );
    assert!(
        run(&mut ui, "outliner.select", json!({ "entity": "noyer" })).is_err(),
        "a recipe has no entity"
    );
}

#[gpui_kit::test]
fn the_outliner_groups_the_entities_and_the_changes_unfold(cx: &mut TestAppContext) {
    let mut ui = mount_shell(cx);
    open(&mut ui, &format!("study:{SCENE}"));
    let entity_rows = |tree: &ui::automation::Tree| {
        tree.subtree("panel.outliner.list")
            .iter()
            .filter(|node| {
                node.id.starts_with("panel.outliner.")
                    && !node.id.starts_with("panel.outliner.group.")
                    && !node.id.ends_with(".eye")
                    && node.id.as_ref() != "panel.outliner.list"
            })
            .count()
    };
    let tree = ui.frame();
    // Trees hold nine entities: four show, then "5 more".
    assert_eq!(
        entity_rows(&tree),
        22 - 5,
        "a row per entity, long groups folded"
    );
    assert_eq!(
        tree.expect("panel.outliner.group.trees").value.as_deref(),
        Some("9")
    );
    assert_eq!(
        tree.expect("panel.outliner.group.trees.more")
            .label
            .as_ref(),
        "5 more"
    );
    assert_eq!(
        tree.expect("panel.outliner.facts").label.as_ref(),
        "v06_moulin_pastorale.scene.json · 22 entities · rev_7873a68a"
    );
    run(&mut ui, "outliner.more", json!({ "group": "trees" })).unwrap();
    assert_eq!(entity_rows(&ui.frame()), 22);
    // A folded group hides its rows; it stays folded across launches.
    run(&mut ui, "outliner.fold", json!({ "group": "trees" })).unwrap();
    let tree = ui.frame();
    assert_eq!(entity_rows(&tree), 22 - 9);
    assert!(!tree.expect("panel.outliner.group.trees").states.expanded);
    run(&mut ui, "outliner.fold", json!({ "group": "trees" })).unwrap();
    // The search keeps the entities whose name or id holds the text.
    run(&mut ui, "outliner.filter", json!({ "text": "saule" })).unwrap();
    assert_eq!(entity_rows(&ui.frame()), 2);
    run(&mut ui, "outliner.filter", json!({})).unwrap();
    assert_eq!(entity_rows(&ui.frame()), 22);

    // A click selects the entity and the details show its parameters.
    reveal(&mut ui, "panel.outliner.list", "panel.outliner.noyer");
    ui.click("panel.outliner.noyer");
    let tree = ui.frame();
    assert!(tree.expect("panel.outliner.noyer").states.selected);
    assert_eq!(
        tree.expect("panel.details.name").label.as_ref(),
        "Le vieux noyer"
    );
    assert!(tree.contains("panel.details.repoussoir"));
    assert_eq!(
        tree.expect("panel.details.param.at").value.as_deref(),
        Some("x 6.0, z 36.0")
    );
    assert_eq!(
        tree.expect("panel.details.param.feuillage").label.as_ref(),
        "Foliage"
    );
    assert_eq!(
        tree.expect("panel.details.param.feuillage")
            .value
            .as_deref(),
        Some("0.16 0.28 0.12")
    );
    assert!(tree.expect("panel.details.last").label.starts_with("c5"));
    for button in ["frame", "isolate", "revert"] {
        assert!(
            tree.expect(&format!("panel.details.{button}"))
                .states
                .disabled,
            "{button}"
        );
    }
    // An entity the service does not serve says so, quietly.
    run(&mut ui, "outliner.select", json!({ "entity": "moulin" })).unwrap();
    assert_eq!(
        ui.frame().expect("panel.details.params").label.as_ref(),
        "Its parameters are not served."
    );

    // The changes, newest first; one unfolds its operations and marks its entities.
    run(&mut ui, "dock.tab", json!({ "tab": "changes" })).unwrap();
    assert!(order(&mut ui, "dock.changes.c11") < order(&mut ui, "dock.changes.c1"));
    run(&mut ui, "changes.disclose", json!({ "change": "c1" })).unwrap();
    let tree = ui.frame();
    assert!(tree.expect("dock.changes.c1").states.expanded);
    // The oldest change is the tab's last row: its operations scroll into view.
    let tree = ui.frame();
    assert!(!tree.expect("dock.changes.c1.op.0").states.clipped);
    assert!(
        tree.expect("dock.changes.c1.op.0")
            .label
            .starts_with("haie-nord.variation: nothing → 0.35")
    );
    assert_eq!(
        state(&mut ui)["panel"]["marked"],
        json!(["haie-nord", "haie-ouest", "haie-sud"])
    );
    run(&mut ui, "changes.disclose", json!({ "change": "c1" })).unwrap();
    assert!(!ui.frame().contains("dock.changes.c1.op.0"));

    // The style and the place.
    run(&mut ui, "inspector.tab", json!({ "tab": "style" })).unwrap();
    assert_eq!(
        ui.frame().expect("panel.style.name").value.as_deref(),
        Some("doux_fleurs")
    );
    run(&mut ui, "inspector.tab", json!({ "tab": "place" })).unwrap();
    assert_eq!(
        ui.frame().expect("panel.place.source").value.as_deref(),
        Some("Data scene")
    );
}

#[gpui_kit::test]
fn the_feed_filters_and_opens_the_study_of_an_entry(cx: &mut TestAppContext) {
    let mut ui = mount_shell(cx);
    let zone = state(&mut ui)["navigation"]["items"]
        .as_array()
        .unwrap()
        .iter()
        .find(|item| item.as_str().is_some_and(|item| item.starts_with("zone:")))
        .unwrap()
        .as_str()
        .unwrap()
        .to_string();
    open(&mut ui, &zone);
    let tree = ui.frame();
    assert!(
        tree.contains("viewport.board.empty"),
        "nothing renders a zone"
    );
    assert_eq!(
        tree.expect("panel.outliner.empty").label.as_ref(),
        super::super::panel::NOT_SERVED
    );
    // Newest first.
    assert!(order(&mut ui, "dock.activity.feed.39") < order(&mut ui, "dock.activity.feed.0"));
    run(&mut ui, "activity.filter", json!({ "filter": "styles" })).unwrap();
    assert_eq!(state(&mut ui)["activity"]["shown"], json!(5));
    assert!(
        !ui.frame().contains("dock.activity.feed.4"),
        "a change is not a style"
    );
    run(&mut ui, "activity.filter", json!({ "filter": "all" })).unwrap();
    // The newest entry, a style applied to the scene.
    ui.click("dock.activity.feed.39");
    ui.frame();
    assert_eq!(
        state(&mut ui)["navigation"]["item"],
        json!(format!("study:{SCENE}"))
    );
}

#[gpui_kit::test]
fn down_in_the_tree_opens_the_next_item_and_keeps_the_keyboard(cx: &mut TestAppContext) {
    let mut ui = mount_shell(cx);
    open(&mut ui, &format!("study:{RECIPE}"));
    ui.update(|_, window, cx| {
        let row =
            ui::automation::focus_handle(window, &format!("sidebar.tree.study-{RECIPE}")).unwrap();
        window.focus(&row, cx);
    });
    ui.frame();
    ui.press("down");
    ui.frame();
    ui.frame();
    assert_eq!(
        state(&mut ui)["navigation"]["item"],
        json!("study:v02_moutier_lumiere")
    );
    assert!(
        ui.frame()
            .expect("sidebar.tree.study-v02_moutier_lumiere")
            .states
            .focused,
        "the keyboard stays on the list"
    );
    ui.press("up");
    assert_eq!(
        state(&mut ui)["navigation"]["item"],
        json!(format!("study:{RECIPE}"))
    );
    ui.press("home");
    ui.frame();
    assert_eq!(state(&mut ui)["navigation"]["item"], json!("overview"));
}

#[gpui_kit::test]
fn the_overview_shows_a_card_per_study_and_what_waits(cx: &mut TestAppContext) {
    let mut ui = mount_shell(cx);
    let tree = ui.frame();
    let cards = tree
        .nodes
        .iter()
        .filter(|node| node.id.starts_with("overview.card."))
        .count();
    assert_eq!(cards, 6, "a card per study");
    let card = tree.expect(&format!("overview.card.study-{SCENE}"));
    assert_eq!(card.value.as_deref(), Some("Render 3 changes behind"));
    assert!(tree.contains(&format!("overview.waiting.{SCENE}")));
    assert!(
        tree.nodes
            .iter()
            .any(|node| node.id.starts_with("overview.today.")),
        "the day's entries"
    );
    assert!(!tree.contains("dock"), "the overview has no dock");
    assert!(run(&mut ui, "dock.toggle", json!({})).is_err());
    reveal(&mut ui, "overview", &format!("overview.card.study-{SCENE}"));
    ui.click(format!("overview.card.study-{SCENE}"));
    ui.frame();
    assert_eq!(
        state(&mut ui)["navigation"]["item"],
        json!(format!("study:{SCENE}"))
    );
}

#[gpui_kit::test]
fn what_is_not_built_is_on_screen_and_disabled_with_its_reason(cx: &mut TestAppContext) {
    let mut ui = mount_shell(cx);
    open(&mut ui, &format!("study:{SCENE}"));
    let tree = ui.frame();
    for id in [
        "toolbar.undo",
        "toolbar.redo",
        "toolbar.render",
        "toolbar.walk",
        "toolbar.stop",
        "toolbar.style",
        "sidebar.search",
    ] {
        assert!(tree.expect(id).states.disabled, "{id} is disabled");
    }
    // Writes are refused without a service: the style shows as a pill.
    assert_eq!(tree.expect("toolbar.style").label.as_ref(), "doux_fleurs");
    for (id, args) in [
        ("render.start", json!({})),
        ("scene.undo", json!({})),
        ("search.open", json!({})),
    ] {
        assert!(run(&mut ui, id, args).is_err(), "{id} is refused");
    }
}

#[gpui_kit::test]
fn while_the_service_does_not_answer_the_window_says_so(cx: &mut TestAppContext) {
    let mut ui = mount_unreachable(cx);
    let tree = ui.frame();
    let dot = tree.expect(super::DOT);
    assert_eq!(dot.label.as_ref(), "Disconnected");
    assert_eq!(
        tree.expect("sidebar.studies.status").label.as_ref(),
        super::NOT_CONNECTED
    );
    assert_eq!(
        tree.expect("overview.cards.service.title").label.as_ref(),
        super::unreachable_title()
    );
    assert_eq!(
        tree.expect("status.service").label.as_ref(),
        "The service does not answer"
    );
    assert_eq!(state(&mut ui)["notices"][0]["id"], json!(super::DOT));
    ui.click("overview.cards.service.retry");
    let service = state(&mut ui)["service"].clone();
    assert_eq!(service["reconnects"], json!(1));
    assert_eq!(service["status"], json!("starting"));
}

#[gpui_kit::test]
fn the_dock_says_when_there_is_no_verdict_and_no_job(cx: &mut TestAppContext) {
    let mut ui = mount_shell(cx);
    open(&mut ui, &format!("study:{SCENE}"));
    run(&mut ui, "dock.tab", json!({ "tab": "verdicts" })).unwrap();
    assert!(ui.frame().contains("dock.verdicts.empty"));
    run(&mut ui, "dock.tab", json!({ "tab": "jobs" })).unwrap();
    assert!(ui.frame().contains("dock.jobs.empty"));
    run(&mut ui, "dock.tab", json!({ "tab": "runs" })).unwrap();
    let latest = format!("dock.runs.{}", crate::library::fixture::LATEST);
    assert!(
        ui.frame().expect(&latest).states.selected,
        "the board's run"
    );
    run(&mut ui, "dock.toggle", json!({})).unwrap();
    let tree = ui.frame();
    assert!(
        !tree.contains("dock.runs"),
        "hidden, the dock keeps its tabs"
    );
    assert!(tree.contains("dock.tabs"));
    run(&mut ui, "dock.tab", json!({ "tab": "activity" })).unwrap();
    assert!(
        ui.frame().contains("dock.activity.feed"),
        "a tab shows the dock again"
    );
}

#[gpui_kit::test]
fn the_tree_folds_its_groups_and_a_zone_lists_its_folders(cx: &mut TestAppContext) {
    let mut ui = mount_shell(cx);
    let tree = ui.frame();
    // One row per letter, the letter at its end; its main folder is the
    // shortest.
    let d = tree.expect("sidebar.tree.zone-dedale-d-moutier");
    assert_eq!(d.label.as_ref(), "Le Moutier de la reculée");
    assert_eq!(d.value.as_deref(), Some("D"));
    assert!(!tree.contains("sidebar.tree.zone-dedale-d-moutier-pose"));
    assert_eq!(
        tree.expect("sidebar.group.zones").value.as_deref(),
        Some("4")
    );
    assert_eq!(
        tree.expect("sidebar.tree.study-v02_moutier_lumiere")
            .label
            .as_ref(),
        "V02 · Le Moutier de la reculée"
    );
    assert_eq!(
        tree.expect("sidebar.tree.study-v06_moulin_pastorale")
            .value
            .as_deref(),
        Some("13")
    );
    assert_eq!(
        tree.expect("sidebar.tree.styles").value.as_deref(),
        Some("5")
    );
    // The chevron after the letter lists the other folders.
    ui.click("sidebar.zones.zone-d");
    let tree = ui.frame();
    assert_eq!(
        tree.expect("sidebar.tree.zone-dedale-d-moutier-pose")
            .label
            .as_ref(),
        "d-moutier-pose"
    );
    assert_eq!(state(&mut ui)["navigation"]["zones_open"], json!(["d"]));
    // A header folds its group, and the fold is remembered.
    ui.click("sidebar.group.studies");
    let tree = ui.frame();
    assert!(!tree.expect("sidebar.group.studies").states.expanded);
    assert!(!tree.contains("sidebar.tree.study-v01_tour_de_guet"));
    assert_eq!(state(&mut ui)["navigation"]["folded"], json!(["studies"]));
    run(&mut ui, "tree.fold", json!({ "group": "studies" })).unwrap();
    assert!(ui.frame().contains("sidebar.tree.study-v01_tour_de_guet"));
    assert!(run(&mut ui, "tree.fold", json!({ "group": "zone-c" })).is_err());
}

#[gpui_kit::test]
fn the_project_names_the_window_and_the_feed_reads_in_lines(cx: &mut TestAppContext) {
    let mut ui = mount_shell(cx);
    let tree = ui.frame();
    assert_eq!(
        tree.expect("overview.title").label.as_ref(),
        "Advanced Roguelike Prototype"
    );
    assert_eq!(
        tree.expect("overview.facts").label.as_ref(),
        "6 zones · 12 places · 6 studies · Godot 4.8 · branch codex/aubepine-sandbox"
    );
    assert_eq!(
        tree.expect("status.repository").label.as_ref(),
        "Game repository 8a1a2d7, modified"
    );
    open(&mut ui, &format!("study:{SCENE}"));
    run(&mut ui, "dock.tab", json!({ "tab": "activity" })).unwrap();
    let tree = ui.frame();
    // The tabs whose data is not served are drawn, disabled.
    for tab in ["walks", "log"] {
        let node = tree.expect(&format!("dock.tabs.{tab}"));
        assert!(node.states.disabled, "{tab}");
    }
    assert!(!tree.expect("dock.tabs.cost").states.disabled);
    assert!(run(&mut ui, "dock.walks", json!({})).is_err());
    // A change reads as one sentence with its revision, Diff and Revert.
    let newest_change = crate::library::fixture::recorded_content()
        .feed
        .iter()
        .rev()
        .find(|entry| entry.kind_name == "change")
        .map(|entry| entry.n)
        .unwrap();
    let row = format!("dock.activity.feed.{newest_change}");
    let tree = ui.frame();
    assert!(tree.expect(&row).label.starts_with("Main changed V06: "));
    // Diff reads; Revert waits for the service, which the test window has
    // not found.
    assert!(!tree.expect(&format!("{row}.diff")).states.disabled);
    assert!(tree.expect(&format!("{row}.revert")).states.disabled);
    // The newest renders show their thumbnails.
    let thumbed = state(&mut ui)["activity"]["thumbed"].clone();
    let first = thumbed[0].as_u64().unwrap();
    assert!(
        ui.frame()
            .contains(&format!("dock.activity.feed.{first}.thumb.0"))
    );
    // Diff shows the change unfolded in Changes.
    ui.click(format!("{row}.diff"));
    let after = state(&mut ui);
    assert_eq!(after["dock"]["tab"], json!("changes"));
    assert_eq!(after["panel"]["disclosed"], json!(["c11"]));
}

/// The Cost tab reads the costs the agents measured (the recording holds
/// the Creux des Verriers at its 17 stations): an open place shows its
/// stations, any other item each measured place, a click opening it.
#[gpui_kit::test]
fn the_cost_tab_shows_a_place_station_by_station(cx: &mut TestAppContext) {
    let mut ui = mount_shell(cx);
    open(&mut ui, &format!("study:{SCENE}"));
    ui.click("dock.tabs.cost");
    let tree = ui.frame();
    let creux = tree.expect("dock.cost.g-creux-des-verriers");
    assert!(
        creux.label.as_ref().contains("Creux"),
        "{}",
        creux.label.as_ref()
    );
    ui.click("dock.cost.g-creux-des-verriers");
    ui.frame();
    assert_eq!(
        state(&mut ui)["navigation"]["item"],
        json!("zone:dedale/g-creux-des-verriers")
    );
    let tree = ui.frame();
    let summary = tree.expect("dock.cost.summary");
    let said = summary.value.as_deref().unwrap_or_default();
    // The recording's latest sweep of the Creux, by the render lot.
    assert!(
        said.starts_with("Worst p99 34.9 ms at Fond du puits des sabliers, under 60 fps"),
        "{said}"
    );
    assert!(said.contains("1280×720, vsync off"), "{said}");
    // Swept at 1280x720, it is not estimated on the reference PC, and says why.
    let target = tree.expect("dock.cost.target");
    let target = target.value.as_deref().unwrap_or_default();
    assert!(
        target.contains("not estimated, measured at 1280x720") && target.contains("game cadence"),
        "{target}"
    );
    let stations = tree
        .nodes
        .iter()
        .filter(|node| {
            node.id.starts_with("dock.cost.")
                && !matches!(node.id.as_ref(), "dock.cost.summary" | "dock.cost.target")
        })
        .count();
    assert_eq!(stations, 17);
    assert!(tree.contains("dock.cost.fraude"));
}

#[gpui_kit::test]
fn the_deliverables_page_shows_what_waits_and_its_evidence(cx: &mut TestAppContext) {
    let mut ui = mount_shell(cx);
    let tree = ui.frame();
    // The tree's row counts what waits for the person's verdict.
    let row = tree.expect("sidebar.tree.deliverables");
    assert_eq!(row.label.as_ref(), "Deliverables");
    ui.click("sidebar.tree.deliverables");
    ui.frame();
    let tree = ui.frame();
    assert_eq!(state(&mut ui)["navigation"]["item"], json!("deliverables"));
    assert!(!tree.contains("dock"), "the page has no dock");
    // Newest first: the mine's deliverable is shown.
    assert_eq!(
        tree.expect("deliverables.detail.title").label.as_ref(),
        "Mine: a blue lamp at the well"
    );
    assert_eq!(
        tree.expect("deliverables.detail.state").label.as_ref(),
        "Waiting for your verdict"
    );
    assert_eq!(
        tree.expect("deliverables.aside.holds.scene")
            .value
            .as_deref(),
        Some("res://ateliers/dedale/c-mine/Visiter.tscn")
    );
    assert_eq!(
        tree.expect("deliverables.aside.holds.commit")
            .value
            .as_deref(),
        Some("8a1a2d7, modified")
    );
    assert_eq!(
        tree.expect("deliverables.aside.checks.0").value.as_deref(),
        Some("open")
    );
    assert_eq!(
        tree.expect("deliverables.aside.cadence.1").label.as_ref(),
        "1920×1080: median 9.0 ms, worst p99 16.3 ms at Carrefour du bas"
    );
    assert_eq!(
        tree.expect("deliverables.detail.trail").label.as_ref(),
        "Trail, 6"
    );
    // The application has no write access: the verdict says why.
    let keep = tree.expect("deliverables.detail.judge.keep");
    assert!(keep.states.disabled, "Keep waits for write access");
    // A thumbnail shows its station before and after.
    reveal(
        &mut ui,
        "deliverables.detail",
        "deliverables.detail.station.00-camp",
    );
    ui.click("deliverables.detail.station.00-camp");
    ui.frame();
    assert_eq!(
        state(&mut ui)["deliverables"]["shown"]["station"],
        json!("00-camp.png")
    );
    assert_eq!(
        ui.frame()
            .expect("deliverables.detail.after")
            .label
            .as_ref(),
        "After 00-camp"
    );
    // Another row shows its deliverable, on its most changed station.
    ui.click("deliverables.list.20261218-085446-g-creux-des-verriers");
    ui.frame();
    let shown = state(&mut ui)["deliverables"]["shown"].clone();
    assert_eq!(shown["id"], json!("20261218-085446-g-creux-des-verriers"));
    assert_eq!(shown["station"], json!("00-sables-retour.png"));
    let tree = ui.frame();
    assert_eq!(
        tree.expect("deliverables.detail.stations").label.as_ref(),
        "The 6 most changed of 46 captures"
    );
    // Kept lists nothing yet, and says so.
    ui.click("deliverables.filters.kept");
    ui.frame();
    assert!(ui.frame().contains("deliverables.list.empty"));
}
