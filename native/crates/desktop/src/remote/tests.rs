//! Every method of the control handler, called through the [`Handler`]
//! trait on the real window, under the test scheduler. Hideout's run over
//! its scripted agent server; the shell has none. The headless window has
//! no platform window, so the methods that act on one (move, minimize,
//! maximize, screenshot) answer `unsupported` here; the live run with
//! `appctl` exercises them on the real one.

use super::{Bridge, install_events};
use crate::commands::Command;
use crate::profile::Profile;
use crate::shell::Shell;
use crate::testing::{keys, mount_shell};
use control::api::*;
use control::wire::{Point, StateFlag};
use control::{ErrorCode, Handler as _};
use gpui_kit::TestAppContext;
use serde_json::{Value, json};
use std::time::Duration;
use ui::testkit::Harness;

struct Controlled {
    ui: Harness<Shell>,
    bridge: Bridge,
    profile: Profile,
    _directory: tempfile::TempDir,
}

/// The real window, with a control handler.
fn controlled(cx: &TestAppContext) -> Controlled {
    let directory = tempfile::tempdir().unwrap();
    let profile = Profile::new(directory.path());
    // Installed before the window, so what it does reports to it.
    let hub = cx.update(install_events);
    let mut ui = mount_shell(cx);
    let bridge = cx.update(|cx| Bridge::new(Some(profile.clone()), hub, cx));
    ui.frame();
    Controlled {
        ui,
        bridge,
        profile,
        _directory: directory,
    }
}

fn id(target: &str) -> Target {
    Target::Id(target.into())
}

fn click(target: &str) -> ClickParams {
    ClickParams {
        window: None,
        target: id(target),
        button: MouseButton::Left,
        modifiers: Modifiers::default(),
        count: 1,
    }
}

fn state_at(state: &Value, path: &str) -> Value {
    control::query::select(state, path)
        .cloned()
        .unwrap_or(Value::Null)
}

#[gpui_kit::test]
async fn the_app_names_itself_and_its_files(cx: &mut TestAppContext) {
    let c = controlled(cx);
    let info = c.bridge.app_info().await.unwrap();
    assert_eq!(info.name, crate::branding::display_name());
    assert_eq!(info.version, env!("CARGO_PKG_VERSION"));
    assert_eq!(info.profile.as_deref(), Some(c.profile.root()));
    assert_eq!(info.pid, std::process::id());

    let paths = c.bridge.profile_paths().await.unwrap();
    assert_eq!(paths.root, c.profile.root());
    assert_eq!(paths.control, c.profile.control());
    assert_eq!(paths.files["log"], c.profile.log());
    assert_eq!(paths.files["window_state"], c.profile.window_state());
}

/// The test platform's quit does nothing, so the quit itself is checked by
/// the live run with `appctl quit` (the process ends, `control.json` goes); here,
/// the answer comes first and the application still serves meanwhile.
#[gpui_kit::test]
async fn quitting_answers_first(cx: &mut TestAppContext) {
    let c = controlled(cx);
    assert_eq!(c.bridge.app_quit().await.unwrap(), Empty {});
    assert_eq!(c.bridge.window_list().await.unwrap().windows.len(), 1);
    cx.executor().advance_clock(Duration::from_millis(200));
    cx.run_until_parked();
}

/// An input answers once its window has painted it: the wait ends with the
/// window's next frame, without the clock reaching the wait's limit.
#[gpui_kit::test]
async fn an_input_answers_once_its_window_painted_a_frame(cx: &mut TestAppContext) {
    let _c = controlled(cx);
    let mut frame = cx.update(|cx| super::settle::next_frame(None, cx));
    cx.run_until_parked();
    assert_eq!(frame.try_recv(), Ok(Some(())));

    // A window that is gone is not waited for.
    let mut gone = cx.update(|cx| super::settle::next_frame(Some(WindowId(9999)), cx));
    assert_eq!(gone.try_recv(), Ok(Some(())));
}

