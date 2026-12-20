//! The Deliverables page (`docs/screens.md`, "Deliverables"): what the
//! agents handed over at the end of a lot (`calque.py deliver`, served
//! by the core's `/api/deliverables`), and the person's verdict on it.
//!
//! - The list, newest first, filtered by default to those waiting for the
//!   person's verdict (`deliverables.filter`): each row with its featured
//!   capture, its place, its time, its title and its state.
//! - The deliverable shown (`deliverables.select`): its title, place, agent,
//!   time and state; **Play in Live** (`deliverable.play`, the place opened
//!   and played) and **Open the place** (`tree.open`); its two sentences;
//!   one station before and after, and the stations as thumbnails, the most
//!   changed first (`deliverable.station`); the verdict, Keep, Rework or
//!   Reject with a note for the agent (`deliverable.judge`); then its trail,
//!   the place's activity since its previous deliverable.
//! - The right column: what it holds (scene, captures, board, ticket,
//!   commit), the checks the agent ran or the core added, the cadence of the
//!   reception checklist, and the place's earlier deliverables.
//!
//! Only the person's verdict sets a deliverable's state: an application an
//! agent drives writes under the agent's name, which the core keeps apart
//! and the page shows as what agents said.

use super::Shell;
use super::content::{self, counted};
use crate::commands::{Command, DeliverableFacts, Invocation, Runs as _};
use crate::library::{Content, ImageKey, Load};
use crate::metrics::{
    DELIVERABLE_DETAIL_MIN, DELIVERABLE_PICTURE, DELIVERABLES_LIST, DELIVERABLES_LIST_NARROW,
    FEED_TIME, RIGHT_PANEL,
};
use crate::navigation::{self, DeliverableFilter, Item, slug};
use gpui_kit::component::input::InputState;
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use serde_json::{Value, json};
use service::model::{
    ActivityEntry, CheckState, Choice, CostVerdict, Deliverable, DeliverableState,
    DeliveredStation, PlaceKind,
};
use std::cell::RefCell;
use std::collections::HashMap;
use ui::automation::{Node, Role};
use ui::tokens::{ControlSize, radius, space, text};
use ui::{
    ActiveTheme as _, Automation as _, Button, ButtonVariant, EmptyText, FieldSize, Glyph,
    IconName, ListRow, Pill, Status, TextField,
};

/// The automation ids of the page's parts.
pub const PAGE: &str = "deliverables";
pub const LIST: &str = "deliverables.list";
pub const FILTERS: &str = "deliverables.filters";
pub const DETAIL: &str = "deliverables.detail";
pub const ASIDE: &str = "deliverables.aside";
pub const NOTE: &str = "deliverables.note";

/// How many stations show as thumbnails, the most changed first: the
/// library keeps 24 decoded images, and a place has up to 46 captures.
const STATIONS_SHOWN: usize = 6;
/// How many rows of the list show their picture, for the same reason.
const PICTURED_ROWS: usize = 8;

/// What the window keeps of the page.
#[derive(Default)]
pub(super) struct Deliverables {
    pub filter: DeliverableFilter,
    /// The deliverable chosen, by id.
    pub chosen: Option<String>,
    /// The station shown before and after, by deliverable.
    pub station: HashMap<String, String>,
    /// The note field, made with the first frame that draws it.
    pub note: RefCell<Option<Entity<InputState>>>,
}

/// How many deliverables wait for the person's verdict.
pub(super) fn waiting(content: &Content) -> usize {
    content.deliverables.ready().map_or(0, |all| {
        all.iter()
            .filter(|deliverable| deliverable.state == DeliverableState::Waiting)
            .count()
    })
}

/// The deliverables a filter keeps, newest first.
fn listed(content: &Content, filter: DeliverableFilter) -> Vec<Deliverable> {
    content.deliverables.ready().map_or_else(Vec::new, |all| {
        all.iter()
            .filter(|deliverable| filter.keeps(deliverable.state))
            .cloned()
            .collect()
    })
}

/// The item a deliverable's place opens, when the service lists it.
pub(super) fn place_item(deliverable: &Deliverable, content: &Content) -> Option<Item> {
    // A sketch is handed over with its rendered versions (`deliver <sketch>`,
    // 20 December 2026): it opens as the study of that name.
    if deliverable.kind.as_deref() == Some("sketch") {
        return content
            .vignette(&deliverable.place)
            .map(|_| Item::Study(deliverable.place.clone()));
    }
    let key = deliverable.place_key()?;
    let place = content.game_place(&key)?;
    match place.kind {
        PlaceKind::Zone => Some(Item::Zone(key)),
        PlaceKind::Place => Some(Item::Place(key)),
        _ => None,
    }
}

/// The stations shown as thumbnails: the most changed first, then in
/// order, at most [`STATIONS_SHOWN`], the station shown always among them.
fn strip<'a>(deliverable: &'a Deliverable, shown: Option<&str>) -> Vec<&'a DeliveredStation> {
    let mut stations: Vec<&DeliveredStation> = deliverable.stations.iter().collect();
    stations.sort_by(|a, b| {
        let share = |station: &DeliveredStation| station.changed_share.unwrap_or(0.0);
        share(b).total_cmp(&share(a))
    });
    let mut kept: Vec<&DeliveredStation> = stations.into_iter().take(STATIONS_SHOWN).collect();
    if let Some(name) = shown
        && !kept.iter().any(|station| station.name == name)
        && let Some(station) = deliverable.stations.iter().find(|s| s.name == name)
    {
        kept.pop();
        kept.push(station);
    }
    kept
}

/// A state's hue.
fn state_hue(state: DeliverableState) -> Status {
    match state {
        DeliverableState::Kept => Status::Success,
        DeliverableState::Rejected => Status::Danger,
        _ => Status::Waiting,
    }
}

/// A section's title, aligned with what it heads (the design system's
/// section label is inset for a list of rows).
fn heading(cx: &App, id: impl Into<SharedString>, title: impl Into<SharedString>) -> AnyElement {
    let colors = cx.theme().colors;
    let title: SharedString = title.into();
    div()
        .text_size(text::SMALL.0)
        .line_height(text::SMALL.1)
        .font_weight(FontWeight::SEMIBOLD)
        .text_color(colors.text_secondary)
        .child(title.clone())
        .automation(Node::new(id.into(), Role::Heading, title))
        .into_any_element()
}

