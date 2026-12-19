//! The bundled typefaces, so text is identical on every platform.

use gpui_kit::{App, FontFeatures};
use std::borrow::Cow;
use std::sync::Arc;

pub const SANS: &str = "Geist";
pub const MONO: &str = "Geist Mono";

/// The features that show code as written. Left alone, the mono face draws
/// `!=`, `---` and ` --` as ligatures or contextual alternates, so a command
/// to copy would not read as the characters it holds (`serve --port` lost
/// its space).
pub fn as_written() -> FontFeatures {
    FontFeatures(Arc::new(
        ["calt", "liga", "clig", "dlig"]
            .map(|feature| (feature.to_string(), 0))
            .to_vec(),
    ))
}

pub fn load(cx: &mut App) {
    let fonts: Vec<Cow<'static, [u8]>> = vec![
        Cow::Borrowed(include_bytes!("../assets/fonts/Geist-Regular.ttf")),
        Cow::Borrowed(include_bytes!("../assets/fonts/Geist-Medium.ttf")),
        Cow::Borrowed(include_bytes!("../assets/fonts/Geist-SemiBold.ttf")),
        Cow::Borrowed(include_bytes!("../assets/fonts/GeistMono-Regular.ttf")),
        Cow::Borrowed(include_bytes!("../assets/fonts/GeistMono-Medium.ttf")),
    ];
    cx.text_system()
        .add_fonts(fonts)
        .expect("the bundled fonts are valid");
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn code_turns_every_kind_of_ligature_off() {
        let features = as_written();
        let mut off: Vec<&str> = features
            .0
            .iter()
            .filter(|(_, value)| *value == 0)
            .map(|(name, _)| name.as_str())
            .collect();
        off.sort_unstable();
        assert_eq!(off, ["calt", "clig", "dlig", "liga"]);
    }
}
