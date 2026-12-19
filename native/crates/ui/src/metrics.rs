//! Layout measurements of whole surfaces: the window frame, the reading
//! column and the composer, the chat's floating parts and the palette.
//!
//! These are not steps of a scale, so they live apart from [`crate::tokens`],
//! but each still has one home: a view names the measurement, never the number.
//! Fractions are shares of the parent's width or height.

use crate::tokens::text;
use gpui_kit::{Pixels, Size, px, size};

/// The window as it first opens, and the smallest it may become.
pub const WINDOW_SIZE: Size<Pixels> = size(px(1320.), px(860.));
pub const WINDOW_MIN_SIZE: Size<Pixels> = size(px(760.), px(480.));
/// A chat's own window (F-072, SH-29) as it first opens: one pane, the
/// reading column with its gutters, at the main window's height; and the
/// smallest it may become, one pane at its minimum width.
pub const CHAT_WINDOW_SIZE: Size<Pixels> = size(px(840.), px(860.));
pub const CHAT_WINDOW_MIN_SIZE: Size<Pixels> = size(PANE_MIN, px(480.));
/// Height of the title bar: the panes' headers, the reference's 44 px band
/// that holds a title over a second line (PAN-02, owner question 03 Q7), as
/// high as the sidebar's header beside it. Each window button is as wide,
/// so it is square.
pub const TITLE_BAR: Pixels = px(44.);
/// A pane header's title and the line under it, "project, branch" (PAN-02:
/// 15/18 at weight 500 over 12/15).
pub const PANE_TITLE_TEXT: (Pixels, Pixels) = (px(15.), px(18.));
pub const PANE_PLACE_TEXT: (Pixels, Pixels) = (px(12.), px(15.));
/// Height of the sidebar's header, the reference's band (SH-12: 44 px); its
/// top part is the window's title bar.
pub const SIDEBAR_HEADER: Pixels = px(44.);
/// The sidebar's width at first launch, and the bounds of a resize: the
/// reference's ideal, minimum and maximum (SH-23).
pub const SIDEBAR_WIDTH: Pixels = px(320.);
pub const SIDEBAR_MIN: Pixels = px(300.);
pub const SIDEBAR_MAX: Pixels = px(480.);
/// The component gallery's list of sections, narrower than the sidebar.
pub const GALLERY_NAV: Pixels = px(220.);
/// Width of the strip that grabs a divider; the divider itself is a hairline.
pub const DIVIDER_GRIP: Pixels = px(7.);

/// The layout at every width (F-037, 01-gaps 4). The narrowest window whose
/// sidebar takes its column; below, it floats over the panes.
pub const SIDEBAR_DOCKS_FROM: Pixels = px(900.);
/// The narrowest a pane may be: the sidebar steps aside and the divider
/// stops rather than going under it.
pub const PANE_MIN: Pixels = px(360.);
/// The narrowest share of the panes' width the divider leaves either pane,
/// whatever the width.
pub const SPLIT_MIN_SHARE: f32 = 0.28;

