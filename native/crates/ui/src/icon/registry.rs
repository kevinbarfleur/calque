//! What a glyph means, so a meaning keeps one drawing everywhere.
//!
//! The shell names its glyphs by meaning (Search, Stop, a plan step), as the
//! reference's semantic registry does (ICO-10), so changing the drawing of a
//! meaning is one edit here. Meanings that belong to one surface's domain,
//! such as the kind of a tool call, stay with that surface.

use gpui_kit::assets::IconName;

/// What an icon button or a glyph slot shows.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Face {
    /// A glyph of the bundled set, stroked at its use's line.
    Icon(IconName),
    /// The stop square: a solid fill, so it can never read as an empty box,
    /// and a quad, so its edges land on whole device pixels.
    Stop,
}

impl From<IconName> for Face {
    fn from(name: IconName) -> Self {
        Self::Icon(name)
    }
}

/// The meanings the shell draws.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Symbol {
    /// The pane tabs.
    Chat,
    Terminal,
    Changes,
    /// Header actions.
    Search,
    NewChat,
    Split,
    Close,
    /// The composer and the transcript.
    Send,
    Stop,
    JumpToLatest,
    /// The marks of an agent's plan steps.
    StepDone,
    StepActive,
    StepPending,
}

impl Symbol {
    pub const ALL: [Symbol; 13] = [
        Symbol::Chat,
        Symbol::Terminal,
        Symbol::Changes,
        Symbol::Search,
        Symbol::NewChat,
        Symbol::Split,
        Symbol::Close,
        Symbol::Send,
        Symbol::Stop,
        Symbol::JumpToLatest,
        Symbol::StepDone,
        Symbol::StepActive,
        Symbol::StepPending,
    ];

    pub const fn face(self) -> Face {
        match self.icon() {
            Some(name) => Face::Icon(name),
            None => Face::Stop,
        }
    }

    /// The bundled glyph that draws this meaning; `None` for a mark of our
    /// own, which only [`Self::face`] names.
    pub const fn icon(self) -> Option<IconName> {
        Some(match self {
            // Drawn from our own file (see `super::redrawn`), whose tail
            // still reads at the 13 px of a pane tab.
            Self::Chat => IconName::MessageSquare,
            Self::Terminal => IconName::Terminal,
            // The reference's diff mode, our Changes tab.
            Self::Changes => IconName::FileDiff,
            Self::Search => IconName::Search,
            Self::NewChat => IconName::SquarePen,
            Self::Split => IconName::Columns2,
            Self::Close => IconName::X,
            Self::Send => IconName::ArrowUp,
            // The reference uses a chevron; an arrow says "to the end" better
            // in a lone floating button.
            Self::JumpToLatest => IconName::ArrowDown,
            Self::StepDone => IconName::CircleCheck,
            Self::StepActive => IconName::CircleDot,
            Self::StepPending => IconName::Circle,
            Self::Stop => return None,
        })
    }

    /// The name a person hears or reads for a control showing only this
    /// glyph, when the surface has no more specific one.
    pub const fn label(self) -> &'static str {
        match self {
            Self::Chat => "Chat",
            Self::Terminal => "Terminal",
            Self::Changes => "Changes",
            Self::Search => "Search",
            Self::NewChat => "New chat",
            Self::Split => "Split view",
            Self::Close => "Close",
            Self::Send => "Send",
            Self::Stop => "Stop",
            Self::JumpToLatest => "Jump to latest",
            Self::StepDone => "Done",
            Self::StepActive => "In progress",
            Self::StepPending => "Not started",
        }
    }
}

impl From<Symbol> for Face {
    fn from(symbol: Symbol) -> Self {
        symbol.face()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashSet;

    #[test]
    fn every_meaning_has_its_own_face_and_label() {
        let faces: HashSet<Face> = Symbol::ALL.iter().map(|symbol| symbol.face()).collect();
        assert_eq!(faces.len(), Symbol::ALL.len());
        let labels: HashSet<&str> = Symbol::ALL.iter().map(|symbol| symbol.label()).collect();
        assert_eq!(labels.len(), Symbol::ALL.len());
        assert!(labels.iter().all(|label| !label.trim().is_empty()));
    }

    #[test]
    fn stop_is_our_filled_mark_and_the_steps_are_rings() {
        assert_eq!(Symbol::Stop.face(), Face::Stop);
        assert_eq!(Symbol::Stop.icon(), None);
        assert_eq!(Face::from(Symbol::Search), Face::Icon(IconName::Search));
        assert_eq!(Symbol::StepDone.icon(), Some(IconName::CircleCheck));
        assert_eq!(Symbol::StepActive.icon(), Some(IconName::CircleDot));
        assert_eq!(Symbol::StepPending.icon(), Some(IconName::Circle));
    }
}
