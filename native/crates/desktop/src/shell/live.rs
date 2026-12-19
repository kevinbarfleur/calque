//! Live: the open zone or place running in Godot inside the window
//! (`docs/screens.md`, "Viewport"), through the `live` crate.
//!
//! - **Play** (`live.play`) starts Godot on the place's `Visiter.tscn`,
//!   with `--wid` this window: Godot makes its window an owned popup of
//!   this one. The person's own instance is heard and played (`--jouer`)
//!   and takes Shift+Escape to get the keyboard back; an isolated instance
//!   (tests, `appctl launch --background`) is silent, never `--jouer`, and
//!   leaves Shift+Escape alone.
//! - Nothing is drawn over the game: Godot's window lies above this one.
//!   The strip above the game holds its state, its scene, the mode switch,
//!   Restart and Stop; the strip below, the hint and the facts (first
//!   picture, frame rate against the game's 144 and 60 frames per second).
//! - Each frame that paints the game's area places Godot's window on it
//!   ([`place`]). A tick every [`TICK`] looks at the process, reads the
//!   frame rate, and hides the game when the viewport shows something else;
//!   the viewport also hides it at once when it draws another mode
//!   ([`shown_for`]).
//! - One game at a time. Opening another item leaves it running, hidden,
//!   until Stop, or Play on another place.
//! - Godot never outlives the application: the `live` crate holds it in a
//!   job object, and quitting closes it first.

use super::Shell;
use super::status_bar::dot;
use crate::commands::{Command, Invocation, Runs as _};
use crate::library::Content;
use crate::navigation::{self, Item, ViewportMode};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use live::{Keyboard, Launch, ScreenRect, State};
use std::path::PathBuf;
use std::time::{Duration, Instant};
use ui::automation::{Node, Role};
use ui::tokens::{space, text};
use ui::{ActiveTheme as _, Automation as _, IconName, Pill, Segment, Segmented, Status as Hue};

/// How often the game's process and frame rate are looked at.
pub const TICK: Duration = Duration::from_millis(100);
/// The automation id of the game's area.
pub const GAME: &str = "live.game";
/// The automation id of the game's speed switch.
pub const SPEED: &str = "live.speed";
/// The automation id of the frame's cost under the game.
pub const COST: &str = "live.cost";

/// The argument `live.speed` takes for `scale`: `0.25`, `0.5`, `1`, `2`.
pub(crate) fn speed_key(scale: f32) -> String {
    let text = format!("{scale}");
    text.trim_end_matches(".0").to_string()
}

/// A segment's key: `quarter`, `half`, `normal`, `double`.
fn speed_name(scale: f32) -> &'static str {
    match SPEEDS.iter().position(|known| (known - scale).abs() < 1e-3) {
        Some(0) => "quarter",
        Some(1) => "half",
        Some(3) => "double",
        _ => "normal",
    }
}

fn speed_label(scale: f32) -> String {
    match scale {
        s if (s - 0.25).abs() < 1e-3 => "¼×".into(),
        s if (s - 0.5).abs() < 1e-3 => "½×".into(),
        s => format!("{}×", speed_key(s)),
    }
}
/// The game's targets (the game repository's `AGENTS.md`, "Cadence du jeu").
const TARGET_FPS: u32 = 144;
const FLOOR_FPS: u32 = 60;

/// The application's one game.
#[derive(Default)]
pub(crate) struct Live {
    running: Option<Running>,
    /// How the last game ended, for the item it ran.
    ended: Option<(String, String)>,
    ticking: Option<Task<()>>,
    quit_hook: Option<Subscription>,
    /// The game's area as last drawn, in screen pixels: Godot's first size.
    area: Option<(u32, u32)>,
}

impl Global for Live {}

/// What the shell asks of a running game's process and window: the `live`
/// crate's [`live::Session`], or a stand-in in tests.
pub(crate) trait Game: Send {
    fn found_after(&self) -> Option<Duration>;
    fn poll(&mut self) -> State;
    fn place(&mut self, rect: ScreenRect);
    fn set_visible(&mut self, visible: bool);
    fn is_visible(&self) -> bool;
    fn keyboard(&self) -> Keyboard;
    fn fps(&self) -> Option<live::Fps>;
    fn window(&self) -> Option<isize>;
    fn close(self: Box<Self>, wait: Duration) -> Option<i32>;
}

impl Game for live::Session {
    fn found_after(&self) -> Option<Duration> {
        live::Session::found_after(self)
    }
    fn poll(&mut self) -> State {
        live::Session::poll(self)
    }
    fn place(&mut self, rect: ScreenRect) {
        live::Session::place(self, rect)
    }
    fn set_visible(&mut self, visible: bool) {
        live::Session::set_visible(self, visible)
    }
    fn is_visible(&self) -> bool {
        live::Session::is_visible(self)
    }
    fn keyboard(&self) -> Keyboard {
        live::Session::keyboard(self)
    }
    fn fps(&self) -> Option<live::Fps> {
        live::Session::fps(self)
    }
    fn window(&self) -> Option<isize> {
        live::Session::window(self)
    }
    fn close(self: Box<Self>, wait: Duration) -> Option<i32> {
        live::Session::close(*self, wait)
    }
}

struct Running {
    /// The item's key (`zone:dedale/g-creux-des-verriers`).
    key: String,
    scene: String,
    session: Box<dyn Game>,
    _handover: Option<live::Handover>,
    audible: bool,
    started: Instant,
    state: State,
    fps: Option<live::Fps>,
    keyboard: Keyboard,
    /// The game's remote (`live::remote`): pause, speed, the frame's cost.
    remote: Option<live::Remote>,
    paused: bool,
    speed: f32,
    cost: Cost,
    /// The last call to the remote that failed, said under the game.
    remote_error: Option<String>,
    /// Where the walker stands and looks, read from the remote while the
    /// Map shows this place; the read in flight, and when it was asked.
    walker: Option<Walker>,
    walker_read: Option<std::sync::mpsc::Receiver<Result<Option<Walker>, String>>>,
    walker_asked: Option<Instant>,
}

/// Where the walker stands and looks, as the game's remote says it
/// (`GET /state`): its feet in the game's metres (x east, y up, z south)
/// and its heading, degrees, the camera looking down -z turned by it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Walker {
    pub feet: [f32; 3],
    pub heading_deg: f32,
}

