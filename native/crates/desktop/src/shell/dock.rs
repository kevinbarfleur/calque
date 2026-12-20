//! The dock under the viewport (`docs/screens.md`, "Dock"): Activity,
//! Changes, Runs, Jobs, Verdicts and Cost, as tabs over one panel.
//!
//! # Anatomy
//!
//! The dock is a band of tabs, the design system's pills with a count on
//! each, in the mockup's order: Activity, Changes, Runs, Walks, Jobs,
//! Verdicts, Cost and Log. Walks and Log are drawn disabled, their reason
//! in their tooltip, until the service serves their data (`dock.walks`,
//! `dock.log`). Hide or Show sits at the band's
//! end (`dock.toggle`, Mod+J).
//! Hidden, the band stays, so a tab is one click away; a tab chosen while
//! the dock is hidden shows it again. Its top edge is a resize handle like
//! the sidebar's (`grip`): dragged, it keeps the viewport's least height
//! above it; a double click gives back the default height
//! (`dock.reset_height`). The height, whether it shows and its tab are
//! remembered across launches (`crate::state`).
//!
//! # Tabs
//!
//! - **Activity**: the project's feed, newest first, with its filters
//!   (`activity`).
//! - **Changes**: the open scene's named changes, newest first, a line
//!   each: its id, its label, who made it and when, its count of
//!   operations. A change unfolds its operations (`changes.disclose`): a
//!   value set, from before to after, an entity added or removed, a key of
//!   the scene; the entities it touched are marked in the Outliner
//!   (`panel`). Revert, on the unfolded change, waits for write access
//!   (`change.revert`, slice 9).
//! - **Runs**: the open study's runs, newest first; a click shows the run
//!   on the board (`board.run`).
//! - **Jobs**: the service's queue of renders.
//! - **Verdicts**: over the list, the band that gives a verdict on the
//!   render the open study's board shows, on the whole run or on its light
//!   and view (`super::verdict`); then the verdicts given on the renders,
//!   newest first; a click opens the study (`tree.open`).
//! - **Cost**: the frame's cost an agent measured at every station of a
//!   place with the game's remote (`calque.py game cost`), against the
//!   game's budget, 144 frames per second as the goal and 60 as the floor.
//!   For an open zone or place, its last measure, station by station; for
//!   any other item, each measured place's last verdict, worst first, a
//!   click opening the place.
//!
//! The overview and the styles are pages without a dock: its commands are
//! refused there.

use super::Shell;
use super::content::{self, counted};
use super::grip::{self, Edge};
use super::live::millions;
use crate::commands::{Command, Invocation, Runs as _};
use crate::library::{Content, Load};
use crate::metrics::{CHANGE_ID, DOCK_FILTER_COUNTS, DOCK_MIN, DOCK_TABS};
use crate::navigation::{DockTab, Item, VerdictList, slug};
use crate::state::{DOCK_SHOWN, DOCK_TAB};
use crate::store;
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use serde_json::{Value, json};
use service::model::{
    Change, Choice, CostSweep, CostVerdict, JobState, StationSpikes, SweepWeather, TargetEstimate,
    TargetRow, Verdict,
};
use ui::automation::{Node, Role};
use ui::metrics::DIVIDER_GRIP;
use ui::tokens::{ControlSize, space, text};
use ui::{ActiveTheme as _, Automation as _, IconName, ListRow, Pill};

/// The automation id of the dock.
pub const DOCK: &str = "dock";
/// The automation id of its tabs.
pub const TABS: &str = "dock.tabs";

/// What the window keeps of the dock besides its store keys.
pub(super) struct Dock {
    /// Its height while it shows.
    pub height: Pixels,
}

impl Dock {
    pub fn new(height: Pixels) -> Self {
        Self { height }
    }
}

/// Whether the dock shows its content.
pub(super) fn shown(cx: &App) -> bool {
    store::get(&DOCK_SHOWN, cx)
}

/// The dock's open tab.
pub(super) fn tab(cx: &App) -> DockTab {
    store::get(&DOCK_TAB, cx)
}

/// A value of an operation, short enough for a line.
fn value_text(value: Option<&Value>) -> String {
    const LONGEST: usize = 60;
    let said = match value {
        None | Some(Value::Null) => "nothing".to_string(),
        Some(Value::String(text)) => text.clone(),
        Some(other) => other.to_string(),
    };
    if said.chars().count() > LONGEST {
        let cut: String = said.chars().take(LONGEST).collect();
        format!("{cut}…")
    } else {
        said
    }
}

/// One operation of a named change, as a line: what it set, added or
/// removed.
pub(super) fn op_line(op: &Value) -> String {
    let field = |name: &str| op.get(name).and_then(Value::as_str).unwrap_or("?");
    match field("op") {
        "set" => {
            let key = field("key");
            let before = op.get("before").and_then(|before| before.get(key));
            let after = op.get("after").and_then(|after| after.get(key));
            format!(
                "{}.{key}: {} → {}",
                field("id"),
                value_text(before),
                value_text(after)
            )
        }
        "add" => {
            let after = op.get("after");
            let kind = after
                .and_then(|after| after.get("kind"))
                .and_then(Value::as_str);
            let name = after
                .and_then(|after| after.get("name"))
                .and_then(Value::as_str);
            let mut said = format!("Adds {}", field("id"));
            if let Some(kind) = kind {
                said.push_str(&format!(" ({kind})"));
            }
            if let Some(name) = name {
                said.push_str(&format!(": {name}"));
            }
            said
        }
        "remove" => format!("Removes {}", field("id")),
        "scene" => format!(
            "Scene {}: {} → {}",
            field("key"),
            value_text(op.get("before")),
            value_text(op.get("after"))
        ),
        other => format!("An operation {other}"),
    }
}

/// The entities a change touched, by id.
pub(super) fn touched(change: &Change) -> impl Iterator<Item = &str> {
    change
        .ops
        .iter()
        .filter_map(|op| op.get("id").and_then(Value::as_str))
}

/// The place a zone or a place item names, by its folder's name.
fn place_name(item: &Item) -> Option<&str> {
    match item {
        Item::Zone(key) | Item::Place(key) => key.rsplit('/').next(),
        _ => None,
    }
}

