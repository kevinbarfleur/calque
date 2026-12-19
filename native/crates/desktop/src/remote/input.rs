//! Pointer and keyboard input of the control surface, and the frame it aims at.
//!
//! Every event goes through the window's own dispatch, `Window::dispatch_event`
//! for the pointer and the window's keystroke dispatch for keys, so hit
//! testing, hover, focus, bindings and handlers run as for a person's input.
//! A pointer action first moves the pointer to its target, so hover states
//! happen. Nothing here moves the system cursor or touches the keyboard of
//! other applications: the events never leave the window.

use super::windows::{in_window, window_id};
use control::api::{
    ClickParams, DragParams, Dragged, DropParams, DropPhase, FocusParams, HoverParams, KeyParams,
    Modifiers, MouseButton, Pointed, PressParams, ReleaseParams, ScrollParams, ScrollUnit, Target,
    TypeParams, WindowId,
};
use control::wire::{Point as WirePoint, Tree};
use control::{Error, ErrorCode, Outcome};
use gpui_kit::{
    App, ExternalPaths, FileDropEvent, Global, InputEvent as _, KeybindingKeystroke, Keystroke,
    MouseDownEvent, MouseMoveEvent, MouseUpEvent, PlatformInput, PlatformKeyboardMapper, Point,
    ScrollDelta, ScrollEvent, TouchPhase, Window, point, px,
};
use std::collections::HashMap;
use std::path::PathBuf;

/// The window's last painted frame in the wire's shape.
pub fn wire_tree(window: &Window) -> Tree {
    convert(&ui::automation::snapshot(window))
}

/// The `ui` crate's tree as the control protocol carries it. The two share
/// one JSON shape (a test holds them equal), so this cannot fail unless that
/// test fails too; a tree that does not convert is reported as empty.
pub fn convert(tree: &ui::automation::Tree) -> Tree {
    serde_json::to_value(tree)
        .and_then(serde_json::from_value)
        .unwrap_or_else(|error| {
            log::error!("the automation tree does not have the wire's shape: {error}");
            Tree::default()
        })
}

/// `ui.tree` and the queries the server answers: the frame, once one exists.
pub fn snapshot(cx: &mut App, window: Option<WindowId>) -> Outcome<Tree> {
    in_window(cx, window, |window, _| {
        let tree = wire_tree(window);
        if tree.nodes.is_empty() {
            return Err(super::windows::unavailable(
                "the window has painted no frame yet",
            ));
        }
        Ok(tree)
    })
}

/// The button a press holds down in each window, until it is released.
#[derive(Default)]
struct Held(HashMap<u64, gpui_kit::MouseButton>);

impl Global for Held {}

fn held(window: &Window, cx: &mut App) -> Option<gpui_kit::MouseButton> {
    cx.default_global::<Held>()
        .0
        .get(&window_id(window.window_handle()))
        .copied()
}

fn set_held(window: &Window, button: Option<gpui_kit::MouseButton>, cx: &mut App) {
    let id = window_id(window.window_handle());
    let held = &mut cx.default_global::<Held>().0;
    match button {
        Some(button) => held.insert(id, button),
        None => held.remove(&id),
    };
}

fn button(button: MouseButton) -> gpui_kit::MouseButton {
    match button {
        MouseButton::Left => gpui_kit::MouseButton::Left,
        MouseButton::Right => gpui_kit::MouseButton::Right,
        MouseButton::Middle => gpui_kit::MouseButton::Middle,
        MouseButton::Back => gpui_kit::MouseButton::Navigate(gpui_kit::NavigationDirection::Back),
        MouseButton::Forward => {
            gpui_kit::MouseButton::Navigate(gpui_kit::NavigationDirection::Forward)
        }
    }
}

fn modifiers(modifiers: Modifiers) -> gpui_kit::Modifiers {
    gpui_kit::Modifiers {
        control: modifiers.control,
        alt: modifiers.alt,
        shift: modifiers.shift,
        platform: modifiers.platform,
        function: modifiers.function,
    }
}

