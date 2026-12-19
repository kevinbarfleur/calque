//! Activity: what happened to the project, newest first, as the service's
//! feed tells it, kept current while the window is open (`library`). It is
//! the dock's first tab (`dock`).
//!
//! # Filters
//!
//! All, Changes, Renders, Styles and Failures, as chips with their count of
//! entries (`activity.filter`); the chosen one rests on its plate. On a
//! narrow dock the counts go first.
//!
//! # Feed
//!
//! A heading per day ("Today", "Dec 16"), then one line per entry the filter
//! keeps, as the mockup draws it: the clock time in the monospace face, a
//! glyph for what happened (a change made in the success hue, a failed
//! render in the danger hue), a sentence ([`sentence`]: "Main changed V06:
//! le style « doux_fleurs »"), then at its end:
//!
//! - for a change, its revision and Diff and Revert, refused until write
//!   access arrives (`change.diff`, `change.revert`, slice 9);
//! - for a render, its run's number ("run 13"), and the first
//!   [`THUMBS_PER_RENDER`] images of the [`THUMBED_RENDERS`] newest renders
//!   the filter keeps, so the feed reads only a few images.
//!
//! A click, or Enter, opens its study on its board (`activity.open`); the
//! row stays selected when the person comes back. Up and Down move the
//! keyboard along the feed without opening anything: opening an entry
//! changes the open item, so reaching it should not. An entry of a study
//! the service no longer lists opens nothing.

use super::Shell;
use super::content::{self, counted};
use crate::commands::{Command, Invocation, Runs as _};
use crate::library::{Content, ImageKey, Load};
use crate::metrics::{DOCK_FILTER_COUNTS, FEED_THUMB, FEED_TIME};
use crate::navigation::{ActivityFilter, Item, ListKind};
use crate::state::DOCK_TAB;
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use serde_json::{Value, json};
use service::model::{ActivityEntry, ActivityKind, CostVerdict};
use ui::automation::{Node, Role};
use ui::tokens::{ControlSize, radius, space, text};
use ui::{
    ActiveTheme as _, Automation as _, EmptyText, Glyph, IconName, ListRow, Pill, SectionLabel,
    Status as Hue,
};

/// The automation id of the feed.
pub const FEED: &str = "dock.activity.feed";
/// The automation id of the filters.
pub const FILTERS: &str = "dock.activity.filters";
/// How many renders of the feed show their thumbnails, newest first.
pub const THUMBED_RENDERS: usize = 2;
/// How many thumbnails such a render shows.
pub const THUMBS_PER_RENDER: usize = 4;

/// What the window keeps of Activity.
#[derive(Default)]
pub(super) struct Activity {
    pub filter: ActivityFilter,
    /// The entry last opened, by its number.
    pub opened: Option<u64>,
    /// The feed's scroll, which the keys move to the row they reach.
    pub scroll: ScrollHandle,
}

/// What kind of entry, in a word.
fn kind_word(entry: &ActivityEntry) -> String {
    match entry.kind() {
        ActivityKind::Change => "Change".into(),
        ActivityKind::Render if entry.ok == Some(false) => "Render failed".into(),
        ActivityKind::Render => "Render".into(),
        ActivityKind::RenderStart => "Render started".into(),
        ActivityKind::Style => "Style".into(),
        ActivityKind::Verdict => "Verdict".into(),
        ActivityKind::Pair => "Pair".into(),
        ActivityKind::Cost => "Cost".into(),
        ActivityKind::Deliver => "Delivered".into(),
        ActivityKind::DeliverableVerdict => "Verdict on a deliverable".into(),
        ActivityKind::Captures => "Captures".into(),
        ActivityKind::Cross => "Crossing".into(),
        ActivityKind::Try => "Try".into(),
        ActivityKind::Other => entry.kind_name.clone(),
    }
}

/// What a click on the entry opens: the Deliverables page for a
/// deliverable or a verdict on one, the place a cost measured, captured,
/// crossed or tried something in, or the study the entry names.
pub(super) fn entry_item(entry: &ActivityEntry, content: &Content) -> Option<Item> {
    match entry.kind() {
        ActivityKind::Deliver | ActivityKind::DeliverableVerdict => {
            return Some(Item::Deliverables);
        }
        ActivityKind::Cost | ActivityKind::Captures | ActivityKind::Cross | ActivityKind::Try => {
            let place = entry.place.as_deref()?;
            return super::tree::place_item(content, place).map(|(item, _)| item);
        }
        _ => {}
    }
    let name = entry.name.as_deref()?;
    content.vignette(name)?;
    Some(Item::Study(name.to_string()))
}