impl Walker {
    /// The walker in an answer of `GET /state`: none while the place has
    /// no walker yet, or why the answer is not one.
    pub fn read(answer: &str) -> Result<Option<Self>, String> {
        let value: serde_json::Value =
            serde_json::from_str(answer).map_err(|error| format!("unreadable answer: {error}"))?;
        if value["ok"] != serde_json::Value::Bool(true) {
            return Err(value["detail"]
                .as_str()
                .unwrap_or("the game refused")
                .to_string());
        }
        let walker = &value["walker"];
        if walker.is_null() {
            return Ok(None);
        }
        let feet: [f32; 3] = serde_json::from_value(walker["feet"].clone())
            .map_err(|error| format!("the walker's feet: {error}"))?;
        let heading_deg = walker["heading_deg"]
            .as_f64()
            .ok_or("the walker has no heading")? as f32;
        Ok(Some(Self { feet, heading_deg }))
    }
}

/// How often the Map asks where the walker is, and how long it waits.
const WALKER_EVERY: Duration = Duration::from_millis(200);
const WALKER_WAIT: Duration = Duration::from_millis(400);

/// The walker of the game running for the item `key`, as last read.
pub(crate) fn walker(key: &str, cx: &App) -> Option<Walker> {
    cx.try_global::<Live>()
        .and_then(|live| live.running.as_ref())
        .filter(|running| running.key == key)
        .and_then(|running| running.walker)
}

/// The frame's cost as the game measured it (`GET /perf`), against the
/// game's budget: 144 frames per second as the goal, 60 as the floor.
#[derive(Clone, Debug, PartialEq, serde::Deserialize)]
pub(crate) struct Measure {
    pub frames: u32,
    pub frame_ms: Spread,
    pub gpu_ms: Spread,
    pub cpu_ms: Spread,
    pub draw_calls: Spread,
    pub primitives: Spread,
    pub resolution: (u32, u32),
    /// The display paced the frames while they were measured.
    pub vsync: bool,
    pub budget: Budget,
    /// The draw calls by pass; games whose remote predates 18 December 2026
    /// do not split them.
    #[serde(default)]
    pub passes: Option<Passes>,
}

#[derive(Clone, Copy, Debug, PartialEq, serde::Deserialize)]
pub(crate) struct Spread {
    pub median: f64,
    pub p99: f64,
}

/// The 3D view, its shadows, and the 2D canvas over it.
#[derive(Clone, Copy, Debug, PartialEq, serde::Deserialize)]
pub(crate) struct Passes {
    pub view: Pass,
    pub shadows: Pass,
    pub canvas: Pass,
}

#[derive(Clone, Copy, Debug, PartialEq, serde::Deserialize)]
pub(crate) struct Pass {
    pub draw_calls: Spread,
}

#[derive(Clone, Debug, PartialEq, serde::Deserialize)]
pub(crate) struct Budget {
    /// `goal`, `between`, `under_floor`, `held_by_vsync`, or
    /// `held_by_display` when the frames sat on the screen's period with
    /// vsync off (not a measure).
    pub verdict: String,
}

impl Measure {
    /// The answer of `GET /perf`, or why it is not a measure.
    pub fn read(answer: &str) -> Result<Self, String> {
        let value: serde_json::Value =
            serde_json::from_str(answer).map_err(|error| format!("unreadable answer: {error}"))?;
        if value["ok"] != serde_json::Value::Bool(true) {
            return Err(value["detail"]
                .as_str()
                .unwrap_or("the game refused the measure")
                .to_string());
        }
        serde_json::from_value(value).map_err(|error| format!("unreadable measure: {error}"))
    }

    /// One line for the facts under the game, most telling first so that a
    /// narrow window cuts the least: the shadows' share of the draw calls
    /// only, and vsync only when it paced the frames.
    pub fn line(&self) -> String {
        let shadows = self
            .passes
            .map(|passes| format!(", {} for shadows", passes.shadows.draw_calls.median as u64))
            .unwrap_or_default();
        format!(
            "{} · {} draw calls{shadows} · {} primitives · {}×{}{}",
            self.times(),
            self.draw_calls.median as u64,
            millions(self.primitives.median),
            self.resolution.0,
            self.resolution.1,
            if self.vsync { ", vsync on" } else { "" },
        )
    }

    /// The whole measure, for the automation tree: every pass and vsync.
    pub fn detail(&self) -> String {
        let split = self
            .passes
            .map(|passes| {
                format!(
                    " ({} view, {} shadows, {} canvas)",
                    passes.view.draw_calls.median as u64,
                    passes.shadows.draw_calls.median as u64,
                    passes.canvas.draw_calls.median as u64,
                )
            })
            .unwrap_or_default();
        format!(
            "{} · {} draw calls{split} · {} primitives · {}×{}, vsync {}",
            self.times(),
            self.draw_calls.median as u64,
            millions(self.primitives.median),
            self.resolution.0,
            self.resolution.1,
            if self.vsync { "on" } else { "off" },
        )
    }

    fn times(&self) -> String {
        let verdict = match self.budget.verdict.as_str() {
            "goal" => "within 144 fps",
            "between" => "between 144 and 60 fps",
            "under_floor" => "under 60 fps",
            "held_by_display" => "held by the display, not a measure",
            _ => "held by vsync",
        };
        format!(
            "Frame {:.1} ms median, {:.1} ms p99, {verdict} · GPU {:.1} ms · CPU {:.1} ms",
            self.frame_ms.median, self.frame_ms.p99, self.gpu_ms.median, self.cpu_ms.median,
        )
    }

    fn hue(&self) -> Option<Hue> {
        match self.budget.verdict.as_str() {
            "goal" => Some(Hue::Success),
            "between" => Some(Hue::Waiting),
            "under_floor" => Some(Hue::Danger),
            _ => None,
        }
    }
}

/// A count of primitives, short: `7.7 M`, `850 k`.
pub(super) fn millions(count: f64) -> String {
    if count >= 1e6 {
        format!("{:.1} M", count / 1e6)
    } else if count >= 1e3 {
        format!("{:.0} k", count / 1e3)
    } else {
        format!("{count:.0}")
    }
}

/// Where the measure of the frame's cost stands.
#[derive(Default)]
enum Cost {
    #[default]
    None,
    /// Asked; the game answers on this channel.
    Measuring(std::sync::mpsc::Receiver<Result<Measure, String>>),
    Done(Measure),
    Failed(String),
}

