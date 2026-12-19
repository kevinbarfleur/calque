//! The pages that take the viewport's place: the project overview and the
//! library's styles (`docs/screens.md`, "Project overview").
//!
//! # Overview
//!
//! The project's front page, without a dock:
//!
//! - the project's name (`/api/project`), then a line of what the service
//!   serves: the zones' folders, places and studies it lists, the game's
//!   Godot version and the repository's branch;
//! - a card per study, in a grid that keeps each card at least
//!   [`CARD_MIN`] wide: the first image of its latest run, its title, its
//!   runs, when it last ran, and its render state ("Render 3 changes
//!   behind" in the waiting hue, "Up to date" in the success hue). A click
//!   opens the study (`tree.open`). Zones and places have no picture served
//!   yet, so they have no card;
//! - a right column of real data only: "Waiting for you", the studies whose
//!   scene has moved on since their latest render, and "Today", the feed's
//!   entries of the day.
//!
//! The agents at work, deliverables, blind pairs and the filters by kind of
//! place are in the design; the core serves none of them yet.
//!
//! # Styles
//!
//! The styles `/api/styles` lists, each with its base and the reason it
//! was made.

use super::Shell;
use super::content::{self, counted};
use crate::commands::{Command, Invocation};
use crate::library::{Content, ImageKey, Load};
use crate::metrics::{CARD_MIN, CARD_PICTURE, FEED_TIME, OVERVIEW_MAX, RIGHT_PANEL};
use crate::navigation::{Item, slug};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use service::model::Vignette;
use std::sync::Arc;
use ui::automation::{Node, Role};
use ui::interaction::{TrackInteraction as _, tracker};
use ui::tokens::{radius, space, stroke, text};
use ui::{
    ActiveTheme as _, Automation as _, DetailRow, Glyph, IconName, RowGroup, SectionLabel, Status,
};

/// The automation ids of the overview's parts.
pub const OVERVIEW: &str = "overview";
pub const CARDS: &str = "overview.cards";

/// The picture of a study's card: the first image of its latest run.
fn picture_key(vignette: &Vignette) -> Option<ImageKey> {
    let latest = vignette.latest.as_ref()?;
    let file = latest.images.first()?;
    Some(ImageKey::new(&vignette.name, &latest.run, file))
}

/// The pictures the overview shows.
pub(super) fn pictures(content: &Content) -> Vec<ImageKey> {
    content
        .vignettes
        .ready()
        .map(|vignettes| vignettes.iter().filter_map(picture_key).collect())
        .unwrap_or_default()
}

/// Godot's version as people say it: "4.8.stable" is "4.8", while a
/// release that is not stable keeps its status, "4.9.beta2".
fn godot_version(version: &str) -> &str {
    version.strip_suffix(".stable").unwrap_or(version)
}

/// How many cards of at least [`CARD_MIN`] fit in `width`.
fn columns(width: Pixels, gap: Pixels) -> usize {
    (((width + gap) / (CARD_MIN + gap)).floor() as usize).max(1)
}

/// A study's render state, as its card and the waiting list say it.
fn render_line(vignette: &Vignette) -> Option<(Status, String)> {
    let state = vignette.render_state.as_ref()?;
    Some(match (super::board::render_fact(state), state.behind) {
        (None, _) => (Status::Success, "Up to date".to_string()),
        (Some(_), Some(behind)) => (
            Status::Waiting,
            format!(
                "Render {} behind",
                counted(behind as usize, "change", "changes")
            ),
        ),
        (Some(_), None) => (Status::Waiting, "Render of an unknown revision".to_string()),
    })
}

impl Shell {
    /// The project overview.
    pub(super) fn overview_page(
        &self,
        content: &Content,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let colors = cx.theme().colors;
        div()
            .flex_1()
            .min_h_0()
            .flex()
            .child(self.overview_main(content, window, cx))
            .child(
                div()
                    .id("overview.aside")
                    .flex_none()
                    .w(RIGHT_PANEL)
                    .h_full()
                    .flex()
                    .flex_col()
                    .gap(space::XL)
                    .px(space::XL)
                    .py(space::XL)
                    .overflow_y_scroll()
                    .border_l_1()
                    .border_color(colors.hairline())
                    .bg(colors.sidebar_tint)
                    .child(self.waiting_for_you(content, cx))
                    .child(self.today(content, cx))
                    .automation(Node::new("overview.aside", Role::Region, "What waits")),
            )
            .automation(Node::new(OVERVIEW, Role::Region, "Project overview"))
            .into_any_element()
    }