/// Where a target lands in the window's last frame, and the element there.
/// A point outside the window is refused, as an element out of view is.
fn aim(window: &Window, target: &Target) -> Outcome<(Point<gpui_kit::Pixels>, Pointed)> {
    let tree = wire_tree(window);
    let (at, node) = control::query::locate(&tree, target)?;
    let size = window.viewport_size();
    if at.x < 0. || at.y < 0. || at.x >= size.width.as_f32() || at.y >= size.height.as_f32() {
        return Err(Error::new(
            ErrorCode::NotVisible,
            format!("{at} is outside the window"),
        ));
    }
    let pointed = Pointed {
        x: at.x,
        y: at.y,
        id: node.map(|node| node.id.clone()),
    };
    Ok((point(px(at.x), px(at.y)), pointed))
}

fn dispatch(window: &mut Window, event: PlatformInput, cx: &mut App) {
    window.dispatch_event(event, cx);
}

fn move_to(
    window: &mut Window,
    position: Point<gpui_kit::Pixels>,
    modifiers: gpui_kit::Modifiers,
    cx: &mut App,
) {
    let pressed_button = held(window, cx);
    dispatch(
        window,
        MouseMoveEvent {
            position,
            pressed_button,
            modifiers,
        }
        .to_platform_input(),
        cx,
    );
}

fn press(
    window: &mut Window,
    position: Point<gpui_kit::Pixels>,
    button: gpui_kit::MouseButton,
    modifiers: gpui_kit::Modifiers,
    click_count: usize,
    cx: &mut App,
) {
    set_held(window, Some(button), cx);
    dispatch(
        window,
        MouseDownEvent {
            button,
            position,
            modifiers,
            click_count,
            first_mouse: false,
        }
        .to_platform_input(),
        cx,
    );
}

fn release(
    window: &mut Window,
    position: Point<gpui_kit::Pixels>,
    button: gpui_kit::MouseButton,
    modifiers: gpui_kit::Modifiers,
    click_count: usize,
    cx: &mut App,
) {
    set_held(window, None, cx);
    dispatch(
        window,
        MouseUpEvent {
            button,
            position,
            modifiers,
            click_count,
        }
        .to_platform_input(),
        cx,
    );
}

/// `ui.click`: a move, then `count` presses and releases with rising counts.
pub fn click(cx: &mut App, params: ClickParams) -> Outcome<Pointed> {
    in_window(cx, params.window, |window, cx| {
        let (at, pointed) = aim(window, &params.target)?;
        let (button, modifiers) = (button(params.button), modifiers(params.modifiers));
        move_to(window, at, modifiers, cx);
        for count in 1..=params.count as usize {
            press(window, at, button, modifiers, count, cx);
            release(window, at, button, modifiers, count, cx);
        }
        Ok(pointed)
    })
}

/// `ui.hover`: a move, with any held button still held.
pub fn hover(cx: &mut App, params: HoverParams) -> Outcome<Pointed> {
    in_window(cx, params.window, |window, cx| {
        let (at, pointed) = aim(window, &params.target)?;
        move_to(window, at, modifiers(params.modifiers), cx);
        Ok(pointed)
    })
}

/// `ui.press`: a move and a press, left held for `ui.release`.
pub fn press_button(cx: &mut App, params: PressParams) -> Outcome<Pointed> {
    in_window(cx, params.window, |window, cx| {
        let (at, pointed) = aim(window, &params.target)?;
        let modifiers = modifiers(params.modifiers);
        move_to(window, at, modifiers, cx);
        press(window, at, button(params.button), modifiers, 1, cx);
        Ok(pointed)
    })
}