/// How long a call to the remote may take before the game is said not to
/// answer, and how long a measure may take.
const REMOTE_WAIT: Duration = Duration::from_millis(800);
const MEASURE_WAIT: Duration = Duration::from_secs(30);
/// Frames a measure looks at, with vsync off for its length.
const MEASURE_FRAMES: u32 = 240;
/// The game clock's speeds the strip offers.
pub(crate) const SPEEDS: [f32; 4] = [0.25, 0.5, 1.0, 2.0];

/// What the viewport and the commands read about the game.
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct Facts {
    /// The item whose game runs, by key.
    pub running: Option<String>,
    pub starting: bool,
    /// The running game serves its remote.
    pub remote: bool,
    pub paused: bool,
    pub speed: f32,
    pub measuring: bool,
}

pub(crate) fn facts(cx: &App) -> Facts {
    let Some(live) = cx.try_global::<Live>() else {
        return Facts::default();
    };
    let running = live.running.as_ref();
    Facts {
        running: running.map(|r| r.key.clone()),
        starting: running.is_some_and(|r| r.state == State::Starting),
        remote: running.is_some_and(|r| r.remote.is_some()),
        paused: running.is_some_and(|r| r.paused),
        speed: running.map_or(1.0, |r| r.speed),
        measuring: running.is_some_and(|r| matches!(r.cost, Cost::Measuring(_))),
    }
}

/// The game's part of `state.get`: `null`, or `{ item, state, remote,
/// paused, speed, measure: null | "measuring" | { ... } | { error } }`.
pub(crate) fn control_state(cx: &App) -> serde_json::Value {
    use serde_json::json;
    let Some(running) = cx
        .try_global::<Live>()
        .and_then(|live| live.running.as_ref())
    else {
        return serde_json::Value::Null;
    };
    json!({
        "item": running.key,
        "state": match running.state {
            State::Starting => "starting",
            State::Running => "running",
            State::Ended(_) => "ended",
        },
        "remote": running.remote.map(|remote| remote.port),
        "paused": running.paused,
        "speed": running.speed,
        "measure": match &running.cost {
            Cost::None => serde_json::Value::Null,
            Cost::Measuring(_) => json!("measuring"),
            Cost::Done(measure) => json!({
                "frame_ms_median": measure.frame_ms.median,
                "frame_ms_p99": measure.frame_ms.p99,
                "gpu_ms_median": measure.gpu_ms.median,
                "cpu_ms_median": measure.cpu_ms.median,
                "draw_calls": measure.draw_calls.median,
                "shadow_draw_calls": measure.passes.map(|passes| passes.shadows.draw_calls.median),
                "primitives": measure.primitives.median,
                "frames": measure.frames,
                "resolution": [measure.resolution.0, measure.resolution.1],
                "verdict": measure.budget.verdict,
            }),
            Cost::Failed(error) => json!({ "error": error }),
        },
        "remote_error": running.remote_error,
        "walker": running.walker.map(|walker| json!({
            "feet": walker.feet,
            "heading_deg": walker.heading_deg,
        })),
    })
}

/// Pauses or resumes the game through its remote; `None` toggles.
pub(crate) fn pause(paused: Option<bool>, cx: &mut App) {
    let Some(running) = cx.default_global::<Live>().running.as_mut() else {
        return;
    };
    let Some(remote) = running.remote else {
        return;
    };
    let wanted = paused.unwrap_or(!running.paused);
    let body = serde_json::json!({ "paused": wanted }).to_string();
    match answer(remote.post("/pause", &body, REMOTE_WAIT)) {
        Ok(value) => {
            running.paused = value["paused"].as_bool().unwrap_or(wanted);
            running.remote_error = None;
        }
        Err(error) => running.remote_error = Some(error),
    }
    cx.refresh_windows();
}

/// Sets the game clock's speed through its remote.
pub(crate) fn speed(scale: f32, cx: &mut App) {
    let Some(running) = cx.default_global::<Live>().running.as_mut() else {
        return;
    };
    let Some(remote) = running.remote else {
        return;
    };
    let body = serde_json::json!({ "scale": scale }).to_string();
    match answer(remote.post("/speed", &body, REMOTE_WAIT)) {
        Ok(value) => {
            running.speed = value["scale"].as_f64().map_or(scale, |scale| scale as f32);
            running.remote_error = None;
        }
        Err(error) => running.remote_error = Some(error),
    }
    cx.refresh_windows();
}

/// How long the game may take to put the walker down and settle.
const TELEPORT_WAIT: Duration = Duration::from_secs(5);

/// Puts the walker at `feet` through the game's remote (`POST /teleport`),
/// off the window's thread, turned to `heading_deg` or keeping its heading;
/// the walker is read from the answer, and a place without a floor under it
/// is said under the game.
pub(crate) fn teleport(feet: [f32; 3], heading_deg: Option<f32>, cx: &mut App) {
    let Some(remote) = cx
        .default_global::<Live>()
        .running
        .as_ref()
        .and_then(|running| running.remote)
    else {
        return;
    };
    let mut body = serde_json::json!({ "feet": feet });
    if let Some(heading) = heading_deg {
        body["heading_deg"] = serde_json::json!(heading);
    }
    let body = body.to_string();
    cx.spawn(async move |cx: &mut AsyncApp| {
        let result = cx
            .background_executor()
            .spawn(async move { answer(remote.post("/teleport", &body, TELEPORT_WAIT)) })
            .await;
        cx.update(|cx| {
            let Some(running) = cx.default_global::<Live>().running.as_mut() else {
                return;
            };
            match result {
                Ok(value) => {
                    running.remote_error = (value["on_floor"] == serde_json::Value::Bool(false))
                        .then(|| "No floor under the place: the walker stands in the air.".into());
                    if let Ok(Some(walker)) = Walker::read(&value.to_string()) {
                        running.walker = Some(walker);
                    }
                }
                Err(error) => running.remote_error = Some(error),
            }
            cx.refresh_windows();
        });
    })
    .detach();
}

/// Asks the game to measure its frame's cost, off the window's thread; the
/// tick reads the answer.
pub(crate) fn measure(cx: &mut App) {
    let Some(running) = cx.default_global::<Live>().running.as_mut() else {
        return;
    };
    let Some(remote) = running.remote else {
        return;
    };
    let (send, receive) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        let path = format!("/perf?frames={MEASURE_FRAMES}&uncapped=1");
        let result = remote
            .get(&path, MEASURE_WAIT)
            .map_err(|error| error.to_string())
            .and_then(|(_, body)| Measure::read(&body));
        let _ = send.send(result);
    });
    running.cost = Cost::Measuring(receive);
    cx.refresh_windows();
}

