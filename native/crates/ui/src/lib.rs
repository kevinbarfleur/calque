//! The application's design system: one token source and the controls built on it.
//!
//! Every colour, size, duration and curve a control uses comes from [`theme`],
//! [`tokens`], [`metrics`] or [`motion`]. A control never carries its own
//! literal, so a screen cannot drift from the system; the desktop crate's
//! `styling_sources` test holds every view to it.
//!
//! Every control also records its node in the [`automation`] tree, from the id
//! and label it requires at construction, so it can be found and driven.

pub mod activity_chip;
pub mod activity_row;
pub mod agent_line;
pub mod agents_chip;
pub mod alert;
pub mod attachment_chip;
pub mod attachment_group;
pub mod automation;
pub mod button;
pub mod chip;
pub mod chip_list;
pub mod composer_card;
pub mod composer_error;
pub mod day_line;
pub mod dialog;
pub mod disclosure;
pub mod file_rail;
pub mod files_chip;
pub mod floating;
pub mod focus;
pub mod fonts;
pub mod form;
#[cfg(feature = "gallery")]
pub mod gallery;
pub mod glyphs;
pub mod group_header;
pub mod icon;
pub mod image_viewer;
pub mod interaction;
pub mod keyboard;
pub mod list_row;
pub mod list_text;
pub mod loader;
pub mod loading;
pub mod markdown;
pub mod mention_text;
pub mod menu;
pub mod message_bubble;
pub mod metrics;
pub mod model_chip;
pub mod model_mark;
pub mod motion;
pub mod notice_row;
pub mod outgoing;
pub mod overlay;
pub mod pill;
pub mod plan;
pub mod popover;
pub mod question_card;
pub mod refusal;
pub mod request_card;
pub mod row_group;
pub mod segmented;
pub mod select;
pub mod separator;
pub mod session_row;
pub mod skeleton;
pub mod slash_list;
pub mod status_chip;
#[cfg(feature = "test-support")]
pub mod testkit;
pub mod text_field;
pub mod theme;
pub mod tile;
pub mod time;
pub mod toast;
pub mod toggle;
pub mod tokens;
pub mod tool_detail;
pub mod tooltip;
pub mod undo_pill;
pub mod virtual_list;
pub mod working_mark;

pub use activity_chip::{ActivityChip, ActivityList, QueuedEntry, RunningEntry};
pub use activity_row::{ActivityDetails, ActivityHeader, CallLine, CallState, EarlierLine};
pub use agent_line::{AgentLine, AgentLineState};
pub use agents_chip::{AgentEntry, AgentsChip, AgentsList};
pub use alert::{Alert, AlertButton, AlertHost, Alerts};
pub use attachment_chip::{AttachmentChip, AttachmentStrip, ChipKind};
pub use attachment_group::{AttachmentGroup, FileCard, ImageTile, TileSize};
pub use automation::Automation;
pub use button::{Button, ButtonVariant};
pub use chip::Chip;
pub use chip_list::ChipList;
pub use composer_card::{ComposerCard, ComposerCardState, ModelFit};
pub use composer_error::ComposerError;
pub use day_line::DayLine;
pub use dialog::{Dialog, DialogAction, Dismissal};
pub use disclosure::{Disclosure, DisclosureMark};
pub use file_rail::{FileRail, FileTile, MoreTile, TileBody, TileGlyph};
pub use files_chip::{FileEntry, FilesChip, FilesList};
pub use floating::{ActionBar, BarDivider, ComposerPlate, JumpToLatest};
pub use form::{ActionRow, ChoiceRow, InfoRow, LinkRow, NavRow};
pub use form::{ButtonRow, Code, FormSection, FormText, IconTile, PageTitle, PlainRow, SectionRow};
pub use form::{PreferenceRow, SelectRow, SwitchRow};
pub use glyphs::{CheckDisc, CountBadge, Dot, DotKind, EffortPie, stop_mark};
pub use group_header::GroupHeader;
pub use icon::{Face, Glyph, IconButton, IconButtonVariant, IconName, Symbol, icon};
pub use image_viewer::{ImageViewer, ViewerImage};
pub use interaction::Interaction;
pub use list_row::ListRow;
pub use list_text::{EmptyText, SectionLabel, StatusLine, StatusTone};
pub use loader::Loader;
pub use loading::LoadingRegion;
pub use mention_text::{MentionRun, MentionText};
pub use menu::{Menu, MenuItem};
pub use message_bubble::MessageBubble;
pub use model_chip::ModelChip;
pub use model_mark::ModelMark;
pub use notice_row::NoticeRow;
pub use outgoing::{OutgoingBubble, PendingNote};
pub use overlay::{Anchor, Dismiss, Placement, Side};
pub use pill::{Pill, ValuePill};
pub use popover::Popover;
pub use question_card::{
    AnswerFooter, AnswerReceipt, Answered, Choice, ChoiceOption, FieldPrompt, SendState,
};
pub use refusal::Refusal;
pub use request_card::{CardNote, CardStatus, CommandBox, RequestCard, RequestKind};
pub use row_group::{DetailRow, RowGroup};
pub use segmented::{Segment, Segmented};
pub use select::{Select, SelectOption};
pub use session_row::{SessionLine, SessionState};
pub use skeleton::{LoadingSurface, PlaceholderLines};
pub use slash_list::{SlashList, SlashListState, SlashRow};
pub use status_chip::StatusChip;
pub use text_field::{FieldSize, TextField};
pub use theme::{ActiveTheme, Colors, Scheme, Theme};
pub use theme::{Elevate, Elevation, Status};
pub use tile::{Tile, TileGrid};
pub use toast::{Toast, ToastKind, ToastStack};
pub use toggle::Toggle;
pub use tokens::ControlSize;
pub use tooltip::tooltip;
pub use undo_pill::{UndoPill, UndoPillHost};
pub use working_mark::WorkingMark;

use gpui_kit::App;

/// Registers the bundled fonts and installs the theme. Call once at startup,
/// after the toolkit's own initialization.
pub fn init(scheme: Scheme, cx: &mut App) {
    fonts::load(cx);
    Theme::set(scheme, cx);
}