/// Width of the reading column's content, and the gutter on each side of it.
pub const READING_WIDTH: Pixels = px(736.);
pub const READING_GUTTER: Pixels = px(16.);
/// The whole column, gutters included: the transcript and the composer share its axis.
pub const READING_COLUMN: Pixels = px(768.);
/// The body of a reply.
pub const READING_TEXT: (Pixels, Pixels) = text::READING;
/// The least height of a line of the transcript's tool activity.
pub const TRANSCRIPT_ROW: Pixels = px(26.);
/// How far past the view the transcript's list lays out and measures its
/// turns, above and below (F-099, TRC-37), so a scroll never shows a turn
/// that is not measured yet.
pub const TRANSCRIPT_OVERDRAW: Pixels = px(600.);
/// Earlier history (F-100, TRC-38): a page of earlier messages is asked for
/// once the view's top is within 96 px of the history's top, and asked for
/// again only after the view went more than 128 px from it.
pub const EARLIER_NEAR: Pixels = px(96.);
pub const EARLIER_REARM: Pixels = px(128.);
/// How far the transcript's top edge fades under the pane's header at most
/// (TRC-01's soft top edge), as the chat list's does under its strip.
pub const TRANSCRIPT_TOP_FADE: Pixels = px(20.);
/// The widest share of the column the person's message takes.
pub const BUBBLE_MAX_WIDTH: f32 = 0.78;
/// The box a long message's chevron stands in, after its text (TRC-17:
/// 16 px), 7 px from it (TRC-14).
pub const BUBBLE_CHEVRON_BOX: Pixels = px(16.);
pub const BUBBLE_CHEVRON_GAP: Pixels = px(7.);
/// A message's quoted reply (TRP-07): one line over the body, 6 px above
/// it, 8 px in from a 2 px rule, at 72% opacity.
pub const QUOTE_GAP: Pixels = px(6.);
pub const QUOTE_INSET: Pixels = px(8.);
pub const QUOTE_RULE: Pixels = px(2.);
pub const QUOTE_OPACITY: f32 = 0.72;
/// The line above the first row of a day (TRC-31, TRP-20): 2 px above
/// its text, 1 px under it, 18 px in from each side.
pub const DAY_LINE_TOP: Pixels = px(2.);
pub const DAY_LINE_BOTTOM: Pixels = px(1.);
pub const DAY_LINE_INSET: Pixels = px(18.);
/// The source over a message injected on the person's behalf (TRC-15):
/// 3 px above its bubble.
pub const SOURCE_GAP: Pixels = px(3.);
/// The note under a message on its way (TRC-16, TRP-05): one 12/16 line,
/// 3 px under its bubble, 6 px in from the column's edge, at most 82% of
/// the row (`crate::outgoing`).
pub const PENDING_NOTE_TEXT: (Pixels, Pixels) = text::SMALL;
pub const PENDING_NOTE_TOP: Pixels = px(3.);
pub const PENDING_NOTE_INSET: Pixels = px(6.);
pub const PENDING_NOTE_MAX_WIDTH: f32 = 0.82;
/// The widest share of a tool row its failure takes, so the call stays named.
pub const TOOL_FAILURE_MAX_WIDTH: f32 = 0.4;
/// The transcript's activity rows (`crate::activity_row`, F-091, F-092): a
/// header's least height (TRC-23: 28 px), the leading box every glyph of
/// the transcript is centred in, so chevrons, working marks and call icons
/// share one centre line (TRC-23, TRP-10: 18 px), and how far the rows of
/// an opened "Worked for" fold are indented (TRC-02: 16 px).
pub const ACTIVITY_ROW: Pixels = px(28.);
pub const ACTIVITY_LEAD: Pixels = px(18.);
pub const WORK_INDENT: Pixels = px(16.);
/// How far above the top of the composer's dock the jump to the latest
/// message floats, to its top: its 32 px and 16 px between it and the
/// dock (TRC-44: 16 px above the composer and its requests on desktop).
pub const JUMP_OFFSET: Pixels = px(48.);

