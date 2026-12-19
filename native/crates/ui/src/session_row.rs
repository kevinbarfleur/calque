//! A chat's row in the sidebar and the header of its group (ROW-01 to
//! ROW-05, ROW-19, ROW-46, LST-08).
//!
//! # Anatomy
//!
//! A chat's row is a [`ListRow`] laid out as the reference's session row
//! ([`ListRow::session`], [`metrics`]): 38 px high, two 16 px lines centred
//! in it, 14 px before the title (the disclosure column of a row that folds
//! others, kept when nothing folds so every title shares one edge), 8 px
//! after the content. The title is 13 on 16, semibold while unread. The
//! second line is the [`SessionLine`], 11 on 12, left to right:
//!
//! - the working mark, a 5 px dot ([`WorkingMark`] in its row place): green
//!   while the agent works, amber while it waits for the person, the danger
//!   hue while nothing confirms what it last did; no dot when it is idle;
//! - 5 px after it, the age, measured by the caller from the chat's last
//!   state change, hidden while the agent works (its dot says "now");
//! - 10 px after them, the activity text (what the agent does or last
//!   said), or else the branch after a 10 px branch glyph;
//! - on the copy of a chat in "Needs attention", no activity and no branch,
//!   and what it waits for at the line's end instead (ROW-17).
//!
//! A chat that needs the person takes the hue of its reason on its dot and
//! its caption ([`SessionLine::tint`], F-048).
//!
//! A group's header ([`GroupHeader`](crate::group_header::GroupHeader)) is
//! 32 px high, its 11 on 13 semibold label set 5 px above its bottom edge
//! (most of the air above it, so the label belongs to the rows under it) and
//! 14 px from its left edge, the titles' edge.
//!
//! A chat started by another (a sub-agent's) sits under it on one 28 px
//! line, its title alone ([`ListRow::sub_session`], ROW-09), indented 10 px
//! a level up to four levels ([`indent`]). A row that folds the chats under
//! it draws the one disclosure chevron in its lead, 2 px past its indent in
//! a 12 px column, level with its title ([`ListRow::session_fold`], ROW-11).
//!
//! # States
//!
//! The row is a [`ListRow`]: hover, press, selection, focus and unread are
//! its own. The status line's states are [`SessionState`]'s; which parts it
//! draws in each is [`SessionLine::parts`].
//!
//! # Automation
//!
//! The row's description is the state in words ([`SessionLine::description`],
//! "Working", "Needs approval"), and its value the age. The status line's
//! parts are nodes under the row's id: `<row>.mark` (the working mark),
//! `<row>.age` (labelled "Age", the age as its description, so a tree read
//! twice a minute apart reads the same), `<row>.activity`, `<row>.branch`
//! and `<row>.caption`, each labelled with its text. A header is a heading.
//!
//! # Tokens
//!
//! [`tokens::session_row`](crate::tokens::session_row).

use crate::automation::{Automation as _, Node, Role};
use crate::icon::{Glyph, IconName};
use crate::list_row::{ListRow, RowMetrics, RowType, tabular};
use crate::theme::{ActiveTheme as _, Status};
use crate::tokens::session_row;
use crate::working_mark::{Activity, Place, WorkingMark};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{
    AnyElement, App, FontWeight, IntoElement, ParentElement as _, Pixels, SharedString,
    Styled as _, div,
};

/// How a chat's row is laid out (ROW-01, ROW-02).
pub fn metrics() -> RowMetrics {
    RowMetrics {
        min_height: session_row::HEIGHT,
        padding_y: session_row::PADDING_Y,
        padding_left: session_row::LEAD,
        padding_right: session_row::TRAIL,
        gap: session_row::GAP,
        line_gap: gpui_kit::Pixels::ZERO,
        kind: RowType {
            title: session_row::TITLE,
            title_weight: FontWeight::NORMAL,
            second: session_row::STATUS,
        },
    }
}

/// How the row of a chat started by another is laid out (ROW-09): one
/// 28 px line, the title alone, with the parent row's lead, end and gap.
pub fn child_metrics() -> RowMetrics {
    RowMetrics {
        min_height: session_row::CHILD_HEIGHT,
        padding_y: (session_row::CHILD_HEIGHT - session_row::LINE) / 2.,
        ..metrics()
    }
}

/// How far the row of a chat `depth` levels under a top-level chat is
/// indented: 10 px a level, every level past the fourth at the fourth
/// (ROW-01, ROW-09), so a title starts 24, 34, 44, 54 then 64 px from the
/// list's edge.
pub fn indent(depth: usize) -> Pixels {
    session_row::INDENT * depth.min(session_row::INDENT_LEVELS) as f32
}