/// The JSON of a remote's answer when it says `ok`, else why not.
fn answer(result: Result<(u16, String), live::RemoteError>) -> Result<serde_json::Value, String> {
    let (_, body) = result.map_err(|error| error.to_string())?;
    let value: serde_json::Value =
        serde_json::from_str(&body).map_err(|error| format!("unreadable answer: {error}"))?;
    if value["ok"] == serde_json::Value::Bool(true) {
        Ok(value)
    } else {
        Err(value["detail"]
            .as_str()
            .unwrap_or("the game refused")
            .to_string())
    }
}

/// The scene Live runs for `item`: a zone's or a place's `Visiter.tscn`.
pub(crate) fn scene_of(item: &Item, content: &Content) -> Option<String> {
    match item {
        Item::Zone(key) | Item::Place(key) => content.game_place(key).map(|p| p.scene.clone()),
        _ => None,
    }
}

pub(crate) const A_STUDY: &str =
    "A study is rendered, not played: open the place it dresses to walk it.";
pub(crate) const NOT_PLAYABLE: &str = "Only a zone or a place of the game can be played.";
pub(crate) const NO_SCENE_YET: &str = "The game's places are not listed yet.";
pub(crate) const ENGINE_UNKNOWN: &str = "The game's Godot is not known yet.";
pub(crate) const NO_GODOT: &str =
    "The game's Godot is not where outils/godot/engine.cfg says: the status bar names it.";

/// Why Play cannot run for `item` now, if it cannot.
pub(crate) fn cannot_play(item: &Item, content: &Content) -> Option<&'static str> {
    match item {
        Item::Study(_) => return Some(A_STUDY),
        Item::Zone(_) | Item::Place(_) => {}
        _ => return Some(NOT_PLAYABLE),
    }
    if scene_of(item, content).is_none() {
        return Some(NO_SCENE_YET);
    }
    let Some(engine) = content.engine.ready() else {
        return Some(ENGINE_UNKNOWN);
    };
    (!engine.editor_exists).then_some(NO_GODOT)
}

/// Starts `item`'s game in `window`, closing the one that ran.
pub(crate) fn play(
    item: &Item,
    content: &Content,
    window: &Window,
    cx: &mut App,
) -> Result<(), String> {
    if let Some(reason) = cannot_play(item, content) {
        return Err(reason.into());
    }
    let scene = scene_of(item, content).ok_or("This item has no playable scene.")?;
    let engine = content
        .engine
        .ready()
        .ok_or("The game's Godot is not known yet.")?;
    let host = crate::remote::native::hwnd(window)
        .ok_or("This window has no system handle to hold the game.")?
        .0;
    stop(cx);
    let audible = !crate::platform::isolated(cx);
    let size = cx.default_global::<Live>().area.unwrap_or_else(|| {
        let size = window.viewport_size();
        let scale = window.scale_factor();
        (
            (size.width.as_f32() * scale * 0.6) as u32,
            (size.height.as_f32() * scale * 0.6) as u32,
        )
    });
    // A game without its remote still plays: only pause, speed and the
    // measure need it.
    let remote = live::free_port()
        .inspect_err(|error| log::warn!("live: no port for the game's remote: {error}"))
        .ok();
    let launch = Launch {
        godot: PathBuf::from(engine.editor.clone().unwrap_or_default()),
        project: PathBuf::from(&engine.project),
        scene: scene.clone(),
        size,
        audible,
        log: log_path(),
        remote,
    };
    let session = live::Session::start(&launch, host).map_err(|error| error.to_string())?;
    log::info!(
        "live: Godot {} on {scene}, audible {audible}, remote {remote:?}",
        session.pid()
    );
    let handover = audible
        .then(|| live::Handover::start(host, || {}))
        .flatten();
    attach(
        item.key(),
        scene,
        Box::new(session),
        handover,
        audible,
        remote.map(|port| live::Remote { port }),
        cx,
    );
    start_ticking(cx);
    Ok(())
}

/// Makes `session` the application's one game.
fn attach(
    key: String,
    scene: String,
    session: Box<dyn Game>,
    handover: Option<live::Handover>,
    audible: bool,
    remote: Option<live::Remote>,
    cx: &mut App,
) {
    let live = cx.default_global::<Live>();
    live.ended = None;
    live.running = Some(Running {
        key,
        scene,
        session,
        _handover: handover,
        audible,
        started: Instant::now(),
        state: State::Starting,
        fps: None,
        keyboard: Keyboard::Host,
        remote,
        paused: false,
        speed: 1.0,
        cost: Cost::None,
        remote_error: None,
        walker: None,
        walker_read: None,
        walker_asked: None,
    });
    if live.quit_hook.is_none() {
        let hook = cx.on_app_quit(|cx| {
            let running = cx.default_global::<Live>().running.take();
            async move {
                if let Some(running) = running {
                    running.session.close(Duration::from_secs(3));
                }
            }
        });
        cx.default_global::<Live>().quit_hook = Some(hook);
    }
}

/// A game that runs without Godot, for tests: running at once, its window
/// shown or hidden as asked, its remote at `remote`.
#[cfg(test)]
pub(crate) fn attach_stand_in(key: String, remote: Option<live::Remote>, cx: &mut App) {
    struct StandIn {
        visible: bool,
    }
    impl Game for StandIn {
        fn found_after(&self) -> Option<Duration> {
            Some(Duration::from_millis(300))
        }
        fn poll(&mut self) -> State {
            State::Running
        }
        fn place(&mut self, _rect: ScreenRect) {}
        fn set_visible(&mut self, visible: bool) {
            self.visible = visible;
        }
        fn is_visible(&self) -> bool {
            self.visible
        }
        fn keyboard(&self) -> Keyboard {
            Keyboard::Host
        }
        fn fps(&self) -> Option<live::Fps> {
            None
        }
        fn window(&self) -> Option<isize> {
            None
        }
        fn close(self: Box<Self>, _wait: Duration) -> Option<i32> {
            Some(0)
        }
    }
    attach(
        key,
        "res://stand-in/Visiter.tscn".into(),
        Box::new(StandIn { visible: false }),
        None,
        false,
        remote,
        cx,
    );
    if let Some(running) = cx.default_global::<Live>().running.as_mut() {
        running.state = State::Running;
    }
}