/// `ui.release`: a release where the pointer is, or after a move to the target.
pub fn release_button(cx: &mut App, params: ReleaseParams) -> Outcome<Pointed> {
    in_window(cx, params.window, |window, cx| {
        let modifiers = modifiers(params.modifiers);
        let (at, pointed) = match &params.target {
            Some(target) => {
                let (at, pointed) = aim(window, target)?;
                move_to(window, at, modifiers, cx);
                (at, pointed)
            }
            None => {
                let at = window.mouse_position();
                let spot = WirePoint::new(at.x.as_f32(), at.y.as_f32());
                let id = wire_tree(window).hit(spot).map(|node| node.id.clone());
                (
                    at,
                    Pointed {
                        x: spot.x,
                        y: spot.y,
                        id,
                    },
                )
            }
        };
        release(window, at, button(params.button), modifiers, 1, cx);
        Ok(pointed)
    })
}

/// `ui.drag`: both ends found in one frame, a press at the first, `steps`
/// moves with the button held, and a release at the second.
pub fn drag(cx: &mut App, params: DragParams) -> Outcome<Dragged> {
    in_window(cx, params.window, |window, cx| {
        let (from, from_pointed) = aim(window, &params.from)?;
        let (to, to_pointed) = aim(window, &params.to)?;
        let (button, modifiers) = (button(params.button), modifiers(params.modifiers));
        move_to(window, from, modifiers, cx);
        press(window, from, button, modifiers, 1, cx);
        let steps = params.steps.max(1);
        for step in 1..=steps {
            let progress = step as f32 / steps as f32;
            let position = point(
                from.x + (to.x - from.x) * progress,
                from.y + (to.y - from.y) * progress,
            );
            move_to(window, position, modifiers, cx);
        }
        release(window, to, button, modifiers, 1, cx);
        Ok(Dragged {
            from: from_pointed,
            to: to_pointed,
        })
    })
}

/// `ui.scroll`: a move and a wheel event. A positive `dy` reveals what is
/// below, as a wheel turned toward the person does; the framework counts
/// that direction as negative.
pub fn scroll(cx: &mut App, params: ScrollParams) -> Outcome<Pointed> {
    in_window(cx, params.window, |window, cx| {
        let (at, pointed) = aim(window, &params.target)?;
        let modifiers = modifiers(params.modifiers);
        move_to(window, at, modifiers, cx);
        let delta = match params.unit {
            ScrollUnit::Pixels => ScrollDelta::Pixels(point(px(-params.dx), px(-params.dy))),
            ScrollUnit::Lines => ScrollDelta::Lines(point(-params.dx, -params.dy)),
        };
        dispatch(
            window,
            ScrollEvent {
                position: at,
                delta,
                modifiers,
                touch_phase: TouchPhase::Moved,
                ..ScrollEvent::default()
            }
            .to_platform_input(),
            cx,
        );
        Ok(pointed)
    })
}

/// `ui.drop`: files dragged from the file manager over the target, as the
/// platform reports a drag that comes from outside the window: they enter
/// there and, unless only hovering, drop (F-081). `leave` takes them out of
/// the window without a drop. No drag starts on the desktop.
pub fn file_drop(cx: &mut App, params: DropParams) -> Outcome<Pointed> {
    in_window(cx, params.window, |window, cx| {
        if params.phase == DropPhase::Leave {
            dispatch(window, FileDropEvent::Exited.to_platform_input(), cx);
            let at = window.mouse_position();
            return Ok(Pointed {
                x: at.x.as_f32(),
                y: at.y.as_f32(),
                id: None,
            });
        }
        let (at, pointed) = aim(window, &params.target)?;
        let paths: Vec<PathBuf> = params.paths.iter().map(PathBuf::from).collect();
        let entered = FileDropEvent::Entered {
            position: at,
            paths: ExternalPaths(paths.into()),
        };
        dispatch(window, entered.to_platform_input(), cx);
        let over = FileDropEvent::Pending { position: at };
        dispatch(window, over.to_platform_input(), cx);
        if params.phase == DropPhase::Drop {
            let dropped = FileDropEvent::Submit { position: at };
            dispatch(window, dropped.to_platform_input(), cx);
        }
        Ok(pointed)
    })
}

