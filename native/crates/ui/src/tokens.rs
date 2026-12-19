//! Sizes, and shares of an ink, that do not depend on the colour scheme.
//!
//! Scales first (spacing, radius, type, strokes, glyphs), then the small
//! geometry of particular parts (dots, marks, placeholders, the meta
//! separator, the tooltip, the switch, pills, the action bar, toasts, the
//! connection notice, the first-run column and the undo pill, shadow offsets),
//! then the shares of an ink that every scheme keeps
//! ([`strength`]). Layout measurements of whole surfaces, such as the reading
//! column, live in [`crate::metrics`].

use gpui_kit::{Pixels, px};

/// Spacing follows a 4 point grid, with 2 and 6 for optical adjustments.
pub mod space {
    use super::*;

    /// Between the rows of a list, so two neighbouring fills never merge.
    pub const ROW_GAP: Pixels = px(1.);
    pub const HAIR: Pixels = px(2.);
    pub const XS: Pixels = px(4.);
    pub const SM: Pixels = px(6.);
    pub const MD: Pixels = px(8.);
    pub const LG: Pixels = px(12.);
    pub const XL: Pixels = px(16.);
    pub const XXL: Pixels = px(24.);
    /// Between the groups of a dialog, or a floating card and the window edge.
    pub const XXXL: Pixels = px(32.);
}

pub mod radius {
    use super::*;

    pub const CONTROL: Pixels = px(6.);
    pub const TRACK: Pixels = px(8.);
    /// Cards and menus.
    pub const CARD: Pixels = px(10.);
    /// Popovers, toasts and the panels of the chat.
    pub const OVERLAY: Pixels = px(12.);
    /// Dialogs and the command palette.
    pub const DIALOG: Pixels = px(14.);
    pub const PILL: Pixels = px(999.);
}

/// Type sizes, each with the line height it is designed for.
///
/// Chrome reads at [`BODY`]; long text, the transcript's replies, at
/// [`READING`], because answers are read more than scanned (owner default 51).
pub mod text {
    use super::*;

    pub const MICRO: (Pixels, Pixels) = (px(11.), px(14.));
    pub const SMALL: (Pixels, Pixels) = (px(12.), px(16.));
    /// The label above a text field (10-gaps 13: 12/18, weight 600).
    pub const LABEL: (Pixels, Pixels) = (px(12.), px(18.));
    pub const BODY: (Pixels, Pixels) = (px(13.), px(18.));
    /// A row that leads a list, such as a palette entry's title.
    pub const LEAD: (Pixels, Pixels) = (px(14.), px(21.));
    pub const TITLE: (Pixels, Pixels) = (px(15.), px(20.));
    /// The body of a reply in the transcript.
    pub const READING: (Pixels, Pixels) = (px(15.), px(22.5));
    /// A dialog's title.
    pub const HEADLINE: (Pixels, Pixels) = (px(17.), px(24.));
}

/// Line widths, by use. Glyph lines are pixel widths that stay the same at
/// every glyph size: the Lucide stroke of 2 units on a 24 unit grid is 1.33 px
/// at 16 px, and the reference's lighter and heavier uses are kept as pixels.
pub mod stroke {
    use super::*;

    /// Hairlines, rules and separators.
    pub const HAIRLINE: Pixels = px(1.);
    /// The focus ring, drawn outside the control so focus never moves it.
    pub const FOCUS: Pixels = px(2.);
    /// The line of a split divider or the sidebar edge under the pointer.
    pub const DIVIDER: Pixels = px(2.);
    /// An interface glyph: 2 units at 16 px.
    pub const GLYPH: Pixels = px(4. / 3.);
    /// The composer's toolbar glyphs: 1.5 units at 16 px.
    pub const COMPOSER_GLYPH: Pixels = px(1.);
    /// A chip's glyph: 2.1 units at 14 px.
    pub const CHIP_GLYPH: Pixels = px(1.225);
    /// A confirmation check: 3 units at 12 px, inside a disc or bare.
    pub const CHECK: Pixels = px(1.5);
    /// The check of a chosen menu entry: 1.75 on its 12 px mark (PRM-25).
    pub const MENU_CHECK: Pixels = px(1.75);
}

/// Glyph sizes, from the smallest mark to a toast's status icon.
pub mod glyph {
    use super::*;

    /// The smallest marks: a text field's clear cross (SET-27) and a
    /// submenu's chevron (PRM-25).
    pub const XXS: Pixels = px(10.);
    /// Menu chevrons and checks.
    pub const XS: Pixels = px(12.);
    /// Small header actions.
    pub const SM: Pixels = px(13.);
    /// Chips and transcript tool rows.
    pub const MD: Pixels = px(14.);
    /// Controls, docks and the composer.
    pub const LG: Pixels = px(16.);
    /// A toast's status icon.
    pub const XL: Pixels = px(18.);
    /// The mark of a step of the agent's plan (TRC-28: 15 px in the 18 px
    /// box).
    pub const STEP: Pixels = px(15.);
}

/// Status dots: a row's line, a header, an unread mark.
pub mod dot {
    use super::*;

    pub const SMALL: Pixels = px(5.);
    pub const MEDIUM: Pixels = px(6.);
    pub const LARGE: Pixels = px(7.);
}

/// Marks drawn from fills rather than taken from the icon set (see
/// [`crate::glyphs`]), at the reference's metrics.
pub mod mark {
    use super::*;

    /// The stop square's side: a control glyph's box less 3 px a side, so a
    /// solid shape weighs what a stroked glyph does; 10 px in a 28 px disc,
    /// as the reference draws it (ICO-23).
    pub const STOP: Pixels = px(10.);
    /// The stop square's corner: enough to soften it (ICO-23).
    pub const STOP_CORNER: Pixels = px(2.);
    /// The selection disc's diameter: its 12 px check with 4 px around it
    /// (ICO-27).
    pub const CHECK_DISC: Pixels = px(20.);
    /// The effort pie (ICO-17).
    pub const PIE: Pixels = px(7.5);
    /// A count badge's height and narrowest width: a line of micro text with
    /// 2 px above and below (ICO-26).
    pub const BADGE: Pixels = px(18.);
    /// The product's mark in the sidebar header, as high as the reference's
    /// logo (SH-12: 22 px).
    pub const BRAND: Pixels = px(22.);
}

/// Placeholders for content that loads: the loader and the skeleton bars
/// (PRM-55, PRM-56).
pub mod loading {
    use super::*;

    /// The loader's side (ICO-15, PRM-55). Inside a control it takes the
    /// control's glyph size instead.
    pub const LOADER: Pixels = px(20.);
    /// A placeholder bar's height (PRM-56).
    pub const BAR: Pixels = px(12.);
    /// Between two placeholder bars, and above the block under them (PRM-56).
    pub const BAR_GAP: Pixels = px(10.);
    /// The widest a column of placeholder lines is drawn (TRC-42, PAN-60).
    pub const MAX_WIDTH: Pixels = px(320.);
    /// The block under the transcript's placeholder bars (TRC-42).
    pub const TRANSCRIPT_BLOCK: Pixels = px(84.);
    /// The block under a pending chat's placeholder bars (PAN-60).
    pub const PENDING_BLOCK: Pixels = px(72.);
    /// The transcript's placeholder bars, as shares of the column's width
    /// (TRC-42: 38%, 84%, 66%).
    pub const TRANSCRIPT_BARS: [f32; 3] = [0.38, 0.84, 0.66];
    /// A pending chat's placeholder bars, as shares of the column's width
    /// (PAN-60: 38%, 82%, 62%).
    pub const PENDING_BARS: [f32; 3] = [0.38, 0.82, 0.62];
    /// The pill at the transcript's top while earlier messages load
    /// (TRC-38): 56 by 6, rounded 3.
    pub const EARLIER_PILL: (Pixels, Pixels) = (px(56.), px(6.));
    pub const EARLIER_PILL_RADIUS: Pixels = px(3.);
}

