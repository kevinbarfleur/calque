//! A status dot (ICO-25): a plain round fill in a status hue, no border, no
//! shadow, no motion of its own.
//!
//! Sizes come from [`tokens::dot`](crate::tokens::dot): small on a row's
//! status line, medium beside a word or in a header, large for an unread
//! mark at the end of a row.

use crate::theme::{ActiveTheme as _, Colors, Status};
use crate::tokens::{dot, radius};
use gpui_kit::{App, Hsla, IntoElement, Pixels, RenderOnce, Styled as _, Window, div};

/// What a dot says.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum DotKind {
    /// The agent is working.
    Working,
    /// The agent waits for the person: an answer or an approval.
    Waiting,
    /// Something new the person has not seen.
    Unread,
    /// Something failed or the connection is lost.
    Error,
}

impl DotKind {
    pub const ALL: [DotKind; 4] = [
        DotKind::Working,
        DotKind::Waiting,
        DotKind::Unread,
        DotKind::Error,
    ];

    /// The status hue the dot is painted in.
    pub const fn status(self) -> Status {
        match self {
            Self::Working => Status::Success,
            Self::Waiting => Status::Waiting,
            Self::Unread => Status::Progress,
            Self::Error => Status::Danger,
        }
    }

    pub fn color(self, colors: &Colors) -> Hsla {
        colors.hue(self.status()).solid
    }

    /// The words for the dot, for the element that carries it: a dot is
    /// never the only way a state is told.
    pub const fn label(self) -> &'static str {
        match self {
            Self::Working => "Working",
            Self::Waiting => "Waiting for you",
            Self::Unread => "Unread",
            Self::Error => "Error",
        }
    }
}

#[derive(IntoElement)]
pub struct Dot {
    kind: DotKind,
    size: Pixels,
}

impl Dot {
    /// A medium dot; [`Self::size`] takes another step of the dot scale.
    pub fn new(kind: DotKind) -> Self {
        Self {
            kind,
            size: dot::MEDIUM,
        }
    }

    pub fn size(mut self, size: Pixels) -> Self {
        self.size = size;
        self
    }
}

impl RenderOnce for Dot {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        div()
            .size(self.size)
            .flex_none()
            .rounded(radius::PILL)
            .bg(self.kind.color(&cx.theme().colors))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashSet;

    #[test]
    fn every_kind_has_its_own_hue_in_both_schemes() {
        for colors in [Colors::dark(), Colors::light()] {
            let hues: HashSet<String> = DotKind::ALL
                .iter()
                .map(|kind| format!("{:?}", kind.color(&colors)))
                .collect();
            assert_eq!(hues.len(), DotKind::ALL.len());
        }
        assert_eq!(
            DotKind::Working.color(&Colors::dark()),
            Colors::dark().success
        );
        assert_eq!(
            DotKind::Error.color(&Colors::light()),
            Colors::light().danger
        );
    }
}
