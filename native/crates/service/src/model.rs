//! The service's data, as the client returns it.
//!
//! Each type decodes the JSON the service sends (recorded under
//! `crates/fake-service/recordings`), and keeps only what the application
//! reads. Fields the service may omit are optional or default to empty, so
//! an older run, written before `run.json` existed, still decodes. Wire
//! values that are French words (a vignette's source, a verdict's choice, a
//! job's state) become English variants here, with a variant for any word a
//! newer service may add.

use serde::{Deserialize, Serialize};
use serde_json::Value;

/// A vignette: a place the core renders, from a code recipe or a data scene.
#[derive(Clone, Debug, PartialEq, Deserialize, Serialize)]
pub struct Vignette {
    /// Its stable name, such as `v06_moulin_pastorale`.
    pub name: String,
    pub source: Source,
    /// "V06 ... : what it shows", French.
    pub title: String,
    /// The title cut for a list, such as "V06 · Le moulin de la Basse-Vive";
    /// empty from an older service.
    #[serde(default)]
    pub short_title: String,
    /// The intention the vignette must convey, French.
    #[serde(default)]
    pub personality: String,
    /// Its runs' names, newest first.
    #[serde(default)]
    pub runs: Vec<String>,
    /// Its newest run, when it has one.
    #[serde(default)]
    pub latest: Option<Run>,
    /// For a data scene: how far the scene has moved on since that run.
    #[serde(default)]
    pub render_state: Option<RenderState>,
}

/// A data scene's revision against its latest render's.
#[derive(Clone, Debug, PartialEq, Deserialize, Serialize)]
pub struct RenderState {
    /// The scene's revision now.
    pub scene_rev: String,
    /// The revision the latest run rendered, when it recorded one.
    #[serde(default)]
    pub render_rev: Option<String>,
    /// How many named changes came after the render; `None` when the
    /// render's revision is not in the scene's history.
    #[serde(default)]
    pub behind: Option<u32>,
    /// Those changes' ids, oldest first, such as `c9`.
    #[serde(default)]
    pub changes: Vec<String>,
}

/// What a playable place is, by the folder of the game it lives in.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum PlaceKind {
    /// A zone of the regional plan (`godot/ateliers/dedale`), with its letter.
    Zone,
    /// An assembled place (`assemblage_tuiles`, `aubepine_autonome`).
    Place,
    /// A study: semantic maps, biome variations and any other family.
    Study,
    #[serde(other)]
    Other,
}

/// A place of the game the player can walk: a folder of `godot/ateliers`
/// with its map (`carte.json`) and its playable scene (`Visiter.tscn`).
#[derive(Clone, Debug, PartialEq, Deserialize, Serialize)]
pub struct Place {
    /// Its folder's name, such as `moulin-de-la-basse-vive`; unique within
    /// its family only.
    pub name: String,
    /// The folder it lives in under `godot/ateliers`, such as `dedale`.
    pub family: String,
    pub kind: PlaceKind,
    /// Its title, French, such as "G · Le Creux des Verriers, la caverne des fraudeurs".
    pub title: String,
    /// The title without the zone's letter and what follows the first comma.
    pub short_title: String,
    /// The zone's letter, for a zone.
    #[serde(default)]
    pub zone: Option<String>,
    /// The style it is dressed in, when it names one.
    #[serde(default)]
    pub style: Option<String>,
    /// How many stations (cameras) its map holds.
    #[serde(default)]
    pub stations: u32,
    #[serde(default)]
    pub intention: Option<String>,
    /// The scene the player walks, such as
    /// `res://ateliers/dedale/g-creux-des-verriers/Visiter.tscn`.
    pub scene: String,
    /// When a file of its folder last changed, in milliseconds since the epoch.
    #[serde(default)]
    pub modified: Option<i64>,
}

impl Place {
    /// The key that names it across families: `<family>/<name>`.
    pub fn key(&self) -> String {
        format!("{}/{}", self.family, self.name)
    }
}

/// The game's Godot engine, as the project names it (`outils/godot/engine.cfg`).
#[derive(Clone, Debug, PartialEq, Deserialize, Serialize)]
pub struct Engine {
    /// The Godot project's folder (`<game>/godot`).
    pub project: String,
    #[serde(default)]
    pub version: Option<String>,
    /// The graphical executable.
    #[serde(default)]
    pub editor: Option<String>,
    /// The console executable.
    #[serde(default)]
    pub console: Option<String>,
    #[serde(default)]
    pub editor_exists: bool,
    #[serde(default)]
    pub console_exists: bool,
    /// What could not be read, such as a missing environment variable.
    #[serde(default)]
    pub errors: Vec<String>,
}

/// A style of the style layer: how a place is drawn.
#[derive(Clone, Debug, PartialEq, Deserialize, Serialize)]
pub struct Style {
    /// Its name, such as `doux_fleurs`.
    pub name: String,
    /// Its title, French.
    #[serde(default)]
    pub title: Option<String>,
    /// The style it builds on.
    #[serde(default)]
    pub base: Option<String>,
    /// Why it was made: the owner's words, French.
    #[serde(default)]
    pub reason: Option<String>,
}

impl Vignette {
    /// The title without what follows its first colon: the place's name,
    /// such as "V06 ... Le moulin de la Basse-Vive".
    pub fn short_title(&self) -> &str {
        short_title(&self.title)
    }

    /// Whether the vignette is a data scene, with an Outliner and named
    /// changes.
    pub fn is_scene(&self) -> bool {
        self.source == Source::Scene
    }
}

/// The part of a title before its first colon, trimmed; the whole title
/// when it has none.
pub fn short_title(title: &str) -> &str {
    title.split(':').next().unwrap_or(title).trim()
}