/// The composer card: a rounded card whose text sits on the reading axis.
pub const COMPOSER_RADIUS: Pixels = px(24.);
pub const COMPOSER_TEXT: (Pixels, Pixels) = (px(15.), px(22.));
pub const COMPOSER_TEXT_INSET: Pixels = px(16.);
pub const COMPOSER_TEXT_TOP: Pixels = px(16.);
/// The tallest the text grows before it scrolls, and that height in lines.
pub const COMPOSER_TEXT_MAX: Pixels = px(132.);
pub const COMPOSER_TEXT_LINES: usize = 6;
/// The text of a message box that cannot take a message now, such as a
/// chat still loading: it still takes typing (CMP-05, F-084).
pub const COMPOSER_INERT_OPACITY: f32 = 0.6;
/// Between the text and the control row.
pub const COMPOSER_TOOLBAR_GAP: Pixels = px(12.);
/// The round controls of the control row, and the gap between them.
pub const COMPOSER_CONTROL: Pixels = px(28.);
pub const COMPOSER_CONTROL_GAP: Pixels = px(8.);
/// The control row's side inset: a glyph's edge lines up with the text.
pub const COMPOSER_TOOLBAR_INSET: Pixels = px(10.);
pub const COMPOSER_TOOLBAR_BOTTOM: Pixels = px(12.);
pub const COMPOSER_ACTIONS_ROW: Pixels = px(40.);
/// How far the control row's leading tools dissolve into the card at an
/// edge where more of them lie out of view (06-gaps, better than CMP-04).
/// Ours: wide enough to cover most of a 28 px control.
pub const COMPOSER_EDGE_FADE: Pixels = px(24.);
/// The error line in the control row (CMP-19): 12/18 at weight 500, at most
/// 220 px wide.
pub const COMPOSER_ERROR_TEXT: (Pixels, Pixels) = (px(12.), px(18.));
pub const COMPOSER_ERROR_WIDTH: Pixels = px(220.);
/// The card's height with one line of text: text top, a line, the gap, the row.
pub const COMPOSER_RESTING_HEIGHT: Pixels = px(90.);
/// The model and effort menus above the composer: wider than a menu's least
/// width ([`crate::tokens::menu::MIN_WIDTH`]), and capped below its height
/// cap ([`crate::tokens::menu::MAX_HEIGHT`]).
pub const COMPOSER_PICKER_WIDTH: Pixels = px(280.);
pub const COMPOSER_PICKER_MAX_HEIGHT: Pixels = px(320.);
/// The composer's dock, floating over the foot of the transcript (PAN-11,
/// CMP-01): the room above its first card (the card wrapper's 7 px), the
/// room under the composer (the dock's 13 px and the wrapper's 7 px), and
/// the share of its height over which it fades from clear to the pane's
/// ground (38 %).
pub const COMPOSER_DOCK_TOP: Pixels = px(7.);
pub const COMPOSER_DOCK_BOTTOM: Pixels = px(20.);
pub const COMPOSER_DOCK_FADE: f32 = 0.38;
/// The dock's height before it is first measured: the composer at rest
/// with the dock's room above and under it.
pub const COMPOSER_DOCK_RESTING: Pixels = px(117.);
/// The room between a pane's tool (its terminal or its changes) and the
/// top of the composer's dock under it (PAN-12: the composer's height plus
/// 12 px).
pub const COMPOSER_DOCK_TOOL_GAP: Pixels = px(12.);
/// The ring around a composer card that files are dragged over (ICO-37, the
/// reference's macOS ring on every platform): 1.5 px wide, 1.5 px outside
/// the card's edge.
pub const COMPOSER_DROP_RING: Pixels = px(1.5);
pub const COMPOSER_DROP_RING_GAP: Pixels = px(1.5);

/// The slash command list inside the composer card (CMP-23, F-087): rows
/// 40 high, 6 in from the card at the top and the sides, at most four and
/// a half rows tall so the half row says the list scrolls; a row rounded
/// 10, its text 10 in from its edge (16 from the card's, on the text's
/// axis), name and description 8 apart at 15/20; a pressed row at 60 %.
pub const SLASH_ROW: Pixels = px(40.);
pub const SLASH_INSET: Pixels = px(6.);
pub const SLASH_MAX_HEIGHT: Pixels = px(186.);
pub const SLASH_VISIBLE_ROWS: f32 = 4.5;
pub const SLASH_ROW_RADIUS: Pixels = px(10.);
pub const SLASH_ROW_PADDING_X: Pixels = px(10.);
pub const SLASH_ROW_GAP: Pixels = px(8.);
pub const SLASH_TEXT: (Pixels, Pixels) = (px(15.), px(20.));
pub const SLASH_PRESSED_OPACITY: f32 = 0.6;

/// A file reference in a sent message (CMP-39, F-088): underlined in the
/// text's own size and colour, at 55 % while pressed, as the reference's
/// mention button.
pub const MENTION_PRESSED_OPACITY: f32 = 0.55;

