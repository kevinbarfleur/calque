//! The settings form: titled sections of rows on a rounded card, drawn the
//! same on every platform (PRM-42, PRM-49, SET-14 to SET-26).
//!
//! # Anatomy
//!
//! A [`FormSection`] is a column with 6 px between its parts: an optional
//! title (13/17, semibold, secondary ink, 4 px in from the sides), the card,
//! and an optional footer note (11/15, secondary ink). The card is a plate of
//! ink with a 10 px radius, so it reads on any ground. Between two rows lies
//! a hairline that starts 12 px in from the card's leading edge and runs to
//! its end (PRM-49). A section with no row, no title and no footer draws
//! nothing; a title without rows draws the title alone (SET-14).
//!
//! Every row is at least 38 px high, padded 6 px above and below and 12 px at
//! the sides, its parts 10 px apart (PRM-49). A title reads 13/17 in the
//! primary ink and a second line 12/16 in the secondary ink, 1 px under it
//! (SET-26). The family:
//!
//! | Row | Use | Trailing part | Role |
//! | --- | --- | --- | --- |
//! | [`ActionRow`] | a full-width action, such as "Reconnect" (SET-16) | a loader while busy | button |
//! | [`ActionRow::danger`] | an action that removes or ends something, its title in the danger ink | the same | button |
//! | [`NavRow`] | opens a sub-page (SET-17) | the value in tabular figures, then a 12 px chevron | row |
//! | [`InfoRow`] | a read-only label and value (SET-18), pressable to act on the value | the value, never cut | text, or row when pressable |
//! | [`ChoiceRow`] | one option of a list (SET-19) | a 13 px check on the chosen one | row, selected |
//! | [`LinkRow`] | opens a page or the help (SET-64) | a 12 px external-link glyph | link |
//! | [`SwitchRow`] | a setting that is on or off (SET-23) | the switch | switch |
//! | [`SelectRow`] | a setting with a few values (SET-20) | the select, `min(220, max(126, n x 7.5 + 46))` px wide for `n` characters of the longest option | select |
//! | [`PreferenceRow`] | a setting with any other control, such as a field | the control | the control's |
//! | [`ButtonRow`] | buttons at the row's end, such as Connect and Remove (SET-22) | the buttons, 8 px apart | none |
//! | [`PlainRow`] | custom content, such as a status or prose (SET-15) | none | none |
//!
//! A row can lead with an [`IconTile`]: a 22 px tile with radius 6 carrying a
//! 13 px glyph (SET-25). The reference's tiles are coloured; ours are
//! monochrome, the plate under the primary ink, because hue is kept for state
//! ([`crate::theme`]), and a tile cannot be built without its glyph (the
//! reference can draw an empty tile, 11-gaps "Better than the original").
//!
//! [`PageTitle`] heads a page (22/28, semibold, with an optional 26 px tile);
//! [`FormText`] carries prose, notes, inline errors and notices (13/18); and
//! [`Code`] a copyable command or fingerprint in the mono face (12/18), which
//! the pointer selects and copies (SET-26).
//!
//! # States
//!
//! | State | Look |
//! | --- | --- |
//! | Rest | no fill over the card |
//! | Hover, pressed | the hover and pressed washes over the row, timed as every control's, and rounded at the card's corners on its first and last rows; the reference swaps them at once (inventory README, "Better than the original" 1) |
//! | Focus visible | the focus ring drawn inside the row, so neither the card nor a scroller clips it (PRM-15), for keyboard focus only |
//! | Selected | a choice's check fades in |
//! | Disabled | the title, the leading part and the control at the disabled opacity, inert and skipped by Tab; the reason takes the second line at full ink, so it stays legible |
//! | Busy | the row rests and takes no click but keeps its tab stop; a loader takes the trailing slot once the loader's delay has passed |
//! | Invalid | the error takes the second line in the danger ink |
//! | Danger | an action's title in the danger ink |
//!
//! Every change fades on the system's timing; nothing moves, so reduced motion
//! changes nothing here.
//!
//! # A setting is one unit
//!
//! A preference row draws its label and its control as one setting. A press
//! anywhere on the label side flips a switch, opens a select's menu, or
//! focuses another control, as a form label does, and the pointer over the
//! label lights the switch. The control's node is the setting's: its label
//! is the setting's name and it carries the value (checked, or the chosen
//! option's title). The label side is the text node `<id>.label`, whose
//! description is the second line and which carries the row's disabled,
//! busy and invalid states.
//!
//! # Keys
//!
//! Tab reaches every live row and control; Enter and Space run a row. A
//! switch, a select and a field keep their own keys.
//!
//! # Automation
//!
//! A section is a list named by its label, its title the heading
//! `<id>.title` and its footer the text `<id>.footer`. A row records its role
//! (see the table), the title as its label, its value, its second line as its
//! description, the hovered, pressed, focused, focus-visible, selected,
//! disabled and busy states, and its command. A shown loader is
//! `<id>.loader`. The platform's accessibility layer hears a navigation row
//! as "title. subtitle. value" (SET-17) and a pressable info row as "label:
//! value" (SET-18).
//!
//! # Tokens
//!
//! Every measure is [`tokens::form`](crate::tokens::form).