/// Where a vignette comes from.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Source {
    /// A data scene under `experiences/calque/scenes/`.
    Scene,
    /// A code recipe under `experiences/calque/vignettes/`.
    Recipe,
    #[serde(other)]
    Other,
}

/// One render of a vignette.
#[derive(Clone, Debug, PartialEq, Deserialize, Serialize)]
pub struct Run {
    /// Its name, the time it started: `20261217-031606-946`.
    pub run: String,
    /// When it ended, as the service's local clock time.
    #[serde(default)]
    pub t: Option<String>,
    #[serde(default)]
    pub actor: Option<String>,
    #[serde(default)]
    pub seconds: Option<f64>,
    #[serde(default)]
    pub ok: Option<bool>,
    /// Its image files, `<light>__<view>.png`, sorted.
    #[serde(default)]
    pub images: Vec<String>,
    /// The scene revision it rendered, for a data scene.
    #[serde(default)]
    pub rev: Option<String>,
    /// What the version tries, as its author named it (`render --label`,
    /// 20 December 2026): `trial: painted runs, set aside`.
    #[serde(default)]
    pub label: Option<String>,
    /// Still rendering, or cut short: its render has not ended (the core
    /// writes its record when it ends). Served since 18 December 2026.
    #[serde(default)]
    pub rendering: bool,
}

/// A run with what its board needs: its lights and views in the order the
/// recipe gives them, its images and the verdicts given on it.
#[derive(Clone, Debug, PartialEq, Deserialize, Serialize)]
pub struct RunDetail {
    pub run: String,
    pub name: String,
    #[serde(default)]
    pub t: Option<String>,
    #[serde(default)]
    pub actor: Option<String>,
    #[serde(default)]
    pub ok: Option<bool>,
    #[serde(default)]
    pub rev: Option<String>,
    /// The lights (the service's "variants"), in the recipe's order.
    #[serde(default, rename = "variants")]
    pub lights: Vec<String>,
    /// The views, in the recipe's order: the first is the arrival.
    #[serde(default)]
    pub views: Vec<String>,
    #[serde(default)]
    pub images: Vec<String>,
    #[serde(default)]
    pub verdicts: Vec<Verdict>,
}

impl RunDetail {
    /// The file of the image of `light` seen from `view`, when the run has it.
    pub fn image(&self, light: &str, view: &str) -> Option<&str> {
        let file = image_file(light, view);
        self.images
            .iter()
            .find(|image| **image == file)
            .map(String::as_str)
    }
}

/// The file name the core gives the image of `light` seen from `view`.
pub fn image_file(light: &str, view: &str) -> String {
    format!("{light}__{view}.png")
}

/// The light and the view an image file shows, from its name.
pub fn image_parts(file: &str) -> Option<(&str, &str)> {
    file.strip_suffix(".png")?.split_once("__")
}

/// A data scene's Outliner: its entities and the revision they are at.
#[derive(Clone, Debug, PartialEq, Deserialize, Serialize)]
pub struct Outliner {
    pub name: String,
    #[serde(default)]
    pub title: String,
    /// The scene's revision, such as `rev_7873a68a9ba5`.
    pub rev: String,
    /// Whether the history's last revision is the scene on disk.
    #[serde(default)]
    pub sync: bool,
    #[serde(default)]
    pub entities: Vec<Entity>,
    /// What the scene's checks found, as the service words it.
    #[serde(default)]
    pub warnings: Vec<Value>,
    /// The change the scene's Undo would revert: its latest live edit, by
    /// anyone (the core's `scene.steps`). Served since 18 December 2026.
    #[serde(default)]
    pub undo: Option<Step>,
    /// The undo the scene's Redo would revert, unless an edit came after it.
    #[serde(default)]
    pub redo: Option<Step>,
}

/// Undo or Redo.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum StepKind {
    Undo,
    Redo,
}

impl StepKind {
    /// Its route, `undo` or `redo`.
    pub fn key(self) -> &'static str {
        match self {
            Self::Undo => "undo",
            Self::Redo => "redo",
        }
    }

    /// The operation, for an error: "undoing".
    pub fn doing(self) -> &'static str {
        match self {
            Self::Undo => "undoing",
            Self::Redo => "redoing",
        }
    }

    /// The change it would revert in `scene`, if any.
    pub fn of(self, scene: &Outliner) -> Option<&Step> {
        match self {
            Self::Undo => scene.undo.as_ref(),
            Self::Redo => scene.redo.as_ref(),
        }
    }
}

/// The change an Undo or a Redo would revert.
#[derive(Clone, Debug, PartialEq, Deserialize, Serialize)]
pub struct Step {
    pub id: String,
    #[serde(default)]
    pub label: String,
    #[serde(default)]
    pub actor: String,
}

/// One entity of a data scene.
#[derive(Clone, Debug, PartialEq, Deserialize, Serialize)]
pub struct Entity {
    pub id: String,
    #[serde(default)]
    pub name: String,
    /// What it is, such as `moulin` or `haie`.
    pub kind: String,
    #[serde(default)]
    pub hidden: bool,
    /// The last named change that touched it.
    #[serde(default)]
    pub last: Option<LastChange>,
}

/// The last change of an entity.
#[derive(Clone, Debug, PartialEq, Deserialize, Serialize)]
pub struct LastChange {
    pub actor: String,
    #[serde(default)]
    pub label: String,
    #[serde(default)]
    pub rev: Option<String>,
    #[serde(default)]
    pub t: Option<String>,
}

