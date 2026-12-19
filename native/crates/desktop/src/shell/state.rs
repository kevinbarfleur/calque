//! What the control surface reads of the window: the state `state.get`
//! returns, the notices it shows, and the sizes of its lists.
//!
//! # The state
//!
//! `state.get` returns one JSON object.
//!
//! ```text
//! sidebar      { width, collapsed: bool (the person's choice), shown (the
//!                column's width drawn now, 0 once collapsed; it glides
//!                between the two), floating: bool (the window has no room
//!                for the column), open_over: bool (shown over the detail
//!                while floating), over (its width drawn over the detail
//!                now), header: { brand (the project's name, else the display name), settings:
//!                { open } } (`super::sidebar_header`) }
//! layout       { window, height, sidebar: "docked" | "floating",
//!                detail_width, panel: bool (the right panel shows),
//!                thresholds: { sidebar_docks_from, detail_min, right_panel } }
//!                (`super::layout`)
//! navigation   { item: key (the open item), mode: "board" | "live" | "map",
//!                items: [key] (the project tree's, top to bottom),
//!                shown: [key] (the items whose rows show), places_unfolded,
//!                folded: [group] (the tree's folded groups), zones_open:
//!                [letter] (the zones listing their other folders), title }
//!                (`super::tree`)
//! notices      [{ id, level: "info" | "warning" | "error", text }] what the
//!              window shows as an error, with the id of the element showing it
//! gallery      null | { section: key } while the component gallery covers
//!              the window
//! service      { status: "starting" | "live" | "unreachable", origin:
//!                "named" | "owned" | null, address, pid (of
//!                the service the application started, while it runs),
//!                writes (whom it writes as, or why it cannot), writing
//!                (the write under way: { scene, change } or null),
//!                judging (a verdict under way: a deliverable's id, or
//!                <study>/<run>), deliverables,
//!                sentence (why it does not answer), reconnects, vignettes,
//!                verdicts, places, engine, styles, jobs: "loading" |
//!                "ready" | "failed", feed: { state, entries }, images:
//!                { decoded, loading } } (`crate::library`)
//! board        null | { study, run, detail (its state), light, view,
//!                lights, views, image: { file, state }, shown,
//!                render_state: { scene_rev, render_rev, behind, changes,
//!                fact } } for an open study (`super::board`)
//! panel        { shown, tab: "details" | "style" | "place", entities,
//!                selected, disclosed: [change], marked: [entity] }
//!                (`super::panel`)
//! dock         { shown, tab, height (remembered), drawn (in this frame),
//!                has_dock } (`super::dock`)
//! status       { service, godot, render, jobs } what the status bar says
//!                (`super::status_bar`)
//! activity     { filter, entries, shown, newest: n, opened: n | null }
//!                (`super::activity`)
//! deliverables { filter, aside: "beside" | "inline", list_width, listed:
//!                [id], waiting, shown: null | { id, state, station,
//!                verdict, others }, note } (`super::deliverables`)
//! verdict      { on: "run" | "view", list: "verdicts" | "pairs" (what the
//!                Verdicts tab lists), target: null | { name, run, light,
//!                view }, note } the verdict on the render
//!                (`super::verdict`)
//! pair         null | { name, pair: "loading" | "ready" | "none" |
//!                "failed", view, images: [left, right] (each "wanted" |
//!                "loading" | "ready" | "failed"), answered, last: null |
//!                { winner, actor, left: { run, light }, right } } the blind
//!                pairs on a study (`super::pair`)
//! map          { layers: { entities, views, grid }, plan: null | { asked,
//!                rev, state }, placement: null | { left, top, scale },
//!                entities: { <id>: [x, y] }, selected: null | id,
//!                walker: null | { feet: [x, y, z], heading_deg, at: null |
//!                [x, y] } } the Map of the open study or zone: where the
//!                plan's north-west corner lies in the window, its pixels a
//!                metre, each entity's centre, the selected entity or picked
//!                shape, and the running game's walker where it is drawn
//!                (`super::map`)
//! lists        { holder: null | { list, row } } the list row holding the
//!                keyboard (`super::lists`)
//! live         null | { item, state: "starting" | "running" | "ended",
//!                remote: port | null, paused, speed, measure: null |
//!                "measuring" | { frame_ms_median, frame_ms_p99,
//!                gpu_ms_median, cpu_ms_median, draw_calls,
//!                shadow_draw_calls | null, primitives, frames,
//!                resolution, verdict } | { error }, remote_error,
//!                walker: null | { feet, heading_deg } } (the walker is read
//!                only while the Map shows the running place)
//!                the game Live runs (`super::live`)
//! windows      [window.list's entries]          (added by the control surface)
//! settings     { scheme: "dark" | "light", ... } (added by the control surface)
//! ```
//!
//! Hideout's state also reports its chats, panes, split, palette, menus,
//! drafts, projects and recovery; the shell has none of them.