    /// The title, the served counts and the cards.
    fn overview_main(
        &self,
        content: &Content,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let colors = cx.theme().colors;
        let mut facts = Vec::new();
        let zones = super::tree::zones(content).len();
        let places = super::tree::places(content).len();
        if zones > 0 {
            facts.push(counted(zones, "zone", "zones"));
        }
        if places > 0 {
            facts.push(counted(places, "place", "places"));
        }
        if let Some(vignettes) = content.vignettes.ready() {
            facts.push(counted(vignettes.len(), "study", "studies"));
        }
        if let Some(version) = content
            .engine
            .ready()
            .and_then(|engine| engine.version.clone())
        {
            facts.push(format!("Godot {}", godot_version(&version)));
        }
        if let Some(branch) = content
            .project
            .ready()
            .and_then(|project| project.branch.clone())
        {
            facts.push(format!("branch {branch}"));
        }
        let facts = facts.join(" · ");
        let title = super::sidebar_header::brand_name(cx);
        let title = if content.project.ready().is_some() {
            title
        } else {
            "Project overview".to_string()
        };
        let width = (self.detail_width() - RIGHT_PANEL - stroke::HAIRLINE - space::XXL * 2.)
            .min(OVERVIEW_MAX);
        let body: AnyElement = match content::waiting_on(content, &content.vignettes) {
            Some(waiting) => self.detail_waiting(
                "overview.cards",
                &waiting,
                "Reading the studies",
                content,
                cx,
            ),
            None => self.cards(content, width, window, cx),
        };
        div()
            .id("overview.main")
            .flex_1()
            .min_w_0()
            .h_full()
            .overflow_y_scroll()
            .child(
                div()
                    .w_full()
                    .max_w(OVERVIEW_MAX + space::XXL * 2.)
                    .px(space::XXL)
                    .py(space::XXL)
                    .flex()
                    .flex_col()
                    .gap(space::XL)
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap(space::XS)
                            .child(
                                div()
                                    .text_size(text::HEADLINE.0)
                                    .line_height(text::HEADLINE.1)
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .text_color(colors.text)
                                    .child(title.clone())
                                    .automation(Node::new("overview.title", Role::Heading, title)),
                            )
                            .child(
                                div()
                                    .text_color(colors.text_secondary)
                                    .child(facts.clone())
                                    .automation(Node::new("overview.facts", Role::Text, facts)),
                            ),
                    )
                    .child(body),
            )
            .into_any_element()
    }

    /// The studies' cards, in rows.
    fn cards(
        &self,
        content: &Content,
        width: Pixels,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let vignettes = content.vignettes.ready().cloned().unwrap_or_default();
        if vignettes.is_empty() {
            let colors = cx.theme().colors;
            let said = "The service lists no study yet.";
            return div()
                .text_color(colors.text_secondary)
                .child(said)
                .automation(Node::new("overview.cards.empty", Role::Status, said))
                .into_any_element();
        }
        let gap = space::XL;
        let count = columns(width, gap);
        let mut rows = Vec::new();
        for chunk in vignettes.chunks(count) {
            let mut cards: Vec<AnyElement> = chunk
                .iter()
                .map(|vignette| self.card(vignette, content, window, cx))
                .collect();
            // The last row keeps the others' columns.
            while cards.len() < count {
                cards.push(div().flex_1().min_w_0().into_any_element());
            }
            rows.push(div().flex().gap(gap).children(cards));
        }
        div()
            .flex()
            .flex_col()
            .gap(gap)
            .children(rows)
            .automation(Node::new(CARDS, Role::List, "Studies"))
            .into_any_element()
    }

    /// A study's card.
    fn card(
        &self,
        vignette: &Vignette,
        content: &Content,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let colors = cx.theme().colors;
        let item = Item::Study(vignette.name.clone());
        let id: SharedString = format!("overview.card.{}", item.slug()).into();
        let element = ElementId::Name(id.clone());
        let pointer = tracker(&element, window, cx);
        let interaction = *pointer.read(cx);
        let picture = picture_key(vignette).and_then(|key| content.image(&key).cloned());
        let picture: AnyElement = match picture {
            Some(Load::Ready(image)) => img(image)
                .size_full()
                .object_fit(ObjectFit::Cover)
                .into_any_element(),
            Some(Load::Failed(_)) | None if vignette.latest.is_none() => div()
                .size_full()
                .flex()
                .items_center()
                .justify_center()
                .text_color(colors.text_tertiary)
                .child("No run yet")
                .into_any_element(),
            Some(Load::Failed(_)) => div()
                .size_full()
                .flex()
                .items_center()
                .justify_center()
                .child(Glyph::ROW.icon(IconName::ImageOff, colors.text_tertiary))
                .into_any_element(),
            _ => div().size_full().into_any_element(),
        };
        let title = super::tree::study_title(vignette).to_string();
        let kind = format!("Study · {}", counted(vignette.runs.len(), "run", "runs"));
        let latest = vignette
            .latest
            .as_ref()
            .and_then(|latest| content::run_moment(&latest.run, latest.t.as_deref(), cx))
            .map(|moment| format!("Latest run {moment}"));
        let state = render_line(vignette);
        let said = state
            .as_ref()
            .map(|(_, said)| said.clone())
            .unwrap_or_else(|| "A recipe: no render state".to_string());
        let key = item.key();
        let line = |value: String, ink: Hsla| {
            div()
                .min_w_0()
                .truncate()
                .text_size(text::SMALL.0)
                .line_height(text::SMALL.1)
                .text_color(ink)
                .child(value)
        };
        div()
            .id(element)
            .flex_1()
            .min_w_0()
            .flex()
            .flex_col()
            .overflow_hidden()
            .rounded(radius::CARD)
            .border_1()
            .border_color(colors.hairline())
            .bg(colors.raised)
            .cursor_pointer()
            .track_interaction(&pointer)
            .when(interaction.hovered, |card| {
                card.border_color(colors.wash(colors.state.plate_pressed))
            })
            .on_click(cx.listener(move |this, _, window, cx| {
                let open = Invocation::new(Command::TreeOpen).text("item", key.clone());
                if this.run(open, window, cx).is_ok() {
                    this.focus_board = true;
                }
            }))
            .child(
                div()
                    .h(CARD_PICTURE)
                    .w_full()
                    .flex_none()
                    .overflow_hidden()
                    .bg(colors.placeholder())
                    .child(picture),
            )
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(space::XS)
                    .px(space::LG)
                    .py(space::LG)
                    .child(
                        div()
                            .min_w_0()
                            .truncate()
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(colors.text)
                            .child(title.clone()),
                    )
                    .child(line(kind, colors.text_tertiary))
                    .children(latest.map(|latest| line(latest, colors.text_secondary)))
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(space::SM)
                            .children(
                                state
                                    .as_ref()
                                    .map(|(hue, _)| super::status_bar::dot(colors.hue(*hue).solid)),
                            )
                            .child(line(said.clone(), colors.text_secondary)),
                    ),
            )
            .automation(
                Node::new(id, Role::Button, title)
                    .value(said)
                    .hovered(interaction.hovered)
                    .pressed(interaction.is_pressed())
                    .command(Command::TreeOpen.id()),
            )
            .into_any_element()
    }

    /// The studies whose scene has moved on since their latest render.
    fn waiting_for_you(&self, content: &Content, cx: &mut Context<Self>) -> AnyElement {
        let colors = cx.theme().colors;
        let mut rows: Vec<AnyElement> = Vec::new();
        for vignette in content
            .vignettes
            .ready()
            .map(|v| v.to_vec())
            .unwrap_or_default()
        {
            let Some((Status::Waiting, said)) = render_line(&vignette) else {
                continue;
            };
            let id = format!("overview.waiting.{}", slug(&vignette.name));
            rows.push(
                div()
                    .flex()
                    .items_center()
                    .gap(space::SM)
                    .child(super::status_bar::dot(colors.hue(Status::Waiting).solid))
                    .child(div().flex_none().child(said.clone()))
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .truncate()
                            .text_right()
                            .text_color(colors.text_secondary)
                            .child(super::tree::study_title(&vignette).to_string()),
                    )
                    .automation(
                        Node::new(id, Role::Text, said)
                            .value(super::tree::study_title(&vignette).to_string()),
                    )
                    .into_any_element(),
            );
        }
        if rows.is_empty() {
            rows.push(
                div()
                    .text_color(colors.text_secondary)
                    .child("Nothing waits: every render is up to date.")
                    .into_any_element(),
            );
        }
        div()
            .flex()
            .flex_col()
            .gap(space::MD)
            .child(SectionLabel::new(
                "overview.waiting.title",
                "Waiting for you",
            ))
            .children(rows)
            .automation(Node::new("overview.waiting", Role::List, "Waiting for you"))
            .into_any_element()
    }

    /// The entries of the feed's latest day, newest first, under that day's
    /// name as the feed heads it: "Today" while something happened today,
    /// else "Yesterday" or its date.
    fn today(&self, content: &Content, cx: &mut Context<Self>) -> AnyElement {
        let colors = cx.theme().colors;
        let heading: SharedString =
            content::day(content.feed.last().and_then(|entry| entry.t.as_deref()), cx)
                .unwrap_or_else(|| "Today".into());
        let today = content
            .feed
            .last()
            .and_then(|entry| entry.t.as_deref())
            .and_then(|t| t.get(..10));
        let mut rows: Vec<AnyElement> = Vec::new();
        for entry in content.feed.iter().rev() {
            let Some(day) = entry.t.as_deref().and_then(|t| t.get(..10)) else {
                continue;
            };
            if Some(day) != today {
                break;
            }
            // The clock as the feed writes it, so both read alike.
            let time = content::clock(entry.t.as_deref(), cx).unwrap_or_default();
            let said = super::activity::brief(entry, content);
            rows.push(
                div()
                    .flex()
                    .gap(space::MD)
                    .text_size(text::SMALL.0)
                    .line_height(text::SMALL.1)
                    .child(
                        div()
                            .flex_none()
                            .w(FEED_TIME)
                            .font_family(ui::fonts::MONO)
                            .text_color(colors.text_tertiary)
                            .child(time),
                    )
                    .child(div().flex_1().min_w_0().truncate().child(said.clone()))
                    .automation(Node::new(
                        format!("overview.today.{}", entry.n),
                        Role::Text,
                        said,
                    ))
                    .into_any_element(),
            );
        }
        if rows.is_empty() {
            rows.push(
                div()
                    .text_color(colors.text_secondary)
                    .child("Nothing has happened yet.")
                    .into_any_element(),
            );
        }
        div()
            .flex()
            .flex_col()
            .gap(space::SM)
            .child(SectionLabel::new("overview.today.title", heading.clone()))
            .children(rows)
            .automation(Node::new("overview.today", Role::List, heading))
            .into_any_element()
    }

    /// The styles page.
    pub(super) fn styles_page(&self, content: &Content, cx: &mut Context<Self>) -> AnyElement {
        if let Some(waiting) = content::waiting_on(content, &content.styles) {
            return self.detail_waiting("styles", &waiting, "Reading the styles", content, cx);
        }
        let styles: Arc<Vec<service::model::Style>> =
            content.styles.ready().cloned().unwrap_or_default();
        let rows = styles.iter().map(|style| {
            let mut row = DetailRow::new(
                format!("styles.{}", slug(&style.name)),
                style.title.clone().unwrap_or_else(|| style.name.clone()),
            )
            .lines(3);
            let mut caption = vec![style.name.clone()];
            caption.extend(style.reason.clone());
            row = row.caption(caption.join(": "));
            if let Some(base) = &style.base {
                row = row.value(format!("over {base}"));
            }
            row
        });
        let colors = cx.theme().colors;
        div()
            .id("styles")
            .flex_1()
            .min_h_0()
            .overflow_y_scroll()
            .bg(colors.surface)
            .child(
                div()
                    .w_full()
                    .max_w(ui::metrics::READING_COLUMN)
                    .mx_auto()
                    .px(space::XXL)
                    .py(space::XL)
                    .child(
                        RowGroup::new("styles.list", format!("Styles, {}", styles.len()))
                            .titled()
                            .rows(rows)
                            .empty("The service lists no style."),
                    ),
            )
            .automation(Node::new("styles", Role::Region, "Styles"))
            .into_any_element()
    }
}

#[cfg(test)]
mod tests {
    use super::columns;
    use gpui_kit::px;

    #[test]
    fn the_cards_keep_their_least_width() {
        assert_eq!(columns(px(264.), px(16.)), 1);
        assert_eq!(columns(px(543.), px(16.)), 1);
        assert_eq!(columns(px(544.), px(16.)), 2);
        assert_eq!(columns(px(823.), px(16.)), 2);
        assert_eq!(columns(px(824.), px(16.)), 3);
    }

    #[test]
    fn a_narrow_page_keeps_one_column() {
        assert_eq!(columns(px(100.), px(16.)), 1);
    }
}