/// A named change of a data scene.
#[derive(Clone, Debug, PartialEq, Deserialize, Serialize)]
pub struct Change {
    /// `c1`, `c2`...: never reused, where revisions can repeat after a revert.
    pub id: String,
    pub rev: String,
    #[serde(default)]
    pub parent: Option<String>,
    #[serde(default)]
    pub t: Option<String>,
    #[serde(default)]
    pub actor: String,
    #[serde(default)]
    pub label: String,
    /// Its operations, as the service records them.
    #[serde(default)]
    pub ops: Vec<Value>,
    /// The id of the change it reverts, for a revert, an Undo or a Redo
    /// recorded since 18 December 2026.
    #[serde(default)]
    pub reverts: Option<String>,
}

/// A style given to a scene: the named change, the places' files it was
/// written into at once (none when no place is dressed from the scene),
/// and the render the service queued.
#[derive(Clone, Debug, PartialEq, Deserialize, Serialize)]
pub struct Styled {
    pub change: ChangeMade,
    #[serde(default)]
    pub written: Option<Vec<String>>,
    #[serde(default)]
    pub job: Option<Job>,
}

/// A change reverted: the new change that undid it, and the render the
/// service queued.
#[derive(Clone, Debug, PartialEq, Deserialize, Serialize)]
pub struct Reverted {
    pub change: ChangeMade,
    #[serde(default)]
    pub job: Option<Job>,
}

/// A change the service just made.
#[derive(Clone, Debug, PartialEq, Deserialize, Serialize)]
pub struct ChangeMade {
    pub id: String,
    pub rev: String,
    #[serde(default)]
    pub label: String,
    /// What the scene's critics found once it was made, as the core words
    /// it (`{code, detail, ...}`); a named change answers them, a revert
    /// does not.
    #[serde(default)]
    pub warnings: Vec<Value>,
}

/// One entry of the activity feed.
#[derive(Clone, Debug, PartialEq, Deserialize, Serialize)]
pub struct ActivityEntry {
    /// Its place in the feed, from 0: the next read asks for `after = n + 1`.
    pub n: u64,
    #[serde(default)]
    pub t: Option<String>,
    #[serde(default)]
    pub actor: String,
    /// What happened, as the service names it (see [`ActivityEntry::kind`]).
    #[serde(rename = "kind")]
    pub kind_name: String,
    /// The vignette it concerns.
    #[serde(default)]
    pub name: Option<String>,
    #[serde(default)]
    pub run: Option<String>,
    #[serde(default)]
    pub rev: Option<String>,
    #[serde(default)]
    pub label: Option<String>,
    #[serde(default)]
    pub detail: Option<String>,
    /// How many operations a change made.
    #[serde(default)]
    pub ops: Option<u64>,
    /// Whether a render succeeded.
    #[serde(default)]
    pub ok: Option<bool>,
    #[serde(default)]
    pub seconds: Option<f64>,
    /// How many images a render made.
    #[serde(default)]
    pub images: Option<u64>,
    /// A verdict's choice.
    #[serde(default)]
    pub choice: Option<String>,
    /// A named change's id (`c4`), since 18 December 2026: its revision
    /// may repeat after a revert, its id never does.
    #[serde(default)]
    pub change: Option<String>,
    /// A cost's place, by name, its verdict and its numbers.
    #[serde(default)]
    pub place: Option<String>,
    #[serde(default)]
    pub verdict: Option<String>,
    #[serde(default)]
    pub worst_p99_ms: Option<f64>,
    #[serde(default)]
    pub median_ms: Option<f64>,
    #[serde(default)]
    pub worst_station: Option<String>,
    /// A deliverable's id, its title, and a verdict's note on it.
    #[serde(default)]
    pub deliverable: Option<String>,
    #[serde(default)]
    pub title: Option<String>,
    #[serde(default)]
    pub note: Option<String>,
    /// A style written (since 18 December 2026): the style, and the places
    /// it was written into, by name, none when no place is dressed from the
    /// scene. Older lines say it in `detail` only.
    #[serde(default)]
    pub style: Option<String>,
    #[serde(default)]
    pub places: Option<Vec<String>>,
    /// How many captures a `game captures` or `game arrive` took.
    #[serde(default)]
    pub count: Option<u64>,
    /// Whether a crossing (`game cross`) found the passage closed.
    #[serde(default)]
    pub closed: Option<bool>,
    /// The model a `game place` put down, or the node it or `game remove`
    /// touched.
    #[serde(default)]
    pub model: Option<String>,
    #[serde(default)]
    pub path: Option<String>,
    /// A verdict's light and view, when it judged one of them.
    #[serde(default)]
    pub variant: Option<String>,
    #[serde(default)]
    pub view: Option<String>,
    /// A blind pair's answer, `left`, `right` or `equal`, and its two sides'
    /// light and run, since 18 December 2026 (before, only in `detail`).
    #[serde(default)]
    pub winner: Option<String>,
    #[serde(default)]
    pub left_light: Option<String>,
    #[serde(default)]
    pub left_run: Option<String>,
    #[serde(default)]
    pub right_light: Option<String>,
    #[serde(default)]
    pub right_run: Option<String>,
}

/// What an activity entry records.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ActivityKind {
    /// A named change of a data scene.
    Change,
    /// A render that ended.
    Render,
    /// A render that started.
    RenderStart,
    /// A style applied to a place.
    Style,
    Verdict,
    /// A blind pair judged.
    Pair,
    /// A place's cost measured at every station.
    Cost,
    /// An agent handed a lot over (`calque.py deliver`).
    Deliver,
    /// A verdict on a deliverable.
    DeliverableVerdict,
    /// Captures of a running place (`game captures`, `game arrive`).
    Captures,
    /// A passage crossed with the game's walker (`game cross`).
    Cross,
    /// A model put down or a node taken out of a running place, to try it.
    Try,
    Other,
}