/// A place's cost in one line: its worst station and its verdict.
/// A station on the reference PC, when the sweep is estimated there.
fn station_on_target(cost: &CostSweep, index: u32) -> Option<&TargetRow> {
    let target = cost.target_pc.as_ref().filter(|target| target.estimated)?;
    target.rows.iter().find(|row| row.index == index)
}

/// What a station's row says first for the reference PC: the line is cut at
/// the row's width, and the floor is judged there.
fn station_target_said(row: &TargetRow) -> String {
    format!(
        "Reference p99 {:.0} to {:.0} ms · here ",
        row.low.frame_ms_p99, row.high.frame_ms_p99
    )
}

/// Where a station's hitches came from, in a few words: the sources of the
/// p99's excess over the median, largest first.
fn spikes_said(spikes: &StationSpikes) -> String {
    if spikes.count == 0 {
        return "no hitches".to_string();
    }
    let share = spikes.share_of_p99;
    let mut parts = [
        ("GPU", share.gpu),
        ("CPU", share.cpu),
        ("outside the frame", share.outside),
    ];
    parts.sort_by(|a, b| b.1.total_cmp(&a.1));
    let sources: Vec<String> = parts
        .iter()
        .filter(|(_, part)| *part >= 0.05)
        .map(|(name, part)| format!("{name} {:.0} %", part * 100.0))
        .collect();
    let noun = if spikes.count == 1 {
        "hitch"
    } else {
        "hitches"
    };
    if sources.is_empty() {
        return format!("{} {noun}", spikes.count);
    }
    format!("{} {noun}, p99 from {}", spikes.count, sources.join(", "))
}

/// What the estimate's method adds to the reference PC's line: an older
/// sweep scaled its whole frame, hitches outside the GPU included.
fn method_note(target: &TargetEstimate) -> &'static str {
    match target.method.as_deref() {
        Some("whole_frame") => {
            " (an older sweep: the whole frame scaled, hitches outside the GPU included)"
        }
        Some("mixed") => " (some stations scaled whole, recorded before the GPU's p99)",
        _ => "",
    }
}

/// The sweep on the reference PC, as the core estimates it: a sweep at
/// another screen size says why it is not estimated.
fn target_line(cost: &CostSweep) -> Option<String> {
    let target = cost.target_pc.as_ref()?;
    if !target.estimated {
        return Some(format!(
            "On the reference PC ({}): not estimated, {}",
            target.pc,
            target.why.as_deref().unwrap_or("no reason given")
        ));
    }
    let worst = target.worst.as_ref()?;
    let verdict = target.verdict.unwrap_or(CostVerdict::Other);
    let under = target
        .stations_under_floor
        .map(|n| format!(", {n} of {} stations under 60 fps", cost.rows.len()))
        .unwrap_or_default();
    Some(format!(
        "On the reference PC ({}), estimated: {}, worst p99 {:.1} to {:.1} ms at {}, bound by its {}{under}{}",
        target.pc,
        verdict.words(),
        worst.frame_ms_p99_low,
        worst.frame_ms_p99_high,
        worst.id,
        worst.bound.to_uppercase(),
        method_note(target),
    ))
}

/// What a sweep the display held says first: its figures are the screen's
/// period, not the place's cost.
fn paced_line(cost: &CostSweep) -> Option<String> {
    let paced = cost.paced.as_ref()?;
    Some(format!(
        "Not a measure: the display held {} of {} stations at the screen's rate, so their frame is \
         its period, not the place's cost. Sweep again in a new game.",
        paced.stations.len(),
        paced.of
    ))
}

fn sweep_line(cost: &CostSweep) -> String {
    let worst = cost.worst.name.as_deref().unwrap_or(&cost.worst.id);
    let weather = cost
        .weather
        .as_ref()
        .map(|w| format!(" · {}", weather_words(w)))
        .unwrap_or_default();
    format!(
        "Worst p99 {:.1} ms at {worst}, {} · median of the {} stations {:.1} ms{weather}",
        cost.worst_p99_ms,
        cost.verdict.words(),
        cost.rows.len(),
        cost.median_of_medians_ms,
    )
}

/// The weather of a sweep in a few words: its condition, the rain and the
/// wet ground when there are any, and whether it stood still.
fn weather_words(weather: &SweepWeather) -> String {
    let mut said = format!("weather {}", weather.condition);
    if weather.rain >= 0.005 {
        said += &format!(", rain {:.0} %", weather.rain * 100.0);
    }
    if weather.wet >= 0.005 {
        said += &format!(", ground wet {:.0} %", weather.wet * 100.0);
    }
    said += if weather.held { ", held" } else { ", not held" };
    said
}

/// What a cadence's other size says of the shown sweep: the reception
/// checklist measures a place at 1920×1080 and at 640×360, and the ratio of
/// their medians tells whether the cost follows the pixels or the geometry
/// (the thresholds of `remote.cadence`: 1.15 and 1.5).
fn cadence_note(shown: &CostSweep, measured: &[&CostSweep]) -> Option<String> {
    let id = shown.cadence.as_deref()?;
    let other: &CostSweep = measured
        .iter()
        .find(|cost| cost.cadence.as_deref() == Some(id) && cost.resolution != shown.resolution)?;
    let pixels = |cost: &CostSweep| f64::from(cost.resolution.0) * f64::from(cost.resolution.1);
    let (big, small) = if pixels(shown) >= pixels(other) {
        (shown, other)
    } else {
        (other, shown)
    };
    let ratio = big.median_of_medians_ms / small.median_of_medians_ms.max(1e-6);
    let follows = if ratio <= 1.15 {
        "the geometry"
    } else if ratio >= 1.5 {
        "the pixels"
    } else {
        "the pixels and the geometry"
    };
    Some(format!(
        "at {}×{}: median {:.1} ms, worst p99 {:.1} ms · the cost follows {follows} \
         (×{ratio:.2} for ×{:.0} pixels)",
        other.resolution.0,
        other.resolution.1,
        other.median_of_medians_ms,
        other.worst_p99_ms,
        pixels(big) / pixels(small),
    ))
}

fn choice_word(choice: Choice) -> &'static str {
    match choice {
        Choice::Keep => "Keep",
        Choice::Rework => "Rework",
        Choice::Reject => "Reject",
        Choice::Other => "Verdict",
    }
}