#[gpui_kit::test]
async fn windows_are_listed_resized_and_closed(cx: &mut TestAppContext) {
    let mut c = controlled(cx);
    let list = c.bridge.window_list().await.unwrap();
    assert_eq!(list.windows.len(), 1);
    let window = &list.windows[0];
    assert_eq!(window.id.0, c.ui.window().window_id().as_u64());
    assert_eq!(
        (window.bounds.width, window.bounds.height),
        crate::testing::WINDOW_SIZE
    );
    assert_eq!(window.scheme, Scheme::Dark);
    assert_eq!(window.title, crate::branding::display_name());

    // An unknown window is named as such.
    let missing = c
        .bridge
        .window_focus(WindowParams {
            window: Some(WindowId(9999)),
        })
        .await
        .unwrap_err();
    assert_eq!(missing.code, ErrorCode::NotFound);

    // Focus inside the application: the window's root takes the keyboard back.
    c.ui.update(|_, window, cx| window.blur(cx));
    c.bridge
        .window_focus(WindowParams::default())
        .await
        .unwrap();
    assert!(c.ui.update(|_, window, cx| window.focused(cx).is_some()));

    let resized = c
        .bridge
        .window_resize(ResizeParams {
            window: None,
            width: 1000.,
            height: 700.,
        })
        .await
        .unwrap();
    assert_eq!((resized.bounds.width, resized.bounds.height), (1000., 700.));

    // These need a platform window, which a headless one does not have.
    for error in [
        c.bridge
            .window_move(MoveParams {
                window: None,
                x: 10.,
                y: 10.,
            })
            .await
            .unwrap_err(),
        c.bridge
            .window_minimize(WindowParams::default())
            .await
            .unwrap_err(),
        c.bridge
            .window_maximize(WindowParams::default())
            .await
            .unwrap_err(),
        c.bridge
            .ui_screenshot(ScreenshotParams::default())
            .await
            .unwrap_err(),
    ] {
        assert_eq!(error.code, ErrorCode::Unsupported, "{error:?}");
    }

    c.bridge
        .window_close(WindowParams::default())
        .await
        .unwrap();
    cx.run_until_parked();
    assert!(c.bridge.window_list().await.unwrap().windows.is_empty());
    assert_eq!(
        c.bridge.ui_snapshot(None).await.unwrap_err().code,
        ErrorCode::Unavailable
    );
}

#[gpui_kit::test]
async fn the_scheme_is_read_and_changed(cx: &mut TestAppContext) {
    let mut c = controlled(cx);
    let read = c
        .bridge
        .window_scheme(SchemeParams::default())
        .await
        .unwrap();
    assert_eq!(read.scheme, Scheme::Dark);
    let changed = c
        .bridge
        .window_scheme(SchemeParams {
            window: None,
            scheme: Some(Scheme::Light),
        })
        .await
        .unwrap();
    assert_eq!(changed.scheme, Scheme::Light);
    assert_eq!(c.ui.read(|_, cx| cx.theme_scheme()), ui::Scheme::Light);
    assert_eq!(
        state_at(&c.bridge.state().await.unwrap(), "settings.scheme"),
        json!("light")
    );
}

trait ThemeScheme {
    fn theme_scheme(&self) -> ui::Scheme;
}

impl ThemeScheme for gpui_kit::App {
    fn theme_scheme(&self) -> ui::Scheme {
        use ui::ActiveTheme as _;
        self.theme().scheme
    }
}

/// A frame that uses every role and every flag of the tree, every optional
/// field, nested nodes, a clipped node and a duplicated id.
struct Everything;