/// The rule between facts on one line, such as a branch and a count.
pub mod separator {
    use super::*;

    pub const META_WIDTH: Pixels = super::stroke::HAIRLINE;
    pub const META_HEIGHT: Pixels = px(10.);
}

/// The label that names a control under the pointer.
pub mod tooltip {
    use super::*;

    pub const PADDING_X: Pixels = px(7.);
    pub const PADDING_Y: Pixels = px(3.);
    /// Space kept between the label and the pointer or the control.
    pub const OFFSET: Pixels = px(6.);
}

/// The geometry of a switch.
pub mod switch {
    use super::*;

    pub const WIDTH: Pixels = px(34.);
    pub const HEIGHT: Pixels = px(20.);
    pub const THUMB: Pixels = px(16.);
    /// Between the thumb and the track's edge.
    pub const INSET: Pixels = px(2.);
}

/// A segmented control's track and segments (SH-44, PRM-44).
pub mod segmented {
    use super::*;

    /// Between the track's edge and its segments, and between two segments
    /// (SH-44: padding 2, gap 2).
    pub const INSET: Pixels = super::space::HAIR;
    /// A segment's sides. Ours: 12 on the spacing grid, between the
    /// reference's 13 (SH-44) and 10 (PRM-44).
    pub const PADDING_X: Pixels = super::space::LG;
    /// A segment's sides when the segments share the row's width (SH-44: 4).
    pub const STRETCHED_PADDING_X: Pixels = super::space::XS;
    /// An icon-only segment's sides, either side of its 16 px glyph (SH-44: 7).
    pub const ICON_PADDING_X: Pixels = px(7.);
}

/// A select's trigger (SH-44, SET-21, DSH-33): 26 high, 8 from its text to
/// either side, 6 between the value and the chevron.
pub mod select {
    use super::*;

    pub const HEIGHT: Pixels = px(26.);
    pub const PADDING_X: Pixels = super::space::MD;
    pub const GAP: Pixels = super::space::SM;
}

/// A menu's surface (PRM-24).
pub mod menu {
    use super::*;

    /// The least width of a menu or a submenu; an owner may ask for more,
    /// such as its trigger's width (PRM-24).
    pub const MIN_WIDTH: Pixels = px(180.);
    /// The tallest a menu's body grows before it scrolls, when half the
    /// window less 24 px leaves that much (PRM-24: `min(420px, 50dvh -
    /// 24px)`).
    pub const MAX_HEIGHT: Pixels = px(420.);
}

/// A row of a list and the text parts around it (SH-43, COD-08, COD-13).
pub mod row {
    use super::*;

    /// A sidebar row's least height (SH-43).
    pub const HEIGHT: Pixels = px(30.);
    /// A content list's row, such as a file or a commit (COD-08).
    pub const CONTENT_HEIGHT: Pixels = px(34.);
    /// A sidebar row's title line: body text on 17 (SH-43).
    pub const TITLE_LINE: Pixels = px(17.);
    /// Above and below a row of two lines (SH-43).
    pub const TWO_LINE_PADDING: Pixels = px(5.);
    /// Between a content row's parts (COD-08).
    pub const CONTENT_GAP: Pixels = px(7.);
    /// A section label's line: micro text on 15 (SH-43).
    pub const SECTION_LINE: Pixels = px(15.);
    /// Above and below a list's status line (COD-13).
    pub const STATUS_PADDING: Pixels = px(13.);
}

/// A chat's row in the sidebar and the header of its group (ROW-01, ROW-02,
/// ROW-04, ROW-05, ROW-19, LST-08).
pub mod session_row {
    use super::*;

    /// The row's height: two lines and the air around them (ROW-01).
    pub const HEIGHT: Pixels = px(38.);
    /// Each of the two lines: the title's line, and the status line's box.
    pub const LINE: Pixels = px(16.);
    /// Above and below the two lines, so they sit centred in the row.
    pub const PADDING_Y: Pixels = px(3.);
    /// The space before the title: the disclosure column's lead and the
    /// column itself (ROW-01: 2 + 12), kept even when nothing folds.
    pub const LEAD: Pixels = px(14.);
    /// The space after the row's content (ROW-02).
    pub const TRAIL: Pixels = px(8.);
    /// Between the text column and the cell at the row's end (ROW-02).
    pub const GAP: Pixels = px(7.);
    /// The title: body text on the row's line (ROW-03: 13 on 16).
    pub const TITLE: (Pixels, Pixels) = (super::text::BODY.0, LINE);
    /// The status line's type (ROW-04: 11 on 12).
    pub const STATUS: (Pixels, Pixels) = (super::text::MICRO.0, px(12.));
    /// Between the status line's items: the dot and age, the activity or
    /// the branch (ROW-04).
    pub const ITEM_GAP: Pixels = px(10.);
    /// Between the dot and the age (ROW-05).
    pub const DOT_GAP: Pixels = px(5.);
    /// The widest the dot and the age may be (ROW-05).
    pub const AGE_MAX: Pixels = px(104.);
    /// The branch glyph (ROW-04: 10 px) and its distance to the name (2).
    pub const BRANCH_GLYPH: Pixels = super::glyph::XXS;
    pub const BRANCH_GAP: Pixels = super::space::HAIR;
    /// A group's header: its height, the air under its label, and the
    /// label's type, semibold (ROW-19, LST-08: 32 high, 5 under, 11 on 13).
    pub const HEADER_HEIGHT: Pixels = px(32.);
    pub const HEADER_BOTTOM: Pixels = px(5.);
    pub const HEADER_TYPE: (Pixels, Pixels) = (super::text::MICRO.0, px(13.));
    /// A sub-agent chat's row: one line, the title alone (ROW-09: 28 high).
    pub const CHILD_HEIGHT: Pixels = px(28.);
    /// The indent of each level of nesting, and how many levels indent;
    /// deeper chats sit at the last (ROW-01, ROW-09: 10 px a level, up to 4).
    pub const INDENT: Pixels = px(10.);
    pub const INDENT_LEVELS: usize = 4;
    /// The disclosure column inside [`LEAD`]: its distance from the row's
    /// edge, past the indent, and its width (ROW-01, ROW-11: 2, then 12).
    pub const DISCLOSURE_LEAD: Pixels = px(2.);
    pub const DISCLOSURE: Pixels = px(12.);
}

/// The hue of each reason a chat needs the person, on its row's dot and on
/// its caption in "Needs attention" (F-048; README, better than the
/// original 18). An answer and an approval wait for the person (the
/// waiting hue of ROW-05); a rate limit and a failure take the danger hue,
/// as the reference's in-place marks do (ROW-18: red); a finished turn not
/// yet seen takes the hue that marks something new to read (the unread
/// dot's), so it reads apart from a question.
pub mod attention {
    use crate::theme::Status;

    pub const ANSWER: Status = Status::Waiting;
    pub const APPROVAL: Status = Status::Waiting;
    pub const LIMIT: Status = Status::Danger;
    pub const FAILED: Status = Status::Danger;
    pub const FINISHED: Status = Status::Progress;
}

/// The model mark at the end of a chat's row (ICO-18, CHP-24): the
/// provider's badge, then the model's initial over the effort pie.
pub mod model_mark {
    use super::*;

