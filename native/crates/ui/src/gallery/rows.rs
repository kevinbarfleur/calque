//! Gallery section: list rows, grouped rows and tiles.
//!
//! Every state of a sidebar row side by side (rest, hover, pressed,
//! selected, selected in a background window, focus visible, emphasized,
//! dimmed, disabled, busy), then the kinds of row (two lines, a content
//! list's file and commit, the two-line chat row), a chat's session rows
//! under their group's header in every state, a live row that folds the
//! rows under it, a live row whose actions show under the pointer, the text
//! parts of a list, grouped rows in their card, and tiles in every state.
//! Every part is an automation node `gallery.rows.<part>`.
//!
//! The live rows answer the pointer and the keyboard; the grouped rows and
//! tiles show their states through previews.

use crate::automation::{Automation as _, Node, Role};
use crate::fonts;
use crate::glyphs::{CountBadge, Dot, DotKind};
use crate::group_header::GroupHeader;
use crate::icon::{IconButton, IconName};
use crate::interaction::Interaction;
use crate::list_row::ListRow;
use crate::list_text::{EmptyText, SectionLabel, StatusLine, StatusTone};
use crate::row_group::{DetailRow, RowGroup};
use crate::session_row::{SessionLine, SessionState};
use crate::theme::ActiveTheme as _;
use crate::tile::{Tile, TileGrid};
use crate::tokens::{ControlSize, dot, space, text};
use crate::working_mark::{Activity, WorkingMark};
use gpui_kit::{
    App, AppContext as _, ClickEvent, Context, Div, Entity, FontWeight, IntoElement,
    ParentElement as _, Pixels, Render, Styled as _, Window, div, px,
};

/// The width of a column of rows, near the sidebar's. A gallery measure.
const COLUMN: Pixels = px(280.);
/// The width of the tile grid. A gallery measure.
const GRID: Pixels = px(720.);
/// The indent of a nested row. A gallery measure: the caller's in the app.
const NESTED: Pixels = px(22.);

pub struct RowsSection {
    expanded: bool,
    selected: usize,
    runs: usize,
}

impl RowsSection {
    pub fn new(cx: &mut App) -> Entity<Self> {
        cx.new(|_| Self {
            expanded: true,
            selected: 0,
            runs: 0,
        })
    }
}

fn caption(label: &'static str, cx: &App) -> Div {
    div()
        .text_size(text::SMALL.0)
        .line_height(text::SMALL.1)
        .font_weight(FontWeight::MEDIUM)
        .text_color(cx.theme().colors.text_tertiary)
        .child(label)
}

fn column(label: &'static str, cx: &App) -> Div {
    div()
        .w(COLUMN)
        .flex_none()
        .flex()
        .flex_col()
        .gap(space::ROW_GAP)
        .child(caption(label, cx))
}

fn state_row(key: &str, label: &'static str) -> ListRow {
    ListRow::new(format!("gallery.rows.state.{key}"), label)
        .icon(IconName::Folder)
        .count(12)
}

impl RowsSection {
    fn states(&self, cx: &App) -> Div {
        column("States", cx)
            .child(state_row("rest", "Rest"))
            .child(state_row("hover", "Hover").preview(Interaction::HOVERED))
            .child(state_row("pressed", "Pressed").preview(Interaction::PRESSED))
            .child(state_row("selected", "Selected").selected(true))
            .child(
                state_row("background", "Selected, background window")
                    .selected(true)
                    .preview_background(),
            )
            .child(state_row("focus", "Focus visible").preview_focus())
            .child(state_row("emphasized", "Emphasized").emphasized(true))
            .child(state_row("dimmed", "Dimmed, still clickable").dimmed(true))
            .child(state_row("disabled", "Disabled").disabled(true))
            .child(
                ListRow::new("gallery.rows.state.busy", "Busy")
                    .leading(WorkingMark::new(
                        "gallery.rows.state.busy.mark",
                        Activity::Working,
                    ))
                    .busy(true),
            )
    }