/// The attachment strip above the composer's text (CMP-27): 16 at the sides,
/// 8 above, chips 4 apart and wrapping.
pub const ATTACHMENT_STRIP_INSET: Pixels = px(16.);
pub const ATTACHMENT_STRIP_TOP: Pixels = px(8.);
pub const ATTACHMENT_STRIP_GAP: Pixels = px(4.);
/// An attachment chip: padded 2 by 7, its parts 4 apart, radius 7 for an
/// image and a pill for a file; a 34 by 26 thumbnail of radius 4; the marker
/// and the name at 12/18, the name at most 240 wide; an 18 px remove button
/// with an 11 px cross.
pub const ATTACHMENT_CHIP_PADDING_Y: Pixels = px(2.);
pub const ATTACHMENT_CHIP_PADDING_X: Pixels = px(7.);
pub const ATTACHMENT_CHIP_GAP: Pixels = px(4.);
pub const ATTACHMENT_IMAGE_RADIUS: Pixels = px(7.);
pub const ATTACHMENT_THUMB: (Pixels, Pixels) = (px(34.), px(26.));
pub const ATTACHMENT_THUMB_RADIUS: Pixels = px(4.);
pub const ATTACHMENT_TEXT: (Pixels, Pixels) = (px(12.), px(18.));
pub const ATTACHMENT_NAME_MAX: Pixels = px(240.);
pub const ATTACHMENT_REMOVE: Pixels = px(18.);
pub const ATTACHMENT_REMOVE_GLYPH: Pixels = px(11.);
/// A missing file's name, faded so the warning glyph before it reads first.
pub const ATTACHMENT_MISSING_OPACITY: f32 = 0.6;

/// Files sent with a message, or a tool's file outputs, in the transcript
/// (CMP-40, TRP-27, F-105). A group stands 2 above and below; its items are
/// 7 apart and wrap. An image alone is a tile of 260 by 180, each of several
/// 150 by 110, cropped to fill; radius 9 and a 1 px edge.
pub const ATTACHMENT_GROUP_PADDING_Y: Pixels = px(2.);
pub const ATTACHMENT_GROUP_GAP: Pixels = px(7.);
pub const ATTACHMENT_TILE_ONE: (Pixels, Pixels) = (px(260.), px(180.));
pub const ATTACHMENT_TILE_MANY: (Pixels, Pixels) = (px(150.), px(110.));
pub const ATTACHMENT_TILE_RADIUS: Pixels = px(9.);
pub const ATTACHMENT_TILE_EDGE: Pixels = px(1.);
/// A tile under the pointer, and pressed (PRM-70: instant).
pub const ATTACHMENT_TILE_HOVER_OPACITY: f32 = 0.92;
pub const ATTACHMENT_TILE_PRESSED_OPACITY: f32 = 0.85;
/// Any other file, as a card (SHR-14): at least 220 wide, padded 10 by 13,
/// its parts 10 apart, radius 9; an icon tile of 30, radius 7, with a 15 px
/// glyph; the name at 13/20 over its kind at 12/18.
pub const ATTACHMENT_CARD_MIN_WIDTH: Pixels = px(220.);
pub const ATTACHMENT_CARD_MAX_WIDTH: Pixels = px(360.);
pub const ATTACHMENT_CARD_PADDING: (Pixels, Pixels) = (px(10.), px(13.));
pub const ATTACHMENT_CARD_GAP: Pixels = px(10.);
pub const ATTACHMENT_CARD_RADIUS: Pixels = px(9.);
pub const ATTACHMENT_CARD_ICON: Pixels = px(30.);
pub const ATTACHMENT_CARD_ICON_RADIUS: Pixels = px(7.);
pub const ATTACHMENT_CARD_GLYPH: Pixels = px(15.);
pub const ATTACHMENT_CARD_NAME: (Pixels, Pixels) = (px(13.), px(20.));
pub const ATTACHMENT_CARD_KIND: (Pixels, Pixels) = (px(12.), px(18.));