/// Gives the keyboard to the element with this id, inside the application.
fn focus_element(window: &mut Window, id: &str, cx: &mut App) -> Outcome<()> {
    match ui::automation::focus_handle(window, id) {
        Some(handle) => {
            window.focus(&handle, cx);
            Ok(())
        }
        None if wire_tree(window).get(id).is_some() => Err(Error::new(
            ErrorCode::Disabled,
            format!("element `{id}` does not take the keyboard"),
        )),
        None => Err(Error::not_found(format!("no element `{id}` in the frame"))),
    }
}

/// `ui.focus`.
pub fn focus(cx: &mut App, params: FocusParams) -> Outcome<()> {
    in_window(cx, params.window, |window, cx| {
        focus_element(window, &params.id, cx)
    })
}

/// The keystrokes of a `ui.key`, every one checked before any is pressed,
/// each as a person's key press delivers it (see [`as_pressed`]). An
/// isolated instance refuses the whole call when one of them is a clipboard
/// chord ([`is_clipboard_chord`]).
pub fn keystrokes(cx: &App, params: &KeyParams) -> Outcome<Vec<Keystroke>> {
    let os = cx.platform_info().os;
    let mapper = cx.keyboard_mapper().clone();
    let isolated = crate::platform::isolated(cx);
    params
        .keys
        .iter()
        .map(|key| {
            control::keys::validate(key).map_err(Error::invalid_params)?;
            let keystroke = Keystroke::parse_with_os(key, os)
                .map_err(|error| Error::invalid_params(format!("`{key}`: {error}")))?;
            if isolated && is_clipboard_chord(&keystroke) {
                return Err(clipboard_refusal(key));
            }
            Ok(as_pressed(keystroke, mapper.as_ref()))
        })
        .collect()
}

/// Whether a keystroke copies, cuts or pastes in the toolkit's text fields,
/// its selectable text or the terminal: C, X or V with Ctrl or the platform
/// key (Cmd on macOS), whatever else is held, or Insert with Ctrl or Shift.
/// Those go through the system clipboard, which the toolkit offers no way to
/// replace (task-305). Hideout's end-to-end runner refuses the same
/// keystrokes when it reads a scenario; this product has no runner yet.
pub fn is_clipboard_chord(keystroke: &Keystroke) -> bool {
    let modifiers = keystroke.modifiers;
    match keystroke.key.to_ascii_lowercase().as_str() {
        "c" | "x" | "v" => modifiers.control || modifiers.platform,
        "insert" => modifiers.control || modifiers.shift,
        _ => false,
    }
}

/// Why an isolated instance does not press `key`, and what to do instead.
fn clipboard_refusal(key: &str) -> Error {
    Error::new(
        ErrorCode::Unsupported,
        format!(
            "`{key}` is a clipboard chord, refused in an isolated instance: the toolkit's text \
             fields, selectable text and terminal copy and paste through the system clipboard, \
             which belongs to the person at the computer. Enter text with `ui.type`."
        ),
    )
}

/// The keystroke a person's press of the keys `keystroke` names delivers to
/// the window, on the keyboard layout in use.
///
/// The toolkit writes every key binding through the platform's keyboard
/// mapper, and a key press arrives in the same form, so the two compare
/// equal. On Windows a shifted punctuation or digit key arrives as the
/// character it types, without Shift: Ctrl+Shift+\ is Ctrl and `|` on a US
/// layout (`gpui-pre-windows`, `keyboard.rs`), and the binding `ctrl-shift-\`
/// is written the same way. The keys as `ui.key` reads them, Ctrl, Shift and
/// `\`, match no binding: the same mapper turns them into the press.
pub fn as_pressed(keystroke: Keystroke, mapper: &dyn PlatformKeyboardMapper) -> Keystroke {
    KeybindingKeystroke::new_with_mapper(keystroke, false, mapper)
        .inner()
        .clone()
}