    fn kinds(&self, cx: &App) -> Div {
        let colors = cx.theme().colors;
        column("Kinds", cx)
            .child(
                ListRow::new("gallery.rows.kind.two_lines", "Fix the flaky build")
                    .subtitle("Waiting for you")
                    .indicator(DotKind::Waiting.color(&colors))
                    .trailing("5m"),
            )
            .child(
                ListRow::new("gallery.rows.kind.file", "list_row.rs")
                    .size(ControlSize::Large)
                    .icon(IconName::FileText)
                    .subtitle("12 KB"),
            )
            .child(
                ListRow::new(
                    "gallery.rows.kind.commit",
                    "Draw the hairlines between grouped rows and keep the tiles in reach of the keyboard",
                )
                .size(ControlSize::Large)
                .lines(2)
                .subtitle("Ada, 9:41 AM")
                .accessory(div().font_family(fonts::MONO).child("3f2a91c")),
            )
            .child(
                ListRow::new("gallery.rows.kind.chat", "Port the sidebar")
                    .size(ControlSize::XLarge)
                    .emphasized(true)
                    .busy(true)
                    .leading(WorkingMark::new(
                        "gallery.rows.kind.chat.mark",
                        Activity::Working,
                    ))
                    .subtitle("Reading shell.rs")
                    .second_line(
                        div()
                            .flex()
                            .items_center()
                            .gap(space::SM)
                            .child(Dot::new(DotKind::Working).size(dot::SMALL))
                            .child(div().truncate().child("Reading shell.rs")),
                    ),
            )
    }