impl ActivityEntry {
    pub fn kind(&self) -> ActivityKind {
        match self.kind_name.as_str() {
            "change" => ActivityKind::Change,
            "render" => ActivityKind::Render,
            "render-start" => ActivityKind::RenderStart,
            "style" => ActivityKind::Style,
            "verdict" => ActivityKind::Verdict,
            "pair" => ActivityKind::Pair,
            "cost" => ActivityKind::Cost,
            "deliver" => ActivityKind::Deliver,
            "deliverable-verdict" => ActivityKind::DeliverableVerdict,
            "captures" | "arrive" => ActivityKind::Captures,
            "cross" => ActivityKind::Cross,
            "place" | "remove" => ActivityKind::Try,
            _ => ActivityKind::Other,
        }
    }
}

/// The game project the service works on.
#[derive(Clone, Debug, PartialEq, Deserialize, Serialize)]
pub struct Project {
    /// Its name, from `godot/project.godot`.
    pub name: String,
    /// The repository's folder.
    #[serde(default)]
    pub root: Option<String>,
    #[serde(default)]
    pub branch: Option<String>,
    /// The checked-out commit, abbreviated.
    #[serde(default)]
    pub commit: Option<String>,
    /// Whether tracked files differ from that commit; `None` when git could
    /// not tell.
    #[serde(default)]
    pub modified: Option<bool>,
}

/// One entity of a data scene with every parameter it sets, as its scene
/// file holds it.
#[derive(Clone, Debug, PartialEq, Deserialize, Serialize)]
pub struct EntityDetail {
    pub id: String,
    #[serde(default)]
    pub name: String,
    /// Its kind, a French word of the core's contract, such as `feuillu`.
    pub kind: String,
    /// Its parameters by their French key (`at`, `h`, `couronne`...); the
    /// common keys `id`, `name` and `kind` are not repeated here.
    #[serde(flatten)]
    pub params: serde_json::Map<String, Value>,
}

impl EntityDetail {
    /// A parameter's value as numbers: one number, or a list of numbers such
    /// as a position or a colour. `None` for text, flags and nested lists.
    pub fn numbers(&self, key: &str) -> Option<Vec<f64>> {
        match self.params.get(key)? {
            Value::Number(number) => number.as_f64().map(|n| vec![n]),
            Value::Array(items) => items.iter().map(Value::as_f64).collect(),
            _ => None,
        }
    }
}

/// A place's cost measured at every station by the running game
/// (`POST /sweep` of the game's remote), as `calque.py game cost`
/// recorded it: vsync off, against the game's budget of 144 frames per
/// second as the goal and 60 as the floor.
#[derive(Clone, Debug, PartialEq, Deserialize, Serialize)]
pub struct CostSweep {
    #[serde(default)]
    pub t: Option<String>,
    #[serde(default)]
    pub actor: String,
    /// The place, by name (`g-creux-des-verriers`).
    pub place: String,
    #[serde(default)]
    pub scene: Option<String>,
    /// The game repository's commit, and whether its work tree differed.
    #[serde(default)]
    pub commit: Option<String>,
    #[serde(default)]
    pub modified: Option<bool>,
    /// `goal`, `between` or `under_floor`, from the worst station's p99.
    pub verdict: CostVerdict,
    pub worst_p99_ms: f64,
    pub median_of_medians_ms: f64,
    pub worst: CostWorst,
    pub frames: u32,
    pub resolution: (u32, u32),
    #[serde(default)]
    pub adapter: Option<String>,
    #[serde(default)]
    pub engine: Option<String>,
    #[serde(default)]
    pub seconds: Option<f64>,
    pub rows: Vec<CostRow>,
    /// The two sweeps of one `calque.py game cadence` (the reception
    /// checklist's 1920×1080 and 640×360) share it; none for a sweep alone.
    #[serde(default)]
    pub cadence: Option<String>,
    /// The sweep on the reference PC Kevin chose on 18 December 2026
    /// (`target_pc.json` of the core), estimated, or why it is not.
    #[serde(default)]
    pub target_pc: Option<TargetEstimate>,
    /// The stations the display held at the screen's rate, when it held
    /// enough of them that the sweep is not a measure of the place (the core
    /// flags it, 18 December 2026); none for a sweep that measured.
    #[serde(default)]
    pub paced: Option<PacedSweep>,
    /// The weather the sweep was taken in (the game's climate), held over its
    /// stations since 18 December 2026; none for an older sweep or a scene
    /// without weather.
    #[serde(default)]
    pub weather: Option<SweepWeather>,
}

/// The weather of a sweep. In auto the game's episode turns from dry to rain
/// every 270 s, so two sweeps compare only in the same weather.
#[derive(Clone, Debug, PartialEq, Deserialize, Serialize)]
pub struct SweepWeather {
    /// `author`, `auto`, `manual` or `shower`.
    pub mode: String,
    /// The game's name of the condition (`Sec`, `Averse`).
    pub condition: String,
    /// Rain from 0 to 1.
    #[serde(default)]
    pub rain: f64,
    /// The ground's wetness from 0 to 1.
    #[serde(default)]
    pub wet: f64,
    /// Whether the weather stood still over the sweep.
    #[serde(default)]
    pub held: bool,
}

/// A sweep the display held: its stations whose frame sat on the screen's
/// period, by id, out of how many.
#[derive(Clone, Debug, PartialEq, Deserialize, Serialize)]
pub struct PacedSweep {
    pub stations: Vec<String>,
    pub of: u32,
}