/// One keystroke of `ui.key`, pressed and released as the platform delivers
/// it. The caller presses each in its own turn of the application, as the
/// platform does, so what one key starts is handled before the next.
pub fn key(cx: &mut App, window: Option<WindowId>, keystroke: Keystroke) -> Outcome<()> {
    in_window(cx, window, |window, cx| {
        ui::keyboard::press(window, keystroke, cx);
        Ok(())
    })
}

/// `ui.type`: the text in one piece through the focused element's input
/// handler, after focusing the element `id` names. Line breaks are text,
/// not Enter presses: `ui.key enter` submits.
pub fn type_text(cx: &mut App, params: TypeParams) -> Outcome<()> {
    in_window(cx, params.window, |window, cx| {
        if let Some(id) = &params.id {
            focus_element(window, id, cx)?;
        }
        if ui::keyboard::insert_text(window, &params.text, cx) {
            Ok(())
        } else {
            Err(Error::new(
                ErrorCode::Disabled,
                "nothing focused takes text: focus a text field first (`ui.focus`, or `id`)",
            ))
        }
    })
}

#[cfg(test)]
mod tests {
    use super::{as_pressed, is_clipboard_chord, keystrokes};
    use crate::commands::{Chord, Command, Platform, RunCommand};
    use control::ErrorCode;
    use control::api::KeyParams;
    use gpui_kit::{DummyKeyboardMapper, Keystroke, TestAppContext};

    /// What `ui.key` delivers for each chord of the command table matches
    /// the binding the window registered for that chord's command, because
    /// both go through the platform's keyboard mapper. The headless platform
    /// maps nothing; Hideout checks the Windows mapping, where Ctrl+Shift+\
    /// is Ctrl and `|`, on its release build with an end-to-end scenario.
    #[gpui_kit::test]
    fn every_chord_of_the_table_reaches_its_binding(cx: &mut TestAppContext) {
        cx.update(|cx| {
            crate::shell::bind_keys(cx);
            let platform = Platform::current(cx);
            let keymap = cx.key_bindings();
            let keymap = keymap.borrow();
            let mut chords = 0;
            for &command in Command::ALL {
                for chord in command.spec().keys.on(platform) {
                    let source = Chord::parse(chord).unwrap().binding(platform);
                    let params = KeyParams {
                        window: None,
                        keys: vec![source.clone()],
                    };
                    let typed = keystrokes(cx, &params).unwrap().remove(0);
                    let reached = keymap
                        .all_bindings_for_input(&[typed])
                        .iter()
                        .any(|binding| binding.action().partial_eq(&RunCommand(command)));
                    assert!(
                        reached,
                        "`ui.key {source}` reaches no binding of `{}`",
                        command.id()
                    );
                    chords += 1;
                }
            }
            // Ctrl+B, Escape, Ctrl+1 to Ctrl+4 and Ctrl+, (Hideout's binds more).
            assert!(chords >= 7, "the table binds {chords} chords");
        });
    }

    fn keys(keys: &[&str]) -> KeyParams {
        KeyParams {
            window: None,
            keys: keys.iter().map(|key| key.to_string()).collect(),
        }
    }

    /// Clipboard chords, as scripts write them on any platform.
    const CLIPBOARD: &[&str] = &[
        "ctrl-c",
        "ctrl-x",
        "ctrl-v",
        "CTRL-V",
        "ctrl-shift-c",
        "ctrl-shift-v",
        "ctrl-alt-v",
        "ctrl-insert",
        "shift-insert",
        "cmd-c",
        "cmd-x",
        "cmd-v",
        "super-v",
        "win-c",
        "secondary-c",
        "secondary-v",
    ];
    /// Keys that never reach the clipboard, some close to a chord.
    const OTHER: &[&str] = &[
        "c",
        "v",
        "shift-v",
        "alt-v",
        "ctrl-k",
        "ctrl-a",
        "ctrl-z",
        "insert",
        "delete",
        "shift-delete",
        "ctrl-shift-\\",
        "escape",
        "enter",
    ];