/// Says in `item`'s game area why Play failed.
pub(crate) fn failed(item: &Item, error: String, cx: &mut App) {
    cx.default_global::<Live>().ended = Some((
        item.key(),
        format!("Play failed: {}.", error.trim_end_matches('.')),
    ));
    cx.refresh_windows();
}

/// Closes the game, off the window's thread: Godot gets [`live::CLOSE_WAIT`]
/// to close itself before it is ended.
pub(crate) fn stop(cx: &mut App) {
    let Some(live) = cx.try_global::<Live>() else {
        return;
    };
    if live.running.is_none() {
        return;
    }
    let running = cx.default_global::<Live>().running.take();
    if let Some(running) = running {
        let key = running.key.clone();
        let mut session = running.session;
        session.set_visible(false);
        std::thread::spawn(move || {
            let code = session.close(live::CLOSE_WAIT);
            log::info!("live: Godot closed, code {code:?}");
        });
        cx.default_global::<Live>().ended = Some((key, "Stopped.".into()));
    }
    cx.refresh_windows();
}

fn log_path() -> PathBuf {
    let folder = crate::profile::current()
        .map(|profile| profile.root().join("live"))
        .unwrap_or_else(|| std::env::temp_dir().join("levelsmith-live"));
    folder.join("godot.log")
}

fn start_ticking(cx: &mut App) {
    if cx.default_global::<Live>().ticking.is_some() {
        return;
    }
    let task = cx.spawn(async move |cx: &mut AsyncApp| {
        loop {
            cx.background_executor().timer(TICK).await;
            let (alive, changed) = cx.update(tick);
            if changed {
                cx.refresh();
            }
            if !alive {
                cx.update(|cx| cx.default_global::<Live>().ticking = None);
                break;
            }
        }
    });
    cx.default_global::<Live>().ticking = Some(task);
}

/// Looks at the game: whether it still runs, and whether what the window
/// shows changed.
fn tick(cx: &mut App) -> (bool, bool) {
    let mode = navigation::viewport(cx);
    let wanted_key = (mode == ViewportMode::Live).then(|| navigation::current(cx).key());
    let mapped_key = (mode == ViewportMode::Map).then(|| navigation::current(cx).key());
    let live = cx.default_global::<Live>();
    let Some(running) = live.running.as_mut() else {
        return (false, true);
    };
    let state = running.session.poll();
    let mut changed = state != running.state;
    running.state = state.clone();
    if let State::Ended(code) = state {
        let text = match code {
            Some(0) => "The game ended.".to_string(),
            Some(code) => format!(
                "Godot ended with code {code}; its log is {}.",
                log_path().display()
            ),
            None => "Godot ended.".to_string(),
        };
        let key = running.key.clone();
        live.running = None;
        live.ended = Some((key, text));
        return (false, true);
    }
    if wanted_key.as_deref() != Some(running.key.as_str()) && running.session.is_visible() {
        running.session.set_visible(false);
    }
    let fps = running.session.fps();
    if fps.map(|f| f.frames) != running.fps.map(|f| f.frames) {
        running.fps = fps;
        changed = true;
    }
    let keyboard = running.session.keyboard();
    if keyboard != running.keyboard {
        running.keyboard = keyboard;
        changed = true;
    }
    if let Cost::Measuring(receive) = &running.cost {
        match receive.try_recv() {
            Ok(Ok(measure)) => running.cost = Cost::Done(measure),
            Ok(Err(error)) => running.cost = Cost::Failed(error),
            Err(std::sync::mpsc::TryRecvError::Empty) => {}
            Err(std::sync::mpsc::TryRecvError::Disconnected) => {
                running.cost = Cost::Failed("the measure ended without an answer".into());
            }
        }
        changed |= !matches!(running.cost, Cost::Measuring(_));
    }
    // The walker, while the Map shows this place.
    if let Some(receive) = &running.walker_read {
        match receive.try_recv() {
            Ok(result) => {
                running.walker_read = None;
                match result {
                    Ok(walker) => {
                        changed |= walker != running.walker;
                        running.walker = walker;
                    }
                    Err(error) => log::debug!("the walker could not be read: {error}"),
                }
            }
            Err(std::sync::mpsc::TryRecvError::Empty) => {}
            Err(std::sync::mpsc::TryRecvError::Disconnected) => running.walker_read = None,
        }
    }
    let due = running
        .walker_asked
        .is_none_or(|asked| asked.elapsed() >= WALKER_EVERY);
    if mapped_key.as_deref() == Some(running.key.as_str())
        && running.walker_read.is_none()
        && due
        && let Some(remote) = running.remote
    {
        let (send, receive) = std::sync::mpsc::channel();
        std::thread::spawn(move || {
            let result = remote
                .get("/state", WALKER_WAIT)
                .map_err(|error| error.to_string())
                .and_then(|(_, body)| Walker::read(&body));
            let _ = send.send(result);
        });
        running.walker_read = Some(receive);
        running.walker_asked = Some(Instant::now());
    }
    (true, changed)
}

/// Hides the game at once when the viewport draws `item` in another mode
/// than Live, or another item; the viewport calls it each frame.
pub(crate) fn shown_for(item: &Item, mode: ViewportMode, cx: &mut App) {
    let Some(live) = cx.try_global::<Live>() else {
        return;
    };
    let hide = live.running.as_ref().is_some_and(|running| {
        running.session.is_visible() && (mode != ViewportMode::Live || running.key != item.key())
    });
    if hide && let Some(running) = cx.default_global::<Live>().running.as_mut() {
        running.session.set_visible(false);
    }
}

/// Keeps the game's window over `bounds`, the game's area in this window.
fn place(key: &str, bounds: Bounds<Pixels>, window: &Window, cx: &mut App) {
    let scale = window.scale_factor();
    let live = cx.default_global::<Live>();
    live.area = Some((
        (bounds.size.width.as_f32() * scale).round() as u32,
        (bounds.size.height.as_f32() * scale).round() as u32,
    ));
    if live
        .running
        .as_ref()
        .is_none_or(|running| running.key != key)
    {
        return;
    }
    let Some(host) = crate::remote::native::hwnd(window) else {
        return;
    };
    let Some(rect) = screen_rect(host.0, bounds, scale) else {
        return;
    };
    if let Some(running) = cx.default_global::<Live>().running.as_mut() {
        if !running.session.is_visible() {
            running.session.set_visible(true);
        }
        running.session.place(rect);
    }
}

