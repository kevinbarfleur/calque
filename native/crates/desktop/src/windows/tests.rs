//! The window opener (F-035), on the toolkit's test platform: the main
//! window's title (D-013), one window per item brought forward on a second
//! request, frames kept per kind, closing, and every window reached by the
//! control surface, through a probe kind that only the tests compile.

use super::{Kind, Opened, Target, all, close, find, init, open, retitle, root_focus};
use crate::remote::{Bridge, install_events};
use crate::shell::{self, Shell};
use crate::state::frame::{self, Frame, Framing, Screen};
use crate::store::{self, Key, UiState};
use crate::testing::mount_shell;
use control::api::{
    ClickParams, CommandListParams, Modifiers, MouseButton, WindowId, WindowParams,
};
use control::wire::Tree;
use control::{ErrorCode, Handler as _};
use gpui_kit::{
    AnyWindowHandle, App, AppContext as _, Bounds, Context, DisplayId, FocusHandle, Focusable,
    InteractiveElement as _, IntoElement, ParentElement as _, Render, Styled as _, Task,
    TestAppContext, VisualTestContext, Window, div, point, px, size,
};
use serde_json::Value;
use std::cell::Cell;
use std::rc::Rc;
use ui::Scheme;
use ui::testkit;

pub const PROBE_TITLE: &str = "Probe";
pub const PROBE_FRAMES: Key<Vec<Frame>> = Key::new("probe_frames", Vec::new);
pub const PROBE_FRAMING: Framing = Framing {
    frames: &PROBE_FRAMES,
    size: size(px(640.), px(480.)),
    min_size: size(px(320.), px(240.)),
};

/// What a probe window shows: a button that counts its presses.
pub struct Probe {
    focus: FocusHandle,
    presses: usize,
}

impl Probe {
    fn new(cx: &mut Context<Self>) -> Self {
        Self {
            focus: cx.focus_handle(),
            presses: 0,
        }
    }
}

impl Focusable for Probe {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus.clone()
    }
}

impl Render for Probe {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let probe = cx.weak_entity();
        div().size_full().track_focus(&self.focus).child(
            ui::Button::new("probe.press", format!("Pressed {}", self.presses)).on_click(
                move |_, _, cx| {
                    let _ = probe.update(cx, |probe, cx| {
                        probe.presses += 1;
                        cx.notify();
                    });
                },
            ),
        )
    }
}

fn probe(item: &str) -> Target {
    Target::item(Kind::Probe, item)
}

/// Asks for the probe window of `item`, counting the windows built.
fn open_probe(cx: &mut TestAppContext, item: &str, built: &Rc<Cell<usize>>) -> Task<Opened> {
    let built = built.clone();
    cx.update(|cx| request(probe(item), built, cx))
}

fn request(target: Target, built: Rc<Cell<usize>>, cx: &mut App) -> Task<Opened> {
    open(target, cx, move |_, cx| {
        built.set(built.get() + 1);
        cx.new(Probe::new)
    })
}

fn platform_title(window: AnyWindowHandle, cx: &mut TestAppContext) -> Option<String> {
    VisualTestContext::from_window(window, cx).window_title()
}

fn focused(window: AnyWindowHandle, cx: &mut TestAppContext) -> Option<FocusHandle> {
    window
        .update(cx, |_, window, cx| window.focused(cx))
        .unwrap()
}

fn label(tree: &Tree, id: &str) -> String {
    tree.get(id)
        .unwrap_or_else(|| panic!("no node `{id}`"))
        .label
        .clone()
}

/// D-013: the main window opens titled with the display name the branding
/// file owns, and the control surface reports that title and what the
/// window shows.
#[gpui_kit::test]
async fn the_main_window_is_titled_from_the_branding(cx: &mut TestAppContext) {
    testkit::init(cx, Scheme::Dark);
    cx.update(shell::bind_keys);
    let hub = cx.update(install_events);
    let bridge = cx.update(|cx| Bridge::new(None, hub, cx));
    let window = cx
        .update(|cx| {
            open(Target::main(), cx, |window, cx| {
                cx.new(|cx| Shell::new(window, cx))
            })
        })
        .await
        .unwrap();
    cx.run_until_parked();

    let name = crate::branding::display_name();
    assert_eq!(platform_title(window, cx), Some(name.clone()));
    let list = bridge.window_list().await.unwrap();
    assert_eq!(list.windows.len(), 1);
    assert_eq!(list.windows[0].title, name);
    let state = bridge.state().await.unwrap();
    assert_eq!(state["windows"][0]["kind"], "main");
    assert_eq!(state["windows"][0]["item"], Value::Null);
    // A request for the main window brings this one forward.
    let again = cx
        .update(|cx| {
            open(Target::main(), cx, |window, cx| {
                cx.new(|cx| Shell::new(window, cx))
            })
        })
        .await
        .unwrap();
    assert_eq!(again, window);
    assert_eq!(cx.update(|cx| all(cx)), [window]);
}