    /// The mark's height (CHP-24: 18).
    pub const HEIGHT: Pixels = px(18.);
    /// The provider's badge: its side and its inset from the mark's left
    /// edge (CHP-24: 14.5, 0.55).
    pub const BADGE: Pixels = px(14.5);
    pub const BADGE_INSET: Pixels = px(0.55);
    /// The badge's corner: 0.28 of its side, as the reference's brand tile
    /// (ICO-42).
    pub const BADGE_RADIUS: Pixels = px(4.);
    /// The badge's letter: 0.72 of its side for one letter (ICO-41).
    pub const BADGE_LETTER: Pixels = px(10.5);
    /// How strong the badge's plate is: a tint of the brand's ink.
    pub const PLATE: f32 = 0.16;
    /// Between the badge and the stack (CHP-24: 1.67).
    pub const GAP: Pixels = px(1.67);
    /// The stack of the model's initial over the pie: 8.5 wide, 16 high,
    /// raised by 0.75 (CHP-24).
    pub const STACK_WIDTH: Pixels = px(8.5);
    pub const STACK_HEIGHT: Pixels = px(16.);
    pub const STACK_RAISE: Pixels = px(0.75);
    /// The model's initial, on a line of its own size (CHP-24: 9 on 9).
    pub const INITIAL: Pixels = px(9.);

    /// A colour of this module as the theme's colour type: the brand
    /// colours below are kept as hex values, as the reference lists them.
    pub fn color(value: u32) -> gpui_kit::Hsla {
        gpui_kit::rgb(value).into()
    }

    /// The bare brand colours of the providers' marks (ICO-42), and the
    /// colours a provider no brand claims is given by a hash of its name
    /// (ICO-41).
    pub mod brand {
        pub const GOOGLE: u32 = 0x4285f4;
        pub const CLAUDE: u32 = 0xd97757;
        pub const DEEPSEEK: u32 = 0x0066ff;
        pub const META: u32 = 0x0081fb;
        pub const MISTRAL: u32 = 0xff7000;
        pub const QWEN: u32 = 0x615ced;
        pub const COHERE: u32 = 0x39594d;
        pub const AMAZON: u32 = 0xff9900;
        pub const MICROSOFT: u32 = 0x0078d4;
        pub const NVIDIA: u32 = 0x76b900;
        pub const PERPLEXITY: u32 = 0x1fb8cd;
        pub const FALLBACK: [u32; 16] = [
            0x2563eb, 0x7c3aed, 0xdb2777, 0xd97706, 0x059669, 0x0891b2, 0xea580c, 0x4f46e5,
            0x0d9488, 0xe11d48, 0x65a30d, 0x9333ea, 0x0284c7, 0xc026d3, 0x16a34a, 0xca8a04,
        ];
    }
}

/// The composer's model chip (CHP-19, CHP-25; F-080).
/// The one shape every chip of the composer's control row shares (CHP-02,
/// F-082): the status chip, the model chip, and the chips that follow
/// (activity, child agents). A chip is its leading mark in a box of
/// [`LEAD`], then its label, between sides of [`PADDING_X`]; its width is
/// measured from its label's text (`crate::chip`), never guessed from a
/// glyph table as the reference's was.
pub mod chip {
    use super::*;

    /// As tall as the row's other controls (CMP-08: 28).
    pub const HEIGHT: Pixels = super::pill::HEIGHT;
    /// Its sides (CHP-19: 4, the model chip's). Its mark's box carries the
    /// rest of the inset, so a round end of [`RADIUS`] holds the mark.
    pub const PADDING_X: Pixels = px(4.);
    /// The box of its leading mark: the model chip's badge (CHP-19: an
    /// 18 px logo), the status chip's working mark, an activity glyph.
    pub const LEAD: Pixels = px(18.);
    /// Between its parts (CMP-08: a pill's 6).
    pub const GAP: Pixels = super::pill::GAP;
    /// After a label that ends the chip: a gap, so the text stands as far
    /// from the end as from its mark.
    pub const END: Pixels = super::pill::GAP;
    /// A capsule.
    pub const RADIUS: Pixels = super::radius::PILL;
    /// Its label (CHP-02: 13 on 16, weight 500, tabular digits).
    pub const LABEL: (Pixels, Pixels) = (px(13.), px(16.));
    /// The column of the popover the list chips share (CHP-16; F-086,
    /// F-089): room for a command or a title and a button beside it, under
    /// the reference's 380 px tasks popover.
    pub const POPOVER_WIDTH: Pixels = px(320.);
}

pub mod model_chip {
    use super::*;

    /// Its sides (CHP-19: 4): the shared chip's ([`super::chip`]), as its
    /// height, gap and radius are.
    pub const PADDING_X: Pixels = super::chip::PADDING_X;
    /// The provider's badge (CHP-19: an 18 px logo) fills the chip's mark
    /// box; its corner (0.28 of its side, ICO-42) and its letter (0.72 of
    /// its side, ICO-41).
    pub const BADGE: Pixels = super::chip::LEAD;
    pub const BADGE_RADIUS: Pixels = px(5.);
    pub const BADGE_LETTER: Pixels = px(13.);
    /// Between the effort's word and its pie.
    pub const PIE_GAP: Pixels = px(4.);
    /// The chip while a change is being applied (CHP-19: 0.55).
    pub const APPLYING: f32 = 0.55;
}

/// A titled card of detail rows (SH-44, COD-47).
pub mod row_group {
    use super::*;

    /// The card's corners.
    pub const RADIUS: Pixels = px(9.);
    /// Between the group's title and its card.
    pub const TITLE_GAP: Pixels = px(7.);
    /// A row's padding on its right, where its value ends.
    pub const ROW_RIGHT: Pixels = px(13.);
    /// Between a row's parts.
    pub const ROW_GAP: Pixels = px(10.);
    /// A row's caption line: body text on 20.
    pub const CAPTION_LINE: Pixels = px(20.);
}

/// The grouped form of settings: titled sections of rows on a rounded card,
/// drawn the same on every platform (PRM-49 as 12-gaps 14 adapts it, SET-14
/// to SET-26).
pub mod form {
    use super::*;

    /// Between a section's title, its card and its footer (SET-14, PRM-49).
    pub const SECTION_GAP: Pixels = super::space::SM;
    /// The sides of a section's title and footer (SET-14: 4).
    pub const TITLE_INSET: Pixels = super::space::XS;
    /// A section's title: body text on 17, semibold (SET-14: 13/17).
    pub const TITLE: (Pixels, Pixels) = (super::text::BODY.0, super::row::TITLE_LINE);
    /// A section's footer note (SET-14: 11/15).
    pub const FOOTER: (Pixels, Pixels) = (super::text::MICRO.0, super::row::SECTION_LINE);
    /// The card's corners: one grouped box everywhere (12-gaps 14: 10).
    pub const RADIUS: Pixels = super::radius::CARD;
    /// How far a separator between two rows starts from the card's leading
    /// edge; it runs to the trailing edge (PRM-49: 12).
    pub const SEPARATOR_INSET: Pixels = super::space::LG;
    /// A row's least height (PRM-49: 38).
    pub const ROW_HEIGHT: Pixels = px(38.);
    /// A row's padding above and below, and at its sides (PRM-49: 6 by 12).
    pub const ROW_PADDING_Y: Pixels = super::space::SM;
    pub const ROW_PADDING_X: Pixels = super::space::LG;
    /// Between a row's parts (SET-15, PRM-49: 10).
    pub const ROW_GAP: Pixels = super::row_group::ROW_GAP;
    /// Between a preference's label and its control (SET-20: 12).
    pub const PREFERENCE_GAP: Pixels = super::space::LG;
    /// A row's title: body text on 17 (SET-26 `settingsRowTitle`).
    pub const ROW_TITLE: (Pixels, Pixels) = (super::text::BODY.0, super::row::TITLE_LINE);
    /// A row's second line: a subtitle, a reason or an error (SET-26
    /// `settingsRowDetail`: 12/16).
    pub const ROW_DETAIL: (Pixels, Pixels) = super::text::SMALL;
    /// Between a row's title and its second line (SET-17: 1).
    pub const LINE_GAP: Pixels = super::space::ROW_GAP;
    /// Between the buttons at the end of a button row (SET-22: 8).
    pub const BUTTON_GAP: Pixels = super::space::MD;
    /// The monochrome tile leading a row, and its glyph (SET-25: 22, radius
    /// 6, a 13 px symbol).
    pub const TILE: Pixels = px(22.);
    pub const TILE_GLYPH: Pixels = super::glyph::SM;
    /// The tile beside a page title, and its glyph (11-gaps 2: 26). Ours:
    /// the 14 px glyph keeps the row tile's share of its side.
    pub const HEADER_TILE: Pixels = px(26.);
    pub const HEADER_TILE_GLYPH: Pixels = super::glyph::MD;
    pub const TILE_RADIUS: Pixels = super::radius::CONTROL;
    /// A page's title (SET-26, SET-64: 22/28).
    pub const PAGE_TITLE: (Pixels, Pixels) = (px(22.), px(28.));
    /// Between a page title's tile and its text. Ours: a row's gap.
    pub const PAGE_TITLE_GAP: Pixels = ROW_GAP;
    /// Prose, notes, inline errors and notices (SET-26: 13/18).
    pub const PROSE: (Pixels, Pixels) = super::text::BODY;
    /// Copyable commands and fingerprints, in the mono face (SET-26
    /// `settingsCode`: 12/18).
    pub const CODE: (Pixels, Pixels) = (px(12.), px(18.));
    /// The width of a preference's select: `longest` characters of its
    /// longest option, at least [`SELECT_FLOOR`], times
    /// [`SELECT_PER_CHARACTER`] plus [`SELECT_CHROME`], held between
    /// [`SELECT_MIN`] and [`SELECT_MAX`] (SET-20).
    pub const SELECT_MIN: Pixels = px(126.);
    pub const SELECT_MAX: Pixels = px(220.);
    pub const SELECT_PER_CHARACTER: Pixels = px(7.5);
    pub const SELECT_CHROME: Pixels = px(46.);
    pub const SELECT_FLOOR: usize = 8;