/// A named change's scene and id, for its Diff and Revert: the feed names
/// a change by its id since 18 December 2026; before, by its revision,
/// which means its latest change.
fn change_of(entry: &ActivityEntry) -> Option<(String, String)> {
    if entry.kind() != ActivityKind::Change {
        return None;
    }
    Some((
        entry.name.clone()?,
        entry.change.clone().or_else(|| entry.rev.clone())?,
    ))
}

/// A cost's verdict, from the entry's key.
fn cost_verdict(entry: &ActivityEntry) -> Option<CostVerdict> {
    serde_json::from_value(serde_json::Value::String(entry.verdict.clone()?)).ok()
}

/// The place an entry names, by its short title when the tree lists it.
fn place_said(entry: &ActivityEntry, content: &Content) -> String {
    let place = entry.place.as_deref().unwrap_or("a place");
    super::tree::place_item(content, place).map_or_else(|| place.to_string(), |(_, title)| title)
}

/// A verdict's choice on a deliverable, in a word.
fn deliverable_choice(entry: &ActivityEntry) -> &'static str {
    match entry.choice.as_deref() {
        Some("garder") => "kept",
        Some("reprendre") => "sent back for rework",
        Some("rejeter") => "rejected",
        _ => "judged",
    }
}

/// What an agent did in a running place, without its actor: "captured Le
/// Creux des Verriers, 12 captures", "crossed La mine du camp, closed",
/// "put lanterne down in La mine du camp".
fn game_said(entry: &ActivityEntry, content: &Content) -> String {
    let place = place_said(entry, content);
    match entry.kind() {
        ActivityKind::Captures => {
            let verb = if entry.kind_name == "arrive" {
                "arrived in"
            } else {
                "captured"
            };
            match entry.count {
                Some(count) => format!(
                    "{verb} {place}, {}",
                    counted(count as usize, "capture", "captures")
                ),
                None => format!("{verb} {place}"),
            }
        }
        ActivityKind::Cross => match entry.closed {
            Some(true) => format!("crossed {place}: the passage is closed"),
            Some(false) => format!("crossed {place}: the passage is open"),
            None => format!("crossed {place}"),
        },
        _ if entry.kind_name == "remove" => {
            let what = entry.path.as_deref().unwrap_or("a node");
            format!("took {what} out of {place}")
        }
        _ => {
            let what = entry
                .model
                .as_deref()
                .or(entry.path.as_deref())
                .unwrap_or("a model");
            format!("put {what} down in {place}")
        }
    }
}

/// A cost measured, without its actor: "Le Creux des Verriers: under 60
/// fps, worst p99 49.9 ms".
fn cost_said(entry: &ActivityEntry, content: &Content) -> String {
    let place = entry.place.as_deref().unwrap_or("a place");
    let mut said = super::tree::place_item(content, place)
        .map_or_else(|| place.to_string(), |(_, title)| title);
    if let Some(verdict) = cost_verdict(entry) {
        said.push_str(&format!(": {}", verdict.words()));
    }
    if let Some(p99) = entry.worst_p99_ms {
        said.push_str(&format!(", worst p99 {p99:.1} ms"));
    }
    said
}

/// What happened, in the entry's own words when it has some.
pub(super) fn headline(entry: &ActivityEntry) -> String {
    if let Some(text) = entry.label.as_ref().or(entry.detail.as_ref()) {
        return text.clone();
    }
    match entry.kind() {
        ActivityKind::Render if entry.ok == Some(false) => "The render failed".into(),
        ActivityKind::Render => {
            let mut said = "Rendered".to_string();
            if let Some(images) = entry.images {
                said.push_str(&format!(" {}", counted(images as usize, "image", "images")));
            }
            if let Some(seconds) = entry.seconds {
                said.push_str(&format!(" in {seconds:.0} s"));
            }
            said
        }
        ActivityKind::RenderStart => "Render started".into(),
        ActivityKind::Change => "Change".into(),
        _ => kind_word(entry),
    }
}

/// The study an entry names, by its code, "V06", or its name.
fn study_code(entry: &ActivityEntry, content: &Content) -> Option<String> {
    let name = entry.name.as_deref()?;
    Some(content.vignette(name).map_or_else(
        || name.to_string(),
        |vignette| super::tree::study_code(vignette).to_string(),
    ))
}