use super::Shell;
use crate::remote::events::Notice;
use gpui_kit::{App, FocusHandle};
use serde_json::{Value, json};
use std::collections::BTreeMap;

impl Shell {
    /// The window's state, in the shape the module documentation gives.
    pub fn control_state(&self, cx: &App) -> Value {
        json!({
            "sidebar": {
                "width": self.column.width.as_f32(),
                "collapsed": super::sidebar::collapsed(cx),
                "shown": self.column.glide.shown.as_f32(),
                "floating": self.layout.floats,
                "open_over": self.column.open_over,
                "over": self.column.float.shown.as_f32(),
                "header": self.header_state(cx),
            },
            "layout": self.layout_state(),
            "navigation": self.navigation_state(cx),
            "notices": self.notices(cx).into_iter().map(|notice| json!({
                "id": notice.id,
                "level": notice.level,
                "text": notice.text,
            })).collect::<Vec<_>>(),
            "gallery": self.gallery_section(cx).map(|section| json!({ "section": section.key() })),
            "service": crate::library::content(cx).control_state(),
            "board": self.board_state(cx),
            "panel": self.panel_state(cx),
            "dock": self.dock_state(cx),
            "status": self.status_state(cx),
            "activity": self.activity_state(cx),
            "deliverables": self.deliverables_state(cx),
            "verdict": self.verdict_state(cx),
            "pair": self.pair_state(cx),
            "map": self.map_state(cx),
            "lists": self.lists_state(),
            "live": super::live::control_state(cx),
        })
    }

    /// What the window shows as an error, with the ids of the elements
    /// showing it: the connection dot while the service does not answer.
    pub fn notices(&self, cx: &App) -> Vec<Notice> {
        let content = crate::library::content(cx);
        content
            .sentence()
            .map(|reason| Notice {
                id: super::content::DOT.to_string(),
                level: control::api::NoticeLevel::Error,
                text: format!("Disconnected: {reason}"),
            })
            .into_iter()
            .collect()
    }

    /// The navigation as `state.get` reports it.
    fn navigation_state(&self, cx: &App) -> Value {
        let content = crate::library::content(cx);
        let item = crate::navigation::current(cx);
        json!({
            "item": item.key(),
            "mode": crate::navigation::viewport(cx).key(),
            "items": super::tree::items(&content).iter().map(|item| item.key()).collect::<Vec<_>>(),
            "shown": self
                .shown_items(&content, &item, cx)
                .iter()
                .map(|item| item.key())
                .collect::<Vec<_>>(),
            "places_unfolded": self.places_unfolded,
            "folded": crate::store::get(&crate::state::TREE_FOLDED, cx),
            "zones_open": crate::store::get(&crate::state::ZONES_OPEN, cx),
            "title": super::tree::title(&item, &content),
        })
    }

    /// The sizes of the lists the performance budgets watch: the project
    /// tree's rows and the feed's.
    pub fn list_sizes(&self, cx: &App) -> BTreeMap<String, u64> {
        let content = crate::library::content(cx);
        let rows = self
            .shown_items(&content, &crate::navigation::current(cx), cx)
            .len();
        let mut lists = BTreeMap::new();
        lists.insert("sidebar.rows".to_string(), rows as u64);
        lists.insert(
            "activity.rows".to_string(),
            self.shown_entries(&content).len() as u64,
        );
        lists
    }

    /// What gives the keyboard to the window itself, so its chords work.
    pub fn root_focus(&self) -> FocusHandle {
        self.focus.clone()
    }
}