    #[cfg(test)]
    mod tests {
        use super::*;
        use crate::tokens::ControlSize;

        #[test]
        fn the_form_takes_the_reference_values() {
            // PRM-49: rows at least 38 high, padded 6 by 12, separators inset 12.
            assert_eq!(ROW_HEIGHT, ControlSize::XLarge.height());
            assert_eq!(
                (ROW_PADDING_Y, ROW_PADDING_X, SEPARATOR_INSET),
                (px(6.), px(12.), px(12.))
            );
            assert_eq!(
                (ROW_GAP, PREFERENCE_GAP, LINE_GAP),
                (px(10.), px(12.), px(1.))
            );
            // SET-14 and 12-gaps 14: a 13/17 title, an 11/15 footer, a 6 px
            // gap, the card radius 10.
            assert_eq!(TITLE, (px(13.), px(17.)));
            assert_eq!(FOOTER, (px(11.), px(15.)));
            assert_eq!(
                (SECTION_GAP, TITLE_INSET, RADIUS),
                (px(6.), px(4.), px(10.))
            );
            // SET-26.
            assert_eq!(ROW_TITLE, (px(13.), px(17.)));
            assert_eq!(ROW_DETAIL, (px(12.), px(16.)));
            assert_eq!(PROSE, (px(13.), px(18.)));
            assert_eq!(CODE, (px(12.), px(18.)));
            assert_eq!(PAGE_TITLE, (px(22.), px(28.)));
            // SET-22, SET-25, 11-gaps 2.
            assert_eq!(BUTTON_GAP, px(8.));
            assert_eq!((TILE, TILE_GLYPH, TILE_RADIUS), (px(22.), px(13.), px(6.)));
            assert_eq!((HEADER_TILE, HEADER_TILE_GLYPH), (px(26.), px(14.)));
            // SET-20.
            assert_eq!(
                (SELECT_MIN, SELECT_MAX, SELECT_PER_CHARACTER, SELECT_CHROME),
                (px(126.), px(220.), px(7.5), px(46.))
            );
            assert_eq!(SELECT_FLOOR, 8);
        }

        #[test]
        fn every_form_line_leaves_room_for_its_text() {
            for (size, line) in [
                TITLE, FOOTER, ROW_TITLE, ROW_DETAIL, PROSE, CODE, PAGE_TITLE,
            ] {
                assert!((1.2..=1.6).contains(&(line / size)), "{size:?} on {line:?}");
            }
            // A row of one line fits its least height with its padding.
            assert!(ROW_TITLE.1 + ROW_PADDING_Y * 2. <= ROW_HEIGHT);
            // The glyph sits inside its tile with room around it.
            assert!(TILE_GLYPH < TILE && HEADER_TILE_GLYPH < HEADER_TILE);
        }
    }
}

/// A clickable card of an overview grid, and the grid (DSH-11, DSH-13).
pub mod tile {
    use super::*;

    pub const RADIUS: Pixels = px(9.);
    pub const PADDING: Pixels = px(13.);
    /// Between the tile's lines.
    pub const GAP: Pixels = px(7.);
    /// The caption's line: small text on 18.
    pub const CAPTION_LINE: Pixels = px(18.);
    /// Between two tiles of a grid.
    pub const GRID_GAP: Pixels = px(10.);
}

/// A text field's box, in its two sizes, and its clear button.
pub mod field {
    use super::*;

    /// Forms and dialogs: 32 px high, radius 8, 10 px from the text to each
    /// side (PRM-48, PRM-39).
    pub const HEIGHT: Pixels = px(32.);
    pub const RADIUS: Pixels = px(8.);
    pub const PADDING: Pixels = px(10.);
    /// Settings rows: 28 px high, radius 6, 8 px before the text and 4 px
    /// after it (SET-27, PLT-21).
    pub const COMPACT_HEIGHT: Pixels = px(28.);
    pub const COMPACT_RADIUS: Pixels = px(6.);
    pub const COMPACT_LEADING: Pixels = px(8.);
    pub const COMPACT_TRAILING: Pixels = px(4.);
    /// The clear button's disc: the compact box less its trailing padding
    /// above and below (SET-27, PLT-21).
    pub const CLEAR: Pixels = px(20.);
}

/// A labelled pill, such as a composer chip, and a pill that only shows a
/// value (CMP-08).
pub mod pill {
    use super::*;

    /// Its height: the composer's control size (CMP-08). Its label's line is
    /// the same, so one line fills it.
    pub const HEIGHT: Pixels = px(28.);
    pub const PADDING_X: Pixels = px(8.);
    /// Between the leading glyph, the label and the trailing mark.
    pub const GAP: Pixels = px(6.);
    /// The label's size (CMP-08: 14 px at weight 400).
    pub const LABEL: Pixels = px(14.);
}

/// A floating action bar, such as the Inbox's dock (FEE-24).
pub mod dock {
    use super::*;

    /// Around the bar's buttons, inside its hairline edge. The reference pads
    /// 36 px buttons by 5; ours are the extra large control, 38, with 4 px
    /// around them, edge included, so the bar keeps the reference's 46 px
    /// height on our control scale.
    pub const PADDING: Pixels = px(3.);
    /// Between two buttons of the bar (FEE-24).
    pub const GAP: Pixels = super::space::XS;
    /// The upright rule between two groups of the bar (FEE-24: 1 by 18).
    pub const DIVIDER: Pixels = px(18.);
    /// The space either side of the rule, besides the bar's gap (FEE-24).
    pub const DIVIDER_MARGIN: Pixels = super::space::HAIR;
}

/// The transcript's Markdown, our own scale (F-102: TRP-12; README default
/// 51: the reading size for the transcript's text).
pub mod markdown {
    use super::*;