    fn sessions(&self, cx: &App) -> Div {
        let row = |key: &str, title: &'static str, line: SessionLine| {
            ListRow::new(format!("gallery.rows.session.{key}"), title).session(line, cx)
        };
        let line = |key: &str, state: SessionState| {
            SessionLine::new(format!("gallery.rows.session.{key}"), state)
                .age(Some("7m".into()))
                .branch(Some("main".into()))
        };
        column("Session rows", cx)
            .gap(px(0.))
            .child(GroupHeader::new(
                "gallery.rows.session.attention",
                "Needs attention",
            ))
            .child(row(
                "waiting",
                "Ship the release",
                line("waiting", SessionState::Waiting)
                    .label("Needs your answer")
                    .caption(Some("Needs your answer".into())),
            ))
            .child(
                GroupHeader::new("gallery.rows.session.header", "atlas, main")
                    .fold(false, 0)
                    .preview(Interaction::HOVERED)
                    .action(
                        "gallery.rows.session.header.new",
                        "New chat in this project",
                        None,
                        |_, _, _| {},
                    ),
            )
            .child(
                row(
                    "working",
                    "Port the sidebar",
                    line("working", SessionState::Working)
                        .activity(Some("shell cargo test".into())),
                )
                .busy(true),
            )
            .child(row(
                "reply",
                "Split the cache work",
                line("reply", SessionState::Idle)
                    .activity(Some("Labels no longer overlap at street level".into())),
            ))
            .child(row(
                "idle",
                "Fix the build",
                line("idle", SessionState::Idle),
            ))
            .child(
                row(
                    "unread",
                    "Tile seams at zoom 14",
                    line("unread", SessionState::Idle),
                )
                .unread(true),
            )
            .child(row(
                "offline",
                "Rewrite the parser",
                line("offline", SessionState::Offline),
            ))
            .child(
                row(
                    "selected",
                    "Measure the hit rate",
                    line("selected", SessionState::Idle),
                )
                .selected(true),
            )
            .child(
                row("hover", "Hover", line("hover", SessionState::Idle))
                    .preview(Interaction::HOVERED),
            )
            .child(
                row("pressed", "Pressed", line("pressed", SessionState::Idle))
                    .preview(Interaction::PRESSED),
            )
            .child(row("focus", "Focus visible", line("focus", SessionState::Idle)).preview_focus())
            .child(row(
                "long",
                "A title far too long for the column, which ends in an ellipsis",
                line("long", SessionState::Idle).branch(None),
            ))
            // A collapsed group: its count and chevron after the label.
            .child(GroupHeader::new("gallery.rows.session.collapsed", "maps").fold(true, 12))
    }

    fn live(&self, cx: &mut Context<Self>) -> Div {
        let expanded = self.expanded;
        let this = cx.entity();
        let mut list = column("Live: fold, select, actions", cx).child(
            ListRow::new("gallery.rows.live.parent", "Workspace")
                .icon(IconName::Folder)
                .disclosure(expanded)
                .count(3)
                .on_toggle(move |open, _, cx| {
                    this.update(cx, |section, cx| {
                        section.expanded = open;
                        cx.notify();
                    })
                })
                .on_click(cx.listener(|section, _: &ClickEvent, _, cx| {
                    section.expanded = !section.expanded;
                    cx.notify();
                })),
        );
        if expanded {
            for (index, name) in ["Notes", "Drafts", "Archive"].into_iter().enumerate() {
                list = list.child(
                    ListRow::new(format!("gallery.rows.live.child.{index}"), name)
                        .indent(NESTED)
                        .icon(IconName::FileText)
                        .selected(self.selected == index)
                        .on_click(cx.listener(move |section, _: &ClickEvent, _, cx| {
                            section.selected = index;
                            cx.notify();
                        })),
                );
            }
        }
        list.child(
            ListRow::new("gallery.rows.live.actions", "Hover for actions")
                .trailing(format!("{} runs", self.runs))
                .actions(
                    IconButton::new("gallery.rows.live.actions.run", IconName::Play, "Run")
                        .size(ControlSize::Small)
                        .on_click(cx.listener(|section, _: &ClickEvent, _, cx| {
                            section.runs += 1;
                            cx.notify();
                        })),
                ),
        )
    }

    fn text_parts(&self, cx: &App) -> Div {
        column("Section label, empty text, status lines", cx)
            .child(
                SectionLabel::new("gallery.rows.text.section", "Machines")
                    .trailing(CountBadge::new(3)),
            )
            .child(EmptyText::new("gallery.rows.text.empty", "No chats yet"))
            .child(StatusLine::new(
                "gallery.rows.text.muted",
                "Fetching the remote default branch",
            ))
            .child(
                StatusLine::new("gallery.rows.text.danger", "Could not load changes")
                    .tone(StatusTone::Danger),
            )
    }

    fn groups(&self, cx: &App) -> Div {
        let row = |key: &str, label: &'static str| {
            DetailRow::new(format!("gallery.rows.group.{key}"), label)
        };
        column("Grouped rows", cx)
            .gap(space::XL)
            .child(
                RowGroup::new("gallery.rows.group", "People")
                    .titled()
                    // A row with an action is a control (a static one draws
                    // no fill): live, the resting and the selected rows
                    // answer the pointer.
                    .row(
                        DetailRow::new("gallery.rows.group.rest", "Port the sidebar")
                            .mark(Dot::new(DotKind::Working))
                            .caption("On it now, 5m")
                            .on_click(|_, _, _| {}),
                    )
                    .row(
                        row("hover", "Hover")
                            .caption("Also worked on it")
                            .preview(Interaction::HOVERED),
                    )
                    .row(row("pressed", "Pressed").preview(Interaction::PRESSED))
                    .row(
                        DetailRow::new("gallery.rows.group.selected", "Selected")
                            .selected(true)
                            .on_click(|_, _, _| {}),
                    )
                    .row(row("focus", "Focus visible").preview_focus())
                    .row(row("static", "Static").value("2h"))
                    .row(row("muted", "Nobody has picked this up").muted(true))
                    .row(row("busy", "Saving").busy(true))
                    .row(
                        row(
                            "note",
                            "A note clamped to two lines until it is opened, so a long \
                             report does not push the rest of the card out of view.",
                        )
                        .expanded(false)
                        .value("3d"),
                    ),
            )
            .child(
                RowGroup::new("gallery.rows.group.empty", "Subtasks")
                    .titled()
                    .empty("None"),
            )
    }

    fn tiles(&self, cx: &App) -> Div {
        let tile = |key: &str, title: &'static str| {
            Tile::new(format!("gallery.rows.tile.{key}"), title)
                .title(title)
                .status(Dot::new(DotKind::Working).size(dot::LARGE))
                .caption("2 of 5 active")
        };
        div()
            .w(GRID)
            .flex()
            .flex_col()
            .gap(space::SM)
            .child(caption("Tiles", cx))
            .child(
                TileGrid::new("gallery.rows.tiles", "Tiles")
                    .columns(4)
                    .tile(tile("rest", "Rest"))
                    .tile(tile("hover", "Hover").preview(Interaction::HOVERED))
                    .tile(tile("pressed", "Pressed").preview(Interaction::PRESSED))
                    .tile(tile("focus", "Focus visible").preview_focus())
                    .tile(tile("selected", "Selected").selected(true))
                    .tile(
                        tile("selected_hover", "Selected, hover")
                            .selected(true)
                            .preview(Interaction::HOVERED),
                    )
                    .tile(
                        tile("background", "Selected, background")
                            .selected(true)
                            .preview_background(),
                    )
                    .tile(tile("busy", "Busy").busy(true))
                    .tile(tile("disabled", "Disabled").disabled(true)),
            )
    }
}