/// A sweep estimated on the reference PC: the core scales each station by
/// whichever of its GPU or CPU time bounds it, with a low and a high factor
/// for the card; the verdict takes the high one.
#[derive(Clone, Debug, PartialEq, Deserialize, Serialize)]
pub struct TargetEstimate {
    pub estimated: bool,
    /// The reference PC, by name ("RTX 3060 class at 1920 x 1080").
    pub pc: String,
    /// Why the sweep is not estimated (another screen size).
    #[serde(default)]
    pub why: Option<String>,
    #[serde(default)]
    pub verdict: Option<CostVerdict>,
    #[serde(default)]
    pub worst: Option<TargetWorst>,
    #[serde(default)]
    pub stations_under_floor: Option<u32>,
    /// Each station on the reference, low and high.
    #[serde(default)]
    pub rows: Vec<TargetRow>,
    /// `parts`: the GPU's or CPU's time scaled apart from the rest of the
    /// frame; `whole_frame`: an older sweep, the whole frame scaled by the
    /// bound's factor; `mixed`. None before 18 December 2026's evening.
    #[serde(default)]
    pub method: Option<String>,
}

/// One station on the reference PC.
#[derive(Clone, Debug, PartialEq, Deserialize, Serialize)]
pub struct TargetRow {
    pub index: u32,
    pub id: String,
    /// From the high factor.
    pub verdict: CostVerdict,
    /// `gpu` or `cpu`.
    #[serde(default)]
    pub bound: Option<String>,
    pub low: TargetFrame,
    pub high: TargetFrame,
}

/// A station's frame on the reference PC, milliseconds.
#[derive(Clone, Debug, PartialEq, Deserialize, Serialize)]
pub struct TargetFrame {
    pub frame_ms_median: f64,
    pub frame_ms_p99: f64,
}

/// The station worst on the reference PC, and what bounds it there.
#[derive(Clone, Debug, PartialEq, Deserialize, Serialize)]
pub struct TargetWorst {
    pub id: String,
    /// `gpu` or `cpu`.
    pub bound: String,
    pub frame_ms_p99_low: f64,
    pub frame_ms_p99_high: f64,
}

/// The station whose p99 is the worst.
#[derive(Clone, Debug, PartialEq, Deserialize, Serialize)]
pub struct CostWorst {
    pub index: u32,
    pub id: String,
    #[serde(default)]
    pub name: Option<String>,
}

/// One station's measure.
#[derive(Clone, Debug, PartialEq, Deserialize, Serialize)]
pub struct CostRow {
    pub index: u32,
    pub id: String,
    /// The station's name in the place, when it was recorded.
    #[serde(default)]
    pub name: Option<String>,
    pub verdict: CostVerdict,
    pub frame_ms_median: f64,
    pub frame_ms_p99: f64,
    pub gpu_ms_median: f64,
    pub cpu_ms_median: f64,
    pub draw_calls: f64,
    pub primitives: f64,
    /// The shadows' share of the draw calls; sweeps before 18 December 2026
    /// did not record it.
    #[serde(default)]
    pub shadow_draw_calls: Option<f64>,
    /// Where the station's hitches came from, recorded since the evening of
    /// 18 December 2026; none for an older sweep.
    #[serde(default)]
    pub spikes: Option<StationSpikes>,
}

/// The frames of a station's measure well beyond its median (1.25 times),
/// by where each came from: the GPU, the CPU, or outside the frame's work
/// (the driver, the compositor, a wait).
#[derive(Clone, Debug, PartialEq, Deserialize, Serialize)]
pub struct StationSpikes {
    pub count: u32,
    pub by_source: SpikeSources,
    /// The share of the p99's excess over the median each source accounts
    /// for, from 0 to 1.
    pub share_of_p99: SpikeShares,
}

#[derive(Clone, Copy, Debug, PartialEq, Deserialize, Serialize)]
pub struct SpikeSources {
    pub gpu: u32,
    pub cpu: u32,
    pub outside: u32,
}

#[derive(Clone, Copy, Debug, PartialEq, Deserialize, Serialize)]
pub struct SpikeShares {
    pub gpu: f64,
    pub cpu: f64,
    pub outside: f64,
}

/// A measure against the game's budget.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum CostVerdict {
    /// Within 144 frames per second.
    Goal,
    /// Between 144 and 60.
    Between,
    /// Under 60.
    UnderFloor,
    /// The display paced the frames: no verdict.
    HeldByVsync,
    #[serde(other)]
    Other,
}

impl CostVerdict {
    pub fn key(self) -> &'static str {
        match self {
            Self::Goal => "goal",
            Self::Between => "between",
            Self::UnderFloor => "under_floor",
            Self::HeldByVsync => "held_by_vsync",
            Self::Other => "other",
        }
    }

    /// In words, against the budget.
    pub fn words(self) -> &'static str {
        match self {
            Self::Goal => "within 144 fps",
            Self::Between => "between 144 and 60 fps",
            Self::UnderFloor => "under 60 fps",
            Self::HeldByVsync => "held by vsync",
            Self::Other => "no verdict",
        }
    }
}

/// A verdict the person gave on a run, a light or a view.
#[derive(Clone, Debug, PartialEq, Deserialize, Serialize)]
pub struct Verdict {
    #[serde(default)]
    pub t: Option<String>,
    #[serde(default)]
    pub actor: String,
    pub name: String,
    pub run: String,
    #[serde(default, rename = "variant")]
    pub light: Option<String>,
    #[serde(default)]
    pub view: Option<String>,
    pub choice: Choice,
    #[serde(default)]
    pub note: String,
}