impl gpui_kit::Render for Everything {
    fn render(
        &mut self,
        _: &mut gpui_kit::Window,
        _: &mut gpui_kit::Context<Self>,
    ) -> impl gpui_kit::IntoElement {
        use gpui_kit::{InteractiveElement as _, ParentElement as _, Styled as _, div, px};
        use ui::Automation as _;
        use ui::automation::{Node, Role};
        let roles = control::wire::Role::ALL.map(|role| {
            let ui_role: Role = serde_json::from_value(json!(role.name()))
                .unwrap_or_else(|_| panic!("the ui crate has no role `{role}`"));
            div().h(px(4.)).w(px(40.)).automation(Node::new(
                format!("role.{role}"),
                ui_role,
                role.name(),
            ))
        });
        let every_flag = Node::new("flags", Role::Button, "Flags")
            .value("7")
            .description("Every flag")
            .command("settings.open")
            .hovered(true)
            .pressed(true)
            .focused(true)
            .focus_visible(true)
            .selected(true)
            .beside(true)
            .checked(true)
            .expanded(true)
            .disabled(true)
            .read_only(true)
            .busy(true)
            .invalid(true)
            .modal(true)
            .unread(true);
        div()
            .p(px(10.))
            .flex()
            .flex_col()
            .children(roles)
            .child(
                div()
                    .p(px(4.))
                    .child(div().h(px(10.)).w(px(40.)).automation(every_flag))
                    .automation(Node::new("parent", Role::Region, "Parent")),
            )
            .child(
                div().h(px(0.)).overflow_hidden().child(
                    div().h(px(10.)).w(px(10.)).automation(Node::new(
                        "hidden",
                        Role::Text,
                        "Clipped",
                    )),
                ),
            )
            .child(
                div()
                    .id("a")
                    .child(div().h(px(2.)).w(px(2.)).automation(Node::new(
                        "twice",
                        Role::Text,
                        "One",
                    ))),
            )
            .child(
                div()
                    .id("b")
                    .child(div().h(px(2.)).w(px(2.)).automation(Node::new(
                        "twice",
                        Role::Text,
                        "Two",
                    ))),
            )
    }
}

#[gpui_kit::test]
fn the_ui_tree_serializes_to_the_wire_tree_with_identical_json(cx: &mut TestAppContext) {
    let mut ui = Harness::mount(cx, ui::testkit::Options::new(400., 600.), |_, cx| {
        gpui_kit::AppContext::new(cx, |_| Everything)
    });
    let tree = ui.frame();
    let wire = super::input::convert(&tree);
    let ui_json = serde_json::to_value(&tree).unwrap();
    assert_eq!(serde_json::to_value(&wire).unwrap(), ui_json);
    // And back, unchanged.
    let back: ui::automation::Tree = serde_json::from_value(ui_json.clone()).unwrap();
    assert_eq!(back, tree);

    // The frame really holds everything the shape can carry.
    assert_eq!(wire.nodes.len(), control::wire::Role::ALL.len() + 5);
    let flags = wire.get("flags").unwrap();
    assert_eq!(flags.parent.as_deref(), Some("parent"));
    assert_eq!(
        flags.states.set_flags().collect::<Vec<_>>(),
        StateFlag::ALL
            .into_iter()
            .filter(|flag| *flag != StateFlag::Clipped)
            .collect::<Vec<_>>()
    );
    assert_eq!(flags.command.as_deref(), Some("settings.open"));
    assert!(wire.get("hidden").unwrap().states.clipped);
    assert_eq!(
        ui_json["conflicts"],
        json!([{ "kind": "duplicate-id", "id": "twice", "count": 2 }])
    );
}

#[gpui_kit::test]
async fn the_snapshot_is_the_last_frame_in_the_wire_shape(cx: &mut TestAppContext) {
    let mut c = controlled(cx);
    let painted = c.ui.frame();
    let wire = c.bridge.ui_snapshot(None).await.unwrap();
    assert_eq!(
        serde_json::to_value(&wire).unwrap(),
        serde_json::to_value(&painted).unwrap()
    );
    assert!(wire.get("sidebar.tree.overview").is_some());
}

