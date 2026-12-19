//! Small marks drawn from fills and geometry rather than taken from the icon
//! set: status dots, the stop square, the selection disc, the effort pie and
//! the count badge.
//!
//! They are our own drawings of the reference's hand-drawn glyphs (ICO-17,
//! ICO-23, ICO-25, ICO-26, ICO-27): the same intent and metrics, built from
//! our tokens. Each is a mark, not a control: the row, tab or button around
//! it carries the automation node and the label, and says what the mark
//! means in words.
//!
//! Their sizes are tokens ([`crate::tokens::mark`]); the proportions of
//! their own drawings, which no other part shares, are named in their
//! modules.

pub mod badge;
pub mod check;
pub mod dot;
pub mod pie;
pub mod stop;

pub use badge::{CountBadge, count_text};
pub use check::CheckDisc;
pub use dot::{Dot, DotKind};
pub use pie::EffortPie;
pub use stop::stop_mark;