/// What a verdict decides.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize, Serialize)]
pub enum Choice {
    #[serde(rename = "garder")]
    Keep,
    #[serde(rename = "reprendre")]
    Rework,
    #[serde(rename = "rejeter")]
    Reject,
    #[serde(other)]
    Other,
}

/// One side of a blind pair: one image of a study, from one run under one
/// light, at one view (`noyau.next_pair`).
#[derive(Clone, Debug, PartialEq, Eq, Deserialize, Serialize)]
pub struct PairSide {
    pub name: String,
    pub run: String,
    #[serde(rename = "variant")]
    pub light: String,
    pub view: String,
    /// The image's file in the run, `<light>__<view>.png`.
    pub file: String,
}

/// Two images of the same view of a study, from two runs or two lights,
/// in an order drawn at random: which is which stays hidden until the
/// person chooses (`GET /api/pair/next`).
#[derive(Clone, Debug, PartialEq, Eq, Deserialize, Serialize)]
pub struct BlindPair {
    pub left: PairSide,
    pub right: PairSide,
}

/// The side a blind pair's answer prefers.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize, Serialize)]
pub enum Winner {
    #[serde(rename = "left")]
    Left,
    #[serde(rename = "right")]
    Right,
    /// The person can't tell them apart.
    #[serde(rename = "equal")]
    Equal,
    #[serde(other)]
    Other,
}

/// An answer on a blind pair, as the core records it (`noyau.pair`,
/// `paires.jsonl`).
#[derive(Clone, Debug, PartialEq, Deserialize, Serialize)]
pub struct PairAnswer {
    #[serde(default)]
    pub t: Option<String>,
    #[serde(default)]
    pub actor: String,
    pub left: PairSide,
    pub right: PairSide,
    pub winner: Winner,
    #[serde(default)]
    pub note: String,
}

/// What an agent handed over at the end of a lot (`calque.py
/// deliver`, the core's `livrables.py`), with the person's latest verdict.
#[derive(Clone, Debug, PartialEq, Deserialize, Serialize)]
pub struct Deliverable {
    /// `<yyyymmdd-hhmmss>-<place>`, unique.
    pub id: String,
    #[serde(default)]
    pub t: Option<String>,
    #[serde(default)]
    pub actor: String,
    /// The place, by name, and its family: `dedale/c-mine` is the key the
    /// project tree opens.
    pub place: String,
    #[serde(default)]
    pub family: Option<String>,
    /// `zone`, `place` or `study`, as `/api/places` says; `sketch` for a
    /// vignette handed over with its rendered versions (`family` is `sketch`).
    #[serde(default)]
    pub kind: Option<String>,
    /// The place's short title (`La mine du camp`).
    #[serde(default)]
    pub place_title: Option<String>,
    /// What it is, in a few words (`Mine: crossing lit`).
    pub title: String,
    /// What changed, in two sentences.
    pub summary: String,
    /// The playable scene, `res://.../Visiter.tscn`.
    #[serde(default)]
    pub scene: Option<String>,
    #[serde(default)]
    pub commit: Option<String>,
    #[serde(default)]
    pub modified: Option<bool>,
    /// The ticket it answers, as a path of the game repository.
    #[serde(default)]
    pub ticket: Option<String>,
    /// Every station captured, by capture name, before and after.
    #[serde(default)]
    pub stations: Vec<DeliveredStation>,
    /// The capture to show first: the one that changed most, unless the
    /// agent chose.
    #[serde(default)]
    pub featured: Option<String>,
    /// The board of what changed (`board.png`), when before and after were
    /// compared or the agent gave one.
    #[serde(default)]
    pub board: Option<String>,
    #[serde(default)]
    pub checks: Vec<DeliveredCheck>,
    /// The place's latest `game cadence`, when attached.
    #[serde(default)]
    pub cadence: Option<DeliveredCadence>,
    /// The place's activity since its previous deliverable, oldest first.
    #[serde(default)]
    pub trail: Vec<ActivityEntry>,
    /// The person's latest verdict; agents' verdicts never set it.
    #[serde(default)]
    pub verdict: Option<DeliverableVerdict>,
    pub state: DeliverableState,
    /// What agents said of it, kept apart from the person's verdict.
    #[serde(default)]
    pub other_verdicts: Vec<DeliverableVerdict>,
}

impl Deliverable {
    /// The place's key in the project tree, `<family>/<name>`.
    pub fn place_key(&self) -> Option<String> {
        self.family
            .as_ref()
            .map(|family| format!("{family}/{}", self.place))
    }

    /// The station shown first.
    pub fn featured_station(&self) -> Option<&DeliveredStation> {
        self.featured
            .as_ref()
            .and_then(|name| self.stations.iter().find(|station| station.name == *name))
            .or_else(|| self.stations.first())
    }
}

/// One station of a deliverable: its capture before and after, as files of
/// the deliverable's folder.
#[derive(Clone, Debug, PartialEq, Deserialize, Serialize)]
pub struct DeliveredStation {
    /// The capture's name, `04-carrefour-bas.png` (`-back` for the way back).
    pub name: String,
    /// Its name without the extension.
    pub label: String,
    #[serde(default)]
    pub before: Option<String>,
    #[serde(default)]
    pub after: Option<String>,
    /// The share of the view that changed between before and after, the
    /// living pixels set aside (`calque.py compare`).
    #[serde(default)]
    pub changed_share: Option<f64>,
}