#[gpui_kit::test]
async fn a_click_by_id_opens_the_item_and_names_what_it_hit(cx: &mut TestAppContext) {
    let mut c = controlled(cx);
    let pointed = c
        .bridge
        .ui_click(click("sidebar.tree.study-v06_moulin_pastorale"))
        .await
        .unwrap();
    assert_eq!(
        pointed.id.as_deref(),
        Some("sidebar.tree.study-v06_moulin_pastorale")
    );
    let tree = c.ui.frame();
    assert!(tree.expect("toolbar.title").label.starts_with("V06"));
    assert!(
        tree.expect("sidebar.tree.study-v06_moulin_pastorale")
            .states
            .selected
    );

    // A point aims too; one outside the window, or a missing element, does not.
    let segment = tree.expect("sidebar.tree.styles").bounds.center();
    let at_point = c
        .bridge
        .ui_click(ClickParams {
            target: Target::Point(Point::new(segment.x.as_f32(), segment.y.as_f32())),
            ..click("unused")
        })
        .await
        .unwrap();
    assert_eq!(at_point.id.as_deref(), Some("sidebar.tree.styles"));
    let outside = c
        .bridge
        .ui_click(ClickParams {
            target: Target::Point(Point::new(5000., 10.)),
            ..click("unused")
        })
        .await
        .unwrap_err();
    assert_eq!(outside.code, ErrorCode::NotVisible);
    let missing = c
        .bridge
        .ui_click(click("sidebar.tree.gone"))
        .await
        .unwrap_err();
    assert_eq!(missing.code, ErrorCode::NotFound);
}

#[gpui_kit::test]
async fn hover_press_and_release_show_their_states(cx: &mut TestAppContext) {
    let mut c = controlled(cx);
    let target = "sidebar.tree.styles";
    c.bridge
        .ui_hover(HoverParams {
            window: None,
            target: id(target),
            modifiers: Modifiers::default(),
        })
        .await
        .unwrap();
    assert!(c.ui.frame().expect(target).states.hovered);

    c.bridge
        .ui_press(PressParams {
            window: None,
            target: id(target),
            button: MouseButton::Left,
            modifiers: Modifiers::default(),
        })
        .await
        .unwrap();
    assert!(c.ui.frame().expect(target).states.pressed);
    // Released where the pointer is.
    let released = c.bridge.ui_release(ReleaseParams::default()).await.unwrap();
    assert_eq!(released.id.as_deref(), Some(target));
    let tree = c.ui.frame();
    let segment = tree.expect(target);
    assert!(segment.states.hovered && !segment.states.pressed);
    assert!(segment.states.selected, "the release clicked it");
}

/// Hideout drags its split's divider here; the shell's handle is the
/// sidebar's edge.
#[gpui_kit::test]
async fn a_drag_moves_the_sidebar_edge(cx: &mut TestAppContext) {
    let mut c = controlled(cx);
    let edge = c.ui.frame().expect("sidebar.edge").bounds.center();
    let before = state_at(&c.bridge.state().await.unwrap(), "sidebar.width");
    let dragged = c
        .bridge
        .ui_drag(DragParams {
            window: None,
            from: id("sidebar.edge"),
            to: Target::Point(Point::new(edge.x.as_f32() + 60., edge.y.as_f32())),
            button: MouseButton::Left,
            modifiers: Modifiers::default(),
            steps: 5,
        })
        .await
        .unwrap();
    assert_eq!(dragged.from.id.as_deref(), Some("sidebar.edge"));
    let after = state_at(&c.bridge.state().await.unwrap(), "sidebar.width");
    assert!(
        after.as_f64().unwrap() > before.as_f64().unwrap(),
        "{before} then {after}"
    );
}