/// `bounds`, in the window's logical pixels, as a rectangle on the screen.
#[cfg(windows)]
fn screen_rect(host: isize, bounds: Bounds<Pixels>, scale: f32) -> Option<ScreenRect> {
    use windows_sys::Win32::Foundation::POINT;
    use windows_sys::Win32::Graphics::Gdi::ClientToScreen;
    let x = (bounds.origin.x.as_f32() * scale).round() as i32;
    let y = (bounds.origin.y.as_f32() * scale).round() as i32;
    let right = ((bounds.origin.x + bounds.size.width).as_f32() * scale).round() as i32;
    let bottom = ((bounds.origin.y + bounds.size.height).as_f32() * scale).round() as i32;
    let mut origin = POINT { x, y };
    if unsafe { ClientToScreen(host as _, &mut origin) } == 0 {
        return None;
    }
    Some(ScreenRect {
        x: origin.x,
        y: origin.y,
        width: right - x,
        height: bottom - y,
    })
}

#[cfg(not(windows))]
fn screen_rect(_host: isize, _bounds: Bounds<Pixels>, _scale: f32) -> Option<ScreenRect> {
    None
}

/// The game's window, while it shows: captures of this window add it
/// (`remote::capture`), since the system draws it apart.
pub(crate) fn shown_game_window(cx: &App) -> Option<isize> {
    let running = cx.try_global::<Live>()?.running.as_ref()?;
    running
        .session
        .is_visible()
        .then(|| running.session.window())
        .flatten()
}