fn job_word(state: JobState) -> &'static str {
    match state {
        JobState::Waiting => "Waiting",
        JobState::Rendering => "Rendering",
        JobState::Done => "Done",
        JobState::Failed => "Failed",
        JobState::Other => "Unknown state",
    }
}

impl Shell {
    /// Hides the dock's content, or shows it again.
    pub(super) fn toggle_dock(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let hide = shown(cx);
        if hide && self.list_holder() == Some(crate::navigation::ListKind::Feed) {
            window.focus(&self.focus, cx);
        }
        store::set(&DOCK_SHOWN, !hide, cx);
    }

    /// Shows a tab, and the dock with it.
    pub(super) fn show_dock_tab(&mut self, tab: DockTab, cx: &mut Context<Self>) {
        store::set(&DOCK_TAB, tab, cx);
        if !shown(cx) {
            store::set(&DOCK_SHOWN, true, cx);
        }
    }

    /// Follows the pointer that drags the dock's top edge, at `y` in the
    /// window.
    pub(super) fn drag_dock(&mut self, y: Pixels) {
        let height = self.layout.dock_top(px(0.)) - y;
        self.dock.height = height.clamp(DOCK_MIN, self.layout.dock_room());
    }

    /// The height the dock takes in this frame.
    pub(super) fn dock_height(&self, cx: &App) -> Pixels {
        if shown(cx) {
            self.dock
                .height
                .clamp(DOCK_MIN, self.layout.dock_room())
                .max(DOCK_TABS)
        } else {
            DOCK_TABS
        }
    }

    /// The dock of `item`.
    pub(super) fn dock_view(
        &mut self,
        item: &Item,
        content: &Content,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let colors = cx.theme().colors;
        let open = shown(cx);
        let tab = tab(cx);
        let height = self.dock_height(cx);
        let body = open.then(|| match tab {
            DockTab::Activity => self.activity_body(content, cx),
            DockTab::Changes => self.changes_body(item, content, cx),
            DockTab::Runs => self.runs_body(item, content, cx),
            DockTab::Jobs => self.jobs_body(content, cx),
            DockTab::Verdicts => self.verdicts_body(content, window, cx),
            DockTab::Cost => self.cost_body(item, content, cx),
        });
        div()
            .relative()
            .flex_none()
            .h(height)
            .w_full()
            .flex()
            .flex_col()
            .border_t_1()
            .border_color(colors.hairline())
            .bg(colors.surface)
            .child(self.dock_band(item, content, open, tab, cx))
            .children(body)
            .children(open.then(|| self.dock_edge(window, cx)))
            .automation(
                Node::new(DOCK, Role::Region, "Dock")
                    .value(if open { tab.key() } else { "hidden" })
                    .expanded(open),
            )
            .into_any_element()
    }

    /// The dock's top edge, dragged to resize it.
    fn dock_edge(&self, window: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        let node = Node::new("dock.edge", Role::Splitter, "Resize the dock")
            .value(format!("{:.0}", self.dock_height(cx).as_f32()))
            .command(Command::DockResetHeight.id());
        let press = cx.listener(|this, event: &MouseDownEvent, window, cx| {
            if event.click_count >= 2 {
                let _ = this.run(Invocation::new(Command::DockResetHeight), window, cx);
            } else {
                this.resizing = Some(super::Resize::Dock);
            }
            cx.notify();
        });
        let dragged = self.resizing == Some(super::Resize::Dock);
        grip::grip("dock-edge", Edge::Level, node, dragged, press, window, cx)
            .top(-(DIVIDER_GRIP / 2.))
            .into_any_element()
    }