/// Hideout scrolls its list of chats; the shell's lists hold nothing yet,
/// so the gallery's page is the one that scrolls.
#[gpui_kit::test]
async fn the_wheel_scrolls_the_page_under_the_pointer(cx: &mut TestAppContext) {
    let mut c = controlled(cx);
    for (id, args) in [
        ("gallery.open", json!({})),
        ("gallery.section", json!({ "section": "buttons" })),
    ] {
        c.bridge
            .command_run(CommandRunParams {
                window: None,
                id: id.into(),
                args: args.as_object().cloned().unwrap_or_default(),
            })
            .await
            .unwrap();
    }
    let before = c.ui.frame().expect("gallery.title").bounds.y;
    c.bridge
        .ui_scroll(ScrollParams {
            window: None,
            target: id("gallery.page"),
            dx: 0.,
            dy: 200.,
            unit: ScrollUnit::Pixels,
            modifiers: Modifiers::default(),
        })
        .await
        .unwrap();
    let after = c.ui.frame().expect("gallery.title").bounds.y;
    assert!(
        after < before,
        "a positive dy reveals what is below: {before} then {after}"
    );
}

/// Hideout's message box takes the keys and the text; the shell has no
/// field of its own, so the gallery's form stands in, and a chord of the
/// table reaches the window once the gallery is closed.
#[gpui_kit::test]
async fn focus_keys_and_text_reach_a_field_and_the_window(cx: &mut TestAppContext) {
    let mut c = controlled(cx);
    for (target, code) in [
        ("sidebar.tree", ErrorCode::Disabled),
        ("sidebar.gone", ErrorCode::NotFound),
    ] {
        let error = c
            .bridge
            .ui_focus(FocusParams {
                window: None,
                id: target.into(),
            })
            .await
            .unwrap_err();
        assert_eq!(error.code, code, "{target}");
    }

    let field = "gallery.text_field.form.name";
    for (id, args) in [
        ("gallery.open", json!({})),
        ("gallery.section", json!({ "section": "text_field" })),
    ] {
        c.bridge
            .command_run(CommandRunParams {
                window: None,
                id: id.into(),
                args: args.as_object().cloned().unwrap_or_default(),
            })
            .await
            .unwrap();
    }
    // Something else takes the keyboard, then the field gets it by id.
    c.ui.update(|_, window, cx| window.blur(cx));
    c.bridge
        .ui_focus(FocusParams {
            window: None,
            id: field.into(),
        })
        .await
        .unwrap();
    assert!(c.ui.frame().expect(field).states.focused);

    // Accents and emoji arrive as text, in one piece.
    c.bridge
        .ui_key(KeyParams {
            window: None,
            keys: vec!["ctrl-a".into(), "backspace".into()],
        })
        .await
        .unwrap();
    let text = "Café naïve 🚀";
    c.bridge
        .ui_type(TypeParams {
            window: None,
            text: text.into(),
            id: Some(field.into()),
        })
        .await
        .unwrap();
    assert_eq!(c.ui.frame().expect(field).value.as_deref(), Some(text));

    // A chord of the table changes the viewport's mode of the open study.
    for (id, args) in [
        ("gallery.close", json!({})),
        ("tree.open", json!({ "item": "study:v06_moulin_pastorale" })),
    ] {
        c.bridge
            .command_run(CommandRunParams {
                window: None,
                id: id.into(),
                args: args.as_object().cloned().unwrap_or_default(),
            })
            .await
            .unwrap();
    }
    let chord = c.ui.read(|_, cx| keys(Command::ViewportMap, cx));
    c.bridge
        .ui_key(KeyParams {
            window: None,
            keys: vec![chord],
        })
        .await
        .unwrap();
    assert_eq!(
        state_at(&c.bridge.state().await.unwrap(), "navigation.mode"),
        json!("map")
    );
    assert!(c.ui.frame().contains("viewport.map"));
    let bad = c
        .bridge
        .ui_key(KeyParams {
            window: None,
            keys: vec!["ctrl-".into()],
        })
        .await
        .unwrap_err();
    assert_eq!(bad.code, ErrorCode::InvalidParams);
}