/// A style written and the places it was written into, by their short
/// titles when the service lists them, "no place" when none: from the
/// entry's fields, or from an older line's detail, "doux ->
/// moulin-de-la-basse-vive".
fn style_targets(entry: &ActivityEntry, content: &Content) -> Option<(String, String)> {
    let (style, targets) = match (&entry.style, &entry.places) {
        (Some(style), Some(places)) => (style.clone(), places.clone()),
        _ => {
            let (style, targets) = entry.detail.as_deref()?.split_once("->")?;
            let targets = targets
                .split(',')
                .map(str::trim)
                .filter(|target| !target.is_empty())
                .map(str::to_string)
                .collect();
            (style.trim().to_string(), targets)
        }
    };
    let places = super::tree::places(content);
    let mut named: Vec<String> = Vec::new();
    for target in &targets {
        let said = places
            .iter()
            .find(|place| &place.name == target)
            .map_or_else(|| target.clone(), |place| place.short_title.clone());
        if !named.contains(&said) {
            named.push(said);
        }
    }
    let said = if named.is_empty() {
        "no place".to_string()
    } else {
        named.join(", ")
    };
    Some((style, said))
}

/// An entry as one sentence, as the mockup's feed says it.
pub fn sentence(entry: &ActivityEntry, content: &Content) -> String {
    let actor = &entry.actor;
    let code = study_code(entry, content);
    let of = code
        .as_deref()
        .map(|code| format!(" {code}"))
        .unwrap_or_default();
    match entry.kind() {
        ActivityKind::Change => match &entry.label {
            Some(label) => format!("{actor} changed{of}: {label}"),
            None => format!("{actor} changed{of}"),
        },
        ActivityKind::Render if entry.ok == Some(false) => {
            format!("{actor}'s render of{of} failed")
        }
        ActivityKind::Render => {
            let mut said = format!("{actor} rendered{of}");
            if let Some(images) = entry.images {
                said.push_str(&format!(
                    ": {}",
                    counted(images as usize, "image", "images")
                ));
                if let Some(seconds) = entry.seconds {
                    said.push_str(&format!(" in {seconds:.1} s"));
                }
            }
            said
        }
        ActivityKind::RenderStart => format!("{actor} started a render of{of}"),
        ActivityKind::Style => match style_targets(entry, content) {
            Some((style, targets)) => format!("Style {style} written into {targets}"),
            None => format!("{actor} wrote a style into{of}"),
        },
        ActivityKind::Cost => format!("{actor} measured {}", cost_said(entry, content)),
        ActivityKind::Deliver => match &entry.title {
            Some(title) => format!(
                "{actor} handed {} over: {title}",
                place_said(entry, content)
            ),
            None => format!("{actor} handed {} over", place_said(entry, content)),
        },
        ActivityKind::DeliverableVerdict => format!(
            "{actor} {} {}",
            deliverable_choice(entry),
            entry
                .title
                .as_deref()
                .or(entry.deliverable.as_deref())
                .unwrap_or("a deliverable")
        ),
        ActivityKind::Captures | ActivityKind::Cross | ActivityKind::Try => {
            format!("{actor} {}", game_said(entry, content))
        }
        ActivityKind::Verdict => {
            let study = code.as_deref().unwrap_or("a study");
            let mut said = format!("{actor} {}", run_choice(entry, study));
            if let Some(run) = run_number(entry, content) {
                said.push_str(&format!(", {run}"));
            }
            if let (Some(light), Some(view)) = (&entry.variant, &entry.view) {
                said.push_str(&format!(", on {view} under {light}"));
            }
            said
        }
        ActivityKind::Pair => pair_said(entry, content),
        _ => match code {
            Some(code) => format!("{}: {code}, {}", kind_word(entry), headline(entry)),
            None => format!("{}: {}", kind_word(entry), headline(entry)),
        },
    }
}