/// A quiet sentence where a section has nothing, aligned as [heading].
fn quiet(cx: &App, id: impl Into<SharedString>, said: impl Into<SharedString>) -> AnyElement {
    let colors = cx.theme().colors;
    let said: SharedString = said.into();
    div()
        .text_size(text::SMALL.0)
        .line_height(text::SMALL.1)
        .text_color(colors.text_tertiary)
        .child(said.clone())
        .automation(Node::new(id.into(), Role::Text, said))
        .into_any_element()
}

/// A state in a word, for a row of the list.
fn short_state(state: DeliverableState) -> &'static str {
    match state {
        DeliverableState::Waiting => "Waiting",
        other => other.words(),
    }
}

/// A verdict in a word.
fn choice_word(choice: Choice) -> &'static str {
    match choice {
        Choice::Keep => "kept",
        Choice::Rework => "sent back for rework",
        Choice::Reject => "rejected",
        Choice::Other => "judged",
    }
}

/// A share of a view as a percentage: "4.2 %", "< 0.1 %".
fn share(value: f64) -> String {
    if value > 0.0 && value < 0.001 {
        "< 0.1 % changed".into()
    } else {
        format!("{:.1} % changed", value * 100.)
    }
}

/// The cadence in a line: "Between 60 and 144 fps at 1920×1080, worst p99
/// 16.3 ms at Carrefour du bas; the cost follows both".
fn cadence_lines(deliverable: &Deliverable) -> Vec<String> {
    let Some(cadence) = &deliverable.cadence else {
        return Vec::new();
    };
    let mut lines = vec![format!(
        "{}{}",
        match cadence.verdict {
            CostVerdict::Goal => "Within 144 fps",
            CostVerdict::Between => "Between 144 and 60 fps",
            CostVerdict::UnderFloor => "Under 60 fps",
            _ => "No verdict",
        },
        cadence
            .follows
            .as_deref()
            .map(|follows| format!(
                ", the cost follows {}",
                match follows {
                    "both" => "the pixels and the geometry",
                    "pixels" => "the pixels",
                    _ => "the geometry",
                }
            ))
            .unwrap_or_default()
    )];
    for size in &cadence.sizes {
        let p99 = size.confirmed_p99_ms.unwrap_or(size.worst_p99_ms);
        lines.push(format!(
            "{}×{}: median {:.1} ms, worst p99 {p99:.1} ms at {}",
            size.resolution.0, size.resolution.1, size.median_of_medians_ms, size.worst
        ));
    }
    lines
}

impl Shell {
    /// The deliverable the page shows: the one chosen while the service
    /// lists it, else the filter's first.
    pub(super) fn shown_deliverable(&self, content: &Content) -> Option<Deliverable> {
        let all = content.deliverables.ready()?;
        self.deliverables
            .chosen
            .as_ref()
            .and_then(|id| all.iter().find(|deliverable| deliverable.id == *id))
            .cloned()
            .or_else(|| listed(content, self.deliverables.filter).into_iter().next())
    }