/// SH-29, better than the original: the window already showing an item
/// comes forward instead of a second one opening.
#[gpui_kit::test]
async fn a_second_request_brings_the_items_window_forward(cx: &mut TestAppContext) {
    testkit::init(cx, Scheme::Dark);
    let built = Rc::new(Cell::new(0));
    let first = open_probe(cx, "a", &built).await.unwrap();
    let other = open_probe(cx, "b", &built).await.unwrap();
    assert_ne!(first, other, "another item has a window of its own");
    other
        .update(cx, |_, window, _| window.activate_window())
        .unwrap();
    cx.run_until_parked();
    assert_eq!(cx.update(|cx| cx.active_window()), Some(other));
    assert_eq!(focused(first, cx), None);

    let again = open_probe(cx, "a", &built).await.unwrap();
    cx.run_until_parked();
    assert_eq!(again, first);
    assert_eq!(built.get(), 2, "no window was built for the second request");
    assert_eq!(cx.update(|cx| all(cx)), [first, other]);
    assert_eq!(
        cx.update(|cx| cx.active_window()),
        Some(first),
        "the window came forward"
    );
    // Nothing in it had the keyboard: its content's root took it.
    let root = cx.update(|cx| root_focus(first, cx));
    assert!(root.is_some());
    assert_eq!(focused(first, cx), root);
}

/// A double click asks twice before the toolkit has opened anything: both
/// requests resolve to the one window.
#[gpui_kit::test]
async fn a_request_while_the_window_opens_waits_for_that_window(cx: &mut TestAppContext) {
    testkit::init(cx, Scheme::Dark);
    let built = Rc::new(Cell::new(0));
    let (first, second) = cx.update(|cx| {
        (
            request(probe("a"), built.clone(), cx),
            request(probe("a"), built.clone(), cx),
        )
    });
    let (first, second) = (first.await.unwrap(), second.await.unwrap());
    assert_eq!(first, second);
    assert_eq!(built.get(), 1);
    assert_eq!(cx.update(|cx| all(cx)), [first]);
}

/// An instance launched in the background never activates a window: the
/// window still gives the keyboard to its root, inside the application.
#[gpui_kit::test]
async fn in_the_background_a_window_comes_forward_without_activation(cx: &mut TestAppContext) {
    testkit::init(cx, Scheme::Dark);
    cx.update(|cx| init(true, cx));
    let built = Rc::new(Cell::new(0));
    let first = open_probe(cx, "a", &built).await.unwrap();
    let other = open_probe(cx, "b", &built).await.unwrap();
    other
        .update(cx, |_, window, _| window.activate_window())
        .unwrap();
    cx.run_until_parked();

    let again = open_probe(cx, "a", &built).await.unwrap();
    cx.run_until_parked();
    assert_eq!(again, first);
    assert_eq!(
        cx.update(|cx| cx.active_window()),
        Some(other),
        "nothing was activated"
    );
    assert_eq!(focused(first, cx), cx.update(|cx| root_focus(first, cx)));
}

/// Each kind keeps its frame under its own key, reopens there after it was
/// closed, and leaves the main window's frames alone.
#[gpui_kit::test]
async fn each_kind_reopens_at_its_own_frame(cx: &mut TestAppContext) {
    testkit::init(cx, Scheme::Dark);
    cx.update(|cx| store::install(UiState::default(), cx));
    let remembered = Frame {
        display: None,
        x: 200.,
        y: 150.,
        width: 700.,
        height: 500.,
        maximized: false,
    };
    cx.update(|cx| store::set(&PROBE_FRAMES, vec![remembered.clone()], cx));
    let built = Rc::new(Cell::new(0));
    let window = open_probe(cx, "a", &built).await.unwrap();
    let bounds = window.update(cx, |_, window, _| window.bounds()).unwrap();
    assert_eq!(bounds, remembered.bounds());

    cx.simulate_window_resize(window, size(px(800.), px(560.)));
    cx.run_until_parked();
    let frames = cx.update(|cx| store::get(&PROBE_FRAMES, cx));
    assert_eq!((frames[0].width, frames[0].height), (800., 560.));
    assert!(
        cx.update(|cx| store::get(&frame::WINDOW_FRAMES, cx))
            .is_empty(),
        "the main window's frames are its own"
    );

    assert!(cx.update(|cx| close(&probe("a"), cx)));
    cx.run_until_parked();
    assert_eq!(cx.update(|cx| find(&probe("a"), cx)), None);
    assert!(
        cx.update(|cx| all(cx)).is_empty(),
        "a closed window is forgotten"
    );
    assert!(
        !cx.update(|cx| close(&probe("a"), cx)),
        "nothing is left to close"
    );

    let reopened = open_probe(cx, "a", &built).await.unwrap();
    assert_ne!(reopened, window);
    let reopened_at = reopened.update(cx, |_, window, _| window.bounds()).unwrap();
    assert_eq!(
        reopened_at,
        Bounds {
            origin: point(px(200.), px(150.)),
            size: size(px(800.), px(560.)),
        }
    );
}