/// What the agent behind a chat does, as its row says it (ROW-46).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum SessionState {
    /// The agent takes a turn.
    Working,
    /// The agent waits for the person: an answer or an approval.
    Waiting,
    /// The chat worked or waited when the server last answered, and nothing
    /// confirms it since (ROW-44, "not connected").
    Offline,
    /// Nothing runs.
    Idle,
}

impl SessionState {
    /// The state in words, the row's description unless the caller says it
    /// more precisely.
    pub fn word(self) -> &'static str {
        match self {
            Self::Working => "Working",
            Self::Waiting => "Waiting for you",
            Self::Offline => "Not connected",
            Self::Idle => "Idle",
        }
    }

    /// The dot that says it, none when the chat is idle (ROW-05).
    pub fn mark(self) -> Option<Activity> {
        match self {
            Self::Working => Some(Activity::Working),
            Self::Waiting => Some(Activity::Waiting),
            Self::Offline => Some(Activity::Failed),
            Self::Idle => None,
        }
    }

    /// Whether the age shows: a working chat's age is always "now", which
    /// its dot already says (ROW-05).
    pub fn shows_age(self) -> bool {
        self != Self::Working
    }
}

/// The text after the dot and the age.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum LineText {
    /// What the agent does or last said.
    Activity(SharedString),
    /// The branch it works on, when nothing says what it does.
    Branch(SharedString),
}

/// What a status line draws ([`SessionLine::parts`]).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LineParts {
    pub mark: Option<Activity>,
    pub age: Option<SharedString>,
    pub text: Option<LineText>,
    /// What the chat waits for, at the line's end.
    pub caption: Option<SharedString>,
}

/// The second line of a chat's row; see the module documentation.
pub struct SessionLine {
    row: SharedString,
    state: SessionState,
    label: Option<SharedString>,
    age: Option<SharedString>,
    activity: Option<SharedString>,
    branch: Option<SharedString>,
    caption: Option<SharedString>,
    tint: Option<Status>,
}

/// A text that says something: not missing, not blank.
fn said(text: Option<SharedString>) -> Option<SharedString> {
    text.filter(|text| !text.trim().is_empty())
}

impl SessionLine {
    /// `row` is the row's automation id, under which the line's parts sit.
    pub fn new(row: impl Into<SharedString>, state: SessionState) -> Self {
        Self {
            row: row.into(),
            state,
            label: None,
            age: None,
            activity: None,
            branch: None,
            caption: None,
            tint: None,
        }
    }

    /// The state in more precise words than [`SessionState::word`], such as
    /// "Needs approval".
    pub fn label(mut self, label: impl Into<SharedString>) -> Self {
        self.label = Some(label.into());
        self
    }

    /// The age of the chat's last state change, such as "5m".
    pub fn age(mut self, age: Option<SharedString>) -> Self {
        self.age = age;
        self
    }

    /// What the agent does or last said.
    pub fn activity(mut self, activity: Option<SharedString>) -> Self {
        self.activity = activity;
        self
    }

    /// The branch the chat works on.
    pub fn branch(mut self, branch: Option<SharedString>) -> Self {
        self.branch = branch;
        self
    }

    /// What the chat waits for, at the end of the line, for its copy in
    /// "Needs attention": the line then names neither activity nor branch.
    pub fn caption(mut self, caption: Option<SharedString>) -> Self {
        self.caption = caption;
        self
    }

    /// The hue of the dot and the caption: the reason the chat needs the
    /// person, by kind (F-048, [`tokens::attention`](crate::tokens::attention)).
    /// The caption's node carries the hue's key ([`tint_key`]) as its value.
    pub fn tint(mut self, tint: Option<Status>) -> Self {
        self.tint = tint;
        self
    }

    /// The row's description: the state in words.
    pub fn description(&self) -> SharedString {
        self.label
            .clone()
            .unwrap_or_else(|| self.state.word().into())
    }

    /// What the line draws (ROW-04, ROW-05): the dot unless idle, the age
    /// unless working, then the activity, else the branch; on a copy in
    /// "Needs attention", the caption instead of either.
    pub fn parts(&self) -> LineParts {
        let caption = said(self.caption.clone());
        let text = if caption.is_some() {
            None
        } else {
            said(self.activity.clone())
                .map(LineText::Activity)
                .or_else(|| said(self.branch.clone()).map(LineText::Branch))
        };
        LineParts {
            mark: self.state.mark(),
            age: said(self.age.clone()).filter(|_| self.state.shows_age()),
            text,
            caption,
        }
    }

    fn part(&self, part: &str) -> SharedString {
        format!("{}.{part}", self.row).into()
    }