    /// The station shown before and after: the one chosen, else the
    /// featured one.
    fn shown_station<'a>(&self, deliverable: &'a Deliverable) -> Option<&'a DeliveredStation> {
        self.deliverables
            .station
            .get(&deliverable.id)
            .and_then(|name| deliverable.stations.iter().find(|s| s.name == *name))
            .or_else(|| deliverable.featured_station())
    }

    /// What the rules read of the deliverables.
    pub(super) fn deliverable_facts(
        &self,
        item: &Item,
        content: &Content,
    ) -> (Vec<DeliverableFacts>, Option<String>) {
        let all = content.deliverables.ready().cloned().unwrap_or_default();
        let facts = all
            .iter()
            .map(|deliverable| DeliverableFacts {
                id: deliverable.id.clone(),
                stations: deliverable
                    .stations
                    .iter()
                    .map(|station| station.name.clone())
                    .collect(),
                place: place_item(deliverable, content).map(|item| item.key()),
            })
            .collect();
        let shown = (*item == Item::Deliverables)
            .then(|| self.shown_deliverable(content).map(|d| d.id))
            .flatten();
        (facts, shown)
    }

    /// Asks the library for the page's pictures: each pictured row's
    /// featured capture, the station shown before and after, and the
    /// thumbnails.
    pub(super) fn want_deliverables(&mut self, cx: &mut Context<Self>) {
        let Some(library) = crate::library::global(cx) else {
            return;
        };
        let content = library.read(cx).content().clone();
        let mut keys = Vec::new();
        for deliverable in listed(&content, self.deliverables.filter)
            .iter()
            .take(PICTURED_ROWS)
        {
            if let Some(file) = deliverable
                .featured_station()
                .and_then(|station| station.after.clone())
            {
                keys.push(ImageKey::deliverable(&deliverable.id, &file));
            }
        }
        if let Some(deliverable) = self.shown_deliverable(&content) {
            let shown = self.shown_station(&deliverable);
            for file in shown
                .iter()
                .flat_map(|station| [station.before.clone(), station.after.clone()])
                .flatten()
            {
                keys.push(ImageKey::deliverable(&deliverable.id, &file));
            }
            for station in strip(&deliverable, shown.map(|s| s.name.as_str())) {
                if let Some(file) = station.after.clone().or_else(|| station.before.clone()) {
                    keys.push(ImageKey::deliverable(&deliverable.id, &file));
                }
            }
        }
        library.update(cx, |library, cx| {
            for key in &keys {
                library.want_image(key, cx);
            }
        });
    }

    /// `deliverables.select`.
    pub(super) fn select_deliverable(&mut self, id: &str) {
        self.deliverables.chosen = Some(id.to_string());
    }

    /// `deliverable.station`.
    pub(super) fn show_station(&mut self, station: &str, cx: &App) {
        let content = crate::library::content(cx);
        if let Some(deliverable) = self.shown_deliverable(&content) {
            self.deliverables
                .station
                .insert(deliverable.id, station.to_string());
        }
    }

    /// `deliverable.judge`: the verdict on the deliverable shown, with the
    /// invocation's note or the note field's text; the field empties.
    pub(super) fn judge_deliverable(
        &mut self,
        invocation: &Invocation,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let content = crate::library::content(cx);
        let (Some(deliverable), Some(choice)) =
            (self.shown_deliverable(&content), invocation.choice_arg())
        else {
            return;
        };
        let field = self.deliverables.note.borrow().clone();
        let note = match invocation.text_arg("note") {
            Some(note) => note.to_string(),
            None => field
                .as_ref()
                .map(|field| field.read(cx).value().trim().to_string())
                .unwrap_or_default(),
        };
        if let Some(field) = field {
            field.update(cx, |field, cx| field.set_value(String::new(), window, cx));
        }
        if let Some(library) = crate::library::global(cx) {
            library.update(cx, |library, cx| {
                library.judge(deliverable.id.clone(), choice, note, cx);
            });
        }
    }

    /// `deliverable.play`: the deliverable's place opened and played in Live.
    pub(super) fn play_deliverable(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let content = crate::library::content(cx);
        let Some(item) = self
            .shown_deliverable(&content)
            .and_then(|deliverable| place_item(&deliverable, &content))
        else {
            return;
        };
        navigation::open(&item, cx);
        self.want_open_item(cx);
        if let Err(refusal) = self.run(Invocation::new(Command::LivePlay), window, cx) {
            log::warn!("deliverable.play: {refusal}");
        }
    }

    /// The page's state, as `state.get` reports it under `deliverables`.
    pub(super) fn deliverables_state(&self, cx: &App) -> Value {
        let content = crate::library::content(cx);
        let shown = self.shown_deliverable(&content);
        let (list, beside) = self.deliverables_layout();
        json!({
            "filter": self.deliverables.filter.key(),
            // Where the right column's sections show: beside the detail, or
            // in it when the window is narrow.
            "aside": if beside { "beside" } else { "inline" },
            "list_width": list.as_f32(),
            "listed": listed(&content, self.deliverables.filter)
                .iter()
                .map(|deliverable| deliverable.id.clone())
                .collect::<Vec<_>>(),
            "waiting": waiting(&content),
            "shown": shown.as_ref().map(|deliverable| json!({
                "id": deliverable.id,
                "state": deliverable.state.key(),
                "station": self.shown_station(deliverable).map(|station| station.name.clone()),
                "verdict": deliverable.verdict.as_ref().map(|verdict| json!({
                    "actor": verdict.actor, "choice": choice_word(verdict.choice),
                    "note": verdict.note,
                })),
                "others": deliverable.other_verdicts.len(),
            })),
            "note": self
                .deliverables
                .note
                .borrow()
                .as_ref()
                .map(|field| field.read(cx).value().to_string()),
        })
    }

    /// The note field's state, made with the first frame that draws it.
    fn note_field(&self, window: &mut Window, cx: &mut Context<Self>) -> Entity<InputState> {
        if let Some(field) = self.deliverables.note.borrow().clone() {
            return field;
        }
        let field = cx.new(|cx| InputState::new(window, cx));
        self.deliverables.note.replace(Some(field.clone()));
        field
    }
}

/// Drawing the page.
impl Shell {
    pub(super) fn deliverables_page(
        &self,
        content: &Content,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        if let Some(waiting) = content::waiting_on(content, &content.deliverables) {
            return self.detail_waiting(PAGE, &waiting, "Reading the deliverables", content, cx);
        }
        let colors = cx.theme().colors;
        let shown = self.shown_deliverable(content);
        let detail = match &shown {
            Some(deliverable) => self.deliverable_detail(deliverable, content, window, cx),
            None => div()
                .flex_1()
                .min_w_0()
                .flex()
                .items_center()
                .justify_center()
                .child(EmptyText::new(
                    format!("{DETAIL}.empty"),
                    "No agent has handed anything over yet. An agent hands a lot over with \
                     `calque.py deliver`.",
                ))
                .into_any_element(),
        };
        let (list, beside) = self.deliverables_layout();
        div()
            .flex_1()
            .min_h_0()
            .flex()
            .child(self.deliverables_list(content, shown.as_ref(), list, cx))
            .child(detail)
            .children(shown.as_ref().filter(|_| beside).map(|deliverable| {
                div()
                    .id(ASIDE)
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
                    .child(self.holds(deliverable, cx))
                    .child(self.checks(deliverable, cx))
                    .children(self.cadence(deliverable, cx))
                    .child(self.earlier(deliverable, content, cx))
                    .automation(Node::new(ASIDE, Role::Region, "In this deliverable"))
            }))
            .automation(Node::new(PAGE, Role::Region, "Deliverables"))
            .into_any_element()
    }

    /// The list's width, and whether the right column shows beside the
    /// detail: the detail keeps [`DELIVERABLE_DETAIL_MIN`], the list
    /// narrows first, then the right column's sections go into the detail.
    fn deliverables_layout(&self) -> (Pixels, bool) {
        let room = self.detail_width();
        let list = if room >= DELIVERABLES_LIST + DELIVERABLE_DETAIL_MIN {
            DELIVERABLES_LIST
        } else {
            DELIVERABLES_LIST_NARROW
        };
        (list, room >= list + DELIVERABLE_DETAIL_MIN + RIGHT_PANEL)
    }