/// An entry as the overview's Today says it, shorter than [`sentence`]: no
/// actor, the study by its code, "V06: le style « doux »", "V06 rendered,
/// 8 images", "Style doux written into Le moulin de la Basse-Vive".
pub fn brief(entry: &ActivityEntry, content: &Content) -> String {
    let code = study_code(entry, content);
    let of = |said: String| match &code {
        Some(code) => format!("{code}: {said}"),
        None => said,
    };
    match entry.kind() {
        ActivityKind::Change => of(entry.label.clone().unwrap_or_else(|| "changed".into())),
        ActivityKind::Render if entry.ok == Some(false) => of("render failed".into()),
        ActivityKind::Render => {
            let mut said = match &code {
                Some(code) => format!("{code} rendered"),
                None => "Rendered".into(),
            };
            if let Some(images) = entry.images {
                said.push_str(&format!(
                    ", {}",
                    counted(images as usize, "image", "images")
                ));
            }
            said
        }
        ActivityKind::RenderStart => of("render started".into()),
        ActivityKind::Style => match style_targets(entry, content) {
            // The style first: the places' names are long and get cut.
            Some((style, targets)) => format!("Style {style} written into {targets}"),
            None => of("style written".into()),
        },
        ActivityKind::Cost => format!("Cost of {}", cost_said(entry, content)),
        ActivityKind::Deliver => match &entry.title {
            Some(title) => format!("Delivered: {title}"),
            None => format!("Delivered {}", place_said(entry, content)),
        },
        ActivityKind::DeliverableVerdict => {
            let mut said = deliverable_choice(entry).to_string();
            said[..1].make_ascii_uppercase();
            match entry.title.as_deref().or(entry.deliverable.as_deref()) {
                Some(title) => format!("{said}: {title}"),
                None => said,
            }
        }
        ActivityKind::Captures | ActivityKind::Cross | ActivityKind::Try => {
            let mut said = game_said(entry, content);
            said[..1].make_ascii_uppercase();
            said
        }
        _ => of(headline(entry)),
    }
}

/// An entry's glyph and its hue: a change made in the success hue, a failed
/// render in the danger hue, the others quiet.
fn glyph(entry: &ActivityEntry) -> (IconName, Option<Hue>) {
    match entry.kind() {
        ActivityKind::Change => (IconName::Check, Some(Hue::Success)),
        ActivityKind::Render if entry.ok == Some(false) => {
            (IconName::CircleAlert, Some(Hue::Danger))
        }
        ActivityKind::Render => (IconName::Images, None),
        ActivityKind::RenderStart => (IconName::Play, None),
        ActivityKind::Style => (IconName::Palette, None),
        ActivityKind::Verdict => (IconName::CircleCheck, None),
        ActivityKind::Cost => (
            IconName::Cpu,
            match cost_verdict(entry) {
                Some(CostVerdict::Goal) => Some(Hue::Success),
                Some(CostVerdict::Between) => Some(Hue::Waiting),
                Some(CostVerdict::UnderFloor) => Some(Hue::Danger),
                _ => None,
            },
        ),
        ActivityKind::Deliver => (IconName::PackageCheck, Some(Hue::Waiting)),
        ActivityKind::DeliverableVerdict => match entry.choice.as_deref() {
            Some("garder") => (IconName::CircleCheck, Some(Hue::Success)),
            Some("rejeter") => (IconName::CircleX, Some(Hue::Danger)),
            _ => (IconName::CircleCheck, None),
        },
        ActivityKind::Captures => (IconName::Images, None),
        ActivityKind::Cross => (IconName::Footprints, None),
        ActivityKind::Try => (IconName::Package, None),
        ActivityKind::Pair => (IconName::Columns2, None),
        ActivityKind::Other => (IconName::Activity, None),
    }
}

/// What a verdict on a run decided, said of `study`: "sent V06 back for
/// rework".
fn run_choice(entry: &ActivityEntry, study: &str) -> String {
    match entry.choice.as_deref() {
        Some("garder") => format!("kept {study}"),
        Some("reprendre") => format!("sent {study} back for rework"),
        Some("rejeter") => format!("rejected {study}"),
        _ => format!("judged {study}"),
    }
}

/// An answer on a blind pair: "Kevin preferred matin-de-brume of run 13 over
/// fin-d-apres-midi of run 11 on V06, arrivee". An entry written before the
/// core named the sides says only who answered.
fn pair_said(entry: &ActivityEntry, content: &Content) -> String {
    let actor = &entry.actor;
    let code = study_code(entry, content).unwrap_or_else(|| "a study".into());
    let on = match &entry.view {
        Some(view) => format!("{code}, {view}"),
        None => code,
    };
    let side = |light: &Option<String>, run: &Option<String>| {
        let light = light.as_deref()?;
        let number = run.as_deref().and_then(|run| {
            let probe = ActivityEntry {
                run: Some(run.to_string()),
                ..entry.clone()
            };
            run_number(&probe, content)
        });
        Some(match number {
            Some(number) => format!("{light} of {number}"),
            None => light.to_string(),
        })
    };
    let (left, right) = (
        side(&entry.left_light, &entry.left_run),
        side(&entry.right_light, &entry.right_run),
    );
    match (entry.winner.as_deref(), left, right) {
        (Some("left"), Some(left), Some(right)) => {
            format!("{actor} preferred {left} over {right} on {on}")
        }
        (Some("right"), Some(left), Some(right)) => {
            format!("{actor} preferred {right} over {left} on {on}")
        }
        (Some("equal"), Some(left), Some(right)) => {
            format!("{actor} could not tell {left} from {right} on {on}")
        }
        _ => format!("{actor} answered a blind pair on {on}"),
    }
}

