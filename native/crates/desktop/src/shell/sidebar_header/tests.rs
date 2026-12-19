//! The sidebar's header in the real window: its anatomy and measures, its
//! buttons with their commands and chords, their pointer and keyboard
//! states, and the settings the gear opens from every way in.

use super::{BRAND, HEADER, SETTINGS};
use crate::appearance::{self, Preference};
use crate::commands::{self, Command, Platform, Runs as _};
use crate::shell::Shell;
use crate::testing::{mount_shell, press, run};
use gpui_kit::{MouseButton, TestAppContext};
use serde_json::{Value, json};
use ui::automation::{Rect, Role};
use ui::metrics::SIDEBAR_HEADER;
use ui::testkit::Harness;
use ui::tokens::space;
use ui::{ControlSize, IconButton, IconName};

const HIDE: &str = "sidebar.hide";
/// The header's buttons, left to right, with the command each runs.
const BUTTONS: [(&str, Command); 2] = [
    (HIDE, Command::SidebarToggle),
    (SETTINGS, Command::SettingsOpen),
];

fn header(ui: &mut Harness<Shell>) -> Value {
    ui.read(|shell, cx| shell.control_state(cx))["sidebar"]["header"].clone()
}

fn right(bounds: Rect) -> f32 {
    bounds.x + bounds.width
}

fn middle(bounds: Rect) -> f32 {
    bounds.y + bounds.height / 2.
}

fn close(a: f32, b: f32) -> bool {
    (a - b).abs() < 0.51
}

fn right_below(bounds: Rect) -> f32 {
    bounds.y + bounds.height
}

#[test]
fn the_gear_reads_settings_with_its_chord_on_every_platform() {
    let hint = |platform| Command::SettingsOpen.hint(platform);
    assert_eq!(hint(Platform::Windows).as_deref(), Some("Ctrl+,"));
    assert_eq!(hint(Platform::Linux).as_deref(), Some("Ctrl+,"));
    assert_eq!(hint(Platform::Mac).as_deref(), Some("⌘,"));
}

#[gpui_kit::test]
fn the_header_is_the_reference_band_with_our_brand(cx: &mut TestAppContext) {
    let mut ui = mount_shell(cx);
    let tree = ui.frame();
    tree.assert_no_conflicts();
    let sidebar = tree.expect("sidebar").bounds;
    let band = tree.expect(HEADER);
    assert_eq!(band.role, Role::Region);
    assert_eq!(band.bounds.y, 0.);
    assert_eq!(band.bounds.height, SIDEBAR_HEADER.as_f32());

    // Hide, the brand, settings, left to right (SH-12).
    let order = [HIDE, BRAND, SETTINGS].map(|id| tree.expect(id).bounds);
    for pair in order.windows(2) {
        assert!(right(pair[0]) <= pair[1].x, "{order:?}");
    }
    let [hide, brand, settings] = order;
    // 12 px in from each side, 8 px between hide and the brand, the free
    // space before settings.
    assert_eq!(hide.x - sidebar.x, space::LG.as_f32());
    assert_eq!(right(sidebar) - right(settings), space::LG.as_f32());
    assert_eq!(brand.x - right(hide), space::MD.as_f32());
    assert!(settings.x - right(brand) > space::MD.as_f32());
    // Every button is the design system's control, centred in the band.
    for (id, _) in BUTTONS {
        let button = tree.expect(id);
        assert_eq!(button.role, Role::IconButton, "{id}");
        assert_eq!(button.bounds.width, ControlSize::Medium.height().as_f32());
        assert!(close(middle(button.bounds), middle(band.bounds)), "{id}");
    }

    // Our brand: a heading named with the open project's name, no control;
    // the switcher after it waits for a second project.
    let heading = tree.expect(BRAND);
    assert_eq!(heading.role, Role::Heading);
    assert_eq!(&*heading.label, "Advanced Roguelike Prototype");
    assert_eq!(heading.command, None);
    let switch = tree.expect(super::SWITCH);
    assert!(switch.states.disabled);
    assert_eq!(switch.command.as_deref(), Some("project.switch"));
    let state = header(&mut ui);
    assert_eq!(state["brand"], json!("Advanced Roguelike Prototype"));
    // The search field lies under the header, the tree under the field.
    let search = tree.expect("sidebar.search").bounds;
    assert!(search.y >= right_below(band.bounds));
    assert!(tree.expect("sidebar.tree").bounds.y >= right_below(search));
}

#[gpui_kit::test]
fn the_header_serves_every_item(cx: &mut TestAppContext) {
    let mut ui = mount_shell(cx);
    let study = format!("study:{}", crate::library::fixture::SCENE);
    for section in ["styles", study.as_str(), "overview"] {
        run(&mut ui, "tree.open", json!({ "item": section })).unwrap();
        let tree = ui.frame();
        for id in [HIDE, BRAND, SETTINGS] {
            assert!(tree.contains(id), "{section}: {id}");
        }
    }
}

