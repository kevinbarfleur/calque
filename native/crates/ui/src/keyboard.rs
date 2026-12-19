//! Keys and text delivered to a window the way the platform delivers them,
//! for the control surface and the test harness.
//!
//! Both go through the window's own dispatch, so bindings, key handlers and
//! the focused element's input handler see what a person's keyboard produces.

use gpui_kit::{App, InputEvent as _, KeyDownEvent, KeyUpEvent, Keystroke, Modifiers, Window};

/// Presses and releases one key.
///
/// A key that types a character goes through [`Window::dispatch_keystroke`]:
/// bindings first, then the character when nothing handled the key. A key
/// whose character is a control code (Enter, Tab, Escape, Backspace) only
/// reaches the bindings and the key handlers. The platform never types a
/// control code (on Windows, `WM_CHAR` drops them), whereas the framework's
/// simulated input method would insert a line break for an Enter nobody
/// handled.
pub fn press(window: &mut Window, keystroke: Keystroke, cx: &mut App) {
    if types_text(&keystroke) {
        window.dispatch_keystroke(keystroke.clone(), cx);
    } else {
        window.dispatch_event(
            KeyDownEvent {
                keystroke: keystroke.clone(),
                is_held: false,
                prefer_character_input: false,
            }
            .to_platform_input(),
            cx,
        );
    }
    // Buttons answer the release, so every press completes its pair.
    window.dispatch_event(KeyUpEvent { keystroke }.to_platform_input(), cx);
}

/// Whether pressing the key would type a character.
pub fn types_text(keystroke: &Keystroke) -> bool {
    keystroke
        .clone()
        .with_simulated_ime()
        .key_char
        .is_some_and(|text| !text.chars().any(char::is_control))
}

/// Inserts `text` into the focused element's input handler in one piece, as
/// an input method commits a composition or a paste arrives: accents, emoji
/// and line breaks become text, and no key is pressed. Windows line endings
/// are inserted as plain line breaks.
///
/// The text travels as a keystroke that names no key, so no binding can
/// match it; the window then hands its character to the input handler.
/// Returns false when nothing in the window takes text.
pub fn insert_text(window: &mut Window, text: &str, cx: &mut App) -> bool {
    let text = text.replace("\r\n", "\n");
    window.dispatch_keystroke(
        Keystroke {
            modifiers: Modifiers::default(),
            key: String::new(),
            key_char: Some(text),
        },
        cx,
    )
}