/// A check the agent ran, or the core added (captures, comparison, cadence).
#[derive(Clone, Debug, PartialEq, Deserialize, Serialize)]
pub struct DeliveredCheck {
    pub label: String,
    pub state: CheckState,
    #[serde(default)]
    pub detail: Option<String>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum CheckState {
    Pass,
    Fail,
    /// Not done, or not decided.
    Open,
    #[serde(other)]
    Other,
}

/// The reception checklist's cadence case, as a deliverable attaches it:
/// the place at 1920×1080 and 640×360, the verdict from the larger size's
/// worst station measured again over 600 frames.
#[derive(Clone, Debug, PartialEq, Deserialize, Serialize)]
pub struct DeliveredCadence {
    pub id: String,
    pub verdict: CostVerdict,
    /// The larger size first.
    pub sizes: Vec<CadenceSize>,
    /// `geometry`, `pixels` or `both`: what the cost follows.
    #[serde(default)]
    pub follows: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Deserialize, Serialize)]
pub struct CadenceSize {
    pub resolution: (u32, u32),
    pub verdict: CostVerdict,
    pub worst_p99_ms: f64,
    pub median_of_medians_ms: f64,
    /// The worst station's name.
    pub worst: String,
    /// Its p99 over 600 frames.
    #[serde(default)]
    pub confirmed_p99_ms: Option<f64>,
}

/// A verdict on a deliverable.
#[derive(Clone, Debug, PartialEq, Deserialize, Serialize)]
pub struct DeliverableVerdict {
    #[serde(default)]
    pub t: Option<String>,
    #[serde(default)]
    pub actor: String,
    pub deliverable: String,
    pub choice: Choice,
    #[serde(default)]
    pub note: String,
}

/// Where a deliverable stands, from the person's latest verdict.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum DeliverableState {
    /// No verdict from the person yet.
    Waiting,
    Kept,
    Rework,
    Rejected,
    #[serde(other)]
    Other,
}

impl DeliverableState {
    pub fn key(self) -> &'static str {
        match self {
            Self::Waiting => "waiting",
            Self::Kept => "kept",
            Self::Rework => "rework",
            Self::Rejected => "rejected",
            Self::Other => "other",
        }
    }

    /// In words, for its pill.
    pub fn words(self) -> &'static str {
        match self {
            Self::Waiting => "Waiting for your verdict",
            Self::Kept => "Kept",
            Self::Rework => "To rework",
            Self::Rejected => "Rejected",
            Self::Other => "No state",
        }
    }
}

/// A render waiting or running in the service's queue.
#[derive(Clone, Debug, PartialEq, Deserialize, Serialize)]
pub struct Job {
    pub id: String,
    pub name: String,
    pub state: JobState,
    #[serde(default)]
    pub t: Option<String>,
    #[serde(default)]
    pub actor: Option<String>,
    #[serde(default)]
    pub end: Option<String>,
    #[serde(default)]
    pub error: Option<String>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize, Serialize)]
pub enum JobState {
    #[serde(rename = "attente")]
    Waiting,
    #[serde(rename = "rendu")]
    Rendering,
    #[serde(rename = "fini")]
    Done,
    #[serde(rename = "\u{e9}chec")]
    Failed,
    #[serde(other)]
    Other,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_short_title_stops_at_the_first_colon() {
        assert_eq!(
            short_title("V06 \u{2014} Le moulin, \u{ab} la pastorale \u{bb} : une butte"),
            "V06 \u{2014} Le moulin, \u{ab} la pastorale \u{bb}"
        );
        assert_eq!(short_title("  Sans deux-points "), "Sans deux-points");
    }

    #[test]
    fn a_run_reads_its_label_and_goes_without() {
        let named: Run = serde_json::from_str(
            r#"{"run": "20261220-002744-444", "ok": true, "label": "trial: painted runs, set aside"}"#,
        )
        .expect("a labelled run reads");
        assert_eq!(named.label.as_deref(), Some("trial: painted runs, set aside"));
        let plain: Run = serde_json::from_str(r#"{"run": "20261219-172011-305"}"#).expect("a run reads");
        assert_eq!(plain.label, None);
    }

    #[test]
    fn image_files_name_their_light_and_view() {
        assert_eq!(
            image_file("matin-de-brume", "arrivee"),
            "matin-de-brume__arrivee.png"
        );
        assert_eq!(
            image_parts("matin-de-brume__la-ferme.png"),
            Some(("matin-de-brume", "la-ferme"))
        );
        assert_eq!(image_parts("planche.png"), None);
    }

    #[test]
    fn french_words_on_the_wire_become_variants() {
        let choice: Choice = serde_json::from_str("\"reprendre\"").unwrap();
        assert_eq!(choice, Choice::Rework);
        let unknown: Choice = serde_json::from_str("\"plus tard\"").unwrap();
        assert_eq!(unknown, Choice::Other);
        let state: JobState = serde_json::from_str("\"\u{e9}chec\"").unwrap();
        assert_eq!(state, JobState::Failed);
    }
}

/// A plan seen from above, as the core's `plan.py` draws it: what the Map
/// draws, in metres, x to the east and z to the south. A data scene's
/// (`GET /api/scenes/<name>/plan`) has its entities; a zone of the
/// dedale's (`GET /api/places/<name>/plan`) has its graph's places and
/// links as shapes and the game's stations as views.
#[derive(Clone, Debug, PartialEq, Deserialize, Serialize)]
pub struct Plan {
    pub name: String,
    #[serde(default)]
    pub title: String,
    /// The scene's revision the plan was drawn from; for a zone, `zone_`
    /// and a digest of its sources.
    pub rev: String,
    /// The ground's extent: west, east, north, south edges (x0, x1, z0, z1).
    pub extent: [f32; 4],
    pub ground: PlanGround,
    /// The entities' footprints, bottom layer first.
    #[serde(default)]
    pub shapes: Vec<PlanShape>,
    #[serde(default)]
    pub views: Vec<PlanView>,
    #[serde(default)]
    pub lamps: Vec<PlanLamp>,
    /// What the scene's critics found, as the core words it.
    #[serde(default)]
    pub warnings: Vec<Value>,
    /// A zone's routes summed, by `main`, `secondary` and `other`.
    #[serde(default)]
    pub routes: std::collections::BTreeMap<String, PlanRoute>,
    /// The built place's route, shared among the links.
    #[serde(default)]
    pub walked: Option<PlanWalked>,
}

/// The ground as a grid of colours, row by row from the north-west corner,
/// the scene's palette shaded by its relief.
#[derive(Clone, Debug, PartialEq, Deserialize, Serialize)]
pub struct PlanGround {
    pub x0: f32,
    pub z0: f32,
    /// A cell's side, metres.
    pub step: f32,
    pub cols: usize,
    pub rows: usize,
    /// `#rrggbb`, `cols * rows` of them.
    pub cells: Vec<String>,
}

/// How an entity's footprint is drawn.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum ShapeForm {
    /// A disc of radius `r` at `at`: a crown, a rock, a tower.
    Circle,
    /// Walls turned by their heading: a house, a block.
    Polygon,
    /// A path or water along `points`, `width` wide.
    Line,
    /// A hedge's masses at `points`, each of radius `r`.
    Dots,
    #[serde(other)]
    Other,
}