    /// The band of tabs, and Hide or Show.
    fn dock_band(
        &self,
        item: &Item,
        content: &Content,
        open: bool,
        chosen: DockTab,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let counts = |tab: DockTab| -> usize {
            match tab {
                DockTab::Activity => content.feed.len(),
                DockTab::Changes => super::tree::history(item, content).map_or(0, |h| h.len()),
                DockTab::Runs => item
                    .study()
                    .map_or(0, |name| super::board::runs_of(name, content).len()),
                DockTab::Jobs => content.active_jobs(),
                DockTab::Verdicts => content.verdicts.ready().map_or(0, |v| v.len()),
                // The open place's stations measured, or the places measured.
                DockTab::Cost => content
                    .costs
                    .ready()
                    .map_or(0, |costs| match place_name(item) {
                        Some(place) => costs
                            .iter()
                            .rev()
                            .find(|cost| cost.place == place)
                            .map_or(0, |cost| cost.rows.len()),
                        None => costs
                            .iter()
                            .map(|cost| cost.place.as_str())
                            .collect::<std::collections::HashSet<_>>()
                            .len(),
                    }),
            }
        };
        // The mockup's order: the tabs whose data is not served yet sit where
        // they will be, disabled with their reason.
        let mut tabs: Vec<AnyElement> = Vec::new();
        for tab in DockTab::ALL {
            // Hidden, no tab shows: none is selected.
            let selected = open && tab == chosen;
            tabs.push(
                Pill::new(format!("{TABS}.{}", tab.key()), tab.label())
                    .count(counts(tab))
                    .selected(selected)
                    .runs(Command::DockTab, cx)
                    .on_click(cx.listener(move |this, _, window, cx| {
                        let show = Invocation::new(Command::DockTab).text("tab", tab.key());
                        let _ = this.run(show, window, cx);
                    }))
                    .into_any_element(),
            );
            if tab == DockTab::Runs {
                tabs.push(self.unserved_tab("walks", "Walks", Command::DockWalks, cx));
            }
        }
        tabs.push(self.unserved_tab("log", "Log", Command::DockLog, cx));
        let label = if open { "Hide" } else { "Show" };
        div()
            .flex_none()
            .h(DOCK_TABS)
            .w_full()
            .flex()
            .items_center()
            .gap(space::MD)
            .px(space::LG)
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .flex()
                    .items_center()
                    .gap(space::XS)
                    .overflow_hidden()
                    .children(tabs)
                    .automation(Node::new(TABS, Role::Region, "Dock").value(if open {
                        chosen.label()
                    } else {
                        "hidden"
                    })),
            )
            .child(
                Pill::new("dock.toggle", label)
                    .tooltip(if open {
                        "Hide the dock"
                    } else {
                        "Show the dock"
                    })
                    .runs(Command::DockToggle, cx)
                    .on_click(cx.listener(|this, _, window, cx| {
                        let _ = this.run(Invocation::new(Command::DockToggle), window, cx);
                    })),
            )
    }

    /// A tab whose data the service does not serve yet: disabled, its
    /// command's reason in its tooltip.
    fn unserved_tab(
        &self,
        key: &str,
        label: &'static str,
        command: Command,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let reason = self.refusal(command, cx);
        Pill::new(format!("{TABS}.{key}"), label)
            .disabled(reason.is_some())
            .when_some(reason, |pill, reason| {
                pill.tooltip(format!("{label}\n{reason}"))
            })
            .runs(command, cx)
            .on_click(cx.listener(move |this, _, window, cx| {
                let _ = this.run(Invocation::new(command), window, cx);
            }))
            .into_any_element()
    }

    /// A tab's scrolling list.
    pub(super) fn dock_list(
        &self,
        id: &'static str,
        label: &'static str,
        rows: Vec<AnyElement>,
        scroll: Option<&ScrollHandle>,
    ) -> AnyElement {
        div()
            .id(id)
            .flex_1()
            .min_h_0()
            .flex()
            .flex_col()
            .px(space::SM)
            .pb(space::SM)
            .overflow_y_scroll()
            .when_some(scroll, |list, scroll| list.track_scroll(scroll))
            .children(rows)
            .automation(Node::new(id, Role::List, label))
            .into_any_element()
    }

    /// What a tab says in place of its rows.
    pub(super) fn dock_note(
        &self,
        id: &'static str,
        note: impl Into<SharedString>,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let colors = cx.theme().colors;
        let note: SharedString = note.into();
        div()
            .flex_1()
            .min_h_0()
            .flex()
            .items_center()
            .justify_center()
            .px(space::XXL)
            .child(
                div()
                    .text_center()
                    .text_color(colors.text_secondary)
                    .child(note.clone())
                    .automation(Node::new(id, Role::Status, note)),
            )
            .into_any_element()
    }

    /// Changes: the open scene's named changes, newest first.
    fn changes_body(&self, item: &Item, content: &Content, cx: &mut Context<Self>) -> AnyElement {
        let Some(name) = item.study() else {
            return self.dock_note(
                "dock.changes.empty",
                "No data scene is served for this place yet: its changes are not named.",
                cx,
            );
        };
        let Some(place) = content.place(name) else {
            return self.dock_note("dock.changes.empty", "Reading the changes.", cx);
        };
        if let Some(waiting) = content::waiting_on(content, &place.scene)
            .or_else(|| content::waiting_on(content, &place.history))
        {
            return self.detail_waiting(
                "dock.changes",
                &waiting,
                "Reading the changes",
                content,
                cx,
            );
        }
        let Some(history) = super::tree::history(item, content) else {
            return self.dock_note("dock.changes.empty", super::panel::RECIPE, cx);
        };
        if history.is_empty() {
            return self.dock_note("dock.changes.empty", "No named change yet.", cx);
        }
        let colors = cx.theme().colors;
        let disclosed = self.panel.disclosed_in(name);
        let reveal = self.panel.reveal_change.take();
        let mut rows: Vec<AnyElement> = Vec::new();
        for change in history.iter().rev() {
            let open = disclosed.contains(&change.id);
            // One line, as the mockup draws it: the change's id in the
            // monospace face, its label, then who made it and when, its count
            // of operations, and Revert on the change unfolded.
            let mut by = vec![change.actor.clone()];
            if let Some(moment) = content::moment(change.t.as_deref(), cx) {
                by.push(moment.to_string());
            }
            let by = by.join(" · ");
            let row_id = format!("dock.changes.{}", slug(&change.id));
            let ends = div()
                .flex_none()
                .flex()
                .items_center()
                .gap(space::LG)
                .text_size(text::SMALL.0)
                .line_height(text::SMALL.1)
                .text_color(colors.text_tertiary)
                .child(by.clone())
                .child(counted(change.ops.len(), "op", "ops"))
                .when(open, |ends| {
                    ends.child(self.action_button(
                        format!("{row_id}.revert"),
                        "Revert",
                        Invocation::new(Command::ChangeRevert).text("change", change.id.clone()),
                        cx,
                    ))
                });
            let id = change.id.clone();
            let toggle_id = change.id.clone();
            let view = cx.entity();
            rows.push(
                ListRow::new(row_id.clone(), change.label.clone())
                    .size(ControlSize::Medium)
                    .leading(
                        div()
                            .flex_none()
                            .w(CHANGE_ID)
                            .font_family(ui::fonts::MONO)
                            .text_size(text::SMALL.0)
                            .text_color(colors.text_tertiary)
                            .child(change.id.clone()),
                    )
                    .subtitle(format!(
                        "{}, {by}, {}",
                        change.id,
                        counted(change.ops.len(), "operation", "operations")
                    ))
                    .one_line()
                    .accessory(ends)
                    .disclosure(open)
                    .on_toggle(move |_, window, cx| {
                        let disclose = Invocation::new(Command::ChangesDisclose)
                            .text("change", toggle_id.clone());
                        view.update(cx, |this, cx| {
                            let _ = this.run(disclose, window, cx);
                        });
                    })
                    .runs(Command::ChangesDisclose, cx)
                    .on_click(cx.listener(move |this, _, window, cx| {
                        let disclose =
                            Invocation::new(Command::ChangesDisclose).text("change", id.clone());
                        let _ = this.run(disclose, window, cx);
                    }))
                    .into_any_element(),
            );
            if open {
                if reveal.as_deref() == Some(change.id.as_str()) {
                    self.panel.changes_scroll.scroll_to_item(rows.len());
                }
                let lines = change.ops.iter().enumerate().map(|(index, op)| {
                    let said = op_line(op);
                    div()
                        .min_w_0()
                        .truncate()
                        .child(said.clone())
                        .automation(Node::new(format!("{row_id}.op.{index}"), Role::Text, said))
                });
                rows.push(
                    div()
                        .flex()
                        .flex_col()
                        .gap(space::XS)
                        .pl(space::XXL)
                        .pr(space::LG)
                        .pb(space::SM)
                        .font_family(ui::fonts::MONO)
                        .text_size(text::SMALL.0)
                        .line_height(text::SMALL.1)
                        .text_color(colors.text_secondary)
                        .children(lines)
                        .into_any_element(),
                );
            }
        }
        self.dock_list(
            "dock.changes",
            "Named changes",
            rows,
            Some(&self.panel.changes_scroll),
        )
    }

    /// Runs: the open study's runs, newest first.
    fn runs_body(&self, item: &Item, content: &Content, cx: &mut Context<Self>) -> AnyElement {
        let Some(name) = item.study() else {
            return self.dock_note(
                "dock.runs.empty",
                "Nothing renders this place yet: only a study has runs.",
                cx,
            );
        };
        let runs = content
            .place(name)
            .map_or(Load::Loading, |place| place.runs.clone());
        if let Some(waiting) = content::waiting_on(content, &runs) {
            return self.detail_waiting("dock.runs", &waiting, "Reading the runs", content, cx);
        }
        let Some(runs) = runs.ready().cloned() else {
            return self.dock_note("dock.runs.empty", "Reading the runs.", cx);
        };
        if runs.is_empty() {
            return self.dock_note("dock.runs.empty", "This study has no run yet.", cx);
        }
        let shown = self.board_run(name, content);
        let count = runs.len();
        let mut rows = Vec::new();
        for (index, run) in runs.iter().enumerate() {
            let title = content::run_moment(&run.run, run.t.as_deref(), cx)
                .map(|moment| format!("Run {} of {count}, {moment}", count - index))
                .unwrap_or_else(|| run.run.clone());
            let mut second = Vec::new();
            second.extend(run.label.clone().filter(|label| !label.trim().is_empty()));
            if index == 0 {
                second.push("Latest".to_string());
            }
            if run.ok == Some(false) {
                second.push("Failed".to_string());
            }
            second.extend(super::board::unfinished(run, index).map(str::to_string));
            second.push(counted(run.images.len(), "image", "images"));
            if let Some(seconds) = run.seconds {
                second.push(format!("{seconds:.0} s"));
            }
            second.extend(run.actor.clone());
            let key = run.run.clone();
            rows.push(
                ListRow::new(format!("dock.runs.{}", slug(&run.run)), title)
                    .size(ControlSize::Large)
                    .icon(IconName::Images)
                    .subtitle(second.join(", "))
                    .when_some(run.rev.as_deref(), |row, rev| {
                        row.trailing(super::board::short_rev(rev).to_string())
                    })
                    .selected(shown.as_deref() == Some(run.run.as_str()))
                    .runs(Command::BoardRun, cx)
                    .on_click(cx.listener(move |this, _, window, cx| {
                        let pick = Invocation::new(Command::BoardRun).text("run", key.clone());
                        let _ = this.run(pick, window, cx);
                    }))
                    .into_any_element(),
            );
        }
        self.dock_list("dock.runs", "Runs", rows, None)
    }

    /// Jobs: the service's queue.
    fn jobs_body(&self, content: &Content, cx: &mut Context<Self>) -> AnyElement {
        if let Some(waiting) = content::waiting_on(content, &content.jobs) {
            return self.detail_waiting("dock.jobs", &waiting, "Reading the jobs", content, cx);
        }
        let jobs = content.jobs.ready().cloned().unwrap_or_default();
        if jobs.is_empty() {
            return self.dock_note("dock.jobs.empty", "No job in the queue.", cx);
        }
        let mut rows = Vec::new();
        for job in jobs.iter().rev() {
            let title = content.vignette(&job.name).map_or_else(
                || job.name.clone(),
                |vignette| vignette.short_title().to_string(),
            );
            let mut second = vec![job_word(job.state).to_string()];
            second.extend(job.actor.clone());
            second.extend(job.error.clone());
            rows.push(
                ListRow::new(format!("dock.jobs.{}", slug(&job.id)), title)
                    .size(ControlSize::Large)
                    .icon(IconName::Image)
                    .subtitle(second.join(", "))
                    .when_some(content::moment(job.t.as_deref(), cx), |row, moment| {
                        row.trailing(moment)
                    })
                    .into_any_element(),
            );
        }
        self.dock_list("dock.jobs", "Jobs", rows, None)
    }

    /// Verdicts: the band that gives one on the render shown, over the
    /// verdicts given, newest first.
    fn verdicts_body(
        &self,
        content: &Content,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let band = self.verdict_band(content, window, cx);
        let lists = self.verdict_lists(content, cx);
        let list = match self.verdict.list {
            VerdictList::Verdicts => self.verdicts_list(content, cx),
            VerdictList::Pairs => self.pairs_list(content, cx),
        };
        div()
            .flex_1()
            .min_h_0()
            .flex()
            .flex_col()
            .child(band)
            .child(lists)
            .child(list)
            .into_any_element()
    }

    /// Verdicts and Blind pairs, as chips with their counts.
    fn verdict_lists(&self, content: &Content, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        // On a narrow dock the chips drop their counts rather than spill.
        let counts = self.viewport_width() >= DOCK_FILTER_COUNTS;
        let chips: Vec<AnyElement> = VerdictList::ALL
            .into_iter()
            .map(|list| {
                let count = match list {
                    VerdictList::Verdicts => content.verdicts.ready().map(|all| all.len()),
                    VerdictList::Pairs => content.pairs.ready().map(|all| all.len()),
                };
                Pill::new(format!("dock.verdicts.lists.{}", list.key()), list.label())
                    .when_some(count.filter(|_| counts), |pill, count| pill.count(count))
                    .selected(self.verdict.list == list)
                    .runs(Command::VerdictsShow, cx)
                    .on_click(cx.listener(move |this, _, window, cx| {
                        let pick = Invocation::new(Command::VerdictsShow).text("list", list.key());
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
            .pt(space::SM)
            .children(chips)
            .automation(
                Node::new("dock.verdicts.lists", Role::Region, "List")
                    .value(self.verdict.list.label()),
            )
    }

    /// The answers on blind pairs, newest first: the study and the view,
    /// then what was preferred over what, by whom, with the note.
    fn pairs_list(&self, content: &Content, cx: &mut Context<Self>) -> AnyElement {
        if let Some(waiting) = content::waiting_on(content, &content.pairs) {
            return self.detail_waiting(
                "dock.pairs",
                &waiting,
                "Reading the blind pairs",
                content,
                cx,
            );
        }
        let answers: Vec<service::model::PairAnswer> = content
            .pairs
            .ready()
            .map(|answers| answers.iter().rev().cloned().collect())
            .unwrap_or_default();
        if answers.is_empty() {
            return self.dock_note(
                "dock.pairs.empty",
                "No blind pair answered yet. Blind pairs, at the top right of a study's board, \
                 shows two renders of one view without saying which is which.",
                cx,
            );
        }
        let studies = super::tree::study_names(content);
        let mut rows = Vec::new();
        for (index, answer) in answers.iter().enumerate() {
            let name = answer.left.name.clone();
            let place = content.vignette(&name).map_or_else(
                || name.clone(),
                |vignette| vignette.short_title().to_string(),
            );
            let numbered = super::pair::numbered_runs(&name, content);
            let mut second = vec![
                super::pair::choice_said(answer, &numbered),
                answer.actor.clone(),
            ];
            if !answer.note.is_empty() {
                second.push(answer.note.clone());
            }
            let item = Item::Study(name.clone()).key();
            let listed = studies.contains(&name);
            rows.push(
                ListRow::new(
                    format!("dock.pairs.{index}"),
                    format!("{place}, {}", answer.left.view),
                )
                .size(ControlSize::Large)
                .icon(match answer.winner {
                    service::model::Winner::Left | service::model::Winner::Right => {
                        IconName::Columns2
                    }
                    _ => IconName::Equal,
                })
                .subtitle(second.join(", "))
                .when_some(content::moment(answer.t.as_deref(), cx), |row, moment| {
                    row.trailing(moment)
                })
                .disabled(!listed)
                .runs(Command::TreeOpen, cx)
                .on_click(cx.listener(move |this, _, window, cx| {
                    let open = Invocation::new(Command::TreeOpen).text("item", item.clone());
                    if this.run(open, window, cx).is_ok() {
                        this.focus_board = true;
                    }
                }))
                .into_any_element(),
            );
        }
        self.dock_list("dock.pairs", "Blind pairs", rows, None)
    }

    /// The verdicts given, newest first.
    fn verdicts_list(&self, content: &Content, cx: &mut Context<Self>) -> AnyElement {
        if let Some(waiting) = content::waiting_on(content, &content.verdicts) {
            return self.detail_waiting(
                "dock.verdicts",
                &waiting,
                "Reading the verdicts",
                content,
                cx,
            );
        }
        let verdicts: Vec<Verdict> = content
            .verdicts
            .ready()
            .map(|verdicts| verdicts.iter().rev().cloned().collect())
            .unwrap_or_default();
        if verdicts.is_empty() {
            return self.dock_note(
                "dock.verdicts.empty",
                "No verdict yet. Verdicts given on the renders appear here.",
                cx,
            );
        }
        let studies = super::tree::study_names(content);
        let mut rows = Vec::new();
        for (index, verdict) in verdicts.iter().enumerate() {
            let place = content.vignette(&verdict.name).map_or_else(
                || verdict.name.clone(),
                |vignette| vignette.short_title().to_string(),
            );
            let mut second: Vec<String> = Vec::new();
            second.extend(verdict.light.clone());
            second.extend(verdict.view.clone());
            second.push(verdict.actor.clone());
            if !verdict.note.is_empty() {
                second.push(verdict.note.clone());
            }
            let item = Item::Study(verdict.name.clone()).key();
            let listed = studies.contains(&verdict.name);
            rows.push(
                ListRow::new(
                    format!("dock.verdicts.{index}"),
                    format!("{}: {place}", choice_word(verdict.choice)),
                )
                .size(ControlSize::Large)
                // The glyphs of Keep, Rework and Reject, as on their buttons.
                .icon(match verdict.choice {
                    Choice::Keep => IconName::Check,
                    Choice::Rework => IconName::RotateCcw,
                    Choice::Reject => IconName::X,
                    Choice::Other => IconName::CircleCheck,
                })
                .subtitle(second.join(", "))
                .when_some(content::moment(verdict.t.as_deref(), cx), |row, moment| {
                    row.trailing(moment)
                })
                .disabled(!listed)
                .runs(Command::TreeOpen, cx)
                .on_click(cx.listener(move |this, _, window, cx| {
                    let open = Invocation::new(Command::TreeOpen).text("item", item.clone());
                    if this.run(open, window, cx).is_ok() {
                        this.focus_board = true;
                    }
                }))
                .into_any_element(),
            );
        }
        self.dock_list("dock.verdicts", "Verdicts", rows, None)
    }

    /// Cost: for an open zone or place, its last measure station by
    /// station; elsewhere, each measured place's last verdict.
    fn cost_body(&self, item: &Item, content: &Content, cx: &mut Context<Self>) -> AnyElement {
        if let Some(waiting) = content::waiting_on(content, &content.costs) {
            return self.detail_waiting("dock.cost", &waiting, "Reading the costs", content, cx);
        }
        let costs = content.costs.ready().cloned().unwrap_or_default();
        let colors = cx.theme().colors;
        let hue = |verdict: CostVerdict| -> Option<Hsla> {
            match verdict {
                CostVerdict::Goal => Some(colors.hue(ui::Status::Success).solid),
                CostVerdict::Between => Some(colors.hue(ui::Status::Waiting).solid),
                CostVerdict::UnderFloor => Some(colors.hue(ui::Status::Danger).solid),
                _ => None,
            }
        };
        if let Some(place) = place_name(item) {
            let measured: Vec<&CostSweep> =
                costs.iter().filter(|cost| cost.place == place).collect();
            let Some(last) = measured.last() else {
                return self.dock_note(
                    "dock.cost.empty",
                    "This place's cost is not measured yet. An agent measures every station \
                     at the reception checklist's two sizes with `calque.py game cadence`; \
                     Measure in Live gives the view in front of you.",
                    cx,
                );
            };
            let mut rows = vec![self.cost_summary(last, &measured, cx)];
            for row in &last.rows {
                let station = row.name.as_deref().unwrap_or(row.id.as_str());
                // The floor is judged on the reference PC: when the sweep is
                // estimated there, the dot and the verdict are the reference's.
                let target = station_on_target(last, row.index);
                let verdict = target.map_or(row.verdict, |target| target.verdict);
                let trailing = match target {
                    Some(target) => format!("{} on the reference", target.verdict.words()),
                    None => row.verdict.words().to_string(),
                };
                rows.push(
                    ListRow::new(
                        format!("dock.cost.{}", slug(&row.id)),
                        format!("{}. {station}", row.index + 1),
                    )
                    .size(ControlSize::Large)
                    .when_some(hue(verdict), |row, ink| row.indicator(ink))
                    .subtitle(format!(
                        "{}{:.1} ms median · {:.1} ms p99 · GPU {:.1} ms · CPU {:.1} ms · {} draw \
                         calls{} · {} primitives",
                        target.map(station_target_said).unwrap_or_default(),
                        row.frame_ms_median,
                        row.frame_ms_p99,
                        row.gpu_ms_median,
                        row.cpu_ms_median,
                        row.draw_calls as u64,
                        row.shadow_draw_calls
                            .map(|shadows| format!(", {} for shadows", shadows as u64))
                            .unwrap_or_default(),
                        millions(row.primitives),
                    ) + &row
                        .spikes
                        .as_ref()
                        .map(|spikes| format!(" \u{b7} {}", spikes_said(spikes)))
                        .unwrap_or_default())
                    .trailing(trailing)
                    .into_any_element(),
                );
            }
            return self.dock_list("dock.cost", "Cost", rows, None);
        }
        // Each measured place, its last measure, worst first.
        let mut last: Vec<&CostSweep> = Vec::new();
        for cost in costs.iter().rev() {
            if !last.iter().any(|known| known.place == cost.place) {
                last.push(cost);
            }
        }
        if last.is_empty() {
            return self.dock_note(
                "dock.cost.empty",
                "No place's cost is measured yet. An agent measures a place at every station \
                 with `calque.py game cost`.",
                cx,
            );
        }
        last.sort_by(|a, b| b.worst_p99_ms.total_cmp(&a.worst_p99_ms));
        let mut rows = Vec::new();
        for cost in last {
            let known = super::tree::place_item(content, &cost.place);
            let title = known
                .as_ref()
                .map_or_else(|| cost.place.clone(), |(_, title)| title.clone());
            let open = known.map(|(item, _)| item.key());
            // The floor is judged on the reference PC when the sweep is
            // estimated there.
            let on_target = cost
                .target_pc
                .as_ref()
                .filter(|target| target.estimated)
                .and_then(|target| target.verdict);
            let said = match on_target {
                Some(verdict) => format!(
                    "{} · {} on the reference",
                    sweep_line(cost),
                    verdict.words()
                ),
                None => sweep_line(cost),
            };
            rows.push(
                ListRow::new(format!("dock.cost.{}", slug(&cost.place)), title)
                    .size(ControlSize::Large)
                    .when_some(hue(on_target.unwrap_or(cost.verdict)), |row, ink| {
                        row.indicator(ink)
                    })
                    .subtitle(said)
                    .when_some(content::moment(cost.t.as_deref(), cx), |row, moment| {
                        row.trailing(moment)
                    })
                    .disabled(open.is_none())
                    .runs(Command::TreeOpen, cx)
                    .on_click(cx.listener(move |this, _, window, cx| {
                        if let Some(item) = open.clone() {
                            let open = Invocation::new(Command::TreeOpen).text("item", item);
                            let _ = this.run(open, window, cx);
                        }
                    }))
                    .into_any_element(),
            );
        }
        self.dock_list("dock.cost", "Cost", rows, None)
    }

    /// The head of a place's cost: its verdict and where it was measured.
    fn cost_summary(
        &self,
        cost: &CostSweep,
        measured: &[&CostSweep],
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let colors = cx.theme().colors;
        let count = measured.len();
        let mut said = vec![sweep_line(cost)];
        said.push(format!(
            "{}×{}, vsync off",
            cost.resolution.0, cost.resolution.1
        ));
        said.extend(cadence_note(cost, measured));
        if let Some(adapter) = cost.adapter.as_deref() {
            said.push(adapter.rsplit(" | ").next().unwrap_or(adapter).to_string());
        }
        if let Some(commit) = cost.commit.as_deref() {
            let modified = if cost.modified == Some(true) {
                ", modified"
            } else {
                ""
            };
            said.push(format!("commit {commit}{modified}"));
        }
        said.push(format!("by {}", cost.actor));
        if count > 1 {
            said.push(counted(count, "measure", "measures"));
        }
        let line = said.join(" · ");
        let target = target_line(cost).map(|target| {
            div().child(target.clone()).automation(
                Node::new("dock.cost.target", Role::Status, "Reference PC").value(target),
            )
        });
        let paced = paced_line(cost).map(|said| {
            div()
                .text_color(colors.hue(ui::Status::Danger).solid)
                .child(said.clone())
                .automation(Node::new("dock.cost.paced", Role::Status, "Not a measure").value(said))
        });
        div()
            .px(space::SM)
            .py(space::XS)
            .flex()
            .flex_col()
            .text_size(text::SMALL.0)
            .line_height(text::SMALL.1)
            .text_color(colors.text_secondary)
            .child(
                div()
                    .child(line.clone())
                    .automation(Node::new("dock.cost.summary", Role::Status, "Cost").value(line)),
            )
            .children(paced)
            .children(target)
            .into_any_element()
    }

    /// The dock as `state.get` reports it.
    pub(super) fn dock_state(&self, cx: &App) -> Value {
        json!({
            "shown": shown(cx),
            "tab": tab(cx).key(),
            "height": self.dock.height.as_f32(),
            "drawn": self.dock_height(cx).as_f32(),
            "has_dock": crate::navigation::current(cx).has_viewport(),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::{
        cadence_note, op_line, paced_line, spikes_said, station_on_target, station_target_said,
        sweep_line, target_line,
    };
    use serde_json::json;
    use service::model::CostSweep;

    /// The mine's two sweeps of 18 December 2026 at 8 h 28 (one row each),
    /// as `remote.cadence` records them.
    fn sweep(size: [u32; 2], median: f64, p99: f64, cadence: Option<&str>) -> CostSweep {
        serde_json::from_value(json!({
            "place": "c-mine", "verdict": "between", "worst_p99_ms": p99,
            "median_of_medians_ms": median, "frames": 120, "resolution": size,
            "worst": {"index": 4, "id": "carrefour-bas", "name": "Carrefour du bas"},
            "rows": [], "cadence": cadence,
        }))
        .expect("a recorded sweep")
    }

    #[test]
    fn a_sweep_says_what_it_would_cost_on_the_reference_pc() {
        let mut big = sweep([1920, 1080], 9.053, 15.72, None);
        big.target_pc = serde_json::from_value(json!({
            "estimated": true, "pc": "RTX 3060 class at 1920 x 1080", "verdict": "under_floor",
            "worst": {"id": "carrefour-bas", "bound": "gpu", "frame_ms_p99_low": 40.9, "frame_ms_p99_high": 55.0},
            "stations_under_floor": 13,
        }))
        .expect("an estimate");
        // A sweep that measured says nothing of the display; one it held says
        // first that it is not a measure.
        assert_eq!(paced_line(&big), None);
        let mut held = big.clone();
        held.paced =
            Some(serde_json::from_value(json!({"stations": ["a", "b", "c"], "of": 12})).unwrap());
        assert!(
            paced_line(&held)
                .unwrap()
                .starts_with("Not a measure: the display held 3 of 12 stations")
        );
        let said = target_line(&big).expect("estimated");
        assert!(said.contains("estimated: under 60 fps"), "{said}");
        // An older sweep says its whole frame was scaled; one in parts adds
        // nothing.
        let mut whole = big.clone();
        whole.target_pc.as_mut().expect("an estimate").method = Some("whole_frame".into());
        assert!(
            target_line(&whole)
                .unwrap()
                .ends_with("hitches outside the GPU included)")
        );
        let mut parts = big.clone();
        parts.target_pc.as_mut().expect("an estimate").method = Some("parts".into());
        assert_eq!(target_line(&parts), target_line(&big));
        // A station's hitches, by source, largest first; none, said so.
        let spikes = serde_json::from_value(json!({
            "count": 7, "by_source": {"gpu": 4, "cpu": 0, "outside": 3},
            "share_of_p99": {"gpu": 0.38, "cpu": 0.02, "outside": 0.6},
        }))
        .unwrap();
        assert_eq!(
            spikes_said(&spikes),
            "7 hitches, p99 from outside the frame 60 %, GPU 38 %"
        );
        let calm = serde_json::from_value(json!({
            "count": 0, "by_source": {"gpu": 0, "cpu": 0, "outside": 0},
            "share_of_p99": {"gpu": 0.0, "cpu": 0.0, "outside": 0.0},
        }))
        .unwrap();
        assert_eq!(spikes_said(&calm), "no hitches");
        // An older sweep says no weather; a newer one says the one it was
        // taken in, and whether it stood still.
        assert!(!sweep_line(&big).contains("weather"));
        let mut rainy = big.clone();
        rainy.weather = Some(
            serde_json::from_value(json!({
                "mode": "manual", "condition": "Averse", "rain": 0.89, "wet": 0.4, "held": true,
            }))
            .unwrap(),
        );
        assert!(
            sweep_line(&rainy).ends_with(" · weather Averse, rain 89 %, ground wet 40 %, held"),
            "{}",
            sweep_line(&rainy)
        );
        // A station's row: none recorded in this estimate, so nothing added.
        assert_eq!(station_on_target(&big, 4), None);
        let mut rows = big.clone();
        rows.target_pc.as_mut().expect("an estimate").rows = serde_json::from_value(json!([{
            "index": 4, "id": "carrefour-bas", "verdict": "under_floor", "bound": "gpu",
            "low": {"frame_ms_median": 23.5, "frame_ms_p99": 40.9},
            "high": {"frame_ms_median": 31.7, "frame_ms_p99": 55.0},
        }]))
        .expect("a station");
        let station = station_on_target(&rows, 4).expect("estimated there");
        assert_eq!(
            station_target_said(station),
            "Reference p99 41 to 55 ms · here "
        );
        assert!(
            said.contains("worst p99 40.9 to 55.0 ms at carrefour-bas, bound by its GPU"),
            "{said}"
        );
        let mut small = sweep([1280, 720], 8.0, 12.0, None);
        small.target_pc = serde_json::from_value(json!({
            "estimated": false, "pc": "RTX 3060 class at 1920 x 1080",
            "why": "measured at 1280x720, not at the reference's 1920x1080",
        }))
        .expect("a refusal");
        let said = target_line(&small).expect("said");
        assert!(
            said.contains("not estimated, measured at 1280x720"),
            "{said}"
        );
        assert_eq!(target_line(&sweep([1920, 1080], 9.0, 15.0, None)), None);
    }

    #[test]
    fn a_cadence_names_its_other_size_and_what_the_cost_follows() {
        let id = Some("2026-12-18T08:27:10");
        let big = sweep([1920, 1080], 9.053, 15.72, id);
        let small = sweep([640, 360], 7.036, 14.329, id);
        let alone = sweep([1280, 720], 8.0, 12.0, None);
        let measured = [&small, &big, &alone];
        assert_eq!(
            cadence_note(&big, &measured).as_deref(),
            Some(
                "at 640×360: median 7.0 ms, worst p99 14.3 ms · the cost follows the pixels \
                 and the geometry (×1.29 for ×9 pixels)"
            )
        );
        let shown_small = cadence_note(&small, &measured).expect("its pair");
        assert!(
            shown_small.starts_with("at 1920×1080: median 9.1 ms"),
            "{shown_small}"
        );
        assert_eq!(cadence_note(&alone, &measured), None);
        let geometry = sweep([640, 360], 8.9, 14.0, id);
        assert!(
            cadence_note(&big, &[&geometry, &big])
                .expect("its pair")
                .contains("follows the geometry")
        );
    }

    #[test]
    fn an_operation_reads_as_a_line() {
        let set = json!({"op": "set", "id": "haie-nord", "key": "variation",
            "before": {"id": "haie-nord"}, "after": {"id": "haie-nord", "variation": 0.35}});
        assert_eq!(op_line(&set), "haie-nord.variation: nothing → 0.35");
        let add = json!({"op": "add", "id": "mare", "before": null,
            "after": {"id": "mare", "kind": "eau", "name": "La mare"}});
        assert_eq!(op_line(&add), "Adds mare (eau): La mare");
        let scene = json!({"op": "scene", "key": "style", "before": "doux", "after": "doux_sols"});
        assert_eq!(op_line(&scene), "Scene style: doux → doux_sols");
        assert_eq!(
            op_line(&json!({"op": "remove", "id": "saule-2"})),
            "Removes saule-2"
        );
    }
}