/// Each keystroke of one `ui.key` is its own turn of the application, as the
/// platform delivers a person's keys: what a key starts, such as a field's
/// change event, is handled before the next key arrives. Pressed in one turn,
/// Backspace's change event reached the gallery's form after Enter's refusal
/// and cleared its reason.
#[gpui_kit::test]
async fn each_key_of_a_sequence_is_handled_before_the_next(cx: &mut TestAppContext) {
    let mut c = controlled(cx);
    for (id, args) in [
        ("gallery.open", json!({})),
        ("gallery.section", json!({ "section": "text_field" })),
    ] {
        c.bridge
            .command_run(CommandRunParams {
                window: None,
                id: id.into(),
                args: args.as_object().cloned().unwrap_or_default(),
            })
            .await
            .unwrap();
    }
    c.bridge
        .ui_focus(FocusParams {
            window: None,
            id: "gallery.text_field.form.name".into(),
        })
        .await
        .unwrap();
    c.bridge
        .ui_key(KeyParams {
            window: None,
            keys: vec!["ctrl-a".into(), "backspace".into(), "enter".into()],
        })
        .await
        .unwrap();
    let tree = c.ui.frame();
    assert_eq!(
        tree.expect("gallery.text_field.form.status").label.as_ref(),
        "Refused"
    );
    let field = tree.expect("gallery.text_field.form.name");
    assert!(field.states.invalid, "the refusal's reason was cleared");
    assert!(field.description.is_some());
}

#[gpui_kit::test]
async fn text_with_nothing_to_take_it_is_refused(cx: &mut TestAppContext) {
    let c = controlled(cx);
    let error = c
        .bridge
        .ui_type(TypeParams {
            window: None,
            text: "lost".into(),
            id: None,
        })
        .await
        .unwrap_err();
    assert_eq!(error.code, ErrorCode::Disabled);
}

#[gpui_kit::test]
async fn commands_are_listed_with_their_rules_and_run_by_id(cx: &mut TestAppContext) {
    let mut c = controlled(cx);
    let list = c
        .bridge
        .command_list(CommandListParams::default())
        .await
        .unwrap();
    assert_eq!(list.commands.len(), Command::ALL.len());
    let find = |list: &CommandList, id: &str| {
        list.commands
            .iter()
            .find(|command| command.id == id)
            .cloned()
            .unwrap()
    };
    let toggle = find(&list, "sidebar.toggle");
    assert!(toggle.enabled);
    assert_eq!(
        toggle.keys,
        [c.ui.read(|_, cx| keys(Command::SidebarToggle, cx))]
    );
    assert_eq!(toggle.scope, "window");
    assert!(toggle.surfaces.contains(&"menu".to_string()));
    // A command that is not built is listed, disabled with its reason.
    let walk = find(&list, "walk.start");
    assert!(!walk.enabled);
    assert_eq!(walk.reason.as_deref(), Command::WalkStart.not_built());
    // A command that is built is listed, disabled with its rule's reason.
    let render = find(&list, "render.start");
    assert!(!render.enabled);
    assert!(
        render
            .reason
            .as_deref()
            .is_some_and(|reason| reason.starts_with("Open a study"))
    );
    // The viewport's modes wait for an item with a viewport.
    assert!(!find(&list, "viewport.live").enabled);
    let close = find(&list, "gallery.close");
    assert!(!close.enabled);
    assert_eq!(
        close.reason.as_deref(),
        Some("The component gallery is not open.")
    );
    let appearance = find(&list, "appearance.set");
    assert_eq!(
        appearance.reason.as_deref(),
        Some("needs the argument `appearance`")
    );
    assert_eq!(appearance.params[0].kind, "text");
    let enabled = c
        .bridge
        .command_list(CommandListParams {
            window: None,
            enabled_only: true,
        })
        .await
        .unwrap();
    assert!(enabled.commands.iter().all(|command| command.enabled));
    assert!(enabled.commands.len() < list.commands.len());

    let mut args = serde_json::Map::new();
    args.insert("appearance".into(), json!("light"));
    c.bridge
        .command_run(CommandRunParams {
            window: None,
            id: "appearance.set".into(),
            args,
        })
        .await
        .unwrap();
    assert_eq!(
        state_at(&c.bridge.state().await.unwrap(), "settings.appearance"),
        json!("light")
    );
    c.bridge
        .command_run(CommandRunParams {
            window: None,
            id: "tree.open".into(),
            args: json!({ "item": "styles" }).as_object().unwrap().clone(),
        })
        .await
        .unwrap();
    assert_eq!(c.ui.frame().expect("toolbar.title").label, "Styles");

    for (id, args, code) in [
        ("section.fly", json!({}), ErrorCode::NotFound),
        ("appearance.set", json!({}), ErrorCode::InvalidParams),
        ("gallery.close", json!({}), ErrorCode::Disabled),
    ] {
        let error = c
            .bridge
            .command_run(CommandRunParams {
                window: None,
                id: id.into(),
                args: args.as_object().unwrap().clone(),
            })
            .await
            .unwrap_err();
        assert_eq!(error.code, code, "{id}");
    }
}