impl Shell {
    /// The Live viewport of `item`: the strip, the game's area, the hint.
    pub(super) fn live_view(
        &mut self,
        item: &Item,
        content: &Content,
        switch: AnyElement,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let colors = cx.theme().colors;
        let key = item.key();
        let live = cx.try_global::<Live>();
        let running = live
            .and_then(|live| live.running.as_ref())
            .filter(|running| running.key == key);
        let ended = live
            .and_then(|live| live.ended.as_ref())
            .filter(|(ended, _)| *ended == key)
            .map(|(_, text)| text.clone());
        let elsewhere = live
            .and_then(|live| live.running.as_ref())
            .is_some_and(|running| running.key != key);
        let scene = running
            .map(|running| running.scene.clone())
            .or_else(|| scene_of(item, content));
        let refusal = cannot_play(item, content);

        let (state_hue, state_word) = match running.map(|r| &r.state) {
            Some(State::Running) => (Some(Hue::Success), "Live"),
            Some(State::Starting) => (Some(Hue::Waiting), "Starting"),
            _ => (None, "Stopped"),
        };
        let strip_text = |cx: &App| {
            div()
                .text_size(text::SMALL.0)
                .line_height(text::SMALL.1)
                .text_color(cx.theme().colors.text_secondary)
        };

        let left = div()
            .flex()
            .items_center()
            .gap(space::SM)
            .min_w_0()
            .flex_1()
            .when_some(state_hue, |row, hue| row.child(dot(colors.hue(hue).solid)))
            .child(
                div()
                    .text_size(text::BODY.0)
                    .line_height(text::BODY.1)
                    .text_color(colors.text)
                    .child(state_word),
            )
            .when_some(scene, |row, scene| {
                row.child(
                    strip_text(cx)
                        .font_family(ui::fonts::MONO)
                        .truncate()
                        .min_w_0()
                        .child(scene),
                )
            });
        let play_label = if running.is_some() { "Restart" } else { "Play" };
        // Pause and the clock's speed, once the game serves its remote.
        let controlled = running.filter(|running| running.remote.is_some());
        let view = cx.entity();
        let clock = controlled.map(|running| {
            let paused = running.paused;
            let speed = running.speed;
            let segments = SPEEDS.map(|scale| Segment::new(speed_name(scale), speed_label(scale)));
            div()
                .flex()
                .items_center()
                .gap(space::XS)
                .child(
                    Pill::new("live.pause", if paused { "Resume" } else { "Pause" })
                        .icon(if paused {
                            IconName::Play
                        } else {
                            IconName::Pause
                        })
                        .runs(Command::LivePause, cx)
                        .on_click(cx.listener(|this, _, window, cx| {
                            let _ = this.run(Invocation::new(Command::LivePause), window, cx);
                        })),
                )
                .child(
                    Segmented::new(SPEED, "Game speed", segments)
                        .selected(
                            SPEEDS
                                .iter()
                                .position(|known| (known - speed).abs() < 1e-3)
                                .unwrap_or(2),
                        )
                        .runs(Command::LiveSpeed, cx)
                        .on_change(move |choice, window, cx| {
                            let pick = Invocation::new(Command::LiveSpeed)
                                .text("scale", speed_key(SPEEDS[choice]));
                            view.update(cx, |this, cx| {
                                let _ = this.run(pick, window, cx);
                            });
                        }),
                )
        });
        let right = div()
            .flex()
            .items_center()
            .justify_end()
            .gap(space::XS)
            .flex_1()
            .when_some(clock, |row, clock| row.child(clock))
            .child(
                Pill::new("live.play", play_label)
                    .icon(if running.is_some() {
                        IconName::RotateCcw
                    } else {
                        IconName::Play
                    })
                    .disabled(refusal.is_some())
                    .when_some(refusal, |pill, reason| {
                        pill.tooltip(format!("{play_label}\n{reason}"))
                    })
                    .runs(Command::LivePlay, cx)
                    .on_click(cx.listener(|this, _, window, cx| {
                        let _ = this.run(Invocation::new(Command::LivePlay), window, cx);
                    })),
            )
            .child(
                Pill::new("live.stop", "Stop")
                    .icon(IconName::Square)
                    .disabled(running.is_none())
                    .runs(Command::LiveStop, cx)
                    .on_click(cx.listener(|this, _, window, cx| {
                        let _ = this.run(Invocation::new(Command::LiveStop), window, cx);
                    })),
            );
        let strip = div()
            .flex()
            .items_center()
            .gap(space::MD)
            .px(space::LG)
            .py(space::SM)
            .border_b_1()
            .border_color(colors.hairline())
            .child(left)
            .child(switch)
            .child(right);

        // The game's area: Godot's window lies over it while the game runs.
        let placed_key = key.clone();
        let area_note: Option<String> = match running.map(|r| &r.state) {
            Some(State::Running) => None,
            Some(State::Starting) => Some("Godot is starting.".into()),
            _ => Some(match (refusal, &ended, elsewhere) {
                (Some(reason), _, _) => reason.to_string(),
                (None, Some(ended), _) => format!("{ended} Play runs it again."),
                (None, None, true) => {
                    "Another place's game runs, hidden: Play here closes it and runs this one."
                        .into()
                }
                (None, None, false) => "Play runs this place in Godot, inside this window.".into(),
            }),
        };
        let area = div()
            .relative()
            .flex_1()
            .min_h_0()
            .w_full()
            .bg(gpui_kit::black())
            .child(
                canvas(
                    move |bounds, window, cx| place(&placed_key, bounds, window, cx),
                    |_, _, _, _| {},
                )
                .absolute()
                .inset_0(),
            )
            .when_some(area_note.clone(), |area, note| {
                area.child(
                    div()
                        .absolute()
                        .inset_0()
                        .flex()
                        .items_center()
                        .justify_center()
                        .px(space::XXL)
                        .text_size(text::BODY.0)
                        .line_height(text::BODY.1)
                        .text_color(colors.text_secondary)
                        .child(note),
                )
            })
            .automation(
                Node::new(GAME, Role::Region, "Game")
                    .value(match running.map(|r| &r.state) {
                        Some(State::Running) => "running",
                        Some(State::Starting) => "starting",
                        _ => "stopped",
                    })
                    .description(area_note.unwrap_or_default()),
            );

        // The hint and the facts.
        let back = format!(
            "Shift+Escape gives the keyboard back to {}",
            crate::branding::display_name()
        );
        let hint = match running {
            Some(running) if running.audible => match running.keyboard {
                Keyboard::Game => format!("Playing · {back}"),
                _ => format!("Click the game to play · {back}"),
            },
            Some(_) => "Silent instance: the game does not take the keyboard".to_string(),
            None => String::new(),
        };
        let mut facts: Vec<String> = Vec::new();
        let mut fps_hue = None;
        if let Some(running) = running {
            let version = content
                .engine
                .ready()
                .and_then(|engine| engine.version.clone())
                .unwrap_or_else(|| "Godot".into());
            match running.session.found_after() {
                Some(after) => facts.push(format!(
                    "Godot {} in this window, first picture in {:.1} s",
                    version.trim_end_matches(".stable"),
                    after.as_secs_f32()
                )),
                None => facts.push(format!(
                    "Starting for {:.0} s",
                    running.started.elapsed().as_secs_f32()
                )),
            }
            if let Some(fps) = running.fps {
                facts.push(format!("{} fps, {:.1} ms", fps.frames, fps.ms));
                fps_hue = Some(if fps.frames >= TARGET_FPS {
                    Hue::Success
                } else if fps.frames >= FLOOR_FPS {
                    Hue::Waiting
                } else {
                    Hue::Danger
                });
            }
            facts.push(
                if running.audible {
                    "Sound on"
                } else {
                    "Silent"
                }
                .into(),
            );
        }
        // The frame's cost, measured by the game on demand (its remote).
        let cost = controlled.map(|running| {
            let measuring = matches!(running.cost, Cost::Measuring(_));
            let (hue, line) = match (&running.cost, &running.remote_error) {
                (_, Some(error)) => (Some(Hue::Danger), format!("The game: {error}")),
                (Cost::None, None) => (None, "Cost not measured".to_string()),
                (Cost::Measuring(_), None) => (Some(Hue::Progress), "Measuring…".to_string()),
                (Cost::Done(measure), None) => (measure.hue(), measure.line()),
                (Cost::Failed(error), None) => {
                    (Some(Hue::Danger), format!("Measure failed: {error}"))
                }
            };
            let detail = match (&running.cost, &running.remote_error) {
                (Cost::Done(measure), None) => measure.detail(),
                _ => line.clone(),
            };
            // A row of its own under the facts: the measure is long, and
            // the button keeps its word.
            div()
                .flex()
                .items_center()
                .gap(space::XS)
                .px(space::LG)
                .pb(space::SM)
                .when_some(hue, |row, hue| row.child(dot(colors.hue(hue).solid)))
                .child(
                    strip_text(cx)
                        .flex_1()
                        .truncate()
                        .min_w_0()
                        .child(line)
                        .automation(Node::new(COST, Role::Status, "Frame cost").value(detail)),
                )
                .child(
                    div().flex_none().child(
                        Pill::new("live.measure", "Measure")
                            .icon(IconName::Cpu)
                            .disabled(measuring)
                            .when(measuring, |pill| {
                                pill.tooltip("Measure\nA measure is under way.")
                            })
                            .runs(Command::LiveMeasure, cx)
                            .on_click(cx.listener(|this, _, window, cx| {
                                let _ = this.run(Invocation::new(Command::LiveMeasure), window, cx);
                            })),
                    ),
                )
        });
        let facts_row = div()
            .flex()
            .items_center()
            .gap(space::MD)
            .px(space::LG)
            .py(space::SM)
            .child(strip_text(cx).flex_1().min_w_0().truncate().child(hint))
            .children(facts.into_iter().enumerate().map(|(index, fact)| {
                let hue = (index == 1).then_some(fps_hue).flatten();
                div()
                    .flex()
                    .flex_none()
                    .items_center()
                    .gap(space::XS)
                    .when_some(hue, |row, hue| row.child(dot(colors.hue(hue).solid)))
                    .child(strip_text(cx).child(fact))
            }));
        let footer = div()
            .flex()
            .flex_col()
            .border_t_1()
            .border_color(colors.hairline())
            .child(facts_row)
            .when_some(cost, |footer, cost| footer.child(cost));

        div()
            .flex_1()
            .min_h_0()
            .w_full()
            .flex()
            .flex_col()
            .bg(colors.surface)
            .child(strip)
            .child(area)
            .child(footer)
            .into_any_element()
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::{Hue, Measure, SPEEDS, speed_key, speed_label, speed_name};

    /// The game's answer to `GET /perf?frames=120&uncapped=1` at the Grande
    /// Salle of the Creux des Verriers, 18 December 2026, RX 7900 XTX.
    pub(crate) const PERF: &str = r#"{"adapter":"1.4.359 | AMD | AMD Radeon RX 7900 XTX","budget":{"floor_ms":16.67,"goal_ms":6.94,"median_meets_floor":true,"median_meets_goal":true,"p99_meets_floor":true,"p99_meets_goal":false,"verdict":"between"},"cpu_ms":{"max":5.039,"median":3.456,"p95":4.195,"p99":4.955},"draw_calls":{"max":1674.0,"median":1670.0,"p95":1673.0,"p99":1674.0},"frame_ms":{"max":9.429,"median":6.499,"p95":8.141,"p99":9.344},"frames":120,"gpu_ms":{"max":2.866,"median":2.395,"p95":2.711,"p99":2.815},"ok":true,"primitives":{"max":7678184.0,"median":7675864.0,"p95":7678088.0,"p99":7678184.0},"refresh_hz":240.0,"resolution":[1280,720],"scene":"res://ateliers/dedale/g-creux-des-verriers/Visiter.tscn","uncapped":true,"vsync":false,"walker":null}"#;

    #[test]
    fn a_measure_reads_the_game_s_answer() {
        let measure = Measure::read(PERF).unwrap();
        assert_eq!(measure.frames, 120);
        assert_eq!(measure.resolution, (1280, 720));
        assert_eq!(measure.budget.verdict, "between");
        assert_eq!(measure.hue(), Some(Hue::Waiting));
        assert_eq!(
            measure.line(),
            "Frame 6.5 ms median, 9.3 ms p99, between 144 and 60 fps · GPU 2.4 ms · CPU 3.5 ms · \
             1670 draw calls · 7.7 M primitives · 1280×720"
        );
        assert_eq!(
            measure.detail(),
            "Frame 6.5 ms median, 9.3 ms p99, between 144 and 60 fps · GPU 2.4 ms · CPU 3.5 ms · \
             1670 draw calls · 7.7 M primitives · 1280×720, vsync off"
        );
    }

    /// The same route since the remote splits the passes: the camp of the
    /// mine (`c-mine`), 18 December 2026, RX 7900 XTX.
    #[test]
    fn the_walker_is_read_from_the_state() {
        let walker = super::Walker::read(
            r#"{"ok":true,"walker":{"feet":[-30.0,16.0,16.0],"heading_deg":-8.1,"pitch_deg":0.2}}"#,
        )
        .unwrap()
        .unwrap();
        assert_eq!(walker.feet, [-30.0, 16.0, 16.0]);
        assert!((walker.heading_deg + 8.1).abs() < 1e-4);
        assert_eq!(
            super::Walker::read(r#"{"ok":true,"walker":null}"#),
            Ok(None)
        );
        assert!(super::Walker::read(r#"{"ok":false,"detail":"no game"}"#).is_err());
    }

    const PERF_PASSES: &str = r#"{"adapter":"1.4.359 | AMD | AMD Radeon RX 7900 XTX","budget":{"floor_ms":16.67,"goal_ms":6.94,"median_meets_floor":true,"median_meets_goal":false,"p99_meets_floor":true,"p99_meets_goal":false,"verdict":"between"},"cpu_ms":{"max":1.519,"median":1.085,"p95":1.414,"p99":1.479},"draw_calls":{"max":944.0,"median":944.0,"p95":944.0,"p99":944.0},"frame_ms":{"max":13.05,"median":8.158,"p95":11.039,"p99":12.579},"frames":120,"gpu_ms":{"max":12.224,"median":7.186,"p95":9.748,"p99":11.804},"ok":true,"passes":{"canvas":{"draw_calls":{"max":25.0,"median":25.0,"p95":25.0,"p99":25.0},"primitives":{"max":1142.0,"median":1142.0,"p95":1142.0,"p99":1142.0}},"shadows":{"draw_calls":{"max":507.0,"median":507.0,"p95":507.0,"p99":507.0},"primitives":{"max":8691738.0,"median":8691738.0,"p95":8691738.0,"p99":8691738.0}},"view":{"draw_calls":{"max":437.0,"median":437.0,"p95":437.0,"p99":437.0},"primitives":{"max":13092013.0,"median":13092013.0,"p95":13092013.0,"p99":13092013.0}}},"primitives":{"max":21783751.0,"median":21783751.0,"p95":21783751.0,"p99":21783751.0},"refresh_hz":240.0,"resolution":[1280,720],"scene":"res://ateliers/dedale/c-mine/Visiter.tscn","uncapped":true,"vsync":false,"walker":{"eyes":[-30.0,17.72,16.0],"feet":[-30.0,16.0,16.0],"heading_deg":-8.1,"pitch_deg":0.2,"walking":true}}"#;

    #[test]
    fn a_measure_splits_the_draw_calls_by_pass() {
        let measure = Measure::read(PERF_PASSES).unwrap();
        let passes = measure.passes.unwrap();
        assert_eq!(
            passes.view.draw_calls.median + passes.shadows.draw_calls.median,
            measure.draw_calls.median
        );
        assert_eq!(
            measure.line(),
            "Frame 8.2 ms median, 12.6 ms p99, between 144 and 60 fps · GPU 7.2 ms · CPU 1.1 ms · \
             944 draw calls, 507 for shadows · 21.8 M primitives · 1280×720"
        );
        assert_eq!(
            measure.detail(),
            "Frame 8.2 ms median, 12.6 ms p99, between 144 and 60 fps · GPU 7.2 ms · CPU 1.1 ms · \
             944 draw calls (437 view, 507 shadows, 25 canvas) · 21.8 M primitives · 1280×720, \
             vsync off"
        );
        // A game whose remote predates the passes still reads.
        assert_eq!(Measure::read(PERF).unwrap().passes, None);
    }

    #[test]
    fn a_refused_measure_says_why() {
        let refused = r#"{"ok":false,"error":"NOT_DRAWN","detail":"the window is minimized or hidden, the game draws nothing to measure"}"#;
        assert_eq!(
            Measure::read(refused).unwrap_err(),
            "the window is minimized or hidden, the game draws nothing to measure"
        );
        assert!(Measure::read("not json").is_err());
    }

    #[test]
    fn speeds_have_a_key_a_name_and_a_label() {
        assert_eq!(SPEEDS.map(speed_key), ["0.25", "0.5", "1", "2"]);
        assert_eq!(
            SPEEDS.map(speed_name),
            ["quarter", "half", "normal", "double"]
        );
        assert_eq!(SPEEDS.map(speed_label), ["¼×", "½×", "1×", "2×"]);
    }
}
