//! The navigation model without a window: the items and their keys, the
//! viewport's modes, the tabs, and what the store keeps.

use super::{
    ActivityFilter, DockTab, InspectorTab, Item, ListKind, OPEN_ITEM, VIEWPORT, ViewportMode,
    current, open, set_viewport, slug, viewport,
};
use crate::commands::{Command, Platform};
use crate::state::KEYS;
use crate::store::{self, Checked, Declared as _, UiState};
use gpui_kit::TestAppContext;
use serde_json::json;

#[test]
fn every_item_has_a_key_that_reads_back() {
    for item in [
        Item::Overview,
        Item::Styles,
        Item::Study("v06_moulin_pastorale".into()),
        Item::Zone("dedale/c-mine".into()),
        Item::Place("lieux/moulin-de-la-basse-vive".into()),
    ] {
        assert_eq!(Item::parse(&item.key()), Some(item.clone()), "{item:?}");
        let slug = item.slug();
        assert!(
            !slug.contains(['.', ':', '/', '\\', ' ']),
            "`{slug}` is an automation id's part"
        );
    }
    assert_eq!(
        Item::Zone("dedale/c-mine".into()).key(),
        "zone:dedale/c-mine"
    );
    assert_eq!(
        Item::Zone("dedale/c-mine".into()).slug(),
        "zone-dedale-c-mine"
    );
    assert_eq!(Item::parse(" overview "), Some(Item::Overview));
    for unknown in ["", "study:", "atlas:sheet", "chats", "study"] {
        assert_eq!(Item::parse(unknown), None, "`{unknown}`");
    }
    assert_eq!(slug("a.b c/d"), "a-b-c-d");
    assert_eq!(Item::default(), Item::Overview);
}

#[test]
fn only_a_study_a_zone_or_a_place_has_a_viewport() {
    assert!(Item::Study("v".into()).has_viewport());
    assert!(Item::Zone("f/z".into()).has_viewport());
    assert!(Item::Place("f/p".into()).has_viewport());
    assert!(!Item::Overview.has_viewport());
    assert!(!Item::Styles.has_viewport());
    assert_eq!(Item::Study("v".into()).study(), Some("v"));
    assert_eq!(Item::Zone("f/z".into()).study(), None);
}

#[test]
fn the_viewport_modes_go_board_live_map_on_mod_one_to_three() {
    let keys: Vec<&str> = ViewportMode::ALL.iter().map(|mode| mode.key()).collect();
    assert_eq!(keys, ["board", "live", "map"]);
    for (index, mode) in ViewportMode::ALL.into_iter().enumerate() {
        assert_eq!(mode.index(), index);
        assert_eq!(json!(mode), json!(mode.key()));
        assert_eq!(VIEWPORT.read(Some(&json!(mode.key()))), mode);
        assert_eq!(ViewportMode::of(mode.command()), Some(mode));
        assert_eq!(
            mode.command().hint(Platform::Windows),
            Some(format!("Ctrl+{}", index + 1))
        );
    }
    assert_eq!(ViewportMode::of(Command::SettingsOpen), None);
    assert_eq!(VIEWPORT.read(Some(&json!("timeline"))), ViewportMode::Board);
    assert_eq!(VIEWPORT.check(&json!("map")), Checked::Sound);
    assert_eq!(VIEWPORT.check(&json!("atlas")), Checked::Refused);
}

#[test]
fn the_tabs_and_filters_read_back_from_their_keys() {
    let docks: Vec<&str> = DockTab::ALL.iter().map(|tab| tab.key()).collect();
    assert_eq!(
        docks,
        ["activity", "changes", "runs", "jobs", "verdicts", "cost"]
    );
    for tab in DockTab::ALL {
        assert_eq!(DockTab::from_key(tab.key()), Some(tab));
    }
    let inspector: Vec<&str> = InspectorTab::ALL.iter().map(|tab| tab.key()).collect();
    assert_eq!(inspector, ["details", "style", "place"]);
    for (index, tab) in InspectorTab::ALL.into_iter().enumerate() {
        assert_eq!(tab.index(), index);
        assert_eq!(InspectorTab::from_key(tab.key()), Some(tab));
    }
    for filter in ActivityFilter::ALL {
        assert_eq!(ActivityFilter::from_key(filter.key()), Some(filter));
    }
    assert_eq!(DockTab::from_key("chats"), None);
    assert_eq!(InspectorTab::from_key("critics"), None);
    assert_eq!(ActivityFilter::from_key("agents"), None);
}

#[test]
fn a_row_id_names_its_list_and_its_key() {
    assert_eq!(
        ListKind::of_row("sidebar.tree.study-v06"),
        Some((ListKind::Tree, "study-v06"))
    );
    assert_eq!(
        ListKind::of_row("dock.activity.feed.12"),
        Some((ListKind::Feed, "12"))
    );
    assert_eq!(ListKind::of_row("sidebar.tree"), None);
    assert_eq!(ListKind::of_row("sidebar.tree.a.b"), None);
    assert_eq!(ListKind::of_row("dock.changes.c1"), None);
}

#[gpui_kit::test]
fn the_open_item_and_the_mode_are_remembered_and_a_pick_of_the_open_one_changes_nothing(
    cx: &mut TestAppContext,
) {
    cx.update(|cx| {
        store::install(UiState::default(), cx);
        assert_eq!(
            current(cx),
            Item::Overview,
            "a first launch opens the overview"
        );
        assert!(!open(&Item::Overview, cx), "the overview is open already");
        let study = Item::Study("v06".into());
        assert!(open(&study, cx));
        assert_eq!(current(cx), study);
        assert!(!open(&study, cx));
        assert_eq!(store::get(&OPEN_ITEM, cx), "study:v06");

        assert_eq!(viewport(cx), ViewportMode::Board);
        set_viewport(ViewportMode::Map, cx);
        assert_eq!(viewport(cx), ViewportMode::Map);
    });
}

#[test]
fn a_stored_item_reads_back_and_an_unknown_one_reads_as_the_overview() {
    assert_eq!(OPEN_ITEM.read(Some(&json!("study:v06"))), "study:v06");
    assert_eq!(OPEN_ITEM.read(Some(&json!("section:places"))), "overview");
    assert_eq!(OPEN_ITEM.read(Some(&json!(3))), "overview");
    assert_eq!(OPEN_ITEM.read(None), "overview");
    assert_eq!(
        OPEN_ITEM.check(&json!("zone:dedale/c-mine")),
        Checked::Sound
    );
    // The store checks the keys when it reads its file; the sections are gone.
    for name in [
        "open_item",
        "viewport",
        "dock_height",
        "dock_shown",
        "dock_tab",
    ] {
        assert!(KEYS.iter().any(|key| key.name() == name), "{name}");
    }
    assert!(!KEYS.iter().any(|key| key.name() == "section"));
    assert!(!KEYS.iter().any(|key| key.name() == "last_selection"));
}