/// One entity on the plan.
#[derive(Clone, Debug, PartialEq, Deserialize, Serialize)]
pub struct PlanShape {
    #[serde(rename = "type")]
    pub form: ShapeForm,
    pub entity: String,
    #[serde(default)]
    pub name: String,
    pub kind: String,
    /// Drawing order: what lies on the ground first.
    #[serde(default)]
    pub layer: i32,
    /// `#rrggbb`.
    pub color: String,
    #[serde(default)]
    pub hidden: bool,
    #[serde(default)]
    pub repoussoir: bool,
    #[serde(default)]
    pub at: Option<[f32; 2]>,
    #[serde(default)]
    pub r: Option<f32>,
    #[serde(default)]
    pub points: Vec<[f32; 2]>,
    #[serde(default)]
    pub width: Option<f32>,
    /// Whether the plan writes its name: a building, a zone's place.
    #[serde(default)]
    pub label: bool,
    /// A zone's link on a route: `main` or `secondary`.
    #[serde(default)]
    pub route: Option<String>,
    /// A zone's place: its floor's height, metres.
    #[serde(default)]
    pub height: Option<f32>,
    /// A zone's link: its walked length through its waypoints, metres, and
    /// its rise from one end to the other.
    #[serde(default)]
    pub length_m: Option<f32>,
    #[serde(default)]
    pub rise_m: Option<f32>,
    /// A zone's link or gesture: how it is locked ("opened from a",
    /// "later"), and what the player does there, in the game's English.
    #[serde(default)]
    pub lock: Option<String>,
    #[serde(default)]
    pub gesture: Option<String>,
    /// A zone's link: what the walker may cut it to if nothing blocks the
    /// straight line between its places, when its waypoints lengthen it;
    /// and the part of the built place's route nearest to it.
    #[serde(default)]
    pub shortcut_m: Option<f32>,
    #[serde(default)]
    pub walked_m: Option<f32>,
}

/// The built place whose route a zone's plan shared among its links: by
/// name, whether it was built from the zone.json as it is, the route's
/// length as the game measured it, and its part inside the places.
#[derive(Clone, Debug, PartialEq, Deserialize, Serialize)]
pub struct PlanWalked {
    pub place: String,
    pub current: bool,
    #[serde(default)]
    pub route_m: Option<f32>,
    #[serde(default)]
    pub in_places_m: f32,
    /// The route on the plan, leg by leg (a leg ends where a gesture
    /// carries the walker), a point every metre and a half.
    #[serde(default)]
    pub path: Vec<Vec<[f32; 2]>>,
}

/// A zone's route summed over its links: `main`, `secondary`, or `other`
/// for the links on neither.
#[derive(Clone, Debug, PartialEq, Deserialize, Serialize)]
pub struct PlanRoute {
    pub length_m: f32,
    pub climb_m: f32,
    pub drop_m: f32,
    pub links: u32,
    /// The links of the route with a lock or a gesture, by id.
    #[serde(default)]
    pub gestures: Vec<String>,
    /// The part of the built place's route on the route's links.
    #[serde(default)]
    pub walked_m: Option<f32>,
}

/// A view on the plan: its eye and target on the ground, and its frame's
/// horizontal half-angle, drawn as a cone `reach` metres long.
#[derive(Clone, Debug, PartialEq, Deserialize, Serialize)]
pub struct PlanView {
    pub name: String,
    /// A station's title, as the game names it.
    #[serde(default)]
    pub title: Option<String>,
    /// Whether the plan writes its name: not when a place of the same id
    /// is named already.
    #[serde(default = "named")]
    pub label: bool,
    pub eye: [f32; 2],
    pub target: [f32; 2],
    pub half_angle: f32,
    pub reach: f32,
    /// A zone's station is in the built place as the zone gives it now;
    /// false after zone.json moved it, until the place is built again.
    #[serde(default = "named")]
    pub built: bool,
}

fn named() -> bool {
    true
}

/// A lamp's foot on the plan.
#[derive(Clone, Debug, PartialEq, Deserialize, Serialize)]
pub struct PlanLamp {
    pub at: [f32; 2],
    #[serde(default)]
    pub color: String,
}