/// The rail of files an opened group of tool calls touched (TRP-24, TRP-25,
/// TRP-26; F-103): tiles 8 apart, 3 above and 6 below, under a 12 px fade
/// at an edge with more beyond it. A tile is 84 by 92, radius 10, with a
/// hairline edge: a body padded 6 at the top and sides and 2 below, its
/// lines in the monospace face at 6.5/8.5 (the "N more" tile's names at
/// 8.5/11), fading out over its last 40 percent; then a footer padded 4, 7
/// and 5 over a hairline rule, its name at 10.5/13 semibold over its type
/// and counts at 9.5/12, 4 apart, the counts 3 apart. A placeholder is a
/// 16 px glyph; loading shows six bars 3 high, 4 apart, radius 1.5, of the
/// widths below.
pub const FILE_RAIL_GAP: Pixels = px(8.);
pub const FILE_RAIL_PADDING: (Pixels, Pixels) = (px(3.), px(6.));
pub const FILE_RAIL_FADE: Pixels = px(12.);
pub const FILE_TILE: (Pixels, Pixels) = (px(84.), px(92.));
pub const FILE_TILE_RADIUS: Pixels = px(10.);
/// Top, sides, bottom.
pub const FILE_TILE_BODY_PADDING: (Pixels, Pixels, Pixels) = (px(6.), px(6.), px(2.));
pub const FILE_TILE_BODY_GAP: Pixels = px(1.);
pub const FILE_TILE_BODY_TEXT: (Pixels, Pixels) = (px(6.5), px(8.5));
pub const FILE_TILE_MORE_TEXT: (Pixels, Pixels) = (px(8.5), px(11.));
/// Where the body's fade starts, as a share of its height.
pub const FILE_TILE_BODY_FADE: f32 = 0.6;
/// Top, sides, bottom.
pub const FILE_TILE_FOOTER_PADDING: (Pixels, Pixels, Pixels) = (px(4.), px(7.), px(5.));
pub const FILE_TILE_FOOTER_GAP: Pixels = px(1.);
pub const FILE_TILE_NAME: (Pixels, Pixels) = (px(10.5), px(13.));
pub const FILE_TILE_META: (Pixels, Pixels) = (px(9.5), px(12.));
pub const FILE_TILE_META_GAP: Pixels = px(4.);
pub const FILE_TILE_COUNTS_GAP: Pixels = px(3.);
pub const FILE_TILE_GLYPH: Pixels = px(16.);
pub const FILE_TILE_BAR: Pixels = px(3.);
pub const FILE_TILE_BAR_GAP: Pixels = px(4.);
pub const FILE_TILE_BAR_RADIUS: Pixels = px(1.5);
pub const FILE_TILE_BARS: [f32; 6] = [0.72, 0.9, 0.58, 0.82, 0.44, 0.66];

/// The image viewer (SHR-22, F-104): the image is contained in the window
/// less 64 at the sides, for the paging buttons, and 64 above and below, for
/// the counter and the close button; the buttons stand 16 from the window's
/// edges. The counter is a capsule padded 4 by 12, 12/18.
pub const VIEWER_INSET: (Pixels, Pixels) = (px(64.), px(64.));
pub const VIEWER_EDGE: Pixels = px(16.);
pub const VIEWER_COUNTER_PADDING: (Pixels, Pixels) = (px(4.), px(12.));
pub const VIEWER_COUNTER_TEXT: (Pixels, Pixels) = (px(12.), px(18.));
/// The message of an image that cannot be shown: at most 340 wide (SHR-21).
pub const VIEWER_MESSAGE_WIDTH: Pixels = px(340.);

/// The new-chat pane (PAN-34): the gap of its centred stack, the share of
/// the window's height the stack is lifted by, so the composer sits above
/// the optical centre (`margin-top: -12vh`), and the message box's least
/// height, three lines of the composer's text, and those lines.
pub const NEW_CHAT_GAP: Pixels = px(13.);
pub const NEW_CHAT_LIFT: f32 = 0.12;
pub const NEW_CHAT_TEXT_MIN: Pixels = px(66.);
pub const NEW_CHAT_TEXT_LINES: usize = 3;

/// The centred stage of a chat that starts or opens (PAN-64): its side
/// padding and the gap of its content (PendingChatState: 32 and 13), and
/// the status line of a pending chat, 15/23 (PAN-60, PAN-61).
pub const STAGE_SIDE: Pixels = px(32.);
pub const STAGE_GAP: Pixels = px(13.);
pub const STAGE_STATUS_TEXT: (Pixels, Pixels) = (px(15.), px(23.));