#[gpui_kit::test]
async fn the_state_reports_the_sidebar_the_layout_and_the_navigation(cx: &mut TestAppContext) {
    let mut c = controlled(cx);
    let state = c.bridge.state().await.unwrap();
    for section in [
        "sidebar",
        "layout",
        "navigation",
        "notices",
        "gallery",
        "windows",
        "settings",
    ] {
        assert!(state.get(section).is_some(), "no `{section}` in {state:#}");
    }
    assert_eq!(state_at(&state, "navigation.item"), json!("overview"));
    assert_eq!(state_at(&state, "navigation.items.0"), json!("overview"));
    assert_eq!(state_at(&state, "gallery"), Value::Null);
    assert_eq!(state_at(&state, "notices"), json!([]));
    assert_eq!(
        state_at(&state, "sidebar.header.brand"),
        json!("Advanced Roguelike Prototype"),
        "the open project names the header"
    );
    assert_eq!(state_at(&state, "sidebar.collapsed"), json!(false));
    assert_eq!(state_at(&state, "layout.sidebar"), json!("docked"));

    c.bridge
        .ui_click(click("sidebar.tree.study-v06_moulin_pastorale"))
        .await
        .unwrap();
    c.bridge.ui_click(click("sidebar.settings")).await.unwrap();
    c.ui.frame();
    let state = c.bridge.state().await.unwrap();
    assert_eq!(
        state_at(&state, "navigation.item"),
        json!("study:v06_moulin_pastorale")
    );
    assert_eq!(state_at(&state, "navigation.mode"), json!("board"));
    assert_eq!(state_at(&state, "dock.tab"), json!("activity"));
    assert_eq!(
        state_at(&state, "sidebar.header.settings.open"),
        json!(true)
    );
}