/// A run's number among its study's runs, "run 13", once its runs are read.
fn run_number(entry: &ActivityEntry, content: &Content) -> Option<String> {
    let (name, run) = (entry.name.as_deref()?, entry.run.as_deref()?);
    let runs = super::board::runs_of(name, content);
    let index = runs.iter().position(|known| known == run)?;
    Some(format!("run {}", runs.len() - index))
}

impl Shell {
    /// The entries the filter keeps, newest first.
    pub(super) fn shown_entries<'a>(&self, content: &'a Content) -> Vec<&'a ActivityEntry> {
        let filter = self.activity.filter;
        content
            .feed
            .iter()
            .rev()
            .filter(|entry| filter.keeps(entry))
            .collect()
    }

    /// The renders whose lines show thumbnails, by entry number.
    fn thumbed(&self, content: &Content) -> Vec<u64> {
        self.shown_entries(content)
            .into_iter()
            .filter(|entry| {
                entry.kind() == ActivityKind::Render
                    && entry.ok != Some(false)
                    && entry.run.is_some()
            })
            .take(THUMBED_RENDERS)
            .map(|entry| entry.n)
            .collect()
    }

    /// The images a render's line shows, once its run's images are listed.
    fn thumbs_of(entry: &ActivityEntry, content: &Content) -> Vec<ImageKey> {
        let (Some(name), Some(run)) = (entry.name.as_deref(), entry.run.as_deref()) else {
            return Vec::new();
        };
        let Some(Load::Ready(detail)) = content.run(name, run) else {
            return Vec::new();
        };
        detail
            .images
            .iter()
            .take(THUMBS_PER_RENDER)
            .map(|file| ImageKey::new(name, run, file))
            .collect()
    }

    /// Asks for the thumbnails the feed shows, while Activity shows.
    pub(super) fn want_thumbnails(&mut self, cx: &mut Context<Self>) {
        if !super::dock::shown(cx)
            || crate::store::get(&DOCK_TAB, cx) != crate::navigation::DockTab::Activity
        {
            return;
        }
        let Some(library) = crate::library::global(cx) else {
            return;
        };
        let content = crate::library::content(cx);
        let thumbed = self.thumbed(&content);
        let entries: Vec<ActivityEntry> = content
            .feed
            .iter()
            .filter(|entry| thumbed.contains(&entry.n))
            .cloned()
            .collect();
        library.update(cx, |library, cx| {
            for entry in &entries {
                let (Some(name), Some(run)) = (entry.name.as_deref(), entry.run.as_deref()) else {
                    continue;
                };
                library.want_place(name, cx);
                library.want_run(name, run, cx);
                for key in Self::thumbs_of(entry, library.content()) {
                    library.want_image(&key, cx);
                }
            }
        });
    }

    /// The filters, as chips.
    fn filters(&self, content: &Content, cx: &mut Context<Self>) -> impl IntoElement {
        // On a narrow dock the filters drop their counts rather than spill.
        let counts = self.viewport_width() >= DOCK_FILTER_COUNTS;
        let chips: Vec<AnyElement> = ActivityFilter::ALL
            .into_iter()
            .map(|filter| {
                let count = content
                    .feed
                    .iter()
                    .filter(|entry| filter.keeps(entry))
                    .count();
                Pill::new(format!("{FILTERS}.{}", filter.key()), filter.label())
                    .when(counts, |pill| pill.count(count))
                    .selected(self.activity.filter == filter)
                    .runs(Command::ActivityFilter, cx)
                    .on_click(cx.listener(move |this, _, window, cx| {
                        let pick =
                            Invocation::new(Command::ActivityFilter).text("filter", filter.key());
                        let _ = this.run(pick, window, cx);
                    }))
                    .into_any_element()
            })
            .collect();
        div()
            .flex_none()
            .flex()
            .items_center()
            .gap(space::XS)
            .px(space::LG)
            .pb(space::SM)
            .children(chips)
            .automation(
                Node::new(FILTERS, Role::Region, "Show").value(self.activity.filter.label()),
            )
    }

    /// The Activity tab: the filters over the feed.
    pub(super) fn activity_body(&self, content: &Content, cx: &mut Context<Self>) -> AnyElement {
        if let Some(waiting) = content::waiting_on(content, &content.feed_load) {
            return self.detail_waiting(
                "dock.activity",
                &waiting,
                "Reading the activity",
                content,
                cx,
            );
        }
        let entries = self.shown_entries(content);
        let mut rows: Vec<AnyElement> = Vec::new();
        if let Some(line) = content::stale_line("dock.activity.status", content) {
            rows.push(line.into_any_element());
        }
        if entries.is_empty() {
            let said = match self.activity.filter {
                ActivityFilter::All => "Nothing has happened yet.",
                ActivityFilter::Changes => "No change yet.",
                ActivityFilter::Renders => "No render yet.",
                ActivityFilter::Styles => "No style applied yet.",
                ActivityFilter::Failures => "No render has failed.",
            };
            rows.push(EmptyText::new("dock.activity.empty", said).into_any_element());
        }
        let stop = self
            .activity
            .opened
            .filter(|opened| entries.iter().any(|entry| entry.n == *opened))
            .or_else(|| entries.first().map(|entry| entry.n));
        let thumbed = self.thumbed(content);
        let mut day: Option<SharedString> = None;
        for entry in entries {
            let this_day = content::day(entry.t.as_deref(), cx);
            if this_day.is_some() && this_day != day {
                let said = this_day.clone().unwrap_or_default();
                rows.push(
                    div()
                        .pt(space::SM)
                        .child(SectionLabel::new(
                            format!("dock.activity.day.{}", entry.n),
                            said,
                        ))
                        .into_any_element(),
                );
                day = this_day;
            }
            let thumbs = if thumbed.contains(&entry.n) {
                Self::thumbs_of(entry, content)
            } else {
                Vec::new()
            };
            rows.push(self.entry_row(entry, content, stop, thumbs, cx));
        }
        div()
            .flex_1()
            .min_h_0()
            .flex()
            .flex_col()
            .child(self.filters(content, cx))
            .child(
                div()
                    .id(FEED)
                    .flex_1()
                    .min_h_0()
                    .flex()
                    .flex_col()
                    .px(space::SM)
                    .pb(space::SM)
                    .overflow_y_scroll()
                    .track_scroll(&self.activity.scroll)
                    .key_context(crate::commands::LIST_CONTEXT)
                    .children(rows)
                    .automation(Node::new(FEED, Role::List, "Activity")),
            )
            .into_any_element()
    }

    /// One entry's line.
    fn entry_row(
        &self,
        entry: &ActivityEntry,
        content: &Content,
        stop: Option<u64>,
        thumbs: Vec<ImageKey>,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let colors = cx.theme().colors;
        let place = entry.name.as_deref().map(|name| {
            content.vignette(name).map_or_else(
                || name.to_string(),
                |vignette| vignette.short_title().to_string(),
            )
        });
        let title = sentence(entry, content);
        // What the line does not draw, for the tooltip and automation: its
        // kind, its study, its author and its moment.
        let mut about: Vec<String> = vec![kind_word(entry)];
        about.extend(place);
        about.push(entry.actor.clone());
        about.extend(content::moment(entry.t.as_deref(), cx).map(|moment| moment.to_string()));
        let time = content::clock(entry.t.as_deref(), cx).unwrap_or_default();
        let (icon, hue) = glyph(entry);
        let ink = hue.map_or(colors.text_tertiary, |hue| colors.hue(hue).solid);
        let leading = div()
            .flex_none()
            .flex()
            .items_center()
            .gap(space::SM)
            .child(
                div()
                    .flex_none()
                    .w(FEED_TIME)
                    .font_family(ui::fonts::MONO)
                    .text_size(text::SMALL.0)
                    .text_color(colors.text_tertiary)
                    .child(time),
            )
            .child(Glyph::ROW.icon(icon, ink));
        let mark = match entry.kind() {
            ActivityKind::Change => entry
                .rev
                .as_deref()
                .map(|rev| super::board::short_rev(rev).to_string()),
            ActivityKind::Render => run_number(entry, content),
            _ => None,
        };
        let n = entry.n;
        let pictures: Vec<AnyElement> = thumbs
            .iter()
            .enumerate()
            .map(|(index, key)| {
                let picture = match content.image(key) {
                    Some(Load::Ready(image)) => img(image.clone())
                        .size_full()
                        .object_fit(ObjectFit::Cover)
                        .into_any_element(),
                    _ => div().size_full().into_any_element(),
                };
                div()
                    .flex_none()
                    .w(FEED_THUMB.0)
                    .h(FEED_THUMB.1)
                    .rounded(radius::TRACK)
                    .overflow_hidden()
                    .bg(colors.wash(colors.state.plate))
                    .child(picture)
                    .automation(Node::new(
                        format!("{}.{n}.thumb.{index}", ListKind::Feed.prefix()),
                        Role::Text,
                        key.file.clone(),
                    ))
                    .into_any_element()
            })
            .collect();
        let ends = div()
            .flex_none()
            .flex()
            .items_center()
            .gap(space::SM)
            .children(mark.map(|mark| {
                div()
                    .flex_none()
                    .font_family(ui::fonts::MONO)
                    .text_size(text::SMALL.0)
                    .text_color(colors.text_tertiary)
                    .child(mark)
            }))
            .children(pictures)
            .when_some(change_of(entry), |ends, (scene, rev)| {
                let on = |command: Command| {
                    Invocation::new(command)
                        .text("scene", scene.clone())
                        .text("change", rev.clone())
                };
                ends.child(self.action_button(
                    format!("{}.{n}.diff", ListKind::Feed.prefix()),
                    "Diff",
                    on(Command::ChangeDiff),
                    cx,
                ))
                .child(self.action_button(
                    format!("{}.{n}.revert", ListKind::Feed.prefix()),
                    "Revert",
                    on(Command::ChangeRevert),
                    cx,
                ))
            });
        let opens = entry_item(entry, content).is_some();
        ListRow::new(format!("{}.{n}", ListKind::Feed.prefix()), title)
            .size(ControlSize::Medium)
            .leading(leading)
            .subtitle(about.join(", "))
            .one_line()
            .accessory(ends)
            .selected(self.activity.opened == Some(n))
            .tab_stop(stop == Some(n))
            .disabled(!opens)
            .runs(Command::ActivityOpen, cx)
            .on_click(cx.listener(move |this, _, window, cx| {
                let open = Invocation::new(Command::ActivityOpen).text("entry", n.to_string());
                let _ = this.run(open, window, cx);
            }))
            .into_any_element()
    }

    /// Opens what the feed's entry `n` concerns: a study on its board, or
    /// the place a cost measured.
    pub(super) fn open_entry(&mut self, n: u64, window: &mut Window, cx: &mut Context<Self>) {
        let content = crate::library::content(cx);
        let Some(item) = content
            .feed
            .iter()
            .find(|entry| entry.n == n)
            .and_then(|entry| entry_item(entry, &content))
        else {
            return;
        };
        self.activity.opened = Some(n);
        // A deliverable's entry shows that deliverable.
        if item == Item::Deliverables
            && let Some(id) = content
                .feed
                .iter()
                .find(|entry| entry.n == n)
                .and_then(|entry| entry.deliverable.clone())
            && content
                .deliverables
                .ready()
                .is_some_and(|all| all.iter().any(|deliverable| deliverable.id == id))
        {
            self.deliverables.chosen = Some(id);
            self.deliverables.filter = crate::navigation::DeliverableFilter::All;
        }
        let study = matches!(item, Item::Study(_));
        self.open_item(&item, window, cx);
        self.focus_board = study;
    }

    /// Activity as `state.get` reports it.
    pub(super) fn activity_state(&self, cx: &App) -> Value {
        let content = crate::library::content(cx);
        let shown: Vec<u64> = self
            .shown_entries(&content)
            .iter()
            .map(|entry| entry.n)
            .collect();
        json!({
            "filter": self.activity.filter.key(),
            "entries": content.feed.len(),
            "shown": shown.len(),
            "newest": shown.first(),
            "opened": self.activity.opened,
            "thumbed": self.thumbed(&content),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::{brief, entry_item, sentence};
    use crate::library::fixture;
    use crate::navigation::Item;
    use service::model::ActivityEntry;

    /// A cost the feed records (`levelsmith.py game cost`) reads with the
    /// place's title and opens the place.
    #[test]
    fn a_cost_names_its_place_and_opens_it() {
        let content = fixture::recorded_content();
        let entry: ActivityEntry = serde_json::from_value(serde_json::json!({
            "n": 50, "t": "2026-12-18T05:42:10", "actor": "Fil de l'outil", "kind": "cost",
            "place": "d-moutier", "verdict": "under_floor", "worst_p99_ms": 32.725,
            "median_ms": 10.993, "worst_station": "Galerie haute",
        }))
        .unwrap();
        assert_eq!(
            sentence(&entry, &content),
            "Fil de l'outil measured Le Moutier de la reculée: under 60 fps, worst p99 32.7 ms"
        );
        assert_eq!(
            entry_item(&entry, &content),
            Some(Item::Zone("dedale/d-moutier".into()))
        );
        let elsewhere = ActivityEntry {
            place: Some("nowhere".into()),
            ..entry
        };
        assert_eq!(entry_item(&elsewhere, &content), None);
    }

    #[test]
    fn today_says_an_entry_in_brief() {
        let content = fixture::recorded_content();
        let said = |n: u64| {
            let entry = content.feed.iter().find(|entry| entry.n == n).unwrap();
            brief(entry, &content)
        };
        assert_eq!(said(0), "V04: render started");
        assert_eq!(said(1), "V04 rendered, 8 images");
        assert_eq!(
            said(4),
            "V06: varie les haies : tailles et verts différents"
        );
    }

    #[test]
    fn an_entry_reads_as_one_sentence() {
        let content = fixture::recorded_content();
        let said = |n: u64| {
            let entry = content.feed.iter().find(|entry| entry.n == n).unwrap();
            sentence(entry, &content)
        };
        assert_eq!(said(0), "Main (test) started a render of V04");
        assert_eq!(said(1), "Main (test) rendered V04: 8 images in 7.2 s");
        assert_eq!(
            said(4),
            "Main changed V06: varie les haies : tailles et verts différents"
        );
        assert_eq!(
            said(28),
            "Style doux written into moulin-de-la-basse-vive-masses, Le moulin de la Basse-Vive"
        );
    }

    /// A style's line read from its fields: the places by their titles,
    /// "no place" when the scene dresses none, never the core's French.
    #[test]
    fn a_style_written_into_no_place_says_so() {
        let content = fixture::recorded_content();
        let base = content.feed[28].clone();
        let into = |places: Vec<String>| service::model::ActivityEntry {
            style: Some("doux".into()),
            places: Some(places),
            detail: Some("doux -> aucun lieu".into()),
            ..base.clone()
        };
        assert_eq!(
            sentence(&into(Vec::new()), &content),
            "Style doux written into no place"
        );
        assert_eq!(
            sentence(
                &into(vec!["moulin-de-la-basse-vive-masses".into()]),
                &content
            ),
            "Style doux written into moulin-de-la-basse-vive-masses"
        );
    }

    /// An answer on a blind pair names both sides once the core does, and
    /// a verdict on a run says what it decided.
    #[test]
    fn a_pair_and_a_verdict_read_as_sentences() {
        let content = fixture::recorded_content();
        let base = content.feed[4].clone();
        let pair = service::model::ActivityEntry {
            kind_name: "pair".into(),
            actor: "joueur".into(),
            winner: Some("right".into()),
            view: Some("arrivee".into()),
            left_light: Some("matin-de-brume".into()),
            left_run: Some("20200101-000000-000".into()),
            right_light: Some("fin-d-apres-midi".into()),
            right_run: None,
            ..base.clone()
        };
        assert_eq!(
            sentence(&pair, &content),
            "joueur preferred fin-d-apres-midi over matin-de-brume on V06, arrivee"
        );
        let older = service::model::ActivityEntry {
            winner: Some("left".into()),
            left_light: None,
            ..pair.clone()
        };
        assert_eq!(
            sentence(&older, &content),
            "joueur answered a blind pair on V06, arrivee"
        );
        let verdict = service::model::ActivityEntry {
            kind_name: "verdict".into(),
            choice: Some("reprendre".into()),
            run: None,
            variant: Some("matin-de-brume".into()),
            view: Some("arrivee".into()),
            ..base
        };
        assert_eq!(
            sentence(&verdict, &content),
            format!(
                "{} sent V06 back for rework, on arrivee under matin-de-brume",
                verdict.actor
            )
        );
    }
}