    /// The body (TRP-12: 15/22.5).
    pub const BODY: (Pixels, Pixels) = super::text::READING;
    /// Headings 1 to 6, size and line (TRP-12: 21/28, 19/25, 17/23, 15/21,
    /// 15/21, 14/19), all at weight 600, the sixth in the dim ink.
    pub const HEADINGS: [(Pixels, Pixels); 6] = [
        (px(21.), px(28.)),
        (px(19.), px(25.)),
        (px(17.), px(23.)),
        (px(15.), px(21.)),
        (px(15.), px(21.)),
        (px(14.), px(19.)),
    ];
    /// Under each heading (TRP-12: its bottom margin, 6, 4, 4, 4, 2, 2).
    /// Above, the block before it already leaves [`BLOCK_GAP`], which the
    /// reference's top margins (14 down to 6) collapse into.
    pub const HEADING_BOTTOM: [Pixels; 6] = [px(6.), px(4.), px(4.), px(4.), px(2.), px(2.)];
    /// Between blocks (TRP-12: 16), in rems of the window's 16 px rem.
    pub const BLOCK_GAP_REMS: f32 = 1.;
    /// A code block (TRP-12: 13/19, radius 8).
    pub const CODE: (Pixels, Pixels) = (px(13.), px(19.));
    pub const CODE_RADIUS: Pixels = super::radius::TRACK;
    /// Inline code (TRP-12: 13.5, padding 0 by 4, radius 5).
    pub const INLINE_CODE: Pixels = px(13.5);
    pub const INLINE_PADDING_X: Pixels = px(4.);
    pub const INLINE_RADIUS: Pixels = px(5.);
    /// A table (TRP-12: 14/20).
    pub const TABLE: (Pixels, Pixels) = (px(14.), px(20.));
    /// Above a reply's action row (TRC-20: padding-top 4).
    pub const ACTIONS_TOP: Pixels = super::space::XS;
}

/// A tool call's detail (F-095: FEE-34, TRC-34), in a dialog.
pub mod detail {
    use super::*;

    /// The card: wide enough for a command, its output and a diff, under
    /// the reading column.
    pub const WIDTH: Pixels = px(640.);
    /// The diff's box: it scrolls inside (FEE-34: a file pane of at most
    /// 430 px; ours leaves the dialog its header and footer in a window of
    /// the minimum height).
    pub const DIFF_HEIGHT: Pixels = px(300.);
    /// A meta chip (FEE-34: 13/20 at weight 600, padding 3 by 9, a capsule).
    pub const CHIP_TEXT: (Pixels, Pixels) = (px(13.), px(20.));
    pub const CHIP_PADDING_X: Pixels = px(9.);
    pub const CHIP_PADDING_Y: Pixels = px(3.);
    /// Between the chips, and between a section's label and its block
    /// (FEE-34: gap 8).
    pub const GAP: Pixels = super::space::MD;
    /// A section's label (FEE-34: 13/20 at weight 600).
    pub const LABEL: (Pixels, Pixels) = (px(13.), px(20.));
    /// A section's block: the mono face at the form's code size, on the
    /// stage's code plate (FEE-34: a card of radius 12, padding 10 by 14).
    pub const CODE: (Pixels, Pixels) = super::form::CODE;
    pub const BLOCK_PADDING_X: Pixels = px(14.);
    pub const BLOCK_PADDING_Y: Pixels = px(10.);
    pub const BLOCK_RADIUS: Pixels = super::radius::OVERLAY;
}

/// A dialog's card and its parts (PRM-33, PRM-34, PRM-35, PRM-40). Its steps
/// of the spacing scale are named there: the window insets (16 and 24), the
/// footer's gap (8), top (4, or 12 after a body) and bottom (16), the
/// header's gap (4), the body's top (2).
pub mod dialog {
    use super::*;

    /// The card's width, unless its owner asks for another (PRM-33).
    pub const WIDTH: Pixels = px(440.);
    /// An alert's card (PRM-40).
    pub const ALERT_WIDTH: Pixels = px(400.);
    /// Between the card's edge and its text, on every side but the header's
    /// top and bottom: the header's leading side, the body's sides and
    /// bottom, the footer's sides (PRM-33, PRM-34, PRM-35).
    pub const INSET: Pixels = px(20.);
    /// Above the title (PRM-33).
    pub const HEADER_TOP: Pixels = px(18.);
    /// Under the header (PRM-33).
    pub const HEADER_BOTTOM: Pixels = px(14.);
    /// The header's trailing padding while the close button shows, so a long
    /// title stops before it (PRM-33).
    pub const HEADER_CLEAR: Pixels = px(56.);
    /// Between the title's glyph and the title (PRM-33).
    pub const TITLE_GAP: Pixels = px(10.);
    /// From the card's top and trailing edges to the close button. The
    /// reference's 30 px button sits 14 px in, its centre 29 px in; ours is
    /// the design system's 28 px round button, so it sits 15 px in and keeps
    /// that centre.
    pub const CLOSE_INSET: Pixels = px(15.);
    /// The close button's cross (PRM-33: 15 px).
    pub const CLOSE_GLYPH: Pixels = px(15.);
    /// Between the body's children (PRM-34).
    pub const BODY_GAP: Pixels = px(14.);
    /// How far the body's edge fades where it has more to show (PRM-34).
    pub const FADE: Pixels = px(20.);
    /// A footer button's least width (PRM-35).
    pub const BUTTON_MIN_WIDTH: Pixels = px(80.);
    /// Between the rows of an alert's listed actions (PRM-40).
    pub const LIST_GAP: Pixels = px(7.);
}

/// A toast card and the stack that holds the cards (PRM-50, PRM-51).
pub mod toast {
    use super::*;

    /// The stack's width, and every card's (PRM-51: its 360 px viewport).
    pub const WIDTH: Pixels = px(360.);
    /// Above and below a card's row (PRM-50: 10).
    pub const PADDING_Y: Pixels = px(10.);
    /// Before a card's row (PRM-50: 13).
    pub const PADDING_START: Pixels = px(13.);
    /// After the close button (PRM-50: 4).
    pub const PADDING_END: Pixels = super::space::XS;
    /// Between the status icon, the text and the close button (PRM-50: 11;
    /// ours is the 12 of the spacing scale).
    pub const GAP: Pixels = super::space::LG;
    /// The disc behind the status icon: as wide as the close button across
    /// the card, so the row is even. Ours: the reference has no disc.
    pub const DISC: Pixels = px(28.);
    /// Between two cards of the stack (PRM-51: 8).
    pub const STACK_GAP: Pixels = super::space::MD;
    /// From the window's right edge, and from its top or the band the owner
    /// names, to the stack (PRM-51: 16).
    pub const INSET: Pixels = super::space::XL;
}

/// The connection notice's card: an icon, a title over a detail line, and
/// one action (PLT-31). Its steps are the reference's own, off the type
/// scale, because the card reads between the chrome and the transcript.
pub mod notice {
    use super::*;

    /// The card's corners (PLT-31: 18).
    pub const RADIUS: Pixels = px(18.);
    /// The title: 13.5 on a 20 px line, semibold (PLT-31).
    pub const TITLE: (Pixels, Pixels) = (px(13.5), px(20.));
    /// The detail line under the title (PLT-31: 12.5/17).
    pub const DETAIL: (Pixels, Pixels) = (px(12.5), px(17.));
    /// Above, below and after the row (PLT-31: 10).
    pub const PADDING: Pixels = px(10.);
    /// Before the icon (PLT-31: 12).
    pub const PADDING_START: Pixels = super::space::LG;
    /// Between the icon, the text and the action (PLT-31: 10).
    pub const GAP: Pixels = px(10.);
}

/// The first-run panel's column: how wide it grows and how far apart its
/// parts stand (PLT-15, PLT-17). The reference's own steps, off the scales.
pub mod first_run {
    use super::*;

    /// The column's greatest width (PLT-15: 520).
    pub const WIDTH: Pixels = px(520.);
    /// Between the column's parts: the heading, each step, the waiting row
    /// and the actions (PLT-15: 20).
    pub const GAP: Pixels = px(20.);
}

/// The undo pill and where it stands (PRM-53, PRM-54).
pub mod undo_pill {
    use super::*;

