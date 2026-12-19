//! Where a dialog's parts go and how they look, as plain functions of the
//! window and of what the dialog shows.

use crate::button::ButtonVariant;
use crate::overlay::stage::Change;
use crate::tokens::dialog as measure;
use crate::tokens::space;
use gpui_kit::{Pixels, Point, Size, point, px};

/// A place in the footer, in the order the footer draws them: the leading
/// edge, then a flexible gap, then the secondary and the primary action on
/// the trailing edge (PRM-35).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Place {
    Leading,
    Secondary,
    Primary,
}

impl Place {
    /// The footer's order, which is also the keyboard's.
    pub const ORDER: [Self; 3] = [Self::Leading, Self::Secondary, Self::Primary];

    /// The part of an action's automation id that names its place.
    pub fn key(self) -> &'static str {
        match self {
            Self::Leading => "leading",
            Self::Secondary => "secondary",
            Self::Primary => "primary",
        }
    }
}

/// The look of an action: a destructive action takes the destructive look
/// wherever it sits, and a destructive primary drops the primary look
/// (PRM-35); otherwise the primary is the primary button and the others are
/// plain.
pub fn variant(place: Place, destructive: bool) -> ButtonVariant {
    match (place, destructive) {
        (_, true) => ButtonVariant::Destructive,
        (Place::Primary, false) => ButtonVariant::Primary,
        (Place::Leading | Place::Secondary, false) => ButtonVariant::Secondary,
    }
}

/// The card's width in a window of `viewport`: the width asked for, less
/// what the window cannot hold with its side insets (PRM-33).
pub fn card_width(wanted: Pixels, viewport: Size<Pixels>) -> Pixels {
    wanted.min(viewport.width - space::XL * 2.).max(px(0.))
}

/// The tallest the card grows before its body scrolls (PRM-33).
pub fn card_max_height(viewport: Size<Pixels>) -> Pixels {
    (viewport.height - space::XXL * 2.).max(px(0.))
}

/// The point the card hangs from: the middle of its leading edge, which is
/// the window's centre line moved by half the card's width. `shake` moves it
/// sideways for a refusal and `rise` down while it arrives or leaves.
pub fn card_anchor(
    width: Pixels,
    viewport: Size<Pixels>,
    shake: Pixels,
    rise: Pixels,
) -> Point<Pixels> {
    point(
        (viewport.width - width) / 2. + shake,
        viewport.height / 2. + rise,
    )
}

/// The header's trailing padding: clear of the close button while it shows.
pub fn header_trailing(close_button: bool) -> Pixels {
    if close_button {
        measure::HEADER_CLEAR
    } else {
        measure::INSET
    }
}

/// The footer's top padding: more, over a hairline, when a body comes first
/// (PRM-35).
pub fn footer_top(after_body: bool) -> Pixels {
    if after_body { space::LG } else { space::XS }
}

/// How far each edge of a scrolling body fades, from its scroll offset (zero
/// or negative, as the toolkit keeps it) and the furthest it can scroll: as
/// far as it has more to show, up to [`measure::FADE`]. The reference
/// switches a 20 px fade on past 1 px; ours grows with the first pixels, as
/// the menu's does, so it never pops in.
pub fn fades(offset: Pixels, max_offset: Pixels) -> (Pixels, Pixels) {
    let above = (-offset).max(px(0.)).min(measure::FADE);
    let below = (max_offset + offset).max(px(0.)).min(measure::FADE);
    (above, below)
}