    /// The filters over the list, newest first.
    fn deliverables_list(
        &self,
        content: &Content,
        shown: Option<&Deliverable>,
        width: Pixels,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let colors = cx.theme().colors;
        let filter = self.deliverables.filter;
        let chips: Vec<AnyElement> = DeliverableFilter::ALL
            .into_iter()
            .map(|option| {
                Pill::new(format!("{FILTERS}.{}", option.key()), option.label())
                    .count(listed(content, option).len())
                    .selected(filter == option)
                    .runs(Command::DeliverablesFilter, cx)
                    .on_click(cx.listener(move |this, _, window, cx| {
                        let pick = Invocation::new(Command::DeliverablesFilter)
                            .text("filter", option.key());
                        let _ = this.run(pick, window, cx);
                    }))
                    .into_any_element()
            })
            .collect();
        let rows: Vec<AnyElement> = listed(content, filter)
            .iter()
            .enumerate()
            .map(|(index, deliverable)| {
                self.deliverable_row(deliverable, index < PICTURED_ROWS, shown, content, cx)
            })
            .collect();
        let empty = rows.is_empty().then(|| {
            let said = match filter {
                DeliverableFilter::Waiting => "Nothing waits for your verdict.",
                DeliverableFilter::Kept => "You have kept nothing yet.",
                DeliverableFilter::All => "No agent has handed anything over yet.",
            };
            EmptyText::new(format!("{LIST}.empty"), said)
        });
        div()
            .flex_none()
            .w(width)
            .h_full()
            .flex()
            .flex_col()
            .border_r_1()
            .border_color(colors.hairline())
            .child(
                div()
                    .flex_none()
                    .flex()
                    .flex_col()
                    .gap(space::MD)
                    .px(space::LG)
                    .pt(space::LG)
                    .pb(space::MD)
                    .child(
                        div()
                            .text_size(text::TITLE.0)
                            .line_height(text::TITLE.1)
                            .font_weight(FontWeight::SEMIBOLD)
                            .child("Deliverables")
                            .automation(Node::new(
                                format!("{PAGE}.title"),
                                Role::Heading,
                                "Deliverables",
                            )),
                    )
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(space::XS)
                            .children(chips)
                            .automation(
                                Node::new(FILTERS, Role::Region, "Show").value(filter.label()),
                            ),
                    ),
            )
            .child(
                div()
                    .id(LIST)
                    .flex_1()
                    .min_h_0()
                    .flex()
                    .flex_col()
                    .px(space::SM)
                    .pb(space::SM)
                    .overflow_y_scroll()
                    .children(rows)
                    .children(empty)
                    .automation(Node::new(LIST, Role::List, "Deliverables")),
            )
            .into_any_element()
    }

    /// A deliverable's row: its featured capture, its place and time, its
    /// title, its state and agent.
    fn deliverable_row(
        &self,
        deliverable: &Deliverable,
        pictured: bool,
        shown: Option<&Deliverable>,
        content: &Content,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let colors = cx.theme().colors;
        let picture = pictured
            .then(|| {
                let file = deliverable.featured_station()?.after.clone()?;
                match content.image(&ImageKey::deliverable(&deliverable.id, &file)) {
                    Some(Load::Ready(image)) => Some(
                        img(image.clone())
                            .size_full()
                            .object_fit(ObjectFit::Cover)
                            .into_any_element(),
                    ),
                    _ => None,
                }
            })
            .flatten();
        let leading = div()
            .flex_none()
            .w(DELIVERABLE_PICTURE.0)
            .h(DELIVERABLE_PICTURE.1)
            .rounded(radius::TRACK)
            .overflow_hidden()
            .bg(colors.placeholder())
            .children(picture);
        let place = deliverable
            .place_title
            .clone()
            .unwrap_or_else(|| deliverable.place.clone());
        let time = content::moment(deliverable.t.as_deref(), cx).unwrap_or_default();
        let state = format!("{} · {}", short_state(deliverable.state), deliverable.actor);
        let hue = colors.hue(state_hue(deliverable.state)).solid;
        let second = div()
            .min_w_0()
            .flex()
            .flex_col()
            .gap(space::HAIR)
            .text_size(text::SMALL.0)
            .line_height(text::SMALL.1)
            .child(
                div()
                    .min_w_0()
                    .truncate()
                    .text_color(colors.text_secondary)
                    .child(deliverable.title.clone()),
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(space::SM)
                    .child(super::status_bar::dot(hue))
                    .child(
                        div()
                            .min_w_0()
                            .truncate()
                            .text_color(colors.text_tertiary)
                            .child(state.clone()),
                    ),
            );
        let id = deliverable.id.clone();
        ListRow::new(format!("{LIST}.{}", slug(&deliverable.id)), place)
            .size(ControlSize::Medium)
            .leading(leading)
            .second_line(second)
            .trailing(time)
            .value(format!("{}: {state}", deliverable.title))
            .selected(shown.is_some_and(|shown| shown.id == deliverable.id))
            .runs(Command::DeliverablesSelect, cx)
            .on_click(cx.listener(move |this, _, window, cx| {
                let pick =
                    Invocation::new(Command::DeliverablesSelect).text("deliverable", id.clone());
                let _ = this.run(pick, window, cx);
            }))
            .into_any_element()
    }

    /// The deliverable shown: its head, its pictures, the verdict and the trail.
    fn deliverable_detail(
        &self,
        deliverable: &Deliverable,
        content: &Content,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let colors = cx.theme().colors;
        let inline = !self.deliverables_layout().1;
        let mut facts: Vec<String> = Vec::new();
        let kind = match deliverable.kind.as_deref() {
            Some("zone") => "Zone",
            Some("place") => "Place",
            _ => "Study",
        };
        facts.push(format!(
            "{kind} · {}",
            deliverable
                .place_title
                .clone()
                .unwrap_or_else(|| deliverable.place.clone())
        ));
        facts.push(deliverable.actor.clone());
        facts
            .extend(content::moment(deliverable.t.as_deref(), cx).map(|moment| moment.to_string()));
        let pills = div()
            .flex()
            .flex_wrap()
            .items_center()
            .gap(space::SM)
            .children(facts.iter().enumerate().map(|(index, fact)| {
                div()
                    .px(space::MD)
                    .py(space::HAIR)
                    .rounded(radius::CONTROL)
                    .bg(colors.wash(colors.state.plate))
                    .text_size(text::SMALL.0)
                    .line_height(text::SMALL.1)
                    .text_color(colors.text_secondary)
                    .child(fact.clone())
                    .automation(Node::new(
                        format!("{DETAIL}.fact.{index}"),
                        Role::Text,
                        fact.clone(),
                    ))
            }))
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(space::SM)
                    .px(space::MD)
                    .py(space::HAIR)
                    .rounded(radius::CONTROL)
                    .bg(colors.wash(colors.state.plate))
                    .text_size(text::SMALL.0)
                    .line_height(text::SMALL.1)
                    .child(super::status_bar::dot(
                        colors.hue(state_hue(deliverable.state)).solid,
                    ))
                    .child(deliverable.state.words())
                    .automation(Node::new(
                        format!("{DETAIL}.state"),
                        Role::Status,
                        deliverable.state.words(),
                    )),
            );
        let place = place_item(deliverable, content);
        let play_refusal = self.refusal(Command::DeliverablePlay, cx);
        let buttons = div()
            .flex()
            .items_center()
            .gap(space::SM)
            .child(
                div()
                    .id("deliverables.play.tip")
                    .when_some(play_refusal, |slot, reason| {
                        slot.tooltip(ui::tooltip(format!("Play in Live\n{reason}")))
                    })
                    .child(
                        Button::new(format!("{DETAIL}.play"), "Play in Live")
                            .variant(ButtonVariant::Primary)
                            .icon(IconName::Play)
                            .disabled(play_refusal.is_some())
                            .runs(Command::DeliverablePlay, cx)
                            .on_click(cx.listener(|this, _, window, cx| {
                                let _ =
                                    this.run(Invocation::new(Command::DeliverablePlay), window, cx);
                            })),
                    ),
            )
            .child(
                Button::new(format!("{DETAIL}.open"), "Open the place")
                    .variant(ButtonVariant::Secondary)
                    .disabled(place.is_none())
                    .runs(Command::TreeOpen, cx)
                    .on_click(cx.listener(move |this, _, window, cx| {
                        if let Some(place) = &place {
                            let open = Invocation::new(Command::TreeOpen).text("item", place.key());
                            let _ = this.run(open, window, cx);
                        }
                    })),
            );
        div()
            .id(DETAIL)
            .flex_1()
            .min_w_0()
            .h_full()
            .overflow_y_scroll()
            .child(
                div()
                    .w_full()
                    .flex()
                    .flex_col()
                    .gap(space::LG)
                    .px(space::XXL)
                    .py(space::XL)
                    .child(
                        div()
                            .text_size(text::HEADLINE.0)
                            .line_height(text::HEADLINE.1)
                            .font_weight(FontWeight::SEMIBOLD)
                            .child(deliverable.title.clone())
                            .automation(Node::new(
                                format!("{DETAIL}.title"),
                                Role::Heading,
                                deliverable.title.clone(),
                            )),
                    )
                    .child(pills)
                    .child(buttons)
                    .child(
                        div()
                            .text_color(colors.text)
                            .child(deliverable.summary.clone())
                            .automation(Node::new(
                                format!("{DETAIL}.summary"),
                                Role::Text,
                                deliverable.summary.clone(),
                            )),
                    )
                    .children(self.before_after(deliverable, content, cx))
                    .children(self.station_strip(deliverable, content, cx))
                    .child(self.verdict(deliverable, window, cx))
                    // Without the right column, its sections follow the
                    // verdict: the checks and the cadence, then the trail,
                    // then what it holds.
                    .when(inline, |column| {
                        column
                            .child(self.checks(deliverable, cx))
                            .children(self.cadence(deliverable, cx))
                    })
                    .child(self.trail(deliverable, content, cx))
                    .when(inline, |column| {
                        column
                            .child(self.holds(deliverable, cx))
                            .child(self.earlier(deliverable, content, cx))
                    }),
            )
            .automation(Node::new(DETAIL, Role::Region, deliverable.title.clone()))
            .into_any_element()
    }

    /// One station before and after, side by side, each under its label.
    fn before_after(
        &self,
        deliverable: &Deliverable,
        content: &Content,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        let colors = cx.theme().colors;
        let station = self.shown_station(deliverable)?;
        let side = |word: &'static str, file: Option<&String>, cx: &mut Context<Self>| {
            let picture = file.and_then(|file| {
                match content.image(&ImageKey::deliverable(&deliverable.id, file)) {
                    Some(Load::Ready(image)) => Some(
                        img(image.clone())
                            .size_full()
                            .object_fit(ObjectFit::Contain)
                            .into_any_element(),
                    ),
                    _ => None,
                }
            });
            let label = format!("{word} {}", station.label);
            let colors = cx.theme().colors;
            // The word and the station on a plate over the picture's corner.
            let plate = div()
                .min_w_0()
                .flex()
                .items_center()
                .gap(space::SM)
                .px(space::MD)
                .py(space::HAIR)
                .rounded(radius::CONTROL)
                .bg(colors.overlay)
                .text_size(text::SMALL.0)
                .line_height(text::SMALL.1)
                .child(
                    div()
                        .flex_none()
                        .font_weight(FontWeight::SEMIBOLD)
                        .child(word),
                )
                .child(
                    div()
                        .min_w_0()
                        .truncate()
                        .font_family(ui::fonts::MONO)
                        .text_color(colors.text_secondary)
                        .child(station.label.clone()),
                );
            // Between the corner's margins: a long name is cut, not spilled.
            let corner = div()
                .absolute()
                .top(space::MD)
                .left(space::MD)
                .right(space::MD)
                .flex()
                .child(plate);
            div()
                .flex_1()
                .min_w_0()
                .relative()
                .aspect_ratio(16. / 9.)
                .rounded(radius::CARD)
                .overflow_hidden()
                .bg(colors.placeholder())
                .children(picture)
                .when(file.is_none(), |frame| {
                    frame
                        .flex()
                        .items_center()
                        .justify_center()
                        .text_color(colors.text_tertiary)
                        .child("No capture")
                })
                .child(corner)
                .automation(Node::new(
                    format!("{DETAIL}.{}", word.to_lowercase()),
                    Role::Card,
                    label,
                ))
        };
        let before = station
            .before
            .is_some()
            .then(|| side("Before", station.before.as_ref(), cx));
        let after = side("After", station.after.as_ref(), cx);
        let measure = station.changed_share.map(share);
        Some(
            div()
                .flex()
                .flex_col()
                .gap(space::XS)
                .child(div().flex().gap(space::LG).children(before).child(after))
                .children(measure.map(|measure| {
                    div()
                        .text_size(text::SMALL.0)
                        .line_height(text::SMALL.1)
                        .text_color(colors.text_tertiary)
                        .child(measure.clone())
                        .automation(Node::new(format!("{DETAIL}.share"), Role::Text, measure))
                }))
                .into_any_element(),
        )
    }

    /// The stations as thumbnails, the most changed first.
    fn station_strip(
        &self,
        deliverable: &Deliverable,
        content: &Content,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        if deliverable.stations.len() < 2 {
            return None;
        }
        let colors = cx.theme().colors;
        let shown = self.shown_station(deliverable).map(|s| s.name.clone());
        let stations = strip(deliverable, shown.as_deref());
        let more = deliverable.stations.len().saturating_sub(stations.len());
        let tiles: Vec<AnyElement> = stations
            .into_iter()
            .map(|station| {
                let file = station.after.clone().or_else(|| station.before.clone());
                let picture = file.and_then(|file| {
                    match content.image(&ImageKey::deliverable(&deliverable.id, &file)) {
                        Some(Load::Ready(image)) => Some(
                            img(image.clone())
                                .size_full()
                                .object_fit(ObjectFit::Cover)
                                .into_any_element(),
                        ),
                        _ => None,
                    }
                });
                let selected = shown.as_deref() == Some(station.name.as_str());
                let id: SharedString = format!("{DETAIL}.station.{}", slug(&station.label)).into();
                let name = station.name.clone();
                let label = station.label.clone();
                div()
                    .id(ElementId::Name(id.clone()))
                    .flex_1()
                    .min_w_0()
                    .flex()
                    .flex_col()
                    .gap(space::XS)
                    .cursor_pointer()
                    .on_click(cx.listener(move |this, _, window, cx| {
                        let pick = Invocation::new(Command::DeliverableStation)
                            .text("station", name.clone());
                        let _ = this.run(pick, window, cx);
                    }))
                    .child(
                        div()
                            .w_full()
                            .aspect_ratio(16. / 9.)
                            .rounded(radius::TRACK)
                            .overflow_hidden()
                            .border_2()
                            .border_color(if selected {
                                colors.text
                            } else {
                                colors.hairline()
                            })
                            .bg(colors.placeholder())
                            .children(picture),
                    )
                    .child(
                        div()
                            .min_w_0()
                            .truncate()
                            .font_family(ui::fonts::MONO)
                            .text_size(text::MICRO.0)
                            .line_height(text::MICRO.1)
                            .text_color(if selected {
                                colors.text
                            } else {
                                colors.text_secondary
                            })
                            .child(label.clone()),
                    )
                    .automation(
                        Node::new(id, Role::Button, label)
                            .value(station.changed_share.map(share).unwrap_or_default())
                            .selected(selected)
                            .command(Command::DeliverableStation.id()),
                    )
                    .into_any_element()
            })
            .collect();
        let said = if more > 0 {
            format!(
                "The {} most changed of {}",
                tiles.len(),
                counted(deliverable.stations.len(), "capture", "captures")
            )
        } else {
            counted(deliverable.stations.len(), "capture", "captures")
        };
        Some(
            div()
                .flex()
                .flex_col()
                .gap(space::SM)
                .child(heading(
                    cx,
                    format!("{DETAIL}.stations.title"),
                    said.clone(),
                ))
                .child(div().flex().gap(space::MD).children(tiles))
                .automation(Node::new(format!("{DETAIL}.stations"), Role::List, said))
                .into_any_element(),
        )
    }

    /// The verdict: Keep, Rework, Reject and the note, and what was said.
    fn verdict(
        &self,
        deliverable: &Deliverable,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let colors = cx.theme().colors;
        let field = self.note_field(window, cx);
        let refusal = |choice: &str, shell: &Self, cx: &App| {
            let invocation = Invocation::new(Command::DeliverableJudge).text("choice", choice);
            match invocation.check(&shell.facts(cx)) {
                Err(crate::commands::Refusal::Disabled(reason)) => Some(reason),
                _ => None,
            }
        };
        let button =
            |key: &'static str, label: &'static str, glyph: IconName, cx: &mut Context<Self>| {
                let refused = refusal(key, self, cx);
                div()
                    .id(SharedString::from(format!("{DETAIL}.judge.{key}.tip")))
                    .flex_none()
                    .when_some(refused, |slot, reason| {
                        slot.tooltip(ui::tooltip(format!("{label}\n{reason}")))
                    })
                    .child(
                        Button::new(format!("{DETAIL}.judge.{key}"), label)
                            .variant(ButtonVariant::Secondary)
                            .icon(glyph)
                            .disabled(refused.is_some())
                            .runs(Command::DeliverableJudge, cx)
                            .on_click(cx.listener(move |this, _, window, cx| {
                                let judge =
                                    Invocation::new(Command::DeliverableJudge).text("choice", key);
                                let _ = this.run(judge, window, cx);
                            })),
                    )
            };
        let said = deliverable.verdict.as_ref().map(|verdict| {
            let when = verdict
                .t
                .as_deref()
                .and_then(|t| content::moment(Some(t), cx));
            let mut line = format!("You {} it", choice_word(verdict.choice));
            if let Some(when) = when {
                line.push_str(&format!(" {when}"));
            }
            if !verdict.note.is_empty() {
                line.push_str(&format!(": {}", verdict.note));
            }
            line
        });
        let others: Vec<String> = deliverable
            .other_verdicts
            .iter()
            .map(|verdict| {
                // An agent's view, which does not set the state.
                let said = match verdict.choice {
                    Choice::Keep => "keep",
                    Choice::Rework => "rework",
                    Choice::Reject => "reject",
                    Choice::Other => "something else",
                };
                let mut line = format!("{} said {said}, which does not count", verdict.actor);
                if !verdict.note.is_empty() {
                    line.push_str(&format!(": {}", verdict.note));
                }
                line
            })
            .collect();
        let line = |id: String, said: String, ink: Hsla| {
            div()
                .text_size(text::SMALL.0)
                .line_height(text::SMALL.1)
                .text_color(ink)
                .child(said.clone())
                .automation(Node::new(id, Role::Text, said))
        };
        div()
            .flex()
            .flex_col()
            .gap(space::SM)
            .pt(space::MD)
            .border_t_1()
            .border_color(colors.hairline())
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(space::MD)
                    .child(
                        div()
                            .flex_none()
                            .font_weight(FontWeight::SEMIBOLD)
                            .child("Your verdict"),
                    )
                    .child(button("keep", "Keep", IconName::Check, cx))
                    .child(button("rework", "Rework", IconName::RotateCcw, cx))
                    .child(button("reject", "Reject", IconName::X, cx))
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .key_context(crate::commands::TEXT_CONTEXT)
                            .child(
                                TextField::new(NOTE, "A note for the agent", &field)
                                    .size(FieldSize::Compact)
                                    .placeholder(format!(
                                        "A note for {}, in your words",
                                        deliverable.actor
                                    )),
                            ),
                    ),
            )
            .children(
                said.map(|said| line(format!("{DETAIL}.verdict"), said, colors.text_secondary)),
            )
            .children(others.into_iter().enumerate().map(|(index, said)| {
                line(
                    format!("{DETAIL}.others.{index}"),
                    said,
                    colors.text_tertiary,
                )
            }))
            .automation(Node::new(
                format!("{DETAIL}.judge"),
                Role::Region,
                "Your verdict",
            ))
            .into_any_element()
    }

    /// The place's activity since its previous deliverable, newest first.
    fn trail(
        &self,
        deliverable: &Deliverable,
        content: &Content,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let colors = cx.theme().colors;
        let rows: Vec<AnyElement> = deliverable
            .trail
            .iter()
            .rev()
            .map(|entry: &ActivityEntry| {
                let time = content::clock(entry.t.as_deref(), cx).unwrap_or_default();
                let said = format!(
                    "{}: {}",
                    entry.actor,
                    super::activity::brief(entry, content)
                );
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
                        format!("{DETAIL}.trail.{}", entry.n),
                        Role::Text,
                        said,
                    ))
                    .into_any_element()
            })
            .collect();
        let title = format!("Trail, {}", rows.len());
        let empty = rows.is_empty().then(|| {
            quiet(
                cx,
                format!("{DETAIL}.trail.empty"),
                "Nothing was recorded on this place before it was handed over.",
            )
        });
        div()
            .flex()
            .flex_col()
            .gap(space::SM)
            .child(heading(cx, format!("{DETAIL}.trail.title"), title.clone()))
            .children(rows)
            .children(empty)
            .automation(Node::new(format!("{DETAIL}.trail"), Role::List, title))
            .into_any_element()
    }

    /// What the deliverable holds.
    fn holds(&self, deliverable: &Deliverable, cx: &mut Context<Self>) -> AnyElement {
        let mut rows: Vec<(&'static str, String)> = Vec::new();
        rows.extend(deliverable.scene.clone().map(|scene| ("Scene", scene)));
        let stations = deliverable
            .stations
            .iter()
            .filter(|station| station.before.is_some() && station.after.is_some())
            .count();
        rows.push((
            "Captures",
            if stations > 0 {
                format!(
                    "{}, {} before and after",
                    counted(deliverable.stations.len(), "capture", "captures"),
                    stations
                )
            } else {
                counted(deliverable.stations.len(), "capture", "captures")
            },
        ));
        rows.extend(deliverable.board.clone().map(|board| ("Board", board)));
        rows.extend(deliverable.ticket.clone().map(|ticket| ("Ticket", ticket)));
        if let Some(commit) = &deliverable.commit {
            let modified = if deliverable.modified == Some(true) {
                ", modified"
            } else {
                ""
            };
            rows.push(("Commit", format!("{commit}{modified}")));
        }
        self.aside_section("holds", "In this deliverable", rows, cx)
    }

    /// A section of the right column: a title over label and value rows.
    fn aside_section(
        &self,
        key: &str,
        title: &str,
        rows: Vec<(&'static str, String)>,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let colors = cx.theme().colors;
        div()
            .flex()
            .flex_col()
            .gap(space::MD)
            .child(heading(
                cx,
                format!("{ASIDE}.{key}.title"),
                title.to_string(),
            ))
            .children(rows.into_iter().map(|(label, value)| {
                div()
                    .flex()
                    .flex_col()
                    .gap(space::HAIR)
                    .child(
                        div()
                            .text_size(text::SMALL.0)
                            .line_height(text::SMALL.1)
                            .text_color(colors.text_tertiary)
                            .child(label),
                    )
                    .child(div().text_color(colors.text).child(value.clone()))
                    .automation(
                        Node::new(
                            format!("{ASIDE}.{key}.{}", slug(&label.to_lowercase())),
                            Role::Text,
                            label,
                        )
                        .value(value),
                    )
            }))
            .automation(Node::new(
                format!("{ASIDE}.{key}"),
                Role::List,
                title.to_string(),
            ))
            .into_any_element()
    }

    /// The checks the agent ran, or the core added.
    fn checks(&self, deliverable: &Deliverable, cx: &mut Context<Self>) -> AnyElement {
        let colors = cx.theme().colors;
        let title = format!("Checks run by {}", deliverable.actor);
        let rows: Vec<AnyElement> = deliverable
            .checks
            .iter()
            .enumerate()
            .map(|(index, check)| {
                let (icon, hue, word) = match check.state {
                    CheckState::Pass => (IconName::Check, Status::Success, "passed"),
                    CheckState::Fail => (IconName::CircleX, Status::Danger, "failed"),
                    _ => (IconName::CircleDashed, Status::Waiting, "open"),
                };
                let detail = check.detail.clone().unwrap_or_default();
                div()
                    .flex()
                    .items_start()
                    .gap(space::SM)
                    .child(Glyph::ROW.icon(icon, colors.hue(hue).solid))
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .flex()
                            .flex_col()
                            .child(check.label.clone())
                            .when(!detail.is_empty(), |text_block| {
                                text_block.child(
                                    div()
                                        .text_size(text::SMALL.0)
                                        .line_height(text::SMALL.1)
                                        .text_color(colors.text_tertiary)
                                        .child(detail.clone()),
                                )
                            }),
                    )
                    .automation(
                        Node::new(
                            format!("{ASIDE}.checks.{index}"),
                            Role::Text,
                            check.label.clone(),
                        )
                        .value(if detail.is_empty() {
                            word.to_string()
                        } else {
                            format!("{word}: {detail}")
                        }),
                    )
                    .into_any_element()
            })
            .collect();
        let empty = rows.is_empty().then(|| {
            quiet(
                cx,
                format!("{ASIDE}.checks.empty"),
                "The agent listed no check.",
            )
        });
        div()
            .flex()
            .flex_col()
            .gap(space::MD)
            .child(heading(cx, format!("{ASIDE}.checks.title"), title.clone()))
            .children(rows)
            .children(empty)
            .automation(Node::new(format!("{ASIDE}.checks"), Role::List, title))
            .into_any_element()
    }

    /// The reception checklist's cadence, when attached.
    fn cadence(&self, deliverable: &Deliverable, cx: &mut Context<Self>) -> Option<AnyElement> {
        let lines = cadence_lines(deliverable);
        if lines.is_empty() {
            return None;
        }
        let colors = cx.theme().colors;
        Some(
            div()
                .flex()
                .flex_col()
                .gap(space::SM)
                .child(heading(cx, format!("{ASIDE}.cadence.title"), "Cadence"))
                .children(lines.into_iter().enumerate().map(|(index, line)| {
                    div()
                        .when(index > 0, |row| {
                            row.text_size(text::SMALL.0)
                                .line_height(text::SMALL.1)
                                .text_color(colors.text_secondary)
                        })
                        .child(line.clone())
                        .automation(Node::new(
                            format!("{ASIDE}.cadence.{index}"),
                            Role::Text,
                            line,
                        ))
                }))
                .automation(Node::new(format!("{ASIDE}.cadence"), Role::List, "Cadence"))
                .into_any_element(),
        )
    }

    /// The place's earlier deliverables, each a row that shows it.
    fn earlier(
        &self,
        deliverable: &Deliverable,
        content: &Content,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let all = content.deliverables.ready().cloned().unwrap_or_default();
        let rows: Vec<AnyElement> = all
            .iter()
            .filter(|other| {
                other.place == deliverable.place
                    && other.family == deliverable.family
                    && other.t < deliverable.t
            })
            .map(|other| {
                let id = other.id.clone();
                ListRow::new(
                    format!("{ASIDE}.earlier.{}", slug(&other.id)),
                    other.title.clone(),
                )
                .size(ControlSize::Small)
                .trailing(other.state.words())
                .runs(Command::DeliverablesSelect, cx)
                .on_click(cx.listener(move |this, _, window, cx| {
                    let pick = Invocation::new(Command::DeliverablesSelect)
                        .text("deliverable", id.clone());
                    let _ = this.run(pick, window, cx);
                }))
                .into_any_element()
            })
            .collect();
        let empty = rows.is_empty().then(|| {
            quiet(
                cx,
                format!("{ASIDE}.earlier.empty"),
                "None before this one.",
            )
        });
        div()
            .flex()
            .flex_col()
            .gap(space::SM)
            .child(heading(
                cx,
                format!("{ASIDE}.earlier.title"),
                "Earlier deliverables of this place",
            ))
            .children(rows)
            .children(empty)
            .automation(Node::new(
                format!("{ASIDE}.earlier"),
                Role::List,
                "Earlier deliverables of this place",
            ))
            .into_any_element()
    }
}