    /// Before the message, and after it without an action (PRM-53: 14).
    pub const PADDING_X: Pixels = px(14.);
    /// The pill's least height, its edge included (PRM-53: 36).
    pub const MIN_HEIGHT: Pixels = px(36.);
    /// Between the pill's bottom and the composer's top (PRM-54: 10).
    pub const LIFT: Pixels = px(10.);
    /// Between the pill's bottom and the window's, without a composer
    /// (PRM-54: 20).
    pub const FLOOR: Pixels = px(20.);
}

/// The geometry of shadows. Their colours belong to the scheme:
/// [`crate::theme::Colors::shadow`] puts the two together.
pub mod elevation {
    use super::*;

    /// One shadow layer, cast straight down.
    #[derive(Clone, Copy, Debug, PartialEq)]
    pub struct Layer {
        pub offset_y: Pixels,
        pub blur: Pixels,
        pub spread: Pixels,
    }

    const fn layer(offset_y: f32, blur: f32, spread: f32) -> Layer {
        Layer {
            offset_y: px(offset_y),
            blur: px(blur),
            spread: px(spread),
        }
    }

    /// A switch thumb or the selected segment, lifted off its track.
    pub const LIFT: Layer = layer(1., 2., 0.);
    /// A tooltip, and chrome that floats over scrolling content.
    pub const LOW: Layer = layer(4., 12., -2.);
    /// Menus and popovers.
    pub const MEDIUM: Layer = layer(8., 24., -4.);
    /// Dialogs and the palette: a wide key shadow and a close contact shadow.
    pub const HIGH: [Layer; 2] = [layer(24., 64., -12.), layer(8., 24., -8.)];
    /// The composer card: one soft layer held well inside its sides
    /// (CMP-02). One layer only, because the card is wide and every blur
    /// layer is paid again on each scroll frame beneath it.
    pub const COMPOSER: Layer = layer(4., 10., -5.);
}

/// Shares of an ink's strength that every scheme keeps. Those that change
/// with the scheme are roles of [`crate::theme::Colors`].
pub mod strength {
    /// A working mark at the deepest of its breath. Ours: half, plain to see
    /// on a 5 px dot without reading as a blink, and above [`MARK_IDLE`], so
    /// a breathing mark never passes for an idle one.
    pub const MARK_TROUGH: f32 = 0.5;
    /// An idle working mark's ink (F-025: "idles at 0.4"; the reference's
    /// idle chip is 0.39, 0.78 x 0.5, CHP-03).
    pub const MARK_IDLE: f32 = 0.4;
    /// The loader's track, as a share of its ink (PRM-55).
    pub const LOADER_TRACK: f32 = 0.12;
    /// The loader's glow at the head of its comet, as a share of its ink
    /// (PRM-55).
    pub const LOADER_GLOW: f32 = 0.22;
    /// The opacity the reduced-motion loader's breath falls to: an idle
    /// mark's (12-gaps 7). Ours: the reference has no reduced-motion branch.
    pub const LOADER_BREATH_FLOOR: f32 = MARK_IDLE;

    // A breathing mark never fades as far as an idle one.
    const _: () = assert!(MARK_TROUGH > MARK_IDLE);
}

/// The card of a request the agent waits on, a permission or a question
/// (TRP-30, TRP-31, TRP-32; 05-gaps 1 and 2).
pub mod request {
    use super::*;

    /// The card's padding: 12 at the top and the start, 14 at the end and
    /// the bottom (TRP-30).
    pub const PADDING_START: Pixels = px(12.);
    pub const PADDING_END: Pixels = px(14.);
    /// Between the glyph's column and the body, and between the body's
    /// parts (TRP-30).
    pub const GAP: Pixels = px(10.);
    /// The glyph's column: a 16 px glyph centred in 20 (TRP-30).
    pub const GLYPH_COLUMN: Pixels = px(20.);
    /// The title: 13.5 on 20, semibold (TRP-30, `CHAT_TEXT`).
    pub const TITLE: (Pixels, Pixels) = (px(13.5), px(20.));
    /// A question that leads its card: the reference's question row,
    /// 15 on 21 (TRC-22; D-056).
    pub const QUESTION: (Pixels, Pixels) = (px(15.), px(21.));
    /// The detail and the status line: 12.5 on 17 (TRP-30).
    pub const DETAIL: (Pixels, Pixels) = (px(12.5), px(17.));
    /// The command box: the text's ink at 7% under a mono 12.5/17 line,
    /// radius 8, 8 by 10 inside (TRP-31).
    pub const CODE_FILL: f32 = 0.07;
    pub const CODE_RADIUS: Pixels = px(8.);
    pub const CODE_PADDING_Y: Pixels = px(8.);
    pub const CODE_PADDING_X: Pixels = px(10.);
    /// Past this height the command box scrolls instead of growing: ten of
    /// its lines and its padding. Ours: the reference grows without bound,
    /// and before F-110 ours cut the command at 3 lines (D-029).
    pub const CODE_MAX_HEIGHT: Pixels = px(186.);
    /// Between the answer buttons of a permission (TRP-31).
    pub const BUTTON_GAP: Pixels = px(8.);
    /// An option row: 10 above and below, its number's column at least 10
    /// wide (TRP-32, IMD-23).
    pub const OPTION_PADDING_Y: Pixels = px(10.);
    pub const OPTION_INDEX: Pixels = px(10.);
    /// An option's label and its description (05-gaps 1: 15 px label,
    /// 13 px detail; IMD-23).
    pub const OPTION_LABEL: (Pixels, Pixels) = (px(15.), px(20.));
    pub const OPTION_DETAIL: (Pixels, Pixels) = (px(13.), px(17.));
    /// The prompt of a field and its "selected/total" counter (IMD-18).
    pub const FIELD_PROMPT: (Pixels, Pixels) = (px(13.), px(18.));
    pub const COUNTER: (Pixels, Pixels) = (px(12.), px(16.));
    /// The tally line of the answer footer: 14 on 18, semibold (IMD-35).
    pub const TALLY: (Pixels, Pixels) = (px(14.), px(18.));
    /// The receipt's line: 13 on 20 (FEE-23).
    pub const RECEIPT: (Pixels, Pixels) = (px(13.), px(20.));
    /// A yes or no segment's least width (IMD-22).
    pub const SEGMENT_MIN_WIDTH: Pixels = px(52.);
    /// A read-only option that was not picked (IMD-23).
    pub const UNPICKED_OPACITY: f32 = 0.45;
}

/// Width of the focus ring, drawn outside the control so focus never moves it.
pub const FOCUS_RING: Pixels = stroke::FOCUS;

/// Opacity of a disabled control.
pub const DISABLED_OPACITY: f32 = 0.4;

/// Opacity of a dimmed row: a closed chat or an offline machine, still
/// clickable (SH-43, DSH-03, ROW-08). Lighter than disabled, so it still
/// reads as available.
pub const DIMMED_OPACITY: f32 = 0.55;

const _: () = assert!(DIMMED_OPACITY > DISABLED_OPACITY);

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ControlSize {
    Small,
    #[default]
    Medium,
    Large,
    /// Floating round buttons and tall rows.
    XLarge,
}

impl ControlSize {
    pub fn height(self) -> Pixels {
        match self {
            Self::Small => px(24.),
            Self::Medium => px(28.),
            Self::Large => px(32.),
            Self::XLarge => px(38.),
        }
    }

    pub fn padding(self) -> Pixels {
        match self {
            Self::Small => px(8.),
            Self::Medium => px(10.),
            Self::Large => px(12.),
            Self::XLarge => px(14.),
        }
    }

    /// The glyph a labelled control of this size leads with. The medium step
    /// is the reference's action button: a 13 px glyph before a 13 px label
    /// in a 28 px button (DSH-34); the other steps follow the glyph scale.
    pub fn glyph(self) -> Pixels {
        match self {
            Self::Small => glyph::XS,
            Self::Medium => glyph::SM,
            Self::Large => glyph::MD,
            Self::XLarge => glyph::LG,
        }
    }

