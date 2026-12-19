//! The editor's frame as a whole (`docs/screens.md`, "Layout"): where each
//! region sits at the mockups' size, and that every control in it runs a
//! command of the table.

use crate::commands::Command;
use crate::library::fixture::SCENE;
use crate::metrics::{RIGHT_PANEL, STATUS_BAR};
use crate::testing::{mount_shell_with, run};
use gpui_kit::TestAppContext;
use serde_json::json;
use ui::Scheme;
use ui::automation::Tree;
use ui::metrics::{SIDEBAR_WIDTH, TITLE_BAR};
use ui::testkit::Options;

/// The mockups' logical size (`docs/mockups/views/*.png`, at 2x).
const MOCKUP: (f32, f32) = (1600., 1000.);

fn near(a: f32, b: f32) -> bool {
    (a - b).abs() <= 1.
}

/// Every control of the frame names a command of the table, but for the
/// window's own buttons, which the title bar answers. A row's chevron
/// (`<row>.disclosure`) folds what the row folds: it runs its row's command.
fn every_control_runs_a_command(tree: &Tree) {
    for node in &tree.nodes {
        if !node.role.is_interactive() || node.id.starts_with("titlebar.") {
            continue;
        }
        let command = node
            .command
            .as_deref()
            .or_else(|| {
                node.id
                    .strip_suffix(".disclosure")
                    .and_then(|row| tree.get(row))
                    .and_then(|row| row.command.as_deref())
            })
            .unwrap_or_else(|| panic!("`{}` runs no command", node.id));
        assert!(
            Command::from_id(command).is_some(),
            "`{}` names `{command}`, not in the table",
            node.id
        );
    }
}

#[gpui_kit::test]
fn the_study_opens_in_the_editors_frame(cx: &mut TestAppContext) {
    let mut ui = mount_shell_with(cx, Options::new(MOCKUP.0, MOCKUP.1).scheme(Scheme::Dark));
    run(
        &mut ui,
        "tree.open",
        json!({ "item": format!("study:{SCENE}") }),
    )
    .unwrap();
    let tree = ui.frame();
    let (width, height) = MOCKUP;

    // The sidebar on the left, the main column beside it.
    let sidebar = tree.expect("sidebar").bounds;
    assert!(near(sidebar.x, 0.) && near(sidebar.width, SIDEBAR_WIDTH.as_f32()));
    // The toolbar is the title bar of the main column.
    let toolbar = tree.expect("toolbar").bounds;
    assert!(toolbar.x >= SIDEBAR_WIDTH.as_f32() && toolbar.y < TITLE_BAR.as_f32());
    assert!(tree.expect("toolbar.title").label.starts_with("V06"));
    // The right panel along the right edge, the Outliner over the Inspector.
    let panel = tree.expect("panel").bounds;
    assert!(near(panel.x + panel.width, width) && near(panel.width, RIGHT_PANEL.as_f32()));
    assert!(tree.expect("panel.outliner").bounds.y < tree.expect("panel.inspector").bounds.y);
    // The viewport over the dock, both between the sidebar and the panel.
    let viewport = tree.expect("viewport").bounds;
    let dock = tree.expect("dock").bounds;
    assert!(viewport.x > sidebar.x + sidebar.width - 1.);
    assert!(near(viewport.x + viewport.width, panel.x));
    assert!(near(dock.x, viewport.x) && near(dock.width, viewport.width));
    assert!(near(viewport.y + viewport.height, dock.y));
    assert!(tree.contains("viewport.board.stage"));
    assert!(tree.contains("dock.activity.feed"));
    // The status bar along the bottom edge, its facts only.
    let status = tree.expect("status").bounds;
    assert!(near(status.y + status.height, height) && near(status.height, STATUS_BAR.as_f32()));
    assert!(near(dock.y + dock.height, status.y));
    assert!(tree.contains("status.service"));

    every_control_runs_a_command(&tree);
}

#[gpui_kit::test]
fn the_overview_has_no_viewport_panel_or_dock(cx: &mut TestAppContext) {
    let mut ui = mount_shell_with(cx, Options::new(MOCKUP.0, MOCKUP.1).scheme(Scheme::Light));
    let tree = ui.frame();
    assert_eq!(tree.expect("toolbar.title").label, "Project overview");
    assert!(tree.contains("overview"));
    for id in ["viewport", "panel", "dock"] {
        assert!(!tree.contains(id), "the overview has no {id}");
    }
    assert!(tree.contains("status"));
    every_control_runs_a_command(&tree);
}