impl Render for RowsSection {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        div()
            .flex()
            .flex_col()
            .gap(space::XXL)
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .gap(space::XXL)
                    .child(self.states(cx))
                    .child(self.kinds(cx))
                    .child(self.live(cx)),
            )
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .gap(space::XXL)
                    .child(self.text_parts(cx))
                    .child(self.groups(cx))
                    .child(self.sessions(cx)),
            )
            .child(self.tiles(cx))
            .automation(Node::new("gallery.rows", Role::Region, "Rows and tiles"))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testkit::{Harness, Options};
    use gpui_kit::TestAppContext;

    #[gpui_kit::test]
    fn the_section_shows_every_part_and_folds_its_live_row(cx: &mut TestAppContext) {
        let mut ui = Harness::mount(cx, Options::new(1400., 1600.), |_, cx| RowsSection::new(cx));
        let tree = ui.frame();
        tree.assert_no_conflicts();
        assert_eq!(tree.unlabeled().count(), 0);
        let section: Vec<&str> = tree
            .subtree("gallery.rows")
            .iter()
            .map(|node| node.id.as_ref())
            .collect();
        for id in [
            "gallery.rows.state.rest",
            "gallery.rows.state.busy",
            "gallery.rows.kind.commit",
            "gallery.rows.session.header",
            "gallery.rows.session.working.mark",
            "gallery.rows.session.waiting.caption",
            "gallery.rows.session.idle.branch",
            "gallery.rows.text.section",
            "gallery.rows.text.danger",
            "gallery.rows.group",
            "gallery.rows.group.empty.empty",
            "gallery.rows.tile.selected_hover",
            "gallery.rows.tiles",
        ] {
            assert!(section.contains(&id), "{id} sits in the section");
        }
        assert!(tree.expect("gallery.rows.state.selected").states.selected);
        assert!(tree.expect("gallery.rows.state.disabled").states.disabled);
        // The grouped rows that show a state are controls, which draw it.
        for key in ["rest", "hover", "pressed", "selected", "focus"] {
            let row = tree.expect(&format!("gallery.rows.group.{key}"));
            assert_eq!(row.role, crate::automation::Role::Row, "{key}");
        }
        assert!(tree.expect("gallery.rows.group.selected").states.selected);
        // The harness's window is in the background: the quieter selection.
        let colors = ui.read(|_, cx| cx.theme().colors);
        let wash = colors.wash(crate::list_row::selection(&colors, false));
        let fills: Vec<_> = ui
            .paint_within("gallery.rows.group.selected")
            .into_iter()
            .filter_map(|paint| paint.fill)
            .collect();
        assert!(
            fills
                .iter()
                .any(|fill| crate::testkit::same_color(*fill, wash, 0.001)),
            "the selected row draws no selection: {fills:?}"
        );
        assert!(tree.contains("gallery.rows.live.child.2"));

        // The chevron answers the pointer as every control does.
        ui.hover("gallery.rows.live.parent.disclosure");
        assert!(
            ui.find("gallery.rows.live.parent.disclosure")
                .states
                .hovered
        );
        // The chevron folds the children without selecting anything.
        ui.click("gallery.rows.live.parent.disclosure");
        let tree = ui.frame();
        assert!(!tree.expect("gallery.rows.live.parent").states.expanded);
        assert!(!tree.contains("gallery.rows.live.child.0"));
        ui.click("gallery.rows.live.parent");
        assert!(ui.find("gallery.rows.live.parent").states.expanded);
        ui.click("gallery.rows.live.child.1");
        assert!(ui.find("gallery.rows.live.child.1").states.selected);
    }
}