    /// task-305: the toolkit copies and pastes through the system clipboard,
    /// so an isolated instance (every test's, by default) refuses those keys,
    /// the whole call before any key is pressed, and says what to use.
    #[gpui_kit::test]
    fn isolated_instances_refuse_clipboard_chords(cx: &mut TestAppContext) {
        cx.update(|cx| {
            assert!(crate::platform::isolated(cx));
            for chord in CLIPBOARD {
                let error = keystrokes(cx, &keys(&["escape", chord])).unwrap_err();
                assert_eq!(error.code, ErrorCode::Unsupported, "{chord}");
                assert!(
                    error
                        .message
                        .contains(&format!("`{chord}` is a clipboard chord"))
                        && error.message.contains("ui.type"),
                    "{chord}: {}",
                    error.message
                );
            }
            for key in OTHER {
                assert!(keystrokes(cx, &keys(&[key])).is_ok(), "{key}");
            }
        });
    }

    #[gpui_kit::test]
    fn a_normal_launch_presses_clipboard_chords(cx: &mut TestAppContext) {
        cx.update(|cx| {
            crate::platform::install(crate::platform::Platform::system(), cx);
            assert!(!crate::platform::isolated(cx));
            for key in CLIPBOARD.iter().chain(OTHER) {
                assert!(keystrokes(cx, &keys(&[key])).is_ok(), "{key}");
            }
        });
    }

    /// The rule names exactly the clipboard chords. Hideout also holds it
    /// equal to its end-to-end runner's, which this product does not have.
    #[gpui_kit::test]
    fn the_rule_names_exactly_the_clipboard_chords(cx: &mut TestAppContext) {
        let os = cx.update(|cx| cx.platform_info().os);
        for key in CLIPBOARD.iter().chain(OTHER) {
            let keystroke = Keystroke::parse_with_os(key, os).unwrap();
            assert_eq!(
                is_clipboard_chord(&keystroke),
                CLIPBOARD.contains(key),
                "{key}"
            );
        }
    }

    /// Through the control handler, as `appctl key` reaches it: refused, and
    /// the chord before the clipboard one, which shows the Map (Hideout's
    /// opens the palette), was not pressed either.
    #[gpui_kit::test]
    async fn ui_key_refuses_a_clipboard_chord_and_presses_nothing(cx: &mut TestAppContext) {
        use crate::remote::{Bridge, install_events};
        use crate::testing::mount_shell;
        use control::Handler as _;

        let hub = cx.update(install_events);
        let mut ui = mount_shell(cx);
        let bridge = cx.update(|cx| Bridge::new(None, hub, cx));
        let study = serde_json::json!({ "item": "study:v06_moulin_pastorale" });
        let study = study.as_object().unwrap().clone();
        ui.update(|shell, window, cx| shell.run_by_id("tree.open", &study, window, cx))
            .unwrap();
        ui.frame();
        let section = |ui: &mut ui::testkit::Harness<crate::shell::Shell>| {
            ui.read(|shell, cx| shell.control_state(cx))["navigation"]["mode"].clone()
        };
        let error = bridge
            .ui_key(keys(&["ctrl-3", "ctrl-v"]))
            .await
            .unwrap_err();
        assert_eq!(error.code, ErrorCode::Unsupported);
        ui.settle();
        assert_eq!(section(&mut ui), "board", "ctrl-3 was pressed");
        // The same call without the clipboard chord goes through.
        bridge.ui_key(keys(&["ctrl-3"])).await.unwrap();
        ui.settle();
        assert_eq!(section(&mut ui), "map");
    }

    #[test]
    fn without_a_layout_mapping_the_keys_are_pressed_as_written() {
        for source in ["ctrl-shift-\\", "ctrl-k", "shift-tab", "escape", "ctrl-|"] {
            let keystroke = Keystroke::parse(source).unwrap();
            assert_eq!(
                as_pressed(keystroke.clone(), &DummyKeyboardMapper),
                keystroke
            );
        }
    }
}