mod parts;
mod preference;
mod row;
mod section;
#[cfg(test)]
mod tests;
mod text;
mod tile;

pub use crate::row_group::Place;
pub use parts::{ButtonRow, PlainRow};
pub use preference::{PreferenceRow, SelectRow, SwitchRow, current_option, select_width};
pub use row::{ActionRow, ChoiceRow, FormRow, InfoRow, LinkRow, NavRow, RowKind, kinds, spoken};
pub use section::{FormSection, SectionRow};
pub use text::{Code, FormText, PageTitle, TextStyle};
pub use tile::{IconTile, TileSize};

use crate::focus;
use crate::theme::Colors;
use crate::tokens::{self, form};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{
    AnyElement, ElementId, FontWeight, Hsla, IntoElement, ParentElement as _, SharedString, Styled,
    Window, div,
};

/// The box a row of a card draws in: its least height, padding and gap, and
/// the card's corners where the row meets them.
fn frame<E: Styled + IntoElement>(element: E, place: Place) -> E {
    let (top, bottom) = place.rounds();
    element
        .flex()
        .items_center()
        .justify_start()
        .gap(form::ROW_GAP)
        .min_h(form::ROW_HEIGHT)
        .px(form::ROW_PADDING_X)
        .py(form::ROW_PADDING_Y)
        .when(top, |element| element.rounded_t(form::RADIUS))
        .when(bottom, |element| element.rounded_b(form::RADIUS))
}

/// The focus ring drawn inside a row rather than around it: a row is as
/// wide as its card, where an outside ring would leave the card and meet
/// the scroller's edge (PRM-15: the ring is inset so nothing clips it). Its
/// outer edge follows the card's corners.
fn inner_ring(
    id: &ElementId,
    visible: bool,
    window: &mut Window,
    cx: &mut gpui_kit::App,
) -> impl IntoElement + use<> {
    let width = tokens::FOCUS_RING;
    div()
        .absolute()
        .top(width)
        .bottom(width)
        .left(width)
        .right(width)
        .child(focus::ring(id, visible, form::RADIUS - width, window, cx))
}

/// What a row says under its title.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct SecondLine {
    pub text: SharedString,
    pub kind: LineKind,
}

/// What a row's second line is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum LineKind {
    /// What the row is or holds, on one line (SET-17, SET-20).
    Subtitle,
    /// Why the row is disabled.
    Reason,
    /// What is wrong with the setting's value.
    Error,
}

impl LineKind {
    pub(crate) fn ink(self, colors: &Colors) -> Hsla {
        match self {
            Self::Subtitle | Self::Reason => colors.text_secondary,
            Self::Error => colors.danger,
        }
    }

    /// A subtitle keeps to one line; a reason or an error wraps, since a
    /// cut explanation explains nothing.
    pub(crate) fn wraps(self) -> bool {
        !matches!(self, Self::Subtitle)
    }
}

/// The second line a row shows: an error first, then the reason it is
/// disabled, then its subtitle. A disabled row shows why instead of what it
/// is, as a disabled menu entry does (PRM-25).
pub(crate) fn second_line(
    error: Option<&SharedString>,
    reason: Option<&SharedString>,
    subtitle: Option<&SharedString>,
) -> Option<SecondLine> {
    let (text, kind) = match (error, reason, subtitle) {
        (Some(error), _, _) => (error, LineKind::Error),
        (None, Some(reason), _) => (reason, LineKind::Reason),
        (None, None, Some(subtitle)) => (subtitle, LineKind::Subtitle),
        (None, None, None) => return None,
    };
    Some(SecondLine {
        text: text.clone(),
        kind,
    })
}

/// A row's text column: the title on one line, dimmed to `dim`, and the
/// second line under it at full ink.
fn text_column(
    title: SharedString,
    title_ink: Hsla,
    weight: FontWeight,
    dim: f32,
    second: Option<SecondLine>,
    colors: &Colors,
) -> AnyElement {
    let (title_size, title_line) = form::ROW_TITLE;
    let (detail_size, detail_line) = form::ROW_DETAIL;
    div()
        .flex_1()
        .min_w_0()
        .flex()
        .flex_col()
        .gap(form::LINE_GAP)
        .child(
            div()
                .text_size(title_size)
                .line_height(title_line)
                .font_weight(weight)
                .text_color(title_ink)
                .opacity(dim)
                .truncate()
                .child(title),
        )
        .when_some(second, |column, second| {
            column.child(
                div()
                    .text_size(detail_size)
                    .line_height(detail_line)
                    .text_color(second.kind.ink(colors))
                    .when(!second.kind.wraps(), |line| line.truncate())
                    .child(second.text),
            )
        })
        .into_any_element()
}