    /// Between a labelled control's glyph and its label: 4 up to the medium
    /// step (DSH-34), then the pill's 6 (CMP-08).
    pub fn gap(self) -> Pixels {
        match self {
            Self::Small | Self::Medium => space::XS,
            Self::Large | Self::XLarge => space::SM,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn close(a: Pixels, b: f32) -> bool {
        (a.as_f32() - b).abs() < 0.001
    }

    #[test]
    fn the_reference_steps_are_in_the_scales() {
        assert_eq!(text::LEAD, (px(14.), px(21.)));
        assert_eq!(text::HEADLINE, (px(17.), px(24.)));
        assert_eq!(text::READING, (px(15.), px(22.5)));
        assert_eq!(radius::DIALOG, px(14.));
        assert_eq!(ControlSize::Large.height(), px(32.));
        assert_eq!(ControlSize::XLarge.height(), px(38.));
        assert_eq!(space::XXXL, px(32.));
    }

    #[test]
    fn every_scale_rises() {
        let rising = |steps: &[Pixels]| steps.windows(2).all(|pair| pair[0] < pair[1]);
        assert!(rising(&[
            space::ROW_GAP,
            space::HAIR,
            space::XS,
            space::SM,
            space::MD,
            space::LG,
            space::XL,
            space::XXL,
            space::XXXL,
        ]));
        assert!(rising(&[
            radius::CONTROL,
            radius::TRACK,
            radius::CARD,
            radius::OVERLAY,
            radius::DIALOG,
            radius::PILL,
        ]));
        assert!(rising(&[
            glyph::XXS,
            glyph::XS,
            glyph::SM,
            glyph::MD,
            glyph::LG,
            glyph::XL
        ]));
        assert!(rising(&[dot::SMALL, dot::MEDIUM, dot::LARGE]));
        let sizes = [
            ControlSize::Small,
            ControlSize::Medium,
            ControlSize::Large,
            ControlSize::XLarge,
        ];
        assert!(rising(&sizes.map(ControlSize::height)));
        assert!(rising(&sizes.map(ControlSize::padding)));
    }

    #[test]
    fn every_type_step_leaves_room_between_lines() {
        for (size, line) in [
            text::MICRO,
            text::SMALL,
            text::LABEL,
            text::BODY,
            text::LEAD,
            text::TITLE,
            text::READING,
            text::HEADLINE,
        ] {
            let ratio = line / size;
            assert!((1.2..=1.6).contains(&ratio), "{size:?} on {line:?}");
        }
    }

    #[test]
    fn glyph_lines_are_the_reference_strokes_in_pixels() {
        // Stroke units on a 24 unit grid, at the size each use draws.
        let line = |units: f32, size: Pixels| units * size.as_f32() / 24.;
        assert!(close(stroke::GLYPH, line(2., glyph::LG)));
        assert!(close(stroke::COMPOSER_GLYPH, line(1.5, glyph::LG)));
        assert!(close(stroke::CHIP_GLYPH, line(2.1, glyph::MD)));
        assert!(close(stroke::CHECK, line(3., glyph::XS)));
        assert!(stroke::COMPOSER_GLYPH < stroke::GLYPH && stroke::GLYPH < stroke::CHECK);
        // A menu's check is drawn heavier still, on its 12 px mark (PRM-25).
        assert!(stroke::CHECK < stroke::MENU_CHECK);
        assert_eq!(stroke::MENU_CHECK, px(1.75));
        assert_eq!((menu::MIN_WIDTH, menu::MAX_HEIGHT), (px(180.), px(420.)));
    }

    #[test]
    fn shadows_grow_with_elevation() {
        let [key, contact] = elevation::HIGH;
        assert!(elevation::LIFT.blur < elevation::LOW.blur);
        assert!(elevation::LOW.blur < elevation::MEDIUM.blur);
        assert!(elevation::MEDIUM.blur < key.blur);
        assert!(contact.blur < key.blur);
        // A negative spread keeps a raised surface's shadow inside its sides.
        for layer in [
            elevation::LOW,
            elevation::MEDIUM,
            key,
            contact,
            elevation::COMPOSER,
        ] {
            assert!(layer.spread < px(0.));
        }
        assert_eq!(
            elevation::COMPOSER,
            elevation::Layer {
                offset_y: px(4.),
                blur: px(10.),
                spread: px(-5.)
            }
        );
    }

    /// The values these tokens took over from the modules that drew with
    /// them (task-136), each at the value the module had, and the relation
    /// it was derived from.
    #[test]
    fn the_moved_values_are_kept() {
        assert_eq!(mark::STOP, px(10.));
        assert_eq!(mark::STOP, glyph::LG - space::SM);
        assert_eq!(mark::STOP_CORNER, px(2.));
        assert_eq!(mark::STOP_CORNER, space::HAIR);
        assert_eq!(mark::CHECK_DISC, px(20.));
        assert_eq!(mark::CHECK_DISC, glyph::XS + space::MD);
        assert_eq!(mark::BADGE, px(18.));
        assert_eq!(mark::BADGE, text::MICRO.1 + space::XS);
        // The pie moves from the large dot's 7 px to the reference's 7.5.
        assert_eq!(mark::PIE, px(7.5));
        assert!(dot::LARGE < mark::PIE && mark::PIE < dot::LARGE + px(1.));

        assert_eq!(loading::LOADER, px(20.));
        assert_eq!(loading::LOADER, space::XL + space::XS);
        assert_eq!(loading::BAR, px(12.));
        assert_eq!(loading::BAR, space::LG);
        assert_eq!(loading::BAR_GAP, px(10.));
        assert_eq!(loading::BAR_GAP, space::MD + space::HAIR);
        assert_eq!(loading::MAX_WIDTH, px(320.));
        assert_eq!(loading::TRANSCRIPT_BLOCK, px(84.));
        assert_eq!(loading::PENDING_BLOCK, px(72.));

        assert_eq!(strength::MARK_TROUGH, 0.5);
        assert_eq!(strength::MARK_IDLE, 0.4);
        assert_eq!(strength::LOADER_TRACK, 0.12);
        assert_eq!(strength::LOADER_GLOW, 0.22);
        assert_eq!(strength::LOADER_BREATH_FLOOR, 0.4);
    }

    /// The text field's measures taken over from `text_field.rs`, at the
    /// values it drew with and the relations they came from; the cross and
    /// the label move to the reference's 10 px and 12/18.
    #[test]
    fn the_moved_field_values_are_kept() {
        assert_eq!(field::HEIGHT, ControlSize::Large.height());
        assert_eq!(field::RADIUS, radius::TRACK);
        assert_eq!(field::PADDING, ControlSize::Medium.padding());
        assert_eq!(field::COMPACT_HEIGHT, ControlSize::Medium.height());
        assert_eq!(field::COMPACT_RADIUS, radius::CONTROL);
        assert_eq!(field::COMPACT_LEADING, space::MD);
        assert_eq!(field::COMPACT_TRAILING, space::XS);
        assert_eq!(field::CLEAR, px(20.));
        assert_eq!(
            field::CLEAR,
            field::COMPACT_HEIGHT - field::COMPACT_TRAILING * 2.
        );
        assert_eq!(glyph::XXS, px(10.));
        assert_eq!(text::LABEL, (px(12.), px(18.)));
        assert_eq!(text::LABEL.0, text::SMALL.0);
    }

    /// The row family's measures (task-136, from F-021): the reference's
    /// values where the rows stood in with the nearest step of a scale.
    #[test]
    fn the_rows_take_the_reference_values() {
        // SH-43, COD-08: rows 30 and 34 high, where the control heights were 28 and 32.
        assert_eq!((row::HEIGHT, row::CONTENT_HEIGHT), (px(30.), px(34.)));
        assert_eq!(row::HEIGHT, ControlSize::Medium.height() + space::HAIR);
        assert_eq!(
            row::CONTENT_HEIGHT,
            ControlSize::Large.height() + space::HAIR
        );
        // A 17 px title line, 5 px around two lines, a 7 px content gap.
        assert_eq!(
            (row::TITLE_LINE, row::TWO_LINE_PADDING, row::CONTENT_GAP),
            (px(17.), px(5.), px(7.))
        );
        assert_eq!((row::SECTION_LINE, row::STATUS_PADDING), (px(15.), px(13.)));
        // SH-44, COD-47.
        assert_eq!(
            (
                row_group::RADIUS,
                row_group::TITLE_GAP,
                row_group::ROW_RIGHT,
                row_group::ROW_GAP,
                row_group::CAPTION_LINE
            ),
            (px(9.), px(7.), px(13.), px(10.), px(20.))
        );
        // DSH-11, DSH-13.
        assert_eq!(
            (
                tile::RADIUS,
                tile::PADDING,
                tile::GAP,
                tile::CAPTION_LINE,
                tile::GRID_GAP
            ),
            (px(9.), px(13.), px(7.), px(18.), px(10.))
        );
        assert_eq!(DIMMED_OPACITY, 0.55);
        // Each line still leaves room for its text.
        for (size, line) in [
            (text::BODY.0, row::TITLE_LINE),
            (text::MICRO.0, row::SECTION_LINE),
            (text::BODY.0, row_group::CAPTION_LINE),
            (text::SMALL.0, tile::CAPTION_LINE),
        ] {
            assert!((1.2..=1.6).contains(&(line / size)), "{size:?} on {line:?}");
        }
    }

    #[test]
    fn labelled_controls_follow_the_reference_steps() {
        // The action button: a 13 px glyph 4 px before its label at 28 px (DSH-34).
        assert_eq!(ControlSize::Medium.height(), px(28.));
        assert_eq!(ControlSize::Medium.glyph(), px(13.));
        assert_eq!(ControlSize::Medium.gap(), px(4.));
        let sizes = [
            ControlSize::Small,
            ControlSize::Medium,
            ControlSize::Large,
            ControlSize::XLarge,
        ];
        for size in sizes {
            // The glyph fits the control with room for its padding.
            assert!(size.glyph() + size.padding() <= size.height());
        }
        let rising = |steps: &[Pixels]| steps.windows(2).all(|pair| pair[0] < pair[1]);
        assert!(rising(&sizes.map(ControlSize::glyph)));
        // The composer's pill (CMP-08): 28 high, padded 8, gapped 6, 14 px label.
        assert_eq!(
            (pill::HEIGHT, pill::PADDING_X, pill::GAP, pill::LABEL),
            (px(28.), px(8.), px(6.), px(14.))
        );
        assert_eq!(pill::HEIGHT, ControlSize::Medium.height());
        assert_eq!(pill::LABEL, text::LEAD.0);
    }

    /// Every chip of the composer's row shares one shape (CHP-02, F-082):
    /// the model chip's measures (CHP-19) are the shared chip's, unchanged.
    #[test]
    fn the_row_s_chips_share_one_shape() {
        assert_eq!(chip::HEIGHT, pill::HEIGHT);
        assert_eq!(
            (chip::PADDING_X, chip::LEAD, chip::GAP, chip::END),
            (px(4.), px(18.), px(6.), px(6.))
        );
        assert_eq!(chip::RADIUS, radius::PILL);
        assert_eq!(chip::LABEL, (px(13.), px(16.)));
        assert_eq!(model_chip::PADDING_X, chip::PADDING_X);
        assert_eq!(model_chip::BADGE, chip::LEAD);
        // A mark's box fits the chip with room for its sides.
        assert!(chip::LEAD + chip::PADDING_X * 2. <= chip::HEIGHT);
    }

    /// The toast's and the undo pill's measures (task-143, from F-018), at
    /// the values their modules drew with and the steps they came from.
    #[test]
    fn the_toast_and_the_pill_take_the_reference_values() {
        assert_eq!(toast::WIDTH, px(360.));
        assert_eq!(toast::WIDTH, menu::MIN_WIDTH * 2.);
        assert_eq!(
            (toast::PADDING_Y, toast::PADDING_START, toast::PADDING_END),
            (px(10.), px(13.), px(4.))
        );
        assert_eq!(toast::PADDING_Y, space::MD + space::HAIR);
        assert_eq!(toast::PADDING_START, space::LG + space::ROW_GAP);
        assert_eq!((toast::GAP, toast::DISC), (px(12.), px(28.)));
        assert_eq!(toast::DISC, ControlSize::Medium.height());
        assert_eq!((toast::STACK_GAP, toast::INSET), (px(8.), px(16.)));

        assert_eq!(
            (undo_pill::PADDING_X, undo_pill::MIN_HEIGHT),
            (px(14.), px(36.))
        );
        assert_eq!(undo_pill::PADDING_X, ControlSize::XLarge.padding());
        assert_eq!(
            undo_pill::MIN_HEIGHT,
            ControlSize::Medium.height() + space::XS * 2.
        );
        assert_eq!((undo_pill::LIFT, undo_pill::FLOOR), (px(10.), px(20.)));
    }

    /// The connection notice's measures (task-303, from F-029), which the
    /// card drew with the nearest steps of the scales until then: radius 12,
    /// title 13/20, detail 12/16. Its padding and gap were already these.
    #[test]
    fn the_notice_takes_the_reference_values() {
        assert_eq!(notice::RADIUS, px(18.));
        assert!(radius::DIALOG < notice::RADIUS && notice::RADIUS < radius::PILL);
        assert_eq!(notice::TITLE, (px(13.5), px(20.)));
        assert_eq!(notice::DETAIL, (px(12.5), px(17.)));
        assert_eq!(
            (notice::PADDING, notice::PADDING_START, notice::GAP),
            (px(10.), px(12.), px(10.))
        );
        assert_eq!(notice::PADDING, space::MD + space::HAIR);
        // Each line leaves room for its text, and the detail stays the
        // smaller voice.
        for (size, line) in [notice::TITLE, notice::DETAIL] {
            assert!((1.2..=1.6).contains(&(line / size)), "{size:?} on {line:?}");
        }
        assert!(notice::DETAIL.0 < notice::TITLE.0);
    }

    /// The first-run column's measures (task-303, from F-030), which the
    /// panel drew with the palette's 580 and the 16 of the spacing scale.
    #[test]
    fn the_first_run_column_takes_the_reference_values() {
        assert_eq!((first_run::WIDTH, first_run::GAP), (px(520.), px(20.)));
        assert!(first_run::WIDTH < crate::metrics::PALETTE_WIDTH);
        assert!(space::XL < first_run::GAP && first_run::GAP < space::XXL);
    }

    /// The skeletons' bars (TRC-42, PAN-60): shares of the column, the
    /// first the same in both, each one drawable.
    #[test]
    fn the_placeholder_bars_are_shares_of_the_column() {
        assert_eq!(loading::TRANSCRIPT_BARS, [0.38, 0.84, 0.66]);
        assert_eq!(loading::PENDING_BARS, [0.38, 0.82, 0.62]);
        for share in loading::TRANSCRIPT_BARS
            .iter()
            .chain(&loading::PENDING_BARS)
        {
            assert!(*share > 0. && *share <= 1., "{share}");
        }
        assert_eq!(loading::TRANSCRIPT_BARS[0], loading::PENDING_BARS[0]);
    }

    #[test]
    fn the_action_bar_keeps_the_reference_height() {
        // FEE-24: 36 px buttons padded by 5 make a 46 px bar. Ours: 38 px
        // buttons, the padding and the hairline edge on each side.
        let ours = ControlSize::XLarge.height() + (dock::PADDING + stroke::HAIRLINE) * 2.;
        assert_eq!(ours, px(36.) + px(5.) * 2.);
        assert_eq!(dock::PADDING + stroke::HAIRLINE, space::XS);
        assert_eq!((dock::DIVIDER, dock::DIVIDER_MARGIN), (px(18.), px(2.)));
    }
}