#[gpui_kit::test]
fn every_button_runs_a_command_of_the_table_and_its_tooltip_has_the_chord(cx: &mut TestAppContext) {
    let mut ui = mount_shell(cx);
    let tree = ui.frame();
    for (id, command) in BUTTONS {
        let button = tree.expect(id);
        assert_eq!(button.command.as_deref(), Some(command.id()), "{id}");
        let hint = ui.read(|_, cx| commands::hint(command, cx));
        assert!(hint.is_some(), "`{}` has a chord to show", command.id());
    }
    let labels: Vec<_> = BUTTONS
        .iter()
        .map(|(id, _)| tree.expect(id).label.to_string())
        .collect();
    assert_eq!(labels, ["Hide sidebar", "Settings"]);
    // What the pointer shows over the gear: the label, two spaces, the chord.
    let (tooltip, hint) = ui.read(|_, cx| {
        (
            IconButton::new(SETTINGS, IconName::Settings, "Settings")
                .runs(Command::SettingsOpen, cx)
                .tooltip_text(),
            commands::hint(Command::SettingsOpen, cx).unwrap(),
        )
    });
    assert_eq!(tooltip.as_ref(), format!("Settings  {hint}"));
}

#[gpui_kit::test]
fn the_buttons_answer_the_pointer_and_the_keyboard_in_order(cx: &mut TestAppContext) {
    let mut ui = mount_shell(cx);
    for (id, _) in BUTTONS {
        ui.hover(id);
        let tree = ui.frame();
        assert!(tree.expect(id).states.hovered, "{id} answers hover");
        ui.mouse_down(id, MouseButton::Left);
        assert!(ui.find(id).states.pressed, "{id} shows pressed");
        // Released away from it, so nothing runs.
        ui.hover(BRAND);
        ui.mouse_up(BRAND, MouseButton::Left);
        assert!(!ui.find(id).states.pressed, "{id}");
    }
    // The brand is no control: the pointer over it lights nothing.
    ui.hover(BRAND);
    assert!(!ui.find(BRAND).states.hovered);

    // Tab reaches the buttons in their order, the brand never.
    let mut reached: Vec<String> = Vec::new();
    for _ in 0..40 {
        ui.press("tab");
        let tree = ui.frame();
        if let Some((id, _)) = BUTTONS
            .iter()
            .find(|(id, _)| tree.expect(id).states.focused)
        {
            if reached.last().map(String::as_str) != Some(id) {
                reached.push(id.to_string());
            }
            if reached.len() == BUTTONS.len() {
                break;
            }
        } else if !reached.is_empty() {
            break;
        }
        assert!(!tree.expect(BRAND).states.focused);
    }
    assert_eq!(reached, BUTTONS.map(|(id, _)| id.to_string()));
}

#[gpui_kit::test]
fn the_gear_opens_the_settings_and_the_keyboard_comes_back_to_it(cx: &mut TestAppContext) {
    let mut ui = mount_shell(cx);
    assert_eq!(header(&mut ui)["settings"]["open"], json!(false));
    ui.click(SETTINGS);
    let tree = ui.wait_until("the settings", |tree| tree.contains("settings"));
    let dialog = tree.expect("settings");
    assert_eq!((dialog.role, &*dialog.label), (Role::Dialog, "Settings"));
    assert!(dialog.states.modal);
    assert!(
        tree.expect(SETTINGS).states.selected,
        "the gear shows pressed"
    );
    assert_eq!(header(&mut ui)["settings"]["open"], json!(true));
    // The one setting there is, its current value checked, each choice
    // running the table's command.
    let chosen = ui.read(|_, cx| appearance::preference(cx));
    for preference in Preference::ALL {
        let row = tree.expect(&format!("settings.appearance.{}", preference.key()));
        assert_eq!(row.states.selected, preference == chosen, "{preference:?}");
        assert_eq!(row.command.as_deref(), Some(Command::AppearanceSet.id()));
    }
    // That the rest comes later is said.
    let subtitle = tree
        .expect("settings")
        .description
        .clone()
        .unwrap_or_default();
    assert!(subtitle.contains("the others come"), "{subtitle}");

    ui.click("settings.appearance.light");
    assert_eq!(
        ui.read(|_, cx| appearance::preference(cx)),
        Preference::Light
    );
    assert!(ui.find("settings.appearance.light").states.selected);

    ui.press("escape");
    let tree = ui.wait_until("the settings to close", |tree| !tree.contains("settings"));
    assert!(!tree.expect(SETTINGS).states.selected);
    assert!(
        tree.expect(SETTINGS).states.focused,
        "the keyboard is back on the gear"
    );
    assert_eq!(header(&mut ui)["settings"]["open"], json!(false));
}

#[gpui_kit::test]
fn the_chord_opens_the_settings_with_the_sidebar_away(cx: &mut TestAppContext) {
    let mut ui = mount_shell(cx);
    run(&mut ui, "sidebar.toggle", json!({})).unwrap();
    ui.advance(ui::motion::duration::GLIDE * 3);
    assert!(!ui.frame().contains(SETTINGS));
    press(&mut ui, Command::SettingsOpen);
    ui.wait_until("the settings", |tree| tree.contains("settings"));
    // Opening what is open leaves it open.
    run(&mut ui, "settings.open", json!({})).unwrap();
    assert!(ui.frame().contains("settings"));
    ui.click("settings.action.done");
    ui.wait_until("the settings to close", |tree| !tree.contains("settings"));
    assert_eq!(header(&mut ui)["settings"]["open"], json!(false));
}