    fn into_element(self, cx: &App) -> AnyElement {
        let colors = cx.theme().colors;
        let parts = self.parts();
        let description = self.description();
        let mark = parts.mark.map(|activity| {
            WorkingMark::new(self.part("mark"), activity)
                .place(Place::Row)
                .hue(self.tint)
                .label(description.clone())
        });
        let age = parts.age.clone().map(|age| {
            div()
                .flex_none()
                .font_features(tabular())
                .text_color(colors.text_secondary)
                .child(age.clone())
                .automation(Node::new(self.part("age"), Role::Text, "Age").description(age))
        });
        let lead = (mark.is_some() || age.is_some()).then(|| {
            div()
                .flex_none()
                .max_w(session_row::AGE_MAX)
                .flex()
                .items_center()
                .gap(session_row::DOT_GAP)
                .children(mark)
                .children(age)
        });
        let text = parts.text.map(|text| match text {
            LineText::Activity(activity) => div()
                .flex_1()
                .min_w_0()
                .truncate()
                .child(activity.clone())
                .automation(Node::new(self.part("activity"), Role::Text, activity))
                .into_any_element(),
            LineText::Branch(branch) => div()
                .flex_1()
                .min_w_0()
                .flex()
                .items_center()
                .gap(session_row::BRANCH_GAP)
                .child(
                    Glyph::CONTROL
                        .at(session_row::BRANCH_GLYPH)
                        .icon(IconName::GitBranch, colors.text_tertiary),
                )
                .child(div().flex_1().min_w_0().truncate().child(branch.clone()))
                .automation(Node::new(self.part("branch"), Role::Text, branch))
                .into_any_element(),
        });
        let tint = self.tint;
        let caption = parts.caption.map(|caption| {
            let node = Node::new(self.part("caption"), Role::Text, caption.clone());
            div()
                .flex_none()
                .when_some(tint, |text, tint| text.text_color(colors.hue(tint).solid))
                .child(caption)
                .automation(match tint {
                    Some(tint) => node.value(tint_key(tint)),
                    None => node,
                })
        });
        div()
            .h(session_row::LINE)
            .min_w_0()
            .flex()
            .items_center()
            .gap(session_row::ITEM_GAP)
            .children(lead)
            .children(text)
            // The caption sits at the line's end, whatever comes before it.
            .when(caption.is_some(), |line| line.child(div().flex_1()))
            .children(caption)
            .into_any_element()
    }
}

/// The name of a status hue in the automation tree, the value of a tinted
/// caption: `waiting`, `progress`, `success` or `danger`.
pub fn tint_key(tint: Status) -> &'static str {
    match tint {
        Status::Waiting => "waiting",
        Status::Progress => "progress",
        Status::Success => "success",
        Status::Danger => "danger",
    }
}

impl ListRow {
    /// Makes the row a chat's row (see the module documentation): its
    /// layout, `line` as its second line, the state in words as its
    /// description and the age as its value.
    pub fn session(self, line: SessionLine, cx: &App) -> Self {
        let description = line.description();
        let age = line.parts().age;
        let row = self
            .metrics(metrics())
            .subtitle(description)
            .second_line(line.into_element(cx));
        match age {
            Some(age) => row.value(age),
            None => row,
        }
    }

    /// Makes a chat's row (built with [`Self::session`]) the row of a chat
    /// started by another, `depth` levels under a top-level chat (ROW-09):
    /// one 28 px line, its title alone, indented ([`indent`]). The state in
    /// words still describes it.
    pub fn sub_session(self, depth: usize) -> Self {
        self.metrics(child_metrics())
            .one_line()
            .indent(indent(depth))
    }