/// The card of a chat starting in a worktree made for it (PAN-62, PAN-63):
/// at most 480 wide, and Git's log under a failure, 13/20, at most 220 tall
/// before it scrolls.
pub const WORKTREE_CARD_WIDTH: Pixels = px(480.);
pub const WORKTREE_LOG_MAX_HEIGHT: Pixels = px(220.);
pub const WORKTREE_LOG_TEXT: (Pixels, Pixels) = (px(13.), px(20.));

/// The command palette: its width, the height of its field, and the share of
/// the window above it and across it.
pub const PALETTE_WIDTH: Pixels = px(580.);
pub const PALETTE_FIELD: Pixels = px(44.);
pub const PALETTE_TOP: f32 = 0.12;
pub const PALETTE_MAX_WIDTH: f32 = 0.9;

/// The chat info popover under a pane's title (F-073, PAN-65): wide enough
/// for a label and a value of 36 characters side by side, under the
/// reference card's 440 px cap off phones.
pub const CHAT_INFO_WIDTH: Pixels = px(400.);

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_column_holds_the_reading_width_and_both_gutters() {
        assert_eq!(READING_COLUMN, READING_WIDTH + READING_GUTTER * 2.);
    }

    #[test]
    fn the_resting_composer_is_its_parts() {
        assert_eq!(
            COMPOSER_RESTING_HEIGHT,
            COMPOSER_TEXT_TOP + COMPOSER_TEXT.1 + COMPOSER_TOOLBAR_GAP + COMPOSER_ACTIONS_ROW
        );
        assert_eq!(
            COMPOSER_TEXT_MAX,
            COMPOSER_TEXT.1 * COMPOSER_TEXT_LINES as f32
        );
        // A glyph centred in a control lines up with the text's inset.
        assert_eq!(
            COMPOSER_TOOLBAR_INSET,
            COMPOSER_TEXT_INSET - (COMPOSER_CONTROL - crate::tokens::glyph::LG) / 2.
        );
    }

    #[test]
    fn the_slash_list_shows_four_rows_and_a_half_on_the_text_axis() {
        assert_eq!(
            SLASH_MAX_HEIGHT,
            SLASH_ROW * SLASH_VISIBLE_ROWS + SLASH_INSET
        );
        assert_eq!(SLASH_INSET + SLASH_ROW_PADDING_X, COMPOSER_TEXT_INSET);
    }

    #[test]
    fn a_new_chat_keeps_three_lines_of_the_composer_text() {
        assert_eq!(
            NEW_CHAT_TEXT_MIN,
            COMPOSER_TEXT.1 * NEW_CHAT_TEXT_LINES as f32
        );
    }

    #[test]
    fn the_resting_dock_is_the_composer_with_its_room() {
        assert_eq!(
            COMPOSER_DOCK_RESTING,
            COMPOSER_DOCK_TOP + COMPOSER_RESTING_HEIGHT + COMPOSER_DOCK_BOTTOM
        );
    }

    #[test]
    fn the_window_bounds_hold() {
        assert!(WINDOW_MIN_SIZE.width < WINDOW_SIZE.width);
        assert!(WINDOW_MIN_SIZE.height < WINDOW_SIZE.height);
        assert!(SIDEBAR_MIN < SIDEBAR_WIDTH && SIDEBAR_WIDTH < SIDEBAR_MAX);
        // The column fits beside the widest sidebar in a window at its default size.
        assert!(SIDEBAR_MAX + READING_COLUMN < WINDOW_SIZE.width);
        // A chat's own window opens with room for the whole reading column.
        assert!(CHAT_WINDOW_MIN_SIZE.width < READING_COLUMN);
        assert!(READING_COLUMN < CHAT_WINDOW_SIZE.width);
        assert!(CHAT_WINDOW_MIN_SIZE.height < CHAT_WINDOW_SIZE.height);
    }
}