/// F-027 found that only shell windows were registered: every window the
/// opener opens is listed, read, clicked, focused and closed through the
/// control surface, and the main window is still the one a request means
/// when it names none.
#[gpui_kit::test]
async fn every_window_is_reached_through_the_control_surface(cx: &mut TestAppContext) {
    testkit::init(cx, Scheme::Dark);
    let built = Rc::new(Cell::new(0));
    // The probe opens first; the main window is listed first all the same.
    let probe_window = open_probe(cx, "a", &built).await.unwrap();
    let hub = cx.update(install_events);
    let mut ui = mount_shell(cx);
    let bridge = cx.update(|cx| Bridge::new(None, hub, cx));
    ui.frame();
    let main_id = ui.window().window_id().as_u64();
    let probe_number = probe_window.window_id().as_u64();
    let probe_id = Some(WindowId(probe_number));

    let list = bridge.window_list().await.unwrap();
    let ids: Vec<u64> = list.windows.iter().map(|window| window.id.0).collect();
    assert_eq!(ids, [main_id, probe_number]);
    assert_eq!(list.windows[0].title, crate::branding::display_name());
    assert_eq!(list.windows[1].title, PROBE_TITLE);
    assert!(
        bridge
            .ui_snapshot(None)
            .await
            .unwrap()
            .get("sidebar")
            .is_some(),
        "a request that names no window means the main one"
    );

    let tree = bridge.ui_snapshot(probe_id).await.unwrap();
    assert_eq!(label(&tree, "probe.press"), "Pressed 0");
    bridge
        .ui_click(ClickParams {
            window: probe_id,
            target: control::api::Target::Id("probe.press".into()),
            button: MouseButton::Left,
            modifiers: Modifiers::default(),
            count: 1,
        })
        .await
        .unwrap();
    let tree = bridge.ui_snapshot(probe_id).await.unwrap();
    assert_eq!(label(&tree, "probe.press"), "Pressed 1");

    probe_window
        .update(cx, |_, window, cx| window.blur(cx))
        .unwrap();
    bridge
        .window_focus(WindowParams { window: probe_id })
        .await
        .unwrap();
    assert_eq!(
        focused(probe_window, cx),
        cx.update(|cx| root_focus(probe_window, cx))
    );

    let state = bridge.state().await.unwrap();
    assert_eq!(state["windows"][1]["kind"], "probe");
    assert_eq!(state["windows"][1]["item"], "a");
    assert_eq!(state["windows"][1]["title"], PROBE_TITLE);

    // A window that shows no shell has no commands to list.
    let refused = bridge
        .command_list(CommandListParams {
            window: probe_id,
            enabled_only: false,
        })
        .await
        .unwrap_err();
    assert_eq!(refused.code, ErrorCode::Unavailable);

    bridge
        .window_close(WindowParams { window: probe_id })
        .await
        .unwrap();
    cx.run_until_parked();
    let list = bridge.window_list().await.unwrap();
    assert_eq!(list.windows.len(), 1);
    assert_eq!(list.windows[0].id.0, main_id);
    assert_eq!(cx.update(|cx| find(&probe("a"), cx)), None);
}

/// A window renamed by what it shows reports its new title to the platform
/// and to the control surface.
#[gpui_kit::test]
async fn a_window_takes_the_title_it_is_given(cx: &mut TestAppContext) {
    testkit::init(cx, Scheme::Dark);
    let hub = cx.update(install_events);
    let bridge = cx.update(|cx| Bridge::new(None, hub, cx));
    let built = Rc::new(Cell::new(0));
    let window = open_probe(cx, "a", &built).await.unwrap();
    assert_eq!(platform_title(window, cx), Some(PROBE_TITLE.to_string()));

    window
        .update(cx, |_, window, cx| retitle(window, "Release notes", cx))
        .unwrap();
    assert_eq!(
        platform_title(window, cx),
        Some("Release notes".to_string())
    );
    let list = bridge.window_list().await.unwrap();
    assert_eq!(list.windows[0].title, "Release notes");
}

fn screen() -> Screen {
    let bounds = Bounds {
        origin: point(px(0.), px(0.)),
        size: size(px(1920.), px(1080.)),
    };
    Screen {
        id: DisplayId::new(1),
        uuid: Some("main".into()),
        bounds,
        visible: bounds,
    }
}

#[test]
fn a_kind_opens_at_its_own_size_and_keeps_its_own_minimum() {
    let main = screen();
    let first = frame::place(
        &PROBE_FRAMING,
        &[],
        std::slice::from_ref(&main),
        Some(&main),
    );
    assert_eq!(first.bounds.size, PROBE_FRAMING.size);
    assert_eq!(first.bounds.center(), main.visible.center());

    // Smaller than the kind allows: its own minimum, below the main window's.
    let tiny = Frame {
        display: Some("main".into()),
        x: 100.,
        y: 100.,
        width: 100.,
        height: 100.,
        maximized: false,
    };
    let placed = frame::place(
        &PROBE_FRAMING,
        &[tiny],
        std::slice::from_ref(&main),
        Some(&main),
    );
    assert_eq!(placed.bounds.size, PROBE_FRAMING.min_size);
    assert!(PROBE_FRAMING.min_size.width < frame::MAIN.min_size.width);
}
