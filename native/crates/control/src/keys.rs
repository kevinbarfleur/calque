//! Keystroke strings in GPUI's syntax, checked before they reach the app.
//!
//! The app parses them with `Keystroke::parse_with_os`
//! (`gpui-pre/src/platform/keystroke.rs`); this check follows the same
//! grammar so the command line reports a typo as a usage error:
//! `[ctrl-][alt-][shift-][cmd-|super-|win-][fn-][secondary-]key[->char]`,
//! where the key may itself be `-` (`ctrl--`).

/// Modifier names GPUI reads, compared without case.
const MODIFIERS: [&str; 8] = [
    "ctrl",
    "alt",
    "shift",
    "fn",
    "secondary",
    "cmd",
    "super",
    "win",
];

/// Checks one keystroke, such as `ctrl-k`, `escape`, `shift-tab` or `ctrl--`.
pub fn validate(keystroke: &str) -> Result<(), String> {
    let invalid = |why: &str| Err(format!("`{keystroke}` is not a keystroke: {why}"));
    if keystroke.is_empty() || keystroke.trim() != keystroke {
        return invalid("it is empty or has spaces around it");
    }
    if keystroke.contains(' ') {
        return invalid("write one keystroke per argument, without spaces");
    }
    // `key->char` gives the character a key produces.
    let body = match keystroke.split_once("->") {
        Some((body, character)) if !character.is_empty() && !body.is_empty() => body,
        Some(_) => return invalid("`->` needs a key before it and a character after it"),
        None => keystroke,
    };
    let (modifiers, key) = match body.strip_suffix("--") {
        Some(rest) => (rest, "-"),
        None if body == "-" => ("", "-"),
        None => match body.rsplit_once('-') {
            Some((modifiers, key)) => (modifiers, key),
            None => ("", body),
        },
    };
    if key.is_empty() {
        return invalid("it has no key after its modifiers");
    }
    for modifier in modifiers.split('-').filter(|part| !part.is_empty()) {
        if !MODIFIERS
            .iter()
            .any(|known| known.eq_ignore_ascii_case(modifier))
        {
            return invalid(&format!(
                "`{modifier}` is not a modifier ({})",
                MODIFIERS.join(", ")
            ));
        }
    }
    if modifiers.contains("--") || modifiers.starts_with('-') {
        return invalid("it has an empty modifier");
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::validate;

    #[test]
    fn accepts_gpui_keystrokes() {
        for keystroke in [
            "a",
            "A",
            "escape",
            "enter",
            "ctrl-k",
            "shift-tab",
            "ctrl-shift-\\",
            "cmd-alt-up",
            "secondary-enter",
            "ctrl--",
            "-",
            "f12",
            "alt-e->é",
            "CTRL-K",
            "shift",
        ] {
            assert_eq!(validate(keystroke), Ok(()), "{keystroke}");
        }
    }

    #[test]
    fn refuses_what_gpui_would_refuse() {
        for keystroke in [
            "",
            " ctrl-k",
            "ctrl k",
            "hyper-k",
            "ctrl-",
            "ctrl--k-x",
            "e->",
            "->e",
            "ctrl---k",
        ] {
            assert!(validate(keystroke).is_err(), "{keystroke}");
        }
    }
}