#[cfg(test)]
mod tests {
    use super::{cadence_lines, share, strip};
    use service::model::Deliverable;

    fn recorded() -> Vec<Deliverable> {
        let body = std::fs::read(fake_service::Recordings::directory().join("deliverables.json"))
            .expect("the recording");
        serde_json::from_slice(&body).expect("the recorded deliverables read")
    }

    #[test]
    fn the_strip_shows_the_most_changed_stations_and_the_shown_one() {
        let creux = recorded()
            .into_iter()
            .find(|deliverable| deliverable.place == "g-creux-des-verriers")
            .expect("the Creux's deliverable");
        let names: Vec<&str> = strip(&creux, None)
            .iter()
            .map(|s| s.name.as_str())
            .collect();
        assert_eq!(names.len(), 6);
        assert_eq!(names[0], "00-sables-retour.png");
        let quiet = strip(&creux, Some("04-pied-retour.png"));
        assert_eq!(quiet.len(), 6);
        assert_eq!(
            quiet.last().map(|s| s.name.as_str()),
            Some("04-pied-retour.png")
        );
    }

    #[test]
    fn a_cadence_reads_as_lines() {
        let mine = recorded()
            .into_iter()
            .find(|deliverable| deliverable.place == "c-mine")
            .expect("the mine's deliverable");
        assert_eq!(
            cadence_lines(&mine),
            vec![
                "Between 144 and 60 fps, the cost follows the pixels and the geometry".to_string(),
                "1920×1080: median 9.0 ms, worst p99 16.3 ms at Carrefour du bas".to_string(),
                "640×360: median 7.0 ms, worst p99 11.6 ms at Fond du puits".to_string(),
            ]
        );
    }

    #[test]
    fn a_sketch_opens_as_its_study() {
        let content = crate::library::fixture::recorded_content();
        let mut sketch = recorded().into_iter().next().expect("a recorded deliverable");
        sketch.place = "v06_moulin_pastorale".into();
        sketch.family = Some("sketch".into());
        sketch.kind = Some("sketch".into());
        assert_eq!(
            super::place_item(&sketch, &content),
            Some(crate::navigation::Item::Study("v06_moulin_pastorale".into()))
        );
        sketch.place = "v99_nowhere".into();
        assert_eq!(super::place_item(&sketch, &content), None);
    }

    #[test]
    fn a_share_reads_as_a_percentage() {
        assert_eq!(share(0.51109), "51.1 % changed");
        assert_eq!(share(0.00007), "< 0.1 % changed");
        assert_eq!(share(0.0), "0.0 % changed");
    }
}