/// Hideout's subscriptions also carry the agent server's events and the
/// notices its panes show; the shell has neither yet.
#[gpui_kit::test]
async fn subscriptions_receive_commands_and_trees(cx: &mut TestAppContext) {
    let mut c = controlled(cx);
    let mut events = c
        .bridge
        .events_subscribe(SubscribeParams::default())
        .await
        .unwrap();
    let mut commands_only = c
        .bridge
        .events_subscribe(SubscribeParams {
            topics: vec![Topic::Command],
        })
        .await
        .unwrap();

    c.bridge
        .ui_click(click("sidebar.tree.styles"))
        .await
        .unwrap();
    assert_eq!(
        commands_only.try_recv().unwrap(),
        Event::Command {
            id: "tree.open".into(),
            args: json!({ "item": "styles" }).as_object().unwrap().clone(),
            refused: None,
        }
    );
    // A refused command says why.
    let _ = c
        .bridge
        .command_run(CommandRunParams {
            window: None,
            id: "gallery.close".into(),
            args: Default::default(),
        })
        .await;
    match commands_only.try_recv().unwrap() {
        Event::Command { id, refused, .. } => {
            assert_eq!(id, "gallery.close");
            assert_eq!(
                refused.as_deref(),
                Some("The component gallery is not open.")
            );
        }
        other => panic!("{other:?}"),
    }
    assert!(
        commands_only.try_recv().is_err(),
        "only commands on that one"
    );

    // Trees are checked a short while after a frame.
    c.ui.frame();
    c.ui.advance(super::events::THROTTLE * 2);
    c.ui.frame();
    c.ui.advance(super::events::THROTTLE * 2);

    let mut seen = Vec::new();
    while let Ok(event) = events.try_recv() {
        seen.push(event);
    }
    assert!(
        seen.iter().any(|event| matches!(event, Event::Tree { .. })),
        "{seen:#?}"
    );
    assert!(
        seen.iter()
            .any(|event| matches!(event, Event::Command { .. })),
        "every topic by default"
    );
}

#[gpui_kit::test]
async fn the_log_tail_reads_the_profile_log(cx: &mut TestAppContext) {
    let c = controlled(cx);
    let log = c.profile.log();
    std::fs::create_dir_all(log.parent().unwrap()).unwrap();
    std::fs::write(
        &log,
        "2026-12-10T02:30:00.000Z INFO  desktop: profile: here\n\
         2026-12-10T02:30:01.000Z ERROR desktop: lost\n",
    )
    .unwrap();
    let tail = c
        .bridge
        .log_tail(LogTailParams {
            lines: 5,
            level: Some(LogLevel::Error),
        })
        .await
        .unwrap();
    assert_eq!(tail.lines.len(), 1);
    assert_eq!(tail.lines[0].message, "lost");
}

#[gpui_kit::test]
async fn a_sample_counts_real_frames_and_the_lists(cx: &mut TestAppContext) {
    let mut c = controlled(cx);
    for _ in 0..3 {
        c.ui.frame();
    }
    let sample = c
        .bridge
        .perf_sample(PerfParams {
            window: None,
            reset: true,
        })
        .await
        .unwrap();
    assert!(sample.frames.count >= 3, "{sample:?}");
    assert!(sample.frames.max_ms >= sample.frames.p50_ms);
    // The recorded service lists six zone folders under four letters (a
    // row per letter), twelve places (four shown while the group is
    // folded), six studies and the styles, so the tree shows the overview,
    // the deliverables and fifteen rows; and forty entries.
    assert_eq!(sample.lists["sidebar.rows"], 17);
    assert_eq!(sample.lists["activity.rows"], 40);
    if cfg!(windows) {
        assert!(sample.memory.resident_bytes.is_some());
    }
    // The reset started a new period.
    let next = c.bridge.perf_sample(PerfParams::default()).await.unwrap();
    assert_eq!(next.frames.count, 0);
}

#[gpui_kit::test]
async fn a_wait_on_the_state_flags_reads_the_tree(cx: &mut TestAppContext) {
    // The server's queries (`ui.find`, `ui.wait`) read `ui_snapshot`: a flag
    // set by input shows in it as soon as a frame is drawn.
    let mut c = controlled(cx);
    c.bridge
        .ui_hover(HoverParams {
            window: None,
            target: id("sidebar.settings"),
            modifiers: Modifiers::default(),
        })
        .await
        .unwrap();
    c.ui.frame();
    let tree = c.bridge.ui_snapshot(None).await.unwrap();
    let query = Query {
        states: [(StateFlag::Hovered, true)].into(),
        ..Query::default()
    };
    let found = query.find(&tree).unwrap();
    assert_eq!(
        found
            .iter()
            .map(|node| node.id.as_str())
            .collect::<Vec<_>>(),
        ["sidebar.settings"]
    );
}