    /// The chevron of a chat's row that folds the chats under it (ROW-11):
    /// in the row's lead, 2 px past its indent, in a 12 px column as tall
    /// as the row, level with the title. Turned down when `expanded`.
    pub fn session_fold(self, expanded: bool) -> Self {
        self.disclosure(expanded)
            .disclosure_in_lead(session_row::DISCLOSURE_LEAD, session_row::DISCLOSURE)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use gpui_kit::px;

    fn line(state: SessionState) -> SessionLine {
        SessionLine::new("row", state)
            .age(Some("5m".into()))
            .activity(Some("bash cargo test".into()))
            .branch(Some("main".into()))
    }

    #[test]
    fn the_row_takes_the_reference_geometry() {
        // ROW-01, ROW-02: 38 high, two 16 px lines centred, 14 before the
        // title (2 + 12), 8 after, 7 between the text and the end cell.
        let metrics = metrics();
        assert_eq!(metrics.min_height, px(38.));
        assert_eq!(
            metrics.min_height,
            session_row::LINE * 2. + metrics.padding_y * 2.
        );
        assert_eq!(metrics.padding_left, px(14.));
        assert_eq!(metrics.padding_right, px(8.));
        assert_eq!(metrics.gap, px(7.));
        assert_eq!(metrics.line_gap, px(0.));
        assert_eq!(metrics.kind.title, (px(13.), px(16.)));
        assert_eq!(metrics.kind.second, (px(11.), px(12.)));
        // ROW-04, ROW-05: items 10 apart, the dot 5 before the age.
        assert_eq!(session_row::ITEM_GAP, px(10.));
        assert_eq!(session_row::DOT_GAP, px(5.));
        assert_eq!(session_row::BRANCH_GLYPH, px(10.));
        assert_eq!(Place::Row.diameter(), px(5.));
        // ROW-19, LST-08: the header is 32 high, its label 5 above its bottom
        // and on the titles' edge.
        assert_eq!(session_row::HEADER_HEIGHT, px(32.));
        assert_eq!(session_row::HEADER_BOTTOM, px(5.));
        assert_eq!(session_row::HEADER_TYPE, (px(11.), px(13.)));
    }

    #[test]
    fn a_sub_agent_row_takes_the_reference_geometry() {
        // ROW-09: one 28 px line, the 13 on 16 title centred in it, the
        // parent row's lead, end and gap.
        let child = child_metrics();
        assert_eq!(child.min_height, px(28.));
        assert_eq!(child.padding_y * 2. + session_row::LINE, px(28.));
        assert_eq!(child.padding_left, metrics().padding_left);
        assert_eq!(child.padding_right, px(8.));
        assert_eq!(child.kind, metrics().kind);
        // ROW-01: 10 px a level, up to four; deeper chats sit at the fourth.
        let titles: Vec<f32> = (0..7)
            .map(|depth| (session_row::LEAD + indent(depth)).as_f32())
            .collect();
        assert_eq!(titles, [14., 24., 34., 44., 54., 54., 54.]);
        // With the list's 10 px inset: 24, 34, 44, 54, 64 from its edge.
        // ROW-11: the chevron's column, 2 then 12, fills the lead.
        assert_eq!(
            session_row::DISCLOSURE_LEAD + session_row::DISCLOSURE,
            session_row::LEAD
        );
    }

    #[test]
    fn a_working_chat_shows_its_dot_and_no_age() {
        let parts = line(SessionState::Working).parts();
        assert_eq!(parts.mark, Some(Activity::Working));
        assert_eq!(parts.age, None);
        assert_eq!(
            parts.text,
            Some(LineText::Activity("bash cargo test".into()))
        );
    }

    #[test]
    fn a_waiting_or_offline_chat_shows_its_dot_and_its_age() {
        let parts = line(SessionState::Waiting).parts();
        assert_eq!(parts.mark, Some(Activity::Waiting));
        assert_eq!(parts.age.as_deref(), Some("5m"));
        let parts = line(SessionState::Offline).parts();
        assert_eq!(parts.mark, Some(Activity::Failed));
        assert_eq!(parts.age.as_deref(), Some("5m"));
    }

    #[test]
    fn an_idle_chat_shows_its_age_and_no_dot() {
        let parts = line(SessionState::Idle).parts();
        assert_eq!(parts.mark, None);
        assert_eq!(parts.age.as_deref(), Some("5m"));
    }

    #[test]
    fn the_branch_shows_only_when_nothing_says_what_the_agent_does() {
        let parts = line(SessionState::Idle).activity(None).parts();
        assert_eq!(parts.text, Some(LineText::Branch("main".into())));
        // A blank activity says nothing.
        let parts = line(SessionState::Idle).activity(Some("  ".into())).parts();
        assert_eq!(parts.text, Some(LineText::Branch("main".into())));
        // Without either, the line holds the dot and the age alone.
        let parts = line(SessionState::Idle).activity(None).branch(None).parts();
        assert_eq!(parts.text, None);
        assert_eq!(parts.age.as_deref(), Some("5m"));
        // Nothing at all: an empty line.
        let parts = SessionLine::new("row", SessionState::Idle).parts();
        assert_eq!(
            parts,
            LineParts {
                mark: None,
                age: None,
                text: None,
                caption: None
            }
        );
    }

    #[test]
    fn a_copy_in_needs_attention_says_what_it_waits_for_instead() {
        let parts = line(SessionState::Waiting)
            .caption(Some("Needs approval".into()))
            .parts();
        assert_eq!(parts.text, None);
        assert_eq!(parts.caption.as_deref(), Some("Needs approval"));
        assert_eq!(parts.age.as_deref(), Some("5m"));
    }

    #[test]
    fn the_description_is_the_state_in_words() {
        assert_eq!(line(SessionState::Working).description(), "Working");
        assert_eq!(line(SessionState::Idle).description(), "Idle");
        assert_eq!(line(SessionState::Offline).description(), "Not connected");
        assert_eq!(
            line(SessionState::Waiting)
                .label("Needs your answer")
                .description(),
            "Needs your answer"
        );
    }
}