/// What changed for a dialog since its last frame: `key` names what it
/// shows, so a dialog that stays open on another content (the next alert of
/// a queue) switches.
pub fn change(was_open: bool, shown: Option<&str>, wanted: Option<&str>) -> Change {
    match (was_open, wanted) {
        (false, Some(_)) => Change::Opened,
        (true, None) => Change::Closed,
        (true, Some(key)) if shown != Some(key) => Change::Switched,
        _ => Change::Same,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use gpui_kit::size;

    fn window(width: f32, height: f32) -> Size<Pixels> {
        size(px(width), px(height))
    }

    #[test]
    fn the_reference_measures_are_kept() {
        assert_eq!((measure::WIDTH, measure::ALERT_WIDTH), (px(440.), px(400.)));
        assert_eq!(
            (measure::HEADER_TOP, measure::HEADER_BOTTOM, measure::INSET),
            (px(18.), px(14.), px(20.))
        );
        assert_eq!(
            (measure::HEADER_CLEAR, measure::TITLE_GAP),
            (px(56.), px(10.))
        );
        assert_eq!((measure::BODY_GAP, measure::FADE), (px(14.), px(20.)));
        assert_eq!(
            (measure::BUTTON_MIN_WIDTH, measure::LIST_GAP),
            (px(80.), px(7.))
        );
        // The close button keeps the reference's centre: 14 + 30 / 2.
        let side = crate::tokens::ControlSize::Medium.height();
        assert_eq!(measure::CLOSE_INSET + side / 2., px(14. + 15.));
        // The footer, header and body steps taken from the scale.
        assert_eq!((footer_top(false), footer_top(true)), (px(4.), px(12.)));
        assert_eq!(
            (space::MD, space::XL, space::HAIR),
            (px(8.), px(16.), px(2.))
        );
    }

    #[test]
    fn the_footer_reads_leading_then_secondary_then_primary() {
        let keys: Vec<_> = Place::ORDER.iter().map(|place| place.key()).collect();
        assert_eq!(keys, ["leading", "secondary", "primary"]);
    }

    #[test]
    fn a_destructive_action_looks_destructive_wherever_it_sits() {
        assert_eq!(variant(Place::Primary, false), ButtonVariant::Primary);
        assert_eq!(variant(Place::Secondary, false), ButtonVariant::Secondary);
        assert_eq!(variant(Place::Leading, false), ButtonVariant::Secondary);
        for place in Place::ORDER {
            assert_eq!(
                variant(place, true),
                ButtonVariant::Destructive,
                "{place:?}"
            );
        }
    }

    #[test]
    fn the_card_keeps_its_width_until_the_window_is_too_narrow() {
        assert_eq!(card_width(measure::WIDTH, window(1280., 800.)), px(440.));
        assert_eq!(
            card_width(measure::ALERT_WIDTH, window(1280., 800.)),
            px(400.)
        );
        // 16 px kept on each side.
        assert_eq!(card_width(measure::WIDTH, window(400., 800.)), px(368.));
        assert_eq!(card_width(measure::WIDTH, window(20., 800.)), px(0.));
        assert_eq!(card_max_height(window(1280., 800.)), px(752.));
        assert_eq!(card_max_height(window(1280., 30.)), px(0.));
    }

    #[test]
    fn the_card_hangs_from_the_window_centre_line() {
        let viewport = window(1280., 800.);
        let anchor = card_anchor(px(440.), viewport, px(0.), px(0.));
        assert_eq!(anchor, point(px(420.), px(400.)));
        // A shake moves it sideways, an arrival lowers it.
        let moved = card_anchor(px(440.), viewport, px(-6.), px(6.));
        assert_eq!(moved, point(px(414.), px(406.)));
    }

    #[test]
    fn the_header_clears_the_close_button_only_while_it_shows() {
        assert_eq!(header_trailing(true), px(56.));
        assert_eq!(header_trailing(false), px(20.));
    }

    #[test]
    fn a_body_edge_fades_as_far_as_it_has_more_to_show() {
        // At the top of a long body: only the bottom fades.
        assert_eq!(fades(px(0.), px(300.)), (px(0.), px(20.)));
        // A few pixels down: the top fades as far as it scrolled.
        assert_eq!(fades(px(-6.), px(300.)), (px(6.), px(20.)));
        // In the middle: both, at full height.
        assert_eq!(fades(px(-150.), px(300.)), (px(20.), px(20.)));
        // At the end: only the top.
        assert_eq!(fades(px(-300.), px(300.)), (px(20.), px(0.)));
        // A body that does not scroll: none.
        assert_eq!(fades(px(0.), px(0.)), (px(0.), px(0.)));
    }

    #[test]
    fn a_dialog_opens_switches_and_closes() {
        assert_eq!(change(false, None, None), Change::Same);
        assert_eq!(change(false, None, Some("a")), Change::Opened);
        // Reopened on the content it is still leaving with: a fresh opening.
        assert_eq!(change(false, Some("a"), Some("a")), Change::Opened);
        assert_eq!(change(true, Some("a"), Some("a")), Change::Same);
        assert_eq!(change(true, Some("a"), Some("b")), Change::Switched);
        assert_eq!(change(true, Some("a"), None), Change::Closed);
    }
}
